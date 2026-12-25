//! What a deck is asked to do: a play of a stretch of its reel (a [`Cut`],
//! placed in the song as a note), or the recording. Every shape a play
//! moves in over time (its speed, its strokes, its gate, its grains) is a
//! closed form of the play's age, so a play entered late (a seek, a swap, a
//! loop turn landing inside it) is that play at its age.
//!
//! Every part of a cut is made by a constructor that refuses what cannot
//! play, by name ([`TapeError`]): no value of these types is out of range.

use crate::tape::TapeError;
use crate::tape::reel::Span;

/// The most breakpoints a speed bend or a glide has.
pub const MOST_BENDS: usize = 8;
/// The fastest a speed bend goes, either way (times the play's speed).
pub const MOST_BEND: f32 = 8.0;
/// The most strokes one play is struck (a drill of 64 is a buzz).
pub const MOST_STROKES: u16 = 64;
/// The most grains of a cloud sounding at once (its size times its density),
/// and of an aligned one (each new grain searched for its place).
pub const MOST_GRAINS: f32 = 48.0;
pub const MOST_ALIGNED: f32 = 4.0;
/// The longest attack or release a play's edges take (s).
pub const MOST_EDGE: f32 = 0.05;
/// The furthest a play is pitched, and a stroke falls (semitones).
pub const MOST_PITCH: f32 = 48.0;
pub const MOST_FALL: f32 = 12.0;
/// The fastest a head reads its reel (reel frames a frame of the song, its
/// rate's ratio included): as fast as the reader's anti-aliasing follows
/// ([`dsp::read::MOST_SPEED`]). A play that could go faster is refused.
pub const MOST_SPEED: f64 = dsp::read::MOST_SPEED;
/// The farthest an aligned grain moves to meet the one before (s).
pub const ALIGN: f32 = 0.012;

/// Which way a play reads its stretch: from its start on, or from its end
/// back (a reversed play of a stretch is that stretch backwards, its last
/// frame first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dir {
    #[default]
    Forward,
    Reverse,
}

/// Breakpoints over a gesture: (place in it, 0..=1 ascending; a value),
/// at most [`MOST_BENDS`], held before the first and after the last.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Points {
    points: [(f32, f32); MOST_BENDS],
    n: usize,
}

impl Points {
    fn new(points: &[(f32, f32)], lo: f32, hi: f32) -> Option<Points> {
        let ok = !points.is_empty()
            && points.len() <= MOST_BENDS
            && points
                .iter()
                .all(|(x, m)| (0.0..=1.0).contains(x) && m.is_finite() && (lo..=hi).contains(m))
            && points.windows(2).all(|w| match *w {
                [(a, _), (b, _)] => a <= b,
                _ => true,
            });
        if !ok {
            return None;
        }
        let mut p = Points {
            points: [(0.0, 0.0); MOST_BENDS],
            n: points.len(),
        };
        for (slot, q) in p.points.iter_mut().zip(points) {
            *slot = *q;
        }
        Some(p)
    }

    fn all(&self) -> &[(f32, f32)] {
        self.points.get(..self.n).unwrap_or(&[])
    }

    /// The value at `x`, linear between the points.
    fn at(&self, x: f64) -> f64 {
        let p = self.all();
        let (Some(first), Some(last)) = (p.first(), p.last()) else {
            return 0.0;
        };
        if x <= f64::from(first.0) {
            return f64::from(first.1);
        }
        for w in p.windows(2) {
            if let [(a, ma), (b, mb)] = *w
                && x <= f64::from(b)
            {
                let (a, b) = (f64::from(a), f64::from(b));
                let t = if b > a { (x - a) / (b - a) } else { 1.0 };
                return f64::from(ma) + (f64::from(mb) - f64::from(ma)) * t;
            }
        }
        f64::from(last.1)
    }

    /// `∫₀ˣ f(v(u)) du` for `f` with a closed form over a line: `seg(a, x,
    /// va, slope)` is the integral from `a` to `x` of `f` along `va + slope
    /// (u - a)`.
    fn integral(&self, x: f64, seg: impl Fn(f64, f64, f64, f64) -> f64) -> f64 {
        let p = self.all();
        let (Some(first), Some(last)) = (p.first(), p.last()) else {
            return 0.0;
        };
        let x0 = f64::from(first.0);
        let mut sum = seg(0.0, x.min(x0), f64::from(first.1), 0.0);
        if x <= x0 {
            return sum;
        }
        for w in p.windows(2) {
            if let [(a, ma), (b, mb)] = *w {
                let (a, b) = (f64::from(a), f64::from(b));
                if x <= a {
                    break;
                }
                let slope = if b > a {
                    (f64::from(mb) - f64::from(ma)) / (b - a)
                } else {
                    0.0
                };
                sum += seg(a, x.min(b), f64::from(ma), slope);
            }
        }
        let xl = f64::from(last.0);
        if x > xl {
            sum += seg(xl, x, f64::from(last.1), 0.0);
        }
        sum
    }

    fn most(&self, f: impl Fn(f32) -> f32) -> f32 {
        self.all().iter().map(|p| f(p.1)).fold(0.0, f32::max)
    }
}

/// A speed bend: the factor on the play's speed through breakpoints,
/// linear in the factor (a scratch: below zero the head turns back).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bends(Points);

impl Bends {
    /// The bend through `points` (place in the gesture 0..=1, factor within
    /// [`MOST_BEND`] either way), or refused.
    pub fn new(points: &[(f32, f32)]) -> Result<Bends, TapeError> {
        Points::new(points, -MOST_BEND, MOST_BEND)
            .map(Bends)
            .ok_or(TapeError::BadSpeed)
    }

    pub fn points(&self) -> &[(f32, f32)] {
        self.0.all()
    }
}

/// A pitch trajectory in semitones through breakpoints, linear in
/// semitones (so its speed is exponential, and its travel the exact
/// integral of that): a written dive, a rise into a drop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glide(Points);

impl Glide {
    /// The glide through `points` (place in the gesture 0..=1, semitones
    /// within [`MOST_PITCH`] either way), or refused.
    pub fn new(points: &[(f32, f32)]) -> Result<Glide, TapeError> {
        Points::new(points, -MOST_PITCH, MOST_PITCH)
            .map(Glide)
            .ok_or(TapeError::BadSpeed)
    }

    pub fn points(&self) -> &[(f32, f32)] {
        self.0.all()
    }
}

/// A tape stop's curve: the factor falls from 1 to 0 over the gesture as
/// `(1 - x)^power`, the sound falling with it to silence at its end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brake {
    power: f32,
}

impl Brake {
    /// A brake of `power` (0.25 to 8: a slow fall, a sudden one), or refused.
    pub fn new(power: f32) -> Result<Brake, TapeError> {
        if (0.25..=8.0).contains(&power) {
            Ok(Brake { power })
        } else {
            Err(TapeError::BadSpeed)
        }
    }

    pub fn power(&self) -> f32 {
        self.power
    }
}

/// How a play's speed moves over its gesture (the note's written length),
/// as a factor on the play's own speed. Its integral is a closed form, so
/// where the head is at any age is known without walking there.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Speed {
    /// The play's speed throughout.
    #[default]
    Steady,
    /// A factor through breakpoints ([`Bends`]).
    Bend(Bends),
    /// A pitch in semitones through breakpoints ([`Glide`]).
    Glide(Glide),
    /// A tape stop ([`Brake`]): it writes the speed and the envelope both
    /// (a head stopped on a sample would hold it, a step of DC).
    Brake(Brake),
}

impl Speed {
    /// The factor at `x` (fraction of the gesture; past 1 the end's).
    pub(crate) fn at(&self, x: f64) -> f64 {
        match self {
            Speed::Steady => 1.0,
            Speed::Bend(b) => b.0.at(x),
            Speed::Glide(g) => (g.0.at(x) / 12.0).exp2(),
            Speed::Brake(b) => (1.0 - x.clamp(0.0, 1.0)).powf(f64::from(b.power)),
        }
    }

    /// The factor's integral from 0 to `x` (in gestures): how far the head
    /// has gone.
    pub fn integral(&self, x: f64) -> f64 {
        match self {
            Speed::Steady => x,
            Speed::Bend(b) => b.0.integral(x, |a, z, m, k| {
                let mz = m + k * (z - a);
                0.5 * (m + mz) * (z - a)
            }),
            Speed::Glide(g) => g.0.integral(x, |a, z, s, k| {
                let ln2 = std::f64::consts::LN_2 / 12.0;
                if k.abs() < 1e-12 {
                    (s / 12.0).exp2() * (z - a)
                } else {
                    let end = s + k * (z - a);
                    ((end / 12.0).exp2() - (s / 12.0).exp2()) / (k * ln2)
                }
            }),
            Speed::Brake(b) => {
                let p = f64::from(b.power) + 1.0;
                (1.0 - (1.0 - x.clamp(0.0, 1.0)).powf(p)) / p
            }
        }
    }

    /// The largest factor it reaches (for the bound on how fast a head reads).
    pub(crate) fn most(&self) -> f64 {
        match self {
            Speed::Steady | Speed::Brake(_) => 1.0,
            Speed::Bend(b) => f64::from(b.0.most(f32::abs)),
            Speed::Glide(g) => (f64::from(g.0.most(|s| s)) / 12.0).exp2(),
        }
    }
}

/// How many times a play strikes its stretch over its gesture, each stroke
/// from the stretch's start again: `n` strokes (1 to [`MOST_STROKES`]), each
/// `ratio` (0.3 to 1) as long as the one before: evenly at 1 (a stutter, a
/// roll), faster and faster under it (a drill). Stroke `k` starts on the
/// frame its closed form rounds to; a schedule whose strokes would share a
/// frame is refused when written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strokes {
    n: u16,
    ratio: f32,
}

impl Default for Strokes {
    fn default() -> Strokes {
        Strokes::ONCE
    }
}

impl Strokes {
    pub const ONCE: Strokes = Strokes { n: 1, ratio: 1.0 };

    /// `n` strokes evenly, or refused.
    pub fn even(n: u16) -> Result<Strokes, TapeError> {
        Strokes::drill(n, 1.0)
    }

    /// `n` strokes each `ratio` as long as the one before, or refused.
    pub fn drill(n: u16, ratio: f32) -> Result<Strokes, TapeError> {
        if (1..=MOST_STROKES).contains(&n) && (0.3..=1.0).contains(&ratio) {
            Ok(Strokes { n, ratio })
        } else {
            Err(TapeError::BadStrokes)
        }
    }

    pub fn count(&self) -> u16 {
        self.n
    }

    pub fn ratio(&self) -> f32 {
        self.ratio
    }

    /// The frame of a gesture of `gesture` frames stroke `k` starts on.
    pub fn start(&self, k: u16, gesture: u64) -> u64 {
        let g = gesture as f64;
        let x = if self.ratio < 1.0 {
            let r = f64::from(self.ratio);
            (1.0 - r.powi(i32::from(k))) / (1.0 - r.powi(i32::from(self.n)))
        } else {
            f64::from(k) / f64::from(self.n)
        };
        (g * x).round() as u64
    }

    /// Whether every stroke of a gesture of `gesture` frames starts on a
    /// frame of its own, inside the gesture (not on its end, its `Off`).
    pub(crate) fn distinct(&self, gesture: u64) -> bool {
        (1..self.n).all(|k| self.start(k, gesture) > self.start(k - 1, gesture))
            && self.start(self.n - 1, gesture) < gesture
    }
}

/// A rhythm cut into a play: its gesture in `cells` equal cells (1 to 32),
/// open where `mask` has the cell's bit (the first cell the lowest), or
/// open throughout. Each change ramps over a millisecond, or half its
/// cell where a cell is shorter (so every ramp ends inside its cell).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gate {
    cells: u8,
    mask: u32,
}

impl Gate {
    pub const OPEN: Gate = Gate { cells: 0, mask: 0 };

    /// `cells` cells open where `mask` says, or refused.
    pub fn cells(cells: u8, mask: u32) -> Result<Gate, TapeError> {
        if (1..=32).contains(&cells) {
            Ok(Gate { cells, mask })
        } else {
            Err(TapeError::BadGate)
        }
    }

    pub fn count(&self) -> u8 {
        self.cells
    }

    pub fn mask(&self) -> u32 {
        self.mask
    }

    /// Whether cell `c` is open.
    fn open(&self, c: u64) -> f64 {
        if self.cells == 0 {
            return 1.0;
        }
        f64::from(u8::from(self.mask >> c.min(31) & 1 == 1))
    }

    /// How open it is `g` frames into a gesture of `gesture` frames, its
    /// changes ramped over `edge` frames at most.
    pub(crate) fn at(&self, g: u64, gesture: u64, edge: f64) -> f64 {
        if self.cells == 0 {
            return 1.0;
        }
        let n = u64::from(self.cells);
        let cell = (g.saturating_mul(n) / gesture.max(1)).min(n - 1);
        let now = self.open(cell);
        if cell == 0 {
            return now;
        }
        let len = gesture as f64 / n as f64;
        let begins = (len * cell as f64).ceil();
        let ramp = edge.min(0.5 * len).max(1.0);
        let before = self.open(cell - 1);
        let t = ((g as f64 - begins + 1.0) / ramp).clamp(0.0, 1.0);
        before + (now - before) * t
    }

    /// Whether every cell is shut.
    pub(crate) fn shut(&self) -> bool {
        self.cells > 0 && (0..u64::from(self.cells)).all(|c| self.open(c) == 0.0)
    }
}

/// How each stroke of a play comes in and goes out (s, each 0 to
/// [`MOST_EDGE`], on a raised cosine): click-free by default. A play cut by
/// another of its choke group falls as that one's attack rises.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edges {
    attack: f32,
    release: f32,
}

impl Edges {
    /// A millisecond in, three out: a stroke keeps its crack and never clicks.
    pub const SOFT: Edges = Edges {
        attack: 0.001,
        release: 0.003,
    };
    /// None: the stretch as it is, edges and all (a cut on a zero crossing,
    /// or a law that compares frames).
    pub const HARD: Edges = Edges {
        attack: 0.0,
        release: 0.0,
    };

    /// An attack and a release (s), or refused.
    pub fn new(attack: f32, release: f32) -> Result<Edges, TapeError> {
        let ok = |s: f32| (0.0..=MOST_EDGE).contains(&s);
        if ok(attack) && ok(release) {
            Ok(Edges { attack, release })
        } else {
            Err(TapeError::BadEdges)
        }
    }

    pub fn attack(&self) -> f32 {
        self.attack
    }

    pub fn release(&self) -> f32 {
        self.release
    }
}

impl Default for Edges {
    fn default() -> Edges {
        Edges::SOFT
    }
}

/// A grain cloud: grains of `size` seconds (5 to 500 ms) started `density`
/// times a second (1 to 400; at most [`MOST_GRAINS`] at once) from where
/// the head is, each moved up to `spray` seconds (0 to 250 ms) either way,
/// read at `pitch` semitones from the material's own, under a Hann window.
/// Aligned (at most [`MOST_ALIGNED`] at once), each new grain moves up to
/// [`ALIGN`] to where it best continues the grain before it, so a tonal
/// stretch stays in tune and level. A cloud is as loud as its material: an
/// aligned one adds its grains as one wave (by their overlap), any other as
/// many (by the root of it).
///
/// A cloud comes in under its grains' windows: a stroke reaches its level
/// only when its first grains overlap, and what was struck at the
/// stroke's head is windowed away. A cloud made [`Cloud::struck`] keeps
/// it: the first grain of each stroke is open from its start and gives
/// way to the grains after it as they come in, so the stroke is at its
/// level from its first frame and its own attack is its edge. That grain
/// is not sprayed: it reads from where the stroke's head is. And a struck
/// cloud's grains stay inside the stretch the play reads, as its head
/// does: a grain reads on for its whole length from where it started, and
/// one started near the stretch's end would sound the next stroke on the
/// reel; each falls before that end and is silent past it. (Struck, a
/// stroke of a cloud is the slice it was given, from its head to its
/// end: one thing to ask for, so one option.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cloud {
    size: f32,
    density: f32,
    spray: f32,
    pitch: f32,
    align: bool,
    open: bool,
}

impl Cloud {
    /// Two grains of 60 ms overlapping by half, aligned: a stretch that
    /// keeps its pitch.
    pub const STRETCH: Cloud = Cloud {
        size: 0.06,
        density: 2.0 / 0.06,
        spray: 0.0,
        pitch: 0.0,
        align: true,
        open: false,
    };
    /// A smear: long grains, many, sprayed: a pad made of what was played.
    pub const SMEAR: Cloud = Cloud {
        size: 0.18,
        density: 60.0,
        spray: 0.05,
        pitch: 0.0,
        align: false,
        open: false,
    };

    /// A cloud, or refused.
    pub fn new(
        size: f32,
        density: f32,
        spray: f32,
        pitch: f32,
        align: bool,
    ) -> Result<Cloud, TapeError> {
        let c = Cloud {
            size,
            density,
            spray,
            pitch,
            align,
            open: false,
        };
        let most = if align { MOST_ALIGNED } else { MOST_GRAINS };
        let ok = (0.005..=0.5).contains(&size)
            && (1.0..=400.0).contains(&density)
            && (0.0..=0.25).contains(&spray)
            && pitch.is_finite()
            && pitch.abs() <= MOST_PITCH
            && size * density <= most;
        if ok { Ok(c) } else { Err(TapeError::BadCloud) }
    }

    /// The same cloud read `pitch` semitones from the material.
    pub fn pitched(self, pitch: f32) -> Result<Cloud, TapeError> {
        let open = self.open;
        Cloud::new(self.size, self.density, self.spray, pitch, self.align)
            .map(|c| Cloud { open, ..c })
    }

    /// The same cloud with the first grain of each stroke open from its
    /// start: what is struck at a stroke's head is heard at once.
    pub fn struck(self) -> Cloud {
        Cloud { open: true, ..self }
    }

    /// Whether the first grain of each stroke is open from its start.
    pub fn opens(&self) -> bool {
        self.open
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    pub fn density(&self) -> f32 {
        self.density
    }

    pub fn spray(&self) -> f32 {
        self.spray
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    pub fn aligned(&self) -> bool {
        self.align
    }

    /// Grains sounding at once.
    pub(crate) fn overlap(&self) -> f64 {
        f64::from(self.size) * f64::from(self.density)
    }

    /// What its grains' sum is scaled by to sound as loud as its material:
    /// an aligned cloud's, or an unsprayed one's (its grains may read one
    /// wave), by their overlap; a sprayed one's by the root of it (grains of
    /// unrelated phase), but never so much that grains that happen to agree
    /// pass twice the material's level.
    pub(crate) fn norm(&self) -> f64 {
        let o = self.overlap();
        let coherent = 1.0 / (o / 2.0).max(1.0);
        if self.align || self.spray == 0.0 {
            coherent
        } else {
            // (A Hann window's mean square is 3/8.)
            (1.0 / (o * 0.375).max(1.0).sqrt()).min(2.0 * coherent)
        }
    }
}

/// How the head turns the tape into sound: as a tape does (the pitch goes
/// with the speed), or in grains (the head crosses the tape at its speed,
/// the grains are read at their own pitch).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Motion {
    #[default]
    Tape,
    Grains(Cloud),
}

/// How the head reads between frames: the windowed sinc whose cut-off
/// follows the speed (the default: nothing folds back when the tape runs
/// fast), or the one cubic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reader {
    #[default]
    Sinc,
    Cubic,
}

/// Which plays a play hands over from: those of its group (one at a time:
/// a sampler's choke; every play of a group shares one gain, the newest
/// taking it as its attack rises), or none (it layers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choke {
    Group(u8),
    Layer,
}

impl Default for Choke {
    fn default() -> Choke {
        Choke::Group(0)
    }
}

/// One play of a stretch of a reel, as a value: what it reads and how. It is
/// placed in the song by [`crate::tape::Material::write`], which works out its
/// speed from the reel's tempo and the song's. Read with its accessors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    pub(crate) span: Span,
    pub(crate) dir: Dir,
    pub(crate) speed: Speed,
    pub(crate) motion: Motion,
    /// Semitones on the whole play, and more on each stroke after the first.
    pub(crate) pitch: f32,
    pub(crate) fall: f32,
    pub(crate) strokes: Strokes,
    pub(crate) gate: Gate,
    pub(crate) edges: Edges,
    pub(crate) reader: Reader,
    pub(crate) choke: Choke,
    /// Silent: it takes its group's gain and plays nothing (a cut to silence).
    pub(crate) mute: bool,
    /// The part of its gesture it is, from and to (0..1 of it): backwards (a
    /// tape run up from its stop) where `to` comes first.
    pub(crate) part: (f32, f32),
}

/// A brake whole.
pub(crate) const WHOLE: (f32, f32) = (0.0, 1.0);

impl Cut {
    pub(crate) fn of(span: Span) -> Cut {
        Cut {
            span,
            dir: Dir::Forward,
            speed: Speed::Steady,
            motion: Motion::Tape,
            pitch: 0.0,
            fall: 0.0,
            strokes: Strokes::ONCE,
            gate: Gate::OPEN,
            edges: Edges::SOFT,
            reader: Reader::Sinc,
            choke: Choke::Group(0),
            mute: false,
            part: WHOLE,
        }
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn dir(&self) -> Dir {
        self.dir
    }

    pub fn speed(&self) -> Speed {
        self.speed
    }

    pub fn motion(&self) -> Motion {
        self.motion
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    pub fn fall(&self) -> f32 {
        self.fall
    }

    pub fn strokes(&self) -> Strokes {
        self.strokes
    }

    pub fn gate(&self) -> Gate {
        self.gate
    }

    pub fn edges(&self) -> Edges {
        self.edges
    }

    pub fn reader(&self) -> Reader {
        self.reader
    }

    pub fn choke(&self) -> Choke {
        self.choke
    }

    pub fn mute(&self) -> bool {
        self.mute
    }

    pub fn part(&self) -> (f32, f32) {
        self.part
    }

    /// The most semitones any of its strokes is pitched (its own pitch and
    /// its fall, not a port's).
    pub(crate) fn highest(&self) -> f32 {
        let last = self.fall * f32::from(self.strokes.count() - 1);
        self.pitch + last.max(0.0)
    }

    /// Its numbers in range, its pitches inside [`MOST_PITCH`] on every
    /// stroke: what `build` asks of a play (the types refuse the rest).
    pub(crate) fn legal(&self) -> bool {
        let last = self.pitch + self.fall * f32::from(self.strokes.count() - 1);
        self.pitch.is_finite()
            && self.pitch.abs() <= MOST_PITCH
            && self.fall.is_finite()
            && self.fall.abs() <= MOST_FALL
            && last.abs() <= MOST_PITCH
    }
}

/// What a deck's note is: the recording (on a recording deck), or a play.
/// Made only by this crate's writing ([`crate::tape::Material`]), which knows the
/// song's beats and the reel's, so a note cannot name a stretch it was not
/// checked against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Take(pub(crate) Is);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Is {
    /// The deck's input written into its reel from the note's start, a frame
    /// a frame, until its `Off`.
    Record,
    Play(Play),
}

/// A cut as its deck plays it: `base` reel frames a song frame as recorded
/// (the reel's rate over the song's), `fit` the song's tempo over the
/// material's where it is placed, and the seed of its grains (of the deck
/// and the play's place: the same song built twice is the same).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Play {
    pub(crate) cut: Cut,
    pub(crate) base: f64,
    pub(crate) fit: f64,
    pub(crate) seed: u64,
}

impl Play {
    /// The fastest its head reads its reel (reel frames a song frame), its
    /// own pitch and fall in (not a port's: the deck holds those inside
    /// [`MOST_SPEED`] at the strike).
    pub(crate) fn fastest(&self) -> f64 {
        let semis = f64::from(self.cut.highest());
        let travel = self.base * self.fit * self.cut.speed.most();
        let tape = travel * (semis / 12.0).exp2();
        match self.cut.motion {
            Motion::Tape => tape,
            Motion::Grains(c) => {
                let read = self.base * ((semis + f64::from(c.pitch)) / 12.0).exp2();
                travel.max(read)
            }
        }
    }

    pub(crate) fn legal(&self) -> bool {
        self.cut.legal()
            && self.base.is_finite()
            && self.base > 0.0
            && self.fit.is_finite()
            && self.fit > 0.0
            && self.fastest() <= MOST_SPEED
    }
}
