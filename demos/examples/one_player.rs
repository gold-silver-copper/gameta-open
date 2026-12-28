//! Scratch, never joined: the demos' music through the old player and through
//! `synth::sheet`. `list PIECE..` notes and loudness of each player, `cost PIECE..`,
//! `seek PIECE..`; no piece: all.
use engine::Demo;
use engine::music::{SR, Score, length, solo_render};
use std::time::Instant;
use synth::instruments::node::catalogue::{Plain, Said, named};
use synth::instruments::node::{levels, modelled::name_of};
use synth::instruments::{KIT_PIECES, Model};
use synth::mixer::{Config, Host, Render};
use synth::score::{Instrument, Seq, Song as Old, Sound, Track};
use synth::sheet::{Player, Sheet};
use synth::song::{Beat, EngineFrame, Q, Song, SongFrame, Turn};

fn pieces() -> Vec<(&'static str, &'static dyn Score)> {
    vec![
        ("abyss", <demos::abyss::Abyss as Demo>::SCORE),
        ("ephemeris", <demos::ephemeris::Ephemeris as Demo>::SCORE),
        ("mapdemo", <demos::mapdemo::Meridian as Demo>::SCORE),
        ("metropolis", <demos::metropolis::Metropolis as Demo>::SCORE),
        ("voyagers", <demos::voyagers::Voyagers as Demo>::SCORE),
        ("deeptime", <demos::deeptime::DeepTime as Demo>::SCORE),
        ("inside", <demos::inside::Inside as Demo>::SCORE),
        ("journey", <demos::journey::Journey as Demo>::SCORE),
        ("live", <demos::live::Live as Demo>::SCORE),
        ("signal", <demos::signal::Signal as Demo>::SCORE),
        ("watershed", <demos::watershed::Watershed as Demo>::SCORE),
        ("weather", <demos::weather::Weather as Demo>::SCORE),
        ("pysanka", <culture::pysanka::Pysanka as Demo>::SCORE),
        ("rushnyk", <culture::rushnyk::Rushnyk as Demo>::SCORE),
        ("tserkva", <culture::tserkva::Tserkva as Demo>::SCORE),
        ("futhark", <culture::futhark::Futhark as Demo>::SCORE),
        ("galdr", <culture::galdr::Galdr as Demo>::SCORE),
        ("sri-yantra", <culture::sanskrit::SriYantra as Demo>::SCORE),
        ("akshara", <culture::sanskrit::Akshara as Demo>::SCORE),
        ("nakshatra", <culture::sanskrit::Nakshatra as Demo>::SCORE),
        ("lapidaria", <culture::latin::Lapidaria as Demo>::SCORE),
        ("tessera", <culture::latin::Tessera as Demo>::SCORE),
        ("oculus", <culture::latin::Oculus as Demo>::SCORE),
        ("meander", <culture::greek::Meander as Demo>::SCORE),
        ("antikythera", <culture::greek::Antikythera as Demo>::SCORE),
        ("parthenon", <culture::greek::Parthenon as Demo>::SCORE),
        ("cuneiform", <culture::sumerian::Cuneiform as Demo>::SCORE),
        ("ziggurat", <culture::sumerian::Ziggurat as Demo>::SCORE),
        ("uruk-seal", <culture::sumerian::UrukSeal as Demo>::SCORE),
        ("stele", <culture::akkadian::Stele as Demo>::SCORE),
        ("ishtar", <culture::akkadian::Ishtar as Demo>::SCORE),
        ("mulapin", <culture::akkadian::MulApin as Demo>::SCORE),
        ("cartouche", <culture::egyptian::Cartouche as Demo>::SCORE),
        ("karnak", <culture::egyptian::Karnak as Demo>::SCORE),
        ("duat", <culture::egyptian::Duat as Demo>::SCORE),
        ("knotwork", <culture::celtic::Knotwork as Demo>::SCORE),
        ("ogham", <culture::celtic::Ogham as Demo>::SCORE),
        ("newgrange", <culture::celtic::Newgrange as Demo>::SCORE),
        ("shanshui", <culture::chinese::ShanShui as Demo>::SCORE),
        ("oracle", <culture::chinese::Oracle as Demo>::SCORE),
        ("dougong", <culture::chinese::Dougong as Demo>::SCORE),
        ("kintsugi", <culture::japanese::Kintsugi as Demo>::SCORE),
        ("kumiko", <culture::japanese::Kumiko as Demo>::SCORE),
        ("ukiyo", <culture::japanese::Ukiyo as Demo>::SCORE),
        ("petroglyph", <culture::native::Petroglyph as Demo>::SCORE),
        ("wampum", <culture::native::Wampum as Demo>::SCORE),
        ("formline", <culture::native::Formline as Demo>::SCORE),
        ("solstice", <culture::solstice::Solstice as Demo>::SCORE),
    ]
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len().max(1) as f64).sqrt() as f32
}

/// The catalogue's row for what the old player called it, and the level (dB) that gave it.
fn row(i: Instrument) -> (&'static str, f32) {
    let level = |row: &'static str| {
        let raised = levels::raised(row);
        (levels::of(row).unwrap_or(0.0) + raised).clamp(-12.0, 12.0) - raised
    };
    let own = |row| (row, level(row));
    match (i, i.name()) {
        (Instrument::Model(m), _) => own(name_of(m)),
        (Instrument::Tabla, _) => own(name_of(Model::Tabla)),
        (Instrument::Darbuka, _) => own(name_of(Model::Darbuka)),
        (_, "stage kit") => ("kit", 0.0),
        (_, "tight kit") => ("tight kit", 0.0),
        (_, "bodhran") => ("bodhran", 0.0),
        (_, "warm pad") => ("pad", 0.0),
        (_, "dark pad") => ("darkpad", 0.0),
        (_, "glass pad") => ("air pads", 0.0),
        (_, "bass guitar") => ("bassgtr", 0.0),
        (_, "brass") => own("trumpet"),
        (_, name) => own(name),
    }
}

fn player(t: &Track, echo: f32) -> Player {
    let (row, was) = row(t.instrument);
    let own = levels::of(row).unwrap_or(0.0);
    let hits = named(row).map(|r| r.hits()).unwrap_or_default();
    let said = |s: Sound| match s {
        Sound::Pitch(p) => Said::Pitch(p),
        // (A tight kit has no rim: the old player struck its kick.)
        Sound::Drum(i)
            if row == "tight kit"
                && KIT_PIECES.get(usize::from(i)).is_some_and(|w| w.0 == "rim") =>
        {
            Said::Stroke("k")
        }
        // (A gong has no strokes: the old player struck it at its lowest.)
        Sound::Drum(i) if row == "gong" => Said::Pitch(36.0 + f32::from(i)),
        Sound::Drum(i) | Sound::Stroke(i) => Said::Stroke(
            hits.iter()
                .find(|w| t.instrument.drum(w) == Some(i))
                .copied()
                .unwrap_or_else(|| KIT_PIECES.get(usize::from(i)).map_or("?", |w| w.0)),
        ),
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

/// The engine with `song` in it from song frame `from`.
fn start(song: &Song, from: u64) -> Result<(Host, Render), String> {
    let cfg = Config {
        rate: SR as u32,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&cfg).map_err(|e| format!("{e:?}"))?;
    host.seek_at(song, EngineFrame(0), SongFrame(from))
        .map_err(|e| format!("{e:?}"))?;
    Ok((host, Render::new(engine)))
}

fn pull(r: &mut Render, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames * 2];
    r.pull(&mut out, 2);
    out
}

/// From song frame `from`, the engine's lateness taken off.
fn render(song: &Song, from: u64, frames: usize) -> Result<Vec<f32>, String> {
    let late = song.latency() as usize;
    let (_host, mut r) = start(song, from)?;
    let mut all = pull(&mut r, frames + late);
    all.drain(..late * 2);
    Ok(all)
}

/// A sheet's own number: every seat and every note.
fn print(p: &Player) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |s: String| {
        for b in s.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    let send = |x: Option<f32>| x.map_or("-".into(), |x| format!("{x:.1}"));
    eat(format!(
        "{} {:.2} {} {}",
        p.row,
        p.pan,
        send(p.room),
        send(p.echo)
    ));
    for n in &p.notes {
        let said = match n.said {
            Said::Pitch(p) => format!("{p:.2}"),
            Said::Stroke(w) => w.to_string(),
        };
        let tick = |b: Beat| (b.to_f64() * 960.0).round();
        eat(format!(
            "{} {} {said} {:.3}",
            tick(n.at),
            tick(n.len),
            n.loud
        ));
    }
    h
}

fn list(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let old = score.song();
    let new = sheet(&old);
    let whole = new.song(SR as u32)?;
    let notes: usize = new.players.iter().map(|p| p.notes.len()).sum();
    let written: usize = whole.lanes().iter().map(|l| l.notes.len()).sum();
    println!(
        "== {name}: {} players, {notes} notes -> {written}, {:.0} s, late {} frames",
        new.players.len(),
        length(score),
        whole.latency()
    );
    // (A minute from a third of the way in: every player who sounds there.)
    let from = length(score) / 3.0;
    let seconds = 60.0;
    let beat = from * f64::from(old.bpm) / 60.0;
    for (t, p) in old.tracks.iter().zip(&new.players) {
        let a = solo_render(&old, t.id, beat, seconds);
        let x = db(rms(&a));
        println!(
            "   {:<14} {:<14} {:>5} notes {x:7.1} dB | {:016x} at {:.2}",
            t.name,
            p.row,
            p.notes.len(),
            print(p),
            p.level
        );
    }
    Ok(())
}

/// Milliseconds of work for a second of sound, and the slowest 512 frames of it (ms).
fn work(frames: usize, mut each: impl FnMut(&mut [f32])) -> (f64, f64) {
    let mut buf = [0.0f32; 1024];
    let (mut all, mut slow) = (0.0f64, 0.0f64);
    for _ in 0..frames / 512 {
        let t = Instant::now();
        each(&mut buf);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        all += ms;
        slow = slow.max(ms);
    }
    (all / (frames as f64 / f64::from(SR)), slow)
}

fn cost(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let old = score.song();
    let t = Instant::now();
    let new = sheet(&old);
    let song = new.song(SR as u32)?;
    let built = t.elapsed().as_secs_f64() * 1000.0;
    let frames = (length(score).min(240.0) * f64::from(SR)) as usize;
    let mut best = [(f64::MAX, f64::MAX); 2];
    for _ in 0..3 {
        let mut seq = Seq::of(&old);
        seq.looping = false;
        let a = work(frames, |b| {
            for c in b.chunks_mut(256) {
                seq.render(c);
            }
        });
        let (_host, mut r) = start(&song, 0)?;
        let b = work(frames, |b| r.pull(b, 2));
        for (m, x) in best.iter_mut().zip([a, b]) {
            *m = (m.0.min(x.0), m.1.min(x.1));
        }
    }
    let [a, b] = best;
    println!(
        "COST {name:<12} {:>2} players {:>5} notes | ms a second: old {:6.2} new {:6.2} ({:.2}x) | slowest 512 frames (11.6 ms): old {:5.2} new {:5.2} | song built in {built:.1} ms",
        new.players.len(),
        new.players.iter().map(|p| p.notes.len()).sum::<usize>(),
        a.0,
        b.0,
        b.0 / a.0,
        a.1,
        b.1
    );
    Ok(())
}

fn seek(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let old = score.song();
    let song = sheet(&old).song(SR as u32)?;
    let sr = f64::from(SR);
    let total = length(score);
    let beats = f64::from(old.bpm) / 60.0;
    let whole = render(&song, 0, (total * sr) as usize)?;
    let mut seq = Seq::of(&old);
    seq.looping = false;
    let mut was = vec![0.0; whole.len()];
    seq.render(&mut was);
    // One engine that is made to jump about as a listener would.
    let (mut host, mut live) = start(&song, 0)?;
    pull(&mut live, Q * 700);
    let late = song.latency() as usize;
    for part in [0.11, 0.713, 0.29, 0.52, 0.86] {
        let at = total * part;
        let from = (at * sr) as u64;
        let t = Instant::now();
        host.drain();
        host.seek_at(&song, live.engine().now(), SongFrame(from))
            .map_err(|e| format!("{e:?}"))?;
        let took = t.elapsed().as_secs_f64() * 1000.0;
        let n = 4 * SR as usize;
        let past = (Q - (n + late) % Q) % Q;
        let mut b = pull(&mut live, n + late);
        let left = db(rms(b.get(..late * 2).unwrap_or(&[])));
        b.drain(..late * 2);
        pull(&mut live, past);
        let fresh = render(&song, from, n)?;
        let off = b
            .iter()
            .zip(&fresh)
            .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        let t = Instant::now();
        seq.seek(at * beats);
        seq.playing = true;
        let took_old = t.elapsed().as_secs_f64() * 1000.0;
        let mut a = vec![0.0; n * 2];
        seq.render(&mut a);
        let first = (from as usize) * 2;
        let against = |x: &[f32], all: &[f32]| -> Vec<String> {
            [(0.0, 0.1), (0.1, 0.5), (0.5, 1.0), (1.0, 2.0), (2.0, 4.0)]
                .iter()
                .map(|(p, q)| {
                    let (p, q) = ((p * sr) as usize * 2, (q * sr) as usize * 2);
                    let straight = all.get(first + p..first + q).unwrap_or(&[]);
                    format!(
                        "{:+.1}",
                        db(rms(x.get(p..q).unwrap_or(&[]))) - db(rms(straight))
                    )
                })
                .collect()
        };
        println!(
            "SEEK {name:<12} to {at:6.1} s | jump {took:.2} ms (old {took_old:.2}) | against playing through, dB at 0-.1-.5-1-2-4 s: new {} old {} | same as a fresh start to {off:.6}, before it {left:.0} dB",
            against(&b, &whole).join(" "),
            against(&a, &was).join(" "),
        );
    }
    // The groove, round and round.
    let (a, b) = score.groove();
    let bar = |x: f64| Beat::parts::<960>((x * 3840.0).round() as i64);
    let mut s = song.edit();
    s.looped(bar(a), bar(b), Turn::Hold);
    let round = s.build().map_err(|e| format!("{e:?}"))?;
    let Some(l) = round.looped() else {
        return Err("no loop".into());
    };
    let n = (l.end - l.start) as usize;
    let t = Instant::now();
    host.drain();
    host.seek_at(&round, live.engine().now(), SongFrame(l.start))
        .map_err(|e| format!("{e:?}"))?;
    let took = t.elapsed().as_secs_f64() * 1000.0;
    pull(&mut live, late);
    let turns: Vec<Vec<f32>> = (0..3).map(|_| pull(&mut live, n)).collect();
    let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let mut line = Vec::new();
    for x in &turns {
        let jump = x
            .chunks(2)
            .take(64)
            .map(|f| f.first().copied().unwrap_or(0.0))
            .collect::<Vec<_>>();
        let step = jump
            .windows(2)
            .map(|w| (w.last().unwrap_or(&0.0) - w.first().unwrap_or(&0.0)).abs())
            .fold(0.0f32, f32::max);
        line.push(format!(
            "{:.1} dB peak {:.2} step {:.4}",
            db(rms(x)),
            peak(x),
            step
        ));
    }
    println!(
        "LOOP {name:<12} bars {a}-{b}, {:.2} s, set in {took:.2} ms | turns {}",
        n as f64 / sr,
        line.join(" | ")
    );
    Ok(())
}

fn drops(score: &'static dyn Score) {
    let second = |beats: f64| (beats * 0.5 * f64::from(SR)) as usize * 2;
    for bar in [27u32, 47, 85] {
        let buf = engine::music::render_slice(score, f64::from(bar) * 2.0, 2.5);
        let played = rms(buf.get(..second(3.0)).unwrap_or(&[]));
        let drop = rms(buf.get(second(4.0)..).unwrap_or(&[]));
        println!(
            "DROP old bar {bar}: {played:.4} then {drop:.4}, {:.3}",
            drop / played
        );
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("list");
    let asked = args.get(1..).unwrap_or(&[]);
    for (name, score) in pieces() {
        if !asked.is_empty() && !asked.iter().any(|a| a == name) {
            continue;
        }
        let done = match mode {
            "wav" => engine::music::write_wav(score, &format!("{name}-old.wav")),
            "drop" => {
                drops(score);
                Ok(())
            }
            "cost" => cost(name, score),
            "seek" => seek(name, score),
            _ => list(name, score),
        };
        if let Err(e) = done {
            println!("REFUSED {name}: {e}");
        }
    }
    Ok(())
}
