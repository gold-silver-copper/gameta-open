//! A song's form, unfolded from numbers instead of picked from a drawer.
//!
//! - How long each section is: the Fibonacci word (long, short, long, long,
//!   short ...), which never repeats and never has two shorts running.
//! - How hot each is: three waves whose lengths are a golden ratio apart,
//!   so they never line up again, leaning on a peak near the golden section.
//! - Who plays: a walk over the corners of a cube, a side for each line. A
//!   step to the next section turns as many lines on or off as the heat
//!   asks, always at least one, those longest unturned first: no two
//!   sections have the same band, and how big a switch is is how far the
//!   heat jumped.
//! - What they play: each time a line comes back it is said another way,
//!   its ways gone round by golden steps.

use super::chance::{drift, golden};
use super::walk::{Turn, distances, nearest, symmetric};

/// One line of the band: how hot it has to be before it is wanted, and the
/// ways it can be said.
pub struct Voice {
    pub from: f64,
    pub name: String,
    pub ways: Vec<String>,
}

/// The nth letter of the Fibonacci word: whether it is a long one.
fn long(n: usize) -> bool {
    const PHI: f64 = std::f64::consts::GOLDEN_RATIO;
    let floor = |k: usize| (k as f64 / PHI).floor();
    floor(n + 2) - floor(n + 1) > 0.5
}

/// The sections of a song of about `bars` bars over `voices`, each written
/// out. `turn` (0..1) and `seed` make it this song's.
pub fn unfold(
    bars: i64,
    (short, longer): (i64, i64),
    voices: &[Voice],
    turn: f64,
    seed: u64,
    gens: &[Turn],
) -> Vec<String> {
    // The lengths.
    let start = (turn * 89.0) as usize;
    let length = |k: usize| if long(start + k) { longer } else { short };
    let mut lengths = Vec::new();
    let mut sum = 0;
    for k in 0.. {
        if sum >= bars || k > 60 {
            break;
        }
        lengths.push(length(k));
        sum += length(k);
    }
    // Where each section is in the group: a closed walk as near as long as
    // the sections, which then are as many as the walk.
    let path = (!gens.is_empty())
        .then(|| {
            let steps = lengths.len().saturating_sub(1);
            nearest(gens, steps, (turn * 1000.0) as u64)
        })
        .flatten()
        .unwrap_or_default();
    if !path.is_empty() {
        lengths = (0..path.len()).map(length).collect();
    }
    let away = distances(&symmetric(gens));
    let far: Vec<f64> = (path.iter())
        .map(|g| away.get(g.index()).copied().unwrap_or(0) as f64)
        .collect();
    let farthest = far.iter().copied().fold(1.0, f64::max);
    let total = lengths.iter().sum::<i64>() as f64;
    // The heat of each, from 0 to 1, taken at its middle.
    let peak = 0.55 + 0.3 * golden(1.0 + 34.0 * turn);
    let mut at = 0;
    let mut heat: Vec<f64> = (lengths.iter())
        .map(|n| {
            let x = (at as f64 + *n as f64 / 2.0) / total;
            at += n;
            let wave = |k: i32, by: f64| {
                let speed = 1.618f64.powi(k) * 1.9;
                by * (std::f64::consts::TAU * (speed * x + golden(f64::from(k) + 13.0 * turn)))
                    .sin()
            };
            let lean = 1.0 - ((x - peak) / if x < peak { peak } else { 1.0 - peak }).powi(2);
            0.35 * lean + wave(0, 0.32) + wave(1, 0.3) + wave(2, 0.2) + 0.15 * drift(seed, 9.0 * x)
        })
        .collect();
    let (lo, hi) = (heat.iter()).fold((f64::MAX, f64::MIN), |r, h| (r.0.min(*h), r.1.max(*h)));
    for (k, h) in heat.iter_mut().enumerate() {
        *h = 0.18 + 0.82 * (*h - lo) / (hi - lo).max(1e-6);
        // As hot as it is far from home, half of it.
        if let Some(d) = far.get(k) {
            *h = 0.5 * *h + 0.5 * (0.18 + 0.82 * d / farthest);
        }
    }
    // It opens and closes cooler than it burns.
    if let Some(h) = heat.first_mut() {
        *h = h.min(0.42);
    }
    if let Some(h) = heat.last_mut() {
        *h = h.min(0.38);
    }
    let mut on = vec![false; voices.len()];
    let mut turned = vec![0usize; voices.len()];
    let mut said = vec![0usize; voices.len()];
    let mut out = Vec::new();
    let last = heat.len().saturating_sub(1);
    for (k, (n, h)) in lengths.iter().zip(&heat).enumerate() {
        walk(&mut on, &mut turned, voices, (*h, turn), k + 1);
        let next = heat.get(k + 1).copied().unwrap_or(0.0);
        let jump = next - h;
        let role = match h {
            _ if k == 0 => "open",
            _ if k == last => "close",
            _ if jump > 0.3 => "rise",
            h if *h >= 0.62 => "full",
            h if *h < 0.32 => "still",
            _ => "quiet",
        };
        let mut lines = Vec::new();
        for (i, v) in voices.iter().enumerate() {
            if !on.get(i).copied().unwrap_or(false) {
                continue;
            }
            let count = said.get(i).copied().unwrap_or(0);
            let ways = v.ways.len().max(1);
            let place = golden(count as f64 + turn * (i + 3) as f64);
            let mut way = (place * ways as f64) as usize % ways;
            // (Never as it was said last time, if there is another way.)
            if count > 0 && ways > 1 && way == (said_last(&out, &v.name, &v.ways)).unwrap_or(ways) {
                way = (way + 1) % ways;
            }
            if let Some(s) = said.get_mut(i) {
                *s += 1;
            }
            let way = v.ways.get(way).map_or("", String::as_str);
            let way = match path.get(k) {
                Some(g) if *g != Turn::HOME => format!(
                    "(with (shift {}) (flip {}) {way})",
                    g.shift(),
                    u8::from(g.flip)
                ),
                _ => way.to_owned(),
            };
            // One of the newcomers waits for the golden place in the section.
            let late = (*n >= 8 && k > 0 && turned.get(i) == Some(&(k + 1)))
                && golden((k * 7 + i * 3) as f64 + turn) < 0.4;
            lines.push(if late {
                format!(
                    "(at {} ({} {way}))",
                    (*n as f64 * 0.382).round() as i64 + 1,
                    v.name
                )
            } else {
                format!("({} {way})", v.name)
            });
        }
        // The held breath: longer the further there is to fall into.
        if jump > 0.12 && k != last {
            lines.push(format!("(breath {})", 1 + (jump * 5.0) as i64));
        } else if role == "full" {
            // A hole in it, at the golden beat.
            let beat = (*n as f64 * 4.0 * golden(1.0 + (k as f64) * 2.0 + turn)).floor();
            let bar = 1.0 + beat / 4.0;
            if beat > 6.0 && beat < *n as f64 * 4.0 - 4.0 {
                lines.push(format!(
                    "(at {bar} (silence {}))",
                    1 + (k + (turn * 7.0) as usize) % 3
                ));
            }
        }
        out.push(format!("(section {n} {role} {h:.2} {})", lines.join(" ")));
    }
    out
}

/// Which way a line was last said, if it was.
fn said_last(out: &[String], name: &str, ways: &[String]) -> Option<usize> {
    let find = |s: &String| {
        ways.iter()
            .position(|w| s.contains(&format!("({name} {w})")))
    };
    out.iter().rev().find_map(find)
}

/// The next corner of the cube: turn on or off until as many play as the
/// heat asks, and at least one line in any case.
fn walk(
    on: &mut [bool],
    turned: &mut [usize],
    voices: &[Voice],
    (heat, turn): (f64, f64),
    now: usize,
) {
    let wants = |v: &Voice| v.from <= heat;
    let wanted = voices.iter().filter(|v| wants(v)).count().max(2);
    for changed in 0..voices.len() * 2 {
        let playing = on.iter().filter(|x| **x).count();
        let up = playing < wanted;
        if playing == wanted && changed > 0 {
            break;
        }
        // Who turns: on, the coolest that is wanted; off, the hottest that is
        // not; of those alike, the longest as it is.
        let pick = (voices.iter().enumerate())
            .filter(|(i, _)| on.get(*i).copied() != Some(up))
            .filter(|(i, _)| turned.get(*i).copied() != Some(now))
            .min_by(|(i, a), (j, b)| {
                let fit = |v: &Voice| if up { !wants(v) } else { wants(v) };
                let since = |i: usize| turned.get(i).copied().unwrap_or(0);
                let own = |i: usize| golden(i as f64 * 1.7 + turn * 97.0);
                (fit(a).cmp(&fit(b)))
                    .then(since(*i).cmp(&since(*j)))
                    .then(own(*i).total_cmp(&own(*j)))
            })
            .map(|(i, _)| i);
        let Some(i) = pick else {
            break;
        };
        if let (Some(x), Some(t)) = (on.get_mut(i), turned.get_mut(i)) {
            (*x, *t) = (up, now);
        }
    }
}
