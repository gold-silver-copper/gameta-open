//! Scratch, never joined: the demos' sheets as they are now. `list PIECE..` a number and
//! the loudness of each seat, `jump PIECE..`.
use engine::Demo;
use engine::music::{SR, Score, length, render_sheet};
use std::time::Instant;
use synth::mixer::{Config, Host, Render};
use synth::sheet::{Player, Sheet, Sound, Who};
use synth::song::{EngineFrame, Q, Song, SongFrame};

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

fn row(p: &Player) -> &'static str {
    match &p.who {
        Who::Row(r) => r,
        Who::Own(_) => "own",
    }
}

/// How loud `x` (both sides) is in each of the listener's bands (dB), how much louder a
/// note is at its start than a fifth of a second on, and its sides against its middle.
fn ear(x: &[f32]) -> ([f32; 6], f32, f32) {
    const EDGES: [(f32, f32); 6] = [
        (20.0, 55.0),
        (55.0, 105.0),
        (105.0, 260.0),
        (300.0, 600.0),
        (900.0, 3_000.0),
        (3_500.0, 10_000.0),
    ];
    let mono: Vec<f32> = x.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let sides: Vec<f32> = x.chunks(2).map(|f| 0.5 * (f[0] - f[1])).collect();
    // (Two one-pole pairs a side of the band: gentle, and the same for all.)
    let bands = EDGES.map(|(lo, hi)| {
        let k = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SR).exp();
        let (a, b) = (k(lo), k(hi));
        let mut s = [0.0f32; 6];
        let y: Vec<f32> = mono
            .iter()
            .map(|&v| {
                let mut v = v;
                for z in &mut s[..3] {
                    *z += a * (v - *z);
                    v -= *z;
                }
                for z in &mut s[3..] {
                    *z += b * (v - *z);
                    v = *z;
                }
                v
            })
            .collect();
        db(rms(&y))
    });
    let step: Vec<f32> = mono.chunks(882).map(rms).collect();
    let mut hits: Vec<f32> = (2..step.len().saturating_sub(12))
        .filter(|&i| step[i] > 2.0 * step[i - 2] && step[i] > 1e-3)
        .map(|i| db(step[i].max(step[i + 1])) - db(step[i + 10]))
        .collect();
    hits.sort_by(f32::total_cmp);
    (
        bands,
        hits.get(hits.len() / 2).copied().unwrap_or(0.0),
        db(rms(&sides)) - db(rms(&mono)),
    )
}

/// The bands the listener judged by.
const FINE: [(f32, f32); 7] = [
    (25.0, 60.0),
    (60.0, 105.0),
    (105.0, 160.0),
    (160.0, 260.0),
    (260.0, 600.0),
    (1_000.0, 3_200.0),
    (3_200.0, 8_000.0),
];

/// `x` (both sides) in each of [`FINE`], three poles a side.
fn fine(x: &[f32]) -> [Vec<f32>; 7] {
    let mono: Vec<f32> = x.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    FINE.map(|(lo, hi)| {
        let k = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SR).exp();
        let (a, b) = (k(lo * 0.7), k(hi * 1.4));
        let mut s = [0.0f32; 6];
        mono.iter()
            .map(|&v| {
                let mut v = v;
                for z in &mut s[..3] {
                    *z += a * (v - *z);
                    v -= *z;
                }
                for z in &mut s[3..] {
                    *z += b * (v - *z);
                    v = *z;
                }
                v
            })
            .collect()
    })
}

/// How a row's loudness goes with its touch: the power of `loud` it is as loud as.
fn power(row: &'static str, pitch: f32) -> f32 {
    let at = |loud: f32| {
        let note = synth::sheet::Note {
            at: 0,
            len: 2 * synth::sheet::TICKS,
            sound: Sound::Pitch(pitch),
            loud,
        };
        let bus = synth::sheet::Bus {
            tape: 0.0,
            echo: 0.0,
            level: 1.0,
        };
        let one =
            synth::sheet::build_sheet(60.0, bus, &[(1, "one", row, 0.0, 0.0, 0.3)], |_| vec![note]);
        db(rms(&render_sheet(&one, 0.0, 2.0)))
    };
    (at(0.8) - at(0.3)) / (db(0.8) - db(0.3))
}

/// Players together in one seat (row, semitones, dB under the first), against BEFORE in
/// the listener's bands and passages.
fn close(name: &str, score: &'static dyn Score) {
    type Mix = &'static [(&'static str, f32, f32)];
    const FLOOR: &[Mix] = &[
        &[("sub", 0.0, 0.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -10.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -13.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -16.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -19.0)],
        &[("sub", 0.0, 0.0), ("organ pedal", 0.0, -3.0)],
        &[("sub", 0.0, 0.0), ("organ pedal", 0.0, -6.0)],
        &[("organ pedal", 0.0, 0.0)],
        &[
            ("sub", 0.0, 0.0),
            ("sub", 12.0, -13.0),
            ("sub", 19.0, -18.0),
        ],
        &[("sub", 0.0, 0.0), ("clarinet", 12.0, -20.0)],
    ];
    const EARTH: &[Mix] = &[
        &[("sub", 0.0, 0.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -10.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -13.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -16.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -19.0)],
        &[
            ("sub", 0.0, 0.0),
            ("sub", 12.0, -13.0),
            ("sub", 19.0, -18.0),
        ],
        &[
            ("sub", 0.0, 0.0),
            ("sub", 12.0, -16.0),
            ("sub", 19.0, -20.0),
        ],
    ];
    const PULSE: &[Mix] = &[
        &[("sub", 0.0, 0.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -10.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -13.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -16.0)],
        &[("sub", 0.0, 0.0), ("sub", 12.0, -19.0)],
        &[("sub", 0.0, 0.0), ("fm bass", 12.0, -9.0)],
        &[("sub", 0.0, 0.0), ("fm bass", 12.0, -6.0)],
        &[
            ("sub", 0.0, 0.0),
            ("sub", 12.0, -13.0),
            ("sub", 19.0, -18.0),
        ],
        &[
            ("sub", 0.0, 0.0),
            ("sub", 12.0, -13.0),
            ("fm bass", 12.0, -12.0),
        ],
    ];
    const LINE: &[Mix] = &[
        &[("synth lead", 0.0, 0.0)],
        &[("synth lead", 0.0, 0.0), ("synth lead", -12.0, -3.0)],
        &[("synth lead", 0.0, 0.0), ("synth lead", -12.0, -6.0)],
        &[("synth lead", 0.0, 0.0), ("synth lead", -12.0, -9.0)],
        &[("synth lead", 0.0, 0.0), ("square lead", -12.0, -6.0)],
        &[("synth lead", 0.0, 0.0), ("square lead", -12.0, -9.0)],
        &[("synth lead", 0.0, 0.0), ("square lead", -12.0, -12.0)],
        &[("square lead", 0.0, 0.0)],
        &[("square lead", 0.0, 0.0), ("synth lead", -12.0, -12.0)],
        &[("harmonica", 0.0, 0.0), ("harmonica", -12.0, -6.0)],
        &[("synth lead", 0.0, 0.0), ("clarinet", -12.0, -6.0)],
        &[("synth lead", 0.0, 0.0), ("clarinet", -12.0, -9.0)],
    ];
    type Seats = &'static [(
        &'static str,
        &'static str,
        f32,
        f32,
        &'static [Mix],
        &'static [(u32, u32)],
    )];
    let seats: Seats = match name {
        "tserkva" => &[(
            "sub",
            "subbass",
            0.42,
            0.0,
            FLOOR,
            &[(0, 30), (30, 75), (80, 100), (120, 140), (160, 200)],
        )],
        "inside" => &[(
            "sub",
            "subbass",
            0.55,
            0.0,
            EARTH,
            &[
                (0, 40),
                (108, 134),
                (134, 136),
                (136, 144),
                (144, 146),
                (146, 153),
                (155, 220),
            ],
        )],
        "signal" => &[
            (
                "sub",
                "subbass",
                0.62,
                0.0,
                PULSE,
                &[(0, 30), (30, 75), (75, 140), (160, 210)],
            ),
            (
                "synth",
                "saw lead",
                0.436,
                0.0,
                LINE,
                &[(140, 160), (180, 200), (200, 212)],
            ),
        ],
        "voyagers" => &[(
            "synth",
            "saw lead",
            0.611,
            0.0,
            LINE,
            &[(156, 188), (188, 200), (200, 212), (212, 224), (224, 232)],
        )],
        _ => &[],
    };
    let sheet = score.sheet();
    for &(seat, was, level, up0, mixes, windows) in seats {
        let Some(p) = sheet.players.iter().find(|p| p.name == seat) else {
            continue;
        };
        let render = |mix: &[(&'static str, f32, f32, f32)]| {
            let mut one = sheet.only(p.id);
            let first = one.players.remove(0);
            for (k, &(row, up, level, by)) in mix.iter().enumerate() {
                let mut q = first.clone();
                q.id = 900 + k as u64;
                q.who = Who::Row(row);
                q.level = level;
                q.ride.clear();
                for n in &mut q.notes {
                    if let Sound::Pitch(x) = &mut n.sound {
                        *x += up0 + up;
                    }
                }
                one.players.push(q);
                if by.abs() > 0.05 {
                    one.swell(900 + k as u64, by);
                }
            }
            render_sheet(&one, 0.0, length(score))
        };
        let loud = |x: &[f32]| {
            let mut d: Vec<f32> = x
                .chunks(8820)
                .map(|c| db(rms(c)))
                .filter(|d| *d > -70.0)
                .collect();
            d.sort_by(f32::total_cmp);
            d.get(d.len() * 7 / 10).copied().unwrap_or(-99.0)
        };
        let Some(Sound::Pitch(mid)) = p.notes.first().map(|n| n.sound) else {
            continue;
        };
        let mid = mid + up0;
        let slope = power(was, mid);
        let old = render(&[(was, 0.0, db(level), 0.0)]);
        let (l0, f0) = (loud(&old), fine(&old));
        let cut = |x: &[f32], (a, b): (u32, u32), ch: usize| {
            let at = |s: u32| ((s as f32 * SR) as usize * ch).min(x.len());
            db(rms(&x[at(a)..at(b)]))
        };
        let side = |x: &[f32]| ear(x).2;
        println!(
            "CLOSE {name} {seat} before {was}: {l0:.1} dB, touch {slope:.2}, sides {:.1}",
            side(&old)
        );
        for mix in mixes {
            let mut set: Vec<(&'static str, f32, f32, f32)> = mix
                .iter()
                .map(|&(row, up, under)| {
                    let by = slope - power(row, mid + up);
                    let own = loud(&render(&[(row, up, 0.0, by)]));
                    (row, up, l0 - own + under, by)
                })
                .collect();
            let over = loud(&render(&set)) - l0;
            for s in &mut set {
                s.2 -= over;
            }
            let x = render(&set);
            let f = fine(&x);
            let said: Vec<String> = set
                .iter()
                .map(|s| {
                    format!(
                        "{} {:+.0} x{:.3} swell {:.2}",
                        s.0,
                        s.1,
                        10f32.powf(s.2 / 20.0),
                        s.3
                    )
                })
                .collect();
            println!(
                "CLOSE {name} {seat} = {} | sides {:.1}",
                said.join(" & "),
                side(&x)
            );
            for &w in windows {
                let bands: Vec<String> = f
                    .iter()
                    .zip(&f0)
                    .map(|(a, b)| format!("{:+5.1}", cut(a, w, 1) - cut(b, w, 1)))
                    .collect();
                // (How far a second is from the passage's own difference, at most, 60 to 260 Hz.)
                let low = |f: &[Vec<f32>; 7], s: (u32, u32)| {
                    db((1..4)
                        .map(|k| 10f32.powf(cut(&f[k], s, 1) / 10.0))
                        .sum::<f32>()
                        .sqrt())
                };
                let mean = low(&f, w) - low(&f0, w);
                let wobble = (w.0..w.1)
                    .filter(|&s| low(&f0, (s, s + 1)) > low(&f0, w) - 12.0)
                    .map(|s| (low(&f, (s, s + 1)) - low(&f0, (s, s + 1)) - mean).abs())
                    .fold(0.0, f32::max);
                println!(
                    "CLOSE    {:>3}-{:<3} all {:+5.1} | {} | wobble {wobble:.1}",
                    w.0,
                    w.1,
                    cut(&x, w, 2) - cut(&old, w, 2),
                    bands.join(" ")
                );
            }
        }
    }
}

/// How loud each of these is, struck from soft to hard (dB under its hardest).
fn touch() {
    for (row, pitch) in [
        ("subbass", 38.0),
        ("organ pedal", 38.0),
        ("double bass", 38.0),
        ("tuba", 38.0),
        ("picked bass", 33.0),
        ("saw lead", 78.0),
        ("harmonica", 66.0),
        ("cello", 66.0),
        ("pluck", 80.0),
        ("music box", 80.0),
    ] {
        let at = |loud: f32| {
            let note = synth::sheet::Note {
                at: 0,
                len: 2 * synth::sheet::TICKS,
                sound: Sound::Pitch(pitch),
                loud,
            };
            let bus = synth::sheet::Bus {
                tape: 0.0,
                echo: 0.0,
                level: 1.0,
            };
            let one =
                synth::sheet::build_sheet(60.0, bus, &[(1, "one", row, 0.0, 0.0, 0.3)], |_| {
                    vec![note]
                });
            db(rms(&render_sheet(&one, 0.0, 2.0)))
        };
        let top = at(1.0);
        println!(
            "TOUCH {row:<12} {}",
            [0.1, 0.2, 0.35, 0.5, 0.7, 0.85]
                .map(|l| format!("{l:.2}: {:+.1}", at(l) - top))
                .join("  ")
        );
    }
}

/// Each new seat against BEFORE, ten seconds at a time.
fn sections(name: &str, score: &'static dyn Score) {
    let seats: &[(&str, &'static str, f32, f32)] = match name {
        "galdr" => &[("sub", "subbass", 0.0, 0.5)],
        "inside" => &[("sub", "subbass", 0.0, 0.55)],
        "tserkva" => &[("sub", "subbass", 0.0, 0.42)],
        "weather" => &[("bass", "subbass", 0.0, 0.55)],
        "signal" => &[
            ("sub", "subbass", 0.0, 0.62),
            ("synth", "saw lead", 12.0, 0.3),
        ],
        "voyagers" => &[("synth", "saw lead", 12.0, 0.42)],
        "watershed" => &[("harp", "pluck", 0.0, 0.45)],
        _ => &[],
    };
    let sheet = score.sheet();
    for &(seat, was, up, level) in seats {
        let Some(p) = sheet.players.iter().find(|p| p.name == seat) else {
            continue;
        };
        let now = render_sheet(&sheet.only(p.id), 0.0, length(score));
        let mut one = sheet.only(p.id);
        for q in &mut one.players {
            q.who = Who::Row(was);
            q.level = db(level);
            q.ride.clear();
            for n in &mut q.notes {
                if name == "watershed" {
                    n.len /= 4;
                }
                if let Sound::Pitch(x) = &mut n.sound {
                    *x += up;
                }
            }
        }
        let old = render_sheet(&one, 0.0, length(score));
        let d: Vec<(f32, String)> = now
            .chunks(882_000)
            .zip(old.chunks(882_000))
            .map(|(a, b)| (db(rms(a)), db(rms(b))))
            .map(|(a, b)| {
                if b < -65.0 {
                    (0.0, "--".into())
                } else {
                    (a - b, format!("{:+.0}", a - b))
                }
            })
            .collect();
        let mut m: Vec<f32> = d.iter().filter(|x| x.1 != "--").map(|x| x.0).collect();
        m.sort_by(f32::total_cmp);
        println!(
            "SECTIONS {name} {seat}: middle {:+.1} | {}",
            m.get(m.len() / 2).copied().unwrap_or(0.0),
            d.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" ")
        );
    }
}

/// Who could sit in the seats the law emptied: each at the loudness of BEFORE, in the
/// listener's bands against it.
fn tries(name: &str, score: &'static dyn Score) {
    const LOW: &[(&str, f32)] = &[
        ("organ pedal", 0.0),
        ("bowed low", 0.0),
        ("double bass", 0.0),
        ("tuba", 0.0),
        ("long 808", 0.0),
        ("upright", 0.0),
        ("bassgtr", 0.0),
        ("sub", 0.0),
    ];
    const PULSE: &[(&str, f32)] = &[
        ("long 808", 0.0),
        ("808 bass", 0.0),
        ("bass", 0.0),
        ("picked bass", 0.0),
        ("bassgtr", 0.0),
        ("fm bass", 12.0),
        ("reese bass", 0.0),
    ];
    const LINE: &[(&str, f32)] = &[
        ("clarinet", -12.0),
        ("epiano", -12.0),
        ("horn", -12.0),
        ("accordion", -12.0),
        ("harmonica", -12.0),
        ("viola", -12.0),
        ("organ pads", -12.0),
        ("square lead", -12.0),
    ];
    const LONE: &[(&str, f32)] = &[
        ("cello", -12.0),
        ("viola", -12.0),
        ("violin", -12.0),
        ("erhu", -12.0),
        ("horn", -12.0),
        ("trombone", -12.0),
        ("bandoneon", -12.0),
        ("harmonica", -12.0),
        ("theremin", -12.0),
    ];
    const ROLL: &[(&str, f32)] = &[
        ("vibes", -12.0),
        ("koto", -12.0),
        ("music box", 0.0),
        ("steel pan", -12.0),
        ("epiano", 0.0),
        ("harpsichord", -12.0),
        ("marimba", -12.0),
    ];
    let seats: &[(&str, &str, &[(&'static str, f32)])] = match name {
        "galdr" | "tserkva" | "inside" => &[("sub", "subbass", LOW)],
        "weather" => &[("bass", "subbass", LOW)],
        "signal" => &[("sub", "subbass", PULSE), ("synth", "saw lead", LINE)],
        "voyagers" => &[("synth", "saw lead", LONE)],
        "watershed" => &[("harp", "pluck", ROLL)],
        _ => &[],
    };
    let sheet = score.sheet();
    for &(seat, was, who) in seats {
        let Some(p) = sheet.players.iter().find(|p| p.name == seat) else {
            continue;
        };
        let alone = |row: &'static str, up: f32, by: f32| {
            let mut one = sheet.only(p.id);
            for q in &mut one.players {
                q.who = Who::Row(row);
                q.level += by;
                for n in &mut q.notes {
                    if let Sound::Pitch(x) = &mut n.sound {
                        *x += up;
                    }
                }
            }
            render_sheet(&one, 0.0, length(score))
        };
        let loud = |x: &[f32]| {
            let mut d: Vec<f32> = x
                .chunks(8820)
                .map(|c| db(rms(c)))
                .filter(|d| *d > -70.0)
                .collect();
            d.sort_by(f32::total_cmp);
            d.get(d.len() * 7 / 10).copied().unwrap_or(-99.0)
        };
        // (BEFORE's levels, of when it sat there.)
        let old = match (name, seat) {
            ("signal", "synth") => -4.4,
            ("voyagers", _) => -2.2,
            ("watershed", _) => 1.9,
            _ => 0.0,
        };
        let before = alone(was, 0.0, old);
        let (l0, (b0, a0, w0)) = (loud(&before), ear(&before));
        println!(
            "TRY {name} {seat} before {was:<12} {l0:6.1} dB | bands {} | attack {a0:+.1} | sides {w0:.1}",
            b0.map(|x| format!("{x:6.1}")).join(" ")
        );
        for &(row, up) in who {
            let by = l0 - loud(&alone(row, up, 0.0));
            let x = alone(row, up, by);
            let (b, a, w) = ear(&x);
            let d: Vec<String> = b
                .iter()
                .zip(b0)
                .map(|(x, y)| format!("{:+6.1}", x - y))
                .collect();
            println!(
                "TRY {name} {seat}        {row:<12} {up:+.0} by {by:+5.1} dB | bands {} | attack {a:+.1} | sides {w:.1}",
                d.join(" ")
            );
        }
    }
}

/// Each changed seat with its old row and its new, over the whole piece alone.
fn seats(name: &str, score: &'static dyn Score) {
    let sheet = score.sheet();
    for p in &sheet.players {
        let was = match (name, p.name) {
            ("weather", "bass") | ("galdr" | "tserkva" | "inside" | "signal", "sub") => "subbass",
            ("watershed", "harp") => "pluck",
            ("signal" | "voyagers", "synth") => "saw lead",
            _ => continue,
        };
        let pitches = p.notes.iter().filter_map(|n| match n.sound {
            Sound::Pitch(x) => Some(x),
            Sound::Stroke(_) => None,
        });
        let (lo, hi) = pitches.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        let seconds = length(score);
        let loud = |r: &'static str| {
            let mut one = sheet.only(p.id);
            for q in &mut one.players {
                q.who = Who::Row(r);
            }
            let x = render_sheet(&one, 0.0, seconds);
            // (Of the tenths of a second in which it sounds.)
            let mut parts: Vec<f32> = x
                .chunks(8820)
                .map(|c| db(rms(c)))
                .filter(|d| *d > -70.0)
                .collect();
            parts.sort_by(f32::total_cmp);
            let at = |q: f32| {
                parts
                    .get((q * parts.len() as f32) as usize)
                    .copied()
                    .unwrap_or(-99.0)
            };
            (at(0.5), at(0.9))
        };
        let (a, b) = (loud(was), loud(row(p)));
        println!(
            "SEAT {name} {}: {was} {:.1} / {:.1} dB, {} {:.1} / {:.1} dB (middle / loud) | pitches {lo:.0} to {hi:.0}",
            p.name,
            a.0,
            a.1,
            row(p),
            b.0,
            b.1
        );
    }
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len().max(1) as f64).sqrt() as f32
}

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
        row(p),
        p.pan,
        send(p.room),
        send(p.echo)
    ));
    let mut notes = p.notes.clone();
    notes.sort_by_key(|n| n.at);
    for n in &notes {
        let said = match n.sound {
            Sound::Pitch(p) => format!("{p:.2}"),
            Sound::Stroke(w) => w.to_string(),
        };
        eat(format!("{} {} {said} {:.3}", n.at, n.len.max(1), n.loud));
    }
    h
}

fn list(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let sheet = score.sheet();
    sheet.song(SR as u32)?;
    println!("== {name}: {} players", sheet.players.len());
    let beat = length(score) / 3.0 * f64::from(sheet.bpm) / 60.0;
    for p in &sheet.players {
        let mut alone = sheet.only(p.id);
        for p in &mut alone.players {
            p.ride.clear();
        }
        let x = db(rms(&render_sheet(&alone, beat, 60.0)));
        println!(
            "   {:<14} {:<14} {:>5} notes {x:7.1} dB | {:016x} at {:.2} ride {}",
            p.name,
            row(p),
            p.notes.len(),
            print(p),
            p.level,
            p.ride.len()
        );
    }
    Ok(())
}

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

fn pull(r: &mut Render, blocks: usize) -> Vec<f32> {
    let mut out = vec![0.0; blocks * Q * 2];
    r.pull(&mut out, 2);
    out
}

fn jump(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let t = Instant::now();
    let sheet: Sheet = score.sheet();
    let written = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let song = sheet.song(SR as u32)?;
    let built = t.elapsed().as_secs_f64() * 1000.0;
    println!("BUILD {name:<12} sheet {written:.1} ms, song {built:.1} ms");
    let sr = f64::from(SR);
    let total = length(score);
    let (_h, mut straight) = start(&song, 0)?;
    let whole = pull(&mut straight, (total * sr) as usize / Q);
    let (mut host, mut live) = start(&song, 0)?;
    pull(&mut live, 700);
    let blocks = 4 * SR as usize / Q;
    let late = song.latency() as usize * 2;
    for part in [0.11, 0.713, 0.29, 0.52, 0.86] {
        let from = (total * part * sr) as usize / Q * Q;
        let t = Instant::now();
        host.drain();
        host.seek_at(&song, live.engine().now(), SongFrame(from as u64))
            .map_err(|e| format!("{e:?}"))?;
        let took = t.elapsed().as_secs_f64() * 1000.0;
        let b = pull(&mut live, blocks);
        let (_h, mut fresh) = start(&song, from as u64)?;
        let f = pull(&mut fresh, blocks);
        let off = b
            .iter()
            .zip(&f)
            .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        let against: Vec<String> = [(0.0, 0.1), (0.1, 0.5), (0.5, 1.0), (1.0, 2.0), (2.0, 3.9)]
            .iter()
            .map(|(p, q)| {
                let at = |s: f64| (s * sr) as usize * 2 + late;
                let is = b.get(at(*p)..at(*q)).unwrap_or(&[]);
                let was = whole
                    .get(from * 2 + at(*p)..from * 2 + at(*q))
                    .unwrap_or(&[]);
                format!("{:+.1}", db(rms(is)) - db(rms(was)))
            })
            .collect();
        println!(
            "JUMP {name:<12} to {:6.1} s in {took:.2} ms | dB against playing through at 0-.1-.5-1-2-4 s: {} | furthest from a fresh start {off:.6}",
            from as f64 / sr,
            against.join(" ")
        );
    }
    Ok(())
}

fn cost(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let t = Instant::now();
    let song = score.sheet().song(SR as u32)?;
    let built = t.elapsed().as_secs_f64() * 1000.0;
    let blocks = (length(score) * f64::from(SR)) as usize / 512;
    let mut best = (f64::MAX, f64::MAX);
    for _ in 0..2 {
        let (_h, mut r) = start(&song, 0)?;
        let mut buf = [0.0f32; 1024];
        let (mut all, mut slow) = (0.0f64, 0.0f64);
        for _ in 0..blocks {
            let t = Instant::now();
            r.pull(&mut buf, 2);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            all += ms;
            slow = slow.max(ms);
        }
        let a = all / (blocks as f64 * 512.0 / f64::from(SR));
        best = (best.0.min(a), best.1.min(slow));
    }
    println!(
        "COST {name:<12} {:6.1} ms a second, slowest 512 frames {:.2} ms, sheet and song in {built:.1} ms",
        best.0, best.1
    );
    Ok(())
}

fn drops(score: &'static dyn Score) {
    let second = |beats: f64| (beats * 0.5 * f64::from(SR)) as usize * 2;
    for by in [0.0, -0.5, -1.0, -1.5, -3.0] {
        for bar in [27u32, 47, 85] {
            let mut sheet = score.sheet();
            for p in &mut sheet.players {
                if ["darkpad", "air pads"].contains(&row(p)) {
                    p.level += by;
                }
            }
            let buf = render_sheet(&sheet, f64::from(bar) * 4.0, 2.5);
            let played = rms(buf.get(..second(3.0)).unwrap_or(&[]));
            let drop = rms(buf.get(second(4.0)..).unwrap_or(&[]));
            println!(
                "DROP new, pads {by:+.1} dB, bar {bar}: {played:.4} then {drop:.4}, {:.3}",
                drop / played
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("list");
    let asked = args.get(1..).unwrap_or(&[]);
    if mode == "sections" {
        touch();
    }
    for (name, score) in pieces() {
        if asked.is_empty() || asked.iter().any(|a| a == name) {
            let done = match mode {
                "close" => {
                    close(name, score);
                    Ok(())
                }
                "sections" => {
                    sections(name, score);
                    Ok(())
                }
                "try" => {
                    tries(name, score);
                    Ok(())
                }
                "seats" => {
                    seats(name, score);
                    Ok(())
                }
                "jump" => jump(name, score),
                "wav" => engine::music::write_wav(score, &format!("{name}-new.wav")),
                "drop" => {
                    drops(score);
                    Ok(())
                }
                "cost" => cost(name, score),
                _ => list(name, score),
            };
            if let Err(e) = done {
                println!("REFUSED {name}: {e}");
            }
        }
    }
}
