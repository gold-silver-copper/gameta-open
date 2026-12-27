//! A pipe organ: ranks of pipes on one wind, a pipe a note.
//!
//! A flue pipe is a jet of air across a lip at the foot of a tube: the
//! jet a flute has ([`crate::wind`]), on a tube with no holes, cut to
//! the note. The tube's own air pushes the jet into the tube and past
//! it; the push rides the jet to the lip. The far end is open (the wave
//! comes back upside down, less what the end lets out: every harmonic)
//! or stopped (it comes back the same way up: the pipe sounds an octave
//! under an open one as long, and has the odd harmonics). What is heard
//! is what the mouth lets out.
//!
//! A reed pipe is a brass tongue over an opening (its shallot): a mass
//! on a spring, tuned to the note, that the wind pushes shut and that
//! stops dead where it meets the shallot. The air through it is its
//! opening times the speed the pressure across it gives the air, solved
//! every sample against the wave coming back down its cone (a long tube
//! and a short one side by side, as an oboe's is in [`crate::wind`]).
//! What is heard is what the cone's open end lets out.
//!
//! A rank is pipes of one make, a pipe for every note, each as wide for
//! its length as the rank's scale says and its mouth cut as high: a
//! wide pipe loses its high harmonics out of its end, and a jet that
//! is broad when it reaches a high lip goes over it smoothly (a flute);
//! a narrow pipe with a low mouth keeps them (a string); a principal is
//! between. A stop is a rank at a pitch (8' the note, 4' an octave
//! over, 16' an octave under); a registration is the stops that are
//! drawn, and that is all the loudness and colour an organ has: there
//! is no playing harder.
//!
//! A note starts when its pipes' wind arrives. The share of a jet that
//! goes into the pipe with nothing pushing it is a step of air into
//! the tube until it has settled to a steady drift; the jet is rough
//! while it forms; the tone grows from those over ten to twenty periods
//! (a reed's in a few), and the voicer's ear (the trim a woodwind's
//! player has; on a reed it moves the tuning wire as well) brings it to
//! pitch. That is the pipe speaking. (One thing in it is chosen, not
//! worked out: how many times rougher a forming jet is, `FORMS`.) When
//! the key lifts the wind stops and the pipe rings out. The finger
//! lifts a little ahead of a note's written end, as an organist's does
//! to be on the next note in time: a note that follows on the same key
//! speaks again, on its beat. An organ plays its keys: a pitch between
//! two is played on the nearer.
//!
//! No two pipes are quite alike: each is a cent or so off, a little
//! more or less keenly voiced and quicker or slower to get its wind, by
//! its stop and its note, and the same pipe is always the same (pipes
//! that sound one pitch are tuned to each other). All the pipes draw on
//! one wind, a chest fed through a duct from a weighted reservoir: a
//! full chord takes it down a few hundredths, and a chord that opens
//! many pipes at once takes it further down for a moment before the
//! reservoir's regulator answers, back within a tenth of a second or
//! so. A flue pipe on less wind speaks a little flat and a little
//! softer, so a dense chord sags a few cents and recovers (the pipes
//! are tuned on the wind a chord settles to, and a reed's tongue holds
//! its pitch). The tremulant rocks that wind, easing in and out; the
//! swell box is a low-pass and a level over everything, which is what
//! shutters in front of the pipes are, and it moves at a shutter's
//! speed. The wind in the trunks and the action are heard a little.
//!
//! A stop that is in has no wind on its pipes: they cost nothing, and speak
//! when it is drawn. What a player sets for the whole organ is its [`Loft`].
//!
//! Shared with the woodwinds, as code: [`crate::tube`] (the speed of
//! sound, the walls' losses, the one-pole helpers) and [`crate::delay`]
//! (the line a wave travels along). As a method, written again here
//! for a pipe: the jet (its push summed, its crossing, its edge), the
//! reed's flow solved against the tube, the cone as two tubes, the
//! ear. Not shared: a pipe has no holes, no vent, no fingering and no
//! player's breath; a reed pipe's tongue has its own note, where a
//! woodwind's reed follows the tube.
//!
//! Not in the model: each rank's place in the case and the room (the
//! room is the mixer's), couplers, a pipe's mouth and top heard apart
//! (an open pipe is heard at its mouth), pipes pulling each other's pitch, the tremulant
//! moving a pipe's pitch (it rocks its level only). A voicer's
//! regulation is a formula: how loud each pipe is heard is worked out
//! from what its mouth lets out and made even over the rank.

use crate::filter::Biquad;
use crate::noise::White;
use crate::osc::sin_turns;
use crate::part::Part as _;
use crate::rest::{fallen, kept};
use crate::ring::Ring;
use crate::shape::soft;
use crate::tube::{self, C, lag, pole};
use std::f32::consts::{PI, TAU};

/// The pitch of the lowest pipe of an 8' rank (C2), in Hz: what a
/// rank's width is said at.
const EIGHT: f32 = 65.406;
/// The highest a pipe sounds (Hz): a stop that would go over it breaks
/// back an octave, as a mixture's ranks do.
const TOP: f32 = 7000.0;
/// How far the ear trims a pipe either way, as a share of its length.
const LEAN: f32 = 0.08;
/// How many times as noisy a jet is while its wind arrives and it is
/// still forming, and how long (s) it takes to form on a middle C pipe
/// (a larger pipe's jet longer): the pipe's chiff, heard for some 15 to
/// 40 ms.
const FORMS: f32 = 8.0;
const FORMING: f32 = 0.012;
/// The wind: how fast the duct refills the chest for each share of its
/// wind it lacks (a second), how fast the reservoir's regulator gives
/// more for each (a second, squared), and how fast what it gives
/// settles back (a second): a chest that sags as a chord opens and
/// comes back over a tenth of a second to where a chord holds it.
const FEEDS: f32 = 20.0;
const REGULATES: f32 = 800.0;
const SETTLES: f32 = 20.0;
/// How far flat a flue pipe sounds for each share of the wind it is
/// tuned on that it lacks (past what it holds against, [`HOLDS`]), as a
/// share of its pitch; and how long (s) the wind it is tuned on takes
/// to follow the chest's.
const SAGS: f32 = 0.5;
const TUNED: f32 = 0.3;
/// How much of the wind a pipe's pitch holds against unmoved (a share):
/// the little a key's own pipes take is in its voicing; what moves it is
/// the wind a chord takes.
const HOLDS: f32 = 0.005;
/// How long (s) the tremulant takes to ease in and out.
const EASES: f32 = 0.15;
/// The periods of its note a pipe's ear listens for, from when its
/// wind arrives.
const TUNES: u32 = 150;
/// The seconds a swell box's shutters take to shut, or to open when
/// every key is let go.
const SHUTTERS: f32 = 0.08;
/// How many notes at once an organ has pipes for.
pub const NOTES: usize = 10;
/// The most stops a registration has that a player can draw or push in (the
/// organ's chorus, four pitches and a mixture, and three to play alone).
pub const STOPS: usize = 8;
/// How far the tremulant rocks the wind either way, and how often (Hz).
const TREMULANT: (f32, f32) = (0.07, 5.5);

/// What a pipe is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A flue pipe open at its top.
    Open,
    /// A flue pipe stopped at its top.
    Stopped,
    /// A reed pipe: a brass tongue beating on its shallot, the wind
    /// through it into a cone.
    Reed,
}

/// A rank: pipes of one make.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rank {
    pub kind: Kind,
    /// How wide its 8' C pipe is (m, across): its scale. Every other
    /// pipe is as wide for its pitch (half as wide an octave and a
    /// third up).
    pub wide: f32,
    /// How keenly it is voiced: how far a push throws the jet across
    /// the lip, as so many times what the pipe needs to speak.
    pub thrown: f32,
    /// How far off the lip's middle the jet is aimed (the even
    /// harmonics of an open pipe).
    pub aimed: f32,
    /// How much of the jet is noise.
    pub noise: f32,
    /// How high its mouth is cut up: the higher the lip stands over
    /// the flue the broader the jet is when it gets there, and the more
    /// smoothly it goes from into the pipe to past it. Said as the
    /// harmonic over which that smoothing takes the jet's edge off: 2 a
    /// flute's high mouth, 20 a string's low one.
    pub cut: f32,
    /// What a listener gets of what its mouths let out.
    pub gain: f32,
    /// The harmonic over which a listener gets less of it: 2.5 a flute behind
    /// its fellows, 1000 all there is.
    pub far: f32,
}

impl Rank {
    /// A stopped flute (Gedackt): wide, soft, hollow.
    pub const GEDACKT: Rank = Rank {
        kind: Kind::Stopped,
        wide: 0.13,
        thrown: 6.0,
        aimed: 0.5,
        noise: 0.08,
        cut: 1.0,
        gain: 0.085,
        far: 2.2,
    };
    /// A principal: the organ's own voice.
    pub const PRINCIPAL: Rank = Rank {
        kind: Kind::Open,
        wide: 0.155,
        thrown: 7.0,
        aimed: 1.0,
        noise: 0.05,
        cut: 8.0,
        gain: 0.066,
        far: 1000.0,
    };
    /// The pedal's stopped bass (Subbass): wide, and voiced to speak as
    /// soon as so large a pipe can.
    pub const SUBBASS: Rank = Rank {
        kind: Kind::Stopped,
        wide: 0.18,
        thrown: 7.0,
        aimed: 0.5,
        noise: 0.08,
        cut: 2.0,
        gain: 0.1,
        far: 1000.0,
    };
    /// A mixture's pipes: principals a little narrower and softer.
    pub const MIXTURE: Rank = Rank {
        kind: Kind::Open,
        wide: 0.13,
        thrown: 5.0,
        aimed: 1.0,
        noise: 0.05,
        cut: 8.0,
        gain: 0.05,
        far: 1000.0,
    };
    /// A reed (a trumpet; on the pedal a bombarde). Its `thrown` is how
    /// wide its tongue stands off the shallot, its `aimed` the wind as
    /// a share of what holds the tongue shut, its `cut` how freely the
    /// tongue swings (its sharpness of resonance).
    pub const TRUMPET: Rank = Rank {
        kind: Kind::Reed,
        wide: 0.14,
        thrown: 2.5,
        aimed: 0.9,
        noise: 0.03,
        cut: 10.0,
        gain: 0.03,
        far: 1000.0,
    };
    /// The same on the manual, as loud as its principals.
    pub const TROMPETTE: Rank = Rank {
        gain: 1.0,
        ..Rank::TRUMPET
    };
    /// A string (Salicional): narrow, keen.
    pub const STRING: Rank = Rank {
        kind: Kind::Open,
        wide: 0.085,
        thrown: 9.5,
        aimed: 1.0,
        noise: 0.05,
        cut: 20.0,
        gain: 0.025,
        far: 1000.0,
    };
}

/// A stop: a rank at a pitch, in feet (8 the note, 4 an octave over).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub rank: Rank,
    pub feet: f32,
    /// How far it is drawn as the organ stands (0 in, 1 out).
    pub drawn: f32,
}

/// The stops that are drawn, and the notes the keys play (MIDI).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Registration {
    pub stops: &'static [Stop],
    pub low: f32,
    pub top: f32,
    /// What a listener gets of it. An organ's registration is its
    /// loudness: the full organ is louder than its pads (3 dB and more
    /// on a chord). The three together are as loud, a note alone, as
    /// the three voices of their names were before they were pipes
    /// (the organ 2 dB over its old voice, the pads and the pedal a
    /// decibel under theirs).
    pub gain: f32,
}

impl Registration {
    /// The full organ: the principal chorus, 8', 4', 2' and a mixture
    /// of two ranks (1 1/3' and 1'); and three that are in as it stands, to
    /// play alone or under it: a stopped flute 8', a stopped 16', a trumpet.
    /// C2 to C7.
    pub const ORGAN: Registration = Registration {
        stops: &[
            Stop {
                rank: Rank::PRINCIPAL,
                feet: 8.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::PRINCIPAL,
                feet: 4.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::PRINCIPAL,
                feet: 2.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::MIXTURE,
                feet: 4.0 / 3.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::MIXTURE,
                feet: 1.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::GEDACKT,
                feet: 8.0,
                drawn: 0.0,
            },
            Stop {
                rank: Rank::SUBBASS,
                feet: 16.0,
                drawn: 0.0,
            },
            Stop {
                rank: Rank::TROMPETTE,
                feet: 8.0,
                drawn: 0.0,
            },
        ],
        low: 36.0,
        top: 96.0,
        gain: 0.0172,
    };
    /// Soft stops for held chords: a stopped flute and a string, both
    /// 8'. C2 to C7.
    pub const PADS: Registration = Registration {
        stops: &[
            Stop {
                rank: Rank::GEDACKT,
                feet: 8.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::STRING,
                feet: 8.0,
                drawn: 1.0,
            },
        ],
        low: 36.0,
        top: 96.0,
        gain: 0.0174,
    };
    /// The pedal: a stopped 16', an open 8' and a 16' reed under them.
    /// Its keys are written where they sound (the 16' stops are the
    /// note, as a bass is written here), C1 to C4: so its stops are
    /// said an octave up.
    pub const PEDAL: Registration = Registration {
        stops: &[
            Stop {
                rank: Rank::SUBBASS,
                feet: 8.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::PRINCIPAL,
                feet: 4.0,
                drawn: 1.0,
            },
            Stop {
                rank: Rank::TRUMPET,
                feet: 8.0,
                drawn: 1.0,
            },
        ],
        low: 24.0,
        top: 60.0,
        gain: 0.0528,
    };
}

impl Registration {
    /// The key (MIDI) a note of `hz` is played on: the nearest, if the
    /// organ has it. The one rule of which pitches an organ plays:
    /// whoever asks whether it reaches a note asks here.
    pub fn key(&self, hz: f32) -> Option<f32> {
        let key = (69.0 + 12.0 * (hz / 440.0).log2()).round();
        (hz.is_finite() && (self.low..=self.top).contains(&key)).then_some(key)
    }
}

/// What the player does for a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// The key down for as long as the note lasts.
    Note,
    /// The key let go at once, however long the note is written.
    Staccato,
    /// The swell box opened as the note goes (the pipes are in a box
    /// with shutters: shut, less of them and less of their top gets
    /// out): a note that grows.
    Swell,
    /// With the tremulant: the wind rocking.
    Tremulant,
}

/// A pipe, as it is voiced for the note it has been given.
#[derive(Clone, Copy, Debug)]
struct Voiced {
    stopped: bool,
    hz: f32,
    /// Samples a wave takes down the pipe and back.
    round: f32,
    /// The walls: a low-pass and a share, a round trip.
    walls: f32,
    kept: f32,
    /// The open top's low-pass, and the mouth's.
    top: f32,
    lips: f32,
    /// The jet: its push's summing, its crossing, how near the lip it
    /// is and where it is aimed.
    sums: f32,
    cross: f32,
    near: f32,
    aimed: f32,
    /// The share of the jet that goes into the pipe with nothing
    /// pushing it.
    rests: f32,
    noise: f32,
    cut: f32,
    /// How fast its wind arrives, how fast the jet's steady flow
    /// settles and how fast the jet forms, a sample.
    speaks: f32,
    settles: f32,
    forms: f32,
    /// A reed's: samples down its stub and back, and its tongue's own
    /// frequency (radians a sample) and how fast its swing dies.
    reed: bool,
    stub: usize,
    tongue: f32,
    dies: f32,
    /// How much of the wind it takes, sounding.
    draws: f32,
    level: f32,
    /// The low-pass a listener hears it through.
    far: f32,
}

/// One pipe of the pool.
#[derive(Clone, Debug)]
struct Pipe {
    tube: Ring<f32>,
    jet: Ring<f32>,
    voiced: Voiced,
    /// The filters' states.
    wall: f32,
    far: f32,
    lip: f32,
    swing: f32,
    swung: f32,
    steady: f32,
    edge: f32,
    /// A reed's tongue: how far off the shallot (1 at rest) and how
    /// fast it moves; and how far the ear has tuned it.
    off: f32,
    moves: f32,
    wire: f32,
    /// The ear.
    ear: Biquad,
    lean: f32,
    last: f32,
    since: f32,
    /// The periods the ear still listens: a pipe is in tune well
    /// within them, and stays as it is.
    tunes: u32,
    /// Its wind: how far its valve is open, and the samples its key is
    /// still down; how far its jet still is from formed (1 as its wind
    /// arrives).
    valve: f32,
    forming: f32,
    hold: u64,
    follow: f32,
    noise: White,
    age: u64,
    /// The key that sounds it (MIDI) and which of the stops it is of.
    key: f32,
    stop: usize,
    /// The note occurrence that owns this pipe, if any, and its own
    /// expression (level factor, pitch bend ratio, tilt timbre and filter
    /// state, and whether its key asked for the tremulant).
    owner: Option<u64>,
    gain: f32,
    push: f32,
    timbre: f32,
    tilt_lp: f32,
    tremulant: bool,
    /// Its stop is in: it waits for its wind.
    asleep: bool,
    heard: f32,
}

impl Pipe {
    fn new(rate: f32, lowest: f32) -> Pipe {
        let len = ((1.2 * rate / lowest.max(8.0)) as usize + 16).next_power_of_two();
        Pipe {
            tube: Ring::new(len),
            jet: Ring::new(len),
            voiced: Voiced {
                stopped: false,
                hz: 440.0,
                round: 16.0,
                walls: 1.0,
                kept: 0.9,
                top: 1.0,
                lips: 1.0,
                sums: 0.1,
                cross: 4.0,
                near: 1.0,
                aimed: 0.0,
                rests: 0.0,
                noise: 0.0,
                cut: 1.0,
                speaks: 1.0,
                settles: 1.0,
                forms: 1.0,
                reed: false,
                stub: 1,
                tongue: 0.1,
                dies: 0.1,
                draws: 0.0,
                level: 0.0,
                far: 1.0,
            },
            wall: 0.0,
            far: 0.0,
            lip: 0.0,
            swing: 0.0,
            swung: 0.0,
            steady: 0.0,
            edge: 0.0,
            off: 1.0,
            moves: 0.0,
            wire: 0.0,
            ear: Biquad::bandpass(rate, 440.0, 4.0),
            lean: 0.0,
            last: 0.0,
            since: 0.0,
            tunes: 0,
            valve: 0.0,
            forming: 0.0,
            hold: 0,
            follow: 0.0,
            noise: White::new(1),
            age: 0,
            key: 0.0,
            stop: 0,
            owner: None,
            gain: 1.0,
            push: 1.0,
            timbre: 0.0,
            tilt_lp: 0.0,
            tremulant: false,
            asleep: false,
            heard: 0.0,
        }
    }

    /// One sample of a reed pipe, on a wind of `wind`, its pitch bent by
    /// `push` (a ratio: a shorter cone, a quicker tongue, its wire tuned to
    /// the bent note): what its cone's open end lets out.
    fn sing(&mut self, rate: f32, wind: f32, push: f32, air: f32) -> f32 {
        let v = self.voiced;
        self.key_down();
        // (The wind, as a share of what holds the tongue shut.)
        let breath = wind * self.valve * v.aimed;
        // The cone, to its reed: a long tube and a short one side by
        // side. The wave back from the open end, less what got out of
        // it and what the walls took; and the stub's.
        let reach = (v.round - self.lean * v.round) / push;
        let came = self.tube.read(reach - 1.0);
        self.far = kept(self.far + v.top * (came - self.far));
        self.wall = kept(self.wall + v.walls * (-self.far - self.wall));
        let back = v.kept * self.wall;
        let stub = -0.985 * self.jet.back(v.stub.max(1) - 1);
        let still = back + stub;
        // The air through the reed: its opening times the speed the
        // pressure across it gives the air, solved against the cone.
        let hiss = 1.0 + air * v.noise * self.noise.sample();
        let a = 0.5 * v.near * self.off.max(0.0) * hiss;
        let across = breath - still;
        let y = 0.5 * ((a * a + 4.0 * across.abs()).sqrt() - a);
        let p = breath - across.signum() * y * y;
        // The tongue: a mass on a spring that the pressure across it
        // pushes at the shallot; it stops dead there.
        let w = v.tongue * push * (1.0 + self.wire);
        let pushed = 1.0 - self.off - (breath - p);
        self.moves = kept(self.moves + (w * w * pushed - v.dies * w * self.moves));
        self.off += self.moves;
        if self.off < 0.0 {
            (self.off, self.moves) = (0.0, 0.0);
        }
        if !(self.off.is_finite()
            && self.moves.is_finite()
            && self.wall.is_finite()
            && self.far.is_finite())
        {
            (self.off, self.moves, self.wall, self.far) = (1.0, 0.0, 0.0, 0.0);
        }
        let (down, short) = (p - back, p - stub);
        self.tube
            .push(if down.is_finite() { kept(down) } else { 0.0 });
        self.jet
            .push(if short.is_finite() { kept(short) } else { 0.0 });
        // The ear moves the tuning wire: the tongue's own note.
        self.follow = p.abs().max(fallen(self.follow, 0.9995));
        let heard = v.level * (came - self.far);
        // (A reed's ear goes on listening: its tongue and its cone are
        // tuned against each other, which takes longer.)
        let now = self.ear.run(p);
        self.since += 1.0;
        if self.last <= 0.0 && now > 0.0 {
            let part = now / (now - self.last).max(1e-9);
            let period = self.since - part;
            self.since = part;
            let off = (period * v.hz * push / rate).ln();
            if self.hold > 0 && off.abs() < 0.08 && self.follow > 0.02 {
                self.wire = (self.wire + 0.1 * off).clamp(-0.3, 0.3);
                self.lean = (self.lean + 0.15 * off).clamp(-LEAN, LEAN);
            }
        }
        self.last = now;
        if heard.is_finite() { heard } else { 0.0 }
    }

    /// One sample, on a wind of `wind` (and a chest `flat` short of
    /// the wind the pipe is tuned on, as a share of its pitch): what its
    /// mouth lets out.
    fn run(&mut self, rate: f32, wind: f32, flat: f32, push: f32, (chiff, air): (f32, f32)) -> f32 {
        let v = self.voiced;
        if v.reed {
            return self.sing(rate, wind, push, air);
        }
        let open = self.key_down();
        let breath = wind * self.valve;
        // The wave coming back down to the mouth: turned at the top
        // (upside down at an open one, less what gets out of it; the
        // same way up at a stopped one), less what the walls took. (On
        // less wind the pipe is as if a little longer.)
        let reach = v.round * (1.0 - self.lean + flat) / push;
        let came = self.tube.read(reach - 1.0);
        let turned = if v.stopped {
            came
        } else {
            self.far = kept(self.far + v.top * (came - self.far));
            -self.far
        };
        self.wall = kept(self.wall + v.walls * (turned - self.wall));
        let back = v.kept * self.wall;
        // The mouth is an open end: long waves turn back upside down,
        // the rest goes out.
        self.lip = kept(self.lip + v.lips * (back - self.lip));
        // The jet: pushed by how far the air has swung, the push riding
        // it to the lip, where it goes into the pipe or past it.
        self.swing = kept(self.swing + v.sums * (back - self.swing));
        self.swung = kept(self.swung + v.sums * (self.swing - self.swung));
        // (Written before it is read: what crossed `whole` samples ago is
        // `whole` back from this one.)
        self.jet.push(self.swung);
        let cross = v.cross.clamp(1.0, self.jet.len() as f32 - 3.0);
        let whole = cross as usize;
        let part = cross - whole as f32;
        let (near, next) = (self.jet.back(whole), self.jet.back(whole + 1));
        // (As the wind arrives the jet is still forming, and rough: for
        // that moment it is many times as noisy. That is the first push
        // the tube gets: the pipe's chiff.)
        self.forming = fallen(self.forming, v.forms);
        let rough = v.noise * (air + chiff * FORMS * self.forming.max(1.0 - self.valve) * open);
        let aside = near + (next - near) * part + rough * breath * self.noise.sample();
        // (The share of the jet that goes into the pipe with nothing
        // pushing it is a steady flow, which drifts out of the pipe and
        // moves nothing: but it takes some periods to be steady. Until
        // then the wind's arrival is a step of air into the pipe, which
        // is what a pipe first speaks from.)
        self.steady = kept(self.steady + v.settles * (breath * v.rests - self.steady));
        let drive = breath * soft(v.near * aside + v.aimed) - self.steady;
        // (A jet broad at the lip goes over it smoothly.)
        self.edge = kept(self.edge + v.cut * (drive - self.edge));
        let drive = self.edge;
        let sent = drive - self.lip;
        let sound = [
            self.wall,
            self.far,
            self.lip,
            self.swing,
            self.swung,
            self.steady,
            self.edge,
        ];
        if !sound.iter().all(|x| x.is_finite()) {
            (self.wall, self.far, self.lip) = (0.0, 0.0, 0.0);
            (self.swing, self.swung, self.steady, self.edge) = (0.0, 0.0, 0.0, 0.0);
        }
        self.tube
            .push(if sent.is_finite() { kept(sent) } else { 0.0 });
        // The ear: a period each time what it hears rises through
        // nothing; the pipe is trimmed by a share of how far that is
        // from the note's.
        self.follow = back.abs().max(fallen(self.follow, 0.9995));
        let heard = v.level * (back - self.lip);
        if self.tunes == 0 {
            return if heard.is_finite() { heard } else { 0.0 };
        }
        let now = self.ear.run(back);
        self.since += 1.0;
        if self.last <= 0.0 && now > 0.0 {
            // (Not while the jet is still forming, whose roughness is no
            // period of the note: the ear's periods are counted from
            // when it has formed.)
            let formed = self.forming < 0.05;
            if formed {
                self.tunes -= 1;
            }
            let part = now / (now - self.last).max(1e-9);
            let period = self.since - part;
            self.since = part;
            // (Against the note as the chest's wind has it now.)
            let off = (period * v.hz / rate).ln() - flat * v.round * v.hz / rate;
            if self.hold > 0 && formed && off.abs() < 0.05 && self.follow > 0.02 {
                self.lean = (self.lean + 0.15 * off).clamp(-LEAN, LEAN);
            }
        }
        self.last = now;
        if heard.is_finite() { heard } else { 0.0 }
    }

    /// One sample of its key: 1 while it is down and the wind is on the
    /// pipe, 0 while it is up; the valve follows.
    fn key_down(&mut self) -> f32 {
        let open = if self.hold > 0 { 1.0 } else { 0.0 };
        self.valve = kept(self.valve + (open - self.valve) * self.voiced.speaks);
        self.hold = self.hold.saturating_sub(1);
        open
    }

    /// (What it listens by falls more slowly than a small pipe's sound: that
    /// has long come to rest, by [`kept`], when it stops.)
    fn sounds(&self) -> bool {
        self.hold > 0 || self.follow > 1e-4 || self.valve > 1e-3
    }

    /// Its stop is in: silent, its key counted on.
    fn sleeps(&mut self) {
        if !self.asleep {
            self.asleep = true;
            self.tube.clear();
            self.jet.clear();
            (self.wall, self.far, self.lip, self.lean, self.follow) = (0.0, 0.0, 0.0, 0.0, 0.0);
            (self.swing, self.swung, self.steady, self.edge) = (0.0, 0.0, 0.0, 0.0);
            (self.off, self.moves, self.wire, self.valve) = (1.0, 0.0, 0.0, 0.0);
            (self.last, self.since) = (0.0, 0.0);
            (self.tilt_lp, self.heard) = (0.0, 0.0);
        }
        self.hold = self.hold.saturating_sub(1);
    }

    /// Its stop is drawn while its key is down: it speaks.
    fn wakes(&mut self) {
        if self.asleep {
            self.asleep = false;
            (self.tunes, self.forming) = (TUNES, 1.0);
        }
    }
}

/// What is set for the whole organ while it sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loft {
    /// The swell box: 0 shut, 1 open.
    pub swell: f32,
    /// How deep the tremulant rocks the wind (0 not at all, 1 as far as it
    /// goes) and how fast, times its own.
    pub tremulant: f32,
    pub speed: f32,
    /// How rough a pipe's first breath is, times its own (0 to 4).
    pub chiff: f32,
    /// How far a chord takes the wind down, times its own (0 to 4).
    pub sag: f32,
    /// How loud its breath and its action are heard, times their own (0 to 4).
    pub air: f32,
    pub knock: f32,
}

impl Loft {
    pub const PLAIN: Loft = Loft {
        swell: 1.0,
        tremulant: 0.0,
        speed: 1.0,
        chiff: 1.0,
        sag: 1.0,
        air: 1.0,
        knock: 1.0,
    };

    fn held(self) -> Loft {
        let to = |x: f32, lo: f32, hi: f32, or: f32| {
            if x.is_finite() { x.clamp(lo, hi) } else { or }
        };
        Loft {
            swell: to(self.swell, 0.0, 1.0, 1.0),
            tremulant: to(self.tremulant, 0.0, 1.0, 0.0),
            speed: to(self.speed, 0.1, 4.0, 1.0),
            chiff: to(self.chiff, 0.0, 4.0, 1.0),
            sag: to(self.sag, 0.0, 4.0, 1.0),
            air: to(self.air, 0.0, 4.0, 1.0),
            knock: to(self.knock, 0.0, 4.0, 1.0),
        }
    }
}

/// How deep the tremulant rocks the wind at its most.
const DEEPEST: f32 = 0.25;
/// The wind in the chest and its trunks, heard while keys are down (against a
/// pipe), and where its top falls away (Hz); a key's action as it goes down and
/// comes up, and how fast that dies (s).
const BREATH: (f32, f32) = (0.018, 900.0);
const ACTION: (f32, f32) = (1.3, 0.015);
/// How unsteady a bellows' wind is (a share of it, on the mean), and how fast it
/// wanders (Hz): a held pipe wavers by a tenth or two of a decibel.
const GUSTS: (f32, f32) = (0.012, 4.0);
/// Seconds a stop takes to come on or go.
const SLIDES: f32 = 0.03;

/// A pipe organ with some stops drawn: pipes for ten notes at once, on
/// one wind. Mono; nothing allocates after [`Organ::new`].
#[derive(Clone, Debug)]
pub struct Organ {
    registration: Registration,
    rate: f32,
    pipes: Vec<Pipe>,
    /// The pipes that sound, and whether that is to be looked up again.
    live: Vec<u16>,
    stirred: bool,
    looked: u32,
    clock: u64,
    /// The wind in the chest, as a share of the bellows' (1 with nothing
    /// sounding); what the pipes draw of it; what the reservoir's
    /// regulator gives over the duct's own; the wind the pipes are in
    /// tune on (the chest's, followed slowly).
    wind: f32,
    drawn: f32,
    gives: f32,
    tuned: f32,
    /// The tremulant's turn, how many samples it still rocks and how far
    /// in it has eased; the swell box: how far open, how far it is going
    /// and how fast.
    rocks: f32,
    rocking: u64,
    rocked: f32,
    shut: f32,
    opens: f32,
    boxed: f32,
    /// The samples its shutters are still closing.
    shutting: u64,
    /// How far each stop is drawn (0 in, 1 out: a drawbar's share), in
    /// the registration's order; and every pipe's pitch, as a ratio (a
    /// bend of the wind: two semitones at most each way).
    drawn_out: [f32; STOPS],
    drawn_now: [f32; STOPS],
    slides: f32,
    loft: Loft,
    /// The tremulant and the box as they are on their way.
    deep: f32,
    boxes: f32,
    hiss: White,
    blows: (f32, f32),
    /// The wind's wandering, and the low-pass that slows it with what makes
    /// up for it.
    gust: f32,
    gusts: (f32, f32),
    trunk: f32,
    acts: f32,
    acted: (f32, f32),
    push: f32,
    /// Max simultaneous held notes (for pool stealing) and steals since
    /// last read.
    hand: usize,
    steals: u32,
    /// One-pole coefficient for per-pipe tilt at 1500 Hz.
    tilt_a: f32,
}

/// The pitch a pipe asked to sound `hz` sounds: itself, or as many
/// octaves under as bring it to where a pipe can be made: under the
/// highest pipe there is, and long enough for its wave at this rate
/// (seven samples down and back; a stopped pipe is half as long for
/// its note, so a quarter of its period).
pub(crate) fn pitch(hz: f32, kind: Kind, rate: f32) -> f32 {
    // (A reed's tongue and its two tubes need more of them to be in tune.)
    let shortest = match kind {
        Kind::Stopped => 14.0,
        Kind::Open => 7.0,
        Kind::Reed => 18.0,
    };
    let top = TOP.min(rate / shortest);
    let mut hz = hz;
    while hz > top {
        hz *= 0.5;
    }
    hz
}

/// How long (s) the jet of a pipe sounding `hz` takes to form: longer
/// for a larger pipe.
fn forming(hz: f32) -> f32 {
    (FORMING * (262.0 / hz.max(1.0)).sqrt()).clamp(0.006, 0.03)
}

/// What a note asks (semitones, a factor, a tilt) as its pipes take it: a pitch
/// ratio, a level and a tilt.
fn expression((pitch, gain, timbre): (f32, f32, f32)) -> (f32, f32, f32) {
    let to = |x: f32, lo: f32, hi: f32, or: f32| {
        if x.is_finite() { x.clamp(lo, hi) } else { or }
    };
    let p = to(pitch, -2.0, 2.0, 0.0);
    (
        if p == 0.0 { 1.0 } else { 2f32.powf(p / 12.0) },
        to(gain, 0.0, 16.0, 1.0),
        to(timbre, -1.0, 1.0, 0.0),
    )
}

/// A number from 0 to 1 that is a pipe's own: by its stop and its note.
fn own(stop: usize, note: f32, which: u32) -> f32 {
    tube::own(stop as u32, (note * 4.0) as i32 as u32, which)
}

impl Organ {
    pub fn new(rate: f32, registration: Registration) -> Organ {
        Organ::keyed(rate, registration, NOTES)
    }

    /// An organ sized for at least `notes` simultaneous keys (`hand`).
    /// Nothing allocates after this.
    pub fn keyed(rate: f32, registration: Registration, notes: usize) -> Organ {
        let rate = tube::rate(rate);
        let hand = notes.max(1);
        let longest = registration
            .stops
            .iter()
            .map(|s| s.feet)
            .fold(8.0, f32::max);
        let lowest = crate::hz(registration.low) * 8.0 / longest;
        let count = (registration.stops.len() * hand.max(NOTES)).max(1);
        let mut drawn_out = [1.0; STOPS];
        for (d, stop) in drawn_out.iter_mut().zip(registration.stops) {
            *d = stop.drawn;
        }
        let slow = pole(rate, GUSTS.1);
        Organ {
            registration,
            rate,
            pipes: (0..count).map(|_| Pipe::new(rate, lowest)).collect(),
            live: Vec::with_capacity(count),
            stirred: false,
            looked: 0,
            clock: 0,
            wind: 1.0,
            drawn: 0.0,
            gives: 0.0,
            tuned: 1.0,
            rocks: 0.0,
            rocking: 0,
            rocked: 0.0,
            shut: 0.0,
            opens: 0.0,
            boxed: 0.0,
            shutting: 0,
            drawn_out,
            drawn_now: drawn_out,
            slides: crate::coef(rate, SLIDES / 3.0),
            loft: Loft::PLAIN,
            deep: 0.0,
            boxes: 0.0,
            hiss: White::new(0x0461),
            blows: (0.0, 0.0),
            gust: 0.0,
            // (The white is even from -1 to 1, so its low-pass has a mean
            // swing of the root of a sixth of the pole.)
            gusts: (slow, GUSTS.0 / (slow / 6.0).sqrt()),
            trunk: pole(rate, BREATH.1),
            acts: (-1.0 / (ACTION.1 * rate)).exp(),
            acted: (0.0, 0.0),
            push: 1.0,
            hand,
            steals: 0,
            tilt_a: pole(rate, 1_500.0),
        }
    }

    /// Sets the whole organ, sounding or not.
    pub fn loft(&mut self, loft: Loft) {
        self.loft = loft.held();
    }

    /// Each stop drawn as far as `levels` says (0 .. 1, the registration's
    /// order; one past its stops does nothing), from this sample.
    pub fn draw(&mut self, levels: &[f32]) {
        for (d, l) in self.drawn_out.iter_mut().zip(levels) {
            *d = if l.is_finite() {
                l.clamp(0.0, 1.0)
            } else {
                1.0
            };
        }
        // (With nothing sounding there is no way to go.)
        if !self.pipes.iter().any(Pipe::sounds) {
            self.drawn_now = self.drawn_out;
        }
    }

    /// Every pipe's pitch `ratio` times its key's (held to two semitones
    /// each way: a pipe bends no further than its wind bends it).
    pub fn bend(&mut self, ratio: f32) {
        self.push = if ratio.is_finite() {
            ratio.clamp(0.89, 1.123)
        } else {
            1.0
        };
    }

    /// Every key it holds let go now.
    pub fn let_go(&mut self) {
        for p in self.pipes.iter_mut().filter(|p| p.hold > 0) {
            p.hold = 1;
            p.owner = None;
            p.tremulant = false;
        }
    }

    /// Releases the key owned by `owner`, letting its pallet close while
    /// other held keys keep speaking. Returns true if found.
    pub fn release_note(&mut self, owner: u64) -> bool {
        let mut found = false;
        for p in self.pipes.iter_mut() {
            if p.owner == Some(owner) {
                p.owner = None;
                p.hold = 0;
                p.tremulant = false;
                found = true;
            }
        }
        if found {
            self.acted.0 = self.acted.0.max(0.6 * ACTION.0 * self.loft.knock);
        }
        found
    }

    /// Per-note expression for the pipes owned by `owner`: pitch bend in
    /// semitones (-2..2), linear level factor, and tilt timbre (-1..1).
    pub fn express_note(&mut self, owner: u64, pitch: f32, gain: f32, timbre: f32) {
        let (push, gain, timbre) = expression((pitch, gain, timbre));
        for pipe in self.pipes.iter_mut() {
            if pipe.owner == Some(owner) {
                pipe.push = push;
                pipe.gain = gain;
                pipe.timbre = timbre;
            }
        }
    }

    /// Calls `f` for each distinct currently held note owner, in pipe order,
    /// and applies the returned `(pitch_semitones, gain, timbre)`.
    pub fn express_held(&mut self, mut f: impl FnMut(u64) -> (f32, f32, f32)) {
        // (Every key has a pipe a stop, next to one another or not: what each
        // owner says is asked once and kept while its pipes are gone through.)
        const KEPT: usize = 32;
        let mut kept = [(0u64, (1.0f32, 1.0f32, 0.0f32)); KEPT];
        let mut many = 0;
        self.look();
        for at in &self.live {
            let Some(pipe) = self.pipes.get_mut(usize::from(*at)) else {
                continue;
            };
            let Some(owner) = pipe.owner else {
                continue;
            };
            let asked = kept.iter().take(many).find(|k| k.0 == owner).map(|k| k.1);
            let (push, gain, timbre) = asked.unwrap_or_else(|| {
                let said = expression(f(owner));
                if let Some(slot) = kept.get_mut(many) {
                    *slot = (owner, said);
                    many += 1;
                }
                said
            });
            (pipe.push, pipe.gain, pipe.timbre) = (push, gain, timbre);
        }
    }

    /// Finds the pipes that sound, if any may have begun.
    fn look(&mut self) {
        if !self.stirred {
            return;
        }
        (self.stirred, self.looked) = (false, 0);
        self.live.clear();
        for (k, p) in self.pipes.iter().enumerate() {
            if let Some(k) = u16::try_from(k).ok().filter(|_| p.sounds()) {
                self.live.push(k);
            }
        }
    }

    /// Steals counted since the last call.
    pub fn steals(&mut self) -> u32 {
        std::mem::take(&mut self.steals)
    }

    /// Whether every pipe is silent and no key is held.
    pub fn quiet(&self) -> bool {
        !self.stirred
            && self.live.is_empty()
            && self.rocking == 0
            && self.rocked < 1e-4
            && self.boxed.abs() < 1e-5
            && self.blows.0 < 1e-4
            && self.acted.0 < 1e-4
    }

    pub fn registration(&self) -> &Registration {
        &self.registration
    }

    /// The pipe of `rank` that sounds `hz`, voiced: stop `stop`'s pipe
    /// for key `note`.
    fn voiced(&self, rank: &Rank, hz: f32, stop: usize, note: f32) -> Voiced {
        let rate = self.rate;
        if rank.kind == Kind::Reed {
            return self.reed(rank, hz, stop, note);
        }
        // (No two pipes alike: a few cents, a little in the voicing and
        // in how fast the wind arrives.)
        // (Pipes that sound one pitch are tuned to each other, whatever
        // stops they are of: a cent either way is between pitches.)
        let sounds = (69.0 + 12.0 * (hz / 440.0).log2()).round();
        let hz = hz * (1.0 + 0.0006 * (2.0 * own(0, sounds, 1) - 1.0));
        let w = TAU * hz / rate;
        let stopped = rank.kind == Kind::Stopped;
        let radius = 0.5 * rank.wide * (EIGHT / hz).powf(0.75);
        // (A stopped pipe is half as long for its note.)
        let long = if stopped { 0.5 * C / hz } else { C / hz };
        let lost = tube::walls(hz, radius, long).clamp(0.5, 0.999);
        let walls = pole(rate, 16.0 * hz);
        let (late, left) = lag(walls, w);
        // The ends: what a wave of the size of the pipe's width and over
        // gets out of.
        let corner = 0.6 * C / (TAU * radius);
        let (top, lips) = (pole(rate, corner), pole(rate, 1.5 * corner));
        let (held, turned) = if stopped { (0.0, 1.0) } else { lag(top, w) };
        let (at_lip, at_lips) = lag(lips, w);
        // (What a pipe gives the air of a wave, a round trip: a stopped
        // pipe as much from its one mouth as an open one from its mouth
        // and its top. It is what makes a pipe speak in ten periods and
        // not in fifty.)
        let ends = 0.92;
        let kept = (ends * lost / left.max(1e-3)).min(0.999);
        let comes_back = (lost * ends * turned).clamp(0.05, 0.999);
        let turns = if stopped { PI } else { TAU };
        let round = ((turns - late - held - at_lip) / w).max(4.0);
        // (The jet's push is the air's swing summed, twice over: a
        // quarter of a period behind it, and little of what is higher.)
        let sums = pole(rate, hz);
        let (behind, summed) = lag(sums, w);
        let cut = pole(rate, rank.cut.max(0.5) * hz);
        let (smooth, smoothed) = lag(cut, w);
        let (behind, summed) = (2.0 * behind + smooth, summed * summed * smoothed);
        let least = (1.0 / comes_back - at_lips) / summed.max(1e-3);
        let thrown = rank.thrown * (1.0 + 0.08 * (2.0 * own(stop, note, 2) - 1.0));
        let speaks = 0.004 * (EIGHT * 4.0 / hz).sqrt() * (1.0 + 0.5 * own(stop, note, 3));
        Voiced {
            stopped,
            hz,
            round,
            walls,
            kept,
            top,
            lips,
            sums,
            cross: ((PI - behind) / w - 1.0).max(1.0),
            // (How fast the share of the jet that goes in changes with
            // a push, where it is aimed: the push that is the least a
            // pipe speaks from is said against that.)
            near: thrown * least / ((soft(rank.aimed + 0.01) - soft(rank.aimed - 0.01)) / 0.02),
            rests: soft(rank.aimed),
            aimed: rank.aimed,
            noise: rank.noise,
            cut,
            speaks: crate::coef(rate, speaks),
            settles: 1.0 - (-hz / (3.0 * rate)).exp(),
            forms: (-1.0 / (forming(hz) * rate)).exp(),
            reed: false,
            stub: 1,
            tongue: 0.1,
            dies: 0.1,
            // (A large pipe takes more wind than a small one.)
            draws: 0.1 * (2.0 * EIGHT / hz).sqrt(),
            // (What a listener gets: every pipe as near as lets as much
            // of it out of its mouth as of any other: a mouth lets out
            // what is over its corner, and there is less in a pipe the
            // more it loses.)
            // A voicer then makes the rank even by ear, a little louder
            // over middle C: found by measuring its notes.
            level: rank.gain * thrown * least * (1.5 * corner).hypot(hz) / hz
                * (hz / 262.0).max(1.0).powf(0.35),
            far: pole(rate, rank.far * hz),
        }
    }

    /// A reed pipe of `rank` that sounds `hz`, voiced.
    fn reed(&self, rank: &Rank, hz: f32, stop: usize, note: f32) -> Voiced {
        let rate = self.rate;
        let sounds = (69.0 + 12.0 * (hz / 440.0).log2()).round();
        let hz = hz * (1.0 + 0.0006 * (2.0 * own(0, sounds, 1) - 1.0));
        let w = TAU * hz / rate;
        let radius = 0.5 * rank.wide * (EIGHT / hz).powf(0.75);
        let long = C / hz;
        let lost = tube::walls(hz, radius, long).clamp(0.5, 0.999);
        let walls = pole(rate, 16.0 * hz);
        let (late, left) = lag(walls, w);
        let corner = 0.6 * C / (TAU * radius);
        let top = pole(rate, corner);
        let (held, _) = lag(top, w);
        // (The cone lacks a tenth of itself at its tip: the stub.)
        let whole = (TAU - late - held) / w;
        let stub = ((0.1 * whole).round() as usize).max(1);
        let speaks = 0.004 * (EIGHT * 4.0 / hz).sqrt() * (1.0 + 0.5 * own(stop, note, 3));
        Voiced {
            stopped: false,
            hz,
            round: (whole - stub as f32).max(4.0),
            walls,
            kept: (0.95 * lost / left.max(1e-3)).min(0.999),
            top,
            lips: 1.0,
            sums: 1.0,
            cross: 1.0,
            near: rank.thrown * (1.0 + 0.08 * (2.0 * own(stop, note, 2) - 1.0)),
            aimed: rank.aimed,
            rests: 0.0,
            noise: rank.noise,
            cut: 1.0,
            speaks: crate::coef(rate, speaks),
            settles: 1.0,
            forms: (-1.0 / (forming(hz) * rate)).exp(),
            reed: true,
            stub,
            tongue: w,
            dies: 1.0 / rank.cut.max(0.5),
            draws: 0.1 * (2.0 * EIGHT / hz).sqrt(),
            level: rank.gain * (corner.hypot(hz) / hz) * (hz / 262.0).max(1.0).powf(0.35),
            far: pole(rate, rank.far * hz),
        }
    }

    /// A key of `hz` (none out of the keys' compass) held `hold`
    /// samples, with `touch`: every stop that is drawn gives it a pipe.
    /// A key played again while it sounds is the same pipes.
    pub fn play(&mut self, touch: Press, hz: f32, hold: u64) {
        self.play_from(touch, hz, (hold, 0, 0));
    }

    /// [`Organ::play`] with the gate and the gesture apart: `(hold, span,
    /// age)`: the key held `hold` samples (or until [`Organ::let_go`]), its
    /// gesture (a swell's opening) written `span` long (0: the hold), and
    /// entered `age` samples in (a seek: the pallet open, the pipe
    /// speaking, the box as far open as it would be by then).
    pub fn play_from(&mut self, touch: Press, hz: f32, gate: (u64, u64, u64)) {
        self.play_owned(touch, hz, gate, None, (1.0, 0.0, 0.0));
    }

    /// [`Organ::play_from`] with a note occurrence owner and initial
    /// expression `(gain, timbre, pitch_semitones)`.
    pub fn play_owned(
        &mut self,
        touch: Press,
        hz: f32,
        (hold, span, age): (u64, u64, u64),
        owner: Option<u64>,
        (gain, timbre, pitch_semi): (f32, f32, f32),
    ) {
        // An organ plays its keys: a pitch is played on the key
        // nearest it, at that key's own pitch ([`Registration::key`]).
        let Some(key) = self.registration.key(hz) else {
            return;
        };
        let hz = crate::hz(key);
        self.clock += 1;
        self.stirred = true;
        let rate = self.rate;
        let hold = match touch {
            Press::Staccato => hold.min((0.09 * rate) as u64),
            _ => hold,
        }
        .max(1);
        let tremulant = touch == Press::Tremulant;
        if tremulant && owner.is_none() {
            self.rocking = self.rocking.max(hold);
        }
        let (pipe_push, pipe_gain, pipe_timbre) = expression((pitch_semi, gain, timbre));
        if !self.pipes.is_empty() && !self.registration.stops.is_empty() {
            self.acted.0 = self.acted.0.max(ACTION.0 * self.loft.knock);
        }
        // Enforce pool limit across distinct held owners on other keys.
        if owner.is_some() {
            loop {
                let mut distinct = 0usize;
                let mut oldest: Option<(u64, u64)> = None;
                for i in 0..self.pipes.len() {
                    let Some(p) = self.pipes.get(i) else {
                        continue;
                    };
                    let Some(o) = p.owner.filter(|_| p.hold > 0 && p.key != key) else {
                        continue;
                    };
                    let seen = self.pipes.get(..i).is_some_and(|pre| {
                        pre.iter()
                            .any(|q| q.owner == Some(o) && q.hold > 0 && q.key != key)
                    });
                    if !seen {
                        distinct += 1;
                        if oldest.is_none_or(|(a, _)| p.age < a) {
                            oldest = Some((p.age, o));
                        }
                    }
                }
                if distinct < self.hand {
                    break;
                }
                let Some((_, victim)) = oldest else {
                    break;
                };
                let sounding = self
                    .pipes
                    .iter()
                    .any(|p| p.owner == Some(victim) && p.sounds());
                if sounding {
                    self.steals = self.steals.saturating_add(1);
                }
                self.release_note(victim);
            }
        }
        if touch == Press::Swell {
            // The box is shut for the note's start and open two thirds
            // through it. Shutters take a moment (`SHUTTERS`): with
            // other notes sounding they close at that speed, from
            // wherever they are; with nothing sounding the box is shut
            // already.
            let shutters = (SHUTTERS * rate) as u64;
            if self.pipes.iter().any(Pipe::sounds) {
                self.shutting = shutters;
            } else {
                (self.shut, self.shutting) = (1.0, 0);
            }
            let gesture = if span > 0 { span } else { hold };
            let opening = (0.67 * gesture as f32 - self.shutting as f32).max(shutters as f32);
            self.opens = 1.0 / opening;
            if age > 0 {
                self.shutting = 0;
                self.shut = (1.0 - age as f32 * self.opens).max(0.0);
            }
        }
        // The finger lifts ahead of the note's written end, as an
        // organist's does to be on the next note in time: so a note
        // that follows on the same key finds its pipes' wind off, and
        // speaks again on its beat. One finger for all the key's
        // pipes: up for six periods of the largest of them (a twentieth
        // to a fifth of a second), and never more than a quarter of the
        // note. (A short note is let go as it is.)
        let drawn = self.registration.stops.iter().zip(self.drawn_out);
        let feet = drawn.filter(|(_, d)| *d > 0.0).map(|(s, _)| s.feet);
        let lowest = hz * 8.0 / feet.fold(0.25, f32::max);
        let lift = (6.0 * rate / lowest).clamp(0.05 * rate, 0.2 * rate) as u64;
        let hold = match touch {
            Press::Staccato => hold,
            _ => hold - lift.min(hold / 4),
        }
        .max(1);
        for (k, stop) in self.registration.stops.iter().enumerate() {
            let sounds = pitch(hz * 8.0 / stop.feet.max(0.25), stop.rank.kind, rate);
            let voiced = self.voiced(&stop.rank, sounds, k, key);
            let seed = (own(k, key, 4) * 16_777_216.0) as u32;
            let clock = self.clock;
            let same = |p: &Pipe| p.key == key && p.stop == k && p.age > 0;
            // The key's own pipe; else one that does not sound; else,
            // of those whose keys are up and that still ring, the one
            // let go longest ago; a pipe whose key is down only when
            // every pipe's is (the key held longest).
            let pipe = match self.pipes.iter_mut().find(|p| same(p)) {
                Some(pipe) => Some(pipe),
                None => self
                    .pipes
                    .iter_mut()
                    .min_by_key(|p| (p.hold > 0, p.sounds(), p.age)),
            };
            let Some(p) = pipe else {
                return;
            };
            if same(p) && p.sounds() {
                // The key again while its pipe sounds. Still down (a
                // note over a note): it stays down until the last note
                // on it ends, and nothing is heard of the second
                // press. Up already: the wind comes on again, and the
                // pipe speaks.
                p.hold = if owner.is_some() {
                    hold
                } else {
                    p.hold.max(hold)
                };
                p.age = clock;
                p.owner = owner;
                p.gain = pipe_gain;
                p.push = pipe_push;
                p.timbre = pipe_timbre;
                p.tremulant = tremulant;
                continue;
            }
            p.tube.clear();
            p.jet.clear();
            (p.wall, p.far, p.lip, p.lean, p.follow, p.valve) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            (p.swing, p.swung, p.steady, p.edge) = (0.0, 0.0, 0.0, 0.0);
            (p.off, p.moves, p.wire) = (1.0, 0.0, 0.0);
            (p.last, p.since) = (0.0, 0.0);
            p.tunes = TUNES;
            p.forming = 1.0;
            p.noise = White::new(seed);
            p.ear = Biquad::bandpass(rate, voiced.hz, 4.0);
            p.voiced = voiced;
            (p.key, p.stop) = (key, k);
            p.hold = hold;
            p.age = clock;
            p.owner = owner;
            p.gain = pipe_gain;
            p.push = pipe_push;
            p.timbre = pipe_timbre;
            (p.tilt_lp, p.heard) = (0.0, 0.0);
            p.tremulant = tremulant;
            p.asleep = false;
            if age > 0 {
                // (Entered late: the pallet is open and the pipe speaks.)
                p.valve = 1.0;
            }
        }
    }

    /// How long the pipe of stop `stop` is for key `note` (MIDI): the
    /// samples a wave takes down it and back.
    #[cfg(test)]
    pub(crate) fn length(&self, stop: usize, note: f32) -> f32 {
        let Some(drawn) = self.registration.stops.get(stop) else {
            return 0.0;
        };
        let hz = pitch(
            crate::hz(note) * 8.0 / drawn.feet,
            drawn.rank.kind,
            self.rate,
        );
        self.voiced(&drawn.rank, hz, stop, note).round
    }

    /// Every key is let go.
    pub fn choke(&mut self) {
        for p in &mut self.pipes {
            p.hold = 0;
            p.owner = None;
            p.tremulant = false;
        }
        self.rocking = 0;
        // (And the box is open: what is played next is not in a swell
        // that was left.)
        (self.shut, self.shutting) = (0.0, 0);
    }

    /// The wind in the chest, as a share of the bellows'.
    pub fn wind(&self) -> f32 {
        self.wind
    }

    /// One sample.
    pub fn run(&mut self) -> f32 {
        let rate = self.rate;
        // (Those that fell silent are let go of now and then.)
        self.looked += 1;
        self.stirred |= self.looked >= 256;
        self.look();
        // The wind: the reservoir fills the chest through a duct, its
        // regulator giving more the longer the chest lacks wind, and
        // every open pipe draws on it.
        let short = 1.0 - self.wind;
        let fills = FEEDS * short + self.gives - self.drawn * self.wind.max(0.0).sqrt();
        self.wind = (self.wind + fills / rate).clamp(0.0, 1.0);
        self.gives = kept(self.gives + (REGULATES * short - SETTLES * self.gives) / rate);
        if !(self.wind.is_finite() && self.gives.is_finite()) {
            (self.wind, self.gives) = (1.0, 0.0);
        }
        // (The pipes are tuned on the wind they have: a chord held long
        // is in tune on it, and what moves the pitch is the wind
        // dropping under that.)
        self.tuned += (self.wind - self.tuned) / (TUNED * rate);
        let sag = self.loft.sag;
        let flat = SAGS * (sag * (self.tuned - self.wind) - HOLDS).max(0.0);
        let mut wind = (1.0 - sag * (1.0 - self.wind)).clamp(0.3, 1.0);
        // (No bellows is quite steady.)
        let white = self.hiss.sample();
        self.gust += self.gusts.0 * (white - self.gust);
        wind *= 1.0 + self.loft.air * self.gusts.1 * self.gust;
        // (The tremulant eases in while it rocks, and out after.)
        let shaken = |at: &u16| {
            let pipe = self.pipes.get(usize::from(*at));
            pipe.is_some_and(|p| p.hold > 0 && p.tremulant)
        };
        let rocks = if self.rocking > 0 || self.live.iter().any(shaken) {
            1.0
        } else {
            0.0
        };
        self.rocking = self.rocking.saturating_sub(1);
        self.rocked = kept(self.rocked + (rocks - self.rocked) / (EASES * rate));
        self.deep = kept(self.deep + (DEEPEST * self.loft.tremulant - self.deep) / (EASES * rate));
        let rocked = (TREMULANT.0 * self.rocked).max(self.deep);
        if rocked > 1e-5 {
            self.rocks = (self.rocks + TREMULANT.1 * self.loft.speed / rate).fract();
            wind *= 1.0 + rocked * sin_turns(self.rocks);
        }
        let mut out = 0.0;
        let mut drawn = 0.0;
        let push = self.push;
        let tilt_a = self.tilt_a;
        for (now, to) in self.drawn_now.iter_mut().zip(self.drawn_out) {
            if *now != to {
                *now += self.slides * (to - *now);
                if (*now - to).abs() < 1e-4 {
                    *now = to;
                }
            }
        }
        let how = (self.loft.chiff, self.loft.air);
        let mut keys = false;
        for at in &self.live {
            let Some(p) = self.pipes.get_mut(usize::from(*at)).filter(|p| p.sounds()) else {
                continue;
            };
            keys |= p.hold > 0;
            let stop = self.drawn_now.get(p.stop).copied().unwrap_or(1.0);
            // (A stop that is in has no wind on its pipes.)
            if stop <= 0.0 {
                p.sleeps();
                continue;
            }
            p.wakes();
            let y = p.run(rate, wind, flat, push * p.push, how) * stop;
            p.heard = kept(p.heard + p.voiced.far * (y - p.heard));
            let mut y = p.heard;
            p.tilt_lp = kept(p.tilt_lp + tilt_a * (y - p.tilt_lp));
            if p.timbre != 0.0 {
                y = p.tilt_lp + (1.0 + p.timbre) * (y - p.tilt_lp);
            }
            out += y * p.gain;
            drawn += p.valve * p.voiced.draws;
        }
        self.drawn = drawn;
        // The wind in the trunks while a key is down, and the action.
        let blows = if keys { BREATH.0 * self.loft.air } else { 0.0 };
        let ease = if keys { EASES } else { 0.03 };
        self.blows.0 = kept(self.blows.0 + (blows - self.blows.0) / (ease * rate));
        self.acted.1 += 0.05 * (self.acted.0 - self.acted.1);
        self.acted.0 *= self.acts;
        if self.acted.0 < 1e-6 {
            self.acted = (0.0, 0.0);
        }
        let noise = white * (self.blows.0 + self.acted.1);
        self.blows.1 = kept(self.blows.1 + self.trunk * (noise - self.blows.1));
        let out = self.registration.gain * (out + self.blows.1);
        // The swell box: shut, a quarter of the sound and none of its
        // top gets out.
        if self.shutting > 0 {
            self.shutting -= 1;
            self.shut = (self.shut + 1.0 / (SHUTTERS * rate)).min(1.0);
        } else {
            self.shut = (self.shut - self.opens).max(0.0);
        }
        self.boxes += ((1.0 - self.loft.swell) - self.boxes) / (SHUTTERS * rate);
        if self.boxes < 1e-5 {
            self.boxes = 0.0;
        }
        let shut = self.shut.max(self.boxes);
        if shut > 0.0 {
            let corner = 250.0 + 1500.0 * (1.0 - shut) + 18_000.0 * (1.0 - shut).powi(4);
            self.boxed = kept(self.boxed + pole(rate, corner) * (out - self.boxed));
            return (1.0 - 0.75 * shut) * self.boxed;
        }
        self.boxed = out;
        out
    }
}
crate::restore_fields!(Organ {
    registration,
    rate,
    pipes,
    live,
    stirred,
    looked,
    clock,
    wind,
    drawn,
    gives,
    tuned,
    rocks,
    rocking,
    rocked,
    shut,
    opens,
    boxed,
    shutting,
    drawn_out,
    drawn_now,
    slides,
    loft,
    deep,
    boxes,
    hiss,
    blows,
    gust,
    gusts,
    trunk,
    acts,
    acted,
    push,
    hand,
    steals,
    tilt_a
});
crate::restore_fields!(Pipe {
    tube,
    jet,
    voiced,
    wall,
    far,
    lip,
    swing,
    swung,
    steady,
    edge,
    off,
    moves,
    wire,
    ear,
    lean,
    last,
    since,
    tunes,
    valve,
    forming,
    hold,
    follow,
    noise,
    age,
    key,
    stop,
    owner,
    gain,
    push,
    timbre,
    tilt_lp,
    tremulant,
    asleep,
    heard
});
crate::restore_copy!(Registration, Loft);
crate::restore_copy!(Voiced);
