//! What happens when a rule is applied again and again? Look at the
//! writing only. A filter for short, bounded developments, **not** a
//! measure of musical quality.

use super::eval::{Eval, Here, R, Value};
use super::prims::{edits_in, given_last, size};
use super::read::{Form, Node};
use crate::pattern::time::Q;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Debug)]
pub struct Growth {
    pub distinct: usize,
    /// First observed recurrence consistent with the rest of the row.
    /// Includes a cycle reached after a transient. None if not yet seen.
    pub period: Option<usize>,
    /// Includes the original, at zero distance from itself.
    pub versions: Vec<Version>,
    /// No more than a quarter of the attack credit lost on the final step
    /// relative to the original.
    pub near_home: bool,
}

#[derive(Debug)]
pub struct Version {
    pub from_last: f64,
    pub from_first: f64,
    /// Fraction of original attacks still at the same time, of the same
    /// duration and degree (or on the same drum with the same accent).
    pub kept: f64,
    pub range: Option<(i64, i64)>,
    pub per_bar: f64,
    pub longest_run: usize,
    bounded: bool,
}

#[derive(PartialEq)]
enum Kind {
    Degree(i64),
    Written(String),
    Stroke(char),
}

impl Kind {
    fn degree(&self) -> Option<i64> {
        match self {
            Self::Degree(d) => Some(*d),
            _ => None,
        }
    }
}

#[derive(PartialEq)]
struct Attack {
    kind: Kind,
    len: Q,
    contour: Ordering,
}

#[derive(PartialEq)]
struct Phrase {
    bars: Q,
    // Absolute time and lane: turning a rhythm, even by one step, matters.
    attacks: BTreeMap<(Q, Rc<str>), Attack>,
    longest_run: usize,
    // In a grid, do not let a thin line hide a crowded one.
    busiest: f64,
}

fn notes(n: &Node, out: &mut Phrase) -> Option<()> {
    let lane: Rc<str> = "tune".into();
    let mut run = 0;
    let mut item = |note: &Node| {
        if matches!(note.form, Form::Remark(_)) {
            return Some(());
        }
        let (what, more) = note
            .list()
            .and_then(<[Node]>::split_first)
            .unwrap_or((note, &[]));
        let beats = match more.first().map(|b| &b.form) {
            Some(Form::Num(b, _)) => *b,
            _ => Q::BAR,
        };
        let len = beats.over(Q::bars(4)).ok().filter(|l| *l > Q::ZERO)?;
        if matches!(what.word(), Some("-" | "rest")) {
            run = 0;
        } else {
            let kind = match what.form {
                Form::Num(d, _) if d.den() == 1 => Kind::Degree(d.num()),
                _ => Kind::Written(what.to_string()),
            };
            let last = out.attacks.last_key_value().map(|(_, a)| &a.kind);
            let contour = match (kind.degree(), last.and_then(Kind::degree)) {
                (Some(d), Some(prev)) => d.cmp(&prev),
                _ => Ordering::Equal,
            };
            run = if last == Some(&kind) { run + 1 } else { 1 };
            out.longest_run = out.longest_run.max(run);
            out.attacks
                .insert((out.bars, lane.clone()), Attack { kind, len, contour });
        }
        out.bars = out.bars.plus(len).ok()?;
        Some(())
    };
    if n.head() == Some("tune") {
        n.list()?.iter().skip(1).try_for_each(item)
    } else {
        for part in n.list()?.iter().skip(1) {
            if part.head() == Some("tune") {
                part.list()?.iter().skip(1).try_for_each(&mut item)?;
            } else {
                item(part)?;
            }
        }
        Some(())
    }
}

fn steps(text: &Node) -> Option<Vec<char>> {
    let Form::Text(t) = &text.form else {
        return None;
    };
    let steps: Vec<_> = t
        .chars()
        .filter(|c| !matches!(c, '|' | ' ' | '\n'))
        .collect();
    (!steps.is_empty()).then_some(steps)
}

fn strokes(lines: Vec<(Rc<str>, Vec<char>)>, out: &mut Phrase) -> Option<()> {
    let n = lines.iter().map(|(_, l)| l.len()).max()?;
    // Short lines repeat to fill the longest. Bound expansion on user text.
    if n.checked_mul(lines.len())? > 4096 {
        return None;
    }
    out.bars = Q::sixteenths(n as i64);
    for (lane, pattern) in lines {
        let mut hits = 0;
        for (k, &stroke) in pattern.iter().cycle().take(n).enumerate() {
            let count = match stroke {
                '-' | '.' | '=' => continue,
                'o' | 'x' | 'X' | '~' | ',' => 1,
                '2'..='8' => stroke.to_digit(10)?,
                _ => return None,
            };
            hits += count;
            let len = Q::sixteenths(1).over(Q::bars(count.into())).ok()?;
            for j in 0..count {
                let at = Q::sixteenths(k as i64)
                    .plus(len.times(j.into()).ok()?)
                    .ok()?;
                out.attacks.insert(
                    (at, lane.clone()),
                    Attack {
                        kind: Kind::Stroke(stroke),
                        len,
                        contour: Ordering::Equal,
                    },
                );
            }
        }
        out.busiest = out.busiest.max(hits as f64 / out.bars.to_f64());
    }
    Some(())
}

fn phrase(n: &Node) -> Option<Phrase> {
    let mut out = Phrase {
        bars: Q::ZERO,
        attacks: BTreeMap::new(),
        longest_run: 0,
        busiest: 0.0,
    };
    let parts = n.list()?.iter().skip(1);
    match n.head()? {
        "tune" | "seq" => notes(n, &mut out)?,
        "pulse" => strokes(vec![("pulse".into(), steps(n.list()?.get(1)?)?)], &mut out)?,
        "grid" => {
            let mut lines = Vec::new();
            for item in parts {
                let [drum, text] = item.list()? else {
                    return None;
                };
                lines.push((drum.word()?.into(), steps(text)?));
            }
            strokes(lines, &mut out)?;
        }
        _ => return None,
    }
    (out.bars > Q::ZERO).then_some(out)
}

fn flag(yes: bool) -> f64 {
    f64::from(u8::from(yes))
}

/// One unmatched attack costs one. At a matched onset, a changed length
/// costs 1/4, changed direction 1/4 and absolute pitch up to 1/2 (four
/// scale steps). Thus a small transposition is cheaper than changing the
/// contour, and an extra attack does not misalign the whole suffix.
fn compare(a: &Phrase, b: &Phrase) -> (f64, f64) {
    let mut credit = 0.0;
    let mut same = 0;
    for (key, x) in &a.attacks {
        let Some(y) = b.attacks.get(key) else {
            continue;
        };
        if x.kind == y.kind && x.len == y.len {
            same += 1;
        }
        let pitch = match (x.kind.degree(), y.kind.degree()) {
            (Some(d), Some(e)) => d.abs_diff(e).min(4) as f64 / 4.0,
            _ => flag(x.kind != y.kind),
        };
        credit +=
            1.0 - 0.5 * pitch - 0.25 * flag(x.len != y.len) - 0.25 * flag(x.contour != y.contour);
    }
    let total = a.attacks.len().max(b.attacks.len());
    let span = a.bars.min(b.bars).to_f64() / a.bars.max(b.bars).to_f64();
    let distance = if total == 0 {
        1.0 - span
    } else {
        1.0 - span * credit / total as f64
    };
    (distance, same as f64 / a.attacks.len().max(1) as f64)
}

/// A nonempty row of literal `(tune (degree beats) ...)`, `(seq (tune ...)
/// ...)`, `(grid (drum "...") ...)` or `(pulse "..." music)`. Four beats
/// per bar. Compare written attacks, not spelling, expression marks, rests
/// subdivided into shorter rests, bar grouping, or the music under a pulse.
/// Ghosts count even when cool players would omit them. A pulse's `=`
/// delegates to the music, so writes no attack here. Unknown pitches
/// (including chord words) are opaque attacks without a numeric range or
/// contour. Missing or unevaluated durations count as one beat. No evaluation.
pub fn describe(row: &[Node]) -> Option<Growth> {
    let phrases: Vec<_> = row.iter().map(phrase).collect::<Option<_>>()?;
    let first = phrases.first()?;
    let mut last = first;
    let mut versions = Vec::new();
    let mut distinct = 0;
    let mut period = None;
    for (i, p) in phrases.iter().enumerate() {
        let earlier = phrases.iter().take(i).rposition(|q| q == p);
        if let Some(j) = earlier {
            if period.is_none()
                && phrases
                    .iter()
                    .skip(i)
                    .zip(phrases.iter().skip(j))
                    .all(|(a, b)| a == b)
            {
                period = Some(i - j);
            }
        } else {
            distinct += 1;
        }
        let degrees = p.attacks.values().filter_map(|a| a.kind.degree());
        let range = degrees.clone().min().zip(degrees.max());
        let per_bar = p.attacks.len() as f64 / p.bars.to_f64();
        // Stay inside rewriting.vau's folded degrees, one to six notes per
        // bar. For percussion leave at least a quarter of each lane open.
        let bounded = if p.longest_run > 0 {
            range.is_none_or(|(lo, hi)| lo >= -1 && hi <= 9)
                && (1.0..=6.0).contains(&per_bar)
                && p.longest_run <= 4
        } else {
            per_bar >= 2.0 && p.busiest <= 12.0
        };
        let (from_first, kept) = compare(first, p);
        versions.push(Version {
            from_last: compare(last, p).0,
            from_first,
            kept,
            range,
            per_bar,
            longest_run: p.longest_run,
            bounded,
        });
        last = p;
    }
    let near_home = versions.last()?.from_first <= 0.25;
    Some(Growth {
        distinct,
        period,
        versions,
        near_home,
    })
}

impl Growth {
    // A recognisable quarter must remain even in the worst version.
    // Take no step losing more than half the attack credit, including
    // the final jump back to the original.
    fn passes(&self) -> bool {
        self.distinct == self.versions.len()
            && self
                .versions
                .iter()
                .skip(1)
                .all(|v| v.bounded && v.kept >= 0.25 && v.from_last <= 0.5)
            && self.versions.last().is_some_and(|v| v.from_first <= 0.5)
    }

    // Fallback only. Non-overlapping bands: prefer bounded motion, then no repeats.
    // Within a band, reward keeping the opening throughout, a short way
    // home at the end and modest but audible changes on every step.
    fn fitness(&self) -> f64 {
        let mut kept = 0.0;
        // An occasional close return can mask losing every single note in
        // between. Reward a floor on retention as well as its mean.
        let mut least: f64 = 1.0;
        let mut worst: f64 = 0.0;
        let mut home = 0.0;
        let mut bounded = true;
        for v in self.versions.iter().skip(1) {
            bounded &= v.bounded;
            kept += v.kept;
            least = least.min(v.kept);
            worst = worst.max((v.from_last - 0.18).abs());
            home = v.from_first;
        }
        let n = self.versions.len().saturating_sub(1).max(1) as f64;
        4.5 * flag(bounded)
            + 1.5 * flag(self.distinct == self.versions.len())
            + self.distinct.saturating_sub(1) as f64 / n
            + 0.4 * kept / n
            + 0.25 * least
            - 0.3 * home
            - 0.3 * worst
    }
}

fn trial(ev: &mut Eval, here: &Here, start: &Node, rule: &Node, steps: i64) -> R<Vec<Node>> {
    let quote = Node {
        at: rule.at.clone(),
        form: Form::Word("quote".into()),
    };
    let mut edits = Vec::new();
    edits_in(rule, here, 0, &mut edits)?;
    let mut now = start.clone();
    let mut row = vec![now.clone()];
    for _ in 0..steps {
        for edit in &edits {
            let asked = given_last(edit, given_last(&quote, now));
            let Value::Code(next) = ev.eval(&asked, here)? else {
                return edit.fault("an edit gives back an expression");
            };
            ev.making(rule, size(&next))?;
            now = next;
        }
        row.push(now.clone());
    }
    Ok(row)
}

/// `(fittest 6 motif '(rules (then (lifted 2)) (then crowned fuller)))`.
/// Like `rewrite`, each deterministic edit gets the written phrase quoted.
/// No installation or playing of a phrase. Draw uniformly among all that
/// pass; do not turn a preference for small changes into the same ending
/// for every song. If none pass, still give back the best available.
pub(super) fn fittest(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [n, seed, rules] = x else {
        return call.fault("(fittest steps written rules)");
    };
    let steps = ev.whole(n, here)?;
    if !(1..=16).contains(&steps) {
        return n.fault("try a rule for 1 to 16 steps");
    }
    let (Value::Code(start), Value::Code(list)) = (ev.eval(seed, here)?, ev.eval(rules, here)?)
    else {
        return call.fault("fittest takes a written phrase and written rules");
    };
    let Some([_, choices @ ..]) = list.list().filter(|_| list.head() == Some("rules")) else {
        return rules.fault("expected '(rules rule ...)");
    };
    if !(1..=32).contains(&choices.len()) {
        return rules.fault("try 1 to 32 rules");
    }
    let mut passed = Vec::new();
    let mut fallback = Vec::new();
    let mut best = f64::NEG_INFINITY;
    for rule in choices {
        let row = trial(ev, here, &start, rule, steps)?;
        let Some(growth) = describe(&row) else {
            return rule.fault("expected written tunes, a grid or a pulse throughout");
        };
        if growth.passes() {
            passed.push(rule);
        } else if passed.is_empty() {
            let score = growth.fitness();
            if score > best {
                best = score;
                fallback.clear();
            }
            if score == best {
                fallback.push(rule);
            }
        }
    }
    let pool = if passed.is_empty() { fallback } else { passed };
    let pick = (ev.draw(call) * pool.len() as f64) as usize;
    match pool.get(pick) {
        Some(&rule) => Ok(Value::Code(rule.clone())),
        None => call.fault("no rule to choose from"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{WORDS, read::read, shelf};
    use super::*;

    fn study(text: &str) -> Growth {
        describe(&read("trial", text).unwrap()).unwrap()
    }

    #[test]
    fn periods_after_a_transient_and_notes_across_bar_lines() {
        let start = "(seq (tune (3 2) (1 2)) (tune (1 2) (1 1) (5 1)))";
        let one = "(tune (3 2) (1 2) (1 2) (1 1) (5 1))";
        let two = "(tune (3 2) (1 2) (1 2) (- 1) (6 1))";
        let g = study(&format!("{start} {one} {two} {one}"));
        assert_eq!((g.distinct, g.period), (2, Some(2)));
        assert!(g.near_home);
        let v = &g.versions[2];
        assert_eq!(v.range, Some((1, 6)));
        assert_eq!(v.per_bar, 2.0);
        assert_eq!(v.kept, 0.6);
        assert_eq!(v.longest_run, 2);
        assert_eq!(g.versions[0].longest_run, 3);
        assert_eq!(v.from_first, g.versions[3].from_last);
        assert_eq!(g.versions[3].from_first, 0.0);
        assert_eq!(study(&format!("{one} {two} {two}")).period, Some(1));
        assert_eq!(
            study(&format!("{one} {two} {one} {one} {one}")).period,
            Some(1)
        );
    }

    #[test]
    fn marks_are_not_edits_and_chord_words_are_opaque() {
        let g = study(
            "(seq (tune (8 2 hard) (3 1 soft) (5 1 (bend -2))) (rest 2) (tune (^5 2)))
                     (tune (8 2) 3 5 (- 2) (^5 2))
                     (tune (8 2) 3 5 (- 2) (^7 2))",
        );
        assert_eq!(g.distinct, 2);
        assert_eq!(g.versions[1].from_last, 0.0);
        assert_eq!(g.versions[2].kept, 0.75);
        assert_eq!(g.versions[2].range, Some((3, 8)));
        assert_eq!(g.versions[2].per_bar, 2.0);
    }

    #[test]
    fn contour_duration_and_position_all_count() {
        let from = "(tune (2 1) (3 1) (4 1) (- 1))";
        let distance = |to: &str| study(&format!("{from} {to}")).versions[1].from_first;
        let raised = distance("(tune (3 1) (4 1) (5 1) (- 1))");
        let bent = distance("(tune (3 1) (2 1) (5 1) (- 1))");
        let short = distance("(tune (2 1) (3 1) (4 1/2) (- 3/2))");
        let late = distance("(tune (2 1) (3 1) (- 1) (4 1))");
        assert!(0.0 < raised && raised < bent);
        assert!(0.0 < short && short < late);
        assert_eq!(distance("(tune (2 2/2) (3 1) (4 1) (- 1))"), 0.0);
    }

    #[test]
    fn drum_lines_repeat_and_rolls_count_each_stroke() {
        let g = study(
            r#"(grid (kick "X---") (snare "----3---"))
                       (grid (kick "X---|X---") (snare "----3---"))
                       (grid (kick "x---|x---") (snare "----3---"))"#,
        );
        assert_eq!(g.distinct, 2);
        assert_eq!(g.versions[0].per_bar, 10.0);
        assert_eq!(g.versions[2].kept, 0.6);
        assert!(!study(r#"(pulse "X---x---" unheard) (pulse "-X---x--" unheard)"#).near_home);
    }

    const OPENING: &str = "(tune (1 1) (3 1) (2 1) (5 1) (1 1) (3 1) (2 1) (4 1))";

    fn writer(n: u64) -> (Eval, Here) {
        let here = Here {
            names: Default::default(),
            world: Default::default(),
        };
        let mut ev = Eval::new(Box::new(shelf));
        ev.number = n;
        ev.learn(WORDS, &here).unwrap();
        ev.text("writer", "(use \"rewriting\")", &here).unwrap();
        (ev, here)
    }

    fn choose(n: u64, call: &str) -> String {
        let (mut ev, here) = writer(n);
        let asked = read("trial", call).unwrap();
        let Value::Code(won) = ev.eval(&asked[0], &here).unwrap() else {
            panic!()
        };
        assert!(ev.song.versions.is_empty());
        assert!(ev.song.music.events.is_empty());
        assert_eq!(ev.drawn.values().sum::<u64>(), 1);
        won.to_string()
    }

    #[test]
    fn dull_rules_lose_but_the_winner_is_not_always_the_same() {
        let call = format!(
            "(fittest 6 '{OPENING} '(rules (then mirrored) (then (lifted 0)) (then emptier) (then fuller) (then (lifted 1)) (then (lifted -1))))"
        );
        let winners: std::collections::BTreeSet<_> =
            (83008..83024).map(|n| choose(n, &call)).collect();
        assert_eq!(
            winners,
            std::collections::BTreeSet::from([
                "(then (lifted 1))".to_owned(),
                "(then (lifted -1))".to_owned()
            ])
        );
        assert_eq!(choose(83000, &call), choose(83000, &call));
    }

    #[test]
    fn a_crown_folds_but_does_not_grow_forever() {
        let (mut ev, here) = writer(83000);
        let pair = read("trial", "(tune (1 1) (3 1) (2 1) (1 1)) crowned").unwrap();
        let row = trial(&mut ev, &here, &pair[0], &pair[1], 8).unwrap();
        let endings: Vec<_> = row
            .iter()
            .map(|n| {
                phrase(n)
                    .unwrap()
                    .attacks
                    .last_key_value()
                    .unwrap()
                    .1
                    .kind
                    .degree()
                    .unwrap()
            })
            .collect();
        assert_eq!(endings, [1, 4, 7, 3, 6, 9, 5, 8, 4]);
        assert!(describe(&row[..=6]).unwrap().passes());
        let longer = describe(&row).unwrap();
        assert_eq!(longer.period, Some(7));
        assert!(!longer.passes());
    }

    #[test]
    fn four_good_rules_share_each_hand_equally() {
        let call = format!(
            "(fittest 6 '{OPENING} '(rules mirrored (lifted 1) (lifted -1) crowned (then crowned (lifted -2))))"
        );
        let mut counts = BTreeMap::new();
        for n in 83008..83040 {
            *counts.entry(choose(n, &call)).or_insert(0) += 1;
        }
        assert_eq!(counts.len(), 4, "{counts:?}");
        assert!(counts.values().all(|&c| c == 8), "{counts:?}");
    }

    #[test]
    fn out_of_bounds_novelty_loses_even_to_a_fixed_rule() {
        let fixed = study(&format!("{OPENING} {OPENING}")).fitness();
        for bad in [
            OPENING.replace("(4 1)", "(10 1)"),
            OPENING.replace(" 1)", " 1/2)"),
            "(tune (3 1) (3 1) (3 1) (3 1) (3 1) (4 3))".to_string(),
            "(tune (- 8))".to_string(),
        ] {
            assert!(study(&format!("{OPENING} {bad}")).fitness() + 0.25 < fixed);
        }
    }

    #[test]
    fn a_pulse_need_not_even_name_playable_music() {
        assert_eq!(
            choose(
                83000,
                r#"(fittest 6 '(pulse "X-------x-------" missing) '(rules mirrored (lifted 1) crowned))"#
            ),
            "(lifted 1)"
        );
    }

    #[test]
    fn even_bounded_random_walks_lose_to_a_changing_ending() {
        let mut theme = OPENING.to_string();
        for d in [5, 6, 7, 8, 9, 3] {
            theme.push_str(&OPENING.replace("(4 1)", &format!("({d} 1)")));
        }
        assert!(study(&theme).passes());
        let good = study(&theme).fitness();
        for n in 83000..83050 {
            let mut walk = OPENING.to_string();
            let mut pitches = [1_i64, 3, 2, 5, 1, 3, 2, 4];
            let mut dice = n;
            for _ in 0..6 {
                walk.push_str("(tune");
                for pitch in &mut pitches {
                    dice = seed::mix(dice, n);
                    // Move every note one degree either way; reflect at the walls.
                    *pitch += if *pitch == -1 || (*pitch < 9 && dice & 1 == 0) {
                        1
                    } else {
                        -1
                    };
                    walk.push_str(&format!(" ({pitch} 1)"));
                }
                walk.push(')');
            }
            let bad = study(&walk);
            assert!(!bad.passes());
            assert!(bad.fitness() + 0.25 < good, "{n}: {bad:?}");
        }
    }
}
