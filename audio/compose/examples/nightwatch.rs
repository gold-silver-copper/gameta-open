use ::synth::{
    mixer::{Config, Host, Render},
    song::{EngineFrame, Q, SongFrame},
};
use compose::{
    pattern::{
        lower, measure,
        score::{Part, Score},
    },
    vau::{
        self,
        music::{Music, What},
    },
};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hasher},
    time::Instant,
};

// Fingerprint just the music, not the source locations or players' patches.
fn tape(m: &Music, cache: &mut HashMap<usize, u64>) -> u64 {
    let mut h = DefaultHasher::new();
    for e in &m.events {
        match &e.what {
            What::Read(r) => {
                let key = std::rc::Rc::as_ptr(&r.reel) as usize;
                let hash = if let Some(&a) = cache.get(&key) {
                    a
                } else {
                    let a = tape(&r.reel.music, cache);
                    cache.insert(key, a);
                    a
                };
                h.write(
                    format!(
                        "{:?}",
                        (
                            hash,
                            r.cue,
                            r.from,
                            r.speed,
                            r.cents,
                            r.how.clone(),
                            r.whole,
                            r.into,
                            r.back
                        )
                    )
                    .as_bytes(),
                );
            }
            What::Note {
                pitch,
                vel,
                joined,
                short,
                accent,
                bend,
                ..
            } => h.write(format!("{:?}", (pitch, vel, joined, short, accent, bend)).as_bytes()),
            What::Hit {
                drum, vel, tune, ..
            } => h.write(format!("{:?}", (drum, vel, tune)).as_bytes()),
            What::Sweep { .. } => h.write(format!("{:?}", e.what).as_bytes()),
            _ => continue,
        }
        h.write(format!("{:?}", (&e.part, e.at, e.len)).as_bytes());
    }
    h.finish()
}
fn peak(x: &mut [(i64, i32)]) -> i32 {
    x.sort_unstable();
    let mut n = 0;
    x.iter()
        .map(|&(_, k)| {
            n += k;
            n
        })
        .max()
        .unwrap_or(0)
}
fn one(id: &str, listen: bool) -> Result<(), String> {
    let (g, k) = id.split_once(':').unwrap();
    let genre = g.replace('-', " ");
    let n = k.parse::<u64>().unwrap();
    let t = Instant::now();
    let page = vau::page(&genre, n)?;
    let page_ms = t.elapsed().as_secs_f64() * 1000.;
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
    let ms = t.elapsed().as_secs_f64() * 1000.;
    for msg in said {
        println!("WARN {id} {msg}");
    }
    let style = page
        .split_once("(style ")
        .and_then(|(_, s)| s.split_once(')'))
        .map_or("?", |(s, _)| s);
    let mut spans = Vec::new();
    let mut sections = DefaultHasher::new();
    let mut chords = DefaultHasher::new();
    for e in &song.music.events {
        match &e.what {
            What::Section { role, .. } => {
                sections.write(format!("{:?}", (e.at, e.len, role)).as_bytes())
            }
            What::Stands(_) => chords.write(format!("{:?}", (e.at, &e.what)).as_bytes()),
            What::Note { .. } | What::Hit { .. } | What::Read(_) | What::Sweep { .. } => {
                let a = e.at.to_f64();
                spans.push((a, a + e.len.to_f64()));
            }
            _ => {}
        }
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut end, mut gap, mut locate) = (0f64, 0f64, 0f64);
    for (a, b) in spans {
        if a - end > gap {
            gap = a - end;
            locate = end;
        }
        end = end.max(b);
    }
    let mut cache = HashMap::new();
    let music = tape(&song.music, &mut cache);
    for p in &song.players {
        let name: &str = p.name.as_ref();
        let instr = page
            .split_once("(players")
            .and_then(|(_, s)| s.split_once(&format!("({name} ")))
            .and_then(|(_, s)| s.split_whitespace().next())
            .unwrap_or("?");
        let mut notes = DefaultHasher::new();
        let mut accent = DefaultHasher::new();
        let mut drums = DefaultHasher::new();
        let mut reads = DefaultHasher::new();
        let mut count = 0;
        let mut hits = 0;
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
                    joined,
                    short,
                    accent: a,
                    bend,
                    ..
                } => {
                    count += 1;
                    notes.write(format!("{:?}", (e.at, e.len, pitch)).as_bytes());
                    accent.write(format!("{:?}", (vel, joined, short, a, bend)).as_bytes());
                }
                What::Hit {
                    drum, vel, tune, ..
                } => {
                    hits += 1;
                    drums.write(format!("{:?}", (e.at, e.len, drum, vel, tune)).as_bytes());
                }
                What::Read(r) => reads.write(
                    format!(
                        "{:?}",
                        (
                            e.at,
                            e.len,
                            r.cue,
                            r.from,
                            r.speed,
                            r.cents,
                            &r.how,
                            r.whole,
                            r.into,
                            r.back,
                            cache.get(&(std::rc::Rc::as_ptr(&r.reel) as usize))
                        )
                    )
                    .as_bytes(),
                ),
                _ => {}
            }
        }
        println!(
            "ROW {id} {name} {instr} {count} {hits} {:016x} {:016x} {:016x} {:016x}",
            notes.finish(),
            accent.finish(),
            drums.finish(),
            reads.finish()
        );
    }
    let mut all = Vec::new();
    let mut guitars = 0;
    for (who, part) in score.parts() {
        let mut edges = Vec::new();
        let mut add = |a: f64, l: f64, w: i32| {
            edges.push(((a * 1e8).round() as i64, w));
            edges.push((((a + l) * 1e8).round() as i64, -w));
        };
        match part {
            Part::Voiced { voice, .. } => {
                for (a, l, _) in voice.placed() {
                    add(a.to_f64(), l.to_f64(), 1)
                }
            }
            Part::Guitars(x) => {
                guitars += x.takes as usize;
                for n in &x.notes {
                    add(n.at.to_f64(), n.len.to_f64(), x.takes as i32)
                }
            }
            Part::Pads(x) => {
                for n in &x.notes {
                    add(n.at.to_f64(), n.len.to_f64(), 1)
                }
            }
            Part::Wobble(x) => {
                for n in &x.notes {
                    add(n.at.to_f64(), n.len.to_f64(), 1)
                }
            }
            Part::Tape { .. } => continue,
        }
        let top = peak(&mut edges);
        println!(
            "PART {id} {} {} {top}",
            who.replace(' ', "_"),
            edges.len() / 2
        );
        all.extend(edges);
    }
    let bars = score.chart.end.to_f64();
    let bpm = score.chart.bpm.get();
    let sec = 240. / bpm as f64;
    println!(
        "SONG {id} {style} {bpm} {bars} {} {:016x} {:016x} {music:016x} {:.4} {:.4} {:.4} {} {guitars} {page_ms:.3} {ms:.3}",
        score.chart.sections.len(),
        sections.finish(),
        chords.finish(),
        locate,
        gap * sec,
        (bars - end) * sec,
        peak(&mut all)
    );
    if listen {
        bench(id, &score)?;
    }
    Ok(())
}
// Three body windows across each song; one second after each seek is warm-up.
fn bench(id: &str, score: &Score) -> Result<(), String> {
    let t = Instant::now();
    let s = lower::lower(score).map_err(|e| e.0)?;
    let rate = lower::RATE;
    let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), rate as f32);
    let r = rate as usize;
    let cfg = Config {
        rate,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    };
    let lower_ms = t.elapsed().as_secs_f64() * 1000.;
    let mut times = Vec::with_capacity(48 * r / Q);
    let mut block = [0f32; 2 * Q];
    let mut worst_debt = 0i64;
    let budget = (Q * 1_000_000_000 / r) as i64;
    for k in [1, 2, 3] {
        let (mut h, e) = Host::new(&cfg).map_err(|e| format!("{e:?}"))?;
        let from = (end * k / 4).saturating_sub(8 * r);
        h.seek_at(&s, EngineFrame(0), SongFrame(from as u64))
            .map_err(|e| format!("{e:?}"))?;
        let mut render = Render::new(e);
        for _ in 0..r / Q {
            render.pull(&mut block, 2);
        }
        let mut debt = 0i64;
        for _ in 0..15 * r / Q {
            let t = Instant::now();
            render.pull(&mut block, 2);
            let nanos = t.elapsed().as_nanos() as i64;
            times.push(nanos);
            debt = (debt + nanos - budget).max(0);
            worst_debt = worst_debt.max(debt);
        }
        let stats = h.read().ok_or("no reading")?;
        if stats.faults != 0 || stats.refused != 0 {
            return Err(format!("faults={} refused={}", stats.faults, stats.refused));
        }
    }
    let avg = |a: &[i64]| a.iter().sum::<i64>() as f64 / a.len() as f64 / 1000.;
    times.sort_unstable();
    let tail = &times[times.len() * 99 / 100..];
    println!(
        "BENCH {id} {} {lower_ms:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {Q} {rate}",
        times.len(),
        avg(&times),
        tail[0] as f64 / 1000.,
        avg(tail),
        times[times.len() - 1] as f64 / 1000.,
        worst_debt as f64 / 1e6
    );
    Ok(())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let jobs = args.next().unwrap().parse::<usize>().unwrap();
    let scope = args.next().unwrap();
    if scope == "pages" {
        let genre = vau::GENRES[jobs];
        for n in 0..100 {
            let t = Instant::now();
            let page = vau::page(genre, n).unwrap();
            let write = t.elapsed().as_nanos();
            let t = Instant::now();
            let style = vau::style(genre, n).unwrap();
            let lookup = t.elapsed().as_nanos();
            let mut hash = DefaultHasher::new();
            hash.write(page.as_bytes());
            println!(
                "PAGE {}:{n} {style} {write} {lookup} {:016x}",
                genre.replace(' ', "-"),
                hash.finish()
            );
        }
        return;
    }
    let selected = args.collect::<Vec<_>>();
    let list = if scope == "all" {
        (0..100)
            .flat_map(|k| vau::GENRES.map(|g| format!("{}:{k}", g.replace(' ', "-"))))
            .collect()
    } else {
        selected.clone()
    };
    println!(
        "BEGIN {} {jobs} {:?}",
        list.len(),
        std::thread::available_parallelism()
    );
    let start = Instant::now();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..jobs {
            std::thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(s, || {
                    while let Some(id) =
                        list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        match std::panic::catch_unwind(|| one(id, selected.contains(id))) {
                            Ok(Ok(())) => {}
                            Ok(Err(e)) => println!("FAIL {id} {e}"),
                            Err(_) => println!("FAIL {id} panic"),
                        }
                    }
                })
                .unwrap();
        }
    });
    println!("DONE {:.3}", start.elapsed().as_secs_f64());
}
