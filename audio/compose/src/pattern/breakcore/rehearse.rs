//! The editor rehearsing: listening to what a move did, and taking back the
//! ones that did harm.
//!
//! The editor writes its moves on a break's tape and publishes each on the
//! lane; written once, the song can be rendered, and then there is
//! something to hear. A rehearsal is given what a listener at the desk
//! has: one deck's sound alone, the tempo, how fast that deck's strokes
//! come in (a record's at once, a deck fitted in grains over a grain),
//! the moves made on that deck ([`Move`]: what the lane says of each, and
//! where its deck strikes), and where it can be had the low end the deck
//! plays over. [`judge`] hears each move four ways: whether it is in the
//! sound as it was claimed, each reading set against the same reading
//! where the move claims nothing (a stroke against the place half way to
//! the next, a stop against the bars before it, a gate against the bars
//! before it too, a cut against the level it cut from); whether the deck
//! clicks at its edges; whether it stands over the kick or the downbeat
//! it plays across, in the lows, where the two are heard as one; and
//! whether it is the move before it again, the same kind at the same
//! place in the bar and as long, several times running. Each verdict
//! carries what the editor would do about it alone: keep the move, soften
//! it (a few milliseconds of fade at the edge that clicks, played lower
//! under the kick, ended before the beat it hides), or take it back.
//! [`settle`] then reads the verdicts over the whole form and decides what
//! is really taken back, so that what the editor meant survives: a move at
//! an arrival is never taken back, the ones in the middle of a phrase go
//! before the ones that end it, and no section keeps less than a stated
//! share of what was written for it.
//!
//! Nothing here depends on how loud the whole is: the sound is heard
//! against its own loudest sample, and every reading is one level against
//! another.

use crate::pattern::draw::Group;
use crate::pattern::lane::Gesture;
use crate::pattern::measure::frame;
use crate::pattern::score::{Edit, Fit, Part, Score, Tape};
use crate::pattern::teach;

/// The kinds of move the lane publishes, without their numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Stutter,
    Roll,
    Reverse,
    Stop,
    Gate,
    Cut,
    Threes,
    Loop,
    Staircase,
    Repitch,
    Smear,
    Crush,
    Swap,
    Barrage,
}

impl Kind {
    /// The kind of a move as the lane has it.
    pub fn of(g: Gesture) -> Kind {
        match g {
            Gesture::Stutter { .. } => Kind::Stutter,
            Gesture::Roll { .. } => Kind::Roll,
            Gesture::Reverse => Kind::Reverse,
            Gesture::Stop => Kind::Stop,
            Gesture::Gate { .. } => Kind::Gate,
            Gesture::Cut => Kind::Cut,
            Gesture::Threes => Kind::Threes,
            Gesture::Loop => Kind::Loop,
            Gesture::Staircase => Kind::Staircase,
            Gesture::Repitch { .. } => Kind::Repitch,
            Gesture::Smear => Kind::Smear,
            Gesture::Crush => Kind::Crush,
            Gesture::Swap => Kind::Swap,
            Gesture::Barrage => Kind::Barrage,
        }
    }

    /// Its name, as the teacher counts it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Stutter => "stutter",
            Kind::Roll => "roll",
            Kind::Reverse => "reverse",
            Kind::Stop => "stop",
            Kind::Gate => "gate",
            Kind::Cut => "cut",
            Kind::Threes => "threes",
            Kind::Loop => "loop",
            Kind::Staircase => "staircase",
            Kind::Repitch => "repitch",
            Kind::Smear => "smear",
            Kind::Crush => "crush",
            Kind::Swap => "swap",
            Kind::Barrage => "barrage",
        }
    }

    /// Whether it is a move of strokes: the tape struck again and again.
    pub fn strikes(self) -> bool {
        matches!(
            self,
            Kind::Stutter | Kind::Roll | Kind::Threes | Kind::Loop | Kind::Staircase
        )
    }

    /// Whether the sound alone can say it was made (a reverse, a smear, a
    /// repitch, a crush and a swap cannot be told from a chopped break).
    pub fn told(self) -> bool {
        self.strikes() || matches!(self, Kind::Stop | Kind::Gate | Kind::Cut | Kind::Barrage)
    }
}

/// Where a move is in its section's phrases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On a section's first bar, or running up to its end: where the song
    /// arrives, or hands over.
    Arrival,
    /// On the last bar of a phrase of four.
    PhraseEnd,
    /// Anywhere else.
    Mid,
}

/// Where a move over bars `from..to` is in a section over bars
/// `section.0..section.1`, phrased in fours from its start.
pub fn place(from: f64, to: f64, section: (f64, f64)) -> Place {
    let bar = (from - section.0 + 1e-9).floor();
    if bar < 1.0 || to >= section.1 - 1e-9 {
        Place::Arrival
    } else if (bar as i64).rem_euclid(4) == 3 {
        Place::PhraseEnd
    } else {
        Place::Mid
    }
}

/// A move as the rehearsal is told of it: what the lane publishes, and
/// what its deck was written to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub kind: Kind,
    /// The bars it starts on and ends on, from the song's start.
    pub from: f64,
    pub to: f64,
    /// Where its deck strikes in it (bars, the first at `from`): each play
    /// that starts in its span and each stroke of one struck again. Empty
    /// where it is not a move of strokes.
    pub strokes: Vec<f64>,
    /// A gate's cells and which are open (the first the lowest bit).
    pub gate: Option<(u8, u32)>,
    /// Which section of the form it is in.
    pub section: usize,
    pub place: Place,
    /// Whether its deck can show a stroke's attack: not one fitted in
    /// grains, whose strokes come in under a grain's window.
    pub attacks: bool,
}

impl Move {
    /// A move of `kind` over bars `from..to`, in the middle of a phrase of
    /// section 0, with no strokes said.
    pub fn new(kind: Kind, from: f64, to: f64) -> Move {
        Move {
            kind,
            from,
            to,
            strokes: Vec::new(),
            gate: None,
            section: 0,
            place: Place::Mid,
            attacks: true,
        }
    }

    /// The same on a deck fitted in grains: one that cannot show a
    /// stroke's attack.
    pub fn in_grains(mut self) -> Move {
        self.attacks = false;
        self
    }

    /// The same struck `n` times evenly over its span.
    pub fn evenly(mut self, n: u16) -> Move {
        let len = self.to - self.from;
        self.strokes = (0..n)
            .map(|k| self.from + len * f64::from(k) / f64::from(n.max(1)))
            .collect();
        self
    }

    /// The same struck on the bars `strokes`.
    pub fn struck(mut self, strokes: Vec<f64>) -> Move {
        self.strokes = strokes;
        self
    }

    /// The same cut by a gate of `cells` cells, open where `mask` has a bit.
    pub fn gated(mut self, cells: u8, mask: u32) -> Move {
        self.gate = Some((cells, mask));
        self
    }

    /// The same in section `section`, at `place` in it.
    pub fn placed(mut self, section: usize, place: Place) -> Move {
        self.section = section;
        self.place = place;
        self
    }
}

/// A move read off a score, and which of the decks asked about plays it
/// (none where the score does not say: a move no one deck makes).
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub deck: Option<usize>,
    pub mv: Move,
}

/// Whether a play edited by `e` is what makes a move of `kind`.
fn makes(kind: Kind, e: &Edit) -> bool {
    matches!(
        (kind, e),
        (Kind::Stutter | Kind::Roll, Edit::Strike { .. })
            | (Kind::Reverse, Edit::Reverse)
            | (Kind::Stop, Edit::Brake(_))
            | (Kind::Gate, Edit::Gate { .. })
            | (Kind::Smear, Edit::Smear)
            | (Kind::Repitch, Edit::Pitch(_))
    )
}

/// The plays written for `tape`: the bars each starts and ends on, and its
/// edits.
fn plays(tape: &Tape) -> impl Iterator<Item = (f64, f64, &[Edit])> {
    tape.phrases.iter().flat_map(|c| {
        let (at, step) = (c.at.to_f64(), c.step.to_f64());
        c.plays.iter().map(move |p| {
            let a = at + step * f64::from(p.step);
            (a, a + step * f64::from(p.steps.max(1)), p.edits.as_slice())
        })
    })
}

/// Whether a play is silent: a rest.
fn rests(edits: &[Edit]) -> bool {
    edits.iter().any(|e| matches!(e, Edit::Rest))
}

/// Where `tape` strikes in bars `from..to`: each sounding play that starts
/// there, and each stroke of one struck again.
fn strikes(tape: &Tape, from: f64, to: f64) -> Vec<f64> {
    // (A stroke's place in its play, read off the tape's own law on a
    // length long enough to keep it.)
    const LONG: usize = 1 << 24;
    let mut out = Vec::new();
    for (a, b, edits) in plays(tape) {
        if a < from - 1e-6 || a > to - 1e-6 || rests(edits) {
            continue;
        }
        let (n, ratio) = (edits.iter())
            .find_map(|e| match e {
                Edit::Strike { n, ratio, .. } => Some((*n, *ratio)),
                _ => None,
            })
            .unwrap_or((1, None));
        for s in teach::stroke_starts(n, ratio, LONG) {
            out.push(a + (b - a) * s as f64 / LONG as f64);
        }
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    out
}

/// Every move `score` publishes on its lane, as a rehearsal is told of
/// it: which of the tapes `decks` (parts' names) plays it (the first with
/// a play in its span edited as the move needs, else the first with a
/// sounding play that starts where it does), where that deck strikes in
/// it (where the score does not say, a stutter's and a roll's strokes
/// evenly, threes every three sixteenths, a staircase every eighth), its
/// section and its place in it, and whether that deck is fitted in grains.
/// In the lane's order.
pub fn written<G: Group>(score: &Score<G>, decks: &[&str]) -> Vec<Written> {
    let tapes: Vec<Option<&Tape>> = (decks.iter())
        .map(|d| {
            score.parts().iter().find_map(|(name, _, p)| match p {
                Part::Tape { tape, .. } if name == d => Some(&**tape),
                _ => None,
            })
        })
        .collect();
    let sections: Vec<(f64, f64)> = (score.chart.sections.iter())
        .map(|s| (s.span.from().to_f64(), s.span.to().to_f64()))
        .collect();
    (score.moves().iter())
        .map(|c| {
            let kind = Kind::of(c.what);
            let (from, to) = (c.span.from().to_f64(), c.span.to().to_f64());
            let inside = |a: f64, b: f64| a < to - 1e-6 && b > from + 1e-6;
            let made = |t: &Tape| {
                plays(t).any(|(a, b, e)| inside(a, b) && e.iter().any(|e| makes(kind, e)))
            };
            let starts = |t: &Tape| plays(t).any(|(a, _, e)| (a - from).abs() < 1e-6 && !rests(e));
            let find =
                |which: &dyn Fn(&Tape) -> bool| tapes.iter().position(|t| t.is_some_and(which));
            let deck = find(&made).or_else(|| find(&starts));
            let mut mv = Move::new(kind, from, to);
            if kind.strikes() {
                let played = deck
                    .and_then(|d| tapes.get(d).copied().flatten())
                    .map(|t| strikes(t, from, to))
                    .unwrap_or_default();
                let every = |step: f64| -> Vec<f64> {
                    (0u32..)
                        .map(|k| from + f64::from(k) * step)
                        .take_while(|x| *x < to - 1e-6)
                        .collect()
                };
                mv = match (played.len() > 1, c.what) {
                    (true, _) => mv.struck(played),
                    (_, Gesture::Stutter { strokes } | Gesture::Roll { strokes }) => {
                        mv.evenly(strokes)
                    }
                    (_, Gesture::Threes) => mv.struck(every(3.0 / 16.0)),
                    (_, Gesture::Staircase) => mv.struck(every(1.0 / 8.0)),
                    _ => mv,
                };
            }
            if let Gesture::Gate { cells, mask } = c.what {
                mv = mv.gated(cells, mask);
            }
            let section = (sections.iter())
                .position(|s| from >= s.0 - 1e-9 && from < s.1 - 1e-9)
                .unwrap_or(sections.len().saturating_sub(1));
            let span = sections.get(section).copied().unwrap_or((0.0, f64::MAX));
            let grains = deck
                .and_then(|d| tapes.get(d).copied().flatten())
                .is_some_and(|t| matches!(t.fit, Fit::Hybrid { .. }));
            let mv = mv.placed(section, place(from, to, span));
            Written {
                deck,
                mv: if grains { mv.in_grains() } else { mv },
            }
        })
        .collect()
}

/// What a rehearsal listens to: one deck alone and, where they can be
/// had, the low end it plays over (`rest`: the kick and the sub) and the
/// whole mix with the deck in it (`mix`: what a cut is a cut of), each
/// interleaved stereo at `rate`, sample for sample in time, from the
/// song's first bar line at `bpm`; and how long a stroke of this
/// deck takes to come in (`attack_ms`: [`RECORD_MS`] for a deck played as
/// a record, the length of a grain for one fitted in grains).
#[derive(Clone, Copy, Debug)]
pub struct Ears<'a> {
    pub deck: &'a [f32],
    pub rest: Option<&'a [f32]>,
    pub mix: Option<&'a [f32]>,
    pub bpm: f64,
    pub rate: f32,
    pub attack_ms: f32,
}

/// How long a stroke of a deck played as a record takes to come in (ms).
pub const RECORD_MS: f32 = 4.0;

/// What the editor will and will not stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taste {
    /// A move hides what it plays over where it stands this far (dB) over
    /// it in the lows.
    pub hide_over: f64,
    /// Hidden by more than this (dB), a move is not played lower: it is
    /// taken back.
    pub hide_most: f64,
    /// A move is one too many when this many before it, running, were the
    /// same.
    pub repeats: usize,
    /// The fade (ms) put on an edge that clicks.
    pub fade_ms: f32,
    /// The share (0..1) of a move's strokes that can be read which must
    /// land for it to be heard.
    pub strokes: f64,
    /// The share (0..1) of a section's moves that are kept, whatever is
    /// heard of them.
    pub share: f64,
}

impl Taste {
    /// A move may be as loud as the kick under it and no louder; twelve
    /// decibels over it, it goes; the fourth of the same running goes; an
    /// edge is faded over three milliseconds; a move of strokes is heard
    /// where half of those that can be read land; three in five of a
    /// section's moves stay.
    pub const PLAIN: Taste = Taste {
        hide_over: 0.0,
        hide_most: 12.0,
        repeats: 3,
        fade_ms: 3.0,
        strokes: 0.5,
        share: 0.6,
    };
}

impl Default for Taste {
    fn default() -> Taste {
        Taste::PLAIN
    }
}

/// An edge of a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

/// A click at a move's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub edge: Edge,
    /// The sample it is at.
    pub at: usize,
    /// Its size against the sound's loudest sample (a jump of a tenth of
    /// it reads 0.1), and how far it stands over what bends around it (dB).
    pub size: f64,
    pub over: f64,
}

/// Why a move is taken back, the worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// It was claimed and is not in the sound.
    NotHeard,
    /// It hides the kick or the downbeat by more than lowering it mends.
    Hides,
    /// It is the move before it again, once too often.
    Repeats,
}

/// How a move is softened; nothing of it for a move left as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Softer {
    /// A fade in at its start and out at its end (ms; 0: none).
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
    /// Played this much lower (dB; 0: as it is).
    pub under_db: f32,
    /// Ended on this bar, before the beat it hides (none: as long as it
    /// is).
    pub until: Option<f64>,
}

impl Softer {
    /// Nothing softened.
    pub const NONE: Softer = Softer {
        fade_in_ms: 0.0,
        fade_out_ms: 0.0,
        under_db: 0.0,
        until: None,
    };

    /// Whether it softens anything.
    pub fn any(&self) -> bool {
        *self != Softer::NONE
    }
}

/// What is done with a move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decision {
    Keep,
    Soften(Softer),
    TakeBack(Why),
}

impl Decision {
    /// Whether the move is taken back.
    pub fn taken_back(&self) -> bool {
        matches!(self, Decision::TakeBack(_))
    }
}

/// The strokes of a move after its first, as a rehearsal counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strokes {
    pub written: usize,
    pub read: usize,
    pub landed: usize,
}

/// What a rehearsal heard of one move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verdict {
    /// Whether it is in the sound as claimed; none for a kind the sound
    /// cannot say ([`Kind::told`]), or one with nothing to read.
    pub heard: Option<bool>,
    /// What was read of it, each against its null: for a move of strokes
    /// the share of its strokes after the first that land, for a stop how
    /// much further its level falls than over the same length before it
    /// (dB), for a gate how much deeper it cuts than the same gate read
    /// just before it (dB), for a cut or a barrage how far the level inside it is
    /// under the level before it (dB).
    pub reading: Option<f64>,
    /// For a move of strokes, its strokes after the first: how many were
    /// written, how many of those could be read (one under 8 ms after the
    /// stroke before is too fast), and how many of those landed.
    pub strokes: Option<Strokes>,
    /// The largest click at one of its edges.
    pub click: Option<Click>,
    /// How far (dB) it stands over what it plays across in the lows, at
    /// the worst of the sixteenths where that sounds; none where nothing
    /// was given to set it against, or nothing sounds under it.
    pub over: Option<f64>,
    /// Whether that hides it.
    pub hides: bool,
    /// How many moves running just before it were the same: its kind, its
    /// place in the bar, its length.
    pub repeats: usize,
    /// What softening would mend of it, whatever is decided.
    pub softer: Softer,
    /// What the editor would do, hearing this move alone.
    pub decision: Decision,
}

/// A click is at an edge when it is this near it (ms).
pub const NEAR_MS: f32 = 3.0;

/// The least jump that is a click, against the loudest sample: under it a
/// click is 50 dB down.
pub const CLICK_FLOOR: f32 = 0.003;

/// How far (dB) a click stands over what bends around it.
pub const CLICK_OVER: f64 = 12.0;

/// A sound starts where the 10 ms after a place stand this far (dB) over
/// the 10 ms before it.
pub const STARTS: f64 = 6.0;

/// A start is a click where it is this much (dB) sharper than the deck's
/// own starts.
pub const START_OVER: f64 = 6.0;

/// A stroke lands where the level rises this much more (dB) at it than
/// half way to the next.
pub const STROKE_OVER: f64 = 6.0;

/// A stroke's attack is read over this (Hz): over a drum's ringing head.
pub const TOP: f32 = 2_000.0;

/// A cut is one where the level inside it is this far (dB) under the
/// level before it.
pub const CUT_DROP: f64 = 40.0;

/// The lows a move is set against what it plays over in (Hz): where a
/// kick's weight is, and where two sounds at once are one.
pub const LOWS: (f32, f32) = (30.0, 120.0);

/// What a move plays over counts where its lows are within this (dB) of
/// their loudest sixteenth: a kick, a downbeat's bass note.
pub const SOUNDS: f64 = 12.0;

/// Under this (dB under the loudest sample) nothing sounds to be hidden.
pub const QUIET: f64 = -80.0;

/// Softened under what it hides, a move is put this far (dB) under it.
pub const UNDER: f64 = 6.0;

/// The levels (dB) of `x` a sixteenth of `sixteenth` samples at a time.
fn sixteenths(x: &[f32], sixteenth: f64) -> Vec<f64> {
    let at = |k: usize| (k as f64 * sixteenth).round() as usize;
    (0..)
        .take_while(|k| at(k + 1) <= x.len())
        .map(|k| teach::level(x, at(k), at(k + 1)))
        .collect()
}

/// How sharply `x` rises about sample `at`: the level of the `wide`
/// samples after a point less the level of the `wide` before it (dB), the
/// most of the points within `wide / 2` of `at`.
fn rise(x: &[f32], at: usize, wide: usize) -> f64 {
    let wide = wide.max(2);
    let reach = wide / 2;
    (0..=2 * reach)
        .step_by((wide / 16).max(1))
        .map(|k| {
            let t = (at + k).saturating_sub(reach);
            teach::level(x, t, t + wide) - teach::level(x, t.saturating_sub(wide), t)
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// What bends most within [`NEAR_MS`] of a sample of a sound: where, how
/// far, and the levels (dB) of the 10 ms after it and the 10 ms before it
/// (the millisecond either side of it aside).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bent {
    at: usize,
    top: f32,
    after: f64,
    before: f64,
}

impl Bent {
    /// Whether a sound starts there: the 10 ms after it stand
    /// [`STARTS`] over the 10 ms before it.
    fn starts(&self) -> bool {
        self.after - self.before >= STARTS
    }

    /// How sharp it is for what follows it: the bend over the level of
    /// the 10 ms after it (dB).
    fn sharp(&self) -> f64 {
        2.0 * teach::db(f64::from(self.top)) - self.after
    }
}

/// The bend of `x` at sample `i`: how far it leaves the line of its
/// neighbours (its second difference).
fn bend(x: &[f32], i: usize) -> f32 {
    match (i.checked_sub(1).and_then(|j| x.get(j)), x.get(i), x.get(i + 1)) {
        (Some(a), Some(b), Some(c)) => (c - 2.0 * b + a).abs(),
        _ => 0.0,
    }
}

/// What bends most within [`NEAR_MS`] of sample `edge` of `x`.
fn bent(x: &[f32], rate: f32, edge: usize) -> Bent {
    let ms = |t: f32| ((t * rate / 1000.0) as usize).max(1);
    let (near, guard, ten) = (ms(NEAR_MS), ms(1.0), ms(10.0));
    let (mut at, mut top) = (edge, 0.0f32);
    for i in edge.saturating_sub(near)..=edge + near {
        let b = bend(x, i);
        if b > top {
            (at, top) = (i, b);
        }
    }
    Bent {
        at,
        top,
        after: teach::level(x, at + guard, at + guard + ten),
        before: teach::level(x, at.saturating_sub(guard + ten), at.saturating_sub(guard)),
    }
}

/// How sharp the sharpest of a deck's own starts are: of the sixteenths
/// of `x` (`sixteenth` samples each) on which a sound starts and which
/// are not within 6 ms of one of `edges` (the moves' own), the bend
/// against the level that follows it ([`click`]), at the 95th percentile.
/// None where there are fewer than eight such starts: nothing to set a
/// start against.
pub fn starts(x: &[f32], rate: f32, sixteenth: f64, edges: &[usize]) -> Option<f64> {
    let far = (2.0 * NEAR_MS * rate / 1000.0) as usize;
    let mut edges = edges.to_vec();
    edges.sort_unstable();
    let own = |f: usize| {
        let k = edges.partition_point(|e| *e + far < f);
        edges.get(k).is_some_and(|e| e.abs_diff(f) <= far)
    };
    let sharp: Vec<f64> = (0..)
        .map(|k| (f64::from(k) * sixteenth.max(1.0)).round() as usize)
        .take_while(|f| *f < x.len())
        .filter(|f| !own(*f))
        .map(|f| bent(x, rate, f))
        .filter(|b| b.top > 0.0 && b.starts())
        .map(|b| b.sharp())
        .collect();
    (sharp.len() >= 8).then(|| teach::quantile(&sharp, 0.95))
}

/// The click of `x` (at `rate`, its loudest sample 1) within [`NEAR_MS`]
/// of sample `edge`, if there is one: the sample there at which the wave
/// bends most (how far it leaves the line of its neighbours: its second
/// difference), where that bend is [`CLICK_FLOOR`] or more and is not what
/// is around it. Where no sound starts there, that is: it stands
/// [`CLICK_OVER`] dB over all but the largest fiftieth of the bends within
/// 40 ms of it (the millisecond either side of it aside: a click is over
/// in that). Where a sound starts there (the 10 ms after it [`STARTS`]
/// over the 10 ms before it) a stroke bends too, and the start itself is
/// no click: it is one only where it is sharper than the deck's own
/// starts are, its bend against the level that follows it [`START_OVER`]
/// over `own` (what [`starts`] reads of the deck; none: no start is a
/// click). The sample it is at, its size and how far it stands over. It
/// is read about the sample itself, on no grid of windows: the same sound
/// a few samples later reads the same.
pub fn click(x: &[f32], rate: f32, edge: usize, own: Option<f64>) -> Option<(usize, f64, f64)> {
    let ms = |t: f32| ((t * rate / 1000.0) as usize).max(1);
    let (reach, guard) = (ms(40.0), ms(1.0));
    let b = bent(x, rate, edge);
    if b.top < CLICK_FLOOR {
        return None;
    }
    let over = if b.starts() {
        b.sharp() - own? - START_OVER + CLICK_OVER
    } else {
        let mut around: Vec<f32> = (b.at.saturating_sub(reach)..=b.at + reach)
            .filter(|i| i.abs_diff(b.at) > guard)
            .map(|i| bend(x, i))
            .collect();
        around.sort_by(f32::total_cmp);
        let most = (around.get(around.len().saturating_sub(1) * 49 / 50))
            .copied()
            .unwrap_or(0.0);
        2.0 * (teach::db(f64::from(b.top)) - teach::db(f64::from(most)))
    };
    (over >= CLICK_OVER).then_some((b.at, f64::from(b.top), over))
}

/// Whether two moves are the same to the ear that counts repeats: one
/// kind, one place in the bar, one length.
fn same(a: &Move, b: &Move) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() < 1e-6;
    a.kind == b.kind
        && near(a.from.rem_euclid(1.0), b.from.rem_euclid(1.0))
        && near(a.to - a.from, b.to - b.from)
}

/// How many moves running just before move `i` of `moves` (in time) are
/// the same as it: moves of other kinds between them aside, each no more
/// than two bars before the next.
fn running(moves: &[Move], i: usize) -> usize {
    let Some(m) = moves.get(i) else {
        return 0;
    };
    let (mut n, mut last) = (0, m.from);
    for b in moves.iter().take(i).rev().filter(|b| b.kind == m.kind) {
        if !same(m, b) || last - b.from > 2.0 + 1e-6 {
            break;
        }
        n += 1;
        last = b.from;
    }
    n
}

/// What a rehearsal hears of each of `moves` (those made on the deck
/// listened to, in time): one verdict a move, in their order.
///
/// Heard, each reading against its null. A move of strokes:
/// `taste.strokes` of its strokes after the first that can be read land
/// (how many were written, read and landed is in the verdict), a stroke
/// landing where the level
/// rises [`STROKE_OVER`] more at its frame than half way to the stroke
/// before it, in the whole sound or in what of it is over [`TOP`] (the
/// level after against the level before, over the deck's
/// `attack_ms` or a quarter of the gap between the two strokes, whichever
/// is shorter; a stroke under 8 ms after the one before is too fast to
/// read). A stop: its level falls ([`teach::fall`]) [`teach::STOP_FALL`]
/// further than over the same length just before it. A gate: its open
/// cells stand [`teach::GATE_DEPTH`] further over its shut than the same
/// gate read over the same length just before it. A cut: the whole mix
/// where that is given (the deck alone where not) is [`CUT_DROP`] under its level over the same
/// length before the cut (a quarter of a bar at most), past the cut's
/// first 64th of a bar; a barrage: the deck alone is.
///
/// A click is one ([`click`]) within [`NEAR_MS`] of an edge, given to the
/// one move whose edge is nearest (of two that meet there, to the one
/// that starts); where a sound starts on the edge, as at most moves'
/// starts, it is a click only where sharper than the deck's own starts
/// away from every move ([`starts`]). A move hides what it plays over where, on a sixteenth of
/// its span on which that sounds in [`LOWS`], the deck's lows stand
/// `taste.hide_over` over it.
///
/// Alone, a move that was claimed and is not heard is taken back (a cut
/// or a barrage that is not one is kept: the cure for what sounds in it
/// is not the editor's); so is the one that makes `taste.repeats` of the
/// same running, and one that hides by more than `taste.hide_most`. One
/// that hides by less is played lower ([`UNDER`] under what it hides),
/// or, where it hides only past its middle, ended before that beat; one
/// that clicks is faded at that edge.
pub fn judge(ears: &Ears<'_>, moves: &[Move], taste: &Taste) -> Vec<Verdict> {
    let rate = ears.rate;
    let at = |bar: f64| frame(bar, ears.bpm, rate);
    let mut deck = teach::mono(ears.deck);
    let mut rest = ears.rest.map(teach::mono);
    let mut mix = ears.mix.map(teach::mono);
    // (Everything against the loudest sample of what is heard.)
    let peak = (deck.iter())
        .chain(rest.iter().flatten())
        .chain(mix.iter().flatten())
        .fold(0.0f32, |p, x| p.max(x.abs()));
    if peak > 0.0 {
        let all = (deck.iter_mut())
            .chain(rest.iter_mut().flatten())
            .chain(mix.iter_mut().flatten());
        for x in all {
            *x /= peak;
        }
    }
    // The clicks at the moves' edges, each given to the nearest edge.
    let near = ((NEAR_MS * rate / 1000.0) as usize).max(1);
    let sixteenth = 15.0 / ears.bpm * f64::from(rate);
    let edges: Vec<usize> = (moves.iter())
        .flat_map(|m| [at(m.from), at(m.to)])
        .collect();
    let own = starts(&deck, rate, sixteenth, &edges);
    let mut found: Vec<(usize, f64, f64)> = (edges.iter())
        .filter_map(|edge| click(&deck, rate, *edge, own))
        .collect();
    found.sort_by_key(|c| c.0);
    found.dedup_by_key(|c| c.0);
    let mut clicks: Vec<Option<Click>> = vec![None; moves.len()];
    for (t, size, over) in found {
        let mut best: Option<(usize, usize, Edge)> = None;
        for (i, m) in moves.iter().enumerate() {
            for (edge, f) in [(Edge::Start, at(m.from)), (Edge::End, at(m.to))] {
                let d = f.abs_diff(t);
                let nearer = match best {
                    None => true,
                    Some((was, _, e)) => d < was || (d == was && edge == Edge::Start && e != edge),
                };
                if d <= near && nearer {
                    best = Some((d, i, edge));
                }
            }
        }
        if let Some((_, i, edge)) = best
            && let Some(c) = clicks.get_mut(i)
            && c.is_none_or(|c| c.size < size)
        {
            *c = Some(Click {
                edge,
                at: t,
                size,
                over,
            });
        }
    }
    let lows = |x: &[f32]| teach::band(x, rate, Some(LOWS.0), Some(LOWS.1));
    let under = rest.as_ref().map(|r| {
        let (mine, theirs) = (lows(&deck), lows(r));
        let top = sixteenths(&theirs, sixteenth)
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max);
        (mine, theirs, top)
    });
    let attack = ((ears.attack_ms.max(1.0) * rate / 1000.0) as usize).max(2);
    let top = teach::band(&deck, rate, Some(TOP), None);
    (moves.iter().enumerate())
        .map(|(i, m)| {
            let (a, b) = (at(m.from), at(m.to));
            let len = b.saturating_sub(a);
            let past = at(m.from + 1.0 / 64.0).min(b);
            let mut strokes = None;
            let (reading, heard) = match m.kind {
                k if k.strikes() => {
                    let least = (0.008 * rate) as usize;
                    let frames: Vec<usize> = m.strokes.iter().map(|s| at(*s)).collect();
                    let landed: Vec<bool> = (frames.windows(2))
                        .filter_map(|w| match w {
                            [before, here] if here.saturating_sub(*before) >= least => {
                                let gap = here - before;
                                let wide = attack.min(gap / 4);
                                // (In the whole sound, or in its top alone: a
                                // low drum struck again while it rings is as
                                // loud after the stroke as before it, and
                                // only its attack says it was struck.)
                                let over = |x: &[f32]| {
                                    rise(x, *here, wide) - rise(x, here - gap / 2, wide)
                                };
                                Some(over(&deck).max(over(&top)) >= STROKE_OVER)
                            }
                            _ => None,
                        })
                        .collect();
                    let on = landed.iter().filter(|l| **l).count();
                    strokes = Some(Strokes {
                        written: frames.len().saturating_sub(1),
                        read: landed.len(),
                        landed: on,
                    });
                    if landed.is_empty() {
                        (None, None)
                    } else {
                        let share = on as f64 / landed.len() as f64;
                        (Some(share), Some(share >= taste.strokes))
                    }
                }
                Kind::Stop => {
                    let null = teach::fall(&deck, a.saturating_sub(len), a).min(0.0);
                    let f = teach::fall(&deck, a, b) - null;
                    (Some(f), Some(f <= -teach::STOP_FALL))
                }
                Kind::Gate => (m.gate)
                    .and_then(|(cells, mask)| {
                        let d = teach::gate_depth(&deck, a, b, cells, mask)?;
                        let null = (a.checked_sub(len))
                            .and_then(|z| teach::gate_depth(&deck, z, a, cells, mask))
                            .unwrap_or(0.0);
                        Some(d - null.max(0.0))
                    })
                    .map_or((None, None), |d| (Some(d), Some(d >= teach::GATE_DEPTH))),
                Kind::Cut | Kind::Barrage => {
                    // (A cut is of the whole band: another deck that
                    // plays through it is heard in the mix, not here.)
                    let x = match (&mix, m.kind) {
                        (Some(mix), Kind::Cut) => mix,
                        _ => &deck,
                    };
                    let before = a.saturating_sub(len.min(at(0.25)));
                    let drop = teach::level(x, before, a) - teach::level(x, past, b);
                    (Some(drop), Some(drop >= CUT_DROP))
                }
                _ => (None, None),
            };
            // What it plays over, a sixteenth at a time: the worst, and the
            // first bar on which it hides.
            let mut over: Option<f64> = None;
            let mut first = None;
            if let Some((mine, theirs, top)) = &under {
                let mut k = (m.from * 16.0 - 1e-6).ceil();
                while k / 16.0 < m.to - 1e-6 {
                    let (f, g) = (at(k / 16.0), at((k + 1.0) / 16.0));
                    let them = teach::level(theirs, f, g);
                    if them > top - SOUNDS && them > QUIET {
                        let by = teach::level(mine, f, g) - them;
                        over = Some(over.map_or(by, |o| o.max(by)));
                        if by >= taste.hide_over && first.is_none() {
                            first = Some(k / 16.0);
                        }
                    }
                    k += 1.0;
                }
            }
            let hides = over.is_some_and(|o| o >= taste.hide_over);
            let repeats = running(moves, i);
            let click = clicks.get(i).copied().flatten();
            let mut softer = Softer::NONE;
            match click.map(|c| c.edge) {
                Some(Edge::Start) => softer.fade_in_ms = taste.fade_ms,
                Some(Edge::End) => softer.fade_out_ms = taste.fade_ms,
                None => {}
            }
            if let (true, Some(o)) = (hides, over) {
                match first.filter(|q| *q >= 0.5 * (m.from + m.to)) {
                    Some(q) => softer.until = Some(q),
                    None => softer.under_db = (o - taste.hide_over + UNDER) as f32,
                }
            }
            let missed = heard == Some(false) && !matches!(m.kind, Kind::Cut | Kind::Barrage);
            let decision = if missed {
                Decision::TakeBack(Why::NotHeard)
            } else if hides && over.is_some_and(|o| o > taste.hide_most) {
                Decision::TakeBack(Why::Hides)
            } else if repeats >= taste.repeats {
                Decision::TakeBack(Why::Repeats)
            } else if softer.any() {
                Decision::Soften(softer)
            } else {
                Decision::Keep
            };
            Verdict {
                heard,
                reading,
                strokes,
                click,
                over,
                hides,
                repeats,
                softer,
                decision,
            }
        })
        .collect()
}

/// What is done with each of `moves` (a whole form's, any decks'), given
/// what was heard of each (`verdicts`, one a move): the editor's own
/// decisions, but for what it would take back. Of those, a move at an
/// arrival is never taken back; in each section the ones in the middle of
/// a phrase go first, then the ones that end a phrase, the worst reason
/// first and the earliest move first among equals, and only as many as
/// leave the section `taste.share` of the moves written for it (rounded
/// up). A move of strokes on a deck that cannot show a stroke's attack
/// (`Move::attacks` false: one fitted in grains) is never taken back for
/// not being heard: there the reading says what the deck does to every
/// stroke, not whether the move was made. A move spared is softened where
/// softening mends something of it,
/// and kept as it is where not. The same moves and verdicts give the same
/// decisions.
pub fn settle(moves: &[Move], verdicts: &[Verdict], taste: &Taste) -> Vec<Decision> {
    let share = taste.share.clamp(0.0, 1.0);
    let spared = |v: &Verdict| match v.softer.any() {
        true => Decision::Soften(v.softer),
        false => Decision::Keep,
    };
    // (Strokes that do not land on a deck that cannot show a stroke's
    // attack say nothing of the move.)
    let deaf = |i: usize, why: Why| {
        why == Why::NotHeard && moves.get(i).is_some_and(|m| m.kind.strikes() && !m.attacks)
    };
    let mut out: Vec<Decision> = (verdicts.iter().take(moves.len()))
        .map(|v| match v.decision {
            Decision::TakeBack(_) => spared(v),
            other => other,
        })
        .collect();
    let mut sections: Vec<usize> = moves.iter().map(|m| m.section).collect();
    sections.sort_unstable();
    sections.dedup();
    for s in sections {
        let of = || {
            (moves.iter().enumerate()).filter(move |(_, m)| m.section == s)
        };
        let written = of().count();
        let keep = ((share * written as f64) - 1e-9).ceil().max(0.0) as usize;
        let mut asked: Vec<(u8, Why, usize)> = of()
            .filter_map(|(i, m)| {
                let why = match verdicts.get(i)?.decision {
                    Decision::TakeBack(why) if !deaf(i, why) => why,
                    _ => return None,
                };
                match m.place {
                    Place::Arrival => None,
                    Place::Mid => Some((0, why, i)),
                    Place::PhraseEnd => Some((1, why, i)),
                }
            })
            .collect();
        asked.sort_unstable();
        for (_, why, i) in asked.into_iter().take(written.saturating_sub(keep)) {
            if let Some(d) = out.get_mut(i) {
                *d = Decision::TakeBack(why);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f32 = 44_100.0;
    /// At 150 beats a minute a bar is 70 560 samples and a sixteenth 4410.
    const BPM: f64 = 150.0;
    const BAR: usize = 70_560;

    fn at(bar: f64) -> usize {
        frame(bar, BPM, R)
    }

    /// A drum of a kind added into `x` at sample `from`: a tone of `hz`
    /// that comes in over two milliseconds and dies away over `len`
    /// samples (60 dB), `amp` at its loudest. Nothing in it jumps.
    fn strike(x: &mut [f32], from: usize, len: usize, hz: f32, amp: f32) {
        for (i, v) in x.iter_mut().skip(from).take(len).enumerate() {
            let t = i as f32 / R;
            let rise = 0.5 - 0.5 * (std::f32::consts::PI * (t / 0.002).min(1.0)).cos();
            let fall = (-6.9 * i as f32 / len as f32).exp();
            *v += amp * rise * fall * (std::f32::consts::TAU * hz * t).sin();
        }
    }

    /// `bars` bars of a break of a kind: a drum on every eighth, each
    /// ringing an eighth.
    fn ground(bars: usize) -> Vec<f32> {
        let mut x = vec![0.0f32; bars * BAR];
        for k in 0..8 * bars {
            strike(&mut x, k * BAR / 8, BAR / 8, 400.0, 0.4);
        }
        x
    }

    /// `x` with samples `from..to` silent.
    fn cleared(mut x: Vec<f32>, from: usize, to: usize) -> Vec<f32> {
        for v in x.iter_mut().skip(from).take(to - from) {
            *v = 0.0;
        }
        x
    }

    /// A jump planted in `x` at sample `from`: one sample `size` off its
    /// line, as an edit that joins two waves leaves one.
    fn jump(x: &mut [f32], from: usize, size: f32) {
        x[from] += size;
    }

    fn stereo(x: &[f32]) -> Vec<f32> {
        x.iter().flat_map(|v| [*v, *v]).collect()
    }

    fn scaled(x: &[f32], g: f32) -> Vec<f32> {
        x.iter().map(|v| g * v).collect()
    }

    fn hear(deck: &[f32], rest: Option<&[f32]>, moves: &[Move]) -> Vec<Verdict> {
        hear_in(deck, rest, None, moves)
    }

    fn hear_in(
        deck: &[f32],
        rest: Option<&[f32]>,
        mix: Option<&[f32]>,
        moves: &[Move],
    ) -> Vec<Verdict> {
        let (deck, rest, mix) = (stereo(deck), rest.map(stereo), mix.map(stereo));
        let ears = Ears {
            deck: &deck,
            rest: rest.as_deref(),
            mix: mix.as_deref(),
            bpm: BPM,
            rate: R,
            attack_ms: RECORD_MS,
        };
        judge(&ears, moves, &Taste::PLAIN)
    }

    /// A stutter of four over the quarter of a bar from bar `bar`, written
    /// into `x` in place of what was there.
    fn stutter(x: Vec<f32>, bar: f64) -> Vec<f32> {
        let mut x = cleared(x, at(bar), at(bar + 0.25));
        for k in 0..4 {
            strike(&mut x, at(bar + f64::from(k) / 16.0), BAR / 16, 400.0, 0.4);
        }
        x
    }

    /// What of a verdict must not move with the level of the whole.
    fn marks(v: &Verdict) -> (Option<bool>, Option<Edge>, bool, usize, u8) {
        let decision = match v.decision {
            Decision::Keep => 0,
            Decision::Soften(_) => 1,
            Decision::TakeBack(Why::NotHeard) => 2,
            Decision::TakeBack(Why::Hides) => 3,
            Decision::TakeBack(Why::Repeats) => 4,
        };
        (
            v.heard,
            v.click.map(|c| c.edge),
            v.hides,
            v.repeats,
            decision,
        )
    }

    #[test]
    fn rehearse_a_stutter_in_the_sound_is_heard_and_one_only_claimed_is_not() {
        let there = stutter(ground(4), 1.5);
        let moves = [
            Move::new(Kind::Stutter, 1.5, 1.75).evenly(4),
            // (Claimed on the eighth from bar 2.5, where the break plays on
            // as it was: one drum, ringing.)
            Move::new(Kind::Stutter, 2.5, 2.625).evenly(4),
        ];
        let v = hear(&there, None, &moves);
        assert_eq!(v[0].heard, Some(true), "{:?}", v[0]);
        assert_eq!(v[0].reading, Some(1.0));
        let all = Strokes {
            written: 3,
            read: 3,
            landed: 3,
        };
        assert_eq!(v[0].strokes, Some(all));
        assert_eq!(v[0].decision, Decision::Keep);
        // (Strokes too fast to read are said, not passed over: sixteen in
        // a sixteenth are 6 ms apart at this tempo.)
        let fast = [Move::new(Kind::Roll, 1.5, 1.5625).evenly(16)];
        let f = hear(&there, None, &fast)[0];
        assert_eq!(f.strokes.map(|s| (s.written, s.read)), Some((15, 0)));
        assert_eq!(f.heard, None);
        assert_eq!(v[1].heard, Some(false), "{:?}", v[1]);
        assert_eq!(v[1].reading, Some(0.0));
        assert_eq!(v[1].decision, Decision::TakeBack(Why::NotHeard));
        // (The same stutter a 32nd late against what is claimed: its
        // strokes fall half way between the claimed ones, where the null
        // is read, and none lands.)
        let mut late = vec![0.0f32; BAR / 32];
        late.extend_from_slice(&there);
        assert_eq!(hear(&late, None, &moves)[0].reading, Some(0.0));
        // (Nothing to read, nothing said: a move of strokes with none
        // given, and a kind the sound cannot tell.)
        let unsaid = [
            Move::new(Kind::Stutter, 1.5, 1.75),
            Move::new(Kind::Reverse, 1.5, 1.75),
        ];
        let v = hear(&there, None, &unsaid);
        assert!(
            v.iter()
                .all(|v| v.heard.is_none() && v.decision == Decision::Keep)
        );
    }

    #[test]
    fn rehearse_a_stroke_that_comes_in_slowly_is_heard_by_ears_told_so() {
        // (A deck fitted in grains: each stroke comes in over 20 ms.)
        let mut deck = vec![0.0f32; 4 * BAR];
        for k in 0..4 {
            let from = at(1.5 + f64::from(k) / 16.0);
            let mut one = vec![0.0f32; BAR / 16];
            strike(&mut one, 0, BAR / 16, 400.0, 0.4);
            for (i, v) in one.iter().enumerate() {
                let slow = (i as f32 / (0.020 * R)).min(1.0);
                deck[from + i] += slow * v;
            }
        }
        let moves = [Move::new(Kind::Stutter, 1.5, 1.75).evenly(4)];
        let deck = stereo(&deck);
        let ears = |attack_ms: f32| Ears {
            deck: &deck,
            rest: None,
            mix: None,
            bpm: BPM,
            rate: R,
            attack_ms,
        };
        let slow = judge(&ears(35.0), &moves, &Taste::PLAIN);
        assert_eq!(slow[0].heard, Some(true), "{:?}", slow[0]);
    }

    #[test]
    fn rehearse_a_stop_a_gate_and_a_cut_are_heard_only_where_they_are_made() {
        let plain = ground(4);
        // (A stop: the half bar from 1.5 falling to nothing. A gate: every
        // other 32nd of the quarter from 2.0 shut, a tone held under it so
        // that its open cells sound. A cut: the quarter from 3.0 silent.)
        let mut made = plain.clone();
        let (a, b) = (at(1.5), at(2.0));
        for (i, v) in made.iter_mut().skip(a).take(b - a).enumerate() {
            *v *= (1.0 - i as f32 / (b - a) as f32).powi(4);
        }
        let cell = BAR / 32;
        for (i, v) in made.iter_mut().skip(at(2.0)).take(8 * cell).enumerate() {
            *v = if (i / cell).is_multiple_of(2) {
                0.2 * (std::f32::consts::TAU * 300.0 * i as f32 / R).sin()
            } else {
                0.0
            };
        }
        let made = cleared(made, at(3.0), at(3.25));
        let moves = [
            Move::new(Kind::Stop, 1.5, 2.0),
            Move::new(Kind::Gate, 2.0, 2.25).gated(8, 0x55),
            Move::new(Kind::Cut, 3.0, 3.25),
        ];
        let v = hear(&made, None, &moves);
        let heard: Vec<Option<bool>> = v.iter().map(|v| v.heard).collect();
        assert_eq!(heard, vec![Some(true); 3], "{v:?}");
        let v = hear(&plain, None, &moves);
        let heard: Vec<Option<bool>> = v.iter().map(|v| v.heard).collect();
        assert_eq!(heard, vec![Some(false); 3], "{v:?}");
        // (A stop and a gate that are not there are taken back; a cut that
        // is not one is kept: what sounds in it is not the editor's.)
        assert!(v[0].decision.taken_back() && v[1].decision.taken_back());
        assert_eq!(v[2].decision, Decision::Keep);
        // (A cut the deck keeps and another deck plays through: heard in
        // the deck alone, and not in the mix, which is what a cut is of.)
        let other = ground(4);
        let mix: Vec<f32> = made.iter().zip(&other).map(|(a, b)| a + b).collect();
        let v = hear_in(&made, None, Some(&mix), &moves[2..]);
        assert_eq!(v[0].heard, Some(false), "{:?}", v[0]);
        // (A mix that keeps it too.)
        let v = hear_in(&made, None, Some(&made), &moves[2..]);
        assert_eq!(v[0].heard, Some(true), "{:?}", v[0]);
        // (A cut is its drop, not a level: the same cut with a hiss 50 dB
        // under the break left in it is still one; with the break only
        // 20 dB down in it, it is not.)
        let mut hiss = made.clone();
        let mut half = made;
        for (i, (h, d)) in (hiss.iter_mut().zip(half.iter_mut()))
            .enumerate()
            .skip(at(3.0))
            .take(BAR / 4)
        {
            let tone = (std::f32::consts::TAU * 500.0 * i as f32 / R).sin();
            *h = 0.0006 * tone;
            *d = 0.02 * tone;
        }
        assert_eq!(hear(&hiss, None, &moves[2..])[0].heard, Some(true));
        assert_eq!(hear(&half, None, &moves[2..])[0].heard, Some(false));
    }

    #[test]
    fn rehearse_a_click_at_an_edge_is_that_move_s_and_no_other_s() {
        // (Moves that end while a drum rings, not where one strikes: a
        // stroke is no click.)
        let clean = stutter(stutter(ground(4), 1.5), 2.5);
        let strokes = |from: f64| -> Vec<f64> {
            (0..4).map(|k| from + f64::from(k) / 16.0).collect()
        };
        let moves = [
            Move::new(Kind::Stutter, 1.5, 1.71875).struck(strokes(1.5)),
            Move::new(Kind::Reverse, 1.71875, 1.9375),
            Move::new(Kind::Stutter, 2.5, 2.71875).struck(strokes(2.5)),
        ];
        let v = hear(&clean, None, &moves);
        assert!(v.iter().all(|v| v.click.is_none()), "{v:?}");
        // (At the end of the last: its own, and faded there.)
        let mut ends = clean.clone();
        jump(&mut ends, at(2.71875) + 30, 0.2);
        let v = hear(&ends, None, &moves);
        let edges: Vec<Option<Edge>> = v.iter().map(|v| v.click.map(|c| c.edge)).collect();
        assert_eq!(edges, vec![None, None, Some(Edge::End)], "{v:?}");
        assert_eq!(v[2].click.map(|c| c.at), Some(at(2.71875) + 30));
        let Decision::Soften(s) = v[2].decision else {
            panic!("{:?}", v[2]);
        };
        assert!(s.fade_out_ms > 0.0 && s.fade_in_ms == 0.0 && s.under_db == 0.0);
        // (Where two moves meet, the one that starts there: it made the
        // edit.)
        let mut meets = clean.clone();
        jump(&mut meets, at(1.71875), 0.2);
        let v = hear(&meets, None, &moves);
        let edges: Vec<Option<Edge>> = v.iter().map(|v| v.click.map(|c| c.edge)).collect();
        assert_eq!(edges, vec![None, Some(Edge::Start), None], "{v:?}");
        // (At a move's start, where a drum starts too: a click where it is
        // sharper than the deck's own drums start, and the start itself,
        // as `clean` has it, is none.)
        let mut starts_on = clean.clone();
        jump(&mut starts_on, at(2.5) + 10, 0.2);
        let v = hear(&starts_on, None, &moves);
        let edges: Vec<Option<Edge>> = v.iter().map(|v| v.click.map(|c| c.edge)).collect();
        assert_eq!(edges, vec![None, None, Some(Edge::Start)], "{v:?}");
        assert_eq!(v[2].softer.fade_in_ms, Taste::PLAIN.fade_ms);
        // (With no drums of its own to set a start against, a deck's start
        // is never called a click.)
        let mut lone = vec![0.0f32; 4 * BAR];
        strike(&mut lone, at(2.5), BAR / 8, 400.0, 0.4);
        jump(&mut lone, at(2.5) + 10, 0.2);
        let v = hear(&lone, None, &moves[2..]);
        assert!(v[0].click.is_none(), "{:?}", v[0]);
        // (A click in the middle of a move, far from any edge, is nobody's
        // edge.)
        let mut inside = clean.clone();
        jump(&mut inside, at(1.8), 0.2);
        let v = hear(&inside, None, &moves);
        assert!(v.iter().all(|v| v.click.is_none()), "{v:?}");
        // (Wherever the sound starts, the click is read: on no grid.)
        for late in [1usize, 7, 23, 44, 61, 88] {
            let mut moved = vec![0.0f32; late];
            moved.extend_from_slice(&ends);
            let v = hear(&moved, None, &moves);
            assert_eq!(v[2].click.map(|c| c.at), Some(at(2.71875) + 30 + late));
        }
    }

    #[test]
    fn rehearse_a_move_louder_than_the_kick_under_it_hides_it() {
        // (A kick on the beat at bar 1.5, and the stutter over it made of a
        // low drum: each alone in the lows.)
        let mut kick = vec![0.0f32; 4 * BAR];
        strike(&mut kick, at(1.5), BAR / 4, 60.0, 0.1);
        let mut deck = vec![0.0f32; 4 * BAR];
        for k in 0..4 {
            strike(
                &mut deck,
                at(1.5 + f64::from(k) / 16.0),
                BAR / 16,
                90.0,
                0.8,
            );
        }
        let moves = [Move::new(Kind::Stutter, 1.5, 1.75).evenly(4)];
        let loud = hear(&deck, Some(&kick), &moves);
        assert!(
            loud[0].hides && loud[0].over.is_some_and(|o| o > 6.0),
            "{:?}",
            loud[0]
        );
        assert!(loud[0].softer.under_db > 6.0 || loud[0].decision.taken_back());
        // (The same move 20 dB down sits under the kick.)
        let soft = hear(&scaled(&deck, 0.1), Some(&kick), &moves);
        assert!(!soft[0].hides, "{:?}", soft[0]);
        let (l, s) = (loud[0].over.unwrap(), soft[0].over.unwrap());
        assert!((l - s - 20.0).abs() < 0.5, "{l} {s}");
        assert_eq!(soft[0].decision, Decision::Keep);
        // (With nothing under it, or nothing given to set it against,
        // nothing is hidden.)
        let silence = vec![0.0f32; 4 * BAR];
        let none = hear(&deck, Some(&silence), &moves);
        assert!(none[0].over.is_none() && !none[0].hides);
        assert!(hear(&deck, None, &moves)[0].over.is_none());
        // (A kick only under the move's last sixteenth: the move is ended
        // before it, not played lower.)
        let mut late = vec![0.0f32; 4 * BAR];
        strike(&mut late, at(1.6875), BAR / 16, 60.0, 0.1);
        let v = hear(&deck, Some(&late), &moves);
        assert_eq!(v[0].softer.until, Some(1.6875), "{:?}", v[0]);
        assert_eq!(v[0].softer.under_db, 0.0);
    }

    #[test]
    fn rehearse_the_same_move_running_is_counted_and_the_fourth_goes() {
        let mut deck = ground(8);
        let mut moves = Vec::new();
        for bar in 1..6 {
            let from = f64::from(bar) + 0.5;
            deck = stutter(deck, from);
            moves.push(Move::new(Kind::Stutter, from, from + 0.25).evenly(4));
        }
        // (A move of another kind between two of them does not break the
        // run; one of the same kind elsewhere in the bar does.)
        moves.insert(1, Move::new(Kind::Reverse, 1.75, 2.0));
        let v = hear(&deck, None, &moves);
        let counts: Vec<usize> = v.iter().map(|v| v.repeats).collect();
        assert_eq!(counts, vec![0, 0, 1, 2, 3, 4]);
        let back: Vec<bool> = v.iter().map(|v| v.decision.taken_back()).collect();
        assert_eq!(back, vec![false, false, false, false, true, true], "{v:?}");
        let mut broken = moves.clone();
        broken[3] = Move::new(Kind::Stutter, 3.0, 3.25).evenly(4);
        let v = hear(&stutter(deck, 3.0), None, &broken);
        let counts: Vec<usize> = v.iter().map(|v| v.repeats).collect();
        assert_eq!(counts, vec![0, 0, 1, 0, 0, 1]);
    }

    /// A verdict that asks for its move back for `why`.
    fn back(why: Why) -> Verdict {
        Verdict {
            heard: Some(false),
            reading: None,
            strokes: None,
            click: None,
            over: None,
            hides: false,
            repeats: 0,
            softer: Softer::NONE,
            decision: Decision::TakeBack(why),
        }
    }

    #[test]
    fn rehearse_settling_spares_arrivals_and_keeps_each_section_its_share() {
        let places = [Place::Arrival, Place::Mid, Place::PhraseEnd];
        // (Every move of every section asked back, by every share: the
        // worst a rehearsal can hear.)
        for per in 1..9usize {
            for share in [0.0, 0.3, 0.5, 0.6, 0.75, 1.0] {
                let mut moves = Vec::new();
                for s in 0..3usize {
                    for k in 0..per + s {
                        let from = (8 * s + k) as f64;
                        let place = places[(k + s) % 3];
                        moves.push(Move::new(Kind::Stutter, from, from + 0.25).placed(s, place));
                    }
                }
                let verdicts = vec![back(Why::NotHeard); moves.len()];
                let taste = Taste {
                    share,
                    ..Taste::PLAIN
                };
                let out = settle(&moves, &verdicts, &taste);
                assert_eq!(out.len(), moves.len());
                assert_eq!(out, settle(&moves, &verdicts, &taste));
                for s in 0..3usize {
                    let of = |i: &usize| moves[*i].section == s;
                    let written = (0..moves.len()).filter(of).count();
                    let kept = (0..moves.len())
                        .filter(of)
                        .filter(|i| !out[*i].taken_back())
                        .count();
                    assert!(
                        kept as f64 >= share * written as f64 - 1e-9,
                        "section {s}: {kept} of {written} at {share}"
                    );
                }
                for (m, d) in moves.iter().zip(&out) {
                    assert!(m.place != Place::Arrival || !d.taken_back(), "{m:?}");
                }
                // (With nothing to keep, everything but the arrivals goes.)
                if share == 0.0 {
                    let gone = out.iter().filter(|d| d.taken_back()).count();
                    let arrivals = moves.iter().filter(|m| m.place == Place::Arrival).count();
                    assert_eq!(gone, moves.len() - arrivals);
                }
            }
        }
    }

    #[test]
    fn rehearse_settling_thins_the_middle_of_a_phrase_before_its_end() {
        let moves = [
            Move::new(Kind::Stutter, 3.5, 3.75).placed(0, Place::PhraseEnd),
            Move::new(Kind::Stutter, 5.5, 5.75).placed(0, Place::Mid),
            Move::new(Kind::Roll, 6.5, 6.75).placed(0, Place::Mid),
            Move::new(Kind::Stop, 7.5, 8.0).placed(0, Place::PhraseEnd),
        ];
        // (Two of four may go: the two in the middle, though the phrase
        // ends are asked back for a worse reason.)
        let verdicts = [
            back(Why::NotHeard),
            back(Why::Repeats),
            back(Why::Repeats),
            back(Why::NotHeard),
        ];
        let taste = Taste {
            share: 0.5,
            ..Taste::PLAIN
        };
        let out = settle(&moves, &verdicts, &taste);
        let gone: Vec<bool> = out.iter().map(Decision::taken_back).collect();
        assert_eq!(gone, vec![false, true, true, false]);
        // (One may go: of the two in the middle, the worse; of equals, the
        // earlier.)
        let taste = Taste {
            share: 0.75,
            ..Taste::PLAIN
        };
        let mut worse = verdicts;
        worse[2] = back(Why::Hides);
        let gone: Vec<bool> = (settle(&moves, &worse, &taste).iter())
            .map(Decision::taken_back)
            .collect();
        assert_eq!(gone, vec![false, false, true, false]);
        let gone: Vec<bool> = (settle(&moves, &verdicts, &taste).iter())
            .map(Decision::taken_back)
            .collect();
        assert_eq!(gone, vec![false, true, false, false]);
        // (A move spared is softened where something of it can be, and
        // what was never asked back is left as it was decided.)
        let mut soft = verdicts;
        soft[0].softer.fade_in_ms = 3.0;
        soft[1].decision = Decision::Keep;
        let out = settle(&moves, &soft, &taste);
        assert_eq!(out[0], Decision::Soften(soft[0].softer));
        assert_eq!(out[1], Decision::Keep);
        assert_eq!(out[3], Decision::Keep);
    }

    #[test]
    fn rehearse_settling_asks_no_stroke_back_from_a_deck_that_cannot_show_one() {
        let taste = Taste {
            share: 0.0,
            ..Taste::PLAIN
        };
        let on = |kind: Kind, from: f64| Move::new(kind, from, from + 0.25).in_grains();
        let moves = [
            on(Kind::Stutter, 1.5),
            on(Kind::Roll, 2.5),
            on(Kind::Threes, 3.5),
            // (A stop is no stroke: grains show it.)
            on(Kind::Stop, 4.5),
            on(Kind::Stutter, 5.5),
            Move::new(Kind::Stutter, 6.5, 6.75),
        ];
        let mut verdicts = [back(Why::NotHeard); 6];
        // (Unheard is forgiven it; once too often is not.)
        verdicts[4] = back(Why::Repeats);
        let gone: Vec<bool> = (settle(&moves, &verdicts, &taste).iter())
            .map(Decision::taken_back)
            .collect();
        assert_eq!(gone, vec![false, false, false, true, true, true]);
        // (The same moves on a record all go.)
        let record: Vec<Move> = (moves.iter().cloned())
            .map(|m| Move { attacks: true, ..m })
            .collect();
        assert!(
            (settle(&record, &verdicts, &taste).iter()).all(Decision::taken_back)
        );
    }

    #[test]
    fn rehearse_no_verdict_depends_on_how_loud_the_whole_is() {
        // (Everything at once: a stutter that is there, one only claimed, a
        // click at an edge, a low move over a kick, and a cut.)
        let mut deck = stutter(ground(8), 1.5);
        jump(&mut deck, at(1.71875) + 30, 0.2);
        deck = cleared(deck, at(4.5), at(4.75));
        for k in 0..4 {
            strike(
                &mut deck,
                at(4.5 + f64::from(k) / 16.0),
                BAR / 16,
                90.0,
                0.8,
            );
        }
        deck = cleared(deck, at(6.0), at(6.25));
        let mut kick = vec![0.0f32; 8 * BAR];
        for bar in 0..8 {
            if bar != 6 {
                strike(&mut kick, at(f64::from(bar) + 0.5), BAR / 4, 60.0, 0.2);
            }
        }
        let moves = [
            Move::new(Kind::Stutter, 1.5, 1.71875)
                .struck((0..4).map(|k| 1.5 + f64::from(k) / 16.0).collect()),
            Move::new(Kind::Stutter, 2.5, 2.625).evenly(4),
            Move::new(Kind::Stutter, 4.5, 4.75).evenly(4),
            Move::new(Kind::Cut, 6.0, 6.25),
        ];
        let whole = hear(&deck, Some(&kick), &moves);
        for gain in [0.1, 0.01, 3.0] {
            let quiet = hear(&scaled(&deck, gain), Some(&scaled(&kick, gain)), &moves);
            let (a, b): (Vec<_>, Vec<_>) = (
                whole.iter().map(marks).collect(),
                quiet.iter().map(marks).collect(),
            );
            assert_eq!(a, b, "at {gain}");
        }
        // (And they are verdicts worth keeping alike: each kind of thing
        // was heard.)
        assert_eq!(whole[0].heard, Some(true), "{:?}", whole[0]);
        assert_eq!(whole[0].click.map(|c| c.edge), Some(Edge::End));
        assert_eq!(whole[1].heard, Some(false));
        assert!(whole[2].hides);
        assert_eq!(whole[3].heard, Some(true), "{:?}", whole[3]);
        // (The same sound twice is judged the same.)
        assert_eq!(whole, hear(&deck, Some(&kick), &moves));
    }

    #[test]
    fn rehearse_a_move_s_place_is_read_from_its_section() {
        let section = (8.0, 24.0);
        assert_eq!(place(8.5, 8.75, section), Place::Arrival);
        assert_eq!(place(23.5, 24.0, section), Place::Arrival);
        assert_eq!(place(11.5, 11.75, section), Place::PhraseEnd);
        assert_eq!(place(15.0, 15.5, section), Place::PhraseEnd);
        assert_eq!(place(9.0, 9.25, section), Place::Mid);
        assert_eq!(place(23.0, 23.5, section), Place::PhraseEnd);
        assert_eq!(Kind::of(Gesture::Roll { strokes: 4 }).name(), "roll");
        assert!(Kind::Loop.strikes() && Kind::Cut.told() && !Kind::Swap.told());
    }
}
