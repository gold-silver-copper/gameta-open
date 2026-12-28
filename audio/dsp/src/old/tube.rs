//! A tube of air and what sounds it: the one there is, under the woodwinds
//! ([`crate::wind`]) and the organ's pipes ([`crate::organ`]); of the brass
//! ([`crate::old::brass`]) so far only what the models take as given.
//!
//! A tube is one line: a wave sent down it, turned at its far end where it
//! lies, and read as it comes back. What differs from one instrument to
//! another is set ([`Cut`]): how long it is, what its walls take, whether its
//! far end is open or stopped, a vent part way down, a stub beside it (which
//! makes it a cone), and its [`Mouth`]: a jet across an edge, or a reed, which
//! is a mass on a spring that the pressure across it pushes shut.

use crate::held;
use crate::rest::kept;
use crate::ring::Ring;
use crate::shape::soft;
use std::f32::consts::{PI, TAU};

/// The speed of sound (m/s).
pub(crate) const C: f32 = 343.0;

/// What the player does for a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breath {
    /// Tongued, blown for as long as the note lasts, then stopped.
    Long,
    /// Tongued and short, however long the note is written.
    Staccato,
    /// Not tongued: the breath of the note before goes on, and the lips,
    /// the valves or the fingers move to this one. With nobody sounding,
    /// a long note.
    Slur,
}
crate::restore_copy!(Breath);

/// One set of controls for the instrument, including its ringing players.
#[derive(Clone, Copy)]
pub(crate) struct Expression {
    pub breath: f32,
    pub set: f32,
    pub vibrato: f32,
    pub ratio: f32,
}

impl Expression {
    pub fn new(breath: f32, embouchure: f32, vibrato: f32, ratio: f32) -> Self {
        Self {
            breath: held(breath, 0.25, 2.0, 1.0),
            set: held(embouchure, -1.0, 1.0, 0.0) * (2f32.powf(1.0 / 12.0) - 1.0),
            vibrato: held(vibrato, 0.0, 4.0, 1.0),
            ratio: held(ratio, 0.89, 1.123, 1.0),
        }
    }
}

/// The sample rate an instrument is made for: [`crate::rate`]'s, or
/// the nearest to it that one can be (8 kHz to 384 kHz): the buffers
/// are sized by it.
pub(crate) fn rate(rate: f32) -> f32 {
    crate::rate(rate).clamp(8000.0, 384_000.0)
}

/// What the walls of a tube of `radius` (m) leave of a wave of `hz`
/// that has gone `metres` along it: the share lost a metre is 3e-5
/// times the square root of the frequency, over the radius.
pub(crate) fn walls(hz: f32, radius: f32, metres: f32) -> f32 {
    (-3e-5 * hz.sqrt() / radius * metres).exp()
}

/// How far behind a one-pole low-pass of coefficient `a` leaves a sine
/// of `w` radians a sample, in radians, and what it leaves of it.
pub(crate) fn lag(a: f32, w: f32) -> (f32, f32) {
    let b = 1.0 - a;
    let gain = a / (1.0 + b * b - 2.0 * b * w.cos()).max(1e-9).sqrt();
    ((b * w.sin()).atan2(1.0 - b * w.cos()), gain)
}

/// A one-pole low-pass's coefficient for a corner of `hz`.
pub(crate) fn pole(rate: f32, hz: f32) -> f32 {
    1.0 - (-TAU * hz.min(0.45 * rate) / rate).exp()
}

/// A number from 0 to 1 that is one's own (a pipe's, a singer's): by
/// who it is (`a`, `b`) and which of its traits.
pub(crate) fn own(a: u32, b: u32, which: u32) -> f32 {
    let mut x =
        a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ which.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// A reed, or an organ's tongue: a mass on a spring over an opening.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reed {
    /// Its own frequency (radians a sample), and how fast its swing dies.
    pub own: f32,
    pub dies: f32,
    /// It stops dead where it shuts (else it is pressed on).
    pub beats: bool,
    /// Samples down a cone's stub and back (0: a cylinder has none), and what
    /// the stub's open end keeps of a wave.
    pub stub: usize,
    pub ends: f32,
}

impl Reed {
    /// So damped that it does no more than follow, as a low-pass of `hz` does.
    pub fn follows(rate: f32, hz: f32) -> Reed {
        let own = pole(rate, hz).sqrt();
        Reed {
            own,
            dies: 1.0 / own,
            beats: false,
            stub: 0,
            ends: 1.0,
        }
    }
}

/// A jet of air across an edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Jet {
    /// The mouth's own open end: its low-pass.
    pub lips: f32,
    /// What pushes it: how far the air has swung, the wave summed (once or
    /// twice; 1 leaves it as it is).
    pub sums: [f32; 2],
    /// How fast its steady flow settles, and how smoothly a jet broad at the
    /// edge goes over it (both low-passes; 1 at once).
    pub settles: f32,
    pub edge: f32,
    /// Worked out as the tube is cut: the samples it takes to cross, and the
    /// least a push must throw it for the tube to speak.
    pub cross: f32,
    pub least: f32,
    /// As it is aimed ([`Cut::aim`]): how far a push throws it, how far off
    /// the edge's middle it is, and the share of it that goes into the tube
    /// with nothing pushing it.
    near: f32,
    aimed: f32,
    rests: f32,
}

impl Jet {
    pub fn new(lips: f32, sums: [f32; 2], settles: f32, edge: f32) -> Jet {
        Jet {
            lips,
            sums,
            settles,
            edge,
            cross: 1.0,
            least: 1.0,
            near: 0.0,
            aimed: 0.0,
            rests: 0.0,
        }
    }
}

/// What sounds a tube.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Mouth {
    Reed(Reed),
    Jet(Jet),
}

/// A tube as it is cut, or fingered, for a note.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    /// Samples a wave takes down it and back, a cone's stub and all until it
    /// is taken off.
    pub round: f32,
    /// The walls: a low-pass and a share, a round trip.
    walls: f32,
    kept: f32,
    /// The open far end's low-pass: what is under it comes back upside down.
    /// None: stopped, and all of it comes back the same way up.
    pub end: Option<f32>,
    /// Samples to the far end (0: with no holes nobody has to know, and a wave
    /// is turned as it is read), and to a vent, and what the vent leaves of
    /// the pressure at it (1: it is shut).
    turn: usize,
    vent: (usize, f32),
    pub mouth: Mouth,
    /// What comes back of a wave at the note.
    pub comes_back: f32,
}
crate::restore_copy!(Cut);

impl Cut {
    /// The tube on which `hz` comes round `turns` times a round trip: with
    /// what walls of `radius` take in `long` metres (and more of what is over
    /// `walls` harmonics), ends that keep `ends` of a wave, and `mouth`.
    pub fn new(
        (rate, hz): (f32, f32),
        turns: f32,
        (radius, long, over): (f32, f32, f32),
        (ends, end): (f32, Option<f32>),
        mut mouth: Mouth,
    ) -> Cut {
        let w = TAU * hz / rate;
        let lost = self::walls(hz, radius, long).clamp(0.5, 0.999);
        let walls = pole(rate, over * hz);
        let (late, left) = lag(walls, w);
        let (held, turned) = end.map_or((0.0, 1.0), |end| lag(end, w));
        let comes_back = (lost * ends * turned).clamp(0.05, 0.999);
        let mut at_lip = 0.0;
        if let Mouth::Jet(jet) = &mut mouth {
            // (The mouth's own end holds the wave back too.)
            let (late, at_lips) = lag(jet.lips, w);
            at_lip = late;
            // (The jet crosses in as long as leaves the push half a period
            // behind the wave, with what summing and smoothing it hold it
            // back, less the one sample it is read late.)
            let [once, twice] = jet.sums.map(|a| lag(a, w));
            let edge = lag(jet.edge, w);
            jet.cross = ((PI - once.0 - twice.0 - edge.0) / w - 1.0).max(1.0);
            jet.least = (1.0 / comes_back - at_lips) / (once.1 * twice.1 * edge.1).max(1e-3);
        }
        Cut {
            round: ((turns * TAU - late - held - at_lip) / w).max(4.0),
            walls,
            kept: (ends * lost / left.max(1e-3)).min(0.999),
            end,
            turn: 0,
            vent: (1, 1.0),
            mouth,
            comes_back,
        }
    }

    /// A vent `share` of the way down, which leaves so much of the pressure at
    /// it (1: shut).
    pub fn vented(&mut self, share: f32, leaves: f32) {
        let half = 0.5 * self.round;
        let upper = ((half * share) as usize).max(1);
        self.turn = upper + ((half - upper as f32) as usize).max(1);
        self.vent = (upper, leaves);
    }

    /// A jet aimed `aimed` off the middle of its edge, a push throwing it
    /// `thrown` times as far as the tube needs to speak: said against how fast
    /// the share of it that goes in changes with a push, there.
    pub fn aim(&mut self, aimed: f32, thrown: f32) {
        if let Mouth::Jet(jet) = &mut self.mouth {
            let changes = (soft(aimed + 0.01) - soft(aimed - 0.01)) / 0.02;
            (jet.aimed, jet.rests) = (aimed, soft(aimed));
            jet.near = thrown * jet.least / changes.max(1e-3);
        }
    }
}

crate::restored! {
    /// A tube of air: its wave, and its mouth's state.
    #[derive(Clone, Debug)]
    pub(crate) struct Tube {
        line: Ring<f32>,
        /// Beside it a cone's stub, or a jet on its way across.
        beside: Ring<f32>,
        /// The low-passes: the walls, the far end, the mouth's own end; the
        /// jet's push summed, its steady flow and its edge.
        walls: f32,
        end: f32,
        lip: f32,
        swung: [f32; 2],
        steady: f32,
        edge: f32,
        /// How far open the reed is (1 at rest), and how fast it moves.
        off: f32,
        moves: f32,
        /// The pressure in the mouth's end of it, and the wave at the far end.
        pub p: f32,
        pub arrived: f32,
    }
}

impl Tube {
    /// One that holds round trips of up to `len` samples.
    pub fn new(len: usize) -> Tube {
        let len = (len + 16).next_power_of_two();
        Tube {
            line: Ring::new(len),
            beside: Ring::new(len),
            walls: 0.0,
            end: 0.0,
            lip: 0.0,
            swung: [0.0; 2],
            steady: 0.0,
            edge: 0.0,
            off: 1.0,
            moves: 0.0,
            p: 0.0,
            arrived: 0.0,
        }
    }

    /// Nothing moves in it.
    pub fn still(&mut self) {
        self.line.clear();
        self.beside.clear();
        self.settle();
    }

    fn settle(&mut self) {
        (self.walls, self.end, self.lip, self.swung) = (0.0, 0.0, 0.0, [0.0; 2]);
        (self.steady, self.edge, self.off, self.moves) = (0.0, 0.0, 1.0, 0.0);
        (self.p, self.arrived) = (0.0, 0.0);
    }

    /// One sample, blown with `breath`, the wave read `reach` samples after it
    /// was sent. `blown` is how wide the reed stands open at rest, its own
    /// frequency `quick` times what it was made with; or how far the jet's own
    /// roughness throws it.
    #[inline]
    pub fn run(&mut self, cut: &Cut, breath: f32, reach: f32, blown: f32, quick: f32) {
        // The wave coming back to the mouth, less what the walls took.
        let mut came = self.line.read(reach - 1.0);
        if cut.turn == 0 {
            came = self.turned(cut.end, came);
        }
        self.walls = kept(self.walls + cut.walls * (came - self.walls));
        let back = cut.kept * self.walls;
        // The mouth: what it sends down the tube for what came back.
        let sent = match &cut.mouth {
            Mouth::Reed(reed) => {
                // To its reed a cone is two tubes side by side, which take
                // half each of the air through it.
                let (share, stub) = match reed.stub.checked_sub(1) {
                    Some(ago) => (0.5, -reed.ends * self.beside.back(ago)),
                    None => (1.0, 0.0),
                };
                // The air through it is its opening times the speed the
                // pressure across it gives the air (Bernoulli), solved against
                // the wave: with none, the pressure would be `still`.
                let still = 2.0 * share * (back + stub);
                let a = share * blown * self.off.max(0.0);
                let across = breath - still;
                let y = 0.5 * ((a * a + 4.0 * across.abs()).sqrt() - a);
                self.p = breath - across.signum() * y * y;
                let w = reed.own * quick;
                let pushed = 1.0 - self.off - (breath - self.p);
                self.moves = kept((1.0 - reed.dies * w) * self.moves + w * w * pushed);
                self.off += self.moves;
                if reed.beats && self.off < 0.0 {
                    (self.off, self.moves) = (0.0, 0.0);
                }
                if reed.stub > 0 {
                    self.beside.push(kept(self.p - stub));
                }
                self.p - back
            }
            Mouth::Jet(jet) => {
                // The mouth is an open end of its own: long waves turn back
                // upside down, the rest goes out.
                self.lip = kept(self.lip + jet.lips * (back - self.lip));
                // What pushes the jet is how far the air has swung: a quarter
                // of a period behind the wave, and less of the higher. (Nothing
                // is taken out of the sum: a steady drift of air in the tube
                // pushes it too, so it stays longer on one side than the
                // other, which is the even harmonics.) The push rides it to
                // the edge. (Written before it is read: what crossed `whole`
                // samples ago is `whole` back from this one.)
                let [once, twice] = &mut self.swung;
                *once = kept(*once + jet.sums[0] * (back - *once));
                *twice = kept(*twice + jet.sums[1] * (*once - *twice));
                self.beside.push(*twice);
                let cross = jet.cross.clamp(1.0, self.beside.len() as f32 - 3.0);
                let whole = cross as usize;
                let part = cross - whole as f32;
                let (near, next) = (self.beside.back(whole), self.beside.back(whole + 1));
                let aside = near + (next - near) * part + blown;
                // Into the tube or past it, no further than it is wide. (The
                // share that goes in with nothing pushing it is a steady flow,
                // which moves nothing once it has settled: until then it is a
                // step of air into the tube, which an organ's pipe first
                // speaks from.)
                self.steady = kept(self.steady + jet.settles * (breath * jet.rests - self.steady));
                let drive = breath * soft(jet.near * aside + jet.aimed) - self.steady;
                self.edge = kept(self.edge + jet.edge * (drive - self.edge));
                self.p = back;
                self.edge - self.lip
            }
        };
        // An open vent is a small hole the air is dragged through: it takes a
        // share of whatever pressure there is where the wave going down passes
        // the wave coming up, and a resonance that has none there loses
        // nothing.
        let (upper, leaves) = cut.vent;
        if leaves < 1.0 {
            let (down, up) = (upper - 1, 2 * cut.turn - upper - 1);
            let (a, b) = (self.line.back(down), self.line.back(up));
            let drags = (1.0 - leaves) * (a + b);
            self.line.put(down, a - drags);
            self.line.put(up, b - drags);
        }
        if let Some(at) = cut.turn.checked_sub(1) {
            let turned = self.turned(cut.end, self.line.back(at));
            self.line.put(at, turned);
        }
        let all = sent + self.p + self.off + self.moves + self.walls + self.end + self.steady;
        if all.is_finite() {
            self.line.push(kept(sent));
        } else {
            self.settle();
            self.line.push(0.0);
        }
    }

    /// What the far end sends back of the wave that has `arrived` at it.
    #[inline]
    fn turned(&mut self, end: Option<f32>, arrived: f32) -> f32 {
        self.arrived = arrived;
        let Some(end) = end else {
            return arrived;
        };
        self.end = kept(self.end + end * (arrived - self.end));
        -self.end
    }

    /// What its far end lets out, and what a jet's mouth does.
    pub fn end_lets(&self) -> f32 {
        self.arrived - self.end
    }

    pub fn mouth_lets(&self) -> f32 {
        self.p - self.lip
    }
}
