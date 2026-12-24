//! Where a play is at any age: its strokes, its head and its speed, each a
//! closed form of the age. The one home of a play's geometry: the deck
//! sounds it, the library reads it to say what a play sounds
//! ([`crate::tape::Heard`]).

use crate::tape::take::{Cut, Dir, MOST_SPEED, MOST_STROKES, Motion, Play, WHOLE};

/// A play laid on its gesture: when each stroke starts, and the pitch a
/// port added at its strike.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Path {
    pub(crate) play: Play,
    /// Its gesture: the note's written length (frames).
    pub(crate) gesture: u64,
    /// The frame each stroke starts on.
    starts: [u64; MOST_STROKES as usize],
    /// Semitones added at the strike (held so the head reads no faster
    /// than [`MOST_SPEED`]).
    pitch: f32,
}

impl Path {
    /// `play` over a gesture of `gesture` frames, `port` semitones added
    /// at its strike.
    pub(crate) fn new(play: Play, gesture: u64, port: f32) -> Path {
        let strokes = play.cut.strokes;
        let mut starts = [0u64; MOST_STROKES as usize];
        for (k, t) in starts
            .iter_mut()
            .enumerate()
            .take(usize::from(strokes.count()))
        {
            *t = strokes.start(k as u16, gesture);
        }
        let room = 12.0 * (MOST_SPEED / play.fastest().max(1e-12)).log2();
        let port = if port.is_finite() { port } else { 0.0 };
        Path {
            play,
            gesture: gesture.max(1),
            starts,
            pitch: port.min(room as f32),
        }
    }

    pub(crate) fn cut(&self) -> &Cut {
        &self.play.cut
    }

    /// The stroke sounding at age `g`, and the frame it started on.
    pub(crate) fn stroke(&self, g: u64) -> (u16, u64) {
        let n = usize::from(self.cut().strokes.count());
        let all = self.starts.get(..n).unwrap_or(&[]);
        let k = all.partition_point(|&t| t <= g).saturating_sub(1);
        (k as u16, all.get(k).copied().unwrap_or(0))
    }

    /// The frame stroke `k + 1` starts on, where there is one.
    pub(crate) fn next(&self, k: u16) -> Option<u64> {
        (k + 1 < self.cut().strokes.count())
            .then(|| self.starts.get(usize::from(k + 1)).copied())
            .flatten()
    }

    /// Semitones stroke `k` is read at (its pitch, its fall, the port's).
    pub(crate) fn semis(&self, k: u16) -> f64 {
        let c = self.cut();
        f64::from(c.pitch + self.pitch + c.fall * f32::from(k))
    }

    /// Where in its gesture age `g` is (0..1 over it; the part of a brake it
    /// is, over that).
    pub(crate) fn x(&self, g: f64) -> f64 {
        let x = g / self.gesture as f64;
        if self.cut().part == WHOLE {
            return x;
        }
        let (a, b) = self.part();
        a + (b - a) * x
    }

    fn part(&self) -> (f64, f64) {
        let (a, b) = self.cut().part;
        (f64::from(a), f64::from(b))
    }

    /// Whether it is a tape run up from its stop.
    pub(crate) fn starts_up(&self) -> bool {
        self.cut().part.1 < self.cut().part.0
    }

    /// Song frames of travel at factor 1 from age `from` to age `to`.
    fn travel(&self, from: f64, to: f64) -> f64 {
        match self.cut().speed {
            // (Exactly the frames: a straight play lands on whole frames.)
            crate::tape::take::Speed::Steady => to - from,
            // (A part of a brake is where the whole of it would be.)
            s if self.cut().part != WHOLE => {
                let (a, b) = self.part();
                let whole = self.gesture as f64 / (b - a).abs();
                whole * (s.integral(self.x(to)) - s.integral(0.0))
            }
            s => {
                let g = self.gesture as f64;
                g * (s.integral(to / g) - s.integral(from / g))
            }
        }
    }

    /// Where the play starts reading.
    pub(crate) fn start(&self) -> f64 {
        let span = self.cut().span;
        match self.cut().dir {
            Dir::Forward => span.from().0 as f64,
            Dir::Reverse => span.to().0 as f64 - 1.0,
        }
    }

    pub(crate) fn sign(&self) -> f64 {
        match self.cut().dir {
            Dir::Forward => 1.0,
            Dir::Reverse => -1.0,
        }
    }

    /// Reel frames a song frame the head crosses on stroke `k` at factor
    /// 1: under `Tape`, its pitch too; in grains, the crossing alone.
    pub(crate) fn rate(&self, k: u16) -> f64 {
        let cross = self.play.base * self.play.fit;
        match self.cut().motion {
            Motion::Tape => cross * (self.semis(k) / 12.0).exp2(),
            Motion::Grains(_) => cross,
        }
    }

    /// Where the head is at age `g` (whole frames from the note's start,
    /// or a grain's fractional start), before a scrub.
    pub(crate) fn head(&self, g: f64) -> f64 {
        let (k, tk) = self.stroke(g.max(0.0).floor() as u64);
        self.start() + self.sign() * self.rate(k) * self.travel(tk as f64, g)
    }

    /// How fast the head moves at age `g` (reel frames a song frame, signed
    /// by its direction).
    pub(crate) fn speed(&self, g: u64) -> f64 {
        let (k, _) = self.stroke(g);
        let on = if self.starts_up() { -1.0 } else { 1.0 };
        on * self.sign() * self.rate(k) * self.cut().speed.at(self.x(g as f64))
    }

    /// Reel frames a song frame a grain of stroke `k` reads, `port` more
    /// semitones read live.
    pub(crate) fn grain_rate(&self, k: u16, port: f32) -> f64 {
        let cloud = match self.cut().motion {
            Motion::Grains(c) => f64::from(c.pitch()),
            Motion::Tape => 0.0,
        };
        let most = 12.0 * (MOST_SPEED / self.play.base.max(1e-12)).log2();
        let semis = (self.semis(k) + cloud + f64::from(port)).min(most);
        self.play.base * (semis / 12.0).exp2()
    }
}
