use ::synth::{
    instruments::node::*,
    mixer::{Config, Host, Render},
    song::{Beat, EngineFrame, Kind, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap},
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
fn wind<K: Kind + Clone>(name: &str, row: K, hit: impl Fn(f32, bool) -> K::Hit) {
    for gap in [-1800, 0, 120] {
        for join in [true, false] {
            let a = render(
                row.clone(),
                (0..8)
                    .map(|i| {
                        (
                            i * 7200,
                            7200 - gap,
                            hit([60., 64., 62., 67.][(i % 4) as usize], join && i > 0),
                        )
                    })
                    .collect(),
                72000,
            );
            show(&format!("{name}.{gap}.{join}"), &a);
        }
    }
}
fn main() {
    gaze();
    if std::env::args().any(|arg| arg == "tails") {
        tails();
        return;
    }
    fraction();
    chord("tone", Tonewheels::new(), Tone::at);
    chord("pipe", Pipes::new(), Key::at);
    chord("clav", Clavinet::new(), Tone::at);
    let key = |pitch| Keyed {
        pitch,
        touch: dsp::Keystroke::Note,
    };
    chord("grand", Grand::new(), key);
    chord("harps", Harpsichord::new(), key);
    chord("tine", Tines::new(tines::EPIANO), key);
    wind("horn", Brass::new(blown::HORN), |pitch, j| Blow {
        pitch,
        breath: if j {
            dsp::Breath::Slur
        } else {
            dsp::Breath::Long
        },
    });
    wind("clar", Woodwind::new(blown::CLARINET), |pitch, j| Blow {
        pitch,
        breath: if j {
            dsp::Breath::Slur
        } else {
            dsp::Breath::Long
        },
    });
    for (i, pluck) in [
        dsp::Pluck::Note,
        dsp::Pluck::Slide,
        dsp::Pluck::Hammer,
        dsp::Pluck::Tremolo,
    ]
    .into_iter()
    .enumerate()
    {
        for gate in [9600, 14400, 24000] {
            let take = render(
                Lutes::new(struck::NYLON),
                vec![
                    (
                        0,
                        gate,
                        Plucked {
                            pitch: 64.,
                            pluck: dsp::Pluck::Note,
                        },
                    ),
                    (9600, 19200, Plucked { pitch: 65., pluck }),
                ],
                38400,
            );
            show(&format!("nylon.{i}.{gate}"), &take);
        }
    }
}
fn fraction() {
    let mut found = false;
    for k in 36..96 {
        for bits in [0u32, 1, 2] {
            let p = f32::from_bits((k as f32 + 0.5).to_bits() - bits);
            let round = p.round();
            let key = dsp::Registration::ORGAN.key(dsp::hz(p)).unwrap();
            if key != round && !found {
                found = true;
                eprintln!("FRACTION {p:?} expected {round} got {key}");
                for a in [p, round] {
                    let x = render(
                        Pipes::new(),
                        vec![(0, 12000, Key::at(a)), (6000, 12000, Key::at(round))],
                        96000,
                    );
                    show(&format!("half.{a}"), &x);
                }
            }
        }
    }
    if !found {
        eprintln!("FRACTION none");
    }
}
/// Under this (-60 dB) a song is not heard ringing any more.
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
fn tails() {
    use compose::{
        pattern::{lower::RATE, measure},
        vau,
    };
    for (g, n) in [
        ("witch house", 15),
        ("black metal", 3),
        ("breakcore", 6),
        ("baroque", 2),
        ("witch house", 1),
        ("dungeon synth", 0),
        ("thall", 3),
        ("trap", 8),
        ("dubstep", 1),
        ("living", 11),
    ] {
        let p = vau::piece(g, n).unwrap();
        let rate = f64::from(RATE);
        let end = measure::frame(
            p.score.chart.end.to_f64(),
            p.score.chart.bpm.get(),
            RATE as f32,
        );
        let mut x = measure::render(&p.score, 6.).unwrap();
        let mut loud = 0;
        let mut first = None;
        for (i, f) in x.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let n = i as u64;
            if f.iter().any(|y| y.abs() > QUIET) {
                loud = n;
            }
            *f = f.map(|y| y * ringing(n, end as u64, rate));
            let stop = makes_way(end as u64, loud, rate);
            if n + ((0.08 * rate) as u64) >= stop && first.is_none() {
                first = Some(stop);
            }
        }
        let stop = makes_way(end as u64, loud, rate) as usize;
        let tail = &x[2 * end..];
        let last = &x[2 * stop - 2..2 * stop];
        let last20 = db(&x[2 * stop - RATE as usize / 25..2 * stop]);
        let peak = x[2 * (first.unwrap() as usize)..]
            .iter()
            .map(|v| v.abs())
            .fold(0., f32::max);
        eprintln!(
            "TAIL {g}:{n} air={:.5} live={:.5} end20={last20:.2} last={last:?} after={peak:.6} levels={:?}",
            (stop - end) as f64 / rate,
            (first.unwrap() as usize - end) as f64 / rate,
            tail.chunks(RATE as usize)
                .map(|v| db(v).round() as i32)
                .collect::<Vec<_>>()
        );
    }
}
fn gaze() {
    use compose::vau::{self, music::What};
    for n in [56, 66, 81, 86] {
        let page = vau::page("breakcore", n).unwrap();
        let song = vau::song("page", &page, vau::shelf).unwrap();
        let old = vau::song("page", &page, |b| {
            if b == "tremolo" {
                Some(include_str!("oldseam.vau").to_string())
            } else {
                vau::shelf(b)
            }
        })
        .unwrap();
        eprintln!("METER {n} {}", song.meter.to_f64());
        for (side, s) in [("old", &old), ("join", &song)] {
            for e in &s.music.events {
                match &e.what {
                    What::Stands(c) => {
                        eprintln!("CHORD {n} {side} {} {} {}", e.at.to_f64(), c.root, c.tones)
                    }
                    What::Note { pitch, .. }
                        if matches!(
                            e.part.as_deref(),
                            Some("lead" | "second" | "sky" | "bass" | "wall" | "held")
                        ) =>
                    {
                        eprintln!(
                            "NOTE {n} {side} {} {} {} {pitch}",
                            e.part.as_deref().unwrap(),
                            e.at.to_f64(),
                            e.len.to_f64()
                        )
                    }
                    _ => {}
                }
            }
        }
        let mut h = DefaultHasher::new();
        h.write(page.as_bytes());
        eprintln!("PAGE {n} {:016x}", h.finish());
        for (i, e) in song.music.events.iter().enumerate() {
            if matches!(e.part.as_deref(), Some("wall" | "held"))
                && let What::Note {
                    pitch,
                    vel,
                    joined,
                    short,
                    accent,
                    bend,
                    air,
                    ..
                } = &e.what
            {
                eprintln!(
                    "GAZE {n} {i} {} {} {} {pitch} {vel} {joined} {short} {accent} {bend} {air:?} {:?}",
                    e.part.as_deref().unwrap(),
                    e.at.to_f64(),
                    e.len.to_f64(),
                    e.pull
                );
            }
        }
    }
}
