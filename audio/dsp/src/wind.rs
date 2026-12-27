//! Woodwinds: a reed or a jet of air on a tube with tone holes. One tube,
//! two ways of sounding it, six instruments (clarinet, oboe, a bagpipe's
//! chanter; flute, bansuri, ney).
//!
//! The tube carries a wave out and a wave back. Its far end is the first
//! open tone hole: the row of open holes after it sends long waves back
//! upside down and lets out what is over its cutoff (Benade), and what
//! is let out is what is heard. A register hole, a small vent part way
//! down, takes a share of whatever pressure there is at it: the tube's
//! lowest resonance, which has pressure there, is spoilt, and the tube
//! speaks on the next that has none there.
//!
//! A reed is a valve that the mouth's pressure pushes shut. The air
//! through it is its opening times the speed the pressure across it
//! gives the air (Bernoulli), nothing when it is shut, and the reed
//! follows the pressure all but at once (its own resonance is far over
//! the note). That flow is solved every sample against the wave coming
//! back up the tube (McIntyre, Schumacher and Woodhouse 1983). On a
//! cylinder (a clarinet), shut at the reed and open at the holes, only
//! the odd harmonics have a resonance, and the next register is a
//! twelfth up. To its reed, a cone cut short (an oboe, a chanter) is a
//! long tube and a short one side by side, the short one as long as the
//! tip the cone lacks (Dalmont, Gilbert and Kergomard): every harmonic
//! has a resonance, and the next register is an octave up. On a cone
//! the reed is to the tube what a bow is to a string: it speaks the
//! tube's first resonance only in a band of openings, and the player's
//! lips hold it there for each note and breath.
//!
//! A flute is a jet of air blown across a hole at an edge. The tube's
//! air moving in and out of the hole pushes the jet aside where it
//! leaves the lips, by how far that air has swung; the push rides the
//! jet to the edge (a delay: the time the jet takes to cross, which the
//! player sets for the note by how hard and from how far it blows), and
//! there the jet goes into the tube or past it by how far aside it is,
//! no further than it is wide. Where it is aimed, off the middle of the
//! edge, is the player's (a number of the patch, not worked out). What
//! pushes it has the tube's steady drift of air in it as well as its
//! swinging (the push is the returning wave summed, nothing taken out),
//! and the jet sends a steady share of itself into the tube that comes
//! back as such a drift: so it sits longer on one side than the other,
//! which is the even harmonics. That drives a tube open at both
//! ends: every harmonic. An upper register is the tube of a lower note
//! with a hole opened as a vent and the jet set for the upper one. The
//! breath's noise is the jet's own (Fletcher and Rossing; Coltman; Cook
//! 1992).
//!
//! The player sets the softest breath from each note's own tube: a
//! little over the least that sounds it, worked out from what the tube,
//! its holes and its vent lose of a wave (a jet's distance from the
//! edge the same way). A tongued note starts with a push, the breath
//! held up behind the tongue. The ear trims the tube until the note is
//! in tune, and every note is brought as near as lets as much of it out
//! as of the middle note of the range. Louder is brighter: a reed blown
//! harder beats (it is shut for part of each period); a jet blown
//! harder is thrown further across the edge. Vibrato is the breath's
//! pressure rocking, in a note that is sung.
//!
//! Shared with the brass ([`crate::brass`]): the method (a valve solved
//! each sample against the wave that comes back, a player who sets
//! mouth and tube for each note from the tube's own losses, an ear that
//! trims it, a line evened by what the far end lets out, strokes as a
//! player's breath) and what a tube of air is (`tube`: the
//! speed of sound, the walls' losses, the players). Not the tube
//! itself: a brass tube ends in a flare whose reflection is worked out
//! slice by slice and its wave steepens on the way; a woodwind's ends
//! in a row of holes, is cut in two at a vent, and its wave does not
//! steepen.
//!
//! Not in the model: the reed's own resonance as more than a lag, the
//! bell of a clarinet or an oboe (their lowest notes end at holes like
//! the rest), each closed hole's own small volume, cross-fingerings (a
//! note is one length of tube), a clarinet's third register (it ends
//! at B flat 5), what a flute's mouth hole lets out beside its tone
//! holes, a flute's second octave on the jet alone (a vent is opened
//! for every note of it, as a player does for two), a chanter's
//! drones, the mouth and throat of the player. A free reed (a
//! harmonica's, which swings through a slot and has no tube to speak
//! of) is not a woodwind of this kind and is not here.

use crate::blown::{self, Blower, Lungs, VIBRATO};
use crate::filter::Biquad;
use crate::held;
use crate::noise::White;
use crate::part::Part as _;
use crate::ring::Ring;
use crate::smooth::coef;
use crate::tube::{self, Breath, C, lag, pole};

use std::f32::consts::TAU;
use std::ops::{Deref, DerefMut};

/// How soon a player who comes to a note from under it is there (s).
const NODS: f32 = 0.045;
/// Over what (Hz) a jet's noise dies away: it is heard from one and a half to
/// five kHz, and no hiss over that.
const SOFT: f32 = 6500.0;
/// How far a player's lips drift, as a share of the tube.
const SLIPS: f32 = 0.0012;
/// Where the breath beside a note lies: strongest at 2 kHz, as recorded, and
/// how wide; and over what it dies away twice as fast.
const RUSH: (f32, f32) = (2000.0, 0.6);
const HUSH: f32 = 3000.0;
/// How far the ear trims the tube either way, as a share of its length.
const LEAN: f32 = 0.08;
/// What each vent leaves of a wave a round trip (found by the least
/// breath that sounds a vented clarinet).
const VENTED: f32 = 0.945;
/// The least breath in a mouth that is still blowing: under it there is
/// nothing for a slur to go on from, and a tongued note need not shut
/// it off first.
const BLOWING: f32 = 0.02;

/// What sounds the tube.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mouth {
    /// A reed: how wide it stands open (the flow it lets through at
    /// rest, against what the tube takes: 0.2 a hard, close reed, 0.5 a
    /// soft, open one), and how fast it follows the pressure (Hz). On a
    /// cone the opening is the player's, set for each note and breath:
    /// this times the breath squared, over the square of the share the
    /// stub is of what speaks.
    Reed { open: f32, quick: f32 },
    /// A jet: how far a push throws it across the edge at the softest
    /// breath, as so many times what the tube needs to speak; how far
    /// off the edge's middle it is aimed (which brings in the even
    /// harmonics); and how much of it is noise.
    Jet { thrown: f32, aimed: f32, noise: f32 },
}

/// The shape of the tube.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bore {
    /// A cylinder.
    Cylinder,
    /// A cone cut short: the length of the tip it lacks (m).
    Cone(f32),
}

/// What a player does that the tube does not: how a note is begun, and that
/// nobody is ever quite still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habits {
    /// How late in its force a note's breath grows: the power of the force
    /// it goes by.
    pub late: f32,
    /// How much of its breath a tongued note has at once, and the seconds in
    /// which it is blown up to the rest (at A3: a longer tube's longer).
    pub opens: (f32, f32),
    /// The push that sets the reed going: how far over the least that sounds
    /// (as a share of what is over that), and for how many seconds.
    pub push: (f32, f32),
    /// How uneven the flow through the reed is, and how loud the breath is
    /// beside the note, which it is heard before.
    pub hiss: f32,
    pub air: f32,
    /// How far breath and lips drift.
    pub wanders: f32,
    /// How far under a tongued note its player comes to it from (semitones).
    pub scoop: f32,
    /// How much more of a jet's noise a tongued note begins with, times what it
    /// has: the chiff.
    pub chiff: f32,
}

impl Habits {
    /// Breath let go at once behind the tongue.
    pub const PLAIN: Habits = Habits {
        late: 1.3,
        opens: (1.0, 0.0),
        push: (0.35, 0.03),
        hiss: 0.03,
        air: 0.0,
        wanders: 0.4,
        scoop: 0.15,
        chiff: 0.0,
    };
}

/// What its player does besides the notes, all but the first times his own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turns {
    /// How a note begins: -1 let in softly, 0 the player's own way, 1 as hard
    /// as he can.
    pub attack: f32,
    /// How much air is heard in the note and beside it.
    pub air: f32,
    /// How far breath and lips wander.
    pub unsteady: f32,
    /// How fast vibrato rocks.
    pub rock: f32,
    /// How the lips are set: -1 loose (a reed that stands open, a jet in the
    /// middle of its edge), 0 his own way, 1 firm (a closer, quicker reed; a
    /// jet aimed off the middle, with more of the even harmonics).
    pub lip: f32,
    /// How covered the open holes are: -1 wide open, bright, 1 half covered,
    /// veiled.
    pub covered: f32,
    /// How far from under a note he comes to it, read as it starts.
    pub scoop: f32,
}
crate::restore_copy!(Turns);

/// A woodwind: its tube, its holes and what sounds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    /// The lowest and the highest note it plays (MIDI).
    pub low: f32,
    pub top: f32,
    pub mouth: Mouth,
    pub bore: Bore,
    /// The tube's radius (m): its walls' losses (a cone's as the wide
    /// part of it has them).
    pub radius: f32,
    /// The cutoff of the row of open holes (Hz): what is under it comes
    /// back up the tube, what is over it goes out.
    pub holes: f32,
    /// Its registers after the first: the note (MIDI) each starts over,
    /// and which resonance of the tube it speaks on (2 the second: an
    /// octave on a cone or a flute, a twelfth on a clarinet; 3 the
    /// third). None: `(f32::MAX, 1)`.
    pub registers: [(f32, u8); 2],
    /// The breath for the softest and the hardest note: a reed's as a
    /// share of the way from the least pressure that sounds its tube to
    /// the pressure that shuts it; a jet's as its strength.
    pub breath: (f32, f32),
    /// What an end open to the air keeps of a wave it turns back (the
    /// rest it gives to the air).
    pub ends: f32,
    /// How many harmonics of the note the walls' losses, a round trip,
    /// let through before their low-pass's corner: the more, the brighter
    /// what the tube holds (a flute's and a clarinet's smooth bores the
    /// most).
    pub walls: f32,
    /// What an open register hole leaves of the pressure at it.
    pub vent: f32,
    /// How many periods of the note the breath gathers over as a note
    /// starts (none: as fast as the tongue lets it go).
    pub gathers: f32,
    /// The breath comes from a bag: it does not stop between notes, no
    /// note is tongued, and no note is softer or louder than another.
    pub bag: bool,
    /// What its player does besides the notes.
    pub habits: Habits,
    /// What a listener gets of what the holes let out: set so that a
    /// note is as loud to an ear as a horn's and a fiddle's are (between
    /// the two, read on E4 and E5 at a middling velocity).
    pub gain: f32,
}

impl Patch {
    /// A clarinet in B flat: a single reed on a cylinder. (Its two
    /// registers: the third, over B flat 5, is not in the model.)
    pub const CLARINET: Patch = Patch {
        low: 50.0,
        top: 82.0,
        mouth: Mouth::Reed {
            open: 0.38,
            quick: 5200.0,
        },
        bore: Bore::Cylinder,
        radius: 0.0075,
        holes: 1500.0,
        ends: 0.97,
        walls: 10.0,
        vent: 0.6,
        gathers: 0.0,
        registers: [(70.5, 2), (f32::MAX, 1)],
        breath: (0.06, 0.43),
        bag: false,
        // (Set by Iowa's recorded notes: from D3 to B flat 5 at pp, mf and ff,
        // how dark a soft one is, how long each takes to open, how loud its
        // breath is and how far it wanders.)
        habits: Habits {
            late: 1.0,
            opens: (0.8, 0.04),
            push: (0.2, 0.04),
            hiss: 0.002,
            air: 0.02,
            wanders: 0.7,
            // (Hardly any: longer by a hair as it starts, its reed may squeak.)
            scoop: 0.03,
            chiff: 0.0,
        },
        gain: 1.13,
    };
    /// An oboe: a double reed on a narrow cone.
    pub const OBOE: Patch = Patch {
        low: 58.0,
        top: 86.0,
        mouth: Mouth::Reed {
            open: 0.26,
            quick: 4000.0,
        },
        bore: Bore::Cone(0.08),
        radius: 0.01,
        holes: 1300.0,
        ends: 0.985,
        walls: 6.0,
        vent: 0.3,
        gathers: 20.0,
        registers: [(72.5, 2), (f32::MAX, 1)],
        breath: (0.4, 0.82),
        bag: false,
        habits: Habits {
            air: 0.015,
            ..Habits::PLAIN
        },
        gain: 0.22,
    };
    /// A bagpipe's chanter (a gaida's): a reed on a cone, blown from
    /// the bag. Against an oboe's: a wider cone (less of its tip is
    /// missing), larger holes (more of the note gets out of them) and
    /// the bag's hard, unchanging breath.
    pub const CHANTER: Patch = Patch {
        low: 67.0,
        top: 81.0,
        mouth: Mouth::Reed {
            open: 0.26,
            quick: 4000.0,
        },
        bore: Bore::Cone(0.045),
        radius: 0.012,
        holes: 2200.0,
        ends: 0.985,
        walls: 6.0,
        vent: 0.3,
        gathers: 20.0,
        registers: [(f32::MAX, 1), (f32::MAX, 1)],
        breath: (0.75, 0.75),
        bag: true,
        habits: Habits::PLAIN,
        gain: 0.113,
    };
    /// A concert flute.
    pub const FLUTE: Patch = Patch {
        low: 60.0,
        top: 91.0,
        mouth: Mouth::Jet {
            thrown: 1.8,
            aimed: 0.5,
            noise: 0.07,
        },
        bore: Bore::Cylinder,
        radius: 0.0095,
        holes: 2000.0,
        ends: 0.93,
        walls: 8.0,
        vent: 0.6,
        gathers: 0.0,
        registers: [(73.5, 2), (83.5, 3)],
        breath: (0.5, 1.2),
        bag: false,
        habits: Habits::PLAIN,
        gain: 0.064,
    };
    /// A bansuri: a bamboo flute blown across, six holes under the
    /// fingers.
    pub const BANSURI: Patch = Patch {
        low: 59.0,
        top: 81.0,
        mouth: Mouth::Jet {
            thrown: 1.8,
            aimed: 0.6,
            noise: 0.12,
        },
        bore: Bore::Cylinder,
        radius: 0.009,
        holes: 1600.0,
        ends: 0.93,
        walls: 6.0,
        vent: 0.6,
        gathers: 0.0,
        registers: [(71.5, 2), (f32::MAX, 1)],
        breath: (0.5, 1.15),
        bag: false,
        habits: Habits::PLAIN,
        gain: 0.06,
    };
    /// A ney: a cane flute blown over its rim.
    pub const NEY: Patch = Patch {
        low: 57.0,
        top: 86.0,
        mouth: Mouth::Jet {
            thrown: 1.8,
            aimed: 0.7,
            noise: 0.18,
        },
        bore: Bore::Cylinder,
        radius: 0.008,
        holes: 1500.0,
        ends: 0.93,
        walls: 6.0,
        vent: 0.6,
        gathers: 0.0,
        registers: [(68.5, 2), (80.5, 3)],
        breath: (0.55, 1.15),
        bag: false,
        habits: Habits::PLAIN,
        gain: 0.086,
    };
    /// A shakuhachi (one of 1.8 feet): wide bamboo blown over a slanted edge
    /// at its rim; its player nods up into a note from half a step under it
    /// (meri to kari), and sways.
    pub const SHAKUHACHI: Patch = Patch {
        low: 62.0,
        top: 90.0,
        mouth: Mouth::Jet {
            thrown: 1.8,
            aimed: 0.65,
            noise: 0.16,
        },
        bore: Bore::Cylinder,
        radius: 0.01,
        holes: 1700.0,
        ends: 0.93,
        walls: 6.0,
        vent: 0.6,
        gathers: 0.0,
        registers: [(73.5, 2), (83.5, 3)],
        breath: (0.5, 1.2),
        bag: false,
        habits: Habits {
            wanders: 1.6,
            scoop: 0.9,
            chiff: 0.5,
            ..Habits::PLAIN
        },
        gain: 0.07,
    };

    /// The lowest and the highest note it plays (MIDI).
    pub fn range(&self) -> (f32, f32) {
        (self.low, self.top)
    }

    /// The resonance of the tube a note (MIDI) speaks on: 1 in the
    /// first register.
    pub fn resonance(&self, note: f32) -> u32 {
        let over = self.registers.iter().rev().find(|(from, _)| note > *from);
        over.map_or(1, |(_, which)| u32::from(*which).max(1))
    }

    /// Whether a reed sounds it.
    fn reed(&self) -> bool {
        matches!(self.mouth, Mouth::Reed { .. })
    }
}

/// What the instrument shares across all its players.
#[derive(Clone, Copy)]
struct Shop {
    lungs: Lungs,
    turns: Turns,
    /// The samples a bag goes on sounding a note that is over, for the
    /// next to take it up.
    lingers: u64,
    /// The samples a short note is blown, at the least.
    short: u64,
    /// How fast a nod under a note comes up to it, a sample.
    nods: f32,
    /// The low-pass of the breath beside a note, a sample, and of a jet's noise.
    hush: f32,
    soft: f32,
    /// The holes' low-pass, a sample; the stub of a cone, in samples
    /// both ways.
    holes: f32,
    stub: usize,
    /// A jet's: its mouth hole's low-pass, a sample; where it is aimed
    /// (the share of it that goes into the tube with nothing pushing
    /// it); and the softest breath times how fast that share changes
    /// with a push there.
    lips: f32,
    aimed: f32,
    softest: f32,
}

/// The tube as it is fingered for a note.
#[derive(Clone, Copy)]
struct Tube {
    /// Samples from the mouth to the vent and from the vent to the open
    /// hole (whole), and what is left of the way back (a fraction more
    /// than the way to the vent).
    upper: usize,
    lower: usize,
    reach: f32,
    /// Both ways, in samples.
    round: f32,
    /// The walls' losses a round trip: a low-pass and a share.
    walls: f32,
    kept: f32,
    /// The vent is open, and what it leaves of the pressure at it.
    vented: bool,
    vent: f32,
    /// How wide the reed stands open for this note (on a cone: for a
    /// breath of one).
    gape: f32,
    /// Samples the jet takes to cross, and the least a push must throw
    /// it for the tube to speak (what the tube and its ends lose of a
    /// wave a round trip).
    cross: f32,
    least: f32,
    sums: f32,
    /// What the holes let out of the note, of what reaches them.
    heard: f32,
}

crate::restored! {
    /// One player: a mouth and a tube.
    #[derive(Clone)]
    struct Player {
        blower: Blower,
        /// The wave on its way down from the mouth to the vent and from the
        /// vent to the holes, and on its way back up.
        down: [Ring<f32>; 2],
        up: [Ring<f32>; 2],
        /// A cone's stub, and a jet on its way across.
        stub: Ring<f32>,
        jet: Ring<f32>,
        tube: Tube,
        /// The filters' states: the holes, the walls, the mouth hole's own
        /// end, the reed's lag.
        holes: f32,
        walls: f32,
        lip: f32,
        reed: f32,
        swung: f32,
        /// The pressure in the mouthpiece, and how wide the reed stands
        /// open for the note.
        p: f32,
        gape: f32,
        /// How far under its note it still is (a share of the pitch).
        under: f32,
        /// What is left of its chiff.
        chiff: f32,
        /// The breath beside the note.
        rush: Biquad,
        hush: f32,
        /// A jet's noise, softened twice.
        soft: [f32; 2],
    }
}

impl Deref for Player {
    type Target = Blower;
    fn deref(&self) -> &Blower {
        &self.blower
    }
}

impl DerefMut for Player {
    fn deref_mut(&mut self) -> &mut Blower {
        &mut self.blower
    }
}

impl Player {
    fn new(rate: f32, lowest: f32, seed: u32) -> Player {
        let len = ((1.5 * rate / lowest.max(1.0)) as usize + 16).next_power_of_two();
        let tube = Tube {
            upper: 2,
            lower: 2,
            reach: 2.0,
            round: 8.0,
            walls: 1.0,
            kept: 0.9,
            vented: false,
            vent: 1.0,
            gape: 0.4,
            cross: 4.0,
            least: 0.2,
            sums: 0.1,
            heard: 0.1,
        };
        Player {
            blower: Blower::new(rate, seed),
            down: [Ring::new(len), Ring::new(len)],
            up: [Ring::new(len), Ring::new(len)],
            stub: Ring::new(len),
            jet: Ring::new(len),
            tube,
            holes: 0.0,
            walls: 0.0,
            lip: 0.0,
            reed: 0.0,
            swung: 0.0,
            p: 0.0,
            gape: 0.4,
            under: 0.0,
            chiff: 0.0,
            rush: Biquad::bandpass(rate, RUSH.0, RUSH.1),
            hush: 0.0,
            soft: [0.0; 2],
        }
    }

    /// One sample: what the holes let out.
    fn run(&mut self, shop: &Shop, patch: &Patch) -> f32 {
        let (habits, turns) = (patch.habits, shop.turns);
        let strays = habits.wanders * turns.unsteady;
        let to = self.blower.breathe(&shop.lungs, strays);
        let slip = SLIPS * strays * self.drift[1];
        // The breath as the mouth gives it: rocked by vibrato.
        let rock = 1.0 + self.blower.rocked(&shop.lungs, turns.rock);
        let breath = self.mouth * rock;
        self.under -= self.under * shop.nods;
        self.chiff -= self.chiff * shop.nods;
        let tube = self.tube;
        // The wave coming back up to the mouth, less what the walls took.
        let off = shop.lungs.expression.set + shop.lungs.expression.ratio - 1.0;
        let reach = tube.reach - (self.lean + off + slip - self.under) * tube.round;
        let came = self.up[0].read(reach - 1.0);
        self.walls += tube.walls * (came - self.walls);
        if !self.walls.is_finite() {
            self.walls = 0.0;
        }
        let back = tube.kept * self.walls;
        let hiss = turns.air * self.noise.sample();
        // The mouth: what it sends down the tube for what came back.
        let sent = match (patch.mouth, patch.bore) {
            (Mouth::Reed { quick, .. }, bore) => {
                // A cone's stub, open at its far end, beside the tube.
                let tubes = if matches!(bore, Bore::Cone(_)) {
                    2.0
                } else {
                    1.0
                };
                let stub = if tubes > 1.5 {
                    -patch.ends * self.stub.back(shop.stub.max(1) - 1)
                } else {
                    0.0
                };
                // With no air through the reed the pressure would be
                // `still`; each unit of flow adds `1 / tubes`.
                let still = 2.0 / tubes * (back + stub);
                // The reed's opening: all of it with no pressure across
                // it, none when the pressure that shuts it is across it.
                let gap = (1.0 - self.reed).clamp(0.0, 2.0);
                // (On a cone the lips follow the breath the player is
                // going to, a rocking one too: the reed's opening goes
                // as the breath squared.)
                let lips = if tubes > 1.5 {
                    (rock * to / self.press.max(1e-3)).clamp(0.4, 1.5).powi(2)
                } else {
                    1.0
                };
                let a = self.gape * lips * gap * (1.0 + habits.hiss * hiss) / tubes;
                let across = breath - still;
                let y = 0.5 * ((a * a + 4.0 * across.abs()).sqrt() - a);
                self.p = breath - across.signum() * y * y;
                self.reed += pole(shop.lungs.rate, quick) * ((breath - self.p) - self.reed);
                self.stub.push(self.p - stub);
                self.p - back
            }
            (
                Mouth::Jet {
                    thrown,
                    aimed,
                    noise,
                },
                _,
            ) => {
                // The mouth hole is an open end of its own: long waves
                // turn back upside down, the rest goes out.
                self.lip += shop.lips * (back - self.lip);
                // The push on the jet where it leaves the lips, and that
                // push as it reaches the edge.
                // What pushes it is how far the air has swung, which is
                // the pressure summed: a quarter of a period behind it,
                // and less the higher. (Nothing is taken out of the
                // sum: a steady drift of air in the tube pushes the jet
                // too, so it stays longer on one side than the other,
                // which is the even harmonics.)
                self.swung += tube.sums * (back - self.swung);
                // (Written before it is read: what crossed `whole` samples
                // ago is `whole` back from this one.)
                self.jet.push(self.swung);
                let cross = tube.cross.clamp(1.0, self.jet.len() as f32 - 3.0);
                let whole = cross as usize;
                let part = cross - whole as f32;
                let (near, next) = (self.jet.back(whole), self.jet.back(whole + 1));
                let [once, soft] = &mut self.soft;
                *once += shop.soft * (hiss - *once);
                *soft += shop.soft * (*once - *soft);
                // (More of the breath, and a little of it as it is made.)
                let rough = *soft * (1.0 + self.chiff) + 0.12 * self.chiff * hiss;
                let aside = near + (next - near) * part + noise * breath * rough;
                // Into the tube or past it, no further than it is wide.
                // (The player holds the lips so near the edge that the
                // softest breath throws the jet `thrown` times as far
                // as the tube needs to speak.)
                let near = thrown * tube.least / shop.softest;
                let drive = breath * ((near * aside + aimed).tanh() - shop.aimed);
                self.p = back;
                drive - self.lip
            }
        };
        if !(self.p.is_finite()
            && self.reed.is_finite()
            && self.lip.is_finite()
            && self.swung.is_finite())
        {
            (self.p, self.reed, self.lip, self.swung) = (0.0, 0.0, 0.0, 0.0);
        }
        let window = if self.follow > 0.02 { 0.05 } else { 0.0 };
        self.blower
            .listen(&shop.lungs, self.p, 1.0 - self.under, window, LEAN);
        let sent = if sent.is_finite() { sent } else { 0.0 };
        // Down to the vent; there the two waves meet. An open vent is
        // a small hole the air is dragged through: it takes a share of
        // whatever pressure there is at it, and a resonance that has
        // none there loses nothing.
        let a = self.down[0].back(tube.upper.saturating_sub(1));
        let b = self.up[1].back(tube.lower.saturating_sub(1));
        let both = a + b;
        let here = if tube.vented { tube.vent * both } else { both };
        let (on_down, on_up) = (here - b, here - a);
        // Down to the holes: what comes back, and what goes out.
        let arrived = self.down[1].back(tube.lower.saturating_sub(1));
        self.holes += shop.holes * (arrived - self.holes);
        if !self.holes.is_finite() {
            self.holes = 0.0;
        }
        let returned = -self.holes;
        let ([down, on], [up, back_up]) = (&mut self.down, &mut self.up);
        for (line, value) in [
            (down, sent),
            (on, on_down),
            (back_up, returned),
            (up, on_up),
        ] {
            line.push(if value.is_finite() { value } else { 0.0 });
        }
        let sound = self.p.abs().max(arrived.abs());
        self.passes(sound);
        let heard = self.level * (arrived + returned);
        if habits.air <= 0.0 {
            return heard;
        }
        // (Beside the note, not through it: heard as soon as there is breath,
        // before the reed has begun, and growing faster than the note.)
        self.hush += shop.hush * (self.noise.sample() - self.hush);
        let air = self.rush.run(self.hush) * self.mouth * self.mouth;
        // (As near as the note is heard from: a high one, which carries, from
        // farther off, and its breath with it.)
        heard + self.level.min(patch.gain) * habits.air * turns.air * air
    }

    /// Whether anything of it is left to hear.
    fn sounds(&self) -> bool {
        self.hold > 0 || self.follow > 1e-4 || self.mouth > 1e-3
    }
}

crate::restored! {
    /// A woodwind: players, each with a mouth on a tube of its own. Mono;
    /// nothing allocates after [`Wind::new`].
    #[derive(Clone)]
    pub struct Wind {
        /// The instrument as it is, and as its player has it now.
        own: Patch,
        patch: Patch,
        shop: Shop,
        players: Vec<Player>,
        clock: u64,
        /// What the holes let out of the middle note of the range: what
        /// every note's is evened to.
        middle: f32,
        jitter: White,
    }
}

impl Wind {
    /// The note just played, as it is `age` samples in: the breath at its
    /// pressure, its vibrato grown.
    fn enter(&mut self, age: u64) {
        if let Some(p) = self.players.iter_mut().max_by_key(|p| p.age) {
            p.enter(&self.shop.lungs, age);
        }
    }

    pub fn new(rate: f32, patch: Patch, seed: u32) -> Wind {
        let rate = tube::rate(rate);
        let (low, top) = patch.range();
        // (A tube an octave and a half under its lowest note: the
        // longest the second and third registers finger.)
        let lowest = crate::hz(low) / 3.0;
        let players = (0..blown::PLAYERS as u32)
            .map(|i| Player::new(rate, lowest, seed ^ (i * 7919 + 13)))
            .collect();
        let stub = match patch.bore {
            Bore::Cone(tip) => (2.0 * tip / C * rate).round() as usize,
            Bore::Cylinder => 0,
        };
        let mut wind = Wind {
            own: patch,
            patch,
            shop: Shop {
                lungs: Lungs::new(rate),
                turns: Turns {
                    attack: 0.0,
                    air: 1.0,
                    unsteady: 1.0,
                    rock: 1.0,
                    lip: 0.0,
                    covered: 0.0,
                    scoop: 1.0,
                },
                lingers: if patch.bag { (0.3 * rate) as u64 } else { 0 },
                short: (0.08 * rate) as u64,
                nods: coef(rate, NODS),
                hush: pole(rate, HUSH),
                soft: pole(rate, SOFT),
                holes: 0.0,
                stub,
                lips: 0.0,
                aimed: 0.0,
                softest: 1.0,
            },
            players,
            clock: 0,
            middle: 1.0,
            jitter: White::new(seed ^ 0x5bd1_e995),
        };
        wind.fit();
        wind.middle = wind.tube((0.5 * (low + top)).round()).heard;
        wind
    }

    /// The instrument as its player's lips and fingers have it.
    fn fit(&mut self) {
        let (own, turns, rate) = (self.own, self.shop.turns, self.shop.lungs.rate);
        self.patch.holes = own.holes * 1.6f32.powf(-turns.covered);
        self.patch.mouth = match own.mouth {
            Mouth::Reed { open, quick } => Mouth::Reed {
                open: open * 1.35f32.powf(-turns.lip),
                quick: quick * 1.5f32.powf(turns.lip),
            },
            Mouth::Jet {
                thrown,
                aimed,
                noise,
            } => Mouth::Jet {
                thrown,
                aimed: aimed + 0.45 * turns.lip,
                noise,
            },
        };
        let aimed = match self.patch.mouth {
            Mouth::Jet { aimed, .. } => aimed.tanh(),
            Mouth::Reed { .. } => 0.0,
        };
        // (A jet aimed off its edge, a reed let loose and holes half shut are
        // softer: who listens is so much nearer.)
        let lip = match own.mouth {
            Mouth::Jet { .. } => 0.3 * turns.lip.max(0.0),
            Mouth::Reed { .. } => 0.2 * (-turns.lip).max(0.0),
        };
        self.patch.gain = own.gain * (1.0 + lip + 0.15 * turns.covered.max(0.0));
        let shop = &mut self.shop;
        shop.holes = pole(rate, self.patch.holes);
        shop.lips = pole(rate, 1.5 * self.patch.holes);
        (shop.aimed, shop.softest) = (aimed, own.breath.0 * (1.0 - aimed * aimed));
    }

    /// The tube as it is fingered for a note (MIDI): as long as puts the
    /// resonance its register speaks on on the note, with what the holes
    /// and the walls each hold a wave back by; its vent open in an upper
    /// register; its jet's crossing set for the note.
    fn tube(&self, note: f32) -> Tube {
        let (rate, patch) = (self.shop.lungs.rate, self.patch);
        let hz = crate::hz(note);
        let w = TAU * hz / rate;
        let mode = patch.resonance(note) as f32;
        // The walls: a round trip of this tube loses so much at the
        // note (and more of what is higher).
        let long = C * mode / hz;
        let lost = tube::walls(hz, patch.radius, long).clamp(0.5, 0.999);
        // (A knob out of reason is the walls of a plain bore: a pole
        // that is not a number would stop the tube for good.)
        let walls = held(patch.walls, 0.5, 40.0, 6.0);
        let walls = pole(rate, walls * hz);
        let (late, left) = lag(walls, w);
        // (An end open to the air gives some of every wave to it: a
        // flute has two.)
        let kept = (patch.ends * lost / left.max(1e-3)).min(0.999);
        let (held, turned) = lag(self.shop.holes, w);
        let (_, at_lips) = lag(pole(rate, 1.5 * patch.holes), w);
        let comes_back = (lost * patch.ends * turned).clamp(0.05, 0.999);
        // How many turns of the note a round trip is: a cylinder shut
        // at a reed has a resonance where half a turn is left over
        // (the reed's end turns nothing, the holes' end half a turn); a
        // cone with its stub, and a flute, at whole turns.
        let stub = self.shop.stub as f32;
        let (turns, both_ends) = match (patch.mouth, patch.bore) {
            (Mouth::Reed { .. }, Bore::Cylinder) => (mode - 0.5, 0.0),
            (Mouth::Reed { .. }, Bore::Cone(_)) => (mode, 0.0),
            // (The mouth hole's own end holds the wave back too.)
            (Mouth::Jet { .. }, _) => (mode, lag(pole(rate, 1.5 * patch.holes), w).0),
        };
        let round = (turns * TAU - late - held - both_ends) / w - stub;
        let round = round.max(8.0);
        // The vent: where the resonance it leaves has no pressure. On a
        // cylinder that is a third of the way down for the second, on a
        // cone half way down the tube and its stub together.
        let share = match (patch.bore, patch.reed()) {
            (Bore::Cylinder, true) => 1.0 / (2.0 * mode - 1.0).max(2.0),
            (Bore::Cylinder, false) => 1.0 / mode.max(2.0),
            (Bore::Cone(_), _) => ((0.5 * (round + stub) - stub) / round).clamp(0.1, 0.9),
        };
        // A reed's opening. On a cylinder it is the reed's own. On a
        // cone the reed is to the tube what a bow is to a string: it
        // is pinned open for most of each period and shut for the
        // rest (the share the stub is of what speaks), and the note
        // speaks on the tube's first resonance only in a band of
        // openings, as a string speaks only between a least and a most
        // of the bow's force (Schelleng; Ollivier, Dalmont and
        // Kergomard). On this tube the band lies where the opening is
        // about a quarter of the breath squared over that share
        // squared (found by trying every opening against every breath
        // on four notes); the player's lips hold the reed there.
        let gape = match (patch.mouth, patch.bore) {
            (Mouth::Reed { open, .. }, Bore::Cone(_)) => {
                // (On its second resonance half the tube speaks: the
                // stub is twice the share of that.)
                let share = (mode * stub / (round + stub)).clamp(0.02, 0.5);
                open / (share * share)
            }
            (Mouth::Reed { open, .. }, _) => open,
            _ => 0.0,
        };
        // The jet: its push summed (a low-pass a quarter of the note),
        // and as long crossing as leaves it half a period behind.
        let sums = pole(rate, 0.25 * hz);
        let (behind, summed) = lag(sums, w);
        let least = match (patch.mouth, patch.bore) {
            (Mouth::Jet { .. }, _) => (1.0 / comes_back - at_lips) / summed.max(1e-3),
            // (The breath at which a reed gives a wave more than
            // the tube takes from it: a third of what shuts it on a
            // tube that loses nothing. A vented tube was measured.)
            (Mouth::Reed { open, .. }, Bore::Cylinder) => {
                let back = comes_back * VENTED.powf(mode - 1.0);
                let x = (1.0 - back) / (1.0 + back) / open.max(1e-3);
                ((x + (x * x + 3.0).sqrt()) / 3.0).powi(2).min(0.9)
            }
            (Mouth::Reed { .. }, Bore::Cone(_)) => 1.0 / 3.0,
        };
        let half = 0.5 * round;
        let upper = ((half * share) as usize).max(1);
        let lower = ((half - upper as f32) as usize).max(1);
        Tube {
            upper,
            lower,
            reach: round - (upper + 2 * lower) as f32,
            round,
            walls,
            kept,
            // (Every upper register is vented, a flute's too.)
            vented: mode > 1.5,
            vent: patch.vent,
            gape,
            // (As long as leaves the push half a period behind the
            // wave, with what summing it holds it back, less the one
            // sample it is read late.)
            cross: ((std::f32::consts::PI - behind) / w - 1.0).max(1.0),
            least,
            sums,
            // (Of what reaches the holes, what is over their cutoff;
            // and there is more in the tube the wider a cone's reed
            // stands, and the less a jet has to make up.)
            heard: hz / hz.hypot(patch.holes)
                * match (patch.mouth, patch.bore) {
                    (Mouth::Reed { .. }, Bore::Cone(_)) => gape,
                    (Mouth::Reed { .. }, _) => 1.0 - least,
                    (Mouth::Jet { .. }, _) => summed / (1.0 / comes_back - at_lips).max(0.02),
                },
        }
    }

    /// A note at `hz` (none out of its range), `vel` 0..1, lasting
    /// `hold` samples, played with `breath`. A slur is taken by the
    /// player sounding last; else the player already on that note plays
    /// it again, else one who is free, else whoever stopped first. A
    /// tongued note on a mouth still blowing begins with the tongue
    /// shut.
    pub fn play(&mut self, breath: Breath, hz: f32, vel: f32, hold: u64) {
        self.play_from(breath, hz, vel, (hold, 0));
    }

    /// `play` entered `age` samples in (a seek: the breath already blowing,
    /// the vibrato grown): `(hold, age)`, held `hold` samples or until
    /// `let_go`.
    pub fn play_from(&mut self, breath: Breath, hz: f32, vel: f32, (hold, age): (u64, u64)) {
        let (low, top) = self.patch.range();
        let note = 69.0 + 12.0 * (hz / 440.0).log2();
        if !(hz.is_finite() && note >= low - 0.5 && note <= top + 0.5) {
            return;
        }
        self.clock += 1;
        let vel = crate::unit(vel);
        let (patch, shop, clock) = (self.patch, self.shop, self.clock);
        let rate = shop.lungs.rate;
        let tube = self.tube(note);
        let j1 = self.jitter.sample();
        // A bag's breath is the bag's: its player has the fingers only,
        // and any stroke is the note. (The one place that says so: what a
        // player may ask of a bagpipe is this.)
        let breath = if patch.bag { Breath::Long } else { breath };
        // (A slur is taken from whoever played last, while there is
        // still breath in that mouth: a note that sounds, or one let go
        // a moment ago. With nobody blowing it is a tongued note. A
        // chanter is one voice: every note of a bag's is taken by
        // whoever played last, sounding yet or not.)
        let last = blown::last(&self.players);
        let blowing = breath == Breath::Slur && last.is_some_and(|p| p.mouth > BLOWING);
        let slurred = last.is_some_and(|p| p.age > 0) && (blowing || patch.bag);
        let Some(p) = blown::taker(&mut self.players, slurred, hz) else {
            return;
        };
        let (soft, hard) = patch.breath;
        p.begin(breath, hz, hold.max(1).saturating_add(shop.lingers), clock);
        let share = soft + (hard - soft) * vel.powf(patch.habits.late);
        // (Over the least breath that sounds a reed's tube.)
        let over = |share: f32| tube.least + (1.0 - tube.least) * share;
        p.press = if patch.reed() { over(share) } else { share };
        // What a listener gets: every note as near as lets as much of
        // it out as of the middle note of the range (holes let little
        // of a low note out).
        p.gape = match patch.bore {
            Bore::Cone(_) => tube.gape * p.press * p.press,
            Bore::Cylinder => tube.gape,
        };
        p.level = patch.gain * (self.middle / tube.heard.max(1e-6)).clamp(0.1, 10.0);
        // The tongue lets the breath go quickly, a soft note's more gently;
        // a jet takes longer to gather.
        let attack = shop.turns.attack;
        let start = match patch.reed() {
            true => 0.008 - 0.004 * vel,
            false => 0.02 - 0.008 * vel,
        } * 2f32.powf(-attack);
        // (A reed on a cone is started as a bow starts a string, the
        // breath gathering over some periods of the note: let go at
        // once, it starts the tube on a higher resonance and stays
        // there.)
        let start = start.max(patch.gathers / hz);
        p.tongue = coef(rate, start);
        // A short note is blown until it has spoken: eight periods of a
        // low note, where that is longer (a jet, slower to gather,
        // twice as long).
        let speaks = if patch.reed() { 1 } else { 2 };
        p.short = speaks * shop.short.max((8.0 * rate / hz) as u64);
        p.rocks = VIBRATO.1 * (1.0 + 0.05 * j1);
        p.vib.wait = shop.lungs.wait;
        p.lean = 0.0;
        p.tube = tube;
        (p.burst, p.bite) = (0, 1.0);
        if slurred {
            return;
        }
        let (push, pushes) = patch.habits.push;
        let push = push * (1.0 + attack);
        if patch.gathers == 0.0 {
            // (A jet's push lasts twelve periods of a low note: it is
            // slower to gather.)
            let periods = if patch.reed() { 0.0 } else { 12.0 };
            p.burst = (pushes * rate).max(periods * rate / hz) as u64;
            p.pushed = if patch.reed() {
                p.press.max(over(push))
            } else {
                (1.5 + 0.5 * attack) * p.press
            };
        }
        // (Let in softly a note opens later too.)
        let (own, opens) = patch.habits.opens;
        let bite = blown::bites(own, attack);
        if bite < 1.0 && breath != Breath::Staccato {
            p.bite = bite;
            p.opens = 1.0 / (opens.max(0.04) * (220.0 / hz).sqrt() * rate);
            // (The softer the note the more of a push its reed needs.)
            if patch.reed() {
                p.pushed = over(push * (1.5 - vel)).max(bite * p.press);
            }
        }
        let under = patch.habits.scoop * shop.turns.scoop * (1.0 + 0.3 * j1);
        p.under = 1.0 - 2f32.powf(-under / 12.0);
        p.chiff = patch.habits.chiff;
        p.vib.depth = 0.0;
        // A note tongued on a mouth still blowing: the tongue shuts the
        // breath off first, for a hundredth of a second.
        if p.mouth > BLOWING {
            p.shut = (0.012 * rate) as u32;
        }
        if age > 0 {
            self.enter(age);
        }
    }

    /// How long the tube fingered for a note (MIDI) is, a cone's stub
    /// and all: the samples a wave takes down it and back.
    #[cfg(test)]
    pub(crate) fn length(&self, note: f32) -> f32 {
        self.tube(note).round + self.shop.stub as f32
    }

    /// Every note it plays, as its player plays it from this sample: blown
    /// `breath` times as hard as its breath asked (a quarter to twice), the
    /// lips or the jet set `embouchure` of a semitone off the note (-1 flat
    /// .. 1 sharp), its vibrato `vibrato` times as deep (none to four
    /// times), its pitch `ratio` times its note's (a lipped bend: two
    /// semitones each way at most).
    pub fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        self.shop.lungs.expression = tube::Expression::new(breath, embouchure, vibrato, ratio);
    }

    /// What the player does besides the notes, from this sample.
    pub fn turn(&mut self, turns: Turns) {
        self.shop.turns = Turns {
            attack: held(turns.attack, -1.0, 1.0, 0.0),
            air: held(turns.air, 0.0, 6.0, 1.0),
            unsteady: held(turns.unsteady, 0.0, 4.0, 1.0),
            rock: held(turns.rock, 0.25, 2.5, 1.0),
            lip: held(turns.lip, -1.0, 1.0, 0.0),
            covered: held(turns.covered, -1.0, 1.0, 0.0),
            scoop: held(turns.scoop, 0.0, 4.0, 1.0),
        };
        self.fit();
    }

    /// Every note it holds let go now: each ends as a breath ends.
    pub fn let_go(&mut self) {
        for p in &mut self.players {
            p.let_go();
        }
    }

    pub fn choke(&mut self) {
        for p in &mut self.players {
            p.hold = 0;
        }
    }

    /// The breath of whoever started playing last.
    pub fn breath(&self) -> f32 {
        let last = blown::last(&self.players);
        last.map_or(0.0, |p| p.mouth)
    }

    /// One sample.
    pub fn run(&mut self) -> f32 {
        let (shop, patch) = (self.shop, self.patch);
        let mut out = 0.0;
        for p in self.players.iter_mut().filter(|p| p.sounds()) {
            out += p.run(&shop, &patch);
        }
        out
    }
}
crate::restore_copy!(Patch);
crate::restore_copy!(Shop);
crate::restore_copy!(Tube);
