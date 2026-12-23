//! Tunes nobody has written yet.

/// Rhythms of a bar (beats) that sing: a long note somewhere in each.
const CALLS: [&[f64]; 14] = [
    &[1.5, 0.5, 2.0],
    &[3.0, 1.0],
    &[1.0, 1.0, 2.0],
    &[0.5, 0.5, 3.0],
    &[1.5, 1.5, 1.0],
    &[2.0, 1.5, 0.5],
    &[0.5, 1.0, 0.5, 2.0],
    &[2.0, 2.0],
    &[2.0, 1.0, 1.0],
    &[1.0, 2.0, 1.0],
    &[0.5, 1.5, 2.0],
    &[1.0, 0.5, 2.5],
    &[2.5, 0.5, 1.0],
    &[0.5, 0.5, 1.0, 2.0],
];
/// Rhythms for a quick hand, and for one that takes its time.
const QUICK: [&[f64]; 9] = [
    &[0.25, 0.25, 0.5, 1.0, 2.0],
    &[0.5, 0.25, 0.25, 1.0, 2.0],
    &[0.75, 0.25, 1.0, 2.0],
    &[0.75, 0.75, 0.5, 2.0],
    &[1.5, 0.25, 0.25, 2.0],
    &[0.5, 0.5, 0.25, 0.25, 0.5, 2.0],
    &[2.0, 0.75, 0.75, 0.5],
    &[0.75, 0.75, 0.75, 0.75, 1.0],
    &[1.0, 0.25, 0.25, 0.5, 2.0],
];
const BROAD: [&[f64]; 6] = [
    &[4.0],
    &[3.0, 1.0],
    &[2.0, 2.0],
    &[4.0],
    &[2.0, 1.0, 1.0],
    &[1.0, 3.0],
];
/// And that climb, or come down.
const RUNS: [&[f64]; 4] = [
    &[1.0, 1.0, 1.0, 1.0],
    &[1.5, 0.5, 1.0, 1.0],
    &[0.5, 0.5, 1.0, 1.0, 1.0],
    &[1.0, 1.0, 0.5, 0.5, 1.0],
];

/// And for one that takes its time.
const STEPS: [&[f64]; 3] = [&[2.0, 2.0], &[2.0, 1.0, 1.0], &[1.0, 1.0, 2.0]];

/// What a phrase does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Do {
    /// Its idea: two bars, or only the first of them.
    Say,
    Half,
    /// The idea upside down.
    Turn,
    /// By step to somewhere, a bar.
    Climb,
    Fall,
    /// The one note it is all about, held.
    Top,
    /// A long note, or one and a silence, before going on.
    Hold,
    Breathe,
    /// Home, and stay.
    Home,
    /// So many bars of how it all began, to the note.
    Back(u8),
}
use Do::*;

/// Half a tune, four bars: how one begins, and how one goes on. Any of the
/// first with any of the second, if the idea is in it twice and one top.
const BEGIN: [&[Do]; 13] = [
    &[Say, Climb, Hold],
    &[Say, Fall, Breathe],
    &[Say, Hold, Climb],
    &[Half, Fall, Hold, Breathe],
    &[Say, Say],
    &[Say, Turn],
    &[Say, Half, Hold],
    &[Half, Half, Say],
    &[Half, Breathe, Half, Hold],
    &[Say, Climb, Top],
    &[Half, Top, Fall, Breathe],
    &[Hold, Half, Say],
    &[Half, Climb, Half, Breathe],
];
const GO_ON: [&[Do]; 9] = [
    &[Climb, Top, Half, Home],
    &[Say, Top, Home],
    &[Half, Half, Top, Home],
    &[Turn, Half, Home],
    &[Say, Fall, Home],
    &[Top, Fall, Half, Home],
    &[Half, Breathe, Say],
    &[Climb, Climb, Top, Home],
    &[Say, Half, Home],
];

/// A bar at the top of a tune: degrees from the highest, and beats. It is
/// held, fallen from, reached for, turned about, or left hanging.
const PEAKS: [&[(Option<i64>, f64)]; 8] = [
    &[(Some(0), 3.0), (Some(-1), 1.0)],
    &[(Some(0), 4.0)],
    &[(Some(0), 2.0), (Some(-2), 2.0)],
    &[(Some(-2), 0.5), (Some(0), 3.5)],
    &[(Some(0), 1.5), (Some(-1), 0.5), (Some(0), 2.0)],
    &[(Some(0), 2.5), (None, 1.5)],
    &[(Some(-1), 1.0), (Some(0), 3.0)],
    &[(Some(0), 1.0), (Some(-1), 1.0), (Some(-2), 2.0)],
];

/// A bar's rhythm: how long each note is, and how late the first comes in.
type Beat = (Vec<f64>, f64);

/// The first bar of a line of strokes as a rhythm one can sing: from each
/// stroke to the next, none shorter than half a beat, five at most. None if
/// that leaves only one.
fn strokes(line: &str) -> Option<Beat> {
    let bar = line.chars().filter(|c| *c != '|').take(16);
    let mut at: Vec<usize> = Vec::new();
    for (i, c) in bar.enumerate() {
        let apart = at.last().is_none_or(|last| i >= last + 2);
        if matches!(c, 'x' | 'X') && apart && i <= 14 && at.len() < 5 {
            at.push(i);
        }
    }
    let late = *at.first()?;
    let from = std::iter::once(&0).chain(at.iter().skip(1));
    let ends = at.iter().skip(1).chain(&[16]);
    let long: Vec<f64> = from.zip(ends).map(|(a, b)| (b - a) as f64 / 4.0).collect();
    (long.len() > 1).then_some((long, late as f64 / 4.0))
}

/// The second half of a tune that begins as the first did and ends its own
/// way.
const RETURNS: [&[Do]; 5] = [
    &[Back(3), Home],
    &[Back(2), Climb, Home],
    &[Back(2), Fall, Home],
    &[Back(2), Top, Home],
    &[Back(1), Top, Fall, Home],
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
    // (Some go round in four bars, and it is said twice.)
    let short = !slow && dice() < 0.22;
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
        if short {
            out.truncate(first.len());
            out.extend(out.clone());
        }
        if sings(&out, if short { 2 } else { 3 }) {
            return out;
        }
    }
    vec![(1, 2), (6, 2), (4, 2), (5, 2)]
}

/// Whether a loop is one to sing over.
fn sings(loop_: &[(i64, i64)], least: usize) -> bool {
    let mut seen: Vec<i64> = loop_.iter().map(|c| c.0).collect();
    let ends = seen.first() != seen.last();
    // (The second and the seventh lean: they pass, and are not stayed on.)
    let passes = loop_.iter().all(|c| !matches!(c.0, 2 | 7) || c.1 <= 2)
        && loop_.iter().filter(|c| c.0 == 2).count() <= 2;
    seen.sort_unstable();
    seen.dedup();
    ends && passes && seen.contains(&1) && (least..=5).contains(&seen.len())
}

/// A note of a tune: its degree and its beats.
type Sung = (i64, f64);

/// The plan of eight bars: the idea in it twice or more, one top at most.
fn plan(dice: &mut dyn FnMut() -> f64) -> Vec<Do> {
    let one = |of: &[&'static [Do]], at: f64| of.get((at * of.len() as f64) as usize).copied();
    for _ in 0..64 {
        let begin = one(&BEGIN, dice()).unwrap_or(&[Say, Say]);
        // (Who has just said a thing seldom says it again at once: they go
        // somewhere first, and come back to it.)
        let at_once = matches!(begin, [Say, Say | Turn | Half, ..] | [Half, Half, ..]);
        if at_once && dice() < 0.75 {
            continue;
        }
        let returns = dice() < 0.1 && !begin.contains(&Top);
        let on = match returns {
            true => one(&RETURNS, dice()),
            false => one(&GO_ON, dice()),
        };
        let on = on.unwrap_or(&[Say, Half, Home]);
        let all: Vec<Do> = begin.iter().chain(on).copied().collect();
        let said = all
            .iter()
            .filter(|d| matches!(d, Say | Half | Back(_)))
            .count();
        let tops = all.iter().filter(|d| **d == Top).count();
        if said >= 2 && tops <= 1 {
            return all;
        }
    }
    vec![Say, Say, Climb, Top, Half, Home]
}

/// The hand a tune is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Plain,
    Quick,
    Broad,
}

/// A tune over chords (a root's degree for each bar), as an expression: an
/// idea of two bars, and a plan of what becomes of it. It moves by step,
/// leaps where it matters, and has long notes to land on.
/// Its idea may have the rhythm of what the others play (`beat`, a line of
/// strokes): then they are one band.
pub fn invent(
    roots: &[i64],
    hand: Hand,
    beat: Option<&str>,
    dice: &mut dyn FnMut() -> f64,
) -> String {
    let shared = beat.and_then(strokes).filter(|_| dice() < 0.65);
    let shared = shared.as_ref();
    // (A draft too wide for one voice is thrown away.)
    let mut best = draft(roots, hand, shared, dice);
    for _ in 0..24 {
        if best.1 <= 12 {
            break;
        }
        let next = draft(roots, hand, shared, dice);
        if next.1 < best.1 {
            best = next;
        }
    }
    best.0
}

/// One try at it, and how many degrees it spans.
fn draft(
    roots: &[i64],
    hand: Hand,
    shared: Option<&Beat>,
    dice: &mut dyn FnMut() -> f64,
) -> (String, i64) {
    let mut one_of = |of: &[&'static [f64]]| -> &'static [f64] {
        let k = (dice() * of.len() as f64) as usize;
        of.get(k).copied().unwrap_or(&[4.0])
    };
    // (A quick hand still lands: one bar of its idea is plain.)
    let rhythm = match hand {
        Hand::Plain => [one_of(&CALLS), one_of(&CALLS)],
        Hand::Quick => [one_of(&QUICK), one_of(&CALLS)],
        Hand::Broad => [one_of(&BROAD), one_of(&BROAD)],
    };
    let climb = match hand {
        Hand::Broad => one_of(&STEPS),
        _ => one_of(&RUNS),
    };
    let rhythm: [&[f64]; 2] = [shared.map_or(rhythm[0], |s| &s.0), rhythm[1]];
    let root = |bar: usize| roots.get(bar % roots.len().max(1)).copied().unwrap_or(1);
    let cell = cell(rhythm, [root(0), root(1)], dice);
    // (An idea may come in late, and does so every time it is said.)
    let late = match dice() {
        d if d < 0.45 => 0.0,
        d if d < 0.75 => 0.5,
        _ => 1.0,
    };
    let late = shared.map_or(late, |s| s.1);
    let split = rhythm[0].len();
    // (And it leaves room at its end, or runs on.)
    let gap = match dice() {
        d if d < 0.4 => 0.0,
        d if d < 0.75 => 0.5,
        _ => 1.0,
    };
    // (Turned over about its own middle, it stays where it was sung.)
    let upside: Vec<Sung> = {
        let of = || cell.iter().map(|n| n.0);
        let about = of().min().unwrap_or(1) + of().max().unwrap_or(5);
        cell.iter().map(|n| (about - n.0, n.1)).collect()
    };
    let first: Vec<Sung> = cell.iter().take(split).copied().collect();
    let plan = plan(dice);
    let peak = PEAKS.get((dice() * PEAKS.len() as f64) as usize);
    let peak = peak.copied().unwrap_or(&[(Some(0), 4.0)]);
    let marked = dice() < 0.55;
    let bars = roots.len();
    let mut out: Vec<(Option<i64>, f64)> = Vec::new();
    let mut top = None;
    let mut bar = 0;
    for what in plan.iter().cycle() {
        if bar >= bars {
            break;
        }
        let here = [root(bar), root(bar + 1)];
        let last = out.iter().rev().find_map(|n| n.0);
        let last = last.map_or_else(|| nearest(4, here[0]), |d| d.clamp(0, 8));
        let mut sing = |notes: Vec<Sung>, late: f64, gap: f64| {
            for (i, (d, len)) in notes.into_iter().enumerate() {
                if i == 0 && late > 0.0 && len > late {
                    out.push((None, late));
                    out.push((Some(d), len - late));
                } else {
                    out.push((Some(d), len));
                }
            }
            // (Whoever sings has to breathe.)
            if gap > 0.0
                && let Some(last) = out.last_mut()
                && last.1 >= 1.0 + gap
            {
                last.1 -= gap;
                out.push((None, gap));
            }
        };
        let run = |way: i64| -> Vec<Sung> {
            let from = nearest(last + way, here[0]);
            (climb.iter().zip(0..))
                .map(|(len, k)| (from + way * k, *len))
                .collect()
        };
        bar += match what {
            Say => {
                sing(moved(&cell, split, here), late, gap);
                2
            }
            Turn => {
                sing(moved(&upside, split, here), late, gap);
                2
            }
            Half => {
                sing(moved(&first, split, [here[0]; 2]), late, 0.0);
                1
            }
            Climb => {
                sing(run(1), 0.0, 0.0);
                1
            }
            Fall => {
                sing(run(-1), 0.0, 0.0);
                1
            }
            Top => {
                let high = nearest(last.max(5) + 2, here[0]);
                top = Some((out.len(), here[0]));
                out.extend(peak.iter().map(|(by, len)| (by.map(|by| high + by), *len)));
                1
            }
            Back(n) => {
                let mut left = f64::from(*n) * 4.0;
                let mut again = Vec::new();
                for (d, len) in &out {
                    if left <= 0.0 {
                        break;
                    }
                    again.push((*d, len.min(left)));
                    left -= len;
                }
                out.extend(again);
                usize::from(*n)
            }
            Hold => {
                sing(vec![(nearest(last, here[0]), 4.0)], 0.0, gap);
                1
            }
            Breathe => {
                out.push((Some(nearest(last, here[0])), 2.0));
                out.push((None, 2.0));
                1
            }
            Home => {
                let home = if last > 4 { 8 } else { 1 };
                sing(vec![(nearest(home, here[0]), 4.0)], 0.0, gap);
                1
            }
        };
    }
    // (The top is the next note of its chord above all the others: no more
    // of a leap than that.)
    if let Some((t, root)) = top {
        let others = (out.iter().enumerate()).filter(|(i, _)| !(t..t + peak.len()).contains(i));
        let most = others.filter_map(|(_, n)| n.0).max().unwrap_or(4);
        let high = (most + 1..most + 8).find(|d| in_chord(*d, root));
        let high = high.unwrap_or(most + 1);
        for (n, (by, _)) in out.iter_mut().skip(t).zip(peak) {
            n.0 = by.map(|by| high + by);
        }
    }
    let heights = || out.iter().filter_map(|n| n.0);
    let (low, high) = (heights().min().unwrap_or(1), heights().max().unwrap_or(1));
    let by = 7 * ((9 - low - high) as f64 / 14.0).round() as i64;
    // (Where nothing was called the top, the highest held note is.)
    let summit = peak.iter().position(|p| p.0 == Some(0)).unwrap_or(0);
    let hard = top.map(|t| t.0 + summit).or_else(|| {
        let held = (out.iter().enumerate()).filter(|(_, n)| n.0.is_some() && n.1 >= 1.5);
        held.max_by_key(|(i, n)| (n.0, *i)).map(|x| x.0)
    });
    // (And as often as not nobody leans on it.)
    let hard = hard.filter(|_| marked);
    let mut beats = 0.0;
    let mut words = Vec::new();
    for (i, (d, len)) in out.iter().enumerate() {
        let left = 4.0 * bars as f64 - beats;
        if left <= 0.0 {
            break;
        }
        let len = len.min(left);
        beats += len;
        let d = d.map_or("-".to_owned(), |d| (d + by).to_string());
        words.push(if hard == Some(i) {
            format!("({d} {} hard)", beats_as(len))
        } else if (len - 1.0).abs() < 1e-9 {
            d
        } else {
            format!("({d} {})", beats_as(len))
        });
    }
    (format!("(tune {})", words.join(" ")), high - low)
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
                // (A note is said again more than one thinks: in 2,700 melodies
                // people wrote, one move in five goes nowhere, and only one in
                // six leaps more than a third.)
                let step = match dice() {
                    d if k == leap => 2 + (d * 3.0) as i64,
                    d if d < 0.3 => 0,
                    _ => 1,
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
    let text = format!("{x:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn in_chord(d: i64, root: i64) -> bool {
    matches!((d - root).rem_euclid(7), 0 | 2 | 4)
}

/// The degree nearest `d` that is in the triad on `root`.
fn nearest(d: i64, root: i64) -> i64 {
    let near = (0..4).flat_map(|k| [d - k, d + k]);
    near.into_iter().find(|x| in_chord(*x, root)).unwrap_or(d)
}

#[cfg(test)]
mod tests {
    use super::strokes;

    #[test]
    fn strokes_are_sung_where_they_fall() {
        let of = |line: &str| strokes(line);
        assert_eq!(of("X-----x-X-------"), Some((vec![1.5, 0.5, 2.0], 0.0)));
        assert_eq!(of("--x---x---------"), Some((vec![1.5, 2.5], 0.5)));
        // Too near the end to be a note, or the only one.
        assert_eq!(of("x--------------x"), None);
        assert_eq!(of("----x-----------"), None);
        assert_eq!(of("----------------"), None);
    }
}
