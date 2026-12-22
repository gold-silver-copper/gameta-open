//! A song's form, unfolded from numbers instead of picked from a drawer.
//!
//! - How long each section is: the Fibonacci word (long, short, long, long,
//!   short ...), which never repeats and never has two shorts running.
//! - How hot each is: three waves whose lengths are a golden ratio apart,
//!   so they never line up again, leaning on a peak near the golden section.
//! - Who plays: a walk over the corners of a cube, a side for each line. A
//!   step to the next section turns as many lines on or off as the heat
//!   asks, always at least one, those longest unturned first: no two
//!   sections running have the same band, unless every line is wanted and
//!   all of them play, when all of them stay; and how big a switch is is
//!   how far the heat jumped.
//! - What they play: each time a line comes back it is said another way,
//!   its ways gone round by golden steps.

use super::chance::{dice, drift, golden};
use super::walk::{Turn, nearest};

/// One line of the band: how hot it has to be before it is wanted, and the
/// ways it can be said.
pub struct Voice {
    pub from: f64,
    pub name: String,
    pub ways: Vec<String>,
}

/// How a song begins, or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Cool,
    Burning,
    Alone,
}

impl End {
    fn of(draw: f64) -> Self {
        match draw {
            d if d < 0.5 => End::Cool,
            d if d < 0.72 => End::Burning,
            _ => End::Alone,
        }
    }

    fn heat(self, was: f64, shade: f64) -> f64 {
        match self {
            End::Cool => 0.2 + 0.3 * shade,
            End::Burning => was.max(0.66 + 0.3 * shade),
            End::Alone => 0.18 + 0.12 * shade,
        }
    }
}

/// The nth letter of the Fibonacci word: whether it is a long one.
fn long(n: usize) -> bool {
    const PHI: f64 = std::f64::consts::GOLDEN_RATIO;
    let floor = |k: usize| (k as f64 / PHI).floor();
    floor(n + 2) - floor(n + 1) > 0.5
}

/// The sections of a song of about `bars` bars over `voices`, each written
/// out. `turn` (0..1) and `seed` make it this song's. Refused if `gens`
/// make no closed walk.
pub fn unfold(
    bars: i64,
    (short, longer): (i64, i64),
    voices: &[Voice],
    turn: f64,
    seed: u64,
    gens: &[Turn],
) -> Result<Vec<String>, String> {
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
        sum = length(k).saturating_add(sum);
    }
    // Where each section is in the group: a closed walk as near as long as
    // the sections, which then are as many as the walk.
    let path = match gens {
        [] => Vec::new(),
        _ => {
            let steps = lengths.len().saturating_sub(1);
            nearest(gens, steps, (turn * 1000.0) as u64).ok_or_else(|| {
                format!("these switch-ups make no walk home of 4 to 20 steps: {gens:?}")
            })?
        }
    };
    if !path.is_empty() {
        lengths = (0..path.len()).map(length).collect();
    }
    let total = lengths.iter().fold(0i64, |a, n| a.saturating_add(*n)) as f64;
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
    for h in &mut heat {
        *h = 0.18 + 0.82 * (*h - lo) / (hi - lo).max(1e-6);
    }
    // How it begins and how it ends is its own: cool; or already burning;
    // or with one of them alone.
    let begins = End::of(dice(seed, 901));
    let ends = End::of(dice(seed, 902));
    let shade = dice(seed, 903);
    if let Some(h) = heat.first_mut() {
        *h = begins.heat(*h, shade);
    }
    if let Some(h) = heat.last_mut() {
        *h = ends.heat(*h, 1.0 - shade);
    }
    // When each is wanted is this song's own too, a little: they come in in
    // another order than in the last one.
    let voices: Vec<Voice> = (voices.iter().enumerate())
        .map(|(i, v)| Voice {
            from: v.from + 0.14 * (golden(i as f64 * 5.0 + turn * 61.0) - 0.5),
            name: v.name.clone(),
            ways: v.ways.clone(),
        })
        .collect();
    let voices = voices.as_slice();
    let mut on = vec![false; voices.len()];
    let mut turned = vec![0usize; voices.len()];
    let mut said = vec![0usize; voices.len()];
    // (Which way each was said last.)
    let mut was: Vec<Option<usize>> = vec![None; voices.len()];
    let mut out = Vec::new();
    let last = heat.len().saturating_sub(1);
    for (k, (n, h)) in lengths.iter().zip(&heat).enumerate() {
        walk(&mut on, &mut turned, voices, (*h, turn), k + 1);
        let alone = (k == 0 && begins == End::Alone) || (k == last && ends == End::Alone);
        if alone {
            // (Somebody who can hold a room: one of those who come in first.)
            let mut first: Vec<usize> = (0..voices.len()).collect();
            let from = |i: &usize| voices.get(*i).map_or(1.0, |v| v.from);
            first.sort_by(|a, b| from(a).total_cmp(&from(b)));
            let who = first.get((shade * 3.0) as usize).copied();
            for (i, x) in on.iter_mut().enumerate() {
                *x = Some(i) == who;
            }
        }
        let next = heat.get(k + 1).copied().unwrap_or(0.0);
        let jump = next - h;
        let role = match h {
            h if k == 0 && *h < 0.62 => "open",
            h if k == last && *h < 0.62 => "close",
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
            if ways > 1 && was.get(i).copied().flatten() == Some(way) {
                way = (way + 1) % ways;
            }
            if let Some(s) = said.get_mut(i) {
                *s += 1;
            }
            if let Some(w) = was.get_mut(i) {
                *w = Some(way);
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
    Ok(out)
}

/// The next corner of the cube: turn on or off until as many play as the
/// heat asks, and at least one line in any case; a corner other than the
/// last, unless every line is wanted and all of them play already.
fn walk(
    on: &mut [bool],
    turned: &mut [usize],
    voices: &[Voice],
    (heat, turn): (f64, f64),
    now: usize,
) {
    let wants = |v: &Voice| v.from <= heat;
    let wanted = voices.iter().filter(|v| wants(v)).count().max(2);
    if wanted >= voices.len() && on.iter().all(|x| *x) {
        return;
    }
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
