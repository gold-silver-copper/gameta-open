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
fn one(id: &str, listen: bool, force: bool) -> Result<(), String> {
    let (g, k) = id.split_once(':').unwrap();
    let genre = g.replace('-', " ");
    let n = k.parse::<u64>().unwrap();
    let t = Instant::now();
    let page = if n >= 93000 {
        vau::page_as(&genre, "raggacore", n)?
    } else {
        vau::page(&genre, n)?
    };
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
    for (j, sec) in score.chart.sections.iter().enumerate() {
        let a = sec.span.from();
        let b = sec.span.to();
        println!(
            "SCENE {id} {j} {} {} {} {:?}",
            a.to_f64(),
            b.to_f64(),
            sec.name,
            sec.role
        );
        for player in &song.players {
            let name: &str = player.name.as_ref();
            let mut notes = DefaultHasher::new();
            let mut shape = DefaultHasher::new();
            let mut read = DefaultHasher::new();
            let mut count = 0;
            let mut heads = 0;
            let mut hits = 0;
            let mut dur = 0.;
            for e in song
                .music
                .events
                .iter()
                .filter(|e| e.part.as_deref() == Some(name) && e.at >= a && e.at < b)
            {
                let at = e.at.to_f64() - a.to_f64();
                match &e.what {
                    What::Note { pitch, vel, .. } => {
                        count += 1;
                        dur += e.len.to_f64();
                        notes.write(format!("{at:.7} {:?} {pitch:?} {vel:?}", e.len).as_bytes());
                        shape.write(format!("{at:.7} {:?}", e.len).as_bytes());
                    }
                    What::Read(r) => {
                        heads += 1;
                        dur += e.len.to_f64();
                        read.write(
                            format!(
                                "{at:.7} {:?} {:?} {:?} {:?}",
                                e.len,
                                r.cue,
                                r.how,
                                cache.get(&(std::rc::Rc::as_ptr(&r.reel) as usize))
                            )
                            .as_bytes(),
                        );
                    }
                    What::Hit { .. } => hits += 1,
                    _ => {}
                }
            }
            println!(
                "SECTION {id} {j} {name} {count} {heads} {hits} {dur:.5} {:016x} {:016x} {:016x}",
                notes.finish(),
                shape.finish(),
                read.finish()
            );
        }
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
    let bowed = bows(&score);
    println!("BOW {id} {bowed}");
    let mut ph = DefaultHasher::new();
    ph.write(page.as_bytes());
    println!("PAGE {id} {style} 0 {:016x}", ph.finish());
    if listen && (force || bowed > 0) {
        audio(id, &score)?;
    }
    Ok(())
}
fn audio(id: &str, score: &Score) -> Result<(), String> {
    let t = Instant::now();
    let s = lower::lower(score).map_err(|e| e.0)?;
    let rate = lower::RATE;
    let late = s.latency() as usize;
    let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), rate as f32);
    let r = rate as usize;
    let (mut h, e) = Host::new(&Config {
        rate,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    })
    .map_err(|e| format!("{e:?}"))?;
    h.seek_at(&s, EngineFrame(0), SongFrame(0))
        .map_err(|e| format!("{e:?}"))?;
    let mut render = Render::new(e);
    let lower_ms = t.elapsed().as_secs_f64() * 1000.;
    let mut x = vec![0.; (late + end + 6 * r).div_ceil(Q) * Q * 2];
    let mut times = Vec::with_capacity(x.len() / 2 / Q);
    for block in x.chunks_exact_mut(2 * Q) {
        let start = Instant::now();
        render.pull(block, 2);
        times.push(start.elapsed().as_nanos() as u64);
    }
    let stats = h.read().ok_or("no mixer reading")?;
    let steals = stats.steals;
    let x = &mut x[late * 2..];
    let (mut run, mut gap, mut at, mut loud) = (0usize, 0usize, 0usize, 0usize);
    for (i, p) in x.chunks_exact_mut(2).enumerate() {
        if p.iter().any(|v| !v.is_finite()) {
            return Err("non-finite".into());
        }
        let a = p[0].abs().max(p[1].abs());
        if a > 0.001 {
            loud = i;
        }
        if i < end {
            if a > 0.0001 {
                run = 0
            } else {
                run += 1;
                if run > gap {
                    gap = run;
                    at = i + 1 - gap;
                }
            }
        }
        let fade = (6. - i.saturating_sub(end) as f32 / rate as f32).clamp(0., 1.);
        for v in p {
            *v *= fade;
        }
    }
    let stop = (loud + r / 2).clamp(end + 3 * r / 2, end + 6 * r);
    let y = &x[..stop * 2];
    let rms = |a: &[f32]| {
        10. * (a.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / a.len() as f64)
            .max(1e-15)
            .log10()
    };
    for (j, sec) in score.chart.sections.iter().enumerate() {
        let at = |bar| 2 * measure::frame(bar, score.chart.bpm.get(), rate as f32);
        let out = &y[at(sec.span.from().to_f64())..at(sec.span.to().to_f64())];
        println!("RMS {id} {j} {:.3}", rms(out));
    }
    let avg = |a: &[u64]| a.iter().sum::<u64>() as f64 / a.len() as f64 / 1000.;
    let window = times.chunks_exact(128).map(avg).fold(0., f64::max);
    times.sort_unstable();
    let tail = &times[times.len() * 99 / 100..];
    println!(
        "AUD {id} {steals} {:.3} {:.3} {:.4} {:.4} {:.4} {:.3} {lower_ms:.3} {:.2} {:.2} {:.2} {:.2} {:.2} {} {} {}",
        dsp::measure::loudness(y, rate as f32),
        20. * dsp::measure::true_peak(y).max(1e-9).log10(),
        gap as f64 / r as f64,
        at as f64 / r as f64,
        (stop - end) as f64 / r as f64,
        rms(&y[y.len() - r / 25..]),
        avg(&times),
        tail[0] as f64 / 1000.,
        avg(tail),
        window,
        times[times.len() - 1] as f64 / 1000.,
        s.pools().iter().sum::<usize>(),
        Q,
        rate
    );
    Ok(())
}
fn main() {
    let mut args = std::env::args().skip(1);
    let jobs = args.next().unwrap().parse::<usize>().unwrap();
    let scope = args.next().unwrap();
    if scope == "signatures" {
        signatures();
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
                        match std::panic::catch_unwind(|| {
                            one(id, selected.contains(id), scope == "compare")
                        }) {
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
fn bows(score: &Score) -> usize {
    use compose::pattern::tower::cello::PerformedCello;
    score
        .parts()
        .iter()
        .map(|(_, part)| match part {
            Part::Voiced { voice, .. } => usize::from(voice.any().is::<PerformedCello>()),
            Part::Tape { tape, .. } => tape
                .take
                .players
                .iter()
                .filter(|v| v.any().is::<PerformedCello>())
                .count(),
            _ => 0,
        })
        .sum()
}
fn signatures() {
    for genre in vau::GENRES {
        for n in 0..100 {
            let id = format!("{}:{n}", genre.replace(' ', "-"));
            let page = vau::page(genre, n).unwrap();
            let (s, _) = vau::score("page", &page, vau::shelf).unwrap();
            let mut h = DefaultHasher::new();
            h.write(format!("{s:?}").as_bytes());
            let mut ph = DefaultHasher::new();
            ph.write(page.as_bytes());
            println!("SIGN {id} {:016x} {:016x}", h.finish(), ph.finish());
        }
    }
}
