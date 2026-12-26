//! Scratch: what is heard at the seams between a song's sections.
//!   seams read [-v] GENRE:STYLE:FIRST:COUNT...      the score
//!   seams sound GENRE:STYLE:FIRST:COUNT...          the render, beat by beat round each seam
//!   seams page GENRE:STYLE:FIRST:COUNT...           the pages
//!   seams clip GENRE:STYLE:N:FROM:TO:NAME...        bars FROM..TO as NAME.wav, all as loud
//!   seams same GENRE:STYLE:FIRST:COUNT...           a number that says what a song is

use compose::pattern::measure;
use compose::vau::music::{Event, What};
use compose::vau::play::Song;
use compose::vau::{self};
use std::collections::{BTreeMap, BTreeSet};
use synth::instruments::node::Drum;

type Fail = String;

struct Asked {
    genre: String,
    style: String,
    n: u64,
}

fn asked(spec: &str) -> Result<Vec<Asked>, Fail> {
    let p: Vec<&str> = spec.split(':').collect();
    let [genre, style, first, count] = p[..] else {
        return Err(format!("{spec}: GENRE:STYLE:FIRST:COUNT"));
    };
    let first: u64 = first.parse().map_err(|e| format!("{spec}: {e}"))?;
    let count: u64 = count.parse().map_err(|e| format!("{spec}: {e}"))?;
    let genre = genre.replace('_', " ");
    let mut out = Vec::new();
    if genre == "living" {
        for n in first.. {
            if vau::style("living", n).as_deref() == Some(style) || style == "all" {
                out.push(Asked {
                    genre: genre.clone(),
                    style: style.into(),
                    n,
                });
            }
            if out.len() as u64 >= count {
                break;
            }
        }
        return Ok(out);
    }
    for n in first..first + count {
        out.push(Asked {
            genre: genre.clone(),
            style: style.into(),
            n,
        });
    }
    Ok(out)
}

fn page(a: &Asked) -> Result<String, Fail> {
    if a.style == "all" {
        vau::page(&a.genre, a.n)
    } else {
        vau::page_as(&a.genre, &a.style, a.n)
    }
}

fn song(a: &Asked) -> Result<(String, Song), Fail> {
    let page = page(a)?;
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    Ok((page, song))
}

struct Scene {
    from: f64,
    to: f64,
    role: String,
    heat: f32,
}

fn scenes(s: &Song) -> Vec<Scene> {
    (s.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, heat } => Some(Scene {
                from: e.at.to_f64(),
                to: e.at.to_f64() + e.len.to_f64(),
                role: role.to_string(),
                heat: *heat,
            }),
            _ => None,
        })
        .collect()
}

fn sounds(e: &Event) -> bool {
    matches!(
        e.what,
        What::Note { .. } | What::Hit { .. } | What::Read(_) | What::Sweep { .. }
    )
}

const E: f64 = 1e-6;

/// What a player is to the ear.
fn part(s: &Song, who: &str) -> &'static str {
    let Some(p) = s.players.iter().find(|p| &*p.name == who) else {
        return "?";
    };
    match format!("{:?}", p.chair).as_str() {
        "Bass" => "low",
        "Drums" => "drums",
        "Lead" => "tune",
        "Pad" => "bed",
        "Chords" => "chords",
        _ => "other",
    }
}

fn curve(points: &[(compose::pattern::time::Q, f32)], t: f64) -> f32 {
    let mut was = points.first().map_or(0.0, |p| p.1);
    let mut at = 0.0;
    for (q, v) in points {
        let q = q.to_f64();
        if q > t + E {
            let u = ((t - at) / (q - at).max(1e-9)) as f32;
            return was + (v - was) * u;
        }
        (at, was) = (q, *v);
    }
    was
}

struct Seam {
    class: &'static str,
    sign: String,
    text: String,
}

fn seams(s: &Song, verbose: bool) -> Result<Vec<Seam>, Fail> {
    let (score, _) = compose::vau::play::score(s).map_err(|e| e.0)?;
    let desk = &score.chart.desk;
    let all = scenes(s);
    let ev: Vec<&Event> = s.music.events.iter().filter(|e| sounds(e)).collect();
    let hush: Vec<(f64, f64)> = (s.music.events.iter())
        .filter(|e| e.what == What::Hush)
        .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
        .collect();
    let bar = s.meter.to_f64();
    let secs = |b: f64| b * 240.0 / f64::from(s.bpm);
    let who = |e: &Event| e.part.as_deref().unwrap_or("-").to_string();
    let end = |e: &Event| e.at.to_f64() + e.len.to_f64();
    let quiet = |t: f64| hush.iter().any(|(a, b)| *a <= t + E && t < *b - E);
    let mut out = Vec::new();
    for w in all.windows(2) {
        let [a, b] = w else { continue };
        let t = b.from;
        let in_a: Vec<&&Event> = (ev.iter())
            .filter(|e| {
                e.at.to_f64() >= a.from - E && e.at.to_f64() < t - E && !quiet(e.at.to_f64())
            })
            .collect();
        let in_b: Vec<&&Event> = (ev.iter())
            .filter(|e| e.at.to_f64() >= t - E && e.at.to_f64() < (t + 2.0 * bar).min(b.to) - E)
            .collect();
        let pa: BTreeSet<String> = in_a.iter().map(|e| who(e)).collect();
        let pb: BTreeSet<String> = in_b.iter().map(|e| who(e)).collect();
        // Notes that sound across the line.
        let across: BTreeSet<String> = in_a
            .iter()
            .filter(|e| end(e) > t + 0.02)
            .map(|e| who(e))
            .collect();
        // Notes that stop exactly on it, a beat long or more.
        let last: Vec<&&&Event> = (in_a.iter())
            .filter(|e| end(e) > t - 1.0 / 64.0 && matches!(e.what, What::Note { .. }))
            .collect();
        let cut = last
            .iter()
            .filter(|e| (end(e) - t).abs() < 1.0 / 64.0)
            .count();
        // Who came in early: silent in the scene but for its last bar or two.
        let early: BTreeSet<String> = (pa.iter())
            .filter(|p| {
                let first = in_a
                    .iter()
                    .filter(|e| who(e) == **p)
                    .map(|e| e.at.to_f64())
                    .fold(f64::MAX, f64::min);
                first > a.from + E && first >= t - 1.5 * bar - E && pb.contains(*p)
            })
            .cloned()
            .collect();
        let wind = in_a
            .iter()
            .any(|e| matches!(e.what, What::Sweep { .. }) && end(e) > t - 0.3);
        // Silence before the line.
        let stops = in_a
            .iter()
            .map(|e| {
                if quiet(end(e) - 0.01) {
                    hush.iter()
                        .filter(|h| h.1 > t - 0.05)
                        .map(|h| h.0)
                        .fold(t, f64::min)
                } else {
                    end(e).min(t)
                }
            })
            .fold(a.from, f64::max);
        let gap = t - stops;
        // Strokes a bar: the last bar against the ones before it.
        let count = |from: f64, to: f64, only: Option<&str>| {
            (in_a.iter())
                .filter(|e| e.at.to_f64() >= from - E && e.at.to_f64() < to - E)
                .filter(|e| only.is_none_or(|o| part(s, &who(e)) == o))
                .count() as f64
        };
        let bars = ((t - a.from) / bar).round().max(1.0);
        let before = |o: Option<&str>| {
            let n = (bars - 1.0).clamp(1.0, 3.0);
            count(t - (n + 1.0) * bar, t - bar, o) / n
        };
        let (n1, n0) = (count(t - bar, t, None), before(None));
        let (h1, h0) = (count(t - 0.5 * bar, t, None), 0.5 * n0);
        // The drums' last bar: is it another than both before it, and as busy?
        let steps = |from: f64| -> BTreeSet<(i64, String)> {
            (in_a.iter())
                .filter(|e| e.at.to_f64() >= from - E && e.at.to_f64() < from + bar - E)
                .filter_map(|e| match &e.what {
                    What::Hit { drum, .. } => Some((
                        ((e.at.to_f64() - from) * 32.0).round() as i64,
                        format!("{drum:?}"),
                    )),
                    What::Read(_) => Some((
                        ((e.at.to_f64() - from) * 32.0).round() as i64,
                        "tape".into(),
                    )),
                    _ => None,
                })
                .collect()
        };
        let d1 = steps(t - bar);
        let fill = !d1.is_empty()
            && bars >= 3.0
            && d1 != steps(t - 2.0 * bar)
            && d1 != steps(t - 3.0 * bar)
            && (bars < 5.0 || d1 != steps(t - 5.0 * bar))
            && d1.len() as f64 >= 0.9 * steps(t - 2.0 * bar).len() as f64;
        let grows = n1 > 1.3 * n0 && bars >= 2.0;
        let less = gap > 0.12 * bar || h1 < 0.7 * h0;
        let class = if !across.is_empty() {
            "carried"
        } else if !early.is_empty() {
            "pickup"
        } else if wind {
            "riser"
        } else if fill {
            "fill"
        } else if less {
            "less"
        } else if grows {
            "grows"
        } else {
            "cut"
        };
        let chord = |x: f64| {
            (s.music.events.iter())
                .filter_map(|e| match e.what {
                    What::Stands(c) if e.at.to_f64() <= x + E => Some((e.at.to_f64(), c)),
                    _ => None,
                })
                .max_by(|p, q| p.0.total_cmp(&q.0))
                .map(|c| c.1)
        };
        let (c0, c1) = (chord(t - 0.01), chord(t));
        let step = match (c0, c1) {
            (Some(x), Some(y)) => match (y.root - x.root).rem_euclid(12) {
                0 => "same",
                5 | 7 => "fifth",
                1 | 2 | 10 | 11 => "step",
                6 => "tritone",
                _ => "third",
            },
            _ => "none",
        };
        let lvl = |t: f64| curve(desk.level.points(), t);
        let room = |t: f64| curve(desk.room_return.points(), t);
        let tail = |t: f64| curve(desk.room_decay.points(), t);
        let hold = |t: f64| t - 0.01;
        let staying = pa.intersection(&pb).count();
        let comes: Vec<&String> = pb.difference(&pa).collect();
        let goes: Vec<&String> = pa.difference(&pb).collect();
        // Who of them that go were still there in the last bar; and who comes on the very one.
        let on_one = comes
            .iter()
            .filter(|p| {
                in_b.iter()
                    .any(|e| who(e) == ***p && e.at.to_f64() < t + 0.03)
            })
            .count();
        let tune_last = (in_a.iter())
            .filter(|e| part(s, &who(e)) == "tune" && matches!(e.what, What::Note { .. }))
            .map(|e| (e.at.to_f64(), end(e)))
            .fold((f64::MIN, f64::MIN), |m, x| if x.0 > m.0 { x } else { m });
        let sign = format!(
            "{class}/{}",
            if class == "less" || class == "cut" {
                format!("{:.0}", 4.0 * gap / bar)
            } else {
                early
                    .iter()
                    .chain(&across)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("+")
            }
        );
        let mut text = format!(
            "bar {:>5.1} {:>5}>{:<5} {:.2}>{:.2} {:<7} gap {:.2}b strokes {:.0}>{:.0} chord {} ends-on-line {}/{} stay {} come {}({} on 1) go {} level {:+.1} room {:+.1} tail {:.1}>{:.1}s tune-last {:.2} for {:.2}s",
            t / bar + 1.0,
            a.role,
            b.role,
            a.heat,
            b.heat,
            class,
            4.0 * gap / bar,
            n0,
            n1,
            step,
            cut,
            last.len(),
            staying,
            comes.len(),
            on_one,
            goes.len(),
            lvl(t) - lvl(hold(t)),
            room(t) - room(hold(t)),
            tail(hold(t)),
            tail(t),
            if tune_last.0 > 0.0 {
                (t - tune_last.0) / bar
            } else {
                -1.0
            },
            if tune_last.0 > 0.0 {
                secs(tune_last.1 - tune_last.0)
            } else {
                0.0
            },
        );
        if verbose {
            let mut rows: BTreeMap<String, Vec<char>> = BTreeMap::new();
            let from = t - 2.0 * bar;
            let width = (48.0 * bar).round() as usize;
            for e in ev.iter().filter(|e| {
                end(e) > from + E && e.at.to_f64() < t + bar - E && !quiet(e.at.to_f64())
            }) {
                let row = rows.entry(who(e)).or_insert_with(|| vec!['.'; width]);
                let i = ((e.at.to_f64() - from) * 16.0).round();
                let j = ((end(e) - from) * 16.0).round();
                let sign = match &e.what {
                    What::Hit {
                        drum: Drum::Kick, ..
                    } => 'K',
                    What::Hit {
                        drum: Drum::Snare | Drum::Clap,
                        ..
                    } => 'S',
                    What::Hit { .. } => 'x',
                    What::Read(_) => '#',
                    What::Sweep { .. } => '/',
                    _ => 'O',
                };
                for k in (i.max(0.0) as usize)..(j.max(0.0) as usize).min(width) {
                    let first = k as f64 == i;
                    if let Some(c) = row.get_mut(k) {
                        if first {
                            *c = if *c == 'K' || *c == 'S' && sign != 'K' {
                                *c
                            } else {
                                sign
                            };
                        } else if *c == '.'
                            && matches!(
                                e.what,
                                What::Note { .. } | What::Sweep { .. } | What::Read(_)
                            )
                        {
                            *c = if sign == '#' { '=' } else { '-' };
                        }
                    }
                }
            }
            let b = (16.0 * bar).round() as usize;
            for (p, r) in rows {
                let r: String = r.iter().collect();
                text.push_str(&format!(
                    "\n      {p:<9}|{}|{}||{}|",
                    &r[..b],
                    &r[b..2 * b],
                    &r[2 * b..]
                ));
            }
        }
        out.push(Seam { class, sign, text });
    }
    Ok(out)
}

fn read(specs: &[String]) -> Result<(), Fail> {
    let verbose = specs.first().is_some_and(|s| s == "-v");
    let mut whole: BTreeMap<String, BTreeMap<&str, u32>> = BTreeMap::new();
    let mut alike: BTreeMap<String, (u32, u32, u32, u32)> = BTreeMap::new();
    for spec in specs.iter().filter(|s| *s != "-v") {
        for a in asked(spec)? {
            let name = format!("{}/{}", a.genre, a.style);
            let made = song(&a).and_then(|(_, s)| seams(&s, verbose).map(|l| (s, l)));
            let (s, all) = match made {
                Ok(x) => x,
                Err(e) => {
                    println!("== {name} {} REFUSED {e}", a.n);
                    continue;
                }
            };
            println!("== {name} {} {} bpm, {} seams", a.n, s.bpm, all.len());
            let mut same: BTreeMap<&str, u32> = BTreeMap::new();
            for x in &all {
                println!("  {}", x.text);
                *whole
                    .entry(name.clone())
                    .or_default()
                    .entry(x.class)
                    .or_default() += 1;
                *same.entry(&x.sign).or_default() += 1;
            }
            let most = same.values().copied().max().unwrap_or(0);
            let next = all.windows(2).filter(|w| w[0].sign == w[1].sign).count() as u32;
            println!(
                "  -- most alike {most} of {}; neighbours alike {next}; {same:?}",
                all.len()
            );
            let t = alike.entry(name).or_default();
            t.0 += most;
            t.1 += all.len() as u32;
            t.2 += next;
            t.3 += (all.len() as u32).saturating_sub(1);
        }
    }
    println!("\nTOTALS");
    for (name, c) in &whole {
        let n: u32 = c.values().sum();
        let (m, k, x, y) = alike.get(name).copied().unwrap_or_default();
        println!(
            "{name:<28} {n:>3} seams; most alike {:.0}%; neighbours alike {x}/{y}; {c:?}",
            100.0 * f64::from(m) / f64::from(k.max(1))
        );
    }
    Ok(())
}

fn sound(specs: &[String]) -> Result<(), Fail> {
    for spec in specs {
        for a in asked(spec)? {
            println!("== {}/{} {}", a.genre, a.style, a.n);
            let (_, s) = song(&a)?;
            let (score, _) = compose::vau::play::score(&s).map_err(|e| e.0)?;
            let audio = measure::render(&score, 3.0).map_err(|e| e.0)?;
            let rate = compose::pattern::lower::RATE as f32;
            let bpm = score.chart.bpm.get();
            let bar = s.meter.to_f64();
            let loud = |from: f64, to: f64| measure::loudness(&audio, rate, bpm, (from, to));
            // (A beat is too short for loudness: its power, a little high-passed.)
            let power = |from: f64, to: f64| {
                let at = |b: f64| (2 * measure::frame(b, bpm, rate)).min(audio.len());
                let x = audio.get(at(from)..at(to)).unwrap_or_default();
                let (mut low, mut sum) = ([0.0f32; 2], 0.0f64);
                for f in x.chunks(2) {
                    for (l, v) in low.iter_mut().zip(f) {
                        *l += 0.012 * (v - *l);
                        sum += f64::from(v - *l).powi(2);
                    }
                }
                10.0 * (sum / (x.len().max(1) as f64) + 1e-12).log10()
            };
            let all = scenes(&s);
            for w in all.windows(2) {
                let [x, y] = w else { continue };
                let t = y.from;
                let beats: Vec<String> = (-8..4)
                    .map(|k| {
                        let f = t + f64::from(k) * bar / 4.0;
                        format!("{:>6.1}", power(f, f + bar / 4.0))
                    })
                    .collect();
                println!(
                    "  bar {:>5.1} {:>5}>{:<5} scene {:>5.1} > {:>5.1} | {} || {}",
                    t / bar + 1.0,
                    x.role,
                    y.role,
                    loud(x.from, x.to),
                    loud(y.from, y.to),
                    beats[..8].join(""),
                    beats[8..].join("")
                );
            }
        }
    }
    Ok(())
}

fn clip(specs: &[String]) -> Result<(), Fail> {
    for spec in specs {
        let p: Vec<&str> = spec.split(':').collect();
        let [genre, style, n, from, to, name] = p[..] else {
            return Err(format!("{spec}: GENRE:STYLE:N:FROM:TO:NAME"));
        };
        let a = Asked {
            genre: genre.replace('_', " "),
            style: style.into(),
            n: n.parse().map_err(|e| format!("{spec}: {e}"))?,
        };
        let from: f64 = from.parse().map_err(|e| format!("{spec}: {e}"))?;
        let to: f64 = to.parse().map_err(|e| format!("{spec}: {e}"))?;
        let (page, s) = song(&a)?;
        let (score, _) = compose::vau::play::score(&s).map_err(|e| e.0)?;
        let audio = measure::render(&score, 3.0).map_err(|e| e.0)?;
        let rate = compose::pattern::lower::RATE as f32;
        let bpm = score.chart.bpm.get();
        let bar = s.meter.to_f64();
        let at = |b: f64| (2 * measure::frame((b - 1.0) * bar, bpm, rate)).min(audio.len());
        let mut x = audio.get(at(from)..at(to)).unwrap_or_default().to_vec();
        // Down to one loudness, never up into the ceiling; and let go at both ends.
        let by = 10f32.powf((-18.0 - dsp_loudness(&x, rate)) / 20.0);
        let n = x.len();
        let soft = (rate * 0.02) as usize;
        let out = (rate * 0.8) as usize;
        for (i, v) in x.iter_mut().enumerate() {
            let k = i / 2;
            let left = n / 2 - k;
            let g = (k as f32 / soft as f32).min(1.0) * (left as f32 / out as f32).min(1.0);
            *v *= by * g;
        }
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        println!(
            "{name}: {:.1} s, turned {:+.1} dB, peak {:.1} dB, loud {:.1}",
            n as f32 / 2.0 / rate,
            20.0 * by.log10(),
            20.0 * peak.log10(),
            dsp_loudness(&x, rate)
        );
        std::fs::write(format!("{name}.vau"), page).map_err(|e| e.to_string())?;
        let path = format!("{name}.wav");
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&path))
            .map_err(|e| e.to_string())?;
        w.push(&x)
            .and_then(|()| w.finish())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn dsp_loudness(x: &[f32], rate: f32) -> f32 {
    dsp::measure::loudness(x, rate)
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((mode, specs)) = args.split_first() else {
        return std::process::ExitCode::FAILURE;
    };
    let done = match mode.as_str() {
        "read" => read(specs),
        "sound" => sound(specs),
        "clip" => clip(specs),
        "page" => specs.iter().try_for_each(|s| {
            asked(s)?.iter().try_for_each(|a| {
                println!("==== {}/{} {}\n{}", a.genre, a.style, a.n, page(a)?);
                Ok(())
            })
        }),
        "look" => specs.iter().try_for_each(|s| {
            asked(s)?.iter().try_for_each(|a| {
                let (page, song) = song(a)?;
                println!("==== {}/{} {}\n{page}\n---- seams", a.genre, a.style, a.n);
                for x in seams(&song, true)? {
                    println!("{}", x.text);
                }
                Ok(())
            })
        }),
        "same" => specs.iter().try_for_each(|s| {
            asked(s)?.iter().try_for_each(|a| {
                let (_, s) = song(a)?;
                println!(
                    "{}/{} {} {:016x}",
                    a.genre,
                    a.style,
                    a.n,
                    seed::from_text(&format!("{:?}", s.music.events))
                );
                Ok(())
            })
        }),
        other => Err(format!("no mode {other}")),
    };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            println!("FAILED: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
