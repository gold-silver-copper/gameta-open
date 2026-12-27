//! Scratch: how loud a chair is in one band, whoever sits in it.
//! `drawn:WORLD:PART:LO:HI:FROM:COUNT`: each song as it is drawn; with it, what is
//! left in the song's last two bars. `swap:WORLD:PART:LO:HI:SEEDS:OLD:FROM:COUNT`:
//! one page, each row in that chair in turn (those drawn in the songs named, and
//! OLD), its band against the mean of OLD, and its weakest eighth of a bar.
use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::time::Q;
use compose::vau;
use compose::vau::music::What;
use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

fn pass(xs: &mut [f64], hz: f64, q: f64, high: bool) {
    let w = 2.0 * PI * hz / RATE as f64;
    let (cos, al) = (w.cos(), w.sin() / (2.0 * q));
    let a0 = 1.0 + al;
    let k = if high { 1.0 + cos } else { 1.0 - cos };
    let (b0, b1) = (0.5 * k / a0, if high { -k / a0 } else { k / a0 });
    let (a1, a2) = (-2.0 * cos / a0, (1.0 - al) / a0);
    let (mut z1, mut z2) = (0.0, 0.0);
    for x in xs {
        let y = b0 * *x + z1;
        z1 = b1 * *x - a1 * y + z2;
        z2 = b0 * *x - a2 * y;
        *x = y;
    }
}
fn band(xs: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    let mut v = xs.to_vec();
    for q in [0.5412, 1.3066] {
        pass(&mut v, lo, q, true);
        pass(&mut v, hi, q, false);
    }
    v
}
fn db(xs: &[f64]) -> f64 {
    10.0 * (xs.iter().map(|x| x * x).sum::<f64>() / xs.len().max(1) as f64)
        .max(1e-12)
        .log10()
}
/// The word after `(PART ` among the players, and where it stands.
fn seat(page: &str, part: &str) -> (usize, usize) {
    let p = page.find("(players").unwrap();
    let a = p + page[p..].find(&format!("({part} ")).unwrap() + part.len() + 2;
    let (mut deep, mut end) = (0, page.len());
    for (i, c) in page[a..].char_indices() {
        match c {
            '(' => deep += 1,
            ')' if deep > 0 => {
                deep -= 1;
                if deep == 0 {
                    end = a + i + 1;
                    break;
                }
            }
            c if deep == 0 && (c.is_whitespace() || c == ')') => {
                end = a + i;
                break;
            }
            _ => {}
        }
    }
    (a, end)
}
fn who(page: &str, part: &str) -> String {
    let (a, b) = seat(page, part);
    let w = page[a..b]
        .trim_start_matches('(')
        .split([' ', ')', '\n'])
        .next()
        .unwrap();
    match page
        .find(&format!("(phrase {w} "))
        .or_else(|| page.find(&format!("(phrase {w}\n")))
    {
        Some(i) => {
            let rest = page[i + 8 + w.len()..].trim_start().trim_start_matches('(');
            rest.split([' ', ')', '\n']).next().unwrap().to_string()
        }
        None => w.to_string(),
    }
}
/// The part alone: its loudest-named section (or where it first plays), and the
/// last two bars of the song when asked for.
fn alone(page: &str, parts: &str, tail: bool) -> Result<(Vec<f64>, Option<Vec<f64>>, f64), String> {
    let mut song = vau::song("page", page, vau::shelf).map_err(|e| format!("{e:?}"))?;
    let on: Vec<&str> = parts.split('+').collect();
    let part = on[0];
    song.music
        .events
        .retain(|e| e.part.as_deref().is_none_or(|p| on.contains(&p)));
    song.press = (0.0, 0.0);
    let notes: Vec<f64> = (song.music.events.iter())
        .filter(|e| e.part.as_deref() == Some(part) && !matches!(e.what, What::Section { .. }))
        .map(|e| e.at.to_f64())
        .collect();
    let mut sc = vau::play::score(&song).map_err(|e| format!("{e:?}"))?.0;
    let of = |full: bool| {
        (sc.chart.sections.iter())
            .filter(|s| !full || s.name.starts_with("full"))
            .map(|s| (s.span.from().to_f64(), s.span.to().to_f64()))
            .find(|&(a, b)| notes.iter().filter(|&&n| n >= a && n < b).count() > 1)
    };
    let (a, b) = of(true).or_else(|| of(false)).ok_or("never plays")?;
    // (From where they first play in it.)
    let a = notes
        .iter()
        .copied()
        .filter(|n| *n >= a && *n < b)
        .fold(b, f64::min)
        .floor()
        .max(a);
    let b = b.min(a + 8.0);
    let (end, bpm) = (sc.chart.end.to_f64(), sc.chart.bpm.get());
    if !tail {
        sc.chart.end = sc.chart.end.min(Q::bars(b.ceil() as i64));
    }
    let out = render(&sc, 0.25).map_err(|e| format!("{e:?}"))?;
    let mono: Vec<f64> = (out.chunks_exact(2))
        .map(|c| 0.5 * f64::from(c[0] + c[1]))
        .collect();
    let cut = |a: f64, b: f64| {
        let at = |x| frame(x, bpm, RATE as f32).min(mono.len());
        mono[at(a)..at(b)].to_vec()
    };
    Ok((cut(a, b), tail.then(|| cut(end - 2.0, end)), b - a))
}
fn all<T: Sync>(xs: &[T], f: impl Fn(&T) -> String + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            s.spawn(|| {
                while let Some(x) = xs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    println!("{}", f(x));
                }
            });
        }
    });
}
fn page(w: &str, n: u64) -> Option<String> {
    vau::styled("breakcore", w, n).ok().map(|p| p.page)
}
fn main() {
    let sine = |hz: f64| -> Vec<f64> {
        (0..RATE as usize)
            .map(|i| (2.0 * PI * hz * i as f64 / RATE as f64).sin())
            .collect()
    };
    let gain = |hz| db(&band(&sine(hz), 25.0, 65.0)[RATE as usize / 2..]) + 3.01;
    println!(
        "CHECK 25-65: 40 Hz {:.1}, 130 Hz {:.1}, 12 Hz {:.1}",
        gain(40.0),
        gain(130.0),
        gain(12.0)
    );
    assert!(gain(40.0).abs() < 1.5 && gain(130.0) < -20.0 && gain(12.0) < -20.0);
    for arg in std::env::args().skip(1) {
        let a: Vec<&str> = arg.split(':').collect();
        let (w, part) = (a[1], a[2]);
        let (lo, hi): (f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
        if a[0] == "tune" {
            // `tune:WORLD:lead:LO:HI:SEEDS:ROWS`: each row as written, an octave up,
            // and as written with an oboe in step, 6 dB and 3 dB under and level.
            let old = "(lead (loop (free theme)))";
            let mut jobs = vec![];
            for n in a[5].split(',') {
                let p = page(w, n.parse().unwrap()).unwrap();
                assert!(p.contains(old), "{n}");
                let (s, e) = seat(&p, part);
                for r in a[6].split(',') {
                    let p = format!("{}{r}{}", &p[..s], &p[e..]);
                    let up = p.replace(old, "(lead (loop (high (free theme))))");
                    jobs.push((n, r, "as written".to_string(), part.to_string(), p.clone()));
                    jobs.push((n, r, "octave up".to_string(), part.to_string(), up));
                    for db in [-2, 1, 4] {
                        let q = p
                            .replace(old, &format!("{old} (twin (loop (free theme)))"))
                            .replacen(
                                "(players ",
                                &format!("(players (twin oboe (level {db}) (room 0)) "),
                                1,
                            );
                        jobs.push((
                            n,
                            r,
                            format!("oboe with it at {db}"),
                            format!("{part}+twin"),
                            q,
                        ));
                    }
                }
            }
            all(&jobs, |(n, r, what, parts, p)| {
                match alone(p, parts, false) {
                    Ok((x, _, _)) => format!(
                        "TUNE {w} {n} {r} {what}: all {:.1} band {:.1} under 700 {:.1} 1500-5000 {:.1}",
                        db(&x),
                        db(&band(&x, lo, hi)),
                        db(&band(&x, 150.0, 700.0)),
                        db(&band(&x, 1500.0, 5000.0))
                    ),
                    Err(e) => format!("TUNE {w} {n} {r} {what} ERR {}", &e[..e.len().min(120)]),
                }
            });
            continue;
        }
        if a[0] == "ring" {
            // `ring:WORLD:PART:0:0:NUMBERS..`: a part alone, how loud it still is 0,
            // 1, 2 and 3.5 seconds after the last note of the song is let go of.
            let from: u64 = a[6].parse().unwrap();
            let mut seeds: Vec<u64> = a[5].split(',').map(|n| n.parse().unwrap()).collect();
            seeds.extend(from..from + a[7].parse::<u64>().unwrap());
            all(&seeds, |&n| {
                let p = page(w, n).unwrap();
                let mut song = vau::song("page", &p, vau::shelf).unwrap();
                let dead = p.contains("(crash \"X---------------\")");
                song.music
                    .events
                    .retain(|e| e.part.as_deref().is_none_or(|x| x == part));
                let off = (song.music.events.iter())
                    .filter(|e| matches!(e.what, What::Note { .. }))
                    .map(|e| e.at.to_f64() + e.len.to_f64())
                    .fold(0.0, f64::max);
                let sc = match vau::play::score(&song) {
                    Ok(x) => x.0,
                    Err(e) => {
                        return format!("RING {w} {n} {part} ERR {e:?}")
                            .chars()
                            .take(160)
                            .collect();
                    }
                };
                let out = render(&sc, 8.0).unwrap();
                let at = frame(off, sc.chart.bpm.get(), RATE as f32);
                let after = |s: f64| {
                    let i = 2 * (at + (s * RATE as f64) as usize);
                    let x = out.get(i..i + 2 * (RATE as usize / 10)).unwrap_or(&[]);
                    db(&x.iter().map(|v| f64::from(*v)).collect::<Vec<_>>())
                };
                format!(
                    "RING {w} {n} {part} {} dead {dead} off {off:.2} end {:.2} | {:.0} {:.0} {:.0} {:.0}",
                    who(&p, part),
                    sc.chart.end.to_f64(),
                    after(0.0),
                    after(1.0),
                    after(2.0),
                    after(3.5)
                )
            });
            continue;
        }
        if a[0] == "drawn" {
            let from: u64 = a[5].parse().unwrap();
            let seeds: Vec<u64> = (from..from + a[6].parse::<u64>().unwrap()).collect();
            all(&seeds, |&n| {
                let Some(p) = page(w, n) else {
                    return format!("DRAWN {w} {part} {n} refused");
                };
                match alone(&p, part, part == "toll") {
                    Ok((x, t, _)) => format!(
                        "DRAWN {w} {part} {n} {} all {:.1} band {:.1} end {:.1}",
                        who(&p, part),
                        db(&x),
                        db(&band(&x, lo, hi)),
                        t.map_or(0.0, |t| db(&t))
                    ),
                    Err(e) => format!(
                        "DRAWN {w} {part} {n} {} ERR {}",
                        who(&p, part),
                        &e[..e.len().min(90)]
                    ),
                }
            });
            continue;
        }
        let from: u64 = a[7].parse().unwrap();
        let old: Vec<String> = a[6].split(',').map(String::from).collect();
        let mut rows: Vec<String> = (from..from + a[8].parse::<u64>().unwrap())
            .filter_map(|n| page(w, n))
            .map(|p| who(&p, part))
            .chain(old.clone())
            .chain(a.get(9).iter().flat_map(|x| x.split(',')).map(String::from))
            .collect();
        rows.sort();
        rows.dedup();
        for n in a[5].split(',') {
            let p = page(w, n.parse().unwrap()).unwrap();
            let (s, e) = seat(&p, part);
            let with = |r: &str| alone(&format!("{}{r}{}", &p[..s], &p[e..]), part, false);
            let eighths = |x: &[f64], bars: f64| -> Vec<f64> {
                x.chunks((x.len() as f64 / (bars * 8.0)) as usize)
                    .map(db)
                    .collect()
            };
            let mut mean = 0.0;
            for o in &old {
                mean += db(&band(&with(o).unwrap().0, lo, hi)) / old.len() as f64;
            }
            println!("SWAP {w} {part} {n} OLD mean {mean:.1}");
            all(&rows, |r| match with(r) {
                Ok((x, _, bars)) => {
                    let b = band(&x, lo, hi);
                    let mut q = eighths(&b, bars);
                    q.sort_by(f64::total_cmp);
                    format!(
                        "SWAP {w} {part} {n} {r} all {:.1} band {:+.1} hole {:.1}",
                        db(&x),
                        db(&b) - mean,
                        q[q.len() / 10] - q[q.len() / 2]
                    )
                }
                Err(e) => format!("SWAP {w} {part} {n} {r} ERR {}", &e[..e.len().min(90)]),
            });
        }
    }
}
