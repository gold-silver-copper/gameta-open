//! How far an edit reaches through the hands, and how a voice steps over the
//! lines between scenes. WAY 0: as it is; 1: the bass by scene; 2: that, and
//! each scene from nowhere; 3: that, and each scene back by its end.
use compose::vau::hands::{Manner, WAY};
use compose::vau::music::{Event, Music, Pull, What};
use compose::vau::play::{Song, held};
use compose::vau::{self, shelf};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

type Key = (String, String, String, bool);

fn chords(s: &Song, m: &Music) -> Vec<(f64, f64, String, i32, bool)> {
    let blocks: Vec<&str> = s
        .players
        .iter()
        .filter(|p| p.hands == Manner::Block)
        .map(|p| &*p.name)
        .collect();
    m.events
        .iter()
        .filter_map(|e| match (&e.what, &e.part) {
            (What::Note { pitch, .. }, Some(w)) => Some((
                e.at.to_f64(),
                e.len.to_f64(),
                w.to_string(),
                *pitch as i32,
                e.pull == Pull::Chord && !blocks.contains(&&**w),
            )),
            _ => None,
        })
        .collect()
}

/// Strikes by who holds them: when, until when, and the notes.
fn strikes(all: &[(f64, f64, String, i32, bool)]) -> BTreeMap<String, Vec<(f64, f64, Vec<i32>)>> {
    let mut by: BTreeMap<(String, u64), (f64, Vec<i32>)> = BTreeMap::new();
    for (at, len, who, p, c) in all {
        if *c {
            let e = by.entry((who.clone(), at.to_bits())).or_default();
            e.0 = e.0.max(at + len);
            e.1.push(*p);
        }
    }
    let mut out: BTreeMap<String, Vec<(f64, f64, Vec<i32>)>> = BTreeMap::new();
    for ((who, at), (end, mut n)) in by {
        n.sort();
        if n.len() >= 3 {
            out.entry(who)
                .or_default()
                .push((f64::from_bits(at), end, n));
        }
    }
    for v in out.values_mut() {
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    out
}

fn lines(m: &Music) -> Vec<f64> {
    m.events
        .iter()
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| e.at.to_f64())
        .collect()
}

/// The page's song, held in one way.
fn hold(s: &Song, m: &Music, way: u8) -> Music {
    WAY.store(way, Ordering::Relaxed);
    let mut m = m.clone();
    held(&mut m, s).unwrap();
    m
}

fn event(e: &Event) -> Key {
    let (what, chord) = match &e.what {
        What::Note { pitch, vel, .. } => (format!("note {pitch} vel {vel}"), e.pull == Pull::Chord),
        w => (format!("{w:?}"), false),
    };
    (
        format!("{:.4}", e.at.to_f64()),
        format!("{:.4} {:?}", e.len.to_f64(), e.part),
        what,
        chord,
    )
}

fn drowned() {
    let (a, b) = (
        include_str!("../songs/drowned-signal.vau"),
        include_str!("../songs/edits/drowned-signal.vau"),
    );
    for way in 0..4u8 {
        WAY.store(way, Ordering::Relaxed);
        let (x, y) = (
            vau::song("a", a, shelf).unwrap(),
            vau::song("a", b, shelf).unwrap(),
        );
        let l: Vec<(f64, String, f64)> = x
            .music
            .events
            .iter()
            .filter_map(|e| match &e.what {
                What::Section { role, .. } => Some((
                    e.at.to_f64(),
                    role.to_string(),
                    e.at.to_f64() + e.len.to_f64(),
                )),
                _ => None,
            })
            .collect();
        let second = l.iter().filter(|s| s.1 == "full").nth(1).unwrap().clone();
        let mut count: BTreeMap<(Key, bool), i32> = BTreeMap::new();
        let mut parts = |s: &Song, by: i32| {
            for e in &s.music.events {
                let t = e.at.to_f64();
                if t < second.0 || t >= second.2 {
                    *count.entry((event(e), t < second.0)).or_default() += by;
                }
            }
        };
        parts(&x, 1);
        parts(&y, -1);
        let other: Vec<_> = count.iter().filter(|c| *c.1 != 0).collect();
        println!(
            "DROWNED way {way}: edited scene {:.0}..{:.0} of {:.0}; {} before differ, {} after",
            second.0,
            second.2,
            x.music.len.0.to_f64(),
            other.iter().filter(|c| c.0.1).count(),
            other.iter().filter(|c| !c.0.1).count()
        );
        let not: Vec<_> = other.iter().filter(|c| !c.0.0.3).collect();
        println!("  of them no chord hand's: {}", not.len());
        for n in not.iter().take(8) {
            println!("    {n:?}");
        }
        for n in other.iter().take(if way == 0 { 60 } else { 6 }) {
            println!("  DIFF {:?} {}", n.0.0, n.1);
        }
        // The same chords: when, how long, whose, which classes.
        let names = |s: &Song| -> Vec<(String, String, Vec<i32>)> {
            let mut by: BTreeMap<(String, String), Vec<i32>> = BTreeMap::new();
            for e in s.music.events.iter().filter(|e| e.at.to_f64() >= second.2) {
                if let What::Note { pitch, .. } = e.what {
                    let k = event(e);
                    by.entry((k.0, k.1))
                        .or_default()
                        .push((pitch as i32).rem_euclid(12));
                }
            }
            by.into_iter()
                .map(|(k, mut v)| {
                    v.sort();
                    v.dedup();
                    (k.0, k.1, v)
                })
                .collect()
        };
        println!(
            "  the same names, times and lengths after it: {}",
            names(&x) == names(&y)
        );
        println!("  scenes {l:?}");
    }
}

#[derive(Default, Clone)]
struct Sum {
    lines: usize,
    one_way: usize,
    far: Vec<f64>,
    kept: usize,
    voices: usize,
    edits: usize,
    before: usize,
    after: usize,
    scenes: Vec<f64>,
    strikes: usize,
    other: usize,
    worst: Vec<f64>,
}

fn step(a: &[i32], b: &[i32]) -> Option<(f64, bool, usize)> {
    // (Of hands of unlike size the ones nearest each other.)
    let (s, l, up) = if a.len() <= b.len() {
        (a, b, 1)
    } else {
        (b, a, -1)
    };
    let mut best: Option<(i32, Vec<i32>)> = None;
    for skip in 0..=l.len() {
        let mut l = l.to_vec();
        if l.len() > s.len() {
            if skip >= l.len() {
                continue;
            }
            l.remove(skip);
        }
        if l.len() != s.len() {
            return None;
        }
        let d: Vec<i32> = s.iter().zip(&l).map(|(x, y)| (y - x) * up).collect();
        let c = d.iter().map(|d| d.abs()).sum::<i32>();
        if best.as_ref().is_none_or(|b| c < b.0) {
            best = Some((c, d));
        }
    }
    let (c, d) = best?;
    let ways: std::collections::BTreeSet<i32> = d.iter().map(|d| d.signum()).collect();
    Some((
        f64::from(c) / d.len() as f64,
        ways.len() == 1 && !ways.contains(&0),
        d.iter().filter(|d| **d == 0).count(),
    ))
}

fn main() {
    drowned();
    let n: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(40);
    let mut total: BTreeMap<u8, Sum> = BTreeMap::new();
    for g in vau::GENRES {
        let mut sums: BTreeMap<u8, Sum> = BTreeMap::new();
        for k in 0..n {
            let text = vau::page(g, k).unwrap();
            let s = vau::as_written("page", &text, shelf).unwrap();
            let l = lines(&s.music);
            let scene = |at: f64| l.partition_point(|x| *x <= at + 1e-9);
            // (An edit: whoever holds no chords plays one scene in the middle an octave lower.)
            let holds = strikes(&chords(&s, &s.music));
            let mid = l.len() / 2;
            let mut edit = s.music.clone();
            let mut any = false;
            for e in &mut edit.events {
                let own = e.part.as_deref().is_some_and(|w| !holds.contains_key(w));
                if own
                    && scene(e.at.to_f64()) == mid
                    && let What::Note { pitch, .. } = &mut e.what
                    && *pitch >= 24.0
                {
                    *pitch -= 12.0;
                    any = true;
                }
            }
            let mut first: Option<BTreeMap<String, Vec<(f64, f64, Vec<i32>)>>> = None;
            // (4 is as the page has it.)
            for way in [0u8, 1, 2, 3, 4] {
                let sum = sums.entry(way).or_default();
                let is = |m: &Music| {
                    strikes(&chords(
                        &s,
                        &if way == 4 {
                            m.clone()
                        } else {
                            hold(&s, m, way)
                        },
                    ))
                };
                let now = is(&s.music);
                for own in now.values() {
                    for w in own.windows(2) {
                        if scene(w[0].0) == scene(w[1].0) || w[1].0 - w[0].1 > 1.0 {
                            continue;
                        }
                        let class =
                            |v: &Vec<i32>| v.iter().fold(0u16, |t, p| t | 1 << p.rem_euclid(12));
                        if let Some((far, one, kept)) = step(&w[0].2, &w[1].2) {
                            // (The same chord going on should stay; another moves.)
                            let _ = class;
                            sum.lines += 1;
                            sum.one_way += usize::from(one);
                            sum.far.push(far);
                            sum.kept += kept;
                            sum.voices += w[0].2.len().min(w[1].2.len());
                        }
                    }
                }
                if way < 4 {
                    match &first {
                        None => first = Some(now.clone()),
                        Some(f) => {
                            for (who, own) in &now {
                                for (x, y) in own.iter().zip(&f[who]) {
                                    sum.strikes += 1;
                                    sum.other += usize::from(x.2 != y.2);
                                }
                            }
                        }
                    }
                    if any {
                        let then = is(&edit);
                        let mut moved: Vec<usize> = Vec::new();
                        for (who, own) in &now {
                            for (x, y) in own.iter().zip(&then[who]) {
                                if x.2 != y.2 {
                                    moved.push(scene(x.0));
                                }
                            }
                        }
                        sum.edits += 1;
                        sum.before += usize::from(moved.iter().any(|m| *m < mid));
                        sum.after += usize::from(moved.iter().any(|m| *m > mid));
                        moved.sort();
                        moved.dedup();
                        sum.scenes
                            .push(moved.iter().filter(|m| **m > mid).count() as f64);
                        sum.worst.push(
                            moved
                                .iter()
                                .filter(|m| **m > mid)
                                .map(|m| m - mid)
                                .max()
                                .unwrap_or(0) as f64,
                        );
                    }
                }
            }
        }
        for (way, s) in &sums {
            tell(g, *way, s);
            let t = total.entry(*way).or_default();
            add(t, s);
        }
    }
    for (way, s) in &total {
        tell("ALL", *way, s);
    }
}

fn add(t: &mut Sum, s: &Sum) {
    t.lines += s.lines;
    t.one_way += s.one_way;
    t.far.extend(&s.far);
    t.kept += s.kept;
    t.voices += s.voices;
    t.edits += s.edits;
    t.before += s.before;
    t.after += s.after;
    t.scenes.extend(&s.scenes);
    t.worst.extend(&s.worst);
    t.strikes += s.strikes;
    t.other += s.other;
}

fn tell(g: &str, way: u8, s: &Sum) {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let mut far = s.far.clone();
    far.sort_by(f64::total_cmp);
    println!(
        "RIPPLE {g} way {way}: lines {} far {:.2} (nine in ten under {:.1}) one way {:.0} % kept {:.0} % | edits {}: heard before {} after {}, scenes after {:.2}, furthest {:.0} | {:.1} % of {} strikes other than today",
        s.lines,
        mean(&s.far),
        far.get(far.len() * 9 / 10).copied().unwrap_or(0.0),
        100.0 * s.one_way as f64 / s.lines.max(1) as f64,
        100.0 * s.kept as f64 / s.voices.max(1) as f64,
        s.edits,
        s.before,
        s.after,
        mean(&s.scenes),
        s.worst.iter().copied().fold(0.0, f64::max),
        100.0 * s.other as f64 / s.strikes.max(1) as f64,
        s.strikes
    );
}
