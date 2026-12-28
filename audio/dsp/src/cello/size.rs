//! The sizes the instrument is made in: violin, viola, cello, double bass.
//!
//! The four are one instrument at four sizes: four strings over a bridge
//! on a box of two plates, a bow of rosined hair, a hand. What differs is
//! here, as figures: the strings (their notes, how heavy they are to move,
//! how long they ring), how long they are, the box's resonances, the curve
//! of the bridge, the bow, and what a hand can reach on a neck of that
//! length. Nothing else in the model knows which of the four it is.
//!
//! The cello's figures are the ones the model was built on. The others are
//! of two kinds, and each says which it is: figures known of the
//! instruments (tunings, string lengths, string tensions and so wave
//! impedances, the box's lowest resonances, the bows), and figures scaled
//! from the cello's by the instrument's size where nothing better was
//! known (how the strings lose their top, the plates' many modes, the
//! bridge). Since then each has been put beside recordings of a real one
//! (University of Iowa, TinySOL), for two things only: what its bridge
//! passes on, and how much of its top each string keeps.
//!
//! **How the strings lose their top**: each string has its own, the lowest
//! wound string of every size much the dullest, as recordings have it (some
//! 20 dB between a cello's C and its A at 5 kHz). It once was one figure a
//! size, the cello's scaled a period for a period, chosen so that a string
//! that starts badly mends itself; a stroke that starts with enough weight
//! to catch the string ([`super::player`]) does not need that, and keeps its
//! note at a third of a plain bow's weight. A duller string is also dragged
//! flatter by the bow's weight, and its partials run sharp of its note.
//!
//! Where each corner lies follows from the string's stiffness, by Valette's
//! model of a string's losses with the figures measured on a cello's D
//! string (Woodhouse, Euphonics 9.6.3); but for the violin's E, plain steel,
//! which loses less, and the cello's and the bass's lower strings, whose
//! stiffness is not known and which recordings have brighter than that.
//!
//! **Weights are the model's newtons.** A plain bow here presses about
//! 0.3 to 0.6 N on a violin, 1.2 to 2 N on a cello, 3 to 5 N on a bass,
//! and the laws' bows a third more: from the top of what players are
//! measured to use to a few times over it (a cellist's bow presses of
//! the order of 0.5 to 2 N). The model's strings ask for it: under less, they
//! let go twice a period. The least weight a string takes goes with the
//! square of its impedance over how hard the bridge is to move, and over
//! how much the rosin's grip falls as the string begins to slide. The
//! impedances follow from known tensions; so the likelier causes are a
//! bridge that moves too readily (the body's modes were set by ear and
//! scaled, not measured) and the friction curve, which here falls gently
//! (half way at 0.2 m/s) where measured rosin falls most of its way in
//! the first centimetres a second. Neither has been shown: read a weight
//! as a share of what the string takes, not as what an arm would feel.

use super::body::STRINGS;
use super::player::Ear;
use super::string::Strung;
use super::{Bow, Feel};

/// The modes a box is known by: so many, lowest first.
/// (All are taken half as sharp as they are measured on a bare box, and its two
/// strongest, B1- and B1+, a quarter: a note that fell on one stood out of its
/// string, and one semitone in four was 5 dB and more from the next, on every
/// size, where a recorded instrument's notes differ by 3 to 5. So it is one in
/// thirty.)
pub const SIGNATURE: usize = 8;

/// The box: two plates, ribs and the air in them, as the bridge finds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wood {
    /// The modes it is known by: Hz, sharpness (Q), how readily the
    /// bridge moves it (1 / kg), and how much air it moves against the
    /// plate modes above (1). The air in the box (A0), the box bending,
    /// B1- and B1+ (where a wolf lives), and the next few of the plates.
    pub signature: [(f64, f64, f64, f64); SIGNATURE],
    /// Above them: where the drawn modes start (Hz), how far apart they
    /// lie on average, and where they stop.
    pub from: f64,
    pub apart: f64,
    pub to: f64,
    /// Above this (Hz) they are drawn further apart, each standing for
    /// more of them (they overlap many times over there: no one of them
    /// is heard).
    pub many: f64,
    /// How readily the bridge moves a drawn mode on average (1 / kg).
    pub ready: f64,
    /// How much air a drawn mode moves against what its readiness alone
    /// says (1): the small patches a plate moves in up there cancel.
    pub plates: f64,
    /// The bridge's own resonance (Hz), above which it gives way and
    /// passes less on, and how sharp that resonance is.
    pub bridge: f64,
    pub hill: f64,
    /// What the bridge still passes on far above its resonance, moving as
    /// one solid piece (a share), and where that falls away too (Hz).
    pub solid: f64,
    pub bounce: f64,
    /// How sharp the drawn modes are, low and high.
    pub sharp: (f64, f64),
    /// The pitch whose wavelength is the size of the box (Hz).
    pub large: f64,
    /// Above this the two microphones begin to hear a mode differently
    /// (Hz).
    pub lobed: f64,
}

/// What a player does on an instrument of this size: what the hand
/// reaches, and how the bow is ordinarily drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    /// Where each finger falls, the hand staying where it is: the finger
    /// (1 to 4), how many semitones over the first finger, and what the
    /// reach costs (0: where the finger lies of itself).
    pub fingers: &'static [(u8, i8, f32)],
    /// How many semitones up a string a note is taken at the furthest.
    pub up: i8,
    /// How many of them a song's tune goes up the highest string: over that
    /// it still sounds, but thin, and sharp against its band (a viola put an
    /// octave up gained up to 6 dB on it from 2 to 6 kHz).
    pub sings: i8,
    /// The hand's place (semitones from the nut to its first finger)
    /// under which it does not ordinarily lie (a violinist's first finger
    /// is a tone from the nut, and comes back to the semitone only for a
    /// note that asks it), above which playing is awkward (the neck has
    /// met the box), and the furthest it goes.
    pub low: i8,
    pub high: i8,
    pub top: i8,
    /// What moving the hand costs: at all, and a semitone moved.
    pub shift: (f32, f32),
    /// The bow's hair that is played on (m), and where a stroke may not
    /// go past at either end.
    pub hair: f32,
    pub ends: f32,
    /// A plain mezzo-forte: the bow's speed over its place (as a share of
    /// the string from the bridge), in m/s; and that place. (Each as
    /// loud as it was heard when a partial that whistled carried some of it.)
    pub plain: f32,
    pub place: f32,
    /// The weight a string wants: this times its impedance times the
    /// bow's speed over its place (as a share of the length that sounds).
    pub weight: f32,
    /// How much of the hair's ribbon lies on the string (1 flat, less as the
    /// stick is tilted).
    pub flat: f32,
    /// How much further the stick is tilted as the finger shortens the
    /// string: the share of the hair on it goes as this power of the length
    /// that sounds (0: not at all).
    pub leans: f32,
    /// The least weight a stroke starts with, of a plain bow's, until the
    /// string has settled.
    pub catches: f32,
    /// How much of its speed the bow keeps where it lets up between two notes
    /// of one pitch in one bow (of its weight: the root of that). (The most it
    /// can let up and the string still goes to its octave no more often than
    /// under a slur without a lean: measured at half its speed on the three
    /// smaller; a bass's two low strings want more of it.)
    pub dips: f32,
    /// How long a held note is let in, times the ordinary
    /// ([`Playing::gathers`]).
    pub lets: f32,
    /// What the arm does when the string lets go twice a period
    /// ([`super::Feel`]): how much heavier it leans in (a share of the
    /// weight), how much nearer the bridge it draws (a share of the way
    /// there), and how long it takes to go back (seconds). (It is the place
    /// that does it: leaning in twice as hard brought no more notes round.)
    pub feels: (f32, f32, f32),
    /// How unsteady the hands are, times the ordinary (0: a machine's).
    pub wander: f32,
    /// A stroke starts with this many times the weight it goes on with.
    pub bite: f32,
    /// How long the bow takes to gather its speed after a turn: this many
    /// seconds for a string of impedance 1 kg/s bowed at the whole of its
    /// sounding length from the bridge.
    pub rise: f64,
    /// The impedance of the string the arm takes as its middle (kg/s): a
    /// heavier string gives more for the same bow, and the arm evens them
    /// half way.
    pub even: f32,
    /// How far under a note the finger lands, sliding up into it (semitones).
    pub scoop: f32,
    /// How fast the hand rocks a held note (a second), and a full
    /// vibrato's width (cents each way).
    pub rock: f32,
    pub wide: f32,
}

/// How much of a harder bow than its own an arm gives (an exponent).
const HARDER: f32 = 0.25;

impl Playing {
    /// The weight an arm gives where a page asks for `asked` times its own. A
    /// lighter one it gives as it is asked. A harder one no further than the
    /// string bears: at twice the weight it let go only every second or third
    /// period, an octave's creak under the note, and darker than a light bow;
    /// so it stays under that, where weight is brightness.
    pub fn presses(asked: f32) -> f32 {
        if asked > 1.0 {
            asked.powf(HARDER)
        } else {
            asked
        }
    }

    /// `bow` under an arm that feels the string so: it leans in, heavier and
    /// nearer the bridge; and where that is not enough goes back to a plain
    /// stroke, whatever weight and place are `asked` (times its own, and
    /// octaves nearer), and draws slower, or a string that began wrong could
    /// stay so to its end. (Too light by the bridge or too heavy, more of the
    /// same did not bring it round.)
    pub fn leaning(&self, mut bow: Bow, feel: &Feel, asked: impl FnOnce() -> (f32, f32)) -> Bow {
        let (lean, back) = (feel.lean(), feel.slows());
        bow.force *= (1.0 + self.feels.0 * lean).max(0.2);
        bow.place *= 1.0 - self.feels.1 * lean.max(0.0);
        if back > 0.0 {
            let (weight, nearer) = asked();
            bow.speed *= 1.0 - 0.3 * back;
            bow.force *= weight.max(0.1).powf(-back);
            bow.place *= (nearer.max(0.0) * back).exp2();
        }
        bow
    }

    /// How long a string of impedance `z` (kg/s) wants its bow to gather
    /// speed, drawn at `near` of its sounding length (seconds).
    pub fn rises(&self, z: f32, near: f32) -> f32 {
        self.rise as f32 * z * near
    }

    /// How much faster the bow goes on a note of `len` seconds than on a
    /// held one (times): a player who has the whole bow for a sixteenth uses
    /// it. (Speed over place on violins and violas, measured by
    /// Schoonderwaldt 2009: two to three times a held note's on notes of a
    /// fifth of a second. Half of that is taken here: a model's string takes
    /// longer to speak under a fast bow than a real one.)
    fn quick(&self, len: f32) -> f32 {
        1.0 + 0.6 * ((0.5 - len) / 0.35).clamp(0.0, 1.0)
    }

    /// The bow's speed over its place (m/s) for a note `loud` over a plain one
    /// (dB), of `len` seconds, that leaves the share `sounding` of a string of
    /// impedance `z`. (A heavier string gives more for the same bow: the arm
    /// evens them half way.)
    pub fn pace(&self, z: f32, sounding: f32, loud: f32, len: f32) -> f32 {
        self.plain * self.quick(len) * 10f32.powf(loud / 20.0) * (self.even / z * sounding).sqrt()
    }

    /// How near the bridge that note is asked for, `by` times where this player
    /// would draw it (a share of what sounds: the bow goes with the finger, or
    /// high up it would be drawn over the middle of the string, where it lets go
    /// twice a period).
    pub fn near(&self, loud: f32, by: f32) -> f32 {
        self.place * 10f32.powf(-loud / 45.0) * by
    }

    /// How long the bow takes to gather its speed on a note of `len` seconds
    /// (seconds): a held note is let in, a short or an accented one bitten.
    /// (A violist's held notes, on two instruments, take 50 to 350 ms from
    /// 20 dB under their level to it; this model's, bowed at once, took 15.)
    pub fn gathers(&self, len: f32, accent: f32) -> f32 {
        self.lets
            * (0.04 + 0.085 * ((len - 0.2) / 0.8).clamp(0.0, 1.0))
            * (1.0 - 0.6 * accent.clamp(0.0, 1.0))
    }

    /// How much of the hair lies on the string at a loudness (a factor on a
    /// plain mezzo-forte) where `sounding` of the string is left to sound:
    /// the softer, the further the stick is tilted (the same measurements: 0
    /// degrees to 45 on a violin, to 60 on a viola), and the shorter the
    /// string and so the nearer the bridge the bow: a ribbon wide against
    /// its distance from the bridge slips at its edge, in noisy spikes.
    pub fn tilted(&self, loud: f32, sounding: f32) -> f32 {
        self.flat
            * (0.4 + 0.6 * loud.clamp(0.0, 1.5)).min(1.2)
            * sounding.clamp(0.1, 1.0).powf(self.leans)
    }
}

/// How far from the bridge a bow is drawn at most, times its player's own place
/// (further out one held note in eight went over to letting go twice a period, or
/// to a high partial, of five thousand in songs; one in twenty-five under 1.15).
pub const OUT: f32 = 1.15;
/// How far a bow goes to reach a node (a share of its place). (On a node a string
/// hardly has that partial: a cello bowed on the fifth's, further out, lost its
/// fourth or fifth in 17 notes of 100, on the sixth's in 3.)
const REACH: f32 = 0.35;

/// The nearest of `nodes` ([`super::Cello::nodes`], each as a share of what
/// sounds) to `near`, within [`REACH`] of it and no further out than `most`:
/// where a bow is put that is asked for at `near`.
pub fn node_by(nodes: &[f32], near: f32, most: f32) -> f32 {
    let within = nodes.iter().copied().filter(|n| *n <= most);
    let by = within.min_by(|a, b| (a - near).abs().total_cmp(&(b - near).abs()));
    by.unwrap_or(near)
        .clamp((1.0 - REACH) * near, (1.0 + REACH) * near)
        .min(most)
}

/// An instrument of the family, as figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub name: &'static str,
    /// How many times the rate it is listened to at it is run at: 2, for the
    /// sharp corner a bow makes; 1 for one too dark to have it.
    pub over: usize,
    /// The four strings, lowest first.
    pub strings: [Strung; STRINGS],
    /// Their sounding length, nut to bridge (m).
    pub length: f32,
    pub body: Wood,
    /// The strings lie on an arc over the bridge: its radius (m), and the
    /// angle from one string to the next (radians).
    pub arc: f32,
    pub apart: f32,
    /// The hair: how long it is and how wide its ribbon (m), and how
    /// stiff along itself (N: its stretch modulus times its section; a
    /// place a from the frog is held by both ends, EA (1/a + 1/(L - a))).
    pub hair: f32,
    pub ribbon: f32,
    pub hair_ea: f32,
    /// How uneven the rosin on the hair is: its friction wanders by this
    /// share.
    pub grit: f32,
    /// How stiff the hair and a string are together against the bow's
    /// weight (N/m): what says how far a pressed bow sinks, and so when it
    /// reaches a second string. (About a string's tension over the bow's
    /// distance from the bridge.)
    pub spring: f32,
    /// What the bow itself weighs (kg). Nothing in the model is moved by
    /// it: it is what a player's weights are to be read against (a bow
    /// lying on a string by its own weight presses about this times g).
    pub bow: f32,
    pub player: Playing,
    /// What its players know of it by ear: how far off its note each place
    /// sounds under a plain bow.
    pub ear: &'static Ear,
}

/// A cellist's hand: a finger a semitone, the first to the fourth a minor
/// third, each of the upper three reaching a semitone further with the
/// hand stretched.
const THIRD: &[(u8, i8, f32)] = &[
    (1, 0, 0.0),
    (2, 1, 0.0),
    (2, 2, 0.35),
    (3, 2, 0.0),
    (3, 3, 0.35),
    (4, 3, 0.0),
    (4, 4, 0.35),
];
/// A violinist's hand, and a violist's: the first to the fourth a fourth,
/// the fingers between a tone or a semitone apart as the key asks (the
/// second low or high, the third a tone over the low second), the third
/// raised and the fourth stretched at a cost.
const FOURTH: &[(u8, i8, f32)] = &[
    (1, 0, 0.0),
    (2, 1, 0.0),
    (2, 2, 0.0),
    (3, 3, 0.0),
    (3, 4, 0.35),
    (4, 5, 0.0),
    (4, 6, 0.35),
];
/// A bassist's hand: the first to the fourth a tone, the second between
/// them, the third not used alone (Simandl's way).
const TONE: &[(u8, i8, f32)] = &[(1, 0, 0.0), (2, 1, 0.0), (4, 2, 0.0)];

/// What its players know of each size by ear ([`Ear`]): how many cents sharp
/// each semitone of each string sounds under a plain bow. (`cello-lab --ear`,
/// two instruments of a size, eight cellos, basses and low ones, each place taken with its neighbours: a note
/// that broke while it was listened to is no place's own.)
const VIOLIN_EAR: Ear = Ear {
    off: [
        [
            8.0, 9.0, 11.0, 11.0, 11.0, 11.0, 11.0, 12.0, 12.0, 13.0, 14.0, 14.0, 15.0, 17.0, 17.0,
            17.0, 17.0, 17.0, 15.0, 15.0, 15.0, 15.0, 14.0, 14.0, 10.0,
        ],
        [
            6.0, 7.0, 7.0, 4.0, 4.0, 4.0, 4.0, 5.0, 6.0, 6.0, 7.0, 7.0, 6.0, 9.0, 8.0, 8.0, 9.0,
            10.0, 10.0, 10.0, 10.0, 10.0, 9.0, 9.0, 8.0,
        ],
        [
            1.0, 5.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 7.0, 8.0, 7.0, 8.0, 8.0, 8.0, 8.0, 8.0,
            9.0, 9.0, 9.0, 9.0, 9.0, 10.0, 13.0, 10.0,
        ],
        [
            -1.0, 6.0, 6.0, 6.0, 6.0, 7.0, 7.0, 8.0, 8.0, 8.0, 8.0, 8.0, 10.0, 10.0, 11.0, 11.0,
            12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 10.0,
        ],
    ],
};
const VIOLA_EAR: Ear = Ear {
    off: [
        [
            11.0, 11.0, 12.0, 12.0, 12.0, 13.0, 13.0, 14.0, 14.0, 14.0, 14.0, 15.0, 15.0, 17.0,
            19.0, 19.0, 19.0, 19.0, 19.0, 19.0, 19.0, 19.0, 21.0, 25.0, 25.0,
        ],
        [
            7.0, 9.0, 9.0, 9.0, 10.0, 10.0, 11.0, 11.0, 11.0, 13.0, 14.0, 15.0, 17.0, 17.0, 17.0,
            8.0, 8.0, 7.0, 6.0, 3.0, 3.0, 3.0, 5.0, 9.0, 9.0,
        ],
        [
            5.0, 3.0, 3.0, 3.0, 3.0, 4.0, 5.0, 5.0, 5.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0,
            7.0, 7.0, 9.0, 9.0, 7.0, 7.0, 10.0, 7.0,
        ],
        [
            0.0, 4.0, 5.0, 5.0, 4.0, 5.0, 6.0, 6.0, 6.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 8.0, 8.0,
            8.0, 8.0, 9.0, 9.0, 9.0, 10.0, 11.0, 11.0,
        ],
    ],
};
const CELLO_EAR: Ear = Ear {
    off: [
        [
            11.0, 13.0, 12.0, 11.0, 11.0, 11.0, 14.0, 14.0, 14.0, 17.0, 17.0, 17.0, 17.0, 18.0,
            18.0, 18.0, 18.0, 18.0, 18.0, 18.0, 18.0, 18.0, 18.0, 18.0, 18.0,
        ],
        [
            11.0, 11.0, 13.0, 13.0, 13.0, 11.0, 9.0, 10.0, 10.0, 15.0, 17.0, 17.0, 17.0, 17.0,
            19.0, 20.0, 19.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0,
        ],
        [
            5.0, 7.0, 7.0, 7.0, 7.0, 7.0, 9.0, 9.0, 8.0, 7.0, 7.0, 5.0, 5.0, 5.0, 3.0, 2.0, 1.0,
            -15.0, -15.0, -2.0, -2.0, -2.0, -2.0, -2.0, -2.0,
        ],
        [
            3.0, 3.0, 3.0, 3.0, 4.0, 4.0, 4.0, 4.0, 4.0, 5.0, 5.0, 4.0, 4.0, 6.0, 6.0, 5.0, 1.0,
            -2.0, -8.0, -13.0, -13.0, -13.0, -13.0, -13.0, -13.0,
        ],
    ],
};
const BASS_EAR: Ear = Ear {
    off: [
        [
            9.0, 15.0, 14.0, 15.0, 12.0, 12.0, 12.0, 15.0, 16.0, 16.0, 19.0, 21.0, 23.0, 23.0,
            25.0, 27.0, 28.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0, 29.0,
        ],
        [
            9.0, 14.0, 12.0, 15.0, 12.0, 10.0, 10.0, 15.0, 23.0, 23.0, 17.0, 13.0, 17.0, 20.0,
            21.0, 22.0, 23.0, 24.0, 24.0, 24.0, 24.0, 24.0, 24.0, 24.0, 24.0,
        ],
        [
            10.0, 10.0, 10.0, 12.0, 12.0, 13.0, 14.0, 14.0, 10.0, 7.0, 6.0, 2.0, 2.0, 14.0, 14.0,
            14.0, 14.0, 16.0, 16.0, 16.0, 16.0, 16.0, 16.0, 16.0, 16.0,
        ],
        [
            6.0, 8.0, 8.0, 8.0, 9.0, 10.0, 10.0, 10.0, 9.0, 9.0, 9.0, 12.0, 9.0, 6.0, 6.0, 1.0,
            -1.0, -7.0, -7.0, -7.0, -7.0, -7.0, -7.0, -7.0, -7.0,
        ],
    ],
};
const LOW_EAR: Ear = Ear {
    off: [
        [
            6.0, 8.0, 9.0, 8.0, 9.0, 9.0, 10.0, 13.0, 13.0, 13.0, 16.0, 16.0, 14.0, 14.0, 16.0,
            17.0, 16.0, 16.0, 16.0, 19.0, 19.0, 18.0, 17.0, 17.0, 17.0,
        ],
        [
            8.0, 8.0, 8.0, 8.0, 8.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 8.0, 8.0, 5.0, -18.0,
            -18.0, 4.0, 4.0, 4.0, 4.0, 6.0, 6.0, 6.0,
        ],
        [
            1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, -1.0, -2.0, -3.0, -3.0,
            -4.0, -4.0, -4.0, -6.0, -6.0, -11.0, -13.0, -13.0, -13.0,
        ],
        [
            -4.0, -3.0, -3.0, -3.0, -3.0, -3.0, -5.0, -2.0, -5.0, -4.0, -5.0, -4.0, -6.0, -6.0,
            -9.0, -9.0, -11.0, -11.0, -24.0, -24.0, -20.0, -20.0, -21.0, -21.0, -21.0,
        ],
    ],
};

impl Size {
    /// The violin. G3, D4, A4, E5 on strings of 0.325 m.
    ///
    /// Known: the tuning and length; the strings' tensions (about 44 N on
    /// the G and the D, 54 N on the A, 76 N on the E: a set of ordinary
    /// synthetic strings), from which the impedances are T / (2 L f); the
    /// air resonance near 275 Hz, B1- near 465 and B1+ near 550, the
    /// bridge's hill near 2.5 kHz; a bow of 60 g with 0.65 m of hair.
    ///
    /// Scaled from the cello, not known: how long the strings ring, their
    /// stiffness, and where they lose their top (the cello's, a period
    /// for a period: three times as high); the top string's twist, which
    /// is a plain steel wire's (the speed of its twisting over twice the
    /// speed of its waves) where the others keep a wound string's, the
    /// cello's; how readily the
    /// box's modes move (the cello's, 6.6 times as ready as the plates
    /// are that much lighter) and how thick they lie (a third as thick: a
    /// plate has modes by its area over its thickness); the modes between
    /// B1+ and the drawn ones; the hair's width and stiffness.
    ///
    /// Its player's bow is the cellist's, figure for figure: on the bench
    /// (`cello-lab --size violin --start --with weight=..`) no lighter or
    /// heavier, faster or slower bow did better by more than the bench's
    /// own unsteadiness, and on the Prelude the cellist's weight scratched
    /// the fewest notes.
    ///
    /// **Heard beside a real one** (TinySOL's violin, every string, pp to
    /// ff): from 2 to 4 kHz it stands some 5 dB up, its bridge's hill, and
    /// falls from there, 20 dB by 8 kHz on the G string, 3 on the E.
    pub const VIOLIN: Size = Size {
        name: "violin",
        over: 2,
        strings: [
            Strung {
                hz: 195.998,
                z: 0.345,
                ring: (1.9, 1.2),
                stiff: 9e-5,
                top: 3900.0,
                twist: 2.5,
                bends: 1,
            },
            Strung {
                hz: 293.665,
                z: 0.23,
                ring: (1.7, 1.2),
                stiff: 6e-5,
                top: 6700.0,
                twist: 2.5,
                bends: 1,
            },
            Strung {
                hz: 440.0,
                z: 0.19,
                ring: (1.5, 1.2),
                stiff: 4e-5,
                top: 11_400.0,
                twist: 2.5,
                bends: 1,
            },
            Strung {
                hz: 659.255,
                z: 0.18,
                ring: (1.2, 1.0),
                stiff: 2e-5,
                top: 26_000.0,
                twist: 3.7,
                bends: 1,
            },
        ],
        length: 0.325,
        body: Wood {
            signature: [
                (275.0, 9.0, 2.3, 2.03),
                (405.0, 15.0, 0.8, 0.43),
                (465.0, 11.0, 9.9, 2.32),
                (550.0, 11.0, 15.8, 2.61),
                (690.0, 17.5, 5.3, 1.45),
                (820.0, 17.5, 7.3, 1.74),
                (940.0, 16.0, 5.3, 1.30),
                (1070.0, 16.0, 6.6, 1.45),
            ],
            from: 1150.0,
            apart: 50.0,
            to: 16_000.0,
            many: 5900.0,
            ready: 4.6,
            plates: 0.6,
            bridge: 3400.0,
            hill: 1.5,
            solid: 0.75,
            bounce: 22_000.0,
            sharp: (36.0, 24.0),
            large: 850.0,
            lobed: 1060.0,
        },
        arc: 0.042,
        apart: 0.27,
        hair: 0.65,
        ribbon: 0.008,
        hair_ea: 3.4e4,
        grit: 0.02,
        spring: 1800.0,
        bow: 0.060,
        player: Playing {
            fingers: FOURTH,
            up: 24,
            sings: 19,
            low: 2,
            high: 8,
            top: 19,
            shift: (1.6, 0.45),
            hair: 0.62,
            ends: 0.04,
            plain: 2.55,
            place: 0.105,
            weight: 0.85,
            flat: 0.6,
            leans: 0.5,
            catches: 0.9,
            dips: 0.5,
            lets: 1.0,
            wander: 1.0,
            feels: (0.5, 0.25, 0.12),
            bite: 1.4,
            rise: 0.7,
            even: 0.23,
            scoop: 0.0,
            rock: 6.0,
            wide: 20.0,
        },
        ear: &VIOLIN_EAR,
    };

    /// The viola. C3, G3, D4, A4 on strings of 0.37 m.
    ///
    /// Known: the tuning and length; the strings' tensions (about 46 N on
    /// the C, 48 on the G, 51 on the D, 70 on the A) and so their
    /// impedances; the air resonance near 225 Hz; a bow of 70 g.
    ///
    /// Scaled, not known: B1- and B1+ (the violin's, lowered as the box
    /// is longer) and the modes about them; the bridge's hill (the
    /// violin's, a little lower); and all that the violin scales from the
    /// cello, by this box's size (its modes 4.7 times as ready as the
    /// cello's and 2.4 times as far apart).
    ///
    /// **Heard beside a real one** (University of Iowa's anechoic viola,
    /// every string from pp to ff, its partials against a sawtooth's): what
    /// the bridge passes on goes on almost evenly to 10 kHz, with no peak
    /// at its hill, so the hill is broad and the bridge passes the top as
    /// one solid piece; and the strings are not alike: at 8 kHz the wound C
    /// has lost some 25 dB more than the A has, so each has a top of its
    /// own. (With the cello's filter, a peak of 8 dB at 2.3 kHz and 12 dB
    /// an octave down from there, the C string was 17 dB too strong at
    /// 2 kHz and the A 35 too weak at 8.)
    /// Its player tilts the bow: with six tenths of the hair on the string
    /// the noise between a loud A string's partials is what it is on a real
    /// one (31 dB under them at 2 to 4 kHz; flat, 21).
    ///
    /// Its player's bow is the cellist's, as the violin's is.
    pub const VIOLA: Size = Size {
        name: "viola",
        over: 2,
        strings: [
            Strung {
                hz: 130.813,
                z: 0.475,
                ring: (2.4, 1.2),
                stiff: 8e-5,
                top: 2700.0,
                twist: 2.5,
                bends: 1,
            },
            Strung {
                hz: 195.998,
                z: 0.33,
                ring: (2.1, 1.2),
                stiff: 6e-5,
                top: 4500.0,
                twist: 2.5,
                bends: 4,
            },
            Strung {
                hz: 293.665,
                z: 0.235,
                ring: (1.8, 1.2),
                stiff: 4e-5,
                top: 7600.0,
                twist: 2.5,
                bends: 2,
            },
            Strung {
                hz: 440.0,
                z: 0.215,
                ring: (1.5, 1.2),
                stiff: 3e-5,
                top: 12_600.0,
                twist: 2.5,
                bends: 1,
            },
        ],
        length: 0.37,
        body: Wood {
            signature: [
                (225.0, 9.0, 1.65, 2.03),
                (340.0, 15.0, 0.56, 0.43),
                (395.0, 11.0, 7.0, 2.32),
                (470.0, 11.0, 11.3, 2.61),
                (590.0, 17.5, 3.8, 1.45),
                (700.0, 17.5, 5.2, 1.74),
                (800.0, 16.0, 3.8, 1.30),
                (910.0, 16.0, 4.7, 1.45),
            ],
            from: 980.0,
            apart: 40.0,
            to: 16_000.0,
            many: 4700.0,
            ready: 3.3,
            plates: 0.7,
            bridge: 2300.0,
            hill: 0.8,
            solid: 1.0,
            bounce: 30_000.0,
            sharp: (36.0, 24.0),
            large: 730.0,
            lobed: 915.0,
        },
        arc: 0.046,
        apart: 0.27,
        hair: 0.65,
        ribbon: 0.009,
        hair_ea: 3.8e4,
        grit: 0.02,
        spring: 1500.0,
        bow: 0.070,
        player: Playing {
            fingers: FOURTH,
            up: 24,
            sings: 17,
            low: 2,
            high: 8,
            top: 19,
            shift: (1.6, 0.45),
            hair: 0.62,
            ends: 0.04,
            plain: 2.75,
            place: 0.105,
            weight: 0.85,
            flat: 0.6,
            leans: 0.5,
            catches: 0.9,
            dips: 0.5,
            lets: 1.0,
            wander: 1.0,
            feels: (0.5, 0.25, 0.12),
            bite: 1.4,
            rise: 0.7,
            even: 0.235,
            scoop: 0.0,
            rock: 5.8,
            wide: 18.0,
        },
        ear: &VIOLA_EAR,
    };

    /// The cello. C2, G2, D3, A3 on strings of 0.69 m: the instrument the
    /// model was built on, every figure as it was then.
    ///
    /// Its D string's stiffness and twist are a measured one's (a Dominant
    /// cello D: 111 N, EI 3e-4 N m2, its twist's impedance 3.3 times its
    /// own; Woodhouse, Euphonics 9.6.3); the other strings' are near it (not
    /// known: a thick string is wound to be no stiffer).
    ///
    /// **Heard beside a real one** (TinySOL's cello): it stands up at 1 kHz
    /// and at 1.6 to 2, and falls from 2.5, as Woodhouse has a cello's
    /// bridge (its two resonances near 1 and 2 to 2.3 kHz; it was at 3.2
    /// here); its A string has some 20 dB more at 5 kHz than its C.
    pub const CELLO: Size = Size {
        name: "cello",
        over: 2,
        strings: [
            Strung {
                hz: 65.406,
                z: 1.44,
                ring: (3.2, 1.2),
                stiff: 7e-5,
                top: 1500.0,
                twist: 3.3,
                bends: 4,
            },
            Strung {
                hz: 97.999,
                z: 1.0,
                ring: (2.8, 1.2),
                stiff: 7.5e-5,
                top: 2700.0,
                twist: 3.3,
                bends: 4,
            },
            Strung {
                hz: 146.832,
                z: 0.67,
                ring: (2.2, 1.2),
                stiff: 5.6e-5,
                top: 3700.0,
                twist: 3.3,
                bends: 4,
            },
            Strung {
                hz: 220.0,
                z: 0.56,
                ring: (1.8, 1.2),
                stiff: 3.7e-5,
                top: 5900.0,
                twist: 3.3,
                bends: 4,
            },
        ],
        length: 0.69,
        body: Wood {
            signature: [
                (98.0, 9.0, 0.35, 1.89),
                (138.0, 15.0, 0.12, 0.41),
                (172.0, 11.0, 1.5, 2.16),
                (192.0, 11.0, 2.4, 2.43),
                (224.0, 17.5, 0.8, 1.35),
                (263.0, 17.5, 1.1, 1.62),
                (298.0, 16.0, 0.8, 1.22),
                (335.0, 16.0, 1.0, 1.35),
            ],
            from: 360.0,
            apart: 17.0,
            to: 14_000.0,
            many: 2000.0,
            ready: 0.7,
            plates: 0.6,
            bridge: 2300.0,
            hill: 1.4,
            solid: 0.8,
            bounce: 20_000.0,
            sharp: (36.0, 24.0),
            large: 400.0,
            lobed: 500.0,
        },
        arc: 0.065,
        apart: 0.25,
        hair: 0.65,
        ribbon: 0.010,
        hair_ea: 4.5e4,
        grit: 0.02,
        spring: 2500.0,
        bow: 0.080,
        player: Playing {
            fingers: THIRD,
            up: 19,
            sings: 19,
            low: 1,
            high: 9,
            top: 16,
            shift: (1.6, 0.45),
            hair: 0.62,
            ends: 0.04,
            plain: 3.2,
            place: 0.105,
            weight: 0.85,
            flat: 0.6,
            leans: 0.5,
            catches: 0.9,
            dips: 0.5,
            lets: 1.0,
            wander: 1.0,
            feels: (0.5, 0.25, 0.12),
            bite: 1.4,
            rise: 0.7,
            even: 0.67,
            scoop: 0.0,
            rock: 5.6,
            wide: 17.0,
        },
        ear: &CELLO_EAR,
    };

    /// The double bass. E1, A1, D2, G2, in fourths, on strings of 1.06 m.
    ///
    /// **Not yet playable.** Its strings take long to settle to one slip
    /// a period: of a hundred varied starts about sixty have settled
    /// within 180 ms and eighty within 360 ms (a cello's: 76 and 89), a
    /// well-drawn steady stroke is often still letting go unevenly after
    /// a second, and on quick notes one in twelve scratches even with the
    /// piece taken half as slowly again (`cello-lab --size bass --start
    /// --settle`, `cellist --size bass --report`). Use the cello where a
    /// song needs a low bowed string that speaks.
    ///
    /// Known: the tuning and length; the strings' tensions (about 290 N
    /// on the E and the A, 285 on the D, 280 on the G) and so their
    /// impedances; the air resonance near 60 Hz and the first strong
    /// resonance of the box near 105; a bow of 135 g with 0.56 m of hair
    /// (the French pattern).
    ///
    /// Scaled from the cello, not known: the modes about those two (the
    /// cello's, in the same order), how readily they move (a third as
    /// ready: plates three times as heavy) and how thick the plates'
    /// modes lie (half as far apart again); where the strings lose their
    /// top (the cello's, a period for a period: each string's as much
    /// lower as its note is), how long they ring and how stiff they are; the bridge's resonance (the
    /// cello's, lowered as the box is longer); what moving the hand costs
    /// (less than a cellist's: a bassist's hand holds a tone, and moves
    /// for most notes).
    ///
    /// Its player's bow, from the bench and from the Prelude played on it:
    /// nearer the bridge than a cellist's and a little heavier (heavier
    /// still, and its upper strings are dragged flat), and gathering its
    /// speed after a turn in half the time the cellist's rule would give
    /// strings so heavy (a note is over before a slower bow has spoken).
    ///
    /// Its strings' stiffness is taken as a cello's, string for string (not
    /// known).
    ///
    /// **Heard beside a real one** (TinySOL's contrabass): even to 1.2 kHz,
    /// then falling, by 2.5 kHz 13 dB on the E string and 5 on the G.
    pub const BASS: Size = Size {
        name: "bass",
        over: 2,
        strings: [
            Strung {
                hz: 41.203,
                z: 3.32,
                ring: (4.5, 1.0),
                stiff: 7e-5,
                top: 1300.0,
                twist: 2.5,
                bends: 4,
            },
            Strung {
                hz: 55.0,
                z: 2.49,
                ring: (4.0, 1.0),
                stiff: 7.5e-5,
                top: 1800.0,
                twist: 2.5,
                bends: 4,
            },
            Strung {
                hz: 73.416,
                z: 1.83,
                ring: (3.5, 1.0),
                stiff: 5.6e-5,
                top: 2400.0,
                twist: 2.5,
                bends: 4,
            },
            Strung {
                hz: 97.999,
                z: 1.35,
                ring: (3.0, 1.0),
                stiff: 3.7e-5,
                top: 3500.0,
                twist: 2.5,
                bends: 4,
            },
        ],
        length: 1.06,
        body: Wood {
            signature: [
                (60.0, 9.0, 0.11, 1.4),
                (84.0, 15.0, 0.04, 0.3),
                (105.0, 11.0, 0.48, 1.6),
                (118.0, 11.0, 0.77, 1.8),
                (137.0, 17.5, 0.26, 1.0),
                (161.0, 17.5, 0.35, 1.2),
                (182.0, 16.0, 0.26, 0.9),
                (205.0, 16.0, 0.32, 1.0),
            ],
            from: 220.0,
            apart: 11.0,
            to: 9000.0,
            many: 1300.0,
            ready: 0.225,
            plates: 0.7,
            bridge: 2000.0,
            hill: 1.2,
            solid: 0.8,
            bounce: 14_000.0,
            sharp: (36.0, 24.0),
            large: 270.0,
            lobed: 340.0,
        },
        arc: 0.095,
        apart: 0.28,
        hair: 0.56,
        ribbon: 0.013,
        hair_ea: 6.0e4,
        grit: 0.02,
        spring: 2500.0,
        bow: 0.135,
        player: Playing {
            fingers: TONE,
            up: 17,
            sings: 17,
            low: 1,
            high: 7,
            top: 15,
            shift: (1.0, 0.35),
            hair: 0.53,
            ends: 0.04,
            plain: 2.8,
            place: 0.085,
            weight: 0.9,
            flat: 0.6,
            leans: 0.5,
            catches: 0.9,
            dips: 0.6,
            lets: 1.0,
            wander: 1.0,
            feels: (0.5, 0.4, 0.12),
            bite: 1.4,
            rise: 0.35,
            even: 1.83,
            scoop: 0.0,
            rock: 5.0,
            wide: 15.0,
        },
        ear: &BASS_EAR,
    };

    /// The violin as a fiddler plays it: the bow nearer the bridge, no vibrato, the
    /// finger sliding up into each note.
    pub const FIDDLE: Size = Size {
        name: "fiddle",
        player: Playing {
            place: 0.8 * Size::VIOLIN.player.place,
            scoop: 0.7,
            wide: 0.0,
            ..Size::VIOLIN.player
        },
        ..Size::VIOLIN
    };

    /// A low section's instrument, between a cello and a bass: E1, B1, F#2,
    /// C#3 on a cello's strings tuned down on a bass's box, bowed far from
    /// the bridge. It is no instrument one buys: it is what one player of a
    /// low choir plays any note of a low chord on.
    pub const LOW: Size = Size {
        name: "low",
        over: 1,
        strings: [
            Strung {
                hz: 41.203,
                top: 800.0,
                ring: (3.2, 1.0),
                ..Size::CELLO.strings[0]
            },
            Strung {
                hz: 61.735,
                top: 1080.0,
                ring: (2.6, 1.0),
                ..Size::CELLO.strings[1]
            },
            Strung {
                hz: 92.499,
                top: 1400.0,
                ring: (2.6, 1.0),
                ..Size::CELLO.strings[2]
            },
            Strung {
                hz: 138.591,
                top: 1750.0,
                ring: (2.6, 1.0),
                ..Size::CELLO.strings[3]
            },
        ],
        // (Several boxes sounding together: no mode of one of them stands
        // out, so they are few, and broad enough to meet.)
        body: Wood {
            apart: 30.0,
            to: 6000.0,
            sharp: (14.0, 10.0),
            ..Size::BASS.body
        },
        player: Playing {
            up: 22,
            sings: 22,
            dips: 0.6,
            top: 18,
            place: 0.16,
            plain: 4.0,
            weight: 0.75,
            wide: 8.0,
            ..Size::CELLO.player
        },
        ear: &LOW_EAR,
        ..Size::CELLO
    };

    /// The family, smallest first.
    pub const ALL: [Size; 4] = [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS];

    /// The same strings and hands on another body, each in octaves: a `larger`
    /// box (its modes, and the bridge's, lie that much lower), a `harder` bridge
    /// (its resonance higher) and wood that `rings` longer.
    pub fn built(&self, [larger, harder, rings]: [f32; 3]) -> Size {
        let mut size = *self;
        let [lower, harder, rings] = [-larger, harder, rings].map(|by| 2f64.powf(f64::from(by)));
        let b = &mut size.body;
        for mode in &mut b.signature {
            mode.0 *= lower;
            mode.1 *= rings;
        }
        for hz in [
            &mut b.from,
            &mut b.apart,
            &mut b.many,
            &mut b.bridge,
            &mut b.large,
            &mut b.lobed,
        ] {
            *hz *= lower;
        }
        b.bridge *= harder;
        b.sharp = (b.sharp.0 * rings, b.sharp.1 * rings);
        size
    }

    /// The size called `name`.
    pub fn named(name: &str) -> Option<Size> {
        Size::ALL.into_iter().find(|s| s.name == name)
    }

    /// The open pitch of `string` (Hz; lowest 0).
    pub fn hz(&self, string: usize) -> f32 {
        self.strings.get(string).map_or(0.0, |s| s.hz)
    }

    /// The open pitch of `string` as a note (MIDI, the nearest semitone).
    pub fn midi(&self, string: usize) -> f32 {
        (69.0 + 12.0 * (self.hz(string).max(1.0) / 440.0).log2()).round()
    }

    /// The wave impedance of `string` (kg/s).
    pub fn z(&self, string: usize) -> f32 {
        self.strings.get(string).map_or(1.0, |s| s.z)
    }

    /// The angle of a bow level on string `string` (lowest 0; between
    /// two strings for a half: 1.5 is the middle pair's double stop).
    pub fn on(&self, string: f32) -> f32 {
        (string - 1.5) * self.apart
    }

    // The bridge is symmetric: normals to the two strings on the
    // positive side give the other two by reflection.
    pub(super) fn normals(&self) -> [(f32, f32); 2] {
        [self.on(2.0).sin_cos(), self.on(3.0).sin_cos()]
    }

    /// How the bow's weight falls on the strings: the hair is a straight
    /// line leaning at `angle` over strings that lie on an arc, and sinks
    /// until what it presses holds its weight.
    pub fn weight(&self, angle: f32, force: f32) -> [f32; STRINGS] {
        if force.is_nan() || force <= 0.0 {
            return [0.0; STRINGS];
        }
        self.pressed(angle, force, self.normals())
    }

    /// The bow is touching. Project the four normals onto its normal.
    pub(super) fn pressed(
        &self,
        angle: f32,
        force: f32,
        [(si, ci), (so, co)]: [(f32, f32); 2],
    ) -> [f32; STRINGS] {
        let (s, c) = angle.sin_cos();
        let (u, v) = (c * ci, s * si);
        let (x, y) = (c * co, s * so);
        let under = [x - y, u - v, u + v, x + y].map(|h| self.arc * (1.0 - h));

        // Only the ordered heights enter the depth calculation. Leave
        // `under` in string order for distributing the weight afterwards.
        let pair = |a: f32, b: f32| (a.min(b), a.max(b));
        let [a, b, c, d] = under;
        let (a, b) = pair(a, b);
        let (c, d) = pair(c, d);
        let (a, c) = pair(a, c);
        let (b, d) = pair(b, d);
        let (b, c) = pair(b, c);
        let sink = force / self.spring;
        let mut sum = a;
        let mut depth = sink + sum;
        for (h, count) in [(b, 2.0), (c, 3.0), (d, 4.0)] {
            if depth <= h {
                break;
            }
            sum += h;
            depth = (sink + sum) / count;
        }
        under.map(|h| self.spring * (depth - h).max(0.0))
    }
}
