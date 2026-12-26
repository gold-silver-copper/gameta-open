//! Voices that go together: what is free in a fugue is written against what
//! is given, note for note, a scene at a time and all of it together.
//!
//! A free line is a path through half bars: in each a figure (one of a few
//! common ones, or one of the subject's own, or that upside down) from some
//! note of the key. The cheapest path is taken, where parallel fifths and
//! octaves, clashes nobody resolves, awkward leaps and crossed voices cost,
//! and contrary motion, a missing third, a beat nobody else strikes, and a
//! suspension that falls to its resolution are worth something.

use super::eval::Names;
use super::eval::{Eval, Here, R, Value};
use super::ground::name;
use super::play::{Instrument, Player};
use super::prims::{mode, tonic};
use super::read::{At, Form, Node};
use crate::pattern::time::Q;
use crate::pattern::tower::Scale;
use crate::pattern::tower::genre::Sound;
use std::rc::Rc;

/// Eighths in a slot (half a bar); a figure's notes are in sixteenths.
const SLOT: usize = 4;
const BEAM: usize = 10;
/// First notes tried from each state.
const FIRSTS: usize = 5;
const PARALLEL: f32 = 60.0;

/// A written note: its degree (none for a rest) and its sixteenths.
type Written = (Option<i64>, usize);
/// A note sung: its pitch, its sixteenths, and whether it is the one before
/// it held on; and half a bar of them.
type Sung = (Option<i32>, usize, bool);
type Slot = Vec<Sung>;
/// Notes and rests one after another: a pitch, if it is one, and sixteenths.
type Sounds = Vec<(Option<i32>, usize)>;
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
    /// The fifth held under all of it, if it is.
    pedal: Option<i32>,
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

/// What one of them can play who has more than the others of that seat.
fn theirs(p: &Player) -> Option<(i32, i32)> {
    match &p.instrument {
        Instrument::Sound(Sound::Wood(w)) if w.name == "oboe" => Some((58, 86)),
        Instrument::Sound(Sound::Wood(w)) if w.name == "flute" => Some((60, 91)),
        Instrument::Brass(b) if b.name == "tuba" => Some((28, 58)),
        _ => None,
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
    /// How many of the others begin a note at each time.
    busy: Vec<usize>,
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
            busy: Vec::new(),
            seed,
        };
        let mut table = Vec::new();
        for t in 0..under.chord.len() {
            for p in desk.low..=seat + REACH {
                table.push(desk.price(t, p));
            }
        }
        desk.table = table;
        let begin = |t: usize| desk.others.iter().filter(|l| l.struck(t)).count();
        desk.busy = (0..under.chord.len()).map(begin).collect();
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
            own += 60.0;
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
        // (A half tone over a held fifth passes, and does not stand.)
        if (self.under.pedal).is_some_and(|q| (p - q).rem_euclid(12) == 1) {
            own += 70.0 * w;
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
#[derive(Clone, Copy)]
struct State {
    cost: f32,
    last: Option<i32>,
    /// The move that got it there, and what sounded an eighth and two ago.
    by: i32,
    ago: [Option<i32>; 2],
    /// A clash held into, still to be resolved.
    pending: f32,
    /// Its last figure, and the one before that.
    figure: usize,
    earlier: usize,
    /// Which state it came from, and where among what was tried is what it
    /// wrote since.
    from: usize,
    wrote: (usize, usize),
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
            earlier: usize::MAX,
            from: 0,
            wrote: (0, 0),
        }
    }

    /// On through a slot from eighth `t`, singing `notes`.
    fn sing(&self, desk: &Desk, t: usize, notes: &[Sung]) -> State {
        let mut s = *self;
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
                let others = desk.busy.get(e).copied().unwrap_or(0);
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

/// A voice's part in a slot: given (a rest, it may be), or free.
#[derive(Clone)]
enum Part {
    Given(Slot),
    Free(Manner),
    /// Free, but it begins with the note it was on, held for a beat, and falls
    /// from it by a step.
    Hangs,
}

/// The cheapest line through `parts`, a slot each.
fn path(desk: &Desk, parts: &[Part], figures: &[Figure]) -> Vec<Slot> {
    let mut all: Vec<Vec<(usize, Slot)>> = Vec::new();
    let mut now = vec![State::begin()];
    let mut tried: Vec<Sung> = Vec::new();
    for (slot, part) in parts.iter().enumerate() {
        let t = slot * SLOT;
        let mut next: Vec<State> = Vec::new();
        tried.clear();
        for (from, s) in now.iter().enumerate() {
            let begin = tried.len();
            let mut keep = |mut n: State, figure: usize, wrote: (usize, usize)| {
                (n.from, n.earlier, n.figure, n.wrote) = (from, s.figure, figure, wrote);
                next.push(n);
            };
            match part {
                Part::Given(notes) => {
                    tried.extend(notes);
                    keep(s.sing(desk, t, notes), usize::MAX, (begin, tried.len()));
                }
                Part::Free(_) | Part::Hangs => {
                    let hangs = matches!(part, Part::Hangs);
                    let manner = match part {
                        Part::Free(manner) => *manner,
                        _ => Manner::Any,
                    };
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
                    if let Some(last) = s.last.filter(|l| (hangs || !fresh) && has(scale, *l)) {
                        if hangs {
                            ways.clear();
                        }
                        ways.push((last, true));
                    }
                    for (first, held) in ways {
                        for (f, figure) in figures.iter().enumerate() {
                            if figure.tied != held {
                                continue;
                            }
                            let falls_soon = matches!(figure.notes[..], [(4, _), (_, -1), ..]);
                            if hangs && held && !falls_soon {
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
                            let begin = tried.len();
                            for (k, (len, by)) in figure.notes.iter().enumerate() {
                                p = desk.step(p, *by, at / 2);
                                tried.push((Some(p), *len, held && k == 0));
                                at += len;
                            }
                            let mut n = s.sing(desk, t, tried.get(begin..).unwrap_or_default());
                            let own = seed::mix(desk.seed, (slot * 64 + f) as u64) % 1000;
                            n.cost += figure.cost + own as f32 / 1000.0 * 2.4;
                            if s.figure == f {
                                n.cost += 1.0;
                            }
                            // (Nor a whole bar as the one before it.)
                            if s.earlier == f {
                                n.cost += 0.8;
                            }
                            if resting && held && !into {
                                n.cost -= 6.0;
                            }
                            keep(n, f, (begin, tried.len()));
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
        let wrote = |n: &State| tried.get(n.wrote.0..n.wrote.1).unwrap_or_default().to_vec();
        all.push(kept.iter().map(|n| (n.from, wrote(n))).collect());
        now = kept;
    }
    let mut out = Vec::new();
    let mut at = 0;
    for states in all.iter_mut().rev() {
        let Some((from, wrote)) = states.get_mut(at) else {
            break;
        };
        out.push(std::mem::take(wrote));
        at = *from;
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

/// A whole number, as it is written.
fn whole(n: &Node) -> Option<i64> {
    match &n.form {
        Form::Num(q, _) if q.den() == 1 => Some(q.num()),
        _ => None,
    }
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
    steps: Vec<i32>,
}

/// The steps of a mode voices can move in.
fn seven(node: &Node, scale: Scale) -> R<Vec<i32>> {
    let steps: Vec<i32> = scale.steps().to_vec();
    if steps.len() == 7 {
        return Ok(steps);
    }
    node.fault("voices move in a key of seven notes")
}

impl Key {
    /// The key of where something is said.
    fn of(node: &Node, here: &Here) -> R<Key> {
        Ok(Key {
            tonic: here.world.key.rem_euclid(12),
            steps: seven(node, here.world.mode)?,
        })
    }

    /// The same as `(with (key g) (mode minor) ...)` has it.
    fn set(&self, settings: &[Node]) -> R<Key> {
        let mut out = Key {
            tonic: self.tonic,
            steps: self.steps.clone(),
        };
        for s in settings {
            match s.list() {
                Some([w, k]) if w.word() == Some("key") => {
                    let named = k.word().and_then(tonic);
                    let Some(k) = named.map(i64::from).or_else(|| whole(k)) else {
                        return s.fault("no such key");
                    };
                    out.tonic = k.rem_euclid(12) as i32;
                }
                Some([w, m]) if w.word() == Some("mode") => {
                    let word = m.word().unwrap_or("");
                    let Some(scale) = mode(word) else {
                        return m.fault(format!("no mode `{word}`"));
                    };
                    out.steps = seven(m, scale)?;
                }
                _ => return s.fault("voices know (key g) and (mode minor)"),
            }
        }
        Ok(out)
    }

    /// Whether the chord on its third is one to stand on as it is: with a
    /// raised seventh it is none.
    fn harmonic(&self) -> bool {
        self.steps == Scale::HarmonicMinor.steps()
    }

    fn read(tonic: &Node, named: &Node) -> R<Key> {
        let Form::Num(q, _) = &tonic.form else {
            return tonic.fault("a key is a number here");
        };
        let word = named.word().unwrap_or("");
        let Some(scale) = mode(word) else {
            return named.fault(format!("no mode `{named}`"));
        };
        Ok(Key {
            tonic: (q.num() as i32).rem_euclid(12),
            steps: seven(named, scale)?,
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
        let plain = marks.is_empty() && d.rem_euclid(7) == 3 && key.harmonic();
        let is = |w: &str| marks.iter().any(|m| m.word() == Some(w)) || plain && w == "major";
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

    fn number(&self, q: Q) -> Node {
        self.node(Form::Num(q, super::chance::spelt(q).into()))
    }

    /// A call of one thing.
    fn of(&self, w: &str, n: Node) -> Node {
        self.list(vec![self.word(w), n])
    }

    /// `n` in the key those settings say, if they say any.
    fn with(&self, settings: &[Node], n: Node) -> Node {
        if settings.is_empty() {
            return n;
        }
        let mut all = vec![self.word("with")];
        all.extend(settings.iter().cloned());
        all.push(n);
        self.list(all)
    }

    /// `(high m)` or `(low m)`, so many times.
    fn octaves(&self, by: i32, mut m: Node) -> Node {
        let w = if by > 0 { "high" } else { "low" };
        for _ in 0..by.abs() {
            m = self.list(vec![self.word(w), m]);
        }
        m
    }

    /// `(tune ...)`, its first note the one before it, held on.
    fn held_over(&self, tune: Node) -> Node {
        let mut notes = tune.list().unwrap_or_default().to_vec();
        if let Some(first) = notes.get_mut(1) {
            let mut said = first.list().unwrap_or_default().to_vec();
            said.push(self.word("joined"));
            *first = self.list(said);
        }
        self.list(notes)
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
            let beats = Q::bars(*len as i64).over(Q::bars(4)).unwrap_or(Q::BAR);
            out.push(self.list(vec![what, self.number(beats)]));
        }
        self.list(out)
    }
}

/// Slots of notes as one line: what is tied is one note.
fn joined(slots: &[Slot]) -> Sounds {
    let mut out: Sounds = Vec::new();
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
/// goes with the subject over it and under it. `(voices turned tune)`: that
/// tune with what leaps more than an octave, or goes past a ninth in all, an
/// octave nearer.
///
/// In a song that writes itself, of what its phrases have become by then:
/// `(voices weave cast ground was metre)`: everyone in `(cast (alto subject) (bass
/// free) ...)` over the chords `ground`, as `(par (alto ...) (bass ...) (left
/// ...))`, on from where `was` left them (see [`weave`]); `(voices chase
/// subject ground pedal)`: the subject itself close behind the subject; `(voices
/// stand subject counter)`: chords that hold both.
pub fn voices(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let Some((what, rest)) = x.split_first() else {
        return call.fault("(voices against ...), (voices weave ...), chase, stand or turned");
    };
    let mut given = Vec::new();
    for n in rest {
        given.push(match ev.eval(n, here)? {
            Value::Code(c) => c,
            Value::Num(q) => Node {
                at: n.at.clone(),
                form: Form::Num(q, super::chance::spelt(q).into()),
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
        (Some("weave"), [cast, ground, was, metre @ ..]) => {
            ev.making(call, 64 * cast.list().map_or(0, <[Node]>::len) as u64)?;
            // (A book that writes a song says its metre: the song does not yet.)
            let metre = match metre.first().map(|n| &n.form) {
                Some(Form::Num(q, _)) => *q,
                _ => ev.song.meter,
            };
            let own = (seed::mix(own, ev.song.seed), metre < Q::BAR);
            weave(call, [cast, ground, was], here, own, &ev.song.players)?
        }
        (Some("chase"), [leader]) => chase(call, leader, (None, false), here)?,
        (Some("chase"), [leader, ground]) => chase(call, leader, (Some(ground), false), here)?,
        (Some("chase"), [leader, ground, _]) => chase(call, leader, (Some(ground), true), here)?,
        (Some("stand"), [one, other]) => stand(call, [one, other], here)?,
        _ => {
            return call.fault(
                "(voices against subject chords key mode) or (voices weave cast ground was)",
            );
        }
    };
    Ok(Value::Code(made))
}

/// The degrees a line is written between: a ninth, which any instrument has in
/// one octave or another.
const LOWEST: i64 = 1;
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
        } else if d < LOWEST {
            d += 7;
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
    let notes: Sounds = (sung.iter())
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
#[derive(Clone)]
struct Voice {
    who: Rc<str>,
    seat: i32,
    parts: Vec<Part>,
    line: Line,
    wrote: Vec<Slot>,
    /// It can hold over the note it was left on.
    ready: bool,
}

/// What a given line costs beside the others there.
fn beside(desk: &Desk, from: usize, slots: &[Slot]) -> f32 {
    let mut s = State::begin();
    for (k, notes) in slots.iter().enumerate() {
        s = s.sing(desk, from + k * SLOT, notes);
    }
    s.cost
}

// ---- In a song that writes itself -----------------------------------------

/// Eighths before a scene: where everyone was left is in the last two.
const LEAD: usize = 2 * SLOT;

/// What a name stands for now, and among which names.
fn followed(node: &Node, names: &Rc<Names>) -> (Node, Rc<Names>) {
    let (mut node, mut names) = (node.clone(), names.clone());
    for _ in 0..64 {
        let Some(Value::Phrase(p)) = node.word().and_then(|w| names.get(w)) else {
            break;
        };
        (node, names) = (p.0.clone(), p.1.clone());
    }
    (node, names)
}

/// A line as it is written, its names followed and its keys told.
struct Said {
    /// The first key set in it, as it is written, and that key.
    settings: Vec<Node>,
    key: Key,
    notes: Sounds,
}

fn said(node: &Node, here: &Here) -> R<Said> {
    let key = Key::of(node, here)?;
    let mut out = Said {
        settings: Vec::new(),
        key: Key::of(node, here)?,
        notes: Vec::new(),
    };
    say(node, &here.names, (&key, 0), &mut out, 0)?;
    Ok(out)
}

fn say(node: &Node, names: &Rc<Names>, (key, up): (&Key, i32), out: &mut Said, deep: u32) -> R<()> {
    if deep > 32 {
        return node.fault("a line inside a line without end");
    }
    let (node, names) = followed(node, names);
    match (node.head(), node.list()) {
        (Some("free" | "seq"), Some([_, all @ ..])) => {
            for n in all {
                say(n, &names, (key, up), out, deep + 1)?;
            }
        }
        (Some(w @ ("high" | "low")), Some([_, n])) => {
            let up = if w == "high" { up + 12 } else { up - 12 };
            say(n, &names, (key, up), out, deep + 1)?;
        }
        (Some("with"), Some([_, settings @ .., n])) => {
            let key = key.set(settings)?;
            if out.settings.is_empty() {
                out.settings = settings.to_vec();
                out.key = key.set(&[])?;
            }
            say(n, &names, (&key, up), out, deep + 1)?;
        }
        (Some("tune"), Some([_, notes @ ..])) => {
            for n in notes {
                let (what, len) = match n.list() {
                    Some([what, len, ..]) => (what, sixteenths(len)?),
                    Some([what]) => (what, 4),
                    _ => (n, 4),
                };
                let p = match (whole(what), what.word()) {
                    (Some(d), _) => Some(key.pitch(d) + up),
                    (None, Some("-")) => None,
                    (None, Some(w)) => match named(w) {
                        Some(p) => Some(p),
                        None => return what.fault(format!("`{w}` is no note")),
                    },
                    _ => return what.fault("a degree, or a note by its name"),
                };
                out.notes.push((p, len));
            }
        }
        _ => return node.fault("voices are made of written tunes"),
    }
    Ok(())
}

/// `eb5`, as a number.
fn named(w: &str) -> Option<i32> {
    let cut = w.find(|c: char| c.is_ascii_digit() || c == '-')?;
    let (class, octave) = w.split_at_checked(cut)?;
    let octave: i32 = octave.parse().ok()?;
    (-1..=9).contains(&octave).then_some(())?;
    Some(tonic(class)? + 12 * (octave + 1))
}

/// Chords as they are written: the settings of their key, it, and them.
fn grounds(node: &Node, here: &Here) -> R<(Vec<Node>, Key, Node)> {
    let key = Key::of(node, here)?;
    let (n, names) = followed(node, &here.names);
    match (n.head(), n.list()) {
        (Some("with"), Some([_, settings @ .., chords])) => {
            let chords = followed(chords, &names).0;
            Ok((settings.to_vec(), key.set(settings)?, chords))
        }
        _ => Ok((Vec::new(), key, n)),
    }
}

/// Nothing yet, and no chord to be on.
fn before() -> Under {
    Under {
        chord: vec![0xFFF; LEAD],
        third: vec![-1; LEAD],
        root: vec![0; LEAD],
        scale: vec![0xFFF; LEAD],
        fresh: vec![false; LEAD],
        rest: usize::MAX,
        three: false,
        pedal: None,
    }
}

/// The pitches an eighth and a quarter ago, as so much of a line.
fn arriving([now, was]: [Option<i32>; 2]) -> [Slot; 2] {
    let held = now.is_some() && now == was;
    [
        vec![(None, 2 * SLOT, false)],
        vec![(None, SLOT, false), (was, 2, false), (now, 2, held)],
    ]
}

/// Whether it says there `(alto c5 c5 ready)`: that who was on it can hold it over.
fn ready_in(was: &Node, who: &str) -> bool {
    let all = was.list().unwrap_or_default().iter();
    let left = all.filter(|n| n.head() == Some("left"));
    let mut own = left.flat_map(|l| l.list().unwrap_or_default());
    let said = own.rfind(|n| n.head() == Some(who)).and_then(Node::list);
    said.and_then(<[Node]>::last).and_then(Node::word) == Some("ready")
}

/// The note a voice ends on, and for how many sixteenths it has been on it.
fn last_of(v: &Voice) -> Option<(i32, usize)> {
    let given = |p: &Part| match p {
        Part::Given(s) => s.clone(),
        _ => Vec::new(),
    };
    let sung = if v.wrote.is_empty() {
        joined(&v.parts.iter().map(given).collect::<Vec<Slot>>())
    } else {
        joined(&v.wrote)
    };
    sung.last().and_then(|n| Some((n.0?, n.1)))
}

/// Where `(left (alto c5 d5) ...)` in what was woven last says each was.
fn left_in(was: &Node, who: &str) -> [Option<i32>; 2] {
    let of = |n: &Node| n.word().and_then(named);
    let all = was.list().unwrap_or_default().iter();
    let left = all.filter(|n| n.head() == Some("left"));
    let mut own = left.flat_map(|l| l.list().unwrap_or_default());
    match own.rfind(|n| n.head() == Some(who)).map(Node::list) {
        Some(Some([_, now, was, ..])) => [of(now), of(was)],
        _ => [None; 2],
    }
}

/// What someone of the cast sings that is given: how it is said on the page,
/// and its notes, in the octave it is written in.
type Sings = (Node, Sounds);

/// A scene of a song that writes itself, everyone in it at once. `(cast (alto
/// subject) (treble counter) (tenor free) (bass rests))`: a phrase or a tune
/// is sung as it is, in the octave where it lies best, and goes on freely if
/// it ends before the scene; `free` (or how a bass goes: `walking`...) is
/// written against all the others; `rests` is not there; `pedal` holds the
/// fifth, `roots` the root of each chord. In a section that is a `close` the
/// last chord is held by all.
fn weave(
    call: &Node,
    [cast, ground, was]: [&Node; 3],
    here: &Here,
    (own, three): (u64, bool),
    players: &[Player],
) -> R<Node> {
    let pen = Pen {
        at: call.at.clone(),
    };
    let (settings, key, chords) = grounds(ground, here)?;
    let mut under = before();
    under.three = three;
    let len = lay(&mut under, &chords, &key)?;
    if &*here.world.role != "close" {
        under.rest = usize::MAX;
    }
    let all = LEAD + len;
    let sings = |does: &Node| -> R<Sings> {
        let made = |notes: Vec<Written>| {
            let sung: Vec<_> = notes
                .iter()
                .map(|n| (n.0.map(|d| key.pitch(d)), n.1))
                .collect();
            let tune = pen.tune(&key, 0, &sung);
            (pen.with(&settings, pen.of("free", tune)), sung)
        };
        Ok(match does.word() {
            Some("pedal") => made(vec![(Some(5), 2 * len)]),
            Some("roots") => {
                let mut notes = Vec::new();
                for c in chords.list().unwrap_or_default().iter().skip(1) {
                    if let Some([d, long, ..]) = c.list() {
                        notes.push((whole(d), 4 * sixteenths(long)?));
                    }
                }
                made(notes)
            }
            _ => (pen.of("free", does.clone()), said(does, here)?.notes),
        })
    };
    let (mut voices, mut given): (Vec<Voice>, Vec<Option<Sings>>) = (Vec::new(), Vec::new());
    let mut parts: Vec<(&str, &Node)> = Vec::new();
    for c in cast.list().unwrap_or_default().iter().skip(1) {
        match c.list() {
            Some([who, does]) if who.word().is_some() => {
                parts.push((who.word().unwrap_or(""), does));
            }
            _ => return c.fault("(who what)"),
        }
    }
    parts.sort_by_key(|p| seat(p.0));
    if parts.iter().any(|p| p.1.word() == Some("pedal")) {
        under.pedal = Some(key.pitch(5));
    }
    let mut tunes: Vec<Vec<Written>> = Vec::new();
    for (who, does) in parts {
        if does.word() == Some("rests") {
            continue;
        }
        let from = arriving(left_in(was, who));
        let mut line = Line::silent(all);
        for (k, s) in from.iter().enumerate() {
            line.write(k * SLOT, all, s);
        }
        let mut slots = from.map(Part::Given).to_vec();
        let free = Manner::named(does);
        slots.resize(all / SLOT, Part::Free(free.unwrap_or(Manner::Any)));
        voices.push(Voice {
            who: who.into(),
            seat: seat(who),
            parts: slots,
            line,
            wrote: Vec::new(),
            ready: ready_in(was, who),
        });
        let sung = match free {
            Some(_) => None,
            None => Some(sings(does)?),
        };
        // (Its figures are everyone's.)
        if let (Some(s), Some(_)) = (&sung, does.word()) {
            tunes.push(
                s.1.iter()
                    .map(|n| (n.0.and_then(|p| key.degree(p)), n.1))
                    .collect(),
            );
        }
        given.push(sung);
    }
    if voices.is_empty() {
        return cast.fault("somebody has to sing");
    }
    // What is given, each where it lies best beside those before it.
    let mut octaves = vec![0; voices.len()];
    let mut ends = vec![0; voices.len()];
    for me in 0..voices.len() {
        let Some(Some((_, notes))) = given.get(me) else {
            continue;
        };
        let long = notes.iter().map(|n| n.1).sum::<usize>().min(2 * len);
        let here_too = long.div_ceil(2 * SLOT);
        let Some(v) = voices.get(me) else { continue };
        let others: Vec<&Voice> = voices.iter().filter(|o| o.who != v.who).collect();
        let desk = Desk::new(
            &under,
            others.iter().map(|o| &o.line).collect(),
            v.seat,
            others.iter().map(|o| o.seat).collect(),
            false,
            own,
        );
        // (What is given is given whole: before all else, in an octave where
        // whoever sings it has every note of it.)
        let lies = |reach: (i32, i32)| {
            let mut best: Option<(f32, i32, Vec<Slot>, Sounds)> = None;
            for octave in -4..=3 {
                let up = |n: &(Option<i32>, usize)| (n.0.map(|p| p + 12 * octave), n.1);
                let moved: Sounds = notes.iter().map(up).collect();
                let mut made = arriving([v.line.at(LEAD - 1), v.line.at(LEAD - 2)]).to_vec();
                made.extend(slots(&moved, here_too));
                let cost = beside(&desk, 0, &made) + 1000.0 * outside(reach, &moved);
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    best = Some((cost, octave, made, moved));
                }
            }
            best
        };
        let mut best = lies(within(v.seat));
        // (Where no octave is in reach of all who may be hired, one is of who
        // was: an oboe goes lower than a flute, a flute higher.)
        if let Some(own) = players.iter().find(|p| *p.name == *v.who).and_then(theirs)
            && best.as_ref().is_some_and(|b| outside(own, &b.3) > 0.0)
        {
            best = lies(own);
        }
        let Some((_, octave, made, _)) = best else {
            continue;
        };
        if let (Some(o), Some(e)) = (octaves.get_mut(me), ends.get_mut(me)) {
            (*o, *e) = (octave, made.len());
        }
        if let Some(v) = voices.get_mut(me) {
            for (k, s) in made.into_iter().enumerate() {
                v.line.write(k * SLOT, all, &s);
                if let Some(p) = v.parts.get_mut(k) {
                    *p = Part::Given(s);
                }
            }
        }
    }
    let mut known: Vec<Vec<(usize, i32)>> = Vec::new();
    for cell in tunes.iter().flat_map(|t| cells(t)) {
        if !known.contains(&cell) && known.len() < 6 {
            known.push(cell);
        }
    }
    let known = figures(&known);
    let plain = voices.clone();
    let hangs = hanging(&under, &voices);
    if let Some(v) = hangs.and_then(|me| voices.get_mut(me))
        && let Some(p) = v.parts.get_mut(LEAD / SLOT)
    {
        *p = Part::Hangs;
    }
    freed(&under, &mut voices, &known, own);
    // (It hangs only against somebody, and whoever fell onto another's note was
    // not heard to: else all goes as it would have.)
    let to = |v: &Voice| v.line.at(LEAD + 2);
    if let Some(v) = hangs.and_then(|me| voices.get(me)) {
        let others = || voices.iter().filter(|o| o.who != v.who);
        let there: Vec<i32> = others().filter_map(|o| o.line.at(LEAD)).collect();
        let sour = v.line.at(LEAD).is_some_and(|p| wants_to_fall(p, &there));
        if !sour || others().any(|o| to(o) == to(v)) {
            voices = plain;
            freed(&under, &mut voices, &known, own);
        }
    }
    // As it is written, from the top; and where each is left.
    let mut out = vec![pen.word("par")];
    let mut left = vec![pen.word("left")];
    for (me, v) in voices.iter().enumerate().rev() {
        let octave = octaves.get(me).copied().unwrap_or(0);
        let end = ends.get(me).copied().unwrap_or(0).max(LEAD / SLOT);
        let mut line = Vec::new();
        if let Some(Some((say, _))) = given.get(me) {
            line.push(pen.octaves(octave, say.clone()));
        }
        if let Some(rest) = v.wrote.get(end..).filter(|r| !r.is_empty()) {
            let octave = ((v.seat - 66).div_euclid(12) + 1).clamp(-2, 1);
            let mut tune = pen.tune(&key, octave, &joined(rest));
            if end == LEAD / SLOT && matches!(v.parts.get(end), Some(Part::Hangs)) {
                tune = pen.held_over(tune);
            }
            let tune = pen.octaves(octave, pen.of("free", tune));
            line.push(pen.with(&settings, tune));
        }
        if line.len() > 1 {
            line.insert(0, pen.word("seq"));
            line = vec![pen.list(line)];
        }
        line.insert(0, pen.word(&v.who));
        out.push(pen.list(line));
        let at = |back: usize| match v.line.at(all - back) {
            Some(p) => pen.word(&name(p)),
            None => pen.word("-"),
        };
        let mut was = vec![pen.word(&v.who), at(1), at(2)];
        // (On it for a beat or more, and in accord with all to the end.)
        if let Some((p, long)) = last_of(v)
            && long >= SLOT
            && (voices.iter().filter(|o| o.who != v.who).filter_map(last_of))
                .all(|(q, _)| clash(p - q) == 0.0)
        {
            was.push(pen.word("ready"));
        }
        left.push(pen.list(was));
    }
    out.push(pen.list(left));
    Ok(pen.list(out))
}

/// Whether a note over the bass hangs among those there: a second, a seventh or a
/// tritone from one of them, or a fourth over the lowest. (Under a fifth it does
/// not, though that is a fourth turned round.)
fn wants_to_fall(p: i32, there: &[i32]) -> bool {
    let low = there.iter().min();
    (there.iter()).any(|q| clash(p - q) > 0.0 || Some(q) == low && p > *q && (p - q) % 12 == 5)
}

/// Who holds the last note over into a scene where somebody comes in with a tune
/// after a rest: a voice over the bass that is free and ready to, and has a note of
/// the new chord a step under it. So the one who comes in has the beat, and the
/// other falls after it.
fn hanging(under: &Under, voices: &[Voice]) -> Option<usize> {
    let given = |v: &&Voice| matches!(v.parts.get(LEAD / SLOT), Some(Part::Given(_)));
    let tunes: Vec<&Voice> = voices.iter().filter(given).collect();
    let enters = |v: &&Voice| v.line.at(LEAD - 1).is_none() && v.line.at(LEAD).is_some();
    if !tunes.iter().any(enters) {
        return None;
    }
    let (chord, scale) = (*under.chord.get(LEAD)?, *under.scale.get(LEAD)?);
    let mut best: Option<(bool, usize)> = None;
    for (me, v) in voices.iter().enumerate() {
        let free = matches!(v.parts.get(LEAD / SLOT), Some(Part::Free(Manner::Any)));
        let Some(p) = v.line.at(LEAD - 1).filter(|_| free && v.seat > BASS) else {
            continue;
        };
        let Some(to) = (1..=2).map(|by| p - by).find(|to| has(scale, *to)) else {
            continue;
        };
        let falls = has(scale, p) && !has(chord, p) && has(chord, to);
        // (Not onto the note of a tune, or that is not heard.)
        let clear = (tunes.iter().filter_map(|o| o.line.at(LEAD + 2)))
            .all(|q| q != to && clash(to - q) == 0.0);
        // (Nor on the wrong side of who comes in.)
        let crosses = tunes.iter().any(|o| {
            let first = o.line.at(LEAD).unwrap_or(p);
            enters(o) && (first == p || (o.seat > v.seat) != (first > p))
        });
        if !(v.ready && falls && clear) || crosses {
            continue;
        }
        // (Rather a whole step from the tune than a half; and rather higher.)
        let first = tunes.iter().filter_map(|o| o.line.at(LEAD));
        let rubs = first
            .map(|q| (p - q).rem_euclid(12))
            .any(|x| matches!(x, 1 | 11));
        if best.is_none_or(|b| (rubs, usize::MAX - me) < (b.0, usize::MAX - b.1)) {
            best = Some((rubs, me));
        }
    }
    best.map(|b| b.1)
}

/// The free voices written: the outer ones first, then again, each knowing
/// all (one alone knows them at once).
fn freed(under: &Under, voices: &mut [Voice], figures: &[Figure], own: u64) {
    let all = under.chord.len();
    let free = |v: &Voice| {
        v.parts
            .iter()
            .any(|p| matches!(p, Part::Free(_) | Part::Hangs))
    };
    let mut order: Vec<usize> = (0..voices.len()).collect();
    if order.len() > 2
        && let Some(top) = order.pop()
    {
        order.insert(1, top);
    }
    order.retain(|k| voices.get(*k).is_some_and(free));
    let rounds = order.len().min(2);
    for round in 0..rounds {
        for me in &order {
            let Some(v) = voices.get(*me) else { continue };
            let others = voices.iter().enumerate().filter(|(k, _)| k != me);
            let (lines, seats) = others.map(|(_, o)| (&o.line, o.seat)).unzip();
            let own = seed::mix(own, (*me + 16 * round) as u64);
            let desk = Desk::new(under, lines, v.seat, seats, false, own);
            let made = path(&desk, &v.parts, figures);
            if let Some(v) = voices.get_mut(*me) {
                for (k, s) in made.iter().enumerate() {
                    v.line.write(k * SLOT, all, s);
                }
                v.wrote = made;
            }
        }
    }
}

/// By how many half tones notes are out of what somebody can play, in all.
fn outside((low, high): (i32, i32), notes: &[(Option<i32>, usize)]) -> f32 {
    let far = |p: i32| (low - p).max(p - high).max(0);
    notes.iter().filter_map(|n| n.0).map(far).sum::<i32>() as f32
}

/// The same in the octave where that is least, for whoever of a fugue sings
/// it worst.
fn outside_all(notes: &[(Option<i32>, usize)]) -> f32 {
    let up = |by: i32| -> Vec<_> {
        notes
            .iter()
            .map(|n| (n.0.map(|p| p + 12 * by), n.1))
            .collect()
    };
    let least = |who: &str| {
        let all = (-4..=3).map(|by| outside(within(seat(who)), &up(by)));
        all.min_by(f32::total_cmp).unwrap_or(0.0)
    };
    let all = ["treble", "alto", "tenor", "bass"].map(least);
    all.into_iter().max_by(f32::total_cmp).unwrap_or(0.0)
}

/// Those notes that many steps up, and so much later; no longer than `most`.
fn behind(of: &Said, by: i64, late: usize, most: usize) -> Sounds {
    let step = |p: i32| match of.key.degree(p) {
        Some(d) => of.key.pitch(d + by),
        None => p,
    };
    let mut out = vec![(None, late)];
    out.extend(of.notes.iter().map(|n| (n.0.map(step), n.1)));
    let mut at = 0;
    for x in &mut out {
        x.1 = x.1.min(most.saturating_sub(at));
        at += x.1;
    }
    out.retain(|x| x.1 > 0);
    out
}

/// The same tune half a bar or a bar behind itself, on whichever step it goes
/// best: with the chords `ground`, and no longer than they are, if there are
/// any to go with; `pedal`, over the held fifth of their key.
fn chase(
    call: &Node,
    leader: &Node,
    (ground, pedal): (Option<&Node>, bool),
    here: &Here,
) -> R<Node> {
    let first = said(leader, here)?;
    let long = first.notes.iter().map(|n| n.1).sum::<usize>();
    let mut under = before();
    let most = match ground {
        Some(g) => {
            let (_, key, chords) = grounds(g, here)?;
            under.pedal = pedal.then(|| key.pitch(5));
            2 * lay(&mut under, &chords, &key)?
        }
        None => usize::MAX,
    };
    // (Four slots more than it: the last of the one behind.)
    let all = LEAD + (long / 2).next_multiple_of(SLOT) + 4 * SLOT;
    under.chord.resize(all, 0xFFF);
    under.third.resize(all, -1);
    under.root.resize(all, 0);
    under.scale.resize(all, 0xFFF);
    under.fresh.resize(all, false);
    under.rest = usize::MAX;
    let mut line = Line::silent(all);
    let count = (all - LEAD) / SLOT;
    for (k, s) in slots(&first.notes, count).iter().enumerate() {
        line.write(LEAD + k * SLOT, all, s);
    }
    let sounds: Vec<i32> = line.on.iter().flatten().copied().collect();
    let middle = sounds.iter().sum::<i32>() / (sounds.len().max(1) as i32);
    let desk = Desk::new(&under, vec![&line], middle, vec![middle], true, 0);
    let mut best: Option<(f32, Sounds)> = None;
    for late in [8, 16] {
        for by in -3..=3 {
            let notes = behind(&first, by, late, most);
            // (On its own step, or as an answer: that is how it is known. And
            // the closer behind the better.)
            let known = if matches!(by, 0 | -3 | 3) { 0.0 } else { 3.0 };
            let cost = beside(&desk, LEAD, &slots(&notes, count)) + known + late as f32 / 4.0;
            let cost = cost + 1000.0 * outside_all(&notes);
            if best.as_ref().is_none_or(|b| cost < b.0) {
                best = Some((cost, notes));
            }
        }
    }
    let pen = Pen {
        at: call.at.clone(),
    };
    let notes = best.map(|b| b.1).unwrap_or_default();
    Ok(pen.with(&first.settings, pen.tune(&first.key, 0, &notes)))
}

/// A chord a half bar that has as much as can be of what two lines sing on the
/// beat, and goes on from the one before.
fn stand(call: &Node, [one, other]: [&Node; 2], here: &Here) -> R<Node> {
    let one = said(one, here)?;
    let other = said(other, here)?;
    let long = |s: &Said| s.notes.iter().map(|n| n.1).sum::<usize>().div_ceil(2);
    let count = long(&one).max(long(&other)).next_multiple_of(2 * SLOT) / SLOT;
    let mut sung = Vec::new();
    for s in [&one, &other] {
        let mut line = Line::silent(count * SLOT);
        for (k, x) in slots(&s.notes, count).iter().enumerate() {
            line.write(k * SLOT, count * SLOT, x);
        }
        sung.push(line);
    }
    let key = &one.key;
    let tones = |d: i64| {
        let bit = |p: i32| 1u16 << p.rem_euclid(12);
        let root = key.pitch(d);
        if d == 3 && key.harmonic() {
            return bit(root) | bit(root + 4) | bit(root + 7);
        }
        bit(root) | bit(key.pitch(d + 2)) | bit(key.pitch(d + 4))
    };
    let far = |d: i64, slot: usize| -> f32 {
        let mut out = if matches!(d, 3 | 7) { 0.8 } else { 0.0 };
        for t in slot * SLOT..(slot + 1) * SLOT {
            for p in sung.iter().filter_map(|l| l.at(t)) {
                out += if has(tones(d), p) {
                    0.0
                } else {
                    2.0 * weight(t)
                };
            }
        }
        out
    };
    let from = |was: i64, d: i64| match (d - was).rem_euclid(7) {
        0 => 1.5,
        3 => -0.6,
        _ => 0.0,
    };
    // (The cheapest way to each chord of each half bar, and its cost.)
    let mut ways: Vec<(f32, Vec<i64>)> = (1..=7).map(|d| (far(d, 0), vec![d])).collect();
    for slot in 1..count {
        let next = |d: i64| {
            let to = |w: &(f32, Vec<i64>)| w.0 + from(w.1.last().copied().unwrap_or(1), d);
            let best = ways.iter().min_by(|a, b| to(a).total_cmp(&to(b)));
            best.map(|w| {
                let mut all = w.1.clone();
                all.push(d);
                (to(w) + far(d, slot), all)
            })
        };
        ways = (1..=7).filter_map(next).collect();
    }
    let pen = Pen {
        at: call.at.clone(),
    };
    let best = ways.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![pen.word("chords")];
    for d in best.map(|b| b.1).unwrap_or_default() {
        out.push(pen.list(vec![pen.whole(d), pen.number(Q::ratio::<1, 2>())]));
    }
    Ok(pen.with(&one.settings, pen.list(out)))
}
