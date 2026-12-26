//! Numbers that wander: the mathematics a song varies by. All of it is
//! drawn from a seed, so the same song wanders the same way.

use crate::pattern::time::Q;

/// 0..1 from a seed and a place.
pub fn dice(seed: u64, at: u64) -> f64 {
    (seed::mix(seed, at) >> 11) as f64 / (1u64 << 53) as f64
}

/// The fractional part of `k` steps of the golden ratio: each new one falls
/// in the widest gap the ones before it left.
pub fn golden(k: f64) -> f64 {
    (k * 0.618_033_988_749_894_9).rem_euclid(1.0)
}

/// A slow noise, -1..1, smooth in `x`.
pub fn drift(seed: u64, x: f64) -> f64 {
    let (whole, part) = (x.floor(), x - x.floor());
    let at = |k: f64| 2.0 * dice(seed, seed::mix(0xD21F, k as i64 as u64)) - 1.0;
    let ease = part * part * (3.0 - 2.0 * part);
    at(whole) + (at(whole + 1.0) - at(whole)) * ease
}

/// The `k`th place of a logistic orbit: near `r` = 3.5 it goes round a few
/// places, near 4 it never comes back.
pub fn orbit(seed: u64, r: f64, k: u32) -> f64 {
    let mut x = 0.1 + 0.8 * dice(seed, 0x0B17);
    for _ in 0..k.min(4096) + 16 {
        x = (r.clamp(0.0, 4.0) * x * (1.0 - x)).clamp(1e-6, 1.0 - 1e-6);
    }
    x
}

/// `k` strokes spread over `n` steps as evenly as they go, turned by `turn`.
pub fn euclid(k: i64, n: i64, turn: i64) -> String {
    let n = n.clamp(1, 64);
    let k = k.clamp(0, n);
    // (A whole turn is none: only what is left of one can be multiplied.)
    let turn = turn.rem_euclid(n);
    (0..n)
        .map(|i| {
            if (k * (i + turn)).rem_euclid(n) < k {
                'x'
            } else {
                '-'
            }
        })
        .collect()
}

/// To a hundredth, so that a page can be read.
pub fn fine(x: f64) -> Q {
    let n = Q::bars((x * 100.0).round() as i64);
    n.over(Q::bars(100)).unwrap_or(Q::ZERO)
}

/// How a number is spelt: whole, a short decimal, or a fraction.
pub fn spelt(q: Q) -> String {
    if q.den() == 1 {
        return q.num().to_string();
    }
    if 100 % q.den() == 0 && q.den() > 4 {
        let s = format!("{:.2}", q.to_f64());
        return s.trim_end_matches('0').to_owned();
    }
    format!("{}/{}", q.num(), q.den())
}

/// `rows` generations of an elementary cellular automaton on a ring of
/// `steps` cells, from one living cell (or as `start`'s bits say), a pattern
/// a bar: a cell alive with both neighbours is hard, alone a light one.
pub fn cells(rule: u8, steps: usize, rows: usize, start: u64) -> String {
    let steps = steps.clamp(3, 64);
    let mut now: Vec<bool> = (0..steps).map(|i| start >> (i % 64) & 1 == 1).collect();
    if !now.iter().any(|x| *x)
        && let Some(c) = now.get_mut(steps / 2)
    {
        *c = true;
    }
    let at = |v: &[bool], i: usize| v.get(i % steps).copied().unwrap_or(false);
    let around = |v: &[bool], i: usize| {
        let three = [at(v, i + steps - 1), at(v, i), at(v, i + 1)];
        three.iter().fold(0u8, |n, x| n << 1 | u8::from(*x))
    };
    let mut out = Vec::new();
    for _ in 0..rows.clamp(1, 32) {
        let row = (0..steps).map(|i| match (at(&now, i), around(&now, i)) {
            (false, _) => '-',
            (true, 7) => 'X',
            (true, 2) => 'o',
            _ => 'x',
        });
        out.push(row.collect::<String>());
        now = (0..steps)
            .map(|i| rule >> around(&now, i) & 1 == 1)
            .collect();
    }
    out.join("|")
}

/// Change ringing on a bar of tape: its eight eighths are bells, and each
/// bar rings the next row of the plain hunt, in which every bell moves one
/// place at a time and no row comes twice before the first comes back. The
/// first eighth stays: it is the downbeat.
pub fn changes(from: usize, rows: usize) -> String {
    let mut bells: Vec<usize> = (1..8).collect();
    let mut out = Vec::new();
    for k in 0..from % 14 + rows.clamp(1, 16) {
        if k >= from % 14 {
            let bar = std::iter::once(0).chain(bells.iter().copied());
            let letters = bar.flat_map(|b| [2 * b, 2 * b + 1]);
            out.push(
                letters
                    .map(|l| char::from(b'a' + l as u8))
                    .collect::<String>(),
            );
        }
        let first = k % 2;
        for pair in (first..bells.len().saturating_sub(1)).step_by(2) {
            bells.swap(pair, pair + 1);
        }
    }
    out.join("|")
}

/// Per Nørgård's infinity series: a melody that holds itself at every speed
/// (every second note of it is the whole of it upside down, every fourth
/// the whole of it).
pub fn infinity(n: u64) -> i64 {
    let mut x = 0;
    for k in (0..64 - n.leading_zeros()).rev() {
        x = if n >> k & 1 == 1 { x + 1 } else { -x };
    }
    x
}

/// What choice `which` comes to in song `number`, 0..1: songs are dealt in
/// hands of sixteen, and in each hand every choice goes through the sixteenths
/// of its range once, in an order of its own for that hand, five or more
/// apart from one song to the next: neighbours are not alike. (The choices
/// used to go round evenly for ever, each by its own step: two whose steps
/// were near went round together, and within the songs of one style a choice
/// tied to the style's could come out the same twenty times running.)
pub static FAR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
thread_local! { pub static DRAWN: std::cell::RefCell<Vec<(String, usize, usize)>> = const { std::cell::RefCell::new(Vec::new()) }; }

/// The sixteen places in an order drawn for it, each `far` or more (round
/// the ring) from the one before.
fn own_order(deal: u64, far: u64) -> [u64; 16] {
    for go in 0..64 {
        let mut left: Vec<u64> = (0..16).collect();
        let mut out = [0; 16];
        let mut last = None;
        let mut ok = true;
        for (i, slot) in out.iter_mut().enumerate() {
            let fits: Vec<u64> = left.iter().copied().filter(|x| last.is_none_or(|l: u64| {
                let off = (x + 16 - l) % 16;
                off.min(16 - off) >= far
            })).collect();
            let Some(x) = fits.get((dice(seed::mix(deal, go), i as u64) * fits.len() as f64) as usize).copied() else { ok = false; break };
            *slot = x;
            last = Some(x);
            left.retain(|y| *y != x);
        }
        if ok { return out; }
    }
    std::array::from_fn(|k| (k as u64 * 7) % 16)
}

pub fn share(which: u64, number: u64) -> f64 {
    if FAR.load(std::sync::atomic::Ordering::Relaxed) == 99 { return share_joined(which, number); }
    let (hand, k) = (number / 16, number % 16);
    let deal = seed::mix(which, seed::mix(0x5EED, hand));
    let stride = [5, 7, 9, 11].get((deal & 3) as usize).copied().unwrap_or(7);
    let place = match FAR.load(std::sync::atomic::Ordering::Relaxed) {
        0 => (k * stride + (deal >> 2)) % 16,
        far => own_order(deal, far - 1).get(k as usize).copied().unwrap_or(0),
    };
    (place as f64 + dice(deal, k)) / 16.0
}

const APART: u64 = 3;

/// What choice `which` comes to in song `number`, 0..1: songs are dealt in
/// hands of sixteen, and in each hand every choice goes through the sixteenths
/// of its range once, in an order of its own for that hand, [`APART`] or more
/// from one song to the next, and from the last of a hand to the first of the
/// one after: neighbours are not alike. (The choices used to
/// go round evenly for ever, each by its own step: two whose steps were near
/// went round together, and within the songs of one style a choice tied to the
/// style's could come out the same twenty times running. Then each hand had
/// one of four steps, and two songs 3, 7, 9 or 13 apart had half of all their
/// choices one sixteenth from each other: near twins.)
pub fn share_joined(which: u64, number: u64) -> f64 {
    let (hand, k) = (number / 16, number % 16);
    let place = order(which, hand).get(k as usize).copied().unwrap_or(0);
    (place as f64 + dice(seed::mix(which, seed::mix(0x5EED, hand)), k)) / 16.0
}

/// Whether two places are nearer than [`APART`].
fn near(a: u64, b: u64) -> bool {
    let off = (a + 16 - b) % 16;
    off.min(16 - off) < APART
}

/// The sixteen places of a hand in the order choice `which` goes through them.
/// Where a hand ends is drawn by itself, so that the next can keep away from it
/// and need not know how it came there; and the way there is drawn from its end
/// back. (Drawn blindly it can come where nothing fits: then it is drawn again.)
fn order(which: u64, hand: u64) -> [u64; 16] {
    let end = |hand: u64| seed::mix(which, seed::mix(0x1A57, hand)) >> 60;
    let deal = seed::mix(which, seed::mix(0x5EED, hand));
    'again: for go in 0..256 {
        let mut last = end(hand);
        let mut left: Vec<u64> = (0..16).filter(|x| *x != last).collect();
        let mut out = [last; 16];
        for (i, slot) in out.iter_mut().rev().enumerate().skip(1) {
            let fits: Vec<u64> = (left.iter().copied()).filter(|x| !near(*x, last)).collect();
            let k = (dice(seed::mix(deal, go), i as u64) * fits.len() as f64) as usize;
            let Some(x) = fits.get(k).copied() else {
                continue 'again;
            };
            *slot = x;
            last = x;
            left.retain(|y| *y != x);
        }
        if hand > 0 && near(last, end(hand - 1)) {
            continue;
        }
        return out;
    }
    std::array::from_fn(|k| (end(hand) + 7 * (k as u64 + 1)) % 16)
}
