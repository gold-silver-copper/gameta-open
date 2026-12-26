//! What rings when it is struck: bars (marimba, vibraphone,
//! glockenspiel, balafon, saron), bells, kettles, gongs, a bowl, an
//! electric piano's tines, a music box's teeth and timpani.
//!
//! A struck thing rings in its own modes, each a pitch that dies away
//! at its own pace, and they are not a harmonic series. What is here is
//! the modes of each thing, the mallet that rings them, and what stands
//! under or around it.
//!
//! The modes.
//! - A bar is a beam free at both ends (Euler and Bernoulli's): its
//!   modes are at 1 : 2.756 : 5.404 : 8.933 : 13.34 of the lowest, and
//!   how much each moves at a place along the bar is the beam's own
//!   shape there (at the middle the second and the fourth do not move
//!   at all). A maker cuts an arch under a marimba's or a vibraphone's
//!   bar until the second and third are at 4 and 10: that is two
//!   numbers of the bar, not another table. How long each mode rings
//!   is the stuff's loss: one law a material (rosewood gives up its
//!   highs in a tenth of a second, aluminium and steel ring for
//!   seconds), and the cords it lies on, at the lowest mode's nodes,
//!   which take from every mode but that one. The marimba's, the
//!   vibraphone's and the glockenspiel's losses, contact times and how
//!   loud their higher modes are heard are read from recorded bars
//!   (Iowa's): in the low half of a marimba or a vibraphone the third
//!   mode is the loudest thing at the stroke, and gone in a fifth of a
//!   second or so. The other bars' laws are fitted to how long such bars
//!   are heard to ring; the plain bar's ratios and shapes are the
//!   beam equation's. An arched bar is given the plain bar's shapes
//!   (its nodes lie a little elsewhere: an approximation), and its
//!   fourth and fifth modes are assumed to go up as its third did.
//! - A bell has the five partials a founder tunes (hum, prime, tierce,
//!   quint, nominal: 0.5, 1, 1.2, 1.5, 2 of the note; the tierce is a
//!   minor third over the prime, which is why a bell sounds like a
//!   bell) and over them the rim's own row, wider than a harmonic
//!   series. Where they stand, how loud each is at the stroke and how
//!   long it rings are read from two church bells. No bell is round:
//!   each partial is two a little apart, and they beat. A small
//!   bell's rings are shorter as its pitch is higher.
//! - A tine and a tooth are rods held at one end (cantilevers): their
//!   modes are at the squares of the beam's wave numbers, 1 : 6.27 :
//!   17.55 : 34.39. A Rhodes tine is heard through a magnetic pickup,
//!   not the air ([`Pickup`]); a timpano's head is a membrane the air
//!   in its kettle tunes to 1 : 1.50 : 1.98 : 2.44 : 2.91.
//! - Kettles and gongs (bonang, kenong, kempul, the great gong) are
//!   bossed plates with a few low modes; their ratios are the ones the
//!   voices before these had, fitted by ear and kept. The temple
//!   bell's ratios are of the kind measured on such things, and
//!   fitted. A bowl's are read from recordings of three of them
//!   (1 : 2.82 : 5.26 : 8.2 : 11.6 : 15.4, each a pair that beats).
//!
//! The mallet is a mass thrown at the bar on a spring that stiffens as
//! it is squeezed (Hertz: the force is the squeeze to a power: 1.5
//! for wood, brass and a clapper, more for yarn and felt). It is on
//! the bar for a time, and that time is shorter the faster it comes.
//! Its force over that time is what drives every mode, so a soft
//! mallet, long on the bar, cannot ring a high mode, and a harder
//! stroke is brighter: nothing scales a mode by hand. The bar moves
//! under the mallet and pushes it off (a light bar sooner than a
//! heavy one).
//!
//! Under a marimba's or a vibraphone's bar hangs a tube a quarter of
//! the note's wave long. It is one resonance here, tied both ways to
//! the bar's lowest mode: it takes that mode's energy and gives it to
//! the air, so the note is louder and shorter than the bar alone. (The
//! tie is weaker than the tube's own loss, as on the instruments: a
//! stronger one makes two notes of the one, a little apart.) (A
//! tube has more resonances, at 3 and 5 times the first: none meets a
//! mode of the bar, and they are left out.) A vibraphone's motor turns
//! a disc in the mouth of each tube: the tie is as strong as the mouth
//! is open, twice a turn, and nothing else is turned: what the tube
//! gives the air is its own swing, which follows the tie. A balafon's gourd has a membrane over a hole
//! that slaps when the gourd is loud.
//!
//! Fitted, not measured, beside what is said above: how much of each
//! mode is heard; a tube's tie, its sharpness and how much of it is
//! heard against the bar; the mallets' weights, contact times and
//! Hertz powers and the bars' weights (of the order of the things:
//! a 30 g yarn mallet, a clapper a few hundredths of its bell); the
//! second of a pair's share of the stroke and its shorter ring; how
//! much softer and harder the other mallets are; a mallet's speed at
//! full loudness; a balafon's and a saron's ratios; the plate's
//! numbers. A balafon's buzz is no membrane with a weight and a
//! tension: it is the gourd's own sound with a kink where a membrane
//! would lift, an effect on that sound. A bow on a bar's end and a stick
//! round a bowl are one friction law ([`Struck::bow`]), its numbers fitted. A mallet's own knock, a bar's
//! twisting modes and the trough under a saron are not here either.
//!
//! A gong's plate is thin and its swing is not small against its
//! thickness: the force that brings it back grows faster than the
//! swing (a cubic term, taken where the modes meet). So a gong struck
//! hard starts sharp and falls to its pitch as it dies away, and on a
//! tam-tam, a big flat plate with modes all the way up, the low modes
//! the beater rings feed the high ones over the first second: the
//! swell. A real tam-tam has thousands of modes and the cubic force
//! passes energy among those whose pitches add up; here its high
//! modes are a thinned set (one stands for many), too few for their
//! pitches to meet, so that passing is a rule on their energies and
//! not the plate's equation solved: a mode grows at a rate set by
//! how much more energy the modes under it have and by how much the
//! whole plate has, and the plate as a whole gives up exactly what it
//! gains (each mode by how much it has). So nothing is added: the swell is the stroke's own energy, later and higher; it
//! starts from the little the beater gave the high modes, grows
//! faster the harder the stroke, and a soft stroke has none.
//!
//! Who plays which note. An instrument is its bars: one for every
//! semitone of its range, all there from the start. A pitch is played
//! on the bar nearest it, and one outside the range is not played.
//! - A note is one stroke on its bar (a roll: strokes for as long as
//!   the note is held). A bar struck again is the same bar: the
//!   stroke's force is added to what rings, nothing is cut and
//!   nothing is stolen. The bar has the name of the last note struck
//!   on it ([`Struck::play`]).
//! - Two notes of one pitch asked in one sample are one stroke: the
//!   last asked is the note.
//! - A note's end (its length, or let go by name) reaches its bar
//!   only while the bar has that note's name: a roll stops, and the
//!   bar is damped if the note is one that is damped at its end (a
//!   vibraphone's under the pedal, a saron's pinched, a damped
//!   stroke). If a later note has the bar, nothing happens.
//! - The vibraphone's motor is one shaft: it turns or stands as the
//!   last note struck says.

use crate::Tag;
use crate::tube;
use std::f64::consts::TAU;

/// One partial of a bell, a kettle, a gong or a bowl.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Partial {
    /// Its pitch against the note's.
    pub ratio: f32,
    /// How much the beater's place moves in it.
    pub drive: f32,
    /// How much of it is heard.
    pub heard: f32,
    /// Seconds it rings (to 60 dB under) on the thing whose note is A 440.
    pub ring: f32,
    /// How far apart its two are, as a share of its pitch (none: it is one).
    pub split: f32,
}

const fn p(ratio: f32, drive: f32, heard: f32, ring: f32, split: f32) -> Partial {
    Partial {
        ratio,
        drive,
        heard,
        ring,
        split,
    }
}

/// How a mode moves away from where a thing is usually struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    /// A bell or a bowl, struck at its rim and from there up its wall: a
    /// mode of `n` waves round the rim moves the wall as the height to the
    /// power `n` (so the higher modes are lost first).
    Rim,
    /// A gong, a kettle or a head, struck at its middle and from there to
    /// its edge: each mode as a round membrane's (Bessel's J0; an
    /// approximation: a mode with lines across it is not one of those).
    Plate,
    /// A tine or a tooth: struck in one place.
    Rod,
}

/// What the modes of a struck thing are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modes {
    /// A bar free at both ends: where its second and third modes are
    /// (2.756 and 5.404 uncut; 4 and 10 with a marimba's arch), where
    /// along it the mallet lands (0 an end, 0.5 the middle), and its
    /// losses: a mode at `f` Hz rings 1 / (loss.0 + loss.1 f + cord c² f²)
    /// seconds, `c` how far the mode moves where the bar lies on its cords
    /// (at the lowest mode's nodes: that one alone does not feel them).
    /// `over` is how much better than the lowest its second and third are
    /// heard: the first number times the mode's ratio to the power of the
    /// second. (Those above them are faint, [`FAINTER`].)
    Bar {
        second: f32,
        third: f32,
        at: f32,
        loss: (f32, f32),
        cord: f32,
        over: (f32, f32),
    },
    /// A shell or a plate by its partials. A thing twice as high rings
    /// `2^-scale` as long.
    Shell {
        partials: &'static [Partial],
        scale: f32,
        moves: Moves,
    },
}

/// A mallet, a hammer, a clapper or a beater.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mallet {
    /// Its head's weight on a thing whose note is A 440 (kg), and how
    /// that goes with the note's pitch (a power: 0 one mallet for all;
    /// a bell's clapper is cast with its bell, -3).
    pub mass: (f32, f32),
    /// Seconds it is on a rigid thing when it comes at 1 m/s, at A 440,
    /// and how that goes with the pitch (a player takes harder mallets
    /// up the instrument; a clapper is as big as its bell).
    pub contact: (f32, f32),
    /// Hertz's power: 1.5 for what is hard, more for yarn and felt.
    pub power: f32,
    /// What it swallows as it is squeezed (s/m): it pushes harder going in
    /// than coming out. (One that gives all back pushes in an even pulse,
    /// with holes in its spectrum: a mode can fall into one as the stroke
    /// grows harder.)
    pub loss: f32,
}

/// A tube or a gourd under a bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tube {
    /// How strongly it is tied to the bar's lowest mode.
    pub tie: f32,
    /// How sharp its resonance is (its Q).
    pub q: f32,
    /// How much of it is heard, against the bar itself.
    pub heard: f32,
    /// Turns a second of the disc in its mouth (0: none).
    pub motor: f32,
    /// A membrane on it that slaps: how much, and how loud the gourd
    /// is when it starts.
    pub buzz: (f32, f32),
}

/// A thin plate's own way of ringing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// How fast its restoring force outgrows its swing.
    pub cubic: f32,
    /// High modes over its partials (a tam-tam's): how many, up to
    /// what pitch (Hz), and how long the lowest of them rings.
    pub modes: usize,
    pub top: f32,
    pub ring: f32,
    /// How fast a mode takes energy from the modes under it that have
    /// more (a second, for each m²/s² they have more and each m²/s²
    /// the whole plate has).
    pub feed: f32,
}

/// An electric piano's magnetic pickup, in front of the tip of a tine.
/// What it gives is how fast the field through its coil changes, and that
/// field is strongest where the tine's tip is in front of it and falls off
/// either side (as `1 / (1 + w²)` of the tip's place `w`, in widths of the
/// field). A tine swinging a little gives the note; one swinging past the
/// field's edges, played hard, gives its harmonics as well (the bark), and
/// a tine resting off the centre swings unlike either way (even ones).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pickup {
    /// Widths of the field the tip swings across at full loudness.
    pub reach: f32,
    /// Widths the tip rests off the field's centre (the voicing).
    pub offset: f32,
}

/// A struck instrument: what its bars are, what strikes them, what is
/// under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Idiophone {
    modes: Modes,
    mallet: Mallet,
    tube: Option<Tube>,
    sheet: Option<Sheet>,
    /// Two instruments tuned this many Hz apart (one as far under the
    /// note as the other is over it) and played as one, a gamelan's
    /// pair: 0 for one instrument.
    pair: f32,
    /// A bar's weight at A 440 (kg) and how it goes with the pitch.
    mass: (f32, f32),
    /// The lowest and the highest bar (MIDI).
    range: (f32, f32),
    /// A note is damped at its end (a pedal, a pinch).
    stops: bool,
    /// Seconds a damped bar rings.
    damped: f32,
    /// How loud, and how that leans with the pitch (a power).
    gain: (f32, f32),
    /// What hears it, where it is heard through a pickup (an electric
    /// piano's): none, the air.
    pickup: Option<Pickup>,
}

/// A church bell's partials, read from two of the cathedral's at Szeged (the
/// passing bell, C5, and the great Szent Gellért, E3): hum, prime, tierce and
/// quint, then the nominal and the row over it, the rim's modes of ever more
/// waves, which stand wider apart than a harmonic series (3.0, 4.16, 5.42,
/// 6.76, 8.15: the mean of the two, each within 2% of it). The nominal is the
/// loudest at a full stroke, 9 dB over the hum and 12 over prime and tierce; the
/// hum is what is left a minute later. Ring times: hum, prime and tierce from
/// the great bell's last fade, the nominal and the row over it from the
/// passing bell's first stroke.
const BELL: [Partial; 11] = [
    p(0.5, 1.0, 0.355, 23.0, 0.0012),
    p(1.0, 1.0, 0.25, 8.4, 0.0010),
    p(1.19, 1.0, 0.25, 10.0, 0.0030),
    p(1.5, 1.0, 0.04, 4.0, 0.0),
    p(2.0, 1.0, 1.0, 7.0, 0.0008),
    p(2.63, 1.0, 0.063, 4.0, 0.0),
    p(3.0, 1.0, 0.31, 5.0, 0.0006),
    p(4.16, 1.0, 0.355, 4.0, 0.0006),
    p(5.42, 1.0, 0.316, 3.0, 0.0),
    p(6.76, 1.0, 0.1, 2.2, 0.0),
    p(8.15, 1.0, 0.063, 1.6, 0.0),
];

/// A hung temple bell: wide partials not tuned to one another, the
/// hum slowly beating.
const TEMPLE: [Partial; 6] = [
    p(1.0, 1.0, 1.0, 5.0, 0.0030),
    p(2.32, 0.8, 0.55, 2.6, 0.0014),
    p(3.86, 0.6, 0.35, 1.5, 0.0),
    p(5.2, 0.5, 0.2, 0.9, 0.0),
    p(6.9, 0.4, 0.12, 0.6, 0.0),
    p(8.7, 0.3, 0.07, 0.4, 0.0),
];

/// A singing bowl: the rim's modes of two to seven waves round it, each a
/// pair (a bowl hammered by hand is not round). Pitches, ring times and how
/// far the two of the lowest pair stand apart are read from three struck
/// bowls (100, 352 and 358 Hz). Each mode moves the rim alike, and is heard
/// the better the higher it is, 2.2 dB an octave (`ratio^0.36`): with that
/// one law and a stick's time on the rim, the levels of all three come out
/// within 2 dB (rms). A wooden stick is on it for a third of a millisecond,
/// a padded one some ten times as long.
const BOWL: [Partial; 6] = [
    p(1.0, 1.0, 1.0, 22.0, 0.0080),
    p(2.82, 1.0, 1.45, 16.0, 0.0050),
    p(5.26, 1.0, 1.82, 9.5, 0.0040),
    p(8.2, 1.0, 2.13, 6.5, 0.0030),
    p(11.6, 1.0, 2.42, 3.6, 0.0030),
    p(15.4, 1.0, 2.68, 1.5, 0.0025),
];

const BONANG: [Partial; 4] = [
    p(1.0, 1.0, 1.0, 1.1, 0.0),
    p(2.42, 0.7, 0.3, 0.4, 0.0),
    p(3.2, 0.5, 0.14, 0.2, 0.0),
    p(4.6, 0.4, 0.08, 0.12, 0.0),
];

const KENONG: [Partial; 3] = [
    p(1.0, 1.0, 1.0, 1.8, 0.0030),
    p(2.75, 0.6, 0.2, 0.55, 0.0),
    p(4.2, 0.4, 0.08, 0.28, 0.0),
];

const KEMPUL: [Partial; 3] = [
    p(1.0, 1.0, 1.0, 1.4, 0.0050),
    p(2.0, 0.6, 0.35, 0.6, 0.0),
    p(2.9, 0.4, 0.14, 0.36, 0.0),
];

const GONG: [Partial; 5] = [
    p(1.0, 1.0, 1.0, 1.3, 0.0065),
    p(1.98, 0.7, 0.4, 0.8, 0.0),
    p(2.95, 0.5, 0.22, 0.5, 0.0),
    p(4.1, 0.4, 0.12, 0.3, 0.0),
    p(5.3, 0.3, 0.06, 0.18, 0.0),
];

/// A tam-tam's low modes: a flat plate's, close and not in tune.
const TAM_TAM: [Partial; 6] = [
    p(1.0, 1.0, 1.0, 1.5, 0.0040),
    p(1.52, 0.9, 0.9, 1.3, 0.0),
    p(2.13, 0.8, 0.8, 1.1, 0.0030),
    p(2.84, 0.7, 0.7, 0.9, 0.0),
    p(3.67, 0.6, 0.6, 0.8, 0.0),
    p(4.61, 0.5, 0.5, 0.7, 0.0),
];

/// A Rhodes piano's tine and its tonebar: the tine is a stiff rod held at
/// one end (a cantilever), whose second mode (6.27 times its first) is the
/// clang of the stroke, gone in a tenth of a second or two, and whose
/// third is fainter and shorter still. The tonebar, screwed to its root
/// and tuned to the note, is what makes the note ring for seconds: the
/// two are a pair a little apart that beat slowly.
const TINE: [Partial; 3] = [
    p(1.0, 1.0, 1.0, 2.6, 0.0004),
    p(6.267, 0.8, 0.55, 0.15, 0.0),
    p(17.55, 0.5, 0.3, 0.05, 0.0),
];

/// Worn electric piano tines: softer felt hammer, gentle beating on the
/// fundamental, and no brittle upper ping.
const WORN_TINE: [Partial; 2] = [
    p(1.0, 1.0, 1.0, 3.0, 0.0020),
    p(6.267, 0.40, 0.22, 0.10, 0.0),
];

/// A music box's tooth: a steel cantilever, its modes at the squares of
/// 1.875, 4.694, 7.855 and 10.996 (1 : 6.27 : 17.55 : 34.39, nearly the
/// squares of the odd numbers), the first ringing long and glassy, the
/// others a bright ping.
const TOOTH: [Partial; 4] = [
    p(1.0, 1.0, 1.0, 5.0, 0.0),
    p(6.267, 0.9, 0.6, 1.0, 0.0),
    p(17.547, 0.7, 0.35, 0.3, 0.0),
    p(34.386, 0.5, 0.2, 0.12, 0.0),
];

/// A timpano's head: a membrane over a kettle, whose air loads it so that
/// its (1,1), (2,1), (3,1), (4,1) and (5,1) modes stand at 1 : 1.50 : 1.98 :
/// 2.44 : 2.91, nearly a harmonic series on a missing fundamental (Rossing's
/// measurements of a kettle drum), and that is why it has a pitch. Over
/// them lie the head's higher modes, not in tune with anything and short
/// (a hard stroke's crack: a soft mallet, long on the head, leaves them
/// out). Its lowest mode, the head pumping the air in and out, radiates
/// its energy at once: a thud, gone in a moment.
const KETTLE: [Partial; 12] = [
    p(1.0, 1.0, 1.0, 0.75, 0.0),
    p(1.5, 0.9, 0.9, 0.6, 0.0),
    p(1.98, 0.85, 0.85, 0.5, 0.0),
    p(2.44, 0.8, 0.8, 0.38, 0.0),
    p(2.91, 0.75, 0.75, 0.3, 0.0),
    p(3.36, 0.7, 0.7, 0.25, 0.0),
    p(3.82, 0.7, 0.7, 0.22, 0.0),
    p(4.27, 0.65, 0.65, 0.2, 0.0),
    p(4.95, 0.6, 0.6, 0.18, 0.0),
    p(5.7, 0.6, 0.6, 0.15, 0.0),
    p(6.6, 0.55, 0.55, 0.12, 0.0),
    p(0.63, 0.5, 0.3, 0.08, 0.0),
];

const NO_TUBE: Tube = Tube {
    tie: 0.0,
    q: 30.0,
    heard: 0.0,
    motor: 0.0,
    buzz: (0.0, 1.0),
};

impl Idiophone {
    /// A concert marimba: rosewood bars arched to 1 : 4 : 10, a tube
    /// under each, yarn mallets. C2 to C7.
    pub const MARIMBA: Idiophone = Idiophone {
        modes: Modes::Bar {
            second: 4.0,
            third: 10.0,
            at: 0.48,
            loss: (0.11, 0.0014),
            cord: 5e-7,
            over: (4.9, 0.0),
        },
        mallet: Mallet {
            mass: (0.03, 0.0),
            contact: (0.00056, -0.47),
            power: 2.3,
            loss: 0.2,
        },
        tube: Some(Tube {
            tie: 0.0087,
            q: 20.0,
            heard: 25.3,
            ..NO_TUBE
        }),
        sheet: None,
        pair: 0.0,
        mass: (0.15, -0.6),
        range: (36.0, 96.0),
        stops: false,
        damped: 0.09,
        gain: (0.0508, -0.33),
        pickup: None,
    };

    /// A vibraphone: aluminium bars arched to 1 : 4 : 10, tubes with
    /// the motor's discs in their mouths, cord mallets, a damper under
    /// a pedal. F3 to F6.
    pub const VIBES: Idiophone = Idiophone {
        modes: Modes::Bar {
            second: 4.0,
            third: 10.0,
            at: 0.488,
            loss: (0.05, 0.00002),
            cord: 2e-7,
            over: (1.6, 0.65),
        },
        mallet: Mallet {
            mass: (0.03, 0.0),
            contact: (0.00058, -0.2),
            power: 2.0,
            loss: 0.2,
        },
        tube: Some(Tube {
            tie: 0.0013,
            heard: 144.0,
            motor: 2.5,
            ..NO_TUBE
        }),
        sheet: None,
        pair: 0.0,
        mass: (0.25, -0.5),
        range: (53.0, 89.0),
        stops: true,
        damped: 0.12,
        gain: (0.0605, -0.45),
        pickup: None,
    };

    /// A glockenspiel: plain steel bars (1 : 2.756 : 5.404), small
    /// hard mallets. It sounds G5 to C8.
    pub const GLOCKENSPIEL: Idiophone = Idiophone {
        modes: Modes::Bar {
            second: 2.756,
            third: 5.404,
            at: 0.45,
            loss: (0.09, 0.00002),
            cord: 1e-7,
            over: (1.0, 0.0),
        },
        mallet: Mallet {
            mass: (0.012, 0.0),
            contact: (0.00018, 0.0),
            power: 1.5,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (0.25, -0.5),
        range: (79.0, 108.0),
        stops: false,
        damped: 0.08,
        gain: (0.36, -0.13),
        pickup: None,
    };

    /// A balafon: wooden bars a little arched, a gourd under each with
    /// a membrane that buzzes, rubber-headed sticks. F2 to C6.
    pub const BALAFON: Idiophone = Idiophone {
        modes: Modes::Bar {
            second: 3.9,
            third: 9.2,
            at: 0.4,
            loss: (0.4, 0.005),
            cord: 0.0,
            over: (1.0, -0.3),
        },
        mallet: Mallet {
            mass: (0.025, 0.0),
            contact: (0.0009, -0.25),
            power: 1.8,
            loss: 0.0,
        },
        tube: Some(Tube {
            tie: 0.014,
            q: 16.0,
            heard: 5.0,
            motor: 0.0,
            buzz: (2.5, 0.25),
        }),
        sheet: None,
        pair: 0.0,
        mass: (0.12, -0.6),
        range: (41.0, 84.0),
        stops: false,
        damped: 0.07,
        gain: (0.218, -0.66),
        pickup: None,
    };

    /// A saron: bronze slabs over a trough, a wooden hammer, each note
    /// pinched as the next is struck; two tuned apart, so notes pulse.
    /// C4 to C7.
    pub const SARON: Idiophone = Idiophone {
        modes: Modes::Bar {
            second: 2.71,
            third: 5.2,
            at: 0.45,
            loss: (0.25, 0.0004),
            cord: 0.0,
            over: (1.0, -0.36),
        },
        mallet: Mallet {
            mass: (0.12, 0.0),
            contact: (0.00045, 0.0),
            power: 1.5,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 5.0,
        mass: (1.0, -0.4),
        range: (60.0, 96.0),
        stops: true,
        damped: 0.1,
        gain: (0.157, 0.0),
        pickup: None,
    };

    /// A bonang: small bronze kettles on cords, a cord-wound stick;
    /// two tuned apart. C4 to C6.
    pub const BONANG: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &BONANG,
            scale: 0.5,
            moves: Moves::Plate,
        },
        mallet: Mallet {
            mass: (0.08, 0.0),
            contact: (0.0015, -0.3),
            power: 2.0,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 4.0,
        mass: (2.0, -1.0),
        range: (60.0, 84.0),
        stops: false,
        damped: 0.1,
        gain: (1.063, -0.7),
        pickup: None,
    };

    /// A kenong: big bronze kettles, a padded stick. C4 to C5.
    pub const KENONG: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &KENONG,
            scale: 0.5,
            moves: Moves::Plate,
        },
        mallet: Mallet {
            mass: (0.15, 0.0),
            contact: (0.002, -0.3),
            power: 2.2,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (4.0, -1.0),
        range: (57.0, 76.0),
        stops: false,
        damped: 0.12,
        gain: (1.386, -0.78),
        pickup: None,
    };

    /// A kempul: hanging bossed gongs, a padded beater. C3 to C4.
    pub const KEMPUL: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &KEMPUL,
            scale: 0.5,
            moves: Moves::Plate,
        },
        mallet: Mallet {
            mass: (0.25, 0.0),
            contact: (0.0033, -0.5),
            power: 2.5,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (3.0, -1.5),
        range: (45.0, 64.0),
        stops: false,
        damped: 0.15,
        gain: (0.668, -1.3),
        pickup: None,
    };

    /// The great gong: a heavy bossed gong, its low pair beating, a
    /// big padded beater. E1 to C3.
    pub const GONG: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &GONG,
            scale: 1.0,
            moves: Moves::Plate,
        },
        mallet: Mallet {
            mass: (0.1, -1.0),
            contact: (0.0017, -1.0),
            power: 2.5,
            loss: 0.0,
        },
        tube: None,
        sheet: Some(Sheet {
            cubic: 2.5e5,
            modes: 0,
            top: 0.0,
            ring: 0.0,
            feed: 0.0,
        }),
        pair: 0.0,
        mass: (1.5, -1.5),
        range: (28.0, 48.0),
        stops: false,
        damped: 0.3,
        gain: (0.4, -0.6),
        pickup: None,
    };

    /// A tam-tam: a big flat gong with no boss and no one pitch, a
    /// heavy soft beater. Its "note" is its size: C1 to C2 (thirteen
    /// of them: each has high modes by the dozen, and a hard stroke
    /// wakes them all).
    pub const TAM_TAM: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &TAM_TAM,
            scale: 1.0,
            moves: Moves::Plate,
        },
        mallet: Mallet {
            mass: (0.1, -1.0),
            contact: (0.0012, -1.0),
            power: 2.5,
            loss: 0.0,
        },
        tube: None,
        sheet: Some(Sheet {
            cubic: 2.5e5,
            modes: 72,
            top: 8000.0,
            ring: 5.0,
            feed: 5000.0,
        }),
        pair: 0.0,
        mass: (1.0, -1.5),
        range: (24.0, 36.0),
        stops: false,
        damped: 0.4,
        gain: (0.153, -0.65),
        pickup: None,
    };

    /// Cast bells, one a note, each with its clapper: a great
    /// carillon's, from its bourdon to its smallest. C2 to C8.
    /// Its clapper is worn flat and broad where it lands, so it stiffens as it
    /// is squeezed: swung softly it is long on the bell and the hum leads; from
    /// a middling stroke up the nominal does. (Both church bells brighten so
    /// from their soft strokes to their full ones, by a tenth to a half; the
    /// numbers are fitted, and duller than theirs: a hammer four times as hard
    /// has their shine.)
    pub const BELL: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &BELL,
            scale: 1.0,
            moves: Moves::Rim,
        },
        mallet: Mallet {
            mass: (18.0, -3.0),
            contact: (0.0025, -1.0),
            power: 4.5,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (600.0, -3.0),
        range: (36.0, 108.0),
        stops: false,
        damped: 0.25,
        gain: (0.81, -0.06),
        pickup: None,
    };

    /// The same bells ([`Idiophone::BELL`]) struck from outside with a heavy
    /// padded beam, long on the rim however hard it comes: it leaves the
    /// nominal and all over it nearly silent, and the hum, prime and tierce
    /// carry the ring. C2 to C6.
    pub const DARK_BELL: Idiophone = Idiophone {
        mallet: Mallet {
            mass: (14.0, -3.0),
            contact: (0.003, -1.0),
            power: 2.0,
            loss: 0.0,
        },
        range: (36.0, 84.0),
        gain: (1.28, -0.44),
        ..Idiophone::BELL
    };

    /// A hung temple bell struck from outside with a wooden beam. C2
    /// to C4.
    pub const TEMPLE_BELL: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &TEMPLE,
            scale: 1.0,
            moves: Moves::Rim,
        },
        mallet: Mallet {
            mass: (10.0, -3.0),
            contact: (0.0011, -1.0),
            power: 2.0,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (300.0, -3.0),
        range: (36.0, 67.0),
        stops: false,
        damped: 0.3,
        gain: (0.806, -0.1),
        pickup: None,
    };

    /// A singing bowl struck on its rim with a padded stick. C3 to C6.
    pub const BOWL: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &BOWL,
            scale: 0.5,
            moves: Moves::Rim,
        },
        mallet: Mallet {
            mass: (0.05, 0.0),
            contact: (0.0015, -0.5),
            power: 2.2,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (0.6, -1.5),
        range: (48.0, 84.0),
        stops: false,
        damped: 0.2,
        gain: (0.36, -1.29),
        pickup: None,
    };

    /// A Rhodes electric piano: tines and tonebars ([`TINE`]) struck by
    /// neoprene-tipped hammers (soft and long on the tine when played
    /// gently, short and hard when played hard: the rubber stiffens as it
    /// is squeezed) and heard through a magnetic pickup a little off the
    /// tine's centre, which barks when the tine swings past its field
    /// ([`Pickup`]). Its stereo tremolo is a [`Tremolo`] after it. E1 to
    /// G7.
    pub const TINE: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &TINE,
            scale: 0.5,
            moves: Moves::Rod,
        },
        mallet: Mallet {
            mass: (0.02, 0.0),
            contact: (0.0012, -0.3),
            power: 2.6,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (0.1, -0.5),
        range: (28.0, 103.0),
        stops: true,
        damped: 0.12,
        gain: (0.5, -0.2),
        pickup: Some(Pickup {
            reach: 2.2,
            offset: 0.45,
        }),
    };

    /// Worn electric piano tines: soft felt hammer, warmer pickup, gentle
    /// beating, no upper chime. E1 to C7.
    pub const WORN_KEYS: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &WORN_TINE,
            scale: 0.5,
            moves: Moves::Rod,
        },
        mallet: Mallet {
            mass: (0.025, 0.0),
            contact: (0.0028, -0.3),
            power: 2.2,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (0.1, -0.5),
        range: (28.0, 96.0),
        stops: true,
        damped: 0.14,
        gain: (0.68, -0.2),
        pickup: Some(Pickup {
            reach: 2.6,
            offset: 0.65,
        }),
    };

    /// A music box: a steel comb whose teeth ([`TOOTH`]) are plucked by
    /// the pins of a turning cylinder, a hard short stick. C4 to C8.
    pub const TOOTH: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &TOOTH,
            scale: 0.7,
            moves: Moves::Rod,
        },
        mallet: Mallet {
            mass: (0.004, 0.0),
            contact: (0.00012, -0.2),
            power: 1.5,
            loss: 0.0,
        },
        tube: None,
        sheet: None,
        pair: 0.0,
        mass: (0.02, -0.5),
        range: (60.0, 108.0),
        stops: false,
        damped: 0.1,
        gain: (0.5, -0.2),
        pickup: None,
    };

    /// Timpani: kettle drums ([`KETTLE`]) struck with felt mallets, the
    /// felt stiffening steeply as it is squeezed (a Hertz power of 5), so a
    /// soft stroke is a long dark thud and a hard one is short and bright.
    /// D2 to C4.
    pub const TIMPANI: Idiophone = Idiophone {
        modes: Modes::Shell {
            partials: &KETTLE,
            scale: 1.0,
            moves: Moves::Plate,
        },
        mallet: Mallet {
            mass: (0.05, 0.0),
            contact: (0.008, 0.0),
            power: 5.0,
            loss: 0.0,
        },
        tube: None,
        // (The head's modes over those, a thinned set up to 3 kHz:
        // a membrane has hundreds, short, and only a hard stroke reaches
        // them.)
        sheet: Some(Sheet {
            cubic: 0.0,
            modes: 32,
            top: 3000.0,
            ring: 0.4,
            feed: 0.0,
        }),
        pair: 0.0,
        mass: (1.5, 0.0),
        range: (38.0, 60.0),
        stops: false,
        damped: 0.15,
        gain: (0.5, 0.0),
        pickup: None,
    };

    /// The lowest and the highest note it has a bar for (MIDI).
    pub fn range(&self) -> (f32, f32) {
        self.range
    }

    /// The bar that plays `note` (MIDI), counted from the lowest: the
    /// nearest, from the lowest bar to the highest; none for a pitch
    /// under the one or over the other. The one rule for what it
    /// reaches, strikes, lets go and takes over.
    pub fn bar(&self, note: f32) -> Option<usize> {
        let (low, top) = self.range;
        let has = (low - EDGE..=top + EDGE).contains(&note);
        let last = (top - low).round().max(0.0) as usize;
        has.then_some(((note - low).round().max(0.0) as usize).min(last))
    }

    /// Whether a note of it is damped at its end.
    pub fn stops(&self) -> bool {
        self.stops
    }

    /// Whether it has a motor (a vibraphone).
    pub fn motor(&self) -> bool {
        self.tube.is_some_and(|t| t.motor > 0.0)
    }

    /// Whether it can be struck in more than one place.
    pub fn moves(&self) -> bool {
        !matches!(
            self.modes,
            Modes::Shell {
                moves: Moves::Rod,
                ..
            }
        )
    }

    /// What its modes are.
    pub fn modes(&self) -> Modes {
        self.modes
    }

    /// The same instrument with its bars struck at another place (0 an
    /// end, 0.5 the middle): nothing changes on what is no bar.
    pub fn struck_at(mut self, place: f32) -> Idiophone {
        if let Modes::Bar { at, .. } = &mut self.modes {
            *at = place.clamp(0.0, 0.5);
        }
        self
    }

    /// The same bars with nothing under them.
    pub fn bare(mut self) -> Idiophone {
        self.tube = None;
        self
    }
}

/// How a note is struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    /// One stroke, as the instrument is played.
    Note,
    /// With a softer mallet: longer on the bar.
    Soft,
    /// With a harder one.
    Hard,
    /// Damped at the note's end (a hand on the bar).
    Damped,
    /// Left to ring past the note's end (the pedal down).
    Ring,
    /// The mallet left on the bar: a thud and little ring.
    Dead,
    /// Two mallets in turn for as long as the note is held.
    Roll,
    /// With the motor off (a vibraphone); a note on any other.
    Still,
}

/// What a player picks up for one stroke, against the mallet the
/// instrument comes with (1 and 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stick {
    /// How hard its head is: twice as hard is half as long on the bar
    /// ([`Stick::HARD`]).
    pub hard: f32,
    /// How heavy its head is, as a share of its own ([`Stick::WEIGHT`]).
    pub weight: f32,
    /// How far from its usual place it strikes: 0 there, 1 at a bar's end,
    /// near a gong's edge, half way up a bell's wall ([`Moves`]).
    pub place: f32,
    /// How long the thing rings, times its own ([`Stick::RING`]).
    pub ring: f32,
    /// How hard a bow leans on it, or a stick is rubbed round it, from the
    /// start (0 to 1; over 0 nothing strikes it): [`Struck::bow`].
    pub bow: f32,
}

impl Stick {
    /// The softest and the hardest head: from thick felt to bare wood or
    /// brass (a bowl's padded stick against a wooden one is some 5).
    pub const HARD: (f32, f32) = (0.25, 6.0);
    /// The lightest and the heaviest.
    pub const WEIGHT: (f32, f32) = (0.25, 4.0);
    /// The shortest and the longest a stroke rings, times its own (never
    /// over a minute, [`LONGEST`]).
    pub const RING: (f32, f32) = (0.1, 2.0);
    /// The instrument's own mallet.
    pub const OWN: Stick = Stick {
        hard: 1.0,
        weight: 1.0,
        place: 0.0,
        ring: 1.0,
        bow: 0.0,
    };

    /// The same within its bounds (what is no number is the mallet's own).
    fn held(self) -> Stick {
        let within =
            |v: f32, (lo, hi): (f32, f32)| if v.is_finite() { v.clamp(lo, hi) } else { 1.0 };
        Stick {
            hard: within(self.hard, Stick::HARD),
            weight: within(self.weight, Stick::WEIGHT),
            place: crate::unit(self.place),
            ring: within(self.ring, Stick::RING),
            bow: crate::unit(self.bow),
        }
    }
}

/// How fast a bow leant on with all its weight makes a bar's swing grow (a
/// second), beside what the bar loses.
const GRIP: f64 = 20.0;
/// How fast the bow is drawn, against how fast a stroke as loud swings the
/// bar.
const DRAWN: f64 = 0.7;
/// Seconds a bow takes to be laid on or lifted.
const LAID_ON: f64 = 0.03;
/// Seconds the longest mode of anything rings (to 60 dB under).
const LONGEST: f64 = 60.0;
/// Metres a second of a mallet at full loudness.
const SPEED: f64 = 3.0;
/// Strokes a second of a roll at C2, and how many more an octave up.
const ROLL: (f32, f32) = (8.0, 1.2);
/// How uneven a roll's strokes are (a share of the time between two).
const UNEVEN: f32 = 0.08;
/// A softer and a harder mallet: how long on the bar against the usual.
const SOFT: f32 = 1.9;
const HARD: f32 = 0.5;
/// Seconds a bar rings under a mallet left on it.
const DEAD: f32 = 0.05;
/// Samples between two looks at what still rings.
const LOOK: u32 = 256;
/// Mallets a bar can have on their way or on it at once (half for each
/// of a pair's instruments). A stroke that would need one more is not
/// played, and [`Struck::play`] says so.
const MALLETS: usize = 16;
/// How far past its end bars a pitch is still theirs (semitones): what
/// a pitch loses going to Hz and back, no more.
const EDGE: f32 = 1e-3;
/// Samples between two times a plate's modes feed one another.
const FEED: u32 = 16;
/// A plate's mode takes from one under it until it has this share of
/// its energy, one in so many.
const FULL: f64 = 4.0;
/// A mode quieter than this (m/s, squared) is still.
const STILL: f64 = 1e-12;
/// A bar whose every mode is quieter than this (m/s, squared: under the last
/// bit of a 16-bit file) is damped the rest of the way: what rings for a
/// minute is not worked out for a second one that nobody hears.
const GONE: f64 = 2.5e-10;
/// A plate's high mode fainter than this (m/s, squared) once the
/// beater is off is left out.
const FAINT: f64 = 1e-10;
/// The second of a pair is struck up to this long after the first (s).
const LATE: f32 = 0.008;

/// The free beam's wave numbers times its length, mode by mode.
const BEAM: [f64; 5] = [
    4.730_040_744_862_704,
    7.853_204_624_095_838,
    10.995_607_838_001_671,
    14.137_165_491_257_464,
    17.278_759_657_399_48,
];

/// How much of a bar's fourth and fifth modes is heard.
const FAINTER: f64 = 0.3;
/// Where a bar lies on its cords: the free beam's lowest nodes, this share
/// of its length from each end.
const CORDS: f64 = 0.2242;
/// Half the length a cord touches, as a share of the bar's.
const CORD_HALF: f64 = 0.03;
/// The nearest to a bar's end that a mallet still lands on it.
const BAR_END: f64 = 0.03;

/// How far the free beam's mode `n` (0 the lowest) moves at `x` (0 an
/// end, 1 the other; 2 at the ends).
pub fn beam(n: usize, x: f64) -> f64 {
    let Some(b) = BEAM.get(n).copied() else {
        return 0.0;
    };
    let s = (b.cosh() - b.cos()) / (b.sinh() - b.sin());
    let bx = b * x.clamp(0.0, 1.0);
    bx.cosh() + bx.cos() - s * (bx.sinh() + bx.sin())
}

/// Twice the integral of 1 / sqrt(1 - x^(a+1)) from 0 to 1: how long a
/// Hertz spring of power `a` holds a mass, in units of its greatest
/// squeeze over its speed.
fn hertz(power: f64) -> f64 {
    let n = 400;
    let p = power + 1.0;
    let sum: f64 = (0..n)
        .map(|i| {
            // (x = 1 - u^2 takes the end's steepness out.)
            let u = (f64::from(i) + 0.5) / f64::from(n);
            let x = 1.0 - u * u;
            2.0 * u / (1.0 - x.powf(p)).max(1e-12).sqrt()
        })
        .sum();
    2.0 * sum / f64::from(n)
}

/// How much a mode moves `place` of the way from where a thing is usually
/// struck, against how much it moves there: its number (of a bar), the root
/// of its pitch over the lowest one's.
fn moved(modes: Modes, order: usize, root: f64, place: f64) -> f64 {
    match modes {
        _ if place <= 0.0 => 1.0,
        Modes::Bar { at, .. } => {
            let own = f64::from(at);
            let usual = beam(order, own);
            if usual.abs() < 1e-6 {
                return 0.0;
            }
            beam(order, own + (BAR_END - own) * place) / usual
        }
        // (The lowest has two waves round the rim, and a mode's pitch goes
        // with the square of how many it has.)
        Modes::Shell {
            moves: Moves::Rim, ..
        } => (1.0 - 0.5 * place).powf(2.0 * root),
        Modes::Shell {
            moves: Moves::Plate,
            ..
        } => {
            let x = 1.8 * root * place;
            let turns = (0..32).map(|k| (x * (TAU * (f64::from(k) + 0.5) / 64.0).sin()).cos());
            turns.sum::<f64>() / 32.0
        }
        Modes::Shell {
            moves: Moves::Rod, ..
        } => 1.0,
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Mode {
    /// The turn and shrink a sample, now.
    c: f64,
    s: f64,
    /// Its velocity, and its swing times its angular frequency.
    re: f64,
    im: f64,
    /// The turn and shrink left alone, and under a hand.
    free: (f64, f64),
    held: (f64, f64),
    dead: (f64, f64),
    /// Metres a second a newton second gives it.
    push: f64,
    /// Its swing where the mallet lands, from `im`; and at a pickup's
    /// tine's tip, as a share of the first mode's at full loudness.
    lean: f64,
    tip: f64,
    heard: f64,
    /// How much it moves where a bow is drawn: a bar's end, else where a
    /// mallet lands.
    rub: f64,
    /// How much it moves where the mallet lands now, against its usual
    /// place; which mode of a bar it is; and the root of its pitch over the
    /// lowest one's.
    place: f64,
    order: usize,
    root: f64,
    /// Which of a pair of instruments it is of.
    second: bool,
}

/// A mallet on its way to a bar or on it.
#[derive(Clone, Copy, Debug, Default)]
struct Blow {
    /// Samples until it lands (none: no stroke).
    wait: Option<u32>,
    speed: f64,
    /// Its head's weight (kg) and its spring's stiffness.
    head: f64,
    stiff: f64,
    steps: u32,
    /// On the bar: where its head is and how fast.
    on: bool,
    y: f64,
    u: f64,
    age: u32,
    /// What it has given the bar so far (N s).
    given: f64,
    /// Which of a pair of instruments it strikes.
    second: bool,
    /// The sample it was thrown in.
    thrown: u64,
}

#[derive(Clone, Debug)]
struct Bar {
    modes: Box<[Mode]>,
    /// The modes that still ring: the first so many.
    awake: usize,
    /// The lowest mode of the first instrument.
    first: usize,
    /// The tube: its turn, its state, its tie to the bar a sample.
    tube: Mode,
    tie: f64,
    /// What of the gourd's sound is steady (a membrane's slap is one-sided).
    steady: f64,
    /// The mallets on their way or on the bar: half of them for each
    /// of a pair's instruments (strokes can come before the first has
    /// left).
    blows: [Blow; MALLETS],
    /// The mallet for this bar: its head's weight and its stiffness
    /// when it comes at 1 m/s.
    head: f64,
    stiff: f64,
    contact: f64,
    power: f64,
    swallows: f64,
    /// A roll's next stroke: samples until it.
    next: Option<u32>,
    /// The plate's stiffening (N for a metre cubed of swing; 0: none),
    /// the bar's weight (kg), and the root of twice the energy the
    /// stiffening holds now.
    cube: f64,
    mass: f64,
    drawn: f64,
    /// A plate's modes feeding the ones over them (they are in the
    /// order of their pitch then), and how fast.
    feeds: bool,
    feed: f64,
    fed: u32,
    /// The note that has the bar: its name, samples it is held yet,
    /// whether it is damped at its end, whether it is rolled.
    tag: Option<Tag>,
    left: u64,
    damps: bool,
    rolls: bool,
    hand: bool,
    strokes: u32,
    vel: f32,
    soft: f32,
    /// How heavy the mallet in the hand is against the bar's own.
    weight: f32,
    /// What a hand laid on the bar leaves of its swing a sample (1: no
    /// hand).
    laid: f64,
    /// A bow on it: how hard it is to lean (0 to 1) and how hard it does,
    /// and what it pushed with last (N).
    bow: f64,
    leans: f64,
    grips: f64,
    roll: f32,
    /// The sample it was last struck (two notes of one are one stroke).
    struck: u64,
    live: bool,
    /// A hush was the last thing done to it.
    hushed: bool,
    looked: u32,
    /// Samples since a mallet last landed.
    since: u32,
    gain: f64,
    /// The plate's swing where its modes meet.
    swing: f64,
    /// A pickup (its reach and offset), the field through its coil last
    /// sample, and the bar's period over 2π in samples (what the field's
    /// change is read against).
    pickup: Option<(f64, f64)>,
    flux: f64,
    per: f64,
    /// The pickup's coupling capacitor: what it last gave and was given,
    /// and how much it keeps a sample (a DC block at 20 Hz).
    coupled: (f64, f64),
    keep: f64,
    /// Per-bar expression: pitch bend ratio, linear output level, tilt
    /// timbre (-1..1), tilt 1-pole state, and clock when held.
    bent: f64,
    level: f32,
    timbre: f32,
    tilt_lp: f32,
    held_at: u64,
    owner: Option<u64>,
}

/// Bars, bells or gongs and what strikes them.
#[derive(Clone, Debug)]
pub struct Struck {
    body: Idiophone,
    rate: f64,
    seed: u32,
    bars: Vec<Bar>,
    /// The bars that sound.
    live: Vec<u16>,
    /// The motor: where its discs are (turns), whether it turns, and
    /// how open the tubes' mouths are.
    disc: f64,
    turns: bool,
    speed: f64,
    spin: f64,
    open: f64,
    clock: u64,
    strokes: u32,
    /// How far the sounding bars are bent from their pitch (a ratio).
    bent: f64,
    /// Max simultaneous held bars (for pool stealing) and steals since last read.
    hand: usize,
    steals: u32,
    /// One-pole tilt coefficient at 1500 Hz.
    tilt_a: f32,
}

impl Struck {
    pub fn new(rate: f32, body: Idiophone, seed: u32) -> Struck {
        let rate = f64::from(tube::rate(rate));
        let (low, top) = body.range;
        let count = ((top - low).round().max(0.0) as usize + 1).min(128);
        let bars: Vec<Bar> = (0..count)
            .map(|k| bar(rate, &body, crate::hz(low + k as f32)))
            .collect();
        Struck {
            body,
            rate,
            seed,
            live: Vec::with_capacity(bars.len()),
            bars,
            disc: 0.0,
            turns: body.motor(),
            speed: 1.0,
            spin: if body.motor() { 1.0 } else { 0.0 },
            open: 1.0,
            clock: 1,
            strokes: 0,
            bent: 1.0,
            hand: usize::MAX,
            steals: 0,
            tilt_a: (1.0 - (-TAU * 1_500.0 / rate).exp()) as f32,
        }
    }

    pub fn body(&self) -> &Idiophone {
        &self.body
    }

    /// The pitch (Hz) and the energy (m²/s²) of every mode of the
    /// bars that sound.
    #[cfg(test)]
    pub(crate) fn ringing(&self) -> Vec<(f64, f64)> {
        let bars = self
            .live
            .iter()
            .filter_map(|k| self.bars.get(usize::from(*k)));
        bars.flat_map(|b| b.modes.iter())
            .map(|m| {
                let hz = m.free.1.atan2(m.free.0) * self.rate / TAU;
                (hz, m.re * m.re + m.im * m.im)
            })
            .collect()
    }

    /// All the energy of the bars that sound (m²/s², as [`Struck::ringing`]),
    /// with what their plates' stiffening holds.
    #[cfg(test)]
    pub(crate) fn energy(&self) -> f64 {
        let modes: f64 = self.ringing().iter().map(|m| m.1).sum();
        let live = self.live.iter().map(|k| usize::from(*k));
        let bars = live.filter_map(|k| self.bars.get(k));
        modes + bars.map(|b| b.drawn * b.drawn / b.mass).sum::<f64>()
    }

    /// The most any bar has counted towards its plate's next feed.
    #[cfg(test)]
    pub(crate) fn fed(&self) -> u32 {
        self.bars.iter().map(|b| b.fed).max().unwrap_or(0)
    }

    /// The bar that plays `hz`: the nearest, if the range has it.
    fn bar_of(&self, hz: f32) -> Option<usize> {
        if !(hz.is_finite() && hz > 0.0) {
            return None;
        }
        let at = self.body.bar(69.0 + 12.0 * (hz / 440.0).log2())?;
        (at < self.bars.len()).then_some(at)
    }

    /// Strikes the bar of `hz` at `vel` (0 to 1), the note to last
    /// `hold` samples, named `tag` (none: no name) for
    /// [`Struck::release_note`]. Nothing for a pitch it has no bar for,
    /// or for no loudness. False only when the stroke was asked and could not be
    /// played: its bar has every mallet it can have on the way to it
    /// or on it ([`MALLETS`]: eight strokes within a few thousandths of
    /// a second on one bar).
    pub fn play(&mut self, stroke: Stroke, hz: f32, vel: f32, hold: u64, tag: Option<Tag>) -> bool {
        self.play_inner(
            stroke,
            hz,
            vel,
            hold,
            tag,
            None,
            (1.0, 0.0, 0.0),
            Stick::OWN,
        )
    }

    /// [`Struck::play`] with a `u64` note occurrence owner, initial per-bar
    /// expression `(gain, timbre, pitch_semitones)`, the mallet it is struck
    /// with, and pool stealing under [`Struck::hand`].
    #[allow(clippy::too_many_arguments)]
    pub fn play_at(
        &mut self,
        stroke: Stroke,
        hz: f32,
        vel: f32,
        hold: u64,
        owner: Option<u64>,
        shade: (f32, f32, f32),
        stick: Stick,
    ) -> bool {
        self.play_inner(stroke, hz, vel, hold, None, owner, shade, stick)
    }

    #[allow(clippy::too_many_arguments)]
    fn play_inner(
        &mut self,
        stroke: Stroke,
        hz: f32,
        vel: f32,
        hold: u64,
        tag: Option<Tag>,
        owner: Option<u64>,
        (gain, timbre, pitch_semi): (f32, f32, f32),
        stick: Stick,
    ) -> bool {
        let stick = stick.held();
        self.bent = 1.0;
        let Some(k) = self.bar_of(hz) else {
            return true;
        };
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.5)
        } else {
            0.0
        };
        if vel <= 0.0 {
            return true;
        }
        // (Asked twice in one sample: the one stroke, the last asked.
        // The first one's mallets are taken back.)
        let (clock, paired) = (self.clock, self.body.pair > 0.0);
        let Some(bar) = self.bars.get_mut(k) else {
            return true;
        };
        let again = bar.struck == clock;
        if again {
            for blow in bar.blows.iter_mut().filter(|b| b.thrown == clock) {
                *blow = Blow::default();
            }
        }
        if !bar.free(paired) {
            return false;
        }
        // Enforce pool limit across other held bars.
        if owner.is_some() && self.hand < usize::MAX {
            loop {
                let mut held = 0usize;
                let mut oldest: Option<(u64, usize)> = None;
                for (idx, b) in self.bars.iter().enumerate() {
                    if idx != k && b.owner.is_some() && b.left > 0 {
                        held += 1;
                        if oldest.is_none_or(|(at, _)| b.held_at < at) {
                            oldest = Some((b.held_at, idx));
                        }
                    }
                }
                if held < self.hand {
                    break;
                }
                let Some((_, victim)) = oldest else {
                    break;
                };
                if let Some(b) = self.bars.get_mut(victim) {
                    if b.live {
                        self.steals = self.steals.saturating_add(1);
                    }
                    b.owner = None;
                    b.tag = None;
                    b.ends();
                }
            }
        }
        if self.body.motor() {
            self.turns = stroke != Stroke::Still;
        }
        self.strokes = self.strokes.wrapping_add(1);
        let (rate, seed, clock) = (self.rate, self.seed, self.clock);
        let (stops, strokes, paired) = (self.body.stops, self.strokes, self.body.pair > 0.0);
        let modes = self.body.modes;
        let Some(bar) = self.bars.get_mut(k) else {
            return true;
        };
        bar.tag = tag;
        bar.owner = owner;
        bar.left = hold.max(1);
        bar.held_at = clock;
        bar.damps = match stroke {
            Stroke::Damped => true,
            Stroke::Ring => false,
            _ => stops,
        };
        bar.rolls = stroke == Stroke::Roll;
        bar.soft = match stroke {
            Stroke::Soft => SOFT,
            Stroke::Hard => HARD,
            _ => 1.0,
        } / stick.hard;
        (bar.weight, bar.laid) = (stick.weight, 1.0);
        bar.bow = f64::from(stick.bow);
        bar.rolls &= bar.bow <= 0.0;
        (bar.vel, bar.hand, bar.strokes) = (vel, false, strokes);
        bar.level = if gain.is_finite() {
            gain.clamp(0.0, 16.0)
        } else {
            1.0
        };
        bar.timbre = if timbre.is_finite() {
            timbre.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        // (A hand that was on the bar is off it: it rings freely. After
        // a hush it rings with this stroke alone.)
        if std::mem::take(&mut bar.hushed) {
            bar.still();
            bar.tilt_lp = 0.0;
        }
        bar.bent = 1.0;
        (bar.tube.c, bar.tube.s) = bar.tube.free;
        let dead = stroke == Stroke::Dead;
        let place = f64::from(stick.place);
        let shorter = 1.0 / f64::from(stick.ring) - 1.0;
        let longest = 0.001f64.powf(1.0 / (LONGEST * rate));
        for m in &mut bar.modes {
            (m.c, m.s) = if dead { m.dead } else { m.free };
            m.place = moved(modes, m.order, m.root, place);
            // (A mode that shrinks by r a sample shrinks by r^(1/ring).)
            let r = m.c.hypot(m.s);
            if shorter != 0.0 && !dead && r > 0.0 {
                let by = r.powf(shorter).min((longest / r).max(1.0));
                (m.c, m.s) = (m.c * by, m.s * by);
            }
        }
        if pitch_semi.is_finite() && pitch_semi != 0.0 {
            let p = pitch_semi.clamp(-12.0, 12.0);
            bar.bend_to(f64::from(2f32.powf(p / 12.0)));
        }
        bar.struck = clock;
        let struck = bar.bow <= 0.0;
        if struck {
            bar.throw(0, 0, vel, rate, clock);
        }
        if paired && struck {
            let late = LATE * tube::own(seed, strokes, 1);
            bar.throw(1, (f64::from(late) * rate) as u32, vel * 0.9, rate, clock);
        }
        bar.awake = bar.modes.len();
        if !bar.live {
            bar.live = true;
            if let Ok(k) = u16::try_from(k) {
                self.live.push(k);
            }
        }
        true
    }

    /// How fast its motor turns, times its own (0: its discs come to rest on
    /// edge, the tubes open).
    pub fn motor(&mut self, speed: f32) {
        if speed.is_finite() {
            self.speed = f64::from(speed.clamp(0.0, 8.0));
        }
    }

    /// Limits how many bars may be held simultaneously; notes beyond
    /// `notes` steal the oldest held bar (counted in [`Struck::steals`]).
    pub fn hand(&mut self, notes: usize) {
        self.hand = notes.max(1);
    }

    /// Steals counted since the last call.
    pub fn steals(&mut self) -> u32 {
        std::mem::take(&mut self.steals)
    }

    /// Number of bars in this instrument.
    pub fn bars_total(&self) -> usize {
        self.bars.len()
    }

    /// The occurrence owner currently holding bar `k`, if any.
    pub fn held_by(&self, k: usize) -> Option<u64> {
        self.bars
            .get(k)
            .filter(|b| b.left > 0)
            .and_then(|b| b.owner)
    }

    /// Releases the bar owned by `owner`. Returns true if found.
    pub fn release_owner(&mut self, owner: u64) -> bool {
        let Some(bar) = self
            .bars
            .iter_mut()
            .find(|b| b.owner == Some(owner) && b.left > 0)
        else {
            return false;
        };
        bar.owner = None;
        bar.tag = None;
        bar.ends();
        true
    }

    /// Per-bar expression: pitch bend in semitones (-12..12), linear gain,
    /// and tilt timbre (-1..1).
    pub fn express_bar(&mut self, k: usize, pitch_semi: f32, gain: f32, timbre: f32) {
        let Some(bar) = self.bars.get_mut(k) else {
            return;
        };
        let p = if pitch_semi.is_finite() {
            pitch_semi.clamp(-12.0, 12.0)
        } else {
            0.0
        };
        let ratio = if p == 0.0 {
            1.0
        } else {
            f64::from(2f32.powf(p / 12.0))
        };
        bar.bend_to(ratio);
        bar.level = if gain.is_finite() {
            gain.clamp(0.0, 16.0)
        } else {
            1.0
        };
        bar.timbre = if timbre.is_finite() {
            timbre.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    /// How firmly a hand lies on bar `k` while it rings: 0 not at all, 1 as
    /// a damper does (every mode gone in the instrument's damped time). It
    /// takes swing away and adds none, so it can be laid on and lifted at
    /// any time.
    pub fn lay_hand(&mut self, k: usize, firm: f32) {
        let gone = f64::from(self.body.damped).max(1e-3) * self.rate;
        if let Some(bar) = self.bars.get_mut(k) {
            let firm = f64::from(crate::unit(firm));
            bar.laid = if firm > 0.0 {
                0.001f64.powf(firm / gone)
            } else {
                1.0
            };
        }
    }

    /// How hard a bow leans on bar `k` while its note is held (0 none, 1
    /// with all its weight): on a bar's end, or a stick rubbed round a bowl.
    /// It grips and slips, so the bar swings itself up to about the loudness
    /// of its stroke, sooner the harder the bow leans, and stays there.
    pub fn bow(&mut self, k: usize, hard: f32) {
        if let Some(bar) = self.bars.get_mut(k) {
            bar.bow = f64::from(crate::unit(hard));
        }
    }

    /// Whether no bar is ringing or held.
    pub fn quiet(&self) -> bool {
        self.live.is_empty()
    }

    /// The note struck as `tag` ends now: its roll stops, and its bar
    /// is damped if it is a note damped at its end. Nothing if a later
    /// note has its bar, or none has that name. True if it was found.
    /// Every sounding bar's pitch `ratio` times its own (a quarter to four
    /// times; a bar struck later starts on its own pitch): each mode turned
    /// that much faster, ringing on as it rang.
    pub fn bend(&mut self, ratio: f32) {
        let ratio = if ratio.is_finite() {
            f64::from(ratio.clamp(0.25, 4.0))
        } else {
            1.0
        };
        let by = ratio / self.bent;
        if by == 1.0 {
            return;
        }
        self.bent = ratio;
        let turn = |m: &mut Mode| {
            let (size, angle) = (m.c.hypot(m.s), m.s.atan2(m.c) * by);
            (m.c, m.s) = (size * angle.cos(), size * angle.sin());
        };
        for &i in &self.live {
            if let Some(b) = self.bars.get_mut(usize::from(i)) {
                b.modes.iter_mut().for_each(turn);
                turn(&mut b.tube);
            }
        }
    }

    pub fn release_note(&mut self, tag: Tag) -> bool {
        let its = |b: &&mut Bar| b.tag == Some(tag) && b.left > 0;
        let Some(bar) = self.bars.iter_mut().find(its) else {
            return false;
        };
        bar.tag = None;
        bar.ends();
        true
    }

    /// A hand on everything: every roll stops and every bar is damped.
    /// A bar struck again before the hand has done (a song moved to
    /// where that bar is struck at once) is struck from silence: what
    /// it rang with is the place left.
    pub fn choke(&mut self) {
        for bar in &mut self.bars {
            bar.hushed = bar.live;
            (bar.left, bar.rolls, bar.tag, bar.owner, bar.next) = (0, false, None, None, None);
            (bar.bow, bar.leans, bar.grips) = (0.0, 0.0, 0.0);
            bar.blows = [Blow::default(); MALLETS];
            bar.damp();
        }
    }

    /// One sample.
    pub fn run(&mut self) -> f32 {
        self.clock += 1;
        // The motor's discs: a mouth is open as its disc stands on
        // edge, twice a turn; stopped, the discs stand open.
        let motor = self.body.tube.map_or(0.0, |t| f64::from(t.motor));
        if motor > 0.0 {
            // (The shaft does not stop or start in no time: it comes to
            // speed, and to rest with its discs on edge, in a tenth of
            // a second.)
            let wanted = if self.turns && self.speed > 0.0 {
                1.0
            } else {
                0.0
            };
            self.spin += (wanted - self.spin) * (10.0 / self.rate).min(1.0);
            self.disc = (self.disc + self.spin * self.speed * motor / self.rate).fract();
            let shut = 0.5 + 0.5 * (2.0 * TAU * self.disc).cos();
            self.open = 1.0 - self.spin * shut;
        }
        let (rate, seed, open, tilt_a) = (self.rate, self.seed, self.open, self.tilt_a);
        let tube = self.body.tube.unwrap_or(NO_TUBE);
        let mut out = 0.0;
        let mut k = 0;
        while let Some(at) = self.live.get(k).copied() {
            let Some(bar) = self.bars.get_mut(usize::from(at)) else {
                k += 1;
                continue;
            };
            let raw = bar.run(rate, seed, open, &tube);
            let mut y = raw as f32;
            bar.tilt_lp += tilt_a * (y - bar.tilt_lp);
            if bar.timbre != 0.0 {
                y = bar.tilt_lp + (1.0 + bar.timbre) * (y - bar.tilt_lp);
                out += f64::from(y) * f64::from(bar.level);
            } else if bar.level != 1.0 {
                out += raw * f64::from(bar.level);
            } else {
                out += raw;
            }
            if bar.live {
                k += 1;
            } else {
                bar.tag = None;
                bar.owner = None;
                bar.tilt_lp = 0.0;
                self.live.swap_remove(k);
            }
        }
        if !out.is_finite() {
            for bar in &mut self.bars {
                bar.silence();
            }
            self.live.clear();
            return 0.0;
        }
        out as f32
    }
}

/// A bar of `body` whose note is `hz`: its modes, its tube, its mallet.
fn bar(rate: f64, body: &Idiophone, hz: f32) -> Bar {
    let f = f64::from(hz);
    let up = f / 440.0;
    let mass = f64::from(body.mass.0) * up.powf(f64::from(body.mass.1));
    let turn = |f: f64, t60: f64| -> (f64, f64) {
        let w = TAU * f / rate;
        if !(w > 0.0 && w < 0.45 * TAU) {
            return (0.0, 0.0);
        }
        let r = 0.001f64.powf(1.0 / (t60.max(1e-4) * rate));
        (r * w.cos(), r * w.sin())
    };
    let damped = f64::from(body.damped);
    // Each mode: its pitch, its drive, what is heard of it, its ring.
    let mut listed: Vec<(f64, f64, f64, f64, bool)> = Vec::new();
    let pairs: &[(f64, bool)] = if body.pair > 0.0 {
        &[(0.0, false), (1.0, true)]
    } else {
        &[(0.0, false)]
    };
    for (over, second) in pairs.iter().copied() {
        // (A pair lies about the note: one under it, one over.)
        let shift = (over - 0.5) * f64::from(body.pair) * pairs.len().saturating_sub(1) as f64;
        match body.modes {
            Modes::Bar {
                second: two,
                third,
                at,
                loss,
                cord,
                over,
            } => {
                // (The modes over the third go up with it.)
                let lift = f64::from(third) / 5.404;
                let ratios = [
                    1.0,
                    f64::from(two),
                    f64::from(third),
                    8.933 * lift,
                    13.34 * lift,
                ];
                for (n, ratio) in ratios.into_iter().enumerate() {
                    let fm = (f + shift) * ratio;
                    let heard = match n {
                        0 => 1.0,
                        1 | 2 => f64::from(over.0) * ratio.powf(f64::from(over.1)),
                        _ => FAINTER,
                    };
                    // (A cord touches the bar over a little of its length.)
                    let sides = [CORDS - CORD_HALF, CORDS + CORD_HALF];
                    let moves = sides.map(|x| beam(n, x).powi(2)).iter().sum::<f64>() / 2.0;
                    let rub = f64::from(cord) * moves * fm * fm;
                    let ring = 1.0 / (f64::from(loss.0) + f64::from(loss.1) * fm + rub);
                    listed.push((fm, beam(n, f64::from(at)), heard, ring, second));
                }
            }
            Modes::Shell {
                partials, scale, ..
            } => {
                let long = up.powf(-f64::from(scale));
                for part in partials {
                    let fm = (f + shift) * f64::from(part.ratio);
                    let ring = (f64::from(part.ring) * long).min(LONGEST);
                    let (drive, heard) = (f64::from(part.drive), f64::from(part.heard));
                    if part.split > 0.0 {
                        // (Two, about the partial's place: the beater
                        // is nearer one's swing than the other's.)
                        let half = 0.5 * f64::from(part.split);
                        listed.push((fm * (1.0 - half), drive, heard, ring, second));
                        let other = fm * (1.0 + half);
                        listed.push((other, 0.6 * drive, 0.8 * heard, ring * 0.93, second));
                    } else {
                        listed.push((fm, drive, heard, ring, second));
                    }
                }
            }
        }
    }
    // A plate's high modes: a thinned set from over its partials to its
    // top, nearer together than a harmonic series and never in one.
    if let Some(sheet) = body.sheet.filter(|s| s.modes > 0) {
        let from = listed.iter().map(|m| m.0).fold(f, f64::max) * 1.15;
        let top = f64::from(sheet.top).max(from * 2.0);
        for n in 0..sheet.modes {
            let own = |which| f64::from(tube::own(0x7A37, n as u32, which));
            let along = (n as f64 + 0.25 + 0.5 * own(1)) / sheet.modes as f64;
            // (A plate's modes are even in pitch squared's root: as
            // many in each band of the same width.)
            let fm = from + (top - from) * along;
            let ring = f64::from(sheet.ring) * (from / fm).sqrt();
            let drive = if own(2) > 0.5 { 0.7 } else { -0.7 };
            listed.push((fm, drive, 0.55, ring, false));
        }
    }
    // (The longest to ring first: the ones that die first are the last.
    // A plate whose modes feed one another has them by pitch.)
    let feeds = body.sheet.is_some_and(|s| s.modes > 0 && s.feed > 0.0);
    if feeds {
        listed.sort_by(|a, b| a.0.total_cmp(&b.0));
    } else {
        listed.sort_by(|a, b| b.3.total_cmp(&a.3));
    }
    let first = listed
        .iter()
        .position(|m| !m.4 && (m.0 - f).abs() < 1e-6 * f)
        .unwrap_or(0);
    // The mallet for this bar.
    let m = body.mallet;
    let head = f64::from(m.mass.0) * up.powf(f64::from(m.mass.1));
    // How far the first mode swings at full loudness (a mallet gives at
    // most twice its momentum), at the tip of a pickup's tine.
    let full = listed.get(first).map_or(1.0, |(fm, drive, heard, ..)| {
        heard * drive * 2.0 * head * SPEED / (mass * TAU * fm)
    });
    let lowest = listed.iter().map(|m| m.0).fold(f64::MAX, f64::min);
    let pitches: Vec<(f64, bool)> = listed.iter().map(|m| (m.0, m.4)).collect();
    let lower = |fm: f64, second: bool| {
        let under = pitches.iter().filter(|m| m.1 == second && m.0 < fm);
        under.count()
    };
    let modes: Box<[Mode]> = listed
        .into_iter()
        .map(|(fm, drive, heard, ring, second)| {
            let free = turn(fm, ring);
            let live = free != (0.0, 0.0);
            Mode {
                c: free.0,
                s: free.1,
                free,
                held: turn(fm, ring.min(damped)),
                dead: turn(fm, ring.min(f64::from(DEAD))),
                push: if live { drive / mass } else { 0.0 },
                lean: if live { drive / (TAU * fm) } else { 0.0 },
                tip: if live && full > 0.0 {
                    heard / (TAU * fm * full)
                } else {
                    0.0
                },
                heard: if live { heard } else { 0.0 },
                rub: match body.modes {
                    _ if !live => 0.0,
                    Modes::Bar { .. } => beam(lower(fm, second), BAR_END),
                    Modes::Shell { .. } => drive,
                },
                place: 1.0,
                order: lower(fm, second),
                root: (fm / lowest).max(0.0).sqrt(),
                second,
                ..Mode::default()
            }
        })
        .collect();
    // The tube: tuned to the bar, as sharp as its Q.
    let t = body.tube.unwrap_or(NO_TUBE);
    let q = f64::from(t.q).max(1.0);
    let free = turn(f, 6.91 * q / (std::f64::consts::PI * f));
    let tube = Mode {
        c: free.0,
        s: free.1,
        free,
        ..Mode::default()
    };
    let contact = f64::from(m.contact.0) * up.powf(f64::from(m.contact.1));
    let power = f64::from(m.power);
    // (At 1 m/s on a rigid thing it is on it for `contact`.)
    let squeeze = contact / hertz(power);
    let stiff = (power + 1.0) * head / (2.0 * squeeze.powf(power + 1.0));
    let octaves = (f / 65.4).log2().max(0.0) as f32;
    let cubic = body.sheet.map_or(0.0, |s| f64::from(s.cubic));
    Bar {
        awake: 0,
        first,
        tube,
        tie: f64::from(t.tie) * TAU * f / rate,
        steady: 0.0,
        blows: [Blow::default(); MALLETS],
        head,
        stiff,
        contact,
        power,
        swallows: f64::from(m.loss),
        next: None,
        feed: body.sheet.map_or(0.0, |s| f64::from(s.feed)),
        feeds,
        fed: 0,
        cube: cubic * (TAU * f).powi(2) * mass,
        mass,
        drawn: 0.0,
        tag: None,
        left: 0,
        damps: false,
        rolls: false,
        hand: false,
        strokes: 0,
        vel: 0.0,
        soft: 1.0,
        weight: 1.0,
        laid: 1.0,
        bow: 0.0,
        leans: 0.0,
        grips: 0.0,
        roll: (ROLL.0 + ROLL.1 * octaves).min(14.0),
        struck: 0,
        live: false,
        hushed: false,
        looked: 0,
        since: 0,
        gain: f64::from(body.gain.0) * up.powf(f64::from(body.gain.1)),
        swing: 0.0,
        pickup: body
            .pickup
            .map(|p| (f64::from(p.reach), f64::from(p.offset))),
        flux: 0.0,
        per: rate / (TAU * f),
        coupled: (0.0, 0.0),
        keep: 1.0 - TAU * 20.0 / rate,
        bent: 1.0,
        level: 1.0,
        timbre: 0.0,
        tilt_lp: 0.0,
        held_at: 0,
        owner: None,
        modes,
    }
}

impl Bar {
    /// A mallet is thrown at the bar (the first of a pair's, or the
    /// second's), to land in `wait` samples.
    fn throw(&mut self, which: usize, wait: u32, vel: f32, rate: f64, thrown: u64) {
        let power = self.power;
        let speed = SPEED * f64::from(vel);
        // (A softer mallet is longer on the bar: a softer spring.)
        let soft = f64::from(self.soft);
        // (A heavier head on a spring as much stiffer: as long on the bar.)
        let weight = f64::from(self.weight);
        let stiff = self.stiff * weight / soft.powf(power + 1.0);
        // How long it will be on the bar, and steps enough to follow it.
        let on = self.contact * soft * speed.max(0.05).powf(-(power - 1.0) / (power + 1.0));
        let steps = (24.0 / (on * rate).max(1e-3)).ceil().clamp(1.0, 64.0) as u32;
        // (A mallet of its own, one that is free: none on its way or
        // on the bar is ever taken back.)
        let second = which == 1;
        let mine = self
            .blows
            .iter_mut()
            .skip(MALLETS / 2 * usize::from(second));
        let free = mine.take(MALLETS / 2).find(|b| b.wait.is_none() && !b.on);
        if let Some(blow) = free {
            *blow = Blow {
                wait: Some(wait),
                speed,
                head: self.head * weight,
                stiff,
                steps,
                second,
                thrown,
                ..Blow::default()
            };
        }
    }

    /// Whether a stroke can be thrown now: a free mallet for each
    /// instrument.
    fn free(&self, paired: bool) -> bool {
        let idle = |b: &&Blow| b.wait.is_none() && !b.on;
        let (first, second) = self.blows.split_at(MALLETS / 2);
        first.iter().any(|b| idle(&b)) && (!paired || second.iter().any(|b| idle(&b)))
    }

    /// The note that has the bar is over: its roll stops, and a hand
    /// or the damper comes on if it is a note damped at its end.
    fn ends(&mut self) {
        (self.left, self.rolls, self.next) = (0, false, None);
        self.bow = 0.0;
        if self.damps {
            self.damp();
        }
    }

    /// Turns this bar's modes and resonator tube to pitch ratio `ratio`.
    fn bend_to(&mut self, ratio: f64) {
        let ratio = ratio.clamp(0.25, 4.0);
        let by = ratio / self.bent;
        if (by - 1.0).abs() < 1e-12 {
            return;
        }
        self.bent = ratio;
        let turn = |m: &mut Mode| {
            let (size, angle) = (m.c.hypot(m.s), m.s.atan2(m.c) * by);
            (m.c, m.s) = (size * angle.cos(), size * angle.sin());
        };
        self.modes.iter_mut().for_each(turn);
        turn(&mut self.tube);
    }

    /// A bow's push for a sample, and what is heard of it at once. Its
    /// friction is greatest a little over standing still against the bar and
    /// falls off the faster they pass: so the bar is pulled along, slips
    /// back, and swings itself up. The push and the speed it makes are found
    /// together (a few steps of Newton's).
    fn drawn_across(&mut self, dt: f64) -> f64 {
        self.leans += (self.bow - self.leans) * (dt / LAID_ON).min(1.0);
        if self.bow <= 0.0 && self.leans < 1e-4 {
            (self.leans, self.grips) = (0.0, 0.0);
            return 0.0;
        }
        self.awake = self.modes.len();
        let (mut speed, mut gives) = (0.0, 0.0);
        for m in self.modes.iter() {
            speed += m.rub * m.re;
            gives += m.rub * m.rub;
        }
        gives *= dt / self.mass;
        let (loss, end) = self.modes.get(self.first).map_or((0.0, 1.0), |m| {
            (-m.c.hypot(m.s).max(1e-9).ln() / dt, m.rub.abs())
        });
        // (A stroke gives the bar twice the head's own push.)
        let bow = DRAWN * end * 2.0 * self.head / self.mass * SPEED * f64::from(self.vel);
        if bow <= 0.0 {
            return 0.0;
        }
        let ends = end * end;
        let most = self.leans * (GRIP + 2.0 * loss) * 2.0 * bow * self.mass / (1.34 * ends);
        let friction = |x: f64| {
            let e = 2.0 * (0.5 - 2.0 * x * x).exp();
            (x * e, e * (1.0 - 4.0 * x * x))
        };
        let mut x = (bow - speed - gives * self.grips) / bow;
        for _ in 0..4 {
            let (f, slope) = friction(x);
            let off = x - (bow - speed - gives * most * f) / bow;
            x -= off / (1.0 + gives * most * slope / bow).max(0.2);
        }
        self.grips = most * friction(x).0;
        let push = self.grips * dt / self.mass;
        let mut heard = 0.0;
        for m in self.modes.iter_mut() {
            m.re += m.rub * push;
            heard += m.heard * m.rub * push;
        }
        heard
    }

    /// A hand or a damper on the bar: every mode rings short from now.
    fn damp(&mut self) {
        let by = self.bent;
        for m in &mut self.modes {
            let (c, s) = m.held;
            if by == 1.0 {
                (m.c, m.s) = (c, s);
            } else {
                let (size, angle) = (c.hypot(s), s.atan2(c) * by);
                (m.c, m.s) = (size * angle.cos(), size * angle.sin());
            }
        }
    }

    /// Nothing of it swings.
    fn still(&mut self) {
        for m in &mut self.modes {
            (m.re, m.im) = (0.0, 0.0);
        }
        self.flux = 0.0;
        self.coupled = (0.0, 0.0);
        (self.tube.re, self.tube.im) = (0.0, 0.0);
        (self.swing, self.steady, self.drawn) = (0.0, 0.0, 0.0);
    }

    fn silence(&mut self) {
        self.still();
        self.hushed = false;
        self.blows = [Blow::default(); MALLETS];
        (self.bow, self.leans, self.grips) = (0.0, 0.0, 0.0);
        (self.awake, self.live, self.left, self.next) = (0, false, 0, None);
        (self.swing, self.steady, self.drawn) = (0.0, 0.0, 0.0);
    }

    /// One sample of the bar, as it is heard.
    fn run(&mut self, rate: f64, seed: u32, open: f64, tube: &Tube) -> f64 {
        let dt = 1.0 / rate;
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 {
                self.ends();
            }
        }
        // A roll's next stroke: the other hand, a little uneven.
        if let Some(wait) = self.next {
            if wait == 0 {
                self.next = None;
                if self.rolls && self.left > 0 {
                    let hand = if self.hand { 0.88 } else { 1.0 };
                    let uneven = 1.0 + 0.1 * (tube::own(seed, self.strokes, 2) - 0.5);
                    let vel = self.vel * hand * uneven;
                    // (A roll's stroke with no mallet free is not thrown:
                    // the next one is.)
                    self.throw(0, 0, vel, rate, 0);
                    if self.modes.iter().any(|m| m.second) {
                        let late = LATE * tube::own(seed, self.strokes, 3);
                        self.throw(1, (f64::from(late) * rate) as u32, vel * 0.9, rate, 0);
                    }
                    self.awake = self.modes.len();
                }
            } else {
                self.next = Some(wait - 1);
            }
        }
        // The mallets: on their way, landing, on the bar.
        let mut jolt = [0.0f64; 2];
        let (power, awake) = (self.power, self.awake);
        let swallows = self.swallows;
        let (mut landed, mut any) = (false, false);
        for blow in self.blows.iter_mut() {
            let second = blow.second;
            let under = |modes: &[Mode]| -> f64 {
                let ringing = modes.iter().take(awake);
                ringing
                    .filter(|m| m.second == second)
                    .map(|m| m.lean * m.place * m.im)
                    .sum()
            };
            match blow.wait {
                Some(0) => {
                    *blow = Blow {
                        wait: None,
                        on: true,
                        y: under(&self.modes),
                        u: blow.speed,
                        age: 0,
                        given: 0.0,
                        ..*blow
                    };
                    landed |= !second;
                    any = true;
                }
                Some(wait) => blow.wait = Some(wait - 1),
                None => {}
            }
            if !blow.on {
                continue;
            }
            // The head on its spring against the bar where it is now.
            let w = under(&self.modes);
            // (How fast the bar moves away under it: a mode's speed there.)
            let moves: f64 = if swallows > 0.0 {
                let ringing = self.modes.iter().take(awake);
                ringing
                    .filter(|m| m.second == second)
                    .map(|m| m.push * m.place * m.re)
                    .sum::<f64>()
                    * self.mass
            } else {
                0.0
            };
            let h = dt / f64::from(blow.steps.max(1));
            let (mut squeeze, mut gave) = (0.0, 0.0);
            for _ in 0..blow.steps.max(1) {
                squeeze = blow.y - w;
                let force = if squeeze > 0.0 {
                    let held = 1.0 + swallows * (blow.u - moves);
                    blow.stiff * squeeze.powf(power) * held.max(0.0)
                } else {
                    0.0
                };
                blow.u -= force / blow.head * h;
                blow.y += blow.u * h;
                gave += force * h;
            }
            if let Some(jolt) = jolt.get_mut(usize::from(second)) {
                *jolt += gave;
            }
            blow.given += gave;
            blow.age = blow.age.saturating_add(1);
            // It has left the bar (or has given all a mallet can: it
            // cannot push more than twice what it came with).
            let spent = blow.given > 2.2 * blow.head * blow.speed;
            if (squeeze <= 0.0 && blow.u < 0.0) || spent || f64::from(blow.age) > 0.2 * rate {
                blow.on = false;
            }
        }
        // (A mallet that lands finds every mode of the bar there.)
        if any {
            self.awake = self.modes.len();
        }
        let awake = self.awake;
        self.since = if landed {
            0
        } else {
            self.since.saturating_add(1)
        };
        if landed && self.rolls && self.left > 1 {
            self.hand = !self.hand;
            self.strokes = self.strokes.wrapping_add(1);
            let early = 2.0 * tube::own(seed, self.strokes, 1) - 1.0;
            let between = rate as f32 / self.roll * (1.0 + UNEVEN * early);
            self.next = Some(between.max(1.0) as u32);
        }
        // The modes: each turns and shrinks, and takes what the mallet
        // gives it.
        let (mut heard, mut swing, mut tip) = (0.0, 0.0, 0.0);
        let (mut speed, mut yields) = (0.0, 0.0);
        for m in self.modes.iter_mut().take(awake) {
            let given = if m.second { jolt[1] } else { jolt[0] };
            let re = self.laid * (m.c * m.re - m.s * m.im) + m.push * m.place * given;
            let im = self.laid * (m.s * m.re + m.c * m.im);
            (m.re, m.im) = (re, im);
            heard += m.heard * re;
            swing += m.lean * im;
            tip += m.tip * im;
            speed += m.push * re;
            yields += m.push * m.push;
        }
        // The plate's own stiffening, where its modes meet: it brings the
        // swing back harder than in proportion. What it holds is kept as the
        // root of twice its energy (`drawn`), and what the modes lose to it
        // in a sample is exactly what it gains: however hard the stroke, the
        // plate never has more than it was given. (A force worked out from
        // the last sample's swing alone comes late to the high modes and
        // feeds them.)
        if self.cube > 0.0 {
            let bite = (0.5 * self.cube).sqrt() * self.swing * dt;
            let (speed, yields) = (self.mass * speed, self.mass * yields);
            let k = yields * bite * bite;
            let drawn = (self.drawn * (1.0 - k) + 2.0 * bite * speed) / (1.0 + k);
            let back = bite * (drawn + self.drawn);
            for m in self.modes.iter_mut().take(awake) {
                m.re -= m.push * back;
                heard -= m.heard * m.push * back;
            }
            // (It holds what the swing says: if rounding or a mode falling
            // silent has left it more, that goes; it is never given any.)
            let most = (0.5 * self.cube).sqrt() * swing * swing;
            let over = drawn - drawn.clamp(-most, most);
            self.drawn = drawn - over * (100.0 * dt).min(1.0);
        }
        if self.bow > 0.0 || self.leans > 0.0 {
            heard += self.drawn_across(dt);
        }
        // Through a pickup, what is heard is how fast the field through
        // its coil changes as the tine's tip swings in it.
        if let Some((reach, offset)) = self.pickup {
            let w = reach * tip - offset;
            let flux = 1.0 / (1.0 + w * w);
            let at_rest = 1.0 / (1.0 + offset * offset);
            let was = std::mem::replace(&mut self.flux, flux - at_rest);
            let coil = (self.flux - was) * self.per;
            // (Through the coupling capacitor: what the coil gives, its
            // slow drift taken out.)
            let (given, out) = self.coupled;
            heard = coil - given + self.keep * out;
            self.coupled = (coil, heard);
        }
        self.swing = swing;
        // The tube and the bar's lowest mode, each pushed by the
        // other's swing as far as the mouth is open.
        if self.tie > 0.0 {
            let tie = self.tie * open;
            let t = &mut self.tube;
            let low = self.modes.get_mut(self.first);
            let bar = low.as_ref().map_or(0.0, |m| m.im);
            let re = t.c * t.re - t.s * t.im + tie * bar;
            let im = t.s * t.re + t.c * t.im;
            (t.re, t.im) = (re, im);
            // (The bar by where the tube is now: each by the other's
            // old swing would lag, and pull the pitch.)
            if let Some(m) = low {
                m.re += tie * im;
            }
            // (What the tube gives the air is its own swing: the disc
            // shuts the tie, not the sound.)
            let mut air = f64::from(tube.heard) * re;
            // A membrane on the gourd: it lifts off its hole when the
            // gourd swings far one way, and what it adds then is not
            // steady.
            let (buzz, from) = (f64::from(tube.buzz.0), f64::from(tube.buzz.1));
            if buzz > 0.0 {
                let slap = buzz * (air - from).max(0.0);
                self.steady += (slap - self.steady) * (TAU * 30.0 * dt).min(1.0);
                air += slap - self.steady;
            }
            heard += air;
        }
        // A plate's modes feed the ones over them: a mode grows by
        // what the modes under it have more than it, as fast as it
        // rings already; then all are brought down together until the
        // plate has what it had: what the high modes gained the others
        // gave, each by how much it has.
        self.fed += u32::from(self.feeds);
        if self.fed >= FEED {
            self.fed = 0;
            let sum: f64 = self.modes.iter().map(|m| m.re * m.re + m.im * m.im).sum();
            // (The faster the more the whole plate swings: the force is
            // cubic, so what it passes goes with the energy squared.)
            let rate = self.feed * sum * f64::from(FEED) * dt;
            let (mut under, mut k, mut after) = (0.0, 0.0, 0.0);
            for m in self.modes.iter_mut() {
                let e = m.re * m.re + m.im * m.im;
                let grow = 1.0 + (rate * (under - FULL * k * e)).clamp(-0.2, 0.25);
                (under, k, after) = (under + e, k + 1.0, after + grow * e);
                let grow = grow.sqrt();
                m.re *= grow;
                m.im *= grow;
            }
            if after > 0.0 && sum > 0.0 {
                let keep = (sum / after).sqrt();
                for m in self.modes.iter_mut() {
                    m.re *= keep;
                    m.im *= keep;
                }
            }
        }
        // What has fallen silent is left out (the shortest to ring are
        // the last of the list); a plate's modes feed one another, so
        // they stay until all are silent.
        self.looked = self.looked.saturating_add(1);
        if self.looked >= LOOK {
            self.looked = 0;
            let still = |m: &Mode| m.re * m.re + m.im * m.im < STILL;
            let bowed = self.bow > 0.0 || self.leans > 0.0;
            let waits = bowed || self.blows.iter().any(|b| b.on || b.wait.is_some());
            if self.feeds {
                // (A plate's high modes that the stroke left faint are
                // fed too slowly to be heard before it dies away: once
                // the beater is off and a tenth of a second gone, the
                // highest of them are left out, down to the first that
                // rings.)
                let faint = |m: &Mode| m.re * m.re + m.im * m.im < FAINT;
                let settled = !waits && f64::from(self.since) > 0.1 * rate;
                while settled && self.awake > 0 && self.modes.get(self.awake - 1).is_none_or(faint)
                {
                    self.awake -= 1;
                }
            } else if self.cube > 0.0 {
                if !waits && self.modes.iter().all(still) {
                    self.awake = 0;
                }
            } else {
                // (Not while a mallet is on its way: the modes it will
                // ring are silent until it lands.)
                while !waits && self.awake > 0 && self.modes.get(self.awake - 1).is_none_or(still) {
                    self.awake -= 1;
                }
            }
            for m in self.modes.iter_mut().skip(self.awake) {
                (m.re, m.im) = (0.0, 0.0);
            }
            let rolls = self.rolls && self.left > 0;
            let gone = |m: &Mode| m.re * m.re + m.im * m.im < GONE;
            if !waits && !rolls && self.modes.iter().all(gone) {
                self.damp();
            }
            if self.awake == 0 && still(&self.tube) && !waits && !rolls {
                self.silence();
            }
        }
        self.gain * heard
    }
}

/// An electric piano's stereo tremolo (a Suitcase Rhodes's): the sound
/// swings from one side to the other and back `hz` times a second,
/// `depth` (0..1) of the way.
#[derive(Clone, Copy, Debug)]
pub struct Tremolo {
    phase: f32,
    step: f32,
    pub depth: f32,
}

impl Tremolo {
    pub fn new(rate: f32, hz: f32, depth: f32) -> Tremolo {
        let step = hz / rate;
        Tremolo {
            phase: 0.0,
            step: if step.is_finite() {
                step.clamp(0.0, 0.5)
            } else {
                0.0
            },
            depth,
        }
    }

    /// One sample, heard on the left and on the right.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let swing = crate::osc::sin_turns(self.phase);
        self.phase = (self.phase + self.step).fract();
        let depth = crate::unit(self.depth);
        let x = if x.is_finite() { x } else { 0.0 };
        (
            x * (1.0 - 0.5 * depth * (1.0 + swing)),
            x * (1.0 - 0.5 * depth * (1.0 - swing)),
        )
    }
}
crate::restore_fields!(Struck {
    body,
    rate,
    seed,
    bars,
    live,
    disc,
    turns,
    speed,
    spin,
    open,
    clock,
    strokes,
    bent,
    hand,
    steals,
    tilt_a
});
crate::restore_fields!(Bar {
    modes,
    awake,
    first,
    tube,
    tie,
    steady,
    blows,
    head,
    stiff,
    contact,
    power,
    swallows,
    next,
    cube,
    mass,
    drawn,
    feeds,
    feed,
    fed,
    tag,
    left,
    damps,
    rolls,
    hand,
    strokes,
    vel,
    soft,
    weight,
    laid,
    bow,
    leans,
    grips,
    roll,
    struck,
    live,
    hushed,
    looked,
    since,
    gain,
    swing,
    pickup,
    flux,
    per,
    coupled,
    keep,
    bent,
    level,
    timbre,
    tilt_lp,
    held_at,
    owner
});
crate::restore_copy!(Mode);
crate::restore_copy!(Blow);
crate::restore_copy!(Idiophone);
crate::restore_copy!(Tremolo);
