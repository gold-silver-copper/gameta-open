//! Scratch, never joined: futhark through the old player and through `synth::sheet`,
//! each player alone and then together.
use engine::Demo;
use engine::music::{SR, length, solo_render, write_wav};
use synth::instruments::node::catalogue::{Plain, Said, named};
use synth::instruments::node::levels;
use synth::instruments::{KIT_PIECES, Model};
use synth::score::{Song as Old, Sound, Track};
use synth::sheet::{Player, Sheet};
use synth::song::{Beat, SongFrame};

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len().max(1) as f64).sqrt() as f32
}

fn player(t: &Track, echo: f32) -> Player {
    let row = t.instrument.name();
    let said = |s: Sound| match (row, s) {
        (_, Sound::Pitch(p)) => Said::Pitch(p),
        ("tapan", Sound::Drum(i)) => Said::Stroke(Model::Tapan.stroke_word(i)),
        (_, Sound::Drum(i) | Sound::Stroke(i)) => {
            Said::Stroke(KIT_PIECES.get(usize::from(i)).map_or("?", |w| w.0))
        }
    };
    // What the old player made of the row's level.
    let raised = levels::raised(row);
    let own = levels::of(row).unwrap_or(0.0);
    let was = match row {
        "bodhran" => 0.0,
        _ => (own + raised).clamp(-12.0, 12.0) - raised,
    };
    Player {
        row,
        level: db(t.strip.level) + was - own,
        pan: t.pan,
        room: (t.room > 0.0).then(|| db(t.room * 0.55)),
        echo: (echo > 0.0).then(|| db(echo * 0.35 * 0.5)),
        notes: t
            .all_notes()
            .iter()
            .map(|n| Plain {
                at: Beat::parts::<960>(i64::from(n.at)),
                len: Beat::parts::<960>(i64::from(n.len.max(1))),
                said: said(n.sound),
                loud: n.loud,
            })
            .collect(),
    }
}

fn sheet(old: &Old) -> Sheet {
    Sheet {
        bpm: old.bpm,
        level: db(old.bus.level),
        players: old.tracks.iter().map(|t| player(t, old.bus.echo)).collect(),
    }
}

fn render(s: &Sheet, frames: usize) -> Result<Vec<f32>, String> {
    let song = s.song(SR as u32)?;
    let late = song.latency() as usize;
    let mut all = synth::mixer::render(&song, frames + late, 2).map_err(|e| format!("{e:?}"))?;
    all.drain(..late * 2);
    Ok(all)
}

fn main() -> Result<(), String> {
    let score = <culture::futhark::Futhark as Demo>::SCORE;
    let old = score.song();
    let new = sheet(&old);
    let seconds = length(score) + 4.0;
    let frames = (seconds * f64::from(SR)) as usize;
    for (t, p) in old.tracks.iter().zip(&new.players) {
        let alone = Sheet {
            players: vec![p.clone()],
            ..new.clone()
        };
        let song = alone.song(SR as u32)?;
        let starts: Vec<u64> = song
            .lanes()
            .iter()
            .flat_map(|l| l.notes.iter().map(|n| n.start))
            .collect();
        let mut want: Vec<u64> = Vec::new();
        for n in &p.notes {
            let SongFrame(f) = song.map().frame(n.at).map_err(|e| format!("{e:?}"))?;
            want.push(f);
        }
        want.sort_unstable();
        let mut have = starts.clone();
        have.sort_unstable();
        let lasts = named(p.row).is_some_and(|r| r.lasts());
        println!(
            "{:<12} {:<11} notes {} -> {} starts {} | held {} -> {lasts} | fader {:.1} dB",
            t.name,
            p.row,
            p.notes.len(),
            starts.len(),
            if want == have { "same" } else { "DIFFER" },
            t.instrument.holds(),
            p.level,
        );
        let a = solo_render(&old, t.id, 0.0, seconds);
        let b = render(&alone, frames)?;
        // (By act, ten bars each: 40 s.)
        let act = 40 * SR as usize * 2;
        let line: Vec<String> = a
            .chunks(act)
            .zip(b.chunks(act))
            .map(|(x, y)| format!("{:.1}/{:.1}", db(rms(x)), db(rms(y))))
            .collect();
        let hop = SR as usize; // half a second, both sides
        let mut off: Vec<f32> = a
            .chunks(hop)
            .zip(b.chunks(hop))
            .filter(|(x, _)| db(rms(x)) > -50.0)
            .map(|(x, y)| db(rms(y)) - db(rms(x)))
            .collect();
        off.sort_by(f32::total_cmp);
        let at = |q: f32| {
            off.get((q * (off.len().max(1) - 1) as f32) as usize)
                .copied()
        };
        println!(
            "    old/new dB by act {} | half seconds: 5% {:.1?} mid {:.1?} 95% {:.1?}",
            line.join(" "),
            at(0.05).unwrap_or(0.0),
            at(0.5).unwrap_or(0.0),
            at(0.95).unwrap_or(0.0)
        );
    }
    write_wav(score, "old.wav")?;
    let began = std::time::Instant::now();
    let mut mix = render(&new, frames)?;
    println!("new mix rendered in {:.1} s", began.elapsed().as_secs_f32());
    let beats = f64::from(new.bpm) / 60.0 / f64::from(SR);
    for (i, f) in mix.chunks_mut(2).enumerate() {
        let g = score.gain(i as f64 * beats);
        for x in f {
            *x = synth::play::soft(*x * g);
        }
    }
    synth::play::wav::write(std::path::Path::new("new.wav"), &mix).map_err(|e| e.to_string())
}
