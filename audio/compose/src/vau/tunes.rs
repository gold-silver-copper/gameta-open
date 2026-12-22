//! Tunes nobody has written yet.

/// Rhythms (beats) that sing: a long note somewhere in every bar.
const CALLS: [&[f64]; 8] = [
    &[1.5, 0.5, 2.0],
    &[3.0, 1.0],
    &[1.0, 1.0, 2.0],
    &[0.5, 0.5, 3.0],
    &[1.5, 1.5, 1.0],
    &[2.0, 1.5, 0.5],
    &[0.5, 1.0, 0.5, 2.0],
    &[2.0, 2.0],
];
/// And that climb.
const RUNS: [&[f64]; 4] = [
    &[1.0, 1.0, 1.0, 1.0],
    &[1.5, 0.5, 1.0, 1.0],
    &[0.5, 0.5, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 0.5, 0.5, 1.0],
];

/// How long the chords of half a loop are (bars): the slow ones first.
const HALVES: [&[i64]; 8] = [
    &[4],
    &[2, 2],
    &[3, 1],
    &[1, 3],
    &[2, 1, 1],
    &[1, 1, 2],
    &[1, 2, 1],
    &[1, 1, 1, 1],
];
/// Where a chord goes, in degrees up, and how often: a fourth up, a third
/// down, the steps, a fifth up, a third up.
const MOVES: [(i64, f64); 6] = [
    (3, 0.26),
    (5, 0.22),
    (1, 0.16),
    (6, 0.14),
    (4, 0.14),
    (2, 0.08),
];
/// Where a loop begins, and how often.
const FROM: [(i64, f64); 6] = [
    (1, 0.38),
    (6, 0.2),
    (4, 0.16),
    (3, 0.1),
    (5, 0.08),
    (7, 0.08),
];

/// The one of these a draw falls on.
fn dealt(of: &[(i64, f64)], mut at: f64) -> i64 {
    for (x, share) in of {
        if at < *share {
            return *x;
        }
        at -= share;
    }
    of.first().map_or(1, |x| x.0)
}

/// Eight bars of chords nobody has listed: (degree, bars) each. Three to
/// five different ones, home among them, wherever it falls; each moves to
/// the next, and the last to the first. `slow` ones begin at home and stay.
pub fn progress(slow: bool, dice: &mut dyn FnMut() -> f64) -> Vec<(i64, i64)> {
    for _ in 0..64 {
        let kinds = if slow { 4 } else { HALVES.len() };
        let half = |dice: &mut dyn FnMut() -> f64| {
            HALVES
                .get((dice() * kinds as f64) as usize)
                .copied()
                .unwrap_or(&[2, 2])
        };
        let first = half(dice);
        let second = if dice() < 0.45 { first } else { half(dice) };
        let lengths: Vec<i64> = first.iter().chain(second).copied().collect();
        let mut at = if slow { 1 } else { dealt(&FROM, dice()) };
        let mut out = Vec::new();
        for n in &lengths {
            out.push((at, *n));
            at = (at - 1 + dealt(&MOVES, dice())).rem_euclid(7) + 1;
        }
        if sings(&out) {
            return out;
        }
    }
    vec![(1, 2), (6, 2), (4, 2), (5, 2)]
}

/// Whether a loop is one to sing over.
fn sings(loop_: &[(i64, i64)]) -> bool {
    let mut seen: Vec<i64> = loop_.iter().map(|c| c.0).collect();
    let ends = seen.first() != seen.last();
    // (The second and the seventh lean: they pass, and are not stayed on.)
    let passes = loop_.iter().all(|c| !matches!(c.0, 2 | 7) || c.1 <= 2)
        && loop_.iter().filter(|c| c.0 == 2).count() <= 1;
    seen.sort_unstable();
    seen.dedup();
    ends && passes && seen.contains(&1) && (3..=5).contains(&seen.len())
}

/// A note of a tune: its degree and its beats.
type Sung = (i64, f64);

/// A tune over chords (a root's degree for each bar), as an expression. In
/// eights: two bars nobody forgets; the same two moved to the next chords,
/// note for note; two that climb and hold the top; and the first bar again,
/// home on a long note.
pub fn invent(roots: &[i64], dice: &mut dyn FnMut() -> f64) -> String {
    let mut one_of = |of: &[&'static [f64]]| -> &'static [f64] {
        let k = (dice() * of.len() as f64) as usize;
        of.get(k).copied().unwrap_or(&[4.0])
    };
    let rhythm = [one_of(&CALLS), one_of(&CALLS)];
    let climb = one_of(&RUNS);
    let root = |bar: usize| roots.get(bar % roots.len().max(1)).copied().unwrap_or(1);
    let cell = cell(rhythm, [root(0), root(1)], dice);
    let split = rhythm[0].len();
    let mut out: Vec<Sung> = Vec::new();
    let mut hard = Vec::new();
    let bars = roots.len();
    for eight in 0..bars.div_ceil(8) {
        let at = 8 * eight;
        out.extend(moved(&cell, split, [root(at), root(at + 1)]));
        out.extend(moved(&cell, split, [root(at + 2), root(at + 3)]));
        // Up by step from the middle of the call, and stay there.
        let middle = cell.iter().map(|n| n.0).sum::<i64>() / cell.len().max(1) as i64;
        let mut d = nearest(middle, root(at + 4));
        for len in climb {
            out.push((d, *len));
            d += 1;
        }
        let top = nearest(d + 1, root(at + 5)).max(d);
        hard.push(out.len());
        out.push((top, 3.0));
        out.push((nearest(top - 1, root(at + 5)).min(top - 1), 1.0));
        let first: Vec<Sung> = cell.iter().take(split).copied().collect();
        out.extend(moved(&first, split, [root(at + 6), root(at + 6)]));
        let last = out.last().map_or(3, |n| n.0);
        let home = if last > 4 { 8 } else { 1 };
        out.push((nearest(home, root(at + 7)), 4.0));
    }
    // (Too high to sing, the whole of it comes down.)
    if out.iter().any(|n| n.0 > 14) {
        for n in &mut out {
            n.0 -= 7;
        }
    }
    let mut beats = 0.0;
    let mut words = Vec::new();
    for (i, (d, len)) in out.iter().enumerate() {
        if beats >= 4.0 * bars as f64 {
            break;
        }
        beats += len;
        words.push(if hard.contains(&i) {
            format!("({d} {} hard)", beats_as(*len))
        } else if (*len - 1.0).abs() < 1e-9 {
            d.to_string()
        } else {
            format!("({d} {})", beats_as(*len))
        });
    }
    format!("(tune {})", words.join(" "))
}

/// Two bars: steps, one leap where it is noticed, turned back after it.
fn cell(rhythm: [&[f64]; 2], roots: [i64; 2], dice: &mut dyn FnMut() -> f64) -> Vec<Sung> {
    let notes = rhythm[0].len() + rhythm[1].len();
    let leap = 1 + (dice() * (notes.min(4) - 1) as f64) as usize;
    let mut up = dice() < 0.7;
    let mut d = 3 + (dice() * 3.0) as i64;
    let mut out: Vec<Sung> = Vec::new();
    let mut k = 0;
    for (beats, root) in rhythm.into_iter().zip(roots) {
        let mut at = 0.0;
        for len in beats {
            if k > 0 {
                let step = if k == leap {
                    3 + (dice() * 2.0) as i64
                } else {
                    1
                };
                d += if up { step } else { -step };
                up = if k == leap {
                    !up
                } else {
                    up != (dice() < 0.35)
                };
            }
            // A beat that is leant on belongs to its chord.
            if at == 0.0 || *len >= 2.0 {
                d = nearest(d, root);
            }
            out.push((d, *len));
            at += len;
            k += 1;
        }
    }
    // (It is sung: the whole of it moves into reach, never a note alone.)
    let middle = out.iter().map(|n| n.0).sum::<i64>() as f64 / out.len().max(1) as f64;
    let by = 7 * ((4.5 - middle) / 7.0).round() as i64;
    out.iter().map(|n| (n.0 + by, n.1)).collect()
}

/// The cell moved as one to where the most of its leant-on notes belong.
fn moved(cell: &[Sung], split: usize, roots: [i64; 2]) -> Vec<Sung> {
    let fits = |by: i64| {
        (cell.iter().enumerate())
            .filter(|(i, n)| {
                let root = if *i < split { roots[0] } else { roots[1] };
                let leant = *i == 0 || *i == split || n.1 >= 2.0;
                leant && in_chord(n.0 + by, root)
            })
            .count()
    };
    let by = (-3..=3)
        .max_by_key(|by| (fits(*by), -by.abs()))
        .unwrap_or(0);
    cell.iter().map(|n| (n.0 + by, n.1)).collect()
}

fn beats_as(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}")
    }
}

fn in_chord(d: i64, root: i64) -> bool {
    matches!((d - root).rem_euclid(7), 0 | 2 | 4)
}

/// The degree nearest `d` that is in the triad on `root`.
fn nearest(d: i64, root: i64) -> i64 {
    let near = (0..4).flat_map(|k| [d - k, d + k]);
    near.into_iter().find(|x| in_chord(*x, root)).unwrap_or(d)
}
