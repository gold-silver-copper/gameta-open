//! Bowed strings: a string under a bow, into a bridge and a body. One
//! model in four sizes (violin, viola, cello, double bass), and the fiddle
//! as the violin played another way.
//!
//! The string is a waveguide of velocity waves, cut at the bow into the
//! side that runs to the bridge and the side that runs to the finger (or
//! the nut). At the bow the string either sticks to the hair or slips
//! against it (McIntyre, Schumacher and Woodhouse 1983; Friedlander's
//! rule for which, when both could be): the corner that runs round the
//! string once a period, and the sawtooth it pulls on the bridge, are
//! what comes of that (Helmholtz motion), not something written in.
//! Three things are the player's: how fast the bow moves, how hard it
//! presses (a share of the most the string takes at that speed and place:
//! Schelleng 1973) and where on the string it is. Loud is a faster bow
//! pressed harder and nearer the bridge, which is also brighter: the
//! harder the hair grips the string, the sharper the corner it keeps
//! (taken as the loop's losses rounding the corner less); near the
//! bridge is glassy, over the fingerboard is soft. The left hand is the
//! length of the finger's side: vibrato and a slide move the finger, not
//! a pitch wheel.
//! Plucked (pizzicato), it is that string let go from a pulled shape with
//! no bow on it. The bridge drives a body of resonances: the violin's air
//! and wood modes and its bridge hill (Jansson; Bissinger 2008; Woodhouse
//! 2014), the same body scaled for the larger instruments.
//!
//! The string also rolls under the hair: that twist is taken as lost,
//! which is why a bow at rest on a string damps it. And it is stiff: its
//! upper partials, left to ring (a plucked note, the moment a stroke
//! starts), run sharp, by four allpasses in the loop on the finger's side
//! (the method of a guitar's string, [`crate::KsString::stiffen`]); a
//! steady stroke pulls them back into line with the note, as a bow does.
//!
//! A long note that takes over from one the bow is still drawing (that
//! note ends as this one starts) is slurred to it: the bow goes on the
//! way it was going, where it was on the string, at the speed and the
//! press it had, and only the finger moves, in a few milliseconds, from
//! the one note to the other; the string's motion goes on through the
//! change, and so does the finger's vibrato. Nothing bites again and no
//! string starts from rest. A detached note (a short stroke, a
//! tremolo's, a pluck, one after a rest) bites as it always did. Each instrument's player
//! has a vibrato of their own (its speed, width and how long it waits),
//! drawn from the instrument's seed, and every note's starts at its own
//! place in the turn and quickens a little as it widens: two violins
//! never rock in step.
//!
//! The strings nobody is playing are still on the bridge, open: where a
//! patch says so ([`Patch::sympathy`]) each is a string of its own that the
//! bridge's motion pulls, so a note that shares a partial with an open
//! string sets it ringing, and it rings on, as long as an open string
//! does, after the bow has gone. A string a finger is on, or the bow, does
//! not ring this way while its note is held.
//!
//! Not in the model: the width of the hair, a finger laid on a node (a
//! harmonic), the stick's bounce.

use crate::Tag;
use crate::filter::Biquad;
use crate::modulate::Rock;
use crate::noise::White;
use crate::part::Part as _;
use crate::ring;
use crate::smooth::coef;
use crate::{same_note, tube};
use std::f32::consts::TAU;

/// Friction of rosined hair on a string: at rest, sliding fast, and the
/// sliding speed (m/s) at which it is half way between.
const MU_S: f32 = 0.8;
const MU_D: f32 = 0.3;
const V0: f32 = 0.2;
/// The string rolls under the hair as well as moving across it: a twist
/// that runs off along the string and is lost. This is the share of a
/// pull that moves the string across (its twisting takes three times
/// the force its moving does). A string only twists so far: what the
/// bow holds steadily (longer than a period of the note) rolls nothing.
const ROLL: f32 = 0.75;
/// How uneven the rosin is: the sliding friction wanders by this share,
/// which is the hiss in a bowed note.
const GRIT: f32 = 0.05;

/// The bow's speed, in m/s, of the softest and of the hardest note.
const SLOW: f32 = 0.08;
const FAST: f32 = 0.7;

/// A stroke begun harder than a plain one ([`Bowed::onset`] over 1) bites:
/// the arm's weight on the string as it starts, this much more for each
/// 1 over, let off over [`BITES`] seconds.
const ONSET_BITE: f32 = 0.35;
/// How long a stopped string at A 440 rings (seconds to -60 dB); lower
/// notes ring longer, and an open string this many times as long.
const RING: f32 = 0.45;
const OPEN: f32 = 2.5;
/// A string let go by the finger (the end of a plucked note).
const DAMPED: f32 = 0.06;

/// Strokes a second of a tremolo the arm plays by itself, but never more
/// than leave each stroke `STROKE_PERIODS` of its note (a low string
/// takes its time to speak: a double bass's tremolo is slower).
const TREMOLO: f32 = 13.0;
const STROKE_PERIODS: f32 = 6.0;
/// How the arm draws each stroke of its own tremolo: the bow turned over
/// `TURN_PERIODS` of the note; biting as it starts (its force `BITE` more,
/// let off over `BITES` seconds); easing off over the stroke's last
/// share past `EASES`, to `LEFT` of its speed and force, into the turn.
const TURN_PERIODS: f32 = 1.0;
const BITE: f32 = 0.5;
const BITES: f32 = 0.012;
const EASES: f32 = 0.8;
const LEFT: f32 = 0.3;
/// The most a tremolo's stroke presses, of what the string takes at its
/// speed (a long bow's: 0.9): every stroke a new start, pressed past
/// this a hard one starts flat.
const TREMOLO_PRESS: f32 = 0.5;
/// The vibrato's speed (turns a second) on a violin, and how far each
/// player's own speed, width and wait are from the patch's, and how
/// far each note's speed is from the player's.
const VIBRATO_RATE: f32 = 6.2;
const OWN_RATE: f32 = 0.05;
const OWN_DEPTH: f32 = 0.1;
const OWN_WAIT: f32 = 0.2;
const NOTE_RATE: f32 = 0.03;
/// What of its speed a note's vibrato starts at, before it quickens.
const VIBRATO_START: f32 = 0.92;
/// How near its end (seconds) a drawn note may be for the next to be
/// slurred to it, and how long the finger takes from the one to the
/// other.
const JOIN: f32 = 0.015;
const FINGER: f32 = 0.008;

/// Players (a string and a bow each) an instrument has: the notes it
/// sounds at once.
pub const PLAYERS: usize = 8;
/// Samples between retunings of the loop's low-pass while a finger slides.
const RETUNE: u32 = 32;
/// A semitone, as the natural logarithm of its ratio.
const SEMITONE: f32 = 0.057_762_265;
/// The allpasses in the loop that make a string stiff.
const STIFF: usize = 4;

/// The violin's body, as the bridge drives it: each resonance's
/// frequency in Hz, its sharpness (Q) and its level. The air in the box
/// (A0), the body bending (CBR), the two plate modes that carry the low
/// register (B1-, B1+), then the plates' higher modes.
const BODY: [(f32, f32, f32); 9] = [
    (280.0, 14.0, 0.9),
    (405.0, 25.0, 0.25),
    (470.0, 30.0, 0.8),
    (540.0, 30.0, 1.0),
    (700.0, 16.0, 0.4),
    (850.0, 14.0, 0.5),
    (1050.0, 12.0, 0.5),
    (1300.0, 10.0, 0.45),
    (1700.0, 8.0, 0.5),
];
/// The bridge hill: the broad rise the bridge's own rocking gives, with
/// its top; above it a violin falls away.
const HILL: (f32, f32, f32) = (2500.0, 1.4, 0.9);

/// A bowed string instrument: its size and how it is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    /// Its four open strings, lowest first (MIDI).
    pub strings: [f32; 4],
    /// Its body's resonances against the violin's (1): how much lower
    /// the air and the plates sound in a bigger box.
    pub body: f32,
    /// Where the bow sits, as a share of the open string from the bridge.
    pub place: f32,
    /// How hard the bow presses on the hardest note: its share of the
    /// most the string takes before the note breaks up. A soft note is
    /// pressed two thirds as hard.
    pub press: f32,
    /// How far the finger rocks either side of a held note, in semitones.
    pub vibrato: f32,
    /// How far under the note the finger starts, in semitones, sliding
    /// up into it.
    pub scoop: f32,
    /// How many harmonics of a note on the top string go round the
    /// string before its losses take them (each lower string fewer), for
    /// a stroke of velocity 0.5: the harder the bow grips, the more.
    pub bright: f32,
    /// How much sharper a harder stroke keeps the string's corner: the
    /// power its harmonics go by as the bow grips (1: three times as many
    /// at the hardest stroke as at the softest; 2: ten times). Over 1, the
    /// corner's rounding is also what the bridge is pulled by (the force a
    /// soft stroke, or a heavy string, gives it has lost its top): a bowed
    /// string's brightness, as it is heard, is mostly this.
    pub edge: f32,
    /// How much duller each lower string is than the one over it: the
    /// share of the harmonics it keeps (0.92: nearly alike; 0.7: a cello's
    /// wound C and G against its A).
    pub dull: f32,
    /// How long a stopped string rings on once its bow has gone, against
    /// the model's own (1): a finger that stays down lets it ring, one that
    /// moves on stops it sooner (0.3: a hand in running notes).
    pub rings: f32,
    /// How stiff its strings are: the inharmonicity B of an open string
    /// (partial n of a free string at n f sqrt((1 + B n²) / (1 + B))); a
    /// stopped one, shorter, is stiffer by its length squared.
    pub stiff: f32,
    /// What the body gives the air, over what the bridge is driven by:
    /// set so that a note of velocity 0.7 is as loud, heard alone, as
    /// the other sustained melodic voices are (a horn, a reed, brass).
    pub gain: f32,
    /// How far the open strings nobody is playing ring in sympathy: what
    /// one gives the bridge, held on one of its partials for as long as it
    /// takes, over what pulled it (0.1: a tenth, 20 dB under). None (0):
    /// no string rings but the ones played.
    pub sympathy: f32,
}

impl Patch {
    pub const VIOLIN: Patch = Patch {
        strings: [55.0, 62.0, 69.0, 76.0],
        body: 1.0,
        place: 0.1,
        press: 0.7,
        vibrato: 0.22,
        scoop: 0.0,
        bright: 10.0,
        edge: 1.0,
        dull: 0.92,
        rings: 1.0,
        stiff: 4e-5,
        gain: 0.1,
        sympathy: 0.0,
    };
    pub const VIOLA: Patch = Patch {
        strings: [48.0, 55.0, 62.0, 69.0],
        body: 0.82,
        stiff: 2e-5,
        ..Patch::VIOLIN
    };
    pub const CELLO: Patch = Patch {
        strings: [36.0, 43.0, 50.0, 57.0],
        body: 0.356,
        stiff: 1.2e-5,
        ..Patch::VIOLIN
    };
    pub const BASS: Patch = Patch {
        strings: [28.0, 33.0, 38.0, 43.0],
        body: 0.222,
        stiff: 8e-6,
        ..Patch::VIOLIN
    };
    /// The violin as a fiddler plays it: the bow nearer the bridge and
    /// pressed harder, no vibrato, the finger sliding up into each note.
    pub const FIDDLE: Patch = Patch {
        place: 0.075,
        press: 0.8,
        vibrato: 0.0,
        scoop: 0.7,
        ..Patch::VIOLIN
    };

    /// The lowest and the highest note it plays (MIDI): its lowest open
    /// string, and two octaves over its highest (the end of the
    /// fingerboard).
    pub fn range(&self) -> (f32, f32) {
        let [low, _, _, high] = self.strings;
        (low, high + 24.0)
    }

    /// Whether a note of pitch `from` (MIDI) can be slid `by` semitones:
    /// where it lands is on the string the note is played on (not under
    /// its open pitch: a finger cannot go past the nut) and not over the
    /// instrument's top.
    pub fn slides(&self, from: f32, by: f32) -> bool {
        let open = self.string_under(crate::hz(from));
        let to = crate::hz(from + by);
        to * 1.001 >= open && from + by <= self.range().1
    }

    /// Which string a note of MIDI `pitch` is played on, lowest 0: the
    /// one `asked` for where the note is on it (its open pitch, to two
    /// octaves over), else the highest string under the note.
    pub fn string_of(&self, pitch: f32, asked: Option<usize>) -> usize {
        self.string_for(crate::hz(pitch), asked).0
    }

    /// [`Patch::string`], or the string `asked` for where `hz` is on it.
    fn string_for(&self, hz: f32, asked: Option<usize>) -> (usize, f32) {
        let on = asked.and_then(|k| {
            let open = crate::hz(*self.strings.get(k)?);
            (hz >= open * 0.99 && hz <= open * 4.05).then_some((k, open))
        });
        on.unwrap_or_else(|| self.string(hz))
    }

    /// The open pitch, in Hz, of the string a note of `hz` is played on.
    pub fn string_under(&self, hz: f32) -> f32 {
        self.string(hz).1
    }

    /// The string a note of `hz` is played on, lowest 0, and that
    /// string's open pitch in Hz: the highest string under the note, so
    /// every note but the lowest string's own is stopped by a finger.
    fn string(&self, hz: f32) -> (usize, f32) {
        let open = self.strings.map(crate::hz);
        let under = open.iter().rposition(|o| *o * 1.01 < hz).unwrap_or(0);
        (under, open.get(under).copied().unwrap_or(hz))
    }
}

/// What the bow (or the finger) does for a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bowing {
    /// A bow drawn for as long as the note lasts, then lifted.
    Long,
    /// A short detached stroke: the bow bites, moves a moment and stops
    /// on the string, however long the note is written.
    Staccato,
    /// A stroke of a tremolo: the bow goes the other way to its last
    /// stroke, on the string all the while. When the strokes fall is the
    /// player's (a tremolo is a row of such notes, each lasting to the
    /// next, in the song's time); a note left longer than two strokes of
    /// an arm at its own speed (about 13 a second) is bowed back and
    /// forth by the arm itself for as long as it lasts. The plucked
    /// strings' tremolo is the same rule ([`crate::Touch`]).
    Tremolo,
    /// Plucked with a finger; no bow.
    Pizzicato,
    /// A long bow close to the bridge (sul ponticello): thin and glassy.
    Ponticello,
    /// A long bow over the fingerboard (sul tasto): soft and flute-like.
    Tasto,
    /// Not a new stroke: the finger that stops the note slides along the
    /// string until it sounds this many semitones higher (lower, below
    /// zero; [`Bowing::FAR`] at most, and never past the open string), in
    /// the time the note lasts, the bow drawn on. With nobody sounding
    /// the note, it is bowed first.
    Slide(i8),
}

impl Bowing {
    /// The furthest a slide goes, in semitones: an octave.
    pub const FAR: i8 = crate::FAR;

    /// How its stroke is played: what the arm does, where the bow (or
    /// the plucking finger) is on the string (none: the patch's place),
    /// and how hard the bow presses, how fast it moves and how gently
    /// it starts, each against a long bow's. (A slide with nobody on
    /// its note is bowed first, as a long one.)
    fn style(self) -> (Arm, Option<f32>, f32, f32, f32) {
        match self {
            Bowing::Long | Bowing::Slide(_) => (Arm::Drawn, None, 1.0, 1.0, 1.0),
            Bowing::Staccato => (Arm::Short, None, 1.15, 1.0, 1.0),
            // (Written a stroke at a time, pressed lightly; the arm's own:
            // see `Bowed::stroke`.)
            Bowing::Tremolo => (Arm::Shaken, None, 0.45, 1.0, 1.0),
            Bowing::Pizzicato => (Arm::Plucked, Some(0.18), 1.0, 1.0, 1.0),
            Bowing::Ponticello => (Arm::Drawn, Some(0.025), 0.6, 0.55, 1.0),
            // (A soft note is begun gently: a string pressed lightly
            // speaks only for a bow that gathers speed slowly: Guettler.)
            Bowing::Tasto => (Arm::Drawn, Some(0.2), 0.5, 1.3, 2.0),
        }
    }
}

/// What the arm does through a note: draws the bow for as long as it
/// lasts, stops it after a short stroke, turns it stroke by stroke (a
/// tremolo), or plucks with no bow at all. A slide is none of these (it
/// moves a finger), so no player's note is one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    Drawn,
    Short,
    Shaken,
    Plucked,
}

/// How a string is left to ring: open (the longest), stopped by a
/// finger (or by the hand resting on it, once its note is over), or
/// damped (a plucked note let go, a choke).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ring {
    Open,
    Stopped,
    Damped,
}

/// The string pulled by the bow: `gap` is how much faster the bow moves
/// than the string would with no bow on it, `press` the bow's force over
/// twice the string's wave impedance (both in m/s). What the bow adds to
/// the string's speed, and whether the string now sticks to the hair.
/// Stuck, it stays stuck while static friction can hold it; slipping, it
/// stays slipping while the friction curve has a place for it. The
/// string also rolls under the hair ([`ROLL`]), so even stuck it gives a
/// little, and a bow at rest on a string damps it.
fn friction(gap: f32, press: f32, stuck: bool, grit: f32) -> (f32, bool) {
    let side = gap.signum();
    // What holding the string's surface to the hair would take.
    let pull = ROLL * gap.abs();
    let hold = press * MU_S;
    if stuck && pull <= hold {
        return (side * pull, true);
    }
    // Slipping at speed u against the hair: pull - ROLL u = press mu(u),
    // with mu(u) = MU_D + (MU_S - MU_D) V0 / (V0 + u). A quadratic in u.
    let b = press * MU_D * (1.0 + grit) + ROLL * V0 - pull;
    let c = V0 * (hold - pull);
    let under = b * b - 4.0 * ROLL * c;
    if pull > hold || (b < 0.0 && under >= 0.0) {
        let slip = 0.5 * (under.max(0.0).sqrt() - b) / ROLL;
        return (side * (pull - ROLL * slip), false);
    }
    (side * pull, true)
}

/// A seed's bits stirred (the finaliser of MurmurHash3), so that seeds
/// one apart draw what is not alike from their first draw on.
fn stirred(seed: u32) -> u32 {
    let mut h = seed;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ h >> 16
}

/// How many samples a first-order allpass of coefficient `a` holds a
/// sine of `w` radians a sample back: the phase it turns, over `w`.
fn allpass_delay(a: f32, w: f32) -> f32 {
    let w = w.max(1e-6);
    let (s, c) = w.sin_cos();
    let turned = (-s).atan2(a + c) - (-a * s).atan2(1.0 + a * c);
    -turned / w
}

/// The coefficient of [`STIFF`] allpasses that make a loop stiff by
/// `b` at `w` radians a sample (its note): a partial near 2 kHz (the
/// third to the twelfth) must go round so much sooner than the note as
/// `b` stretches it, and an allpass with a coefficient under 0 holds a
/// low sine back more than a high one: the coefficient that does just
/// that much, by halves. No allpass holds the note back more than
/// `room` samples; none at all for a string with no stiffness, or a
/// partial too near the top of the rate.
fn disperse(b: f32, w: f32, rate: f32, room: f32) -> f32 {
    if !(b > 0.0 && b.is_finite() && w > 0.0 && w.is_finite() && rate.is_finite()) {
        return 0.0;
    }
    let stretch = |k: f32| ((1.0 + b * k * k) / (1.0 + b)).sqrt();
    let k = (2000.0 * TAU / (w * rate)).round().clamp(3.0, 12.0);
    let high = w * k * stretch(k);
    if high > 0.8 * std::f32::consts::PI {
        return 0.0;
    }
    let want = TAU / w * (1.0 - 1.0 / stretch(k)) / STIFF as f32;
    let spread = |a: f32| allpass_delay(a, w) - allpass_delay(a, high);
    let fits = |a: f32| allpass_delay(a, w) <= room;
    // (The stiffest that fits; as stiff as that where it is not enough.)
    let mut far = -0.95f32;
    while !fits(far) && far < -1e-3 {
        far *= 0.5;
    }
    if !fits(far) {
        return 0.0;
    }
    if spread(far) < want {
        return far;
    }
    let mut near = 0.0f32;
    for _ in 0..24 {
        let mid = 0.5 * (near + far);
        if spread(mid) < want {
            near = mid;
        } else {
            far = mid;
        }
    }
    0.5 * (near + far)
}

/// What the rig works out once for every player.
#[derive(Clone, Copy)]
struct Hand {
    rate: f32,
    /// How fast the bow's speed and force follow the arm, a sample: a
    /// quick stroke, a lift.
    quick: f32,
    lift: f32,
    /// How fast vibrato grows once it starts, and the samples before;
    /// the player's own vibrato: its speed (turns a sample) and its
    /// width against the patch's.
    swell: f32,
    wait: u32,
    vib_rate: f32,
    vib_depth: f32,
    /// A slurred note: how near its end the note before may be, and how
    /// long the finger takes to the next (samples).
    join: u64,
    finger: u32,
    /// The most samples a short stroke moves, and how long the stopped
    /// bow then rests on the string.
    stroke: u64,
    rest: u64,
}

/// One player: a string, the finger on it and the bow.
#[derive(Clone)]
struct Player {
    /// The note it plays ([`Bowed::play`]; none: none said), and the
    /// pitch it began at: what a bend of that note moves it from.
    tag: Option<Tag>,
    base: f32,
    /// The two sides of the string: what was sent from the bow toward
    /// the nut and toward the bridge, to come back.
    nut: ring::Ring<f32>,
    bridge: ring::Ring<f32>,
    /// Samples a wave takes from the bow to the bridge and back.
    span: usize,
    /// The loop's low-pass (the string's losses, which round the
    /// corner): its coefficient, state and delay at the note in samples.
    a: f32,
    lp: f32,
    lag: f32,
    /// How many harmonics of the note pass before the low-pass's corner.
    harmonics: f32,
    loss: f32,
    /// The string's stiffness (its B at the note), the coefficient of the
    /// allpasses that give it (0: none) and their state.
    stiff: f32,
    disperse: f32,
    turned: [(f32, f32); STIFF],
    /// The pitch that sounds, before vibrato, and the one the finger is
    /// on or going to (Hz).
    hz: f32,
    note: f32,
    /// The open string's pitch, how the string is left to ring, and how
    /// long a stopped one does against the model's own.
    open: f32,
    ring: Ring,
    rings: f32,
    /// An open string that was asked for: no hand comes to rest on it
    /// when its bow has gone, and a slur from it crosses to another string.
    free: bool,
    /// A finger on its way: the ratio a sample, and the samples left.
    glide: f32,
    glide_left: u32,
    vib: Rock,
    arm: Arm,
    /// The stroke's bow speed (m/s, its sign the direction) and force;
    /// the force times the pitch, which the arm keeps as the finger
    /// slides (a shorter string takes less).
    speed: f32,
    force: f32,
    grip: f32,
    /// How fast a drawn bow comes up to its speed, a sample.
    draw: f32,
    /// The bow now.
    v: f32,
    k: f32,
    stuck: bool,
    /// The pull the string is twisted by (a slow follower of the bow's
    /// pull), and how fast it follows.
    twist: f32,
    twist_a: f32,
    /// Samples since the stroke began, and those the note has left.
    t: u64,
    hold: u64,
    stroke: u64,
    /// A tremolo's phase and speed, in turns.
    trem: f32,
    trem_rate: f32,
    /// How fast the arm's tremolo turns the bow (a coefficient a sample).
    turn: f32,
    /// The tremolo is the arm's own (a note left to it), not one stroke
    /// of a tremolo a player writes stroke by stroke.
    own: bool,
    noise: White,
    follow: f32,
    age: u64,
    /// The note's own bow pressure (times what its stroke asked) and how
    /// deep its vibrato is (times the hand's).
    press: f32,
    deep: f32,
    /// How much harder the arm presses as a drawn stroke starts (0: no
    /// harder), and how fast the bow's force follows the arm then.
    bite: f32,
    weigh: f32,
    /// The rounding of what it gives the bridge (a coefficient a sample;
    /// 1: none) and its state.
    round: f32,
    rounded: f32,
}

impl Player {
    fn new(rate: f32, lowest: f32, seed: u32) -> Player {
        let len = ((rate / lowest.max(1.0)) as usize + 8).next_power_of_two();
        Player {
            tag: None,
            base: 0.0,
            nut: ring::Ring::new(len),
            bridge: ring::Ring::new(len),
            span: 2,
            a: 1.0,
            lp: 0.0,
            lag: 0.0,
            harmonics: 30.0,
            loss: 0.99,
            stiff: 0.0,
            disperse: 0.0,
            turned: [(0.0, 0.0); STIFF],
            hz: 440.0,
            note: 440.0,
            open: 440.0,
            ring: Ring::Open,
            rings: 1.0,
            free: false,
            glide: 1.0,
            glide_left: 0,
            vib: Rock::default(),
            arm: Arm::Drawn,
            speed: 0.0,
            force: 0.0,
            grip: 0.0,
            draw: 1.0,
            v: 0.0,
            k: 0.0,
            stuck: true,
            twist: 0.0,
            twist_a: 0.0,
            t: 0,
            hold: 0,
            stroke: 0,
            trem: 0.0,
            trem_rate: 0.0,
            turn: 1.0,
            own: false,
            noise: White::new(seed),
            follow: 0.0,
            age: 0,
            press: 1.0,
            deep: 1.0,
            bite: 0.0,
            weigh: 1.0,
            round: 1.0,
            rounded: 0.0,
        }
    }

    /// The loop's low-pass and loss for the pitch that sounds: the corner
    /// so many harmonics up, the ring time the string has at that pitch.
    fn tune(&mut self, rate: f32) {
        let hz = if self.hz.is_finite() {
            self.hz.clamp(10.0, 0.4 * rate)
        } else {
            440.0
        };
        self.hz = hz;
        self.force = self.grip / hz;
        let w = TAU * hz / rate;
        let corner = (self.harmonics * hz).min(0.4 * rate);
        self.a = 1.0 - (-TAU * corner / rate).exp();
        self.twist_a = 1.0 - (-w).exp();
        let b = 1.0 - self.a;
        let gain = self.a / (1.0 + b * b - 2.0 * b * w.cos()).max(1e-9).sqrt();
        self.lag = (b * w.sin()).atan2(1.0 - b * w.cos()) / w;
        // (What the stiffness delays the note by is taken from the
        // finger's side: the note stays in tune.)
        let room = (rate / hz - self.span as f32 - self.lag - 3.0).max(0.0);
        self.disperse = disperse(self.stiff, w, rate, room / STIFF as f32);
        if self.disperse != 0.0 {
            self.lag += STIFF as f32 * allpass_delay(self.disperse, w);
        }
        let ring = match self.ring {
            Ring::Damped => DAMPED,
            Ring::Stopped if self.hold == 0 => RING * (440.0 / hz).powf(0.7) * self.rings,
            Ring::Stopped => RING * (440.0 / hz).powf(0.7),
            Ring::Open => RING * (440.0 / hz).powf(0.7) * OPEN,
        };
        let want = 0.001f32.powf(1.0 / (ring * hz));
        self.loss = (want / gain.max(1e-3)).min(0.9995);
    }

    /// The string pulled aside by a finger at the bow's place and let go:
    /// both sides hold the waves of a string at rest in that shape (a
    /// pulse as long as the pluck is far from the bridge, once a period),
    /// its corners rounded by the finger's width.
    fn pluck(&mut self, rate: f32, amp: f32) {
        let period = (rate / self.hz).max(4.0);
        let reach = (period - self.span as f32).max(2.0);
        let long = reach.ceil() as usize + 3;
        let share = self.span as f32 / period;
        let (near, far) = (-amp, amp * share / (1.0 - share).max(0.1));
        let soft = (0.03 * period).max(1.0);
        // How much of the near side's value there is `to` samples before
        // a wave reaches the bridge, round the loop.
        let span = self.span as f32;
        let part = |to: f32| {
            let to = if to > period - soft { to - period } else { to };
            let rise = ((to + soft) / (2.0 * soft)).clamp(0.0, 1.0);
            let fall = ((span + soft - to) / (2.0 * soft)).clamp(0.0, 1.0);
            rise.min(fall)
        };
        let value = |to: f32| far + (near - far) * part(to);
        for back in 1..=self.span {
            let to = (self.span - back) as f32;
            self.bridge.put(back - 1, value(to));
        }
        for back in 1..=long.min(self.nut.len() - 1) {
            let to = span + reach - back as f32;
            // (It comes back from the nut the other way up.)
            self.nut.put(back - 1, -value(to.rem_euclid(period)));
        }
        self.lp = -value(span);
        self.follow = self.follow.max(amp.abs());
    }

    /// The bow for this sample: where the arm is taking its speed and
    /// its force.
    fn bow(&mut self, hand: &Hand) {
        let held = self.hold > 0;
        let (v, k, rate) = match self.arm {
            Arm::Plucked => (0.0, 0.0, hand.quick),
            Arm::Short if self.t < self.stroke => (self.speed, self.force, hand.quick),
            Arm::Short if self.t < self.stroke + hand.rest => (0.0, self.force, hand.quick),
            Arm::Short => (0.0, 0.0, hand.lift),
            Arm::Shaken | Arm::Drawn if !held => (0.0, 0.0, hand.lift),
            Arm::Shaken if self.own => {
                // (Each stroke as a short stroke is drawn: at its speed and
                // its force from the start, the bow turned at once. A bow
                // that slows into its turns restarts the string from a
                // crawl, where it takes up its octave.)
                self.trem = (self.trem + self.trem_rate).fract();
                let way = if self.trem < 0.5 { 1.0 } else { -1.0 };
                // (Each stroke bites: the arm's weight on the string as it
                // starts, let off at once: the pulse a tremolo is heard by.)
                let part = (2.0 * self.trem).fract();
                let through = part / (2.0 * self.trem_rate * hand.rate);
                let bite = 1.0 + BITE * (-through / BITES).exp();
                let ease = if part > EASES {
                    1.0 - (1.0 - LEFT) * (part - EASES) / (1.0 - EASES)
                } else {
                    1.0
                };
                (self.speed * way * ease, self.force * bite * ease, self.turn)
            }
            // (One stroke of a tremolo: the bow turns and goes its way
            // until the next stroke turns it again.)
            Arm::Shaken => (self.speed, self.force, hand.quick),
            Arm::Drawn if self.bite > 0.0 => {
                let through = self.t as f32 / (BITES * hand.rate);
                let bite = 1.0 + self.bite * (-through).exp();
                (self.speed, self.force * bite, self.draw)
            }
            Arm::Drawn => (self.speed, self.force, self.draw),
        };
        self.v += (v - self.v) * rate;
        // (The hair is on the string before the arm moves; a stroke
        // laid on gathers its weight as it gathers its speed.)
        self.k += (k * self.press - self.k) * rate.max(hand.quick.min(self.weigh));
    }

    /// One sample: the wave that reaches the bridge.
    fn run(&mut self, hand: &Hand) -> f32 {
        if self.glide_left > 0 {
            self.hz *= self.glide;
            self.glide_left -= 1;
            if self.glide_left == 0 {
                self.hz = self.note;
            }
            if self.glide_left.is_multiple_of(RETUNE) {
                self.tune(hand.rate);
            }
        }
        let x = SEMITONE * self.vib.step(hand.swell) * self.deep;
        let period = hand.rate / self.hz * (1.0 - x + 0.5 * x * x);
        let reach = period - self.span as f32 - self.lag;
        // The waves coming back to the bow: from the bridge, and from the
        // finger at the note's length (a third-order Lagrange read).
        let arriving = self.bridge.back(self.span.saturating_sub(1));
        let from_bridge = -arriving;
        let back = self.nut.read(reach - 1.0);
        self.lp += self.a * (back - self.lp);
        let mut stiff = self.lp;
        if self.disperse != 0.0 {
            let a = self.disperse;
            for (x1, y1) in &mut self.turned {
                let y = a * stiff + *x1 - a * *y1;
                (*x1, *y1) = (stiff, y);
                stiff = y;
            }
            if !stiff.is_finite() {
                (self.turned, stiff) = ([(0.0, 0.0); STIFF], 0.0);
            }
        }
        let from_nut = -self.loss * stiff;
        self.bow(hand);
        let pull = if self.k > 1e-6 {
            // (What the string is already twisted by rolls no further.)
            let held = (1.0 - ROLL) / ROLL * self.twist;
            let gap = self.v - (from_bridge + from_nut) + held;
            let grit = GRIT * self.noise.sample();
            let (pull, stuck) = friction(gap, self.k, self.stuck, grit);
            self.stuck = stuck;
            self.twist += self.twist_a * (pull - self.twist);
            if !self.twist.is_finite() {
                self.twist = 0.0;
            }
            pull
        } else {
            self.stuck = true;
            self.twist = 0.0;
            0.0
        };
        let (to_bridge, to_nut) = (from_nut + pull, from_bridge + pull);
        self.bridge.push(if to_bridge.is_finite() {
            to_bridge
        } else {
            0.0
        });
        self.nut.push(if to_nut.is_finite() { to_nut } else { 0.0 });
        if !self.lp.is_finite() {
            self.lp = 0.0;
        }
        if self.hold > 0 {
            self.hold -= 1;
            if self.hold == 0 {
                // The finger lets go of a plucked string; the hand
                // rests on a bowed one as a finger would.
                self.ring = match self.arm {
                    Arm::Plucked => Ring::Damped,
                    Arm::Drawn | Arm::Short | Arm::Shaken if self.free => Ring::Open,
                    Arm::Drawn | Arm::Short | Arm::Shaken => Ring::Stopped,
                };
                self.tune(hand.rate);
            }
        }
        self.t += 1;
        self.follow = arriving.abs().max(self.follow * 0.9995);
        if self.round < 1.0 {
            self.rounded += self.round * (arriving - self.rounded);
            if !self.rounded.is_finite() {
                self.rounded = 0.0;
            }
            return self.rounded;
        }
        arriving
    }

    /// The finger starts for `by` semitones from `from` Hz, to be there
    /// in `over` samples (the note held until it is): never under the
    /// open string nor over `top`.
    fn glide_to(&mut self, from: f32, by: f32, top: f32, over: u64) {
        let over = u32::try_from(over).unwrap_or(u32::MAX).max(1);
        let to = (from * 2f32.powf(by / 12.0)).clamp(self.open.min(from), top.max(from));
        self.glide = (to / self.hz).powf(1.0 / over as f32);
        self.glide_left = over;
        self.note = to;
        self.hold = self.hold.max(u64::from(over) + 1);
    }

    /// Whether anything of it is left to hear.
    fn sounds(&self) -> bool {
        self.hold > 0 || self.follow > 1e-5 || self.k > 1e-6
    }
}

/// An open string nobody plays, on the bridge: pulled by the bridge's
/// motion, it rings where that shares a partial with it, and rings on.
#[derive(Clone)]
struct Free {
    line: ring::Ring<f32>,
    /// Its open pitch (Hz), and the samples round it less its losses' lag.
    open: f32,
    reach: f32,
    /// Its losses, as a player's string has them: the low-pass, its state,
    /// and what is left of a wave each time round.
    a: f32,
    lp: f32,
    loss: f32,
    /// What of the bridge's motion it takes.
    take: f32,
    follow: f32,
}

impl Free {
    /// The open string at `hz`, its corner `harmonics` up, ringing `level`
    /// of what pulls it once it has rung up.
    fn new(rate: f32, hz: f32, harmonics: f32, level: f32) -> Free {
        let hz = hz.clamp(10.0, 0.2 * rate);
        let w = TAU * hz / rate;
        let corner = (harmonics * hz).min(0.4 * rate);
        let a = 1.0 - (-TAU * corner / rate).exp();
        let b = 1.0 - a;
        let gain = a / (1.0 + b * b - 2.0 * b * w.cos()).max(1e-9).sqrt();
        let lag = (b * w.sin()).atan2(1.0 - b * w.cos()) / w;
        let ring = RING * (440.0 / hz).powf(0.7) * OPEN;
        let want = 0.001f32.powf(1.0 / (ring * hz));
        let period = rate / hz;
        Free {
            line: ring::Ring::new((period as usize + 8).next_power_of_two()),
            open: hz,
            reach: (period - lag - 1.0).max(2.0),
            a,
            lp: 0.0,
            loss: (want / gain.max(1e-3)).min(0.9995),
            take: level * (1.0 - want),
            follow: 0.0,
        }
    }

    /// One sample of what it gives the bridge, pulled by `bridge`; a string
    /// that is `played` (a finger or a bow on it) is stopped instead.
    fn run(&mut self, bridge: f32, played: bool) -> f32 {
        let back = self.line.read(self.reach);
        self.lp += self.a * (back - self.lp);
        let y = if played {
            0.9 * self.loss * self.lp
        } else {
            self.take * bridge + self.loss * self.lp
        };
        let y = if y.is_finite() { y } else { 0.0 };
        if !self.lp.is_finite() {
            self.lp = 0.0;
        }
        self.line.push(y);
        self.follow = y.abs().max(self.follow * 0.9995);
        y
    }

    /// Whether anything of it is left to hear.
    fn rings(&self) -> bool {
        self.follow > 1e-6
    }

    fn still(&mut self) {
        self.line.clear();
        (self.lp, self.follow) = (0.0, 0.0);
    }
}

/// An instrument's open strings as the bridge pulls them: what they ring
/// with whatever is played ([`Patch::sympathy`]). A [`Bowed`] has its own,
/// stopped while a note is held on them; alone, it is the open strings of
/// an instrument whose notes are played elsewhere (several [`Bowed`]s, a
/// note each, summed): pulled by their sum, none of them ever stopped.
#[derive(Clone)]
pub struct Sympathy {
    strings: Vec<Free>,
}

impl Sympathy {
    /// The open strings of `patch` at `rate` (none: a patch with no
    /// sympathy). Nothing allocates after this.
    pub fn new(rate: f32, patch: &Patch) -> Sympathy {
        let level = patch.sympathy.clamp(0.0, 1.0);
        if level.is_nan() || level <= 0.0 {
            return Sympathy {
                strings: Vec::new(),
            };
        }
        // (A string left to ring loses its high partials to the air and
        // the bridge, not to a bow's hair: three times as many go round it
        // as under a stroke, so its second and third ring nearly as long
        // as its first.)
        let size = patch.body.clamp(0.05, 4.0);
        let bright = 3.0 * patch.bright / size.powf(0.25);
        let strung = patch.strings.iter();
        Sympathy {
            strings: strung
                .map(|s| Free::new(rate, crate::hz(*s), bright, level))
                .collect(),
        }
    }

    /// One sample of what the open strings give back, pulled by `pull`
    /// (what is played, at the bridge or after the body: they ring `sympathy`
    /// of it either way).
    pub fn run(&mut self, pull: f32) -> f32 {
        let mut rung = 0.0;
        for f in &mut self.strings {
            if pull != 0.0 || f.rings() {
                rung += f.run(pull, false);
            }
        }
        rung
    }

    /// Whether anything of them is left to hear.
    pub fn rings(&self) -> bool {
        self.strings.iter().any(Free::rings)
    }

    /// Every string stopped.
    pub fn still(&mut self) {
        for f in &mut self.strings {
            f.still();
        }
    }
}
crate::restore_fields!(Sympathy { strings });

/// A bowed string instrument: players on its strings, each with a bow,
/// into its one body. Mono; nothing allocates after [`Bowed::new`].
#[derive(Clone)]
pub struct Bowed {
    patch: Patch,
    hand: Hand,
    players: Vec<Player>,
    /// Its open strings as the bridge pulls them (none: a patch with no
    /// sympathy).
    free: Sympathy,
    body: Vec<(Biquad, f32)>,
    top: Biquad,
    clock: u64,
    /// The lowest pitch its strings hold, in Hz.
    floor: f32,
    /// Samples since a player last sounded, and whether the body has
    /// been stilled since: a body left alone that long has rung out, and
    /// its filters are not run on what is left (numbers too small to be
    /// sound, and slow to compute).
    quiet: u32,
    still: bool,
    /// The next stroke is a down-bow.
    down: bool,
    jitter: White,
    /// How the strokes begun from now on start ([`Bowed::onset`]), and
    /// how fast the finger rocks their notes ([`Bowed::rock`]), and the
    /// string they are played on ([`Bowed::on_string`]).
    onset: f32,
    rock: f32,
    asked: Option<usize>,
}

impl Bowed {
    pub fn new(rate: f32, patch: Patch, seed: u32) -> Bowed {
        let rate = tube::rate(rate);
        let size = patch.body.clamp(0.05, 4.0);
        // The stops a slide can reach are over the open string: nothing
        // sounds under the lowest string but a note asked for there.
        let lowest = crate::hz(patch.range().0) * 0.5;
        let players = (0..PLAYERS as u32)
            .map(|i| Player::new(rate, lowest, seed ^ (i * 7919 + 13)))
            .collect();
        let free = Sympathy::new(rate, &patch);
        // The box's modes go down with its size; the bridge's hill by
        // less (a bigger bridge is not as much heavier as the box is
        // longer).
        let hill = HILL.0 * size.sqrt();
        let mut body: Vec<(Biquad, f32)> = BODY
            .iter()
            .map(|(hz, q, level)| (Biquad::bandpass(rate, hz * size, *q), *level))
            .collect();
        body.push((Biquad::bandpass(rate, hill, HILL.1), HILL.2));
        // A bigger instrument's short stroke is a longer one.
        let stroke = 0.08 * size.powf(-0.35);
        // The player's own vibrato: a little quicker or slower, wider or
        // narrower, sooner or later than another's.
        let mut jitter = White::from_state(stirred(seed ^ 0x5bd1_e995));
        let (own_rate, own_depth, own_wait) = (jitter.sample(), jitter.sample(), jitter.sample());
        let vib_rate = VIBRATO_RATE * size.powf(0.08) * (1.0 + OWN_RATE * own_rate) / rate;
        Bowed {
            patch,
            hand: Hand {
                rate,
                quick: coef(rate, 0.005),
                lift: coef(rate, 0.03),
                swell: coef(rate, 0.15),
                wait: (0.18 * (1.0 + OWN_WAIT * own_wait) * rate) as u32,
                vib_rate,
                vib_depth: 1.0 + OWN_DEPTH * own_depth,
                join: (JOIN * rate) as u64,
                finger: ((FINGER * rate) as u32).max(1),
                stroke: (stroke * rate) as u64,
                rest: (0.03 * rate) as u64,
            },
            players,
            free,
            body,
            top: Biquad::lowpass(rate, 1.8 * hill, 0.7),
            clock: 0,
            floor: lowest,
            quiet: 0,
            still: true,
            down: true,
            jitter,
            onset: 1.0,
            rock: 1.0,
            asked: None,
        }
    }

    /// The string every note begun from now on is played on (lowest 0),
    /// where the note is on that string: its open pitch (an open string:
    /// no finger, no vibrato, ringing on as an open string does) to two
    /// octaves over. None, or a note that is not on it: the highest string
    /// under the note, stopped, as ever.
    pub fn on_string(&mut self, string: Option<usize>) {
        self.asked = string;
    }

    /// How fast the finger rocks every note begun from now on, against the
    /// player's own vibrato (1): half as fast to twice. A note slurred on
    /// from one that is rocking comes to its speed as a hand does, not at
    /// once. What is no number is the player's own.
    pub fn rock(&mut self, times: f32) {
        self.rock = if times.is_finite() {
            times.clamp(0.5, 2.0)
        } else {
            1.0
        };
    }

    /// How every stroke begun from now on starts, against a plain one (1):
    /// under 1 the bow is laid on and gathers its speed and its weight that
    /// many times as slowly (a quarter: four times), over 1 it comes up to
    /// its speed that many times as fast and bites as it starts. A quarter
    /// to four; what is no number is a plain start. A slurred note has no
    /// start of its own, and a pluck none of a bow's.
    pub fn onset(&mut self, start: f32) {
        self.onset = if start.is_finite() {
            start.clamp(0.25, 4.0)
        } else {
            1.0
        };
    }

    pub fn patch(&self) -> &Patch {
        &self.patch
    }

    /// A note at `hz` (none under half its lowest string's pitch), `vel`
    /// 0..1, lasting `hold` samples, played with `bowing`. The player already on that note plays it again (a string
    /// sounds one note); else one who is free, else whoever let go first.
    /// `tag` is the note's name, to bend it later ([`Bowed::bend_note`]).
    pub fn play(&mut self, bowing: Bowing, hz: f32, vel: f32, hold: u64, tag: Option<Tag>) {
        self.play_from(bowing, hz, vel, (hold, 0, 0), tag);
    }

    /// [`Bowed::play`] with the gate and the gesture apart: `(hold, span,
    /// age)`: held `hold` samples (or until [`Bowed::let_go`]), its gesture
    /// (a slide's travel, a stroke's length) written `span` long (0: the
    /// hold), entered `age` samples into it (a seek: the bow already
    /// drawing, the finger already there, its vibrato grown).
    pub fn play_from(
        &mut self,
        bowing: Bowing,
        hz: f32,
        vel: f32,
        (hold, span, age): (u64, u64, u64),
        tag: Option<Tag>,
    ) {
        // (No string of it is long enough for a note an octave under
        // its lowest: nothing is played, rather than another pitch.)
        if !(hz.is_finite() && hz >= self.floor) {
            return;
        }
        let gesture = if span > 0 { span } else { hold };
        if let Bowing::Slide(by) = bowing {
            if !self.slide(hz, by, gesture) {
                self.stroke(Bowing::Long, hz, vel, (hold, gesture, 0), tag);
                self.slide(hz, by, gesture);
            }
            return;
        }
        self.stroke(bowing, hz, vel, (hold, gesture, age), tag);
    }

    /// A long note at `hz` slurred on from the note the bow is drawing
    /// now, however much longer that note was to be held: its time ends
    /// here, the bow goes on and the finger (or the string) changes, as
    /// for a long note written to start where the last ends. Any step,
    /// up or down, onto any string. Where no bow is drawing a note (none
    /// held, a pluck, a short stroke), or the note is the one already
    /// sounding, it is a long note begun afresh. `hold`, `span` and `tag`
    /// as [`Bowed::play_from`]'s.
    pub fn slur(&mut self, hz: f32, vel: f32, (hold, span): (u64, u64), tag: Option<Tag>) {
        let join = self.hand.join.max(1);
        let drawing = (self.players.iter_mut())
            .filter(|p| p.hold > 0 && p.arm == Arm::Drawn)
            .max_by_key(|p| p.age);
        if let Some(p) = drawing {
            p.hold = p.hold.min(join);
        }
        self.play_from(Bowing::Long, hz, vel, (hold, span, 0), tag);
    }

    /// The finger that stops the note tagged `tag` slides to `to`
    /// semitones from where the note began (0: back there), to be there
    /// in `over` samples: never under the string's open pitch nor over
    /// the instrument's top. Nothing where nobody plays that note any
    /// more, nor for a `to` that is no number. Whether a finger moved.
    pub fn bend_note(&mut self, tag: Tag, to: f32, over: u64) -> bool {
        let top = crate::hz(self.patch.range().1);
        let its = |p: &&mut Player| p.tag == Some(tag) && p.hold > 0;
        let (Some(to), Some(p)) = (crate::bend(to), self.players.iter_mut().find(its)) else {
            return false;
        };
        p.glide_to(p.base, to, top, over);
        true
    }

    /// The player sounding `hz` starts its finger for `by` semitones
    /// away, to be there in `over` samples. Whether there was one.
    fn slide(&mut self, hz: f32, by: i8, over: u64) -> bool {
        let by = f32::from(by.clamp(-Bowing::FAR, Bowing::FAR));
        let top = crate::hz(self.patch.range().1);
        // (A finger is where it was asked.)
        let near = |p: &&mut Player| p.hold > 0 && same_note(p.note, hz);
        let Some(p) = self.players.iter_mut().find(near) else {
            return false;
        };
        p.glide_to(p.note, by, top, over);
        true
    }

    fn stroke(
        &mut self,
        bowing: Bowing,
        hz: f32,
        vel: f32,
        (hold, gesture, age): (u64, u64, u64),
        tag: Option<Tag>,
    ) {
        self.clock += 1;
        let vel = crate::unit(vel);
        let patch = self.patch;
        let hand = self.hand;
        let (string, open) = patch.string_for(hz, self.asked);
        let shaken = bowing == Bowing::Tremolo && gesture as f32 > 2.0 * hand.rate / TREMOLO;
        // (The arm's own tremolo starts the string at every stroke, and a
        // string starts cleanly, its fundamental first, under a bow that
        // bites where a long bow is: pressed as a short stroke is, half as
        // fast. Lighter, or further from the bridge, a stroke starts too
        // often on its octave.)
        let (arm, place, press, reach, gentle) = match bowing.style() {
            (arm, ..) if shaken => (arm, None, 1.15, 0.5, 1.0),
            style => style,
        };
        let sung = arm == Arm::Drawn;
        // The note this one is slurred to: a drawn note of another pitch
        // ending as it starts (or just ended, the hair still on its
        // string). (The same note again is a new stroke of the bow.)
        let drawn = |p: &Player| p.ring != Ring::Damped && p.arm == Arm::Drawn;
        let same_pitch = (self.players.iter()).any(|p| p.sounds() && same_note(p.note, hz));
        let slurred = (self.players.iter().enumerate())
            .filter(|(_, p)| drawn(p) && p.hold <= hand.join && p.speed != 0.0)
            .filter(|(_, p)| !same_note(p.note, hz))
            .filter(|(_, p)| p.v.abs() > 0.3 * p.speed.abs() && p.k > 0.3 * p.force)
            .max_by_key(|(_, p)| p.age)
            .map(|(k, p)| (k, p.hz, p.span))
            .filter(|_| sung && !same_pitch);
        // (Slurred, the bow goes on the way it was going.)
        let direction = match slurred.and_then(|s| self.players.get(s.0)) {
            Some(p) => p.v.signum(),
            None if self.down => 1.0,
            None => -1.0,
        };
        self.down = direction < 0.0;
        // (An open string that was asked for is left ringing: a slur from
        // it is the bow crossing to another string, already moving, and
        // that string is another player's.)
        let from = slurred.and_then(|s| self.players.get(s.0));
        let crossing = from.filter(|p| p.free).map(|p| p.v.abs());
        let slurred = slurred.filter(|_| crossing.is_none());
        let (j1, j2, j3) = (
            self.jitter.sample(),
            self.jitter.sample(),
            self.jitter.sample(),
        );
        let clock = self.clock;
        // (A slurred note is the player's who drew the last.)
        let free = (0..self.players.len()).min_by_key(|k| {
            let p = self.players.get(*k);
            p.map(|p| (!same_note(p.note, hz), p.hold > 0, p.age))
        });
        let Some(chosen) = slurred.map(|s| s.0).or(free) else {
            return;
        };
        // A string sounds one note: what was left ringing on this note's
        // string, its bow gone, stops as the finger comes down for this
        // one (a held note is its player's still).
        for (k, p) in self.players.iter_mut().enumerate() {
            if k != chosen && p.hold == 0 && p.sounds() && same_note(p.open, open) {
                p.ring = Ring::Damped;
                p.tune(hand.rate);
            }
        }
        let Some(p) = self.players.get_mut(chosen) else {
            return;
        };
        let rate = hand.rate;
        (p.tag, p.base) = (tag, hz);
        p.note = hz;
        p.open = open;
        p.rings = patch.rings.clamp(0.05, 4.0);
        let stopped = hz > open * 1.01;
        p.free = self.asked.is_some() && !stopped;
        p.ring = if stopped { Ring::Stopped } else { Ring::Open };
        // A heavier string is a duller one; a longer one carries more
        // harmonics (its corner is no wider, on more string).
        let size = patch.body.clamp(0.05, 4.0);
        // (Less far up the string, where a hard bow pulls the note flat.)
        let high = (open / hz).min(1.0).powf(0.3);
        let pressed = patch.press * high * (0.65 + 0.35 * vel);
        // (The harder the hair grips, the sharper the corner it keeps:
        // as many harmonics as the patch says at velocity 0.5, seven
        // tenths more at the hardest, a third fewer at a quarter; never
        // a corner under 700 Hz, where a string would not speak.)
        let grips = 0.3 + 1.4 * vel;
        let edge = patch.edge.clamp(0.5, 4.0);
        let dull = patch.dull.clamp(0.3, 1.0).powi(3 - string as i32);
        let harmonics = grips.powf(edge) * patch.bright * dull / size.powf(0.25);
        p.harmonics = harmonics.max(700.0 / hz);
        // (Over 1: what reaches the bridge is rounded where the stroke's
        // corner is, four times as far up as the loop's own losses sit.)
        let corner = 4.0 * harmonics * hz;
        p.round = if edge > 1.0 && corner < 0.45 * rate {
            1.0 - (-TAU * corner / rate).exp()
        } else {
            1.0
        };
        // Where the bow (or the plucking finger) is: nearer the bridge
        // as the finger comes up the string, so it stays a like share of
        // what sounds.
        // (A loud stroke is drawn nearer the bridge, a soft one further
        // from it: the patch's place at 0.5.)
        let place = place.unwrap_or(patch.place * (1.2 - 0.33 * vel) / 1.035);
        let period = rate / hz;
        // (Slurred, the bow stays where it was.)
        let span = match slurred {
            Some((_, _, span)) => span as f32,
            None => (place * (hz / open).max(1.0).sqrt() * period).round(),
        };
        p.span = (span.clamp(1.0, (0.4 * period).max(1.0))) as usize;
        let share = p.span as f32 / period;
        // The finger rocks on a note that is stopped and drawn: the
        // player's own vibrato, a little quicker or slower each note. It
        // waits, and widens and quickens as the note goes on, from its
        // own place in the turn; slurred to a note it rocked, it goes on
        // as it was (but for a note too short to rock at all).
        p.vib.depth_to = if sung && stopped {
            patch.vibrato * hand.vib_depth
        } else {
            0.0
        };
        p.vib.rate_to = hand.vib_rate * (1.0 + NOTE_RATE * j1) * self.rock;
        if slurred.is_some() && p.vib.depth > 1e-3 && gesture >= u64::from(hand.wait) {
            p.vib.wait = 0;
        } else {
            p.vib.wait = hand.wait;
            p.vib.depth = 0.0;
            p.vib.phase = 0.5 + 0.5 * j3;
            p.vib.rate = VIBRATO_START * p.vib.rate_to;
        }
        // Loud is a faster bow pressed nearer the most the string takes
        // (which is so much for each m/s, the further from the bridge the
        // less: Schelleng).
        let most = if shaken { TREMOLO_PRESS } else { 0.9 };
        let press = (pressed * press).min(most);
        // (A low string takes its time: five periods at the least.)
        let start = (0.07 - 0.04 * vel).max(5.0 / hz);
        // (A stroke slurred on, or the arm's own tremolo, starts as it
        // always did: the onset is a new drawn stroke's.)
        let joined = slurred.is_some() || crossing.is_some();
        let onset = if joined || !sung { 1.0 } else { self.onset };
        // (However hard it starts, a string takes its five periods; and a
        // slow bow bitten hard only scrapes: the bite is the bow's speed's.)
        p.draw = coef(rate, (gentle * start / onset).max((5.0 / hz).min(start)));
        p.bite = ONSET_BITE * (onset - 1.0).max(0.0) * vel;
        p.weigh = if onset < 1.0 { 2.0 * p.draw } else { 1.0 };
        p.turn = coef(rate, (TURN_PERIODS / hz).max(0.005));
        // Near the bridge a slower bow is as loud; over the fingerboard
        // it takes a faster one.
        let speed = reach * (SLOW + (FAST - SLOW) * vel.powf(1.3));
        p.speed = direction * speed;
        p.grip = hz * press * ROLL * speed / (share * (MU_S - MU_D));
        // The finger slides up into the note where the patch scoops.
        let bowed = arm != Arm::Plucked;
        let scoop = if bowed && stopped { patch.scoop } else { 0.0 };
        if let Some((_, was, ..)) = slurred {
            // (Slurred: the finger goes from the last note to this one,
            // in two periods of it at the least.)
            let finger = hand.finger.max((2.0 * period) as u32);
            p.hz = was;
            p.glide = (hz / was).powf(1.0 / finger as f32);
            p.glide_left = finger;
        } else if scoop > 0.0 {
            let over = (0.07 * rate) as u32;
            p.hz = (hz * 2f32.powf(-scoop / 12.0)).max(open);
            p.glide = (hz / p.hz).powf(1.0 / over.max(1) as f32);
            p.glide_left = over;
        } else {
            p.hz = hz;
            p.glide_left = 0;
        }
        // (A stopped string is shorter, and stiffer by that squared.)
        p.stiff = patch.stiff.clamp(0.0, 1e-3) * (hz / open).max(1.0).powi(2);
        p.tune(rate);
        // The arm presses for the note itself until the finger has
        // moved a little (the first retune of a note it slides into):
        // the fiddle's scoop as it has been heard.
        p.force = p.grip / hz;
        p.arm = arm;
        p.t = 0;
        p.hold = hold.max(1);
        p.stroke = hand.stroke.min(gesture.max(1));
        p.trem = 0.0;
        p.trem_rate = 0.5 * TREMOLO.min(hz / STROKE_PERIODS) * (1.0 + 0.08 * j2) / rate;
        p.own = shaken;
        p.age = clock;
        if !bowed {
            p.v = 0.0;
            p.k = 0.0;
            p.pluck(rate, speed / share);
        } else if let Some(moving) = crossing {
            p.v = direction * moving.min(speed);
        } else if age > 0 && slurred.is_none() {
            // (Entered late: the bow already drawing at its force, the
            // finger on the note, the vibrato as wide as it has grown.)
            p.t = age;
            p.k = p.force;
            (p.hz, p.glide_left) = (hz, 0);
            p.tune(rate);
            if age >= u64::from(p.vib.wait) {
                (p.vib.wait, p.vib.depth, p.vib.rate) = (0, p.vib.depth_to, p.vib.rate_to);
            }
            // (The string's own motion takes a few periods to settle under
            // the bow: this note alone is run that long, unheard, never
            // more than a tenth of a second.)
            let ahead = age.min((0.1 * rate) as u64);
            for _ in 0..ahead {
                p.run(&hand);
            }
        }
    }

    /// Every bow is lifted and every finger lets go.
    /// Every note it bows, as its player plays it from this sample: the bow
    /// pressed `force` times as hard as its stroke asked (a quarter to four
    /// times), its vibrato `vibrato` times as deep (none to four times).
    pub fn express(&mut self, force: f32, vibrato: f32) {
        let force = if force.is_finite() {
            force.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let vibrato = if vibrato.is_finite() {
            vibrato.clamp(0.0, 4.0)
        } else {
            1.0
        };
        // (A player who plays with no vibrato of their own, a fiddler,
        // rocks a stopped, drawn note when asked for more than none: the
        // violin's width, as far as the ask is past one, at most.)
        let own = self.patch.vibrato;
        let asked = Patch::VIOLIN.vibrato * self.hand.vib_depth * ((vibrato - 1.0) / 3.0).max(0.0);
        for p in &mut self.players {
            (p.press, p.deep) = (force, vibrato);
            if own <= 0.0 && p.arm == Arm::Drawn && p.ring == Ring::Stopped {
                p.vib.depth_to = asked / vibrato.max(1e-3);
            }
        }
    }

    /// Every note it holds stopped now, for a new one to be begun on its
    /// string: the finger moves and the bow starts again (the string is
    /// damped, not left to ring). What already rings on, let go, is left.
    pub fn stop(&mut self) {
        let rate = self.hand.rate;
        for p in self.players.iter_mut().filter(|p| p.hold > 0) {
            p.hold = 0;
            p.ring = Ring::Damped;
            p.tune(rate);
        }
    }

    /// Every note it holds let go now: each ends as its stroke ends when its
    /// time is over (the bow lifts, a plucked string is damped).
    pub fn let_go(&mut self) {
        for p in self.players.iter_mut().filter(|p| p.hold > 0) {
            p.hold = 1;
        }
    }

    pub fn choke(&mut self) {
        let rate = self.hand.rate;
        for p in &mut self.players {
            p.hold = 0;
            // (A short stroke or a tremolo ends like a drawn bow.)
            if p.arm != Arm::Plucked {
                p.arm = Arm::Drawn;
            }
            p.ring = Ring::Damped;
            p.tune(rate);
        }
        self.free.still();
    }

    /// How loud the strings are now.
    pub fn level(&self) -> f32 {
        self.players.iter().map(|p| p.follow).sum()
    }

    /// One sample of what the strings give the bridge, before the body.
    pub(crate) fn strings(&mut self) -> f32 {
        let hand = self.hand;
        let mut bridge = 0.0;
        for p in self.players.iter_mut().filter(|p| p.sounds()) {
            bridge += p.run(&hand);
        }
        let mut pulled = 0.0;
        for f in &mut self.free.strings {
            let played = (self.players.iter()).any(|p| p.hold > 0 && same_note(p.open, f.open));
            if bridge != 0.0 || f.rings() {
                pulled += f.run(bridge, played);
            }
        }
        bridge + pulled
    }

    /// One sample.
    pub fn run(&mut self) -> f32 {
        let sounding =
            self.players.iter().any(Player::sounds) || self.free.rings();
        let bridge = self.strings();
        if sounding {
            (self.quiet, self.still) = (0, false);
        } else if self.still {
            return 0.0;
        } else {
            self.quiet += 1;
            if self.quiet as f32 > self.hand.rate {
                for (mode, _) in &mut self.body {
                    mode.reset();
                }
                self.top.reset();
                self.still = true;
                return 0.0;
            }
        }
        let mut out = 0.0;
        for (mode, level) in &mut self.body {
            out += *level * mode.run(bridge);
        }
        self.patch.gain * self.top.run(out)
    }
}
crate::restore_fields!(Free {
    line,
    open,
    reach,
    a,
    lp,
    loss,
    take,
    follow
});
crate::restore_fields!(Bowed {
    patch,
    hand,
    players,
    free,
    body,
    top,
    clock,
    floor,
    quiet,
    still,
    down,
    jitter,
    onset,
    rock,
    asked
});
crate::restore_fields!(Player {
    tag,
    base,
    nut,
    bridge,
    span,
    a,
    lp,
    lag,
    harmonics,
    loss,
    stiff,
    disperse,
    turned,
    hz,
    note,
    open,
    ring,
    rings,
    free,
    glide,
    glide_left,
    vib,
    arm,
    speed,
    force,
    grip,
    draw,
    v,
    k,
    stuck,
    twist,
    twist_a,
    t,
    hold,
    stroke,
    trem,
    trem_rate,
    turn,
    own,
    noise,
    follow,
    age,
    press,
    deep,
    bite,
    weigh,
    round,
    rounded
});
crate::restore_copy!(Patch);
crate::restore_copy!(Hand);
crate::restore_copy!(Ring);
crate::restore_copy!(Arm);
