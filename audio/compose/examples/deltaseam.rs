use ::synth::{
    instruments::node::*,
    mixer::{Config, Host, Render},
    song::{Beat, EngineFrame, Kind, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap},
};
use compose::{
    pattern::score::Part,
    vau::{self, music::What},
};
use std::hash::{DefaultHasher, Hasher};
fn render<K: Kind>(row: K, hits: Vec<(i64, i64, K::Hit)>, len: usize) -> (u64, Vec<f32>) {
    let map = TempoMap::anchored(
        48000,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, Tempo::hold(120000).unwrap())],
    )
    .unwrap();
    let mut s = SongBuilder::new(map);
    let outs = row.shape().audio_out;
    let n = s.add(row);
    for o in 0..outs {
        s.output(n, o, o % 2);
    }
    for (i, (a, l, h)) in hits.into_iter().enumerate() {
        let b = |n| Beat::ratio(n, 24000).unwrap();
        s.note(
            n,
            Note::new(b(a), b(l), h)
                .id(NoteId(i as u32 + 1))
                .velocity(0.6),
        );
    }
    let song = s.build().unwrap();
    let (mut host, e) = Host::new(&Config::default()).unwrap();
    host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
    let mut data = vec![0.; len * 2];
    Render::new(e).pull(&mut data, 2);
    (host.read().unwrap().steals, data)
}
fn db(x: &[f32]) -> f64 {
    10. * (x.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / x.len() as f64)
        .max(1e-15)
        .log10()
}
fn show(name: &str, (steals, x): &(u64, Vec<f32>)) {
    let mut h = DefaultHasher::new();
    for y in x {
        h.write_u32(y.to_bits());
    }
    let levels: Vec<i32> = x
        .chunks(9600)
        .map(|v| (db(v) * 10.).round() as i32)
        .collect();
    eprintln!("HEAR {name} {steals} {:016x} {levels:?}", h.finish());
}
fn chord<K: Kind + Clone>(name: &str, row: K, hit: impl Fn(f32) -> K::Hit) {
    for count in [6, 16, 17, 24] {
        let take = |stop| {
            render(
                row.clone(),
                (0..count)
                    .map(|i| {
                        (
                            0,
                            if i == 0 && stop { 4800 } else { 19200 },
                            hit(44. + i as f32),
                        )
                    })
                    .collect(),
                24000,
            )
        };
        let all = take(false);
        let cut = take(true);
        let delta: Vec<_> = all.1.iter().zip(&cut.1).map(|(x, y)| x - y).collect();
        show(&format!("{name}{count}"), &all);
        eprintln!("LOW {name}{count} {:.3}", db(&delta[14400..38400]));
    }
}
pub const QUIET: f32 = 0.001;
/// Seconds after its last bar a song makes way: at least, and at the most.
const REST: f64 = 1.5;
const RINGS: f64 = 6.0;

/// The frame a song makes way at whose last bar ends at `end`: half a second
/// after it was last heard ([`QUIET`]; so far: at `loud`), within [`REST`] and
/// [`RINGS`].
pub fn makes_way(end: u64, loud: u64, rate: f64) -> u64 {
    let after = |from: u64, secs: f64| from.saturating_add((secs * rate) as u64);
    after(loud, 0.5).clamp(after(end, REST), after(end, RINGS))
}

/// The level at frame `n` of a song that ends at `end`: one still ringing goes
/// down over its last second before [`RINGS`].
pub fn ringing(n: u64, end: u64, rate: f64) -> f32 {
    let past = n.saturating_sub(end) as f64 / rate;
    (RINGS - past).clamp(0.0, 1.0) as f32
}
fn main() {
    stress();
    if let Err(e) = one("hand", 0, "torn-open") {
        eprintln!("FAIL torn-open {e}");
    }
    for genre in vau::GENRES {
        for n in 0..100 {
            let id = format!("{}:{n}", genre.replace(' ', "-"));
            if let Err(e) = one(genre, n, &id) {
                eprintln!("FAIL {id} {e}");
            }
        }
    }
}
fn one(genre: &str, n: u64, id: &str) -> Result<(), String> {
    let page = if genre == "hand" {
        include_str!("../songs/hand/torn-open.vau").to_string()
    } else {
        vau::page(genre, n)?
    };
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
    for msg in said {
        eprintln!("SAID {id} {msg}");
    }
    let style = page
        .split_once("(style ")
        .and_then(|(_, p)| p.split_once(')'))
        .map(|(s, _)| s)
        .unwrap_or("?");
    eprintln!(
        "SONG {id} {style} {} {}",
        score.chart.bpm.get(),
        score.chart.end.to_f64()
    );
    let mut through = 0.0_f64;
    let mut gap = 0.0_f64;
    let mut where_at = 0.;
    let mut spans = Vec::new();
    for e in &song.music.events {
        if matches!(
            &e.what,
            What::Hit { .. } | What::Sweep { .. } | What::Note { .. } | What::Read(_)
        ) {
            let a = e.at.to_f64();
            spans.push((a, a + e.len.to_f64()));
        }
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (a, b) in spans {
        if a - through > gap {
            gap = a - through;
            where_at = through;
        }
        through = through.max(b);
    }
    eprintln!(
        "GAP {id} {where_at:.4} {gap:.4} {:.4}",
        score.chart.end.to_f64() - through
    );
    if matches!(
        id,
        "torn-open"
            | "breakcore:4"
            | "breakcore:6"
            | "breakcore:11"
            | "dungeon-synth:0"
            | "dungeon-synth:3"
    ) {
        listen(id, &score)?;
    }
    for p in &song.players {
        let name: &str = p.name.as_ref();
        let instr = page
            .split_once("(players")
            .and_then(|(_, p)| p.split_once(&format!("({name} ")))
            .and_then(|(_, s)| s.split_whitespace().next())
            .unwrap_or("?");
        let mut core = DefaultHasher::new();
        let mut marks = DefaultHasher::new();
        let mut placed = DefaultHasher::new();
        let (mut count, mut joined) = (0, 0);
        for e in song
            .music
            .events
            .iter()
            .filter(|e| e.part.as_deref() == Some(name))
        {
            match &e.what {
                What::Note {
                    pitch,
                    vel,
                    joined: j,
                    short,
                    accent,
                    bend,
                    air,
                    marks: m,
                } => {
                    count += 1;
                    if *j {
                        joined += 1;
                    }
                    core.write(
                        format!(
                            "{:?}",
                            (
                                e.at, e.len, pitch, vel, j, short, accent, bend, air, &e.pull
                            )
                        )
                        .as_bytes(),
                    );
                    if let Some(v) = m {
                        for x in v.iter() {
                            marks.write(
                                format!("{:?}", (count, &x.word, x.from, x.to, x.long, x.into))
                                    .as_bytes(),
                            );
                        }
                    }
                }
                What::Hit { .. } | What::Sweep { .. } | What::Sway { .. } => {
                    core.write(format!("{:?}", (e.at, e.len, &e.what, &e.pull)).as_bytes())
                }
                What::Turn { .. } => {
                    marks.write(format!("{:?}", (e.at, e.len, &e.what)).as_bytes())
                }
                _ => {}
            }
        }
        let mut edges = Vec::new();
        for (who, part) in score.parts() {
            if *who != name && !who.starts_with(&format!("{name} ")) {
                continue;
            }
            if let Part::Voiced { voice, .. } = part {
                for (a, l, v) in voice.placed() {
                    placed.write(format!("{a:?} {l:?} {v}").as_bytes());
                    edges.push((a.to_f64(), 1));
                    edges.push((a.to_f64() + l.to_f64(), -1));
                }
            }
        }
        edges.sort_by_key(|(a, k)| ((a * 1e8).round() as i64, *k));
        let mut peak = 0;
        let mut now = 0;
        let mut at = 0.;
        for (bar, k) in &edges {
            now += k;
            if now > peak {
                peak = now;
                at = *bar;
            }
        }
        eprintln!(
            "ROW {id} {name} {instr} {count} {joined} {} {peak} {at:.5} {:016x} {:016x} {:016x}",
            edges.len() / 2,
            core.finish(),
            marks.finish(),
            placed.finish()
        );
    }
    Ok(())
}
fn stress() {
    chord("tone", Tonewheels::new(), Tone::at);
    for all in [false, true] {
        let mut data = Vec::new();
        for cut in [false, true] {
            let mut v = Vec::new();
            for pitch in [40, 45, 50, 55, 59, 64] {
                if all || pitch == 64 {
                    v.push((
                        0,
                        if cut && pitch == 40 { 14400 } else { 28800 },
                        Plucked {
                            pitch: pitch as f32,
                            pluck: dsp::Pluck::Note,
                        },
                    ));
                }
            }
            v.push((
                9600,
                19200,
                Plucked {
                    pitch: 65.,
                    pluck: dsp::Pluck::Note,
                },
            ));
            let result = render(Lutes::new(struck::NYLON), v, 38400);
            show(&format!("nylon.{all}.{cut}"), &result);
            data.push(result.1);
        }
        let delta: Vec<_> = data[0].iter().zip(&data[1]).map(|(a, b)| a - b).collect();
        eprintln!("LOW nylon.{all} {}", db(&delta[33600..54000]));
    }
}
fn listen(id: &str, score: &compose::pattern::score::Score) -> Result<(), String> {
    use compose::pattern::{lower, measure};
    let s = lower::lower(score).map_err(|e| e.0)?;
    let rate = lower::RATE;
    let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), rate as f32);
    let late = s.latency() as usize;
    let cfg = Config {
        rate,
        ..Config::default()
    };
    let (mut h, e) = Host::new(&cfg).map_err(|e| format!("{e:?}"))?;
    h.seek_at(&s, EngineFrame(0), SongFrame(0))
        .map_err(|e| format!("{e:?}"))?;
    let mut y = vec![0.; 2 * (end + late + 6 * rate as usize)];
    Render::new(e).pull(&mut y, 2);
    let x = &mut y[2 * late..];
    let mut loud = 0;
    let mut run = 0;
    let mut worst = 0;
    let mut at = 0;
    for (i, p) in x.chunks_exact_mut(2).enumerate() {
        if p.iter().any(|v| !v.is_finite()) {
            return Err("not finite".into());
        }
        if p.iter().any(|v| v.abs() > QUIET) {
            loud = i as u64;
        }
        if i < end {
            if p.iter().any(|v| v.abs() > 0.0001) {
                run = 0;
            } else {
                run += 1;
                if run > worst {
                    worst = run;
                    at = i;
                }
            }
        }
        for v in p {
            *v *= ringing(i as u64, end as u64, rate as f64);
        }
    }
    let stop = makes_way(end as u64, loud, rate as f64) as usize;
    eprintln!(
        "AUD {id} steals={} quiet={:.4} at={:.4} tail={:.4} end20={:.3}",
        h.read().unwrap().steals,
        worst as f64 / rate as f64,
        (at - worst) as f64 / rate as f64,
        (stop - end) as f64 / rate as f64,
        db(&x[2 * stop - rate as usize / 25..2 * stop])
    );
    Ok(())
}
