//! Voices that go together: what is free in a fugue is written against what
//! is given, note for note, for the whole song at once.
//!
//! A free line is a path through half bars: in each a figure (one of a few
//! common ones, or one of the subject's own, or that upside down) from some
//! note of the key. The cheapest path is taken, where parallel fifths and
//! octaves, clashes nobody resolves, awkward leaps and crossed voices cost,
//! and contrary motion, a missing third, a beat nobody else strikes, and a
//! suspension that falls to its resolution are worth something.

use super::eval::{Eval, Here, R, Value};
use super::ground::name;
use super::prims::mode;
use super::read::{At, Form, Node};
use crate::pattern::time::Q;
use std::rc::Rc;

/// Eighths in a slot (half a bar); a figure's notes are in sixteenths.
const SLOT: usize = 4;
const BEAM: usize = 14;
/// First notes tried from each state.
const FIRSTS: usize = 6;
const PARALLEL: f32 = 60.0;

/// A written note: its degree (none for a rest) and its sixteenths.
type Written = (Option<i64>, usize);
/// A note sung: its pitch, its sixteenths, and whether it is the one before
/// it held on; and half a bar of them.
type Sung = (Option<i32>, usize, bool);
type Slot = Vec<Sung>;
/// What is given, or echoed: how many octaves off, how late, how many steps up.
type Way = (i32, usize, i64);
/// Who has a line, and what is written there.
type Given = (Rc<str>, Node);
/// A figure as listed: held on, its cost, its notes.
type Plain = (bool, f32, &'static [(usize, i32)]);
/// A figure: whether its first note is the last one held on, and each
/// note's sixteenths and its steps from the note before it.
struct Figure {
    tied: bool,
    notes: Vec<(usize, i32)>,
    cost: f32,
}

/// What stands under every eighth of the song.
#[derive(Default)]
struct Under {
    chord: Vec<u16>,
    third: Vec<i32>,
    root: Vec<i32>,
    scale: Vec<u16>,
    /// A block begins here: nothing is held over into it.
    fresh: Vec<bool>,
    /// From here on the last chord is held.
    rest: usize,
    /// Bars of three: the fourth beat is written and not heard.
    three: bool,
}

/// A line on the grid of eighths: what sounds, and whether it begins there.
#[derive(Clone, Default)]
struct Line {
    on: Vec<Option<i32>>,
    hit: Vec<bool>,
}

impl Line {
    fn silent(len: usize) -> Self {
        Self {
            on: vec![None; len],
            hit: vec![false; len],
        }
    }

    fn at(&self, t: usize) -> Option<i32> {
        self.on.get(t).copied().flatten()
    }

    fn struck(&self, t: usize) -> bool {
        self.hit.get(t).copied().unwrap_or(false)
    }

    /// `notes` (pitch, sixteenths) from eighth `from`, and not past `to`.
    fn write(&mut self, from: usize, to: usize, notes: &[Sung]) {
        let mut at = 2 * from;
        for (p, len, tied) in notes {
            for t in at.div_ceil(2)..(at + len).div_ceil(2) {
                if t >= to {
                    break;
                }
                if let Some(x) = self.on.get_mut(t) {
                    *x = *p;
                }
                if let Some(x) = self.hit.get_mut(t) {
                    *x = p.is_some() && !tied && t == at.div_ceil(2);
                }
            }
            at += len;
        }
    }
}

/// Where a bass sits.
const BASS: i32 = 44;

/// How a voice is seated: about where it sings.
fn seat(who: &str) -> i32 {
    match who {
        "solo" => 79,
        "treble" | "violins" => 76,
        "alto" => 67,
        "violas" => 62,
        "tenor" | "cellos" => 57,
        "bass" => BASS,
        _ => 64,
    }
}

/// What everyone who may be hired for such a seat can play: an alto may be
/// a viola or a clarinet, the violas' part a horn's. (A part with a
/// note out of reach is moved an octave whole, onto its neighbour.)
fn within(seat: i32) -> (i32, i32) {
    match seat {
        76 => (60, 86),
        67 => (52, 81),
        62 => (50, 77),
        57 => (43, 70),
        BASS => (31, 57),
        _ => (0, 127),
    }
}

const fn has(tones: u16, pitch: i32) -> bool {
    tones & (1 << pitch.rem_euclid(12)) != 0
}

/// The clash of two notes, by the half tones between them.
fn clash(apart: i32) -> f32 {
    match apart.rem_euclid(12) {
        1 | 11 => 14.0,
        2 | 10 => 10.0,
        6 => 7.0,
        _ => 0.0,
    }
}

fn weight(t: usize) -> f32 {
    match t % 4 {
        0 => 1.0,
        2 => 0.85,
        _ => 0.25,
    }
}

/// Whether two voices go from one perfect fifth or octave to the next.
fn parallel(a: (i32, i32), b: (i32, i32), inverts: bool) -> bool {
    let ((a0, a1), (b0, b1)) = (a, b);
    let (was, is) = ((a0 - b0).rem_euclid(12), (a1 - b1).rem_euclid(12));
    let perfect = |x: i32| x == 0 || x == 7 || x == 5;
    let fifth = |low: i32, high: i32| (high - low).abs().rem_euclid(12) == 7;
    let still = a0 == a1 || b0 == b1;
    let same = (a1 > a0) == (b1 > b0);
    if still || !same || was != is || !perfect(is) {
        return false;
    }
    is == 0 || inverts || (fifth(a0, b0) && fifth(a1, b1))
}

/// The cost of one note at one time, whatever came before it.
#[derive(Clone, Copy, Default)]
struct Cost {
    own: f32,
    sour: f32,
}

/// One voice's work: the others it is written against.
struct Desk<'a> {
    under: &'a Under,
    others: Vec<&'a Line>,
    seat: i32,
    seats: Vec<i32>,
    inverts: bool,
    low: i32,
    table: Vec<Cost>,
    seed: u64,
}

/// How far a voice may go from its seat.
const REACH: i32 = 14;

impl<'a> Desk<'a> {
    fn new(
        under: &'a Under,
        others: Vec<&'a Line>,
        seat: i32,
        seats: Vec<i32>,
        inverts: bool,
        seed: u64,
    ) -> Self {
        let mut desk = Self {
            under,
            others,
            seat,
            seats,
            inverts,
            low: seat - REACH,
            table: Vec::new(),
            seed,
        };
        let mut table = Vec::new();
        for t in 0..under.chord.len() {
            for p in desk.low..=seat + REACH {
                table.push(desk.price(t, p));
            }
        }
        desk.table = table;
        desk
    }

    fn cost(&self, t: usize, p: i32) -> Cost {
        let far = Cost {
            own: 40.0,
            sour: 0.0,
        };
        let Ok(x) = usize::try_from(p - self.low) else {
            return far;
        };
        let wide = (2 * REACH + 1) as usize;
        if x >= wide {
            return far;
        }
        self.table.get(t * wide + x).copied().unwrap_or(far)
    }

    fn price(&self, t: usize, p: i32) -> Cost {
        // (Nobody hears the fourth beat of a bar of three.)
        let w = if self.under.three && t % 8 >= 6 {
            0.0
        } else {
            weight(t)
        };
        let far = (p - self.seat).abs();
        let mut own = if far > 7 {
            0.35 + 0.8 * (far - 7) as f32
        } else {
            0.05 * far as f32
        };
        let (lowest, highest) = within(self.seat);
        if !self.inverts && !(lowest..=highest).contains(&p) {
            own += 25.0;
        }
        let chord = self.under.chord.get(t).copied().unwrap_or(0xFFF);
        let third = self.under.third.get(t).copied().unwrap_or(0);
        if !has(chord, p) {
            own += 3.0 * w;
            // (What hangs into the last chord has a beat to fall.)
            if t >= self.under.rest.saturating_add(2) {
                own += 30.0;
            }
        }
        let mut sour = 0.0;
        let mut there = 0u16;
        let lowest = self.others.iter().filter_map(|l| l.at(t)).min();
        for (l, seat) in self.others.iter().zip(&self.seats) {
            let Some(q) = l.at(t) else { continue };
            there |= 1 << q.rem_euclid(12);
            let mut c = clash(p - q);
            // (One held over from before is let fall to its resolution.)
            if c > 0.0 && !l.struck(t) {
                let next = (t + 1..t + 5).filter_map(|u| l.at(u)).find(|x| *x != q);
                if next.is_some_and(|x| (1..=2).contains(&(q - x))) {
                    c *= 0.3;
                }
            }
            // (A fourth over the lowest voice wants to fall.)
            let four = (p - q).abs().rem_euclid(12) == 5;
            let bass = lowest.is_some_and(|l| q == l && p > q || p < l);
            if four && bass || self.inverts && matches!((p - q).rem_euclid(12), 5 | 7) {
                c += 4.0;
            }
            sour += c * w;
            let crossed = (*seat > self.seat && p >= q) || (*seat < self.seat && p <= q);
            if crossed && !self.inverts {
                own += 2.5 + 0.2 * (p - q).abs() as f32;
            }
        }
        // (The bass gives a chord its root more often than not, and the last
        // one always; on a fifth it would hang.)
        if self.seat <= BASS && !self.inverts {
            let root = self.under.root.get(t).copied().unwrap_or(0);
            let on = (p - root).rem_euclid(12);
            own += match on {
                0 => -w,
                7 => 1.5 * w,
                _ if t >= self.under.rest => 30.0,
                _ => 0.0,
            };
            if on == 7 && t >= self.under.rest {
                own += 30.0;
            }
        }
        if t.is_multiple_of(2) && has(chord, p) {
            let is_third = p.rem_euclid(12) == third;
            if !has(there, p) {
                own -= if is_third { 1.8 } else { 0.8 };
            } else if is_third {
                own += 1.2;
            }
        }
        Cost { own, sour }
    }

    /// What it costs to go from `was` to `now` at `t`, against the others.
    fn moved(&self, was: Option<i32>, now: i32, t: usize, back: usize) -> f32 {
        let (Some(was), Some(before)) = (was, t.checked_sub(back)) else {
            return 0.0;
        };
        if was == now {
            return 0.0;
        }
        let mut out = 0.0;
        for l in &self.others {
            let (Some(a), Some(b)) = (l.at(before), l.at(t)) else {
                continue;
            };
            if a == b {
                continue;
            }
            if parallel((was, now), (a, b), self.inverts) {
                out += PARALLEL;
            }
            let same = (now > was) == (b > a);
            out += if same { 0.5 } else { -0.7 };
            if same && matches!((now - b).rem_euclid(12), 0 | 7) && (now - was).abs() > 2 {
                out += 2.5;
            }
        }
        out
    }

    /// The note `by` steps from `p` in what is in key at `t`.
    fn step(&self, p: i32, by: i32, t: usize) -> i32 {
        let scale = self.under.scale.get(t).copied().unwrap_or(0xFFF);
        let (mut p, way) = (p, by.signum());
        for _ in 0..by.abs() {
            for _ in 0..12 {
                p += way;
                if has(scale, p) {
                    break;
                }
            }
        }
        p
    }

    /// A line's own cost of going from one note to the next.
    fn leap(&self, last: i32, p: i32, before: i32, t: usize) -> f32 {
        let by = p - last;
        let mut out = match by.abs() {
            0 => 2.2,
            1 | 2 => 0.0,
            3 | 4 => 0.8,
            5 | 7 => 1.8,
            12 => 2.5,
            6 => 7.0,
            8 | 9 => 4.0,
            _ => 14.0,
        };
        if by.abs() == 3 && self.step(last, by.signum(), t) == p {
            out += 5.0;
        }
        if before.abs() >= 5 {
            let on = by.signum() == before.signum();
            out += match (on, by.abs()) {
                (true, 3..) => 3.0,
                (true, _) => 0.8,
                (false, 1 | 2) => -0.6,
                _ => 0.0,
            };
        }
        if by != 0 && by == -before {
            out += 0.7;
        }
        out
    }
}

/// Where a line has got to.
#[derive(Clone)]
struct State {
    cost: f32,
    last: Option<i32>,
    /// The move that got it there, and what sounded an eighth and two ago.
    by: i32,
    ago: [Option<i32>; 2],
    /// A clash held into, still to be resolved.
    pending: f32,
    figure: usize,
    /// Which state it came from, and what it wrote since.
    from: usize,
    wrote: Slot,
}

impl State {
    fn begin() -> Self {
        Self {
            cost: 0.0,
            last: None,
            by: 0,
            ago: [None; 2],
            pending: 0.0,
            figure: usize::MAX,
            from: 0,
            wrote: Vec::new(),
        }
    }

    /// On through a slot from eighth `t`, singing `notes`.
    fn sing(&self, desk: &Desk, t: usize, notes: &[Sung]) -> State {
        let mut s = self.clone();
        let mut at = 2 * t;
        for (p, len, tied) in notes {
            let Some(p) = *p else {
                (s.last, s.by, s.pending) = (None, 0, 0.0);
                for _ in at.div_ceil(2)..(at + len).div_ceil(2) {
                    s.ago = [None, s.ago[0]];
                }
                at += len;
                continue;
            };
            let mut stepped = false;
            if let Some(last) = s.last.filter(|_| !tied) {
                let by = p - last;
                s.cost += desk.leap(last, p, s.by, at / 2);
                stepped = by.abs() <= 2 && by != 0;
                if s.pending > 0.0 {
                    // (What was held falls by a step: that is what for.)
                    if (1..=2).contains(&-by) {
                        s.cost -= s.pending + 3.0;
                    } else {
                        s.cost += 6.0;
                    }
                }
                s.by = by;
            }
            if !tied {
                s.pending = 0.0;
            }
            for (k, e) in (at.div_ceil(2)..(at + len).div_ceil(2)).enumerate() {
                let c = desk.cost(e, p);
                let begins = k == 0 && !tied;
                s.cost += if begins { c.own } else { 0.4 * c.own };
                let passing = begins && stepped && !e.is_multiple_of(2);
                s.cost += if passing { 0.3 * c.sour } else { c.sour };
                if !begins && c.sour > 1.0 && e.is_multiple_of(2) {
                    s.pending += c.sour;
                }
                let others = desk.others.iter().filter(|l| l.struck(e)).count();
                s.cost += match (begins, others, e.is_multiple_of(2)) {
                    (true, 0, true) => -1.2,
                    (true, 0, false) => -0.5,
                    // (All running together is no conversation.)
                    (true, n, false) => 0.45 * n as f32,
                    (false, 0, true) => 0.9,
                    _ => 0.0,
                };
                s.cost += desk.moved(s.ago[0], p, e, 1);
                if e.is_multiple_of(2) {
                    s.cost += desk.moved(s.ago[1], p, e, 2);
                }
                s.ago = [Some(p), s.ago[0]];
            }
            s.last = Some(p);
            at += len;
        }
        s.wrote = notes.to_vec();
        s
    }
}

/// The figures any voice knows, and `cells`, the song's own.
fn figures(cells: &[Vec<(usize, i32)>]) -> Vec<Figure> {
    let plain: [Plain; 26] = [
        (false, 0.6, &[(8, 0)]),
        (true, 1.6, &[(8, 0)]),
        (false, 0.0, &[(4, 0), (4, 1)]),
        (false, 0.0, &[(4, 0), (4, -1)]),
        (false, 0.2, &[(4, 0), (4, 2)]),
        (false, 0.2, &[(4, 0), (4, -2)]),
        (false, 0.6, &[(4, 0), (4, 3)]),
        (false, 0.6, &[(4, 0), (4, -3)]),
        (true, -0.8, &[(4, 0), (4, -1)]),
        (true, 0.4, &[(4, 0), (4, 1)]),
        (true, 0.4, &[(4, 0), (4, 2)]),
        (true, -0.6, &[(4, 0), (2, -1), (2, -1)]),
        (true, -0.6, &[(4, 0), (2, -1), (2, 1)]),
        (true, 0.0, &[(2, 0), (2, 1), (4, 1)]),
        (true, 0.0, &[(2, 0), (2, -1), (4, -1)]),
        (false, 0.0, &[(6, 0), (2, -1)]),
        (false, 0.0, &[(6, 0), (2, 1)]),
        (false, 0.0, &[(4, 0), (2, -1), (2, -1)]),
        (false, 0.0, &[(4, 0), (2, 1), (2, 1)]),
        (false, 0.0, &[(2, 0), (2, 1), (4, 1)]),
        (false, 0.0, &[(2, 0), (2, -1), (4, -1)]),
        (false, 0.4, &[(2, 0), (2, 1), (2, 1), (2, 1)]),
        (false, 0.4, &[(2, 0), (2, -1), (2, -1), (2, -1)]),
        (false, 0.6, &[(2, 0), (2, -1), (2, 1), (2, 1)]),
        (true, 0.2, &[(2, 0), (2, -1), (2, -1), (2, -1)]),
        (true, 0.2, &[(2, 0), (2, 1), (2, 1), (2, 1)]),
    ];
    let mut out: Vec<Figure> = (plain.into_iter())
        .map(|(tied, cost, notes)| Figure {
            tied,
            notes: notes.to_vec(),
            cost,
        })
        .collect();
    for cell in cells {
        let turned = cell.iter().map(|n| (n.0, -n.1)).collect();
        for notes in [cell.clone(), turned] {
            out.push(Figure {
                tied: false,
                notes,
                cost: -1.6,
            });
        }
    }
    out
}

/// The half bars of a tune as figures.
fn cells(tune: &[Written]) -> Vec<Vec<(usize, i32)>> {
    let mut out: Vec<Vec<(usize, i32)>> = Vec::new();
    let (mut at, mut now, mut last) = (0, Vec::new(), None);
    for (d, len) in tune {
        let Some(d) = d else {
            return out;
        };
        let by = last.map_or(0, |l| (d - l) as i32);
        now.push((*len, if now.is_empty() { 0 } else { by }));
        last = Some(*d);
        at += len;
        if at >= 2 * SLOT {
            if at == 2 * SLOT && now.len() > 1 && !out.contains(&now) {
                out.push(now.clone());
            }
            (at, now) = (at % (2 * SLOT), Vec::new());
            if at != 0 {
                return out;
            }
        }
    }
    out
}

/// How a free voice goes: as it likes, in quarters, in eighths, or slowly.
#[derive(Clone, Copy, PartialEq)]
enum Manner {
    Any,
    Walking,
    Running,
    Broad,
}

impl Manner {
    fn named(part: &Node) -> Option<Manner> {
        Some(match part.word()? {
            "free" => Self::Any,
            "walking" => Self::Walking,
            "running" => Self::Running,
            "broad" => Self::Broad,
            _ => return None,
        })
    }

    /// Whether it plays such a figure.
    fn plays(self, f: &Figure) -> bool {
        match self {
            Self::Any => true,
            Self::Walking => !f.tied && matches!(f.notes.as_slice(), [(4, _), (4, _)]),
            Self::Running => !f.tied && f.notes.len() == 4 && f.notes.iter().all(|n| n.0 == 2),
            Self::Broad => !f.tied && f.notes.len() == 1,
        }
    }
}

/// A voice's part in a slot: silent, given, or free.
#[derive(Clone)]
enum Part {
    Silent,
    Given(Slot),
    Free(Manner),
}

/// The cheapest line through `parts`, a slot each.
fn path(desk: &Desk, parts: &[Part], figures: &[Figure]) -> Vec<Slot> {
    let mut all: Vec<Vec<State>> = Vec::new();
    let mut now = vec![State::begin()];
    for (slot, part) in parts.iter().enumerate() {
        let t = slot * SLOT;
        let mut next: Vec<State> = Vec::new();
        for (from, s) in now.iter().enumerate() {
            let mut keep = |mut n: State, figure: usize| {
                (n.from, n.figure) = (from, figure);
                next.push(n);
            };
            match part {
                Part::Silent => keep(s.sing(desk, t, &[(None, 2 * SLOT, false)]), usize::MAX),
                Part::Given(notes) => keep(s.sing(desk, t, notes), usize::MAX),
                Part::Free(manner) => {
                    let fresh = desk.under.fresh.get(t).copied().unwrap_or(true);
                    let resting = t >= desk.under.rest;
                    let scale = desk.under.scale.get(t).copied().unwrap_or(0xFFF);
                    let mut firsts: Vec<(f32, i32)> = (desk.low..=desk.seat + REACH)
                        .filter(|p| has(scale, *p))
                        .map(|p| {
                            let by = s.last.map_or(0.0, |l| desk.leap(l, p, s.by, t));
                            let c = desk.cost(t, p);
                            let go = desk.moved(s.ago[0], p, t, 1) + desk.moved(s.ago[1], p, t, 2);
                            (by + c.own + c.sour + go, p)
                        })
                        .collect();
                    firsts.sort_by(|a, b| a.0.total_cmp(&b.0));
                    firsts.truncate(FIRSTS);
                    let mut ways: Vec<(i32, bool)> =
                        firsts.into_iter().map(|f| (f.1, false)).collect();
                    if let Some(last) = s.last.filter(|l| !fresh && has(scale, *l)) {
                        ways.push((last, true));
                    }
                    for (first, held) in ways {
                        for (f, figure) in figures.iter().enumerate() {
                            if figure.tied != held {
                                continue;
                            }
                            // (The last chord is held, but for what falls
                            // into it.)
                            let falls = held && figure.notes.get(1..) == Some(&[(4, -1)]);
                            let into = t == desk.under.rest && falls;
                            // (In three, the second half of a bar is one
                            // note: the page's metre cuts it to a beat.)
                            let one = figure.notes.len() == 1;
                            let held_there = desk.under.three && slot % 2 == 1;
                            if !resting && (!one || !held_there) && !manner.plays(figure)
                                || held_there && !one
                            {
                                continue;
                            }
                            // (It begins together: nothing else is tied into it,
                            // and the bass never.)
                            let lands = t == desk.under.rest && held;
                            // (Only a fourth or a ninth falls into it well: a
                            // sixth of a minor key grates on a major chord.)
                            let root = desk.under.root.get(t).copied().unwrap_or(0);
                            let sweet = matches!((first - root).rem_euclid(12), 2 | 5);
                            if lands && (!into || !sweet || desk.seat <= BASS) {
                                continue;
                            }
                            if resting && figure.notes.len() > 1 && !into {
                                continue;
                            }
                            let (mut p, mut at) = (first, 2 * t);
                            let mut notes = Vec::with_capacity(figure.notes.len());
                            for (k, (len, by)) in figure.notes.iter().enumerate() {
                                p = desk.step(p, *by, at / 2);
                                notes.push((Some(p), *len, held && k == 0));
                                at += len;
                            }
                            let mut n = s.sing(desk, t, &notes);
                            let own = seed::mix(desk.seed, (slot * 64 + f) as u64) % 1000;
                            n.cost += figure.cost + own as f32 / 1000.0 * 2.4;
                            if s.figure == f {
                                n.cost += 1.0;
                            }
                            if resting && held && !into {
                                n.cost -= 6.0;
                            }
                            keep(n, f);
                        }
                    }
                }
            }
        }
        next.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let mut kept: Vec<State> = Vec::new();
        for n in next {
            if kept.len() >= BEAM {
                break;
            }
            let same = |k: &State| k.last == n.last && k.ago == n.ago && k.figure == n.figure;
            if !kept.iter().any(same) {
                kept.push(n);
            }
        }
        all.push(kept.clone());
        now = kept;
    }
    let mut out = Vec::new();
    let mut at = 0;
    for states in all.iter().rev() {
        let Some(s) = states.get(at) else { break };
        out.push(s.wrote.clone());
        at = s.from;
    }
    out.reverse();
    out
}

// ---- Reading and writing it ----------------------------------------------

/// The notes of a written `(tune ...)`.
fn tune(node: &Node) -> R<Vec<Written>> {
    let Some([_, notes @ ..]) = node.list().filter(|_| node.head() == Some("tune")) else {
        return node.fault("a written (tune ...) is wanted here");
    };
    let mut out = Vec::new();
    for n in notes {
        let (what, len) = match n.list() {
            Some([what, len, ..]) => (what, sixteenths(len)?),
            Some([what]) => (what, 4),
            _ => (n, 4),
        };
        let d = match &what.form {
            Form::Num(q, _) if q.den() == 1 => Some(q.num()),
            Form::Word(w) if &**w == "-" => None,
            _ => return what.fault("voices are written against degrees"),
        };
        out.push((d, len));
    }
    Ok(out)
}

/// Beats as sixteenths.
fn sixteenths(node: &Node) -> R<usize> {
    match &node.form {
        Form::Num(q, _) => Ok((q.to_f64() * 4.0).round().max(0.0) as usize),
        _ => node.fault("so many beats, as a number"),
    }
}

/// A key and its steps: where degree 1 is, about middle c.
struct Key {
    tonic: i32,
    mode: Rc<str>,
    steps: Vec<i32>,
}

impl Key {
    fn read(tonic: &Node, named: &Node) -> R<Key> {
        let Form::Num(q, _) = &tonic.form else {
            return tonic.fault("a key is a number here");
        };
        let word = named.word().unwrap_or("");
        let Some(scale) = mode(word) else {
            return named.fault(format!("no mode `{named}`"));
        };
        let steps: Vec<i32> = scale.steps().to_vec();
        if steps.len() != 7 {
            return named.fault("voices move in a key of seven notes");
        }
        Ok(Key {
            tonic: (q.num() as i32).rem_euclid(12),
            mode: word.into(),
            steps,
        })
    }

    fn pitch(&self, d: i64) -> i32 {
        let x = (d - 1).clamp(-60, 60) as i32;
        let step = usize::try_from(x.rem_euclid(7)).unwrap_or(0);
        let step = self.steps.get(step).copied().unwrap_or(0);
        60 + self.tonic + 12 * x.div_euclid(7) + step
    }

    fn degree(&self, p: i32) -> Option<i64> {
        (-35..=35).find(|d| self.pitch(*d) == p)
    }
}

/// One stretch of the song: its key, its chords, and who does what.
struct Block {
    key: Key,
    from: usize,
    len: usize,
}

/// The chords `node` says, laid under the song after what is there.
fn lay(under: &mut Under, node: &Node, key: &Key) -> R<usize> {
    let Some([_, chords @ ..]) = node.list().filter(|_| node.head() == Some("chords")) else {
        return node.fault("(chords (degree bars)...) is wanted here");
    };
    let begin = under.chord.len();
    let mut all = 0;
    for c in chords {
        let Some([d, bars, marks @ ..]) = c.list() else {
            return c.fault("a chord is (degree bars)");
        };
        let Form::Num(d, _) = &d.form else {
            return d.fault("a degree");
        };
        let d = d.num();
        let len = 2 * sixteenths(bars)?;
        let root = key.pitch(d);
        let is = |w: &str| marks.iter().any(|m| m.word() == Some(w));
        let third = match () {
            () if is("major") => root + 4,
            () if is("minor") => root + 3,
            () => key.pitch(d + 2),
        };
        let fifth = if is("major") || is("minor") {
            root + 7
        } else {
            key.pitch(d + 4)
        };
        let bit = |p: i32| 1u16 << p.rem_euclid(12);
        let tones = bit(root) | bit(third) | bit(fifth);
        // (A note the chord has raised is raised for everyone over it.)
        let mut scale = 0u16;
        for k in 1..=7 {
            let p = key.pitch(k);
            let near = |x: i32| !has(tones, p) && matches!((p - x).rem_euclid(12), 1 | 11);
            let strange = [third, fifth].into_iter().any(|x| {
                let own = (1..=7).any(|j| (key.pitch(j) - x).rem_euclid(12) == 0);
                !own && near(x)
            });
            if !strange {
                scale |= bit(p);
            }
        }
        under.rest = begin + all;
        for k in 0..len {
            under.chord.push(tones);
            under.third.push(third.rem_euclid(12));
            under.root.push(root.rem_euclid(12));
            under.scale.push(scale | tones);
            under.fresh.push(k == 0 && all == 0);
        }
        all += len;
    }
    if all == 0 || !all.is_multiple_of(SLOT) {
        return node.fault("voices are written in whole half bars");
    }
    Ok(all)
}

/// Writes at one place.
struct Pen {
    at: At,
}

impl Pen {
    fn node(&self, form: Form) -> Node {
        Node {
            at: self.at.clone(),
            form,
        }
    }

    fn word(&self, w: &str) -> Node {
        self.node(Form::Word(w.into()))
    }

    fn list(&self, of: Vec<Node>) -> Node {
        self.node(Form::List(of.into()))
    }

    fn whole(&self, n: i64) -> Node {
        self.node(Form::Num(Q::bars(n), n.to_string().into()))
    }

    /// `(high m)` or `(low m)`, so many times.
    fn octaves(&self, by: i32, mut m: Node) -> Node {
        let w = if by > 0 { "high" } else { "low" };
        for _ in 0..by.abs() {
            m = self.list(vec![self.word(w), m]);
        }
        m
    }

    /// `(tune ...)` of `notes`, in `key`, written `octave` octaves off.
    fn tune(&self, key: &Key, octave: i32, notes: &[(Option<i32>, usize)]) -> Node {
        let mut out = vec![self.word("tune")];
        for (p, len) in notes {
            let what = match p {
                None => self.word("-"),
                Some(p) => match key.degree(p - 12 * octave) {
                    Some(d) => self.whole(d),
                    None => self.word(&name(*p)),
                },
            };
            if *len == 4 {
                out.push(what);
                continue;
            }
            let beats = Q::bars(*len as i64).over(Q::bars(4)).unwrap_or(Q::BAR);
            let spelt = beats.to_f64().to_string();
            let beats = self.node(Form::Num(beats, spelt.into()));
            out.push(self.list(vec![what, beats]));
        }
        self.list(out)
    }
}

/// Slots of notes as one line: what is tied is one note.
fn joined(slots: &[Slot]) -> Vec<(Option<i32>, usize)> {
    let mut out: Vec<(Option<i32>, usize)> = Vec::new();
    for (p, len, tied) in slots.iter().flatten() {
        match out.last_mut() {
            Some(last) if *tied || (p.is_none() && last.0.is_none()) => last.1 += len,
            _ => out.push((*p, *len)),
        }
    }
    out
}

/// A line cut into slots (what goes over an edge is tied over it).
fn slots(notes: &[(Option<i32>, usize)], n: usize) -> Vec<Slot> {
    let mut out = vec![Vec::new(); n];
    let mut at = 0;
    for (p, len) in notes {
        let (mut left, mut tied) = (*len, false);
        while left > 0 {
            let here = (2 * SLOT - at % (2 * SLOT)).min(left);
            if let Some(s) = out.get_mut(at / (2 * SLOT)) {
                s.push((*p, here, tied));
            }
            at += here;
            left -= here;
            tied = true;
        }
    }
    for (k, s) in out.iter_mut().enumerate() {
        let from = 2 * SLOT * k;
        let end = at.clamp(from, from + 2 * SLOT);
        if end < from + 2 * SLOT {
            s.push((None, from + 2 * SLOT - end, false));
        }
    }
    out
}

/// `(voices against subject chords key mode)`: a countersubject: a line that
/// goes with the subject over it and under it. `(voices fill cell blocks)`:
/// the free voices of `(block key mode chords (who part)...)`, one after
/// another. A part is `free`; `(given say tune)`, `tune` where the page is to
/// `say` it, in the octave that suits; or `(echo tune)`, that tune after
/// half a bar or a bar, on the step where it goes best. A bass may be
/// `walking`, `running` or `broad`; `(threes ...)` for `(blocks ...)` is for
/// a song in three. `(voices turned tune)` is that tune with what leaps
/// more than an octave, or climbs past the ninth, an octave nearer. What comes of it is
/// `(lines (who music)...)` for each block.
pub fn voices(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let Some((what, rest)) = x.split_first() else {
        return call.fault("(voices against ...) or (voices fill ...)");
    };
    let mut given = Vec::new();
    for n in rest {
        given.push(match ev.eval(n, here)? {
            Value::Code(c) => c,
            Value::Num(q) => Node {
                at: n.at.clone(),
                form: Form::Num(q, q.num().to_string().into()),
            },
            other => return n.fault(format!("{n} is {}", other.kind())),
        });
    }
    let own = (ev.draw(call) * 1e9) as u64;
    let made = match (what.word(), given.as_slice()) {
        (Some("against"), [subject, chords, tonic, mode]) => {
            against(call, subject, chords, &Key::read(tonic, mode)?, own)?
        }
        (Some("turned"), [line]) => turned(line)?,
        (Some("fill"), [cell, blocks]) => {
            let bars = blocks.list().map_or(0, <[Node]>::len) as u64;
            ev.making(call, 64 * bars)?;
            fill(call, cell, blocks, own)?
        }
        _ => {
            return call
                .fault("(voices against subject chords key mode) or (voices fill subject blocks)");
        }
    };
    Ok(Value::Code(made))
}

/// The highest degree a line is written to: the ninth.
const NINTH: i64 = 9;

fn turned(line: &Node) -> R<Node> {
    let Some([head, notes @ ..]) = line.list().filter(|_| line.head() == Some("tune")) else {
        return line.fault("(voices turned (tune ...))");
    };
    let mut out = vec![head.clone()];
    let mut last: Option<i64> = None;
    for n in notes {
        let what = n.list().and_then(<[Node]>::first).unwrap_or(n);
        let Form::Num(q, _) = &what.form else {
            out.push(n.clone());
            continue;
        };
        let mut d = q.num();
        if d > NINTH {
            d -= 7;
        }
        if let Some(l) = last {
            d += match d - l {
                8.. => -7,
                ..=-8 => 7,
                _ => 0,
            };
        }
        last = Some(d);
        let what = Node {
            at: what.at.clone(),
            form: Form::Num(Q::bars(d), d.to_string().into()),
        };
        out.push(match n.list() {
            Some([_, more @ ..]) => Node {
                at: n.at.clone(),
                form: Form::List(std::iter::once(what).chain(more.iter().cloned()).collect()),
            },
            _ => what,
        });
    }
    Ok(Node {
        at: line.at.clone(),
        form: Form::List(out.into()),
    })
}

fn against(call: &Node, subject: &Node, chords: &Node, key: &Key, own: u64) -> R<Node> {
    let mut under = Under::default();
    let len = lay(&mut under, chords, key)?;
    under.rest = usize::MAX;
    // (It goes wherever the subject does: a note raised for one chord has a
    // name, and stays where it is.)
    let own_key = (1..=7).fold(0u16, |k, d| k | 1 << key.pitch(d).rem_euclid(12));
    under.scale.fill(own_key);
    let sung = tune(subject)?;
    let notes: Vec<(Option<i32>, usize)> = (sung.iter())
        .map(|n| (n.0.map(|d| key.pitch(d)), n.1))
        .collect();
    let mut line = Line::silent(len);
    for (k, s) in slots(&notes, len / SLOT).iter().enumerate() {
        line.write(k * SLOT, len, s);
    }
    let sounds: Vec<i32> = line.on.iter().flatten().copied().collect();
    let middle = sounds.iter().sum::<i32>() / (sounds.len().max(1) as i32);
    let desk = Desk::new(&under, vec![&line], middle, vec![middle], true, own);
    let parts = vec![Part::Free(Manner::Any); len / SLOT];
    // (Its own way: not the subject's figures, which would only shadow it.)
    let made = path(&desk, &parts, &figures(&[]));
    let pen = Pen {
        at: call.at.clone(),
    };
    Ok(pen.tune(key, 0, &joined(&made)))
}

/// Someone's line while the voices are being written.
struct Voice {
    who: Rc<str>,
    seat: i32,
    parts: Vec<Part>,
    line: Line,
    wrote: Vec<Slot>,
}

/// What a given or echoed line costs beside the others there.
fn beside(desk: &Desk, from: usize, slots: &[Slot]) -> f32 {
    let mut s = State::begin();
    for (k, notes) in slots.iter().enumerate() {
        s = s.sing(desk, from + k * SLOT, notes);
    }
    s.cost
}

fn fill(call: &Node, cell: &Node, blocks: &Node, own: u64) -> R<Node> {
    let pen = Pen {
        at: call.at.clone(),
    };
    let mut under = Under {
        three: blocks.head() == Some("threes"),
        ..Under::default()
    };
    let mut read: Vec<(Block, Vec<Given>)> = Vec::new();
    for b in blocks.list().unwrap_or_default().iter().skip(1) {
        let Some([_, tonic, mode, chords, lines @ ..]) = b.list() else {
            return b.fault("(block key mode chords (who part)...)");
        };
        let key = Key::read(tonic, mode)?;
        let from = under.chord.len();
        let len = lay(&mut under, chords, &key)?;
        let mut who = Vec::new();
        for l in lines {
            match l.list() {
                Some([w, part]) if w.word().is_some() => {
                    who.push((w.word().unwrap_or("").into(), part.clone()));
                }
                _ => return l.fault("(who part)"),
            }
        }
        read.push((Block { key, from, len }, who));
    }
    let all = under.chord.len();
    let mut voices: Vec<Voice> = Vec::new();
    for (who, _) in read.iter().flat_map(|b| &b.1) {
        if !voices.iter().any(|v| v.who == *who) {
            voices.push(Voice {
                who: who.clone(),
                seat: seat(who),
                parts: vec![Part::Silent; all / SLOT],
                line: Line::silent(all),
                wrote: Vec::new(),
            });
        }
    }
    voices.sort_by_key(|v| v.seat);
    // What is given, where it lies best; then what echoes it.
    let mut said: Vec<Vec<Given>> = read.iter().map(|_| Vec::new()).collect();
    for echoes in [false, true] {
        for ((block, lines), out) in read.iter().zip(&mut said) {
            for (who, part) in lines {
                let is_echo = part.head() == Some("echo");
                let (say, notes) = match part.list() {
                    Some([_, notes]) if is_echo => (notes, notes),
                    Some([_, say, notes]) if part.head() == Some("given") => (say, notes),
                    _ if Manner::named(part).is_some() => continue,
                    _ => return part.fault("free, (given say tune) or (echo tune)"),
                };
                if is_echo != echoes {
                    continue;
                }
                let sung = tune(notes)?;
                let Some(me) = voices.iter().position(|v| v.who == *who) else {
                    continue;
                };
                let seat = seat(who);
                let others: Vec<(&Line, i32)> = (voices.iter())
                    .filter(|v| v.who != *who)
                    .map(|v| (&v.line, v.seat))
                    .collect();
                let desk = Desk::new(
                    &under,
                    others.iter().map(|o| o.0).collect(),
                    seat,
                    others.iter().map(|o| o.1).collect(),
                    false,
                    own,
                );
                let n = block.len / SLOT;
                let mut ways: Vec<Way> = Vec::new();
                for octave in -4..=3 {
                    if echoes {
                        for late in [8, 16] {
                            ways.extend((0..7).map(|by| (octave, late, by)));
                        }
                    } else {
                        ways.push((octave, 0, 0));
                    }
                }
                let mut best: Option<(f32, Way)> = None;
                let laid = |(octave, late, by): Way| {
                    let mut notes: Vec<(Option<i32>, usize)> = Vec::new();
                    if late > 0 {
                        notes.push((None, late));
                    }
                    let up = 12 * octave;
                    let of = |n: &Written| (n.0.map(|d| block.key.pitch(d + by) + up), n.1);
                    notes.extend(sung.iter().map(of));
                    // (Not past the end of the block.)
                    let mut at = 0;
                    for x in &mut notes {
                        x.1 = x.1.min((2 * block.len).saturating_sub(at));
                        at += x.1;
                    }
                    notes.retain(|x| x.1 > 0);
                    notes
                };
                for w in ways {
                    let c = beside(&desk, block.from, &slots(&laid(w), n));
                    if best.is_none_or(|b| c < b.0) {
                        best = Some((c, w));
                    }
                }
                let Some((_, way)) = best else { continue };
                let notes = laid(way);
                let code = if echoes {
                    let octave = (seat - 66).div_euclid(12) + 1;
                    let octave = octave.clamp(-2, 1);
                    let free = pen.tune(&block.key, octave, &notes);
                    pen.octaves(octave, pen.list(vec![pen.word("free"), free]))
                } else {
                    pen.octaves(way.0, say.clone())
                };
                out.push((who.clone(), code));
                if let Some(v) = voices.get_mut(me) {
                    for (k, s) in slots(&notes, n).into_iter().enumerate() {
                        let slot = block.from / SLOT + k;
                        v.line.write(slot * SLOT, all, &s);
                        if let Some(p) = v.parts.get_mut(slot) {
                            *p = Part::Given(s);
                        }
                    }
                }
            }
        }
    }
    for (block, lines) in &read {
        for (who, part) in lines {
            let Some(manner) = Manner::named(part) else {
                continue;
            };
            if let Some(v) = voices.iter_mut().find(|v| v.who == *who) {
                let from = block.from / SLOT;
                for p in v.parts.iter_mut().skip(from).take(block.len / SLOT) {
                    *p = Part::Free(manner);
                }
            }
        }
    }
    // The free voices: the outer ones first, then again, each knowing all.
    let figures = figures(&cells(&tune(cell)?));
    let mut order: Vec<usize> = (0..voices.len()).collect();
    if order.len() > 2
        && let Some(top) = order.pop()
    {
        order.insert(1, top);
    }
    for round in 0..3 {
        for me in &order {
            let Some(v) = voices.get(*me) else { continue };
            if !v.parts.iter().any(|p| matches!(p, Part::Free(_))) {
                continue;
            }
            let (mut lines, mut seats) = (Vec::new(), Vec::new());
            for (k, o) in voices.iter().enumerate() {
                if k != *me {
                    lines.push(&o.line);
                    seats.push(o.seat);
                }
            }
            let own = seed::mix(own, (*me + 16 * round) as u64);
            let desk = Desk::new(&under, lines, v.seat, seats, false, own);
            let made = path(&desk, &v.parts, &figures);
            if let Some(v) = voices.get_mut(*me) {
                for (k, s) in made.iter().enumerate() {
                    v.line.write(k * SLOT, all, s);
                }
                v.wrote = made;
            }
        }
    }
    let home = read.first().map(|b| (b.0.key.tonic, b.0.key.mode.clone()));
    let mut out = vec![pen.word("filled")];
    for ((block, lines), given) in read.iter().zip(&said) {
        let mut here = vec![pen.word("lines")];
        for (who, part) in lines {
            let code = match given.iter().find(|g| g.0 == *who) {
                Some(g) => g.1.clone(),
                None => {
                    let Some(v) = voices.iter().find(|v| v.who == *who) else {
                        continue;
                    };
                    let octave = ((v.seat - 66).div_euclid(12) + 1).clamp(-2, 1);
                    let from = block.from / SLOT;
                    let own = v.wrote.get(from..from + block.len / SLOT);
                    let notes = joined(own.unwrap_or_default());
                    let free = pen.tune(&block.key, octave, &notes);
                    pen.octaves(octave, pen.list(vec![pen.word("free"), free]))
                }
            };
            let away = home
                .as_ref()
                .is_some_and(|h| h.0 != block.key.tonic || h.1 != block.key.mode);
            let own = given.iter().any(|g| g.0 == *who) && part.head() == Some("given");
            let code = if away && !own {
                let pair = |w: &str, n: Node| pen.list(vec![pen.word(w), n]);
                pen.list(vec![
                    pen.word("with"),
                    pair("key", pen.whole(i64::from(block.key.tonic))),
                    pair("mode", pen.word(&block.key.mode)),
                    code,
                ])
            } else {
                code
            };
            here.push(pen.list(vec![pen.word(who), code]));
        }
        out.push(pen.list(here));
    }
    Ok(pen.list(out))
}
