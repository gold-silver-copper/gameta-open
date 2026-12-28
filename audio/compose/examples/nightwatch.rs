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
    if !listen {
        let t = Instant::now();
        let piece = vau::piece(&genre, n)?;
        let elapsed = t.elapsed().as_secs_f64() * 1000.;
        println!("WRITE {id} {elapsed:.4}");
        drop(piece);
    }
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
    let mut ph = DefaultHasher::new();
    ph.write(page.as_bytes());
    println!("PAGE {id} {style} {:016x}", ph.finish());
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
    let mut recorded = std::collections::BTreeSet::new();
    let mut seen = std::collections::HashSet::new();
    let mut pending = vec![&song.music];
    while let Some(m) = pending.pop() {
        for e in &m.events {
            if let What::Read(r) = &e.what {
                if seen.insert(std::rc::Rc::as_ptr(&r.reel)) {
                    let reel = &r.reel.music;
                    recorded.extend(reel.events.iter().filter_map(|event| event.part.clone()));
                    pending.push(reel);
                }
            }
        }
    }
    for p in &song.players {
        let name: &str = p.name.as_ref();
        let instr = page
            .split_once("(players")
            .and_then(|(_, s)| s.split_once(&format!("({name} ")))
            .and_then(|(_, s)| s.split_whitespace().next())
            .unwrap_or("?");
        let row = p.row.word;
        let parts = score
            .parts()
            .iter()
            .filter(|(p, _)| p.split([' ', '_']).next() == Some(name))
            .count();
        let what = format!("{:?}", p.instrument);
        let kind = what
            .split(['{', '['])
            .next()
            .unwrap_or("?")
            .replace(' ', "_");
        println!("HIRE {id} {name} {parts} {row} {kind}");
        if !listen {
            if recorded.contains(&p.name) {
                println!("RECORDED {id} {name} {kind}");
            }
            if let vau::play::Instrument::Brass(b) = &p.instrument {
                let mut controls = p
                    .turned
                    .iter()
                    .map(|t| t.0)
                    .chain(p.sounds.iter().map(|t| t.0))
                    .collect::<Vec<_>>();
                for (i, (label, _)) in score.parts().iter().enumerate() {
                    if label.split([' ', '_']).next() == Some(name) {
                        controls.extend(score.turned(i).into_iter().map(|t| t.word));
                    }
                }
                controls.sort_unstable();
                controls.dedup();
                println!("BRASS {id} {name} {} {}", b.name, controls.join(","));
            }
        }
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
        if let Part::Voiced { voice, .. } = part {
            let takes = part
                .voice::<compose::pattern::score::Rigged>()
                .map_or(1, |x| {
                    guitars += x.takes as usize;
                    x.takes as i32
                });
            for (a, l, _) in voice.placed() {
                add(a.to_f64(), l.to_f64(), takes)
            }
        } else {
            continue;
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
    println!("BOOK {id} {}", page.replace('\n', " "));
    for e in &song.music.events {
        if let Some(part) = e.part.as_deref() {
            match &e.what {
                What::Hit { drum, .. } => {
                    println!("STRIKE {id} {part} {:?} {drum:?}", e.at.to_f64())
                }
                What::Note { pitch, .. } if part == "lead" => println!(
                    "TUNE {id} {part} {:?} {:?} {pitch:?}",
                    e.at.to_f64(),
                    e.len.to_f64()
                ),
                _ => {}
            }
        }
    }
    if matches!(id, "trap:35" | "trap:87") {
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
    if stats.faults != 0 || stats.refused != 0 {
        return Err(format!("faults={} refused={}", stats.faults, stats.refused));
    }
    let mut muted = score.clone();
    muted.without_tune();
    let no = lower::lower(&muted).map_err(|e| e.0)?;
    let (mut mh, me) = Host::new(&Config {
        rate,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    })
    .map_err(|e| format!("{e:?}"))?;
    mh.seek_at(&no, EngineFrame(0), SongFrame(0))
        .map_err(|e| format!("{e:?}"))?;
    let mut mr = Render::new(me);
    let mut residual = x.clone();
    for block in residual.chunks_exact_mut(2 * Q) {
        mr.pull(block, 2);
    }
    let stats = mh.read().unwrap();
    assert_eq!((stats.faults, stats.refused), (0, 0));
    for (v, b) in residual.iter_mut().zip(&x) {
        *v = *b - *v;
    }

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
    // Chart spans are in bars, relative to the latency-trimmed master.
    for (index, section) in score.chart.sections.iter().enumerate() {
        let from = section.span.from().to_f64();
        let to = section.span.to().to_f64();
        let level = measure::loudness(y, rate as f32, score.chart.bpm.get(), (from, to));
        let lead = measure::loudness(
            &residual[late * 2..],
            rate as f32,
            score.chart.bpm.get(),
            (from, to),
        );
        println!("CARRY {id} {index} {from} {to} {level} {lead}");
        // Role::Hard can also mean the hottest scene when none was written full.
        let written = section.name.split_whitespace().next().unwrap_or("?");
        println!("SECTION {id} {index} {written} {from:.5} {to:.5} {level:.3}");
    }
    let rms = |a: &[f32]| {
        10. * (a.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / a.len() as f64)
            .max(1e-15)
            .log10()
    };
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
    let selected = args.collect::<Vec<_>>();
    if scope == "land" {
        let (mut host, e) = Host::new(&Config {
            rate: lower::RATE,
            channels: 2,
            plans: 16,
            garbage: 4096,
            live: 0,
            ..Config::default()
        })
        .unwrap();
        let mut render = Render::new(e);
        let mut at = 0;
        for id in &selected {
            let (g, n) = id.split_once(':').unwrap();
            if let Err(msg) = handoff(
                &g.replace('-', " "),
                n.parse().unwrap(),
                id,
                &mut host,
                &mut render,
                &mut at,
            ) {
                println!("FAIL {id} {msg}");
            }
        }
        return;
    }
    let list = if scope == "write" {
        let seed = selected[0].parse::<u64>().unwrap();
        (seed..=seed)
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
                        match std::panic::catch_unwind(|| one(id, scope != "write")) {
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
        let from = (end * k / 4).saturating_sub(2 * r);
        h.seek_at(&s, EngineFrame(0), SongFrame(from as u64))
            .map_err(|e| format!("{e:?}"))?;
        let mut render = Render::new(e);
        for _ in 0..r / Q {
            render.pull(&mut block, 2);
        }
        let mut debt = 0i64;
        for _ in 0..3 * r / Q {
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
    // Describe the timed slices only after playback. Note overlap is not CPU attribution.
    for (index, slice) in times.chunks_exact(3 * r / Q).enumerate() {
        let start = (end * (index + 1) / 4).saturating_sub(2 * r) + r / Q * Q;
        let stop = start + slice.len() * Q;
        let frame = |bar| measure::frame(bar, score.chart.bpm.get(), rate as f32);
        let mut active = Vec::new();
        for (name, part) in score.parts() {
            if let Part::Voiced { voice, .. } = part {
                let count = voice
                    .placed()
                    .iter()
                    .filter(|(at, len, _)| {
                        frame(at.to_f64()) < stop && frame(at.to_f64() + len.to_f64()) > start
                    })
                    .count();
                if count > 0 {
                    active.push(format!("{}:{count}", name.replace(' ', "_")));
                }
            }
        }
        println!(
            "WINDOW {id} {:.3} {:.3} {:.3} {}",
            start as f64 / r as f64,
            stop as f64 / r as f64,
            avg(slice),
            active.join(",")
        );
    }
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
fn handoff(
    genre: &str,
    k: u64,
    id: &str,
    host: &mut Host,
    render: &mut Render,
    at: &mut u64,
) -> Result<(), String> {
    let page = vau::page(genre, k)?;
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    let t = Instant::now();
    let s = lower::lower(&score).map_err(|e| e.0)?;
    let lower = t.elapsed().as_secs_f64() * 1000.;
    let t = Instant::now();
    host.seek_at(&s, EngineFrame(*at), SongFrame(0))
        .map_err(|e| format!("{e:?}"))?;
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let mut h = DefaultHasher::new();
    let mut buf = [0f32; Q * 2];
    let blocks = lower::RATE as usize / Q / 4;
    for _ in 0..blocks {
        render.pull(&mut buf, 2);
        for v in &buf {
            h.write_u32(v.to_bits());
        }
    }
    let stats = host.read().ok_or("no reading")?;
    if stats.faults != 0 || stats.refused != 0 {
        return Err(format!("faults={} refused={}", stats.faults, stats.refused));
    }
    *at += (blocks * Q) as u64;
    println!(
        "LAND {id} {} {lower:.4} {ms:.4} {:016x}",
        blocks,
        h.finish()
    );
    Ok(())
}
