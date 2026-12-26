//! Brass: lips buzzing against a tube that ends in a bell. One model in
//! four sizes (trumpet, trombone, horn, tuba).
//!
//! The lips are a mass on a spring, and the valve the breath goes
//! through: the air through them is what the pressure in the mouth, over
//! the pressure in the mouthpiece, drives through their opening
//! (Bernoulli), nothing when they meet. The pressure in the mouthpiece
//! swings them (as it rises it pushes them shut: an outward-striking
//! valve, which buzzes over the lips' own frequency), about where the
//! player holds them. The mouthpiece is a cup of air and a throat. The
//! tube carries a wave out and a wave back; its far end is the flaring
//! bell, which sends low frequencies back early, higher ones later, and
//! lets what is over its cutoff out: its reflection is worked out from
//! its shape (the flare cut into thin slices, an open end after the
//! last) when the instrument is made. Nothing writes the buzz in: it is
//! what the lips do against the wave that comes back.
//!
//! A note is the length of tube (the valves, the slide) and the
//! resonance of that tube the lips lock to. The player sets the lips for
//! it: their own frequency, just over the resonance under the note's, so
//! that one cannot speak; how stiff they are, so that their swing gives
//! back a few times what the tube takes (more for a harder note); and
//! how far apart they are held (wider for more breath). The player's ear
//! then leans the lips and the tube until the note is in tune, as a
//! player lips a note and moves a slide. The breath is the pressure in
//! the mouth: a tongued note lets much of it go at once, with a stroke
//! that sets the lips going (and shuts it off first, on lips still
//! blowing), and is blown up to the rest; a sung note begins at under half of it and
//! is blown up to the note, and its vibrato is the lips rocking. No
//! player is still: breath and lips drift a little, and the air hisses.
//!
//! Louder is brighter, twice over: the lips swing harder and are shut for
//! more of each period, and a loud wave steepens on its way down the tube
//! (its crests travel faster than its troughs), which is the blare of
//! brass played hard: over all of a cylinder of its bore, and less over
//! a cone, which spreads the wave as it goes. A rise steepens up to a
//! shock; a fall is drawn out; no part of the wave reaches the bell
//! before the part sent ahead of it. What is heard is the wave the bell
//! lets out at its rim (what its open end does not turn back, of what
//! has come through the flare), from as near as makes one note as loud
//! as the next (a bell lets little of a low note out).
//!
//! What stands in the bell is a shape of the way out, not a filter after
//! it: a hand (a horn player's is always there), a plunger, a straight, a
//! cup or a harmon mute. Each turns waves back of its own; the player
//! follows with tube and lips, and a listener goes nearer by half of what
//! is lost. Over its corner a bell beams: who stands before it hears more
//! of the top, until it is turned away. A rolled tongue, a growling throat and a voice sung into it
//! are the breath's pressure broken or swung before it meets the lips.
//!
//! Sources: McIntyre, Schumacher and Woodhouse 1983 (an instrument as a
//! nonlinear valve against a reflection function); Adachi and Sato 1996
//! and Velut and others 2017 (the lips and their numbers); Fletcher and
//! Rossing, Campbell 2004 (brass acoustics; the bell's cutoff; the
//! mouthpiece); Levine and Schwinger 1948 (the open end); Hirschberg and
//! others 1996, Msallam and others 2000 (the wave steepening); Bromage
//! and others 2010 (how the opening between the lips grows); Dell and
//! others 2010 (a horn with and without its hand); Velut and others 2016
//! (a voice sung into a trombone) and 2017 (a mute's own resonance); J. O.
//! Smith, Physical Audio Signal Processing (tubes as delay lines, a horn
//! as slices).
//!
//! Not in the model: the walls' losses beyond one low-pass a round trip,
//! the bends and the valves' own bores (a tube is as long as the note
//! asks, not one of seven), the backbore as anything but tube, the wave
//! in the bell as anything but plane, the lips as more than one mass
//! (their second, sideways motion), the player's mouth and throat as
//! tubes of their own, a mute's walls as anything but still.

use crate::filter::Biquad;
use crate::modulate::Rock;
use crate::noise::White;
use crate::part::Part as _;
use crate::ring::Ring;
use crate::smooth::coef;
use crate::tube::{self, C};

/// Players (a mouth and a tube each) an instrument has: the notes it
/// sounds at once.
pub const PLAYERS: usize = tube::PLAYERS;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex};

/// The density of air (kg/m^3).
const RHO: f32 = 1.2;
/// How much faster a wave's crest travels for each pascal it stands over
/// the air at rest, as a share of the speed of sound: (γ + 1) / 2γP.
const STEEPEN: f32 = 8.46e-6;
/// How uneven the air through the lips is: the hiss in a blown note.
const HISS: f32 = 0.13;
/// Over what pitch (Hz) that dies away: recorded, a trumpet's breath is 25 dB
/// weaker over 4 kHz than from one to four.
const RUSH: f32 = 2500.0;
/// How far the breath and the lips drift, as shares of the breath and of
/// the lips' frequency, and how many times a second.
const DRIFT: [(f32, f32); 2] = [(0.03, 2.0), (0.004, 3.0)];
/// How many times stronger a short wave is before the bell than all round: it
/// leaves the flare where that opens past 45 degrees, and so goes into a cone
/// that wide, a share of `(1 - cos 45) / 2` of all directions.
const BEAM: f32 = 2.613;
/// Every so many samples the drift is worked out.
const SLOW: u64 = 32;
/// How many times a second a rolled tongue breaks the breath, and a
/// growling throat (which is rougher the less even it is).
const ROLLED: f32 = 26.0;
const GROWLED: f32 = 68.0;

/// How far the pitch rocks either side of a note that is sung, in
/// semitones, and how many times a second.
const VIBRATO: (f32, f32) = (0.12, 5.0);
/// How deep a note that is not sung is rocked where the page asks for
/// `vibrato` times the player's own, which on such a note is none: from
/// nothing at one to a sung note's at four (that times is taken after).
fn asked(vibrato: f32) -> f32 {
    VIBRATO.0 * ((vibrato - 1.0) / 3.0).clamp(0.0, 1.0)
}
/// The step, in Hz, of the table of the bell's lag.
const STEP: f32 = 8.0;
/// A semitone, as the natural logarithm of its ratio.
const SEMITONE: f32 = 0.057_762_265;
/// Where the lips' own frequency is set for a note on resonance `mode`
/// of its tube, as a share of the note's, and how sharp their resonance
/// is. Lips that the breath pushes open buzz only over their own
/// frequency: they are set over the resonance under the note's, so that
/// one cannot speak, and the nearer that puts them to the note the more
/// exactly they are held (or they would pull the note far over the
/// tube's resonance), though not so exactly that they buzz by themselves
/// between two resonances.
fn lips(mode: u32, over: f32, exact: f32) -> (f32, f32) {
    let mode = mode.max(2) as f32;
    (1.0 - (1.0 - over) / mode, exact * mode.sqrt())
}
/// How far the ear leans the tube and the lips either way, as a share
/// of the tube's length and of the lips' frequency.
const LEAN: f32 = 0.12;

/// A brass instrument: its tube, its bell, its mouthpiece and the lips
/// on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    /// The note (MIDI) the open tube is named for: an octave under its
    /// second resonance. Valves or a slide lower it up to six semitones.
    pub pedal: f32,
    /// The highest note it is played to (MIDI).
    pub top: f32,
    /// The tube's radius, the bell's radius at its rim and the length of
    /// the flare between them (m).
    pub bore: f32,
    pub bell: f32,
    pub flare: f32,
    /// How late the flare opens: the radius grows as the distance left
    /// to a point past the rim, to minus this power (a Bessel horn).
    pub shape: f32,
    /// The mouthpiece: its cup's volume (m^3), its throat's radius and
    /// the length of the air that moves in it (m). The throat is the
    /// narrow neck alone (the backbore after it widens into the tube and
    /// is taken as tube), and the cup's volume is the one that rings
    /// with that neck where such a mouthpiece pops when slapped: more
    /// than the cup itself holds, the backbore's air being in it.
    pub cup: f32,
    pub throat: (f32, f32),
    /// The lips, as the player sets them for each note: how wide the gap
    /// between them is (m); how freely they swing for the softest and
    /// the hardest note (how many times over what the tube takes from
    /// them their swing gives back: they are held just so stiff for the
    /// note and the breath, and a hard note's swing shuts them for more
    /// of each period); and how far apart they are held (what leaks
    /// through them at rest, in the same measure: wider for more
    /// breath).
    pub lips: (f32, (f32, f32), f32),
    /// How late in its loudness it brightens: the power of a note's force
    /// that its lips' freedom goes by (1 evenly; 3 hardly before forte).
    pub late: f32,
    /// How much of the breath a tongued note begins with, and the seconds in
    /// which its player blows it up to the rest: how it opens.
    pub opens: (f32, f32),
    /// How hard the tongue's stroke sets the lips going, as a share of what
    /// swings them as wide as they are held apart: what a note speaks by.
    pub struck: f32,
    /// How far the player's lips wander, against a trombone's.
    pub wanders: f32,
    /// How exactly the lips are held: the sharpness of their resonance
    /// on the tube's first resonance (on the fourth, twice that).
    pub exact: f32,
    /// Where the lips are set between the resonance under the note's
    /// (0) and the note's own (1).
    pub over: f32,
    /// The breath: the pressure in the mouth (Pa) for the softest and
    /// the hardest note, at the note two octaves over the pedal (a
    /// higher note takes more).
    pub breath: (f32, f32),
    /// How much of the tube a loud wave steepens over, as a share of
    /// the way to the bell: where the bore is a cylinder all of it, and
    /// where it widens into a cone less (a wave that spreads as it goes
    /// steepens the less, so that only the hardest notes blare): the
    /// trumpet's whole tube, little of the horn's and the tuba's long cones
    /// (found with the lips and the breath, by recorded notes).
    pub cylinder: f32,
    /// The hand: whether it is in the bell (a horn's; before the rim, a
    /// plunger's, any other's), and how far in the player has it who asks
    /// for nothing (0 out, 1 stopped).
    pub hand_in: bool,
    pub hand: f32,
    /// How far its bell points past who listens: 0 at them, 1 away. The less
    /// at them the less of its beam ([`BEAM`]) they stand in, and the more of
    /// its top goes elsewhere.
    pub turned: f32,
    /// How much softer it is an octave over the middle of its range (dB): a
    /// player who does not let the top stand out.
    pub eases: f32,
    /// What a listener gets of the wave the bell lets out.
    pub gain: f32,
}

impl Patch {
    /// A trumpet in B flat.
    pub const TRUMPET: Patch = Patch {
        pedal: 46.0,
        top: 84.0,
        bore: 0.0058,
        bell: 0.061,
        flare: 0.55,
        shape: 0.65,
        cup: 3.6e-6,
        throat: (0.001_83, 0.0117),
        lips: (0.012, (7.2, 9.6), 1.31),
        late: 0.76,
        opens: (0.65, 0.06),
        struck: 2.77,
        wanders: 2.5,
        exact: 11.0,
        over: 0.4,
        breath: (750.0, 14400.0),
        cylinder: 1.0,
        hand_in: false,
        hand: 0.0,
        turned: 0.0,
        eases: 0.0,
        gain: 5.6e-4,
    };
    /// A tenor trombone. (The lips, the breath and the steepening of all
    /// four: of some thousand settings each, among those that speak at once,
    /// soft and low too, near the nearest to the harmonics of notes recorded
    /// pp, mf and ff.)
    pub const TROMBONE: Patch = Patch {
        pedal: 34.0,
        top: 74.0,
        bore: 0.0069,
        bell: 0.108,
        flare: 0.7,
        shape: 0.7,
        cup: 1.5e-5,
        throat: (0.0033, 0.02),
        lips: (0.018, (6.5, 25.6), 1.4),
        late: 3.75,
        // (A recorded trombone's top opens in a tenth of a second and more.)
        opens: (0.5, 0.12),
        struck: 3.5,
        wanders: 1.0,
        exact: 11.0,
        over: 0.4,
        breath: (1480.0, 11350.0),
        cylinder: 0.184,
        hand_in: false,
        hand: 0.0,
        turned: 0.65,
        eases: 0.0,
        gain: 1.45e-3,
    };
    /// A horn in F (the French horn).
    pub const HORN: Patch = Patch {
        pedal: 29.0,
        top: 77.0,
        bore: 0.0075,
        bell: 0.15,
        flare: 0.85,
        shape: 0.8,
        cup: 1.08e-5,
        throat: (0.0023, 0.0112),
        lips: (0.011, (7.0, 12.0), 1.92),
        late: 1.97,
        opens: (0.65, 0.06),
        struck: 1.5,
        wanders: 1.0,
        exact: 11.0,
        over: 0.4,
        breath: (980.0, 7400.0),
        cylinder: 0.11,
        hand_in: true,
        // (A gap 23 mm in radius: with it a horn's resonances go on over 750
        // Hz, as Dell and others 2010 measured them. On one of the places
        // worked out: between two, waves of two phases weaken each other.)
        hand: 0.25,
        turned: 0.35,
        eases: 2.5,
        gain: 2.24e-3,
    };
    /// A tuba in B flat.
    pub const TUBA: Patch = Patch {
        pedal: 22.0,
        top: 58.0,
        bore: 0.0095,
        bell: 0.19,
        flare: 0.85,
        shape: 0.75,
        cup: 7.5e-5,
        throat: (0.0041, 0.0233),
        lips: (0.028, (11.7, 22.8), 1.69),
        late: 4.96,
        opens: (0.65, 0.06),
        struck: 1.93,
        wanders: 0.35,
        exact: 11.0,
        over: 0.4,
        breath: (1890.0, 13000.0),
        cylinder: 0.14,
        hand_in: false,
        hand: 0.0,
        turned: 0.8,
        eases: 0.0,
        gain: 4.9e-3,
    };

    /// The lowest and the highest note it plays (MIDI): the second
    /// resonance of its longest tube (every valve down, the slide out),
    /// and its top.
    pub fn range(&self) -> (f32, f32) {
        (self.pedal + 6.0, self.top)
    }

    /// Whether the slide (or the valves) can take resonance `mode` to `hz`:
    /// from the open tube to six semitones longer.
    fn slides(&self, mode: u32, hz: f32) -> bool {
        let open = crate::hz(self.pedal - 0.5) * mode as f32;
        hz <= open * 1.04 && hz >= open * 0.68
    }

    /// The resonance of the tube a note of `hz` is played on: the lowest
    /// (the second at the least) that the open tube has at or over the
    /// note (within half a semitone), so the tube is lengthened seven
    /// and a half semitones at the most (between the second resonance
    /// and the third; less between higher ones).
    pub fn resonance(&self, hz: f32) -> u32 {
        let open = crate::hz(self.pedal - 0.5);
        ((hz / open).ceil().clamp(2.0, 64.0)) as u32
    }
}

/// What the player does for a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breath {
    /// Tongued, blown for as long as the note lasts, then stopped.
    Long,
    /// Tongued and short, however long the note is written.
    Staccato,
    /// Begun softly and blown harder as it goes: the note is reached at
    /// its loudest two thirds through.
    Swell,
    /// A long note let fall at its end: the lips slacken and the pitch
    /// drops through the tube's resonances as the breath gives out.
    Fall,
    /// The lips start slack, an octave under, and tighten up through the
    /// tube's resonances into the note.
    Rip,
    /// Not tongued: the breath of the note before goes on, and the lips
    /// (and the valves) move to this one. With nobody sounding, a long
    /// note.
    Slur,
    /// Sung (cantabile), as a player gives a slow tune: begun gently at
    /// under half the breath and blown up to the note over its first
    /// third (0.4 s at the most), then held, the lips rocking the pitch
    /// (vibrato) once it has been held a quarter of a second.
    Sung,
}

/// What stands in the bell. Each is a shape of the way the air has left:
/// it turns part of the wave back where it narrows, which is what moves
/// the tube's resonances and what colours the sound; nothing is filtered
/// afterwards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mute {
    /// Nothing.
    #[default]
    Open,
    /// A cone on three corks: the air goes round it through a thin gap,
    /// and its hollow body, open towards the player, rings beside it.
    Straight,
    /// A straight mute with a cup that stands close to the bell's rim.
    Cup,
    /// Corked tight: all the air goes through its hollow body and out of a
    /// thin stem.
    Harmon,
}

/// How far off the bell's wall a straight mute's corks hold it, and how wide
/// its hollow body is, as shares of the bell's radius: the two together put
/// the one resonance it adds to a trombone where it was measured, at 66 Hz
/// (Velut and others 2017), under every note that is played.
const GAP: f32 = 0.03;
const BODY: f32 = 0.52;
/// How much of what an open bell lets out comes through the walls of a
/// straight or a cup mute, and of a harmon. (With none, a pitch the hollow body
/// swallows would lose all its odd harmonics, and be heard an octave up.)
const WALLS: (f32, f32) = (0.15, 0.06);
/// How many places the hand (in a horn's bell) or the plunger (before
/// another's) is worked out for, from out to shut: between two of them the wave sent
/// back is so much of the one's and so much of the other's (which gives
/// out no more than either).
const HANDS: usize = 5;

/// The way out of the bell: what is in it, as so much room for the air at
/// each place on the way to the rim.
#[derive(Clone, Copy)]
struct Way {
    patch: Patch,
    mute: Mute,
    /// The radius the hand or the plunger leaves at the most (m).
    room: f32,
}

impl Way {
    /// The way with the hand as far in as `hand` (0 none, 1 stopped).
    fn new(patch: Patch, mute: Mute, hand: f32) -> Way {
        // (None at all; then, each quarter of the way in leaving the same
        // share of the room: a horn player's hand to a chink two hundredths
        // of the bell's radius, a plunger from the whole rim to that.)
        let near: f32 = if patch.hand_in { 0.3 } else { 1.0 };
        let room = match hand <= 0.0 {
            true => 10.0 * patch.bell,
            false => patch.bell * near * (0.02 / near).powf(hand.min(1.0)),
        };
        Way { patch, mute, room }
    }

    /// The bell's own radius `left` metres before its rim.
    fn wall(&self, left: f32) -> f32 {
        let p = &self.patch;
        let wide = (p.bell / p.bore).max(1.01).powf(1.0 / p.shape);
        let past = p.flare / (wide - 1.0);
        p.bell * (past / (left.max(0.0) + past)).powf(p.shape)
    }

    /// The mute's length in this bell (m), and how far before the rim it
    /// ends.
    fn mute(&self) -> (f32, f32) {
        (1.7 * self.patch.bell, 0.1 * self.patch.bell)
    }

    /// The area open to the air `left` metres before the rim.
    fn area(&self, left: f32) -> f32 {
        let disc = |r: f32| PI * r * r;
        let wall = self.wall(left);
        let bell = self.patch.bell;
        let (long, end) = self.mute();
        let inside = left > end && left < end + long;
        let open = match self.mute {
            Mute::Open => disc(wall),
            // (The corks hold it off the wall.)
            Mute::Straight if inside => disc(wall).min(TAU * wall * GAP * bell),
            Mute::Cup if inside => disc(wall).min(TAU * wall * GAP * bell),
            // (The cup's edge before the rim.)
            Mute::Cup if left <= end => disc(wall).min(TAU * bell * 0.07 * bell),
            Mute::Straight | Mute::Cup => disc(wall),
            // (Its mouth, its body, its stem.)
            Mute::Harmon if left <= end => disc(self.stem()),
            Mute::Harmon if left < end + 0.3 * long => disc(self.stem()),
            Mute::Harmon if left < end + 0.9 * long => disc(0.55 * bell),
            Mute::Harmon if inside => disc(0.2 * bell),
            Mute::Harmon => disc(wall),
        };
        if self.patch.hand_in && self.mute != Mute::Open {
            // (In a horn it is laid over the mute's end.)
            let over = left < 0.1 * bell;
            return if over {
                open.min(disc(self.room))
            } else {
                open
            };
        }
        let held = if self.patch.hand_in {
            // The hand: from a bell's radius before the rim to a third of
            // one, where the bell is still narrow enough to be closed.
            left > 0.35 * bell && left < bell
        } else {
            left < 0.12 * bell
        };
        if held {
            open.min(disc(self.room))
        } else {
            open
        }
    }

    fn stem(&self) -> f32 {
        0.06 * self.patch.bell
    }

    /// The radius of what the wave leaves by.
    fn rim(&self) -> f32 {
        (self.area(0.0) / PI).sqrt()
    }

    /// A straight or cup mute's hollow body: where it opens into the way
    /// (metres before the rim), its length and its area.
    fn body(&self) -> Option<(f32, f32, f32)> {
        let (long, end) = self.mute();
        let r = BODY * self.patch.bell;
        matches!(self.mute, Mute::Straight | Mute::Cup).then_some((end + long, long, PI * r * r))
    }
}

/// The wave the bell sends back for a click sent into it, and the wave
/// it lets out, a sample a tap each: the way through the flare cut into
/// slices a wave crosses in half a sample (so both ways through one is a
/// sample), worked at twice the rate, a part of the wave turned back
/// wherever the way widens or narrows, a mute's hollow body as a closed tube
/// beside it, and an open end after the last that turns back what is too
/// long a wave to leave it. `taps` long, faded out over the last fifth.
fn bell(rate: f32, way: &Way, taps: usize) -> (Vec<f32>, Vec<f32>) {
    let patch = &way.patch;
    let dx = C / (2.0 * rate);
    let slices = ((patch.flare / dx).round() as usize).clamp(2, 100_000);
    let area = |slice: usize| {
        if slice == 0 {
            return PI * patch.bore * patch.bore;
        }
        way.area(patch.flare - (slice as f32 - 0.5) * dx)
    };
    // What each change of width turns back of a wave going out.
    let turns: Vec<f32> = (0..slices)
        .map(|j| {
            let (a, b) = (area(j), area(j + 1));
            (a - b) / (a + b)
        })
        .collect();
    // The hollow body: at which slice it opens, its share of the areas
    // that meet there, and the wave in it (down and back, a slot a step).
    let body = way.body().map(|(left, long, wide)| {
        let at = (((patch.flare - left) / dx) as usize).clamp(1, slices - 1);
        let meet = area(at) + area(at + 1) + wide;
        let each = [area(at), area(at + 1), wide].map(|a| 2.0 * a / meet);
        let steps = ((2.0 * long / dx) as usize).max(2);
        (at, each, vec![0.0f32; steps])
    });
    let (at, each, mut hollow) = body.unwrap_or((usize::MAX, [0.0; 3], Vec::new()));
    let mut slot = 0;
    // The open end: it turns a wave back upside down, all of a long one
    // and less of a short one (Levine and Schwinger's end, as one pole).
    let end = 1.0 - (-C / (1.2266 * way.rim() * 2.0 * rate)).exp();
    // (Narrow ways rub: a wave loses a share a slice, as in any tube.)
    let rub: Vec<f32> = (0..slices)
        .map(|j| tube::walls(500.0, (area(j + 1) / PI).sqrt().min(0.02), dx))
        .collect();
    let (mut out, mut back) = (vec![0.0f32; slices], vec![0.0f32; slices]);
    let (mut right, mut left) = (out.clone(), back.clone());
    let mut open = 0.0;
    let mut twice = Vec::with_capacity(2 * taps);
    let mut gone = Vec::with_capacity(2 * taps);
    // (What is heard far off goes as the air moved, not as the pressure at
    // the rim: a narrow way out gives less of the same pressure.)
    let heard = way.rim() / patch.bell;
    for t in 0..2 * taps {
        if let Some(first) = out.first_mut() {
            *first = if t == 0 { 1.0 } else { 0.0 };
        }
        let waves = out.iter().zip(&back).zip(&turns).zip(&rub);
        for ((((f, b), k), rub), (r, l)) in waves.zip(right.iter_mut().zip(left.iter_mut())) {
            *r = ((1.0 + k) * f - k * b) * rub;
            *l = (k * f + (1.0 - k) * b) * rub;
        }
        if let (Some(f), Some(b), Some(h)) = (out.get(at), back.get(at), hollow.get_mut(slot)) {
            // Three tubes meet: the pressure they share.
            let from = 0.6 * *h;
            let [a, c, w] = each;
            let shared = a * f + c * b + w * from;
            if let (Some(r), Some(l)) = (right.get_mut(at), left.get_mut(at)) {
                (*r, *l) = (shared - b, shared - f);
            }
            *h = shared - from;
            slot = (slot + 1) % hollow.len();
        }
        for (to, from) in out.iter_mut().skip(1).zip(&right) {
            *to = *from;
        }
        for (to, from) in back.iter_mut().zip(left.iter().skip(1)) {
            *to = *from;
        }
        let reached = right.last().copied().unwrap_or(0.0);
        open += end * (reached - open);
        if let Some(last) = back.last_mut() {
            *last = -open;
        }
        twice.push(left.first().copied().unwrap_or(0.0));
        // (What the open end does not turn back goes out.)
        gone.push(heard * (reached - open));
    }
    // To the instrument's rate: every other sample, after a low-pass
    // that has nothing left at the top of the faster rate.
    let blur = [1.0f32, 4.0, 6.0, 4.0, 1.0].map(|h| h / 8.0);
    let halved = |twice: &[f32]| -> Vec<f32> {
        (0..taps)
            .map(|m| {
                let mut sum = 0.0;
                for (j, h) in blur.iter().enumerate() {
                    if let Some(at) = (2 * m).checked_sub(j) {
                        sum += h * twice.get(at).copied().unwrap_or(0.0);
                    }
                }
                let last = (taps - m) as f32 / (0.2 * taps as f32);
                sum * last.min(1.0)
            })
            .collect()
    };
    // (All of a standing pressure comes back and none of it gets out: what
    // is left of either in so many taps is shared among them all.)
    let mut back = halved(&twice);
    let short = (back.iter().sum::<f32>() + 1.0) / taps.max(1) as f32;
    for tap in &mut back {
        *tap -= short;
    }
    // (Nothing in a bell sends back more than reaches it. A narrow way out
    // rings longer than the taps go, and what is cut off can leave a pitch
    // a little over all of itself: then all of it is taken down to that.)
    let most = of_sines(rate, &back, &[], 2000.0)
        .iter()
        .map(|[re, im, ..]| re.hypot(*im))
        .fold(1.0, f32::max);
    for tap in &mut back {
        *tap /= most;
    }
    let mut gone = halved(&gone);
    let left = gone.iter().sum::<f32>() / taps.max(1) as f32;
    for tap in &mut gone {
        *tap -= left;
    }
    (back, gone)
}

/// What a way out does with a sine of each frequency, a frequency every
/// [`STEP`] Hz from none to `top`: what it sends back and what it lets out,
/// as complex numbers.
fn of_sines(rate: f32, back: &[f32], out: &[f32], top: f32) -> Vec<[f32; 4]> {
    let count = (top / STEP) as usize + 2;
    (0..count)
        .map(|k| {
            let w = TAU * STEP * k as f32 / rate;
            let (sin, cos) = w.sin_cos();
            let mut sums = [0.0f32; 4];
            let (mut c, mut s) = (1.0f32, 0.0f32);
            for (i, tap) in back.iter().enumerate() {
                let gone = out.get(i).copied().unwrap_or(0.0);
                sums[0] += tap * c;
                sums[1] -= tap * s;
                sums[2] += gone * c;
                sums[3] -= gone * s;
                (c, s) = (c * cos - s * sin, s * cos + c * sin);
            }
            sums
        })
        .collect()
}

/// What a wave of each frequency finds at the bell: how much of it comes
/// back, how far behind in radians (half a turn for the longest: an open end
/// turns a wave upside down; more the deeper into the flare a shorter wave
/// gets), and how much of it goes out.
type Sines = Vec<(f32, f32, f32)>;

/// What is let out where there is so much of each way.
fn lets_mixed(ways: &[Out], mix: &[f32; WAYS]) -> Lets {
    std::array::from_fn(|k| {
        let of = |(way, share): (&Out, &f32)| share * way.lets.get(k).copied().unwrap_or(0.0);
        let power: f32 = ways.iter().zip(mix).map(|w| of(w).powi(2)).sum();
        power.sqrt()
    })
}

/// How much nearer a listener goes to a note of which the bell lets out
/// `heard` where the player's own lets out `own`: half of the loss in dB, as
/// to a soft one, so that a mute mutes and is still there (and as much
/// farther off where what is in the bell rings with the note).
fn nearer(own: f32, heard: f32) -> f32 {
    (own / heard.max(1e-9)).sqrt().clamp(0.4, 12.0)
}

/// The way there is most of. What comes back up the tube is this one's alone:
/// half of one bell's wave and half of another's can cancel (a mute's hollow
/// body turns some pitches over), and then the lips have nothing to lock to.
fn nearest(mix: &[f32; WAYS]) -> usize {
    let most = mix.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
    most.map_or(0, |(k, _)| k)
}

/// Those of so much of each way (`mix`), into `sines`.
fn sines_of(ways: &[Out], mix: &[f32; WAYS], sines: &mut Sines) {
    let mut lag = PI;
    let near = ways.get(nearest(mix));
    for (k, sine) in sines.iter_mut().enumerate() {
        let (mut ore, mut oim) = (0.0f32, 0.0f32);
        for (way, share) in ways.iter().zip(mix).filter(|(_, share)| **share > 0.0) {
            let [.., re, im] = way.sines.get(k).copied().unwrap_or([0.0; 4]);
            ore += share * re;
            oim += share * im;
        }
        let of = near.and_then(|w| w.sines.get(k)).copied();
        let [re, im, ..] = of.unwrap_or([0.0; 4]);
        let now = -im.atan2(re);
        lag += (now - lag + PI).rem_euclid(TAU) - PI;
        *sine = (re.hypot(im), lag, ore.hypot(oim));
    }
}

/// The mutes a bell is worked out for, each with nothing before it and shut
/// (a horn player's hand is not in the bell with a mute); then the ways out
/// of a bell with no mute, one for each place of the hand.
const MUTES: [Mute; 3] = [Mute::Straight, Mute::Cup, Mute::Harmon];
const WAYS: usize = HANDS + 2 * MUTES.len();
/// The samples a moving hand's wave takes from one mix of ways to the next.
const MOVE: u32 = 64;

/// How much a way lets out of a sine at each of these places, so many an
/// octave from [`LETS_FROM`] Hz up.
type Lets = [f32; 32];
const LETS_FROM: f32 = 40.0;
const LETS_OCTAVE: f32 = 4.0;

/// Where those of a way are, given what it lets out for a click.
fn lets_of(rate: f32, gone: &[f32]) -> Lets {
    std::array::from_fn(|k| {
        let hz = LETS_FROM * 2f32.powf(k as f32 / LETS_OCTAVE);
        if hz > 0.45 * rate {
            return 0.0;
        }
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let (mut re, mut im, mut c, mut s) = (0.0f32, 0.0f32, 1.0f32, 0.0f32);
        for tap in gone {
            re += tap * c;
            im -= tap * s;
            (c, s) = (c * cos - s * sin, s * cos + c * sin);
        }
        re.hypot(im)
    })
}

/// How much of a note of `hz`, all of its harmonics, is let out: each half
/// as strong in the tube as one an octave under it.
fn let_out(lets: &Lets, hz: f32) -> f32 {
    let power: f32 = (1..=16)
        .map(|k| {
            let at = LETS_OCTAVE * (hz * k as f32 / LETS_FROM).max(1.0).log2();
            let under = (at as usize).min(lets.len() - 2);
            let of = |k: usize| lets.get(k).copied().unwrap_or(0.0);
            let part = (at - under as f32).min(1.0);
            ((of(under) + (of(under + 1) - of(under)) * part) / k as f32).powi(2)
        })
        .sum();
    power.sqrt()
}

/// One way out, worked out: what it sends back and lets out for a click,
/// oldest first (as the rings' windows are dotted with them), and of sines.
#[derive(Clone)]
struct Out {
    back: Vec<f32>,
    gone: Vec<f32>,
    sines: Vec<[f32; 4]>,
    lets: Lets,
    /// How many of its taps are any, the latest ones.
    long: usize,
}
crate::restore_fields!(Out {
    back,
    gone,
    sines,
    lets,
    long
});

/// The ways out of one bell: worked out once for its shape and rate and never
/// changed, so whoever has such a bell has the same ones.
#[derive(Clone)]
struct Ways(Arc<Vec<Out>>);

impl crate::Restore for Ways {
    fn restore(&mut self, made: &Ways) {
        if !Arc::ptr_eq(&self.0, &made.0) {
            self.0 = Arc::clone(&made.0);
        }
    }
}

impl std::ops::Deref for Ways {
    type Target = [Out];
    fn deref(&self) -> &[Out] {
        &self.0
    }
}

/// What a bell's ways are worked out from.
type Shape = ([u32; 6], bool);
/// The bells last worked out, and how many are kept.
static BELLS: Mutex<Vec<(Shape, Ways)>> = Mutex::new(Vec::new());
const KEPT: usize = 8;

/// The ways out of `patch`'s bell at `rate`, for sines up to `top` Hz.
fn ways(rate: f32, patch: &Patch, top: f32) -> Ways {
    let shape = [rate, top, patch.bore, patch.bell, patch.flare, patch.shape].map(f32::to_bits);
    let shape = (shape, patch.hand_in);
    let kept = || BELLS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, ways)) = kept().iter().find(|(s, _)| *s == shape) {
        return ways.clone();
    }
    let made = Ways(Arc::new(work_out(rate, patch, top)));
    let mut kept = kept();
    if kept.len() >= KEPT {
        kept.remove(0);
    }
    kept.push((shape, made.clone()));
    made
}

/// Each way out of `patch`'s bell.
fn work_out(rate: f32, patch: &Patch, top: f32) -> Vec<Out> {
    let taps = taps(rate, patch);
    let short = ((3.0 * patch.flare / C + 0.002) * rate) as usize + 32;
    let (_, open) = bell(rate, &Way::new(*patch, Mute::Open, 0.0), taps);
    (0..WAYS)
        .map(|k| {
            let (mute, hand) = match k.checked_sub(HANDS) {
                None => (Mute::Open, k as f32 / (HANDS - 1) as f32),
                Some(k) => (
                    MUTES.get(k / 2).copied().unwrap_or_default(),
                    (k % 2) as f32,
                ),
            };
            // (An open bell is soon done; what is shut rings longer.)
            let long = match mute == Mute::Open && hand < 0.3 {
                true => short.min(taps),
                false => taps,
            };
            let (mut back, mut gone) = bell(rate, &Way::new(*patch, mute, hand), long);
            back.resize(taps, 0.0);
            gone.resize(taps, 0.0);
            let through = match mute {
                Mute::Open => 0.0,
                Mute::Straight | Mute::Cup => WALLS.0,
                Mute::Harmon => WALLS.1,
            };
            for (gone, open) in gone.iter_mut().zip(&open) {
                *gone += through * open;
            }
            let sines = of_sines(rate, &back, &gone, top);
            let lets = lets_of(rate, &gone);
            back.reverse();
            gone.reverse();
            Out {
                back,
                gone,
                sines,
                lets,
                long,
            }
        })
        .collect()
}

/// How many taps a bell's response is at the most: as long as a mute's hollow
/// body rings, or all but.
fn taps(rate: f32, patch: &Patch) -> usize {
    ((4.0 * patch.flare / C + 0.008) * rate) as usize + 64
}

/// The bell as it is now: a mix of ways, and the mix it is moving to.
#[derive(Clone)]
struct Bell {
    ways: Ways,
    /// What it sends back and lets out now, and by the end of this move.
    now: [Vec<f32>; 2],
    to: [Vec<f32>; 2],
    /// How many of those taps are any, now and by then.
    long: [usize; 2],
    /// Samples of the move left (0: at rest), and where the hand and the
    /// mutes are.
    left: u32,
    at: [f32; 4],
    own_hand: f32,
    sines: Sines,
    /// Those of the bell as the player has it who asks for nothing.
    own: Sines,
    /// What it lets out at so many places now, and as the player has it.
    lets: Lets,
    own_lets: Lets,
}
crate::restore_fields!(Bell {
    ways,
    now,
    to,
    left,
    at,
    own_hand,
    sines,
    own,
    lets,
    own_lets,
    long
});

/// How much of each way a hand (0 out, 1 stopped; `own` where the player has
/// it) and so much of each mute make.
fn mixed(own: f32, [hand, mutes @ ..]: [f32; 4]) -> [f32; WAYS] {
    let sum: f32 = mutes.iter().sum();
    let most = sum.max(1.0);
    let place = hand.clamp(0.0, 1.0) * (HANDS - 1) as f32;
    let under = (place as usize).min(HANDS - 2);
    let part = place - under as f32;
    let shut = ((hand - own) / (1.0 - own).max(0.1)).clamp(0.0, 1.0);
    let mut mix = [0.0; WAYS];
    let mut put = |way: usize, share: f32| {
        if let Some(m) = mix.get_mut(way) {
            *m = share;
        }
    };
    let open = 1.0 - sum / most;
    put(under, open * (1.0 - part));
    put(under + 1, open * part);
    for (k, share) in mutes.iter().enumerate() {
        put(HANDS + 2 * k, share / most * (1.0 - shut));
        put(HANDS + 2 * k + 1, share / most * shut);
    }
    mix
}

impl Bell {
    fn new(rate: f32, patch: &Patch, top: f32) -> Bell {
        let taps = taps(rate, patch);
        let ways = ways(rate, patch, top);
        let count = ways.first().map_or(0, |w| w.sines.len());
        let mut bell = Bell {
            ways,
            now: [vec![0.0; taps], vec![0.0; taps]],
            to: [vec![0.0; taps], vec![0.0; taps]],
            long: [taps, taps],
            left: 0,
            own_hand: patch.hand,
            at: [patch.hand, 0.0, 0.0, 0.0],
            sines: vec![(1.0, PI, 0.0); count],
            own: vec![(1.0, PI, 0.0); count],
            lets: [0.0; 32],
            own_lets: [0.0; 32],
        };
        let mix = mixed(patch.hand, bell.at);
        bell.mix(&mix);
        bell.now.clone_from(&bell.to);
        bell.long[0] = bell.long[1];
        sines_of(&bell.ways, &mix, &mut bell.sines);
        bell.own.clone_from(&bell.sines);
        bell.lets = lets_mixed(&bell.ways, &mix);
        bell.own_lets = bell.lets;
        bell
    }

    /// What it does with sines, as the hand and the mutes are now.
    fn settle(&mut self) {
        let mix = mixed(self.own_hand, self.at);
        sines_of(&self.ways, &mix, &mut self.sines);
        self.lets = lets_mixed(&self.ways, &mix);
    }

    /// How much nearer a listener goes to a note of `hz` as it is now.
    fn nearer(&self, hz: f32) -> f32 {
        nearer(let_out(&self.own_lets, hz), let_out(&self.lets, hz))
    }

    /// What it is moving to: so much of each way let out, and the nearest
    /// one's wave sent back.
    fn mix(&mut self, mix: &[f32; WAYS]) {
        for to in &mut self.to {
            to.fill(0.0);
        }
        let in_it = self.ways.iter().zip(mix).filter(|(_, s)| **s > 0.0);
        self.long[1] = in_it.map(|(way, _)| way.long).max().unwrap_or(0);
        let [back, gone] = &mut self.to;
        if let Some(way) = self.ways.get(nearest(mix)) {
            back.copy_from_slice(&way.back);
        }
        for (way, share) in self.ways.iter().zip(mix).filter(|(_, s)| **s > 0.0) {
            for (to, tap) in gone.iter_mut().zip(&way.gone) {
                *to += share * tap;
            }
        }
    }

    /// One sample on: the hand and the mutes on their way to `to`, all the
    /// way in a twentieth of a second at the quickest. Whether it
    /// set out for a new place.
    fn step(&mut self, to: [f32; 4], rate: f32) -> bool {
        if self.left > 0 {
            self.left -= 1;
            if self.left > 0 {
                return false;
            }
            std::mem::swap(&mut self.now, &mut self.to);
            self.long.swap(0, 1);
        }
        if to == self.at {
            return false;
        }
        let far = MOVE as f32 * 20.0 / rate;
        for (at, to) in self.at.iter_mut().zip(to) {
            *at += (to - *at).clamp(-far, far);
        }
        let mix = mixed(self.own_hand, self.at);
        self.mix(&mix);
        self.left = MOVE;
        true
    }

    /// What it makes of what has reached it: sent back (0) or let out (1).
    fn of(&self, reached: &[f32], which: usize) -> f32 {
        let [now, to] = [&self.now, &self.to].map(|x| x.get(which).map_or(&[][..], Vec::as_slice));
        // (The latest `n` of each: before them there is nothing in the bell.)
        let last = |x: &[f32], n: usize| dot(tail(reached, n), tail(x, n));
        let [n, soon] = self.long;
        let here = last(now, n);
        if self.left == 0 {
            return here;
        }
        let part = 1.0 - self.left as f32 / MOVE as f32;
        here + (last(to, soon) - here) * part
    }
}

/// What the player does besides the notes, all of it while they sound. The
/// default is the player who does none of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turns {
    /// The hand in the bell or the plunger before it: -1 out, 0 the
    /// player's own, 1 closed.
    pub hand: f32,
    /// How much of a straight mute, a cup mute, a harmon mute is in.
    pub mute: f32,
    pub cup: f32,
    pub harmon: f32,
    /// How far the bell is turned from the listener: 0 at them, 1 behind.
    pub away: f32,
    /// How much air is in the sound, and how unsteady the player is, times
    /// their own.
    pub air: f32,
    pub unsteady: f32,
    /// How hard the tongue lets the breath go: 0 not at all, 1 the
    /// player's own, 2 as hard as it goes.
    pub tongue: f32,
    /// How much the tongue is rolled, the throat growls, the voice sings
    /// into it (and so many semitones over the note).
    pub flutter: f32,
    pub growl: f32,
    pub sing: f32,
    pub sung_at: f32,
    /// Seconds from a note to one slurred to it.
    pub slide: f32,
    /// How quick the vibrato is, times the player's own.
    pub rock: f32,
}

impl Default for Turns {
    fn default() -> Turns {
        Turns {
            hand: 0.0,
            mute: 0.0,
            cup: 0.0,
            harmon: 0.0,
            away: 0.0,
            air: 1.0,
            unsteady: 1.0,
            tongue: 1.0,
            flutter: 0.0,
            growl: 0.0,
            sing: 0.0,
            sung_at: 7.0,
            slide: 0.03,
            rock: 1.0,
        }
    }
}

impl Turns {
    /// Each held to where it goes; what is no number is the player's own.
    fn held(self) -> Turns {
        let own = Turns::default();
        let held =
            |x: f32, lo: f32, hi: f32, or: f32| if x.is_finite() { x.clamp(lo, hi) } else { or };
        Turns {
            hand: held(self.hand, -1.0, 1.0, own.hand),
            mute: held(self.mute, 0.0, 1.0, own.mute),
            cup: held(self.cup, 0.0, 1.0, own.cup),
            harmon: held(self.harmon, 0.0, 1.0, own.harmon),
            away: held(self.away, 0.0, 1.0, own.away),
            air: held(self.air, 0.0, 6.0, own.air),
            unsteady: held(self.unsteady, 0.0, 4.0, own.unsteady),
            tongue: held(self.tongue, 0.0, 2.0, own.tongue),
            flutter: held(self.flutter, 0.0, 1.0, own.flutter),
            growl: held(self.growl, 0.0, 1.0, own.growl),
            sing: held(self.sing, 0.0, 1.0, own.sing),
            sung_at: held(self.sung_at, -12.0, 24.0, own.sung_at),
            slide: held(self.slide, 0.005, 2.0, own.slide),
            rock: held(self.rock, 0.25, 2.5, own.rock),
        }
    }
}
crate::restore_copy!(Turns);

/// The sum of `a` times `b`, sample for sample, as far as the shorter
/// goes: summed in eight lanes (which a processor does eight at a time)
/// and the lanes then together.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let both = a.len().min(b.len());
    let (a, b) = (a.get(..both).unwrap_or(&[]), b.get(..both).unwrap_or(&[]));
    let ((a8, a_rest), (b8, b_rest)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let rest: f32 = a_rest.iter().zip(b_rest).map(|(x, y)| x * y).sum();
    let mut lanes = [0.0f32; 8];
    for (x, y) in a8.iter().zip(b8) {
        for ((lane, x), y) in lanes.iter_mut().zip(x).zip(y) {
            *lane += x * y;
        }
    }
    lanes.iter().sum::<f32>() + rest
}

/// The last `n` of `x`.
fn tail(x: &[f32], n: usize) -> &[f32] {
    x.get(x.len().saturating_sub(n)..).unwrap_or(&[])
}

/// `a` over `b`, as complex numbers.
fn over(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let size = (b.0 * b.0 + b.1 * b.1).max(1e-30);
    (
        (a.0 * b.0 + a.1 * b.1) / size,
        (a.1 * b.0 - a.0 * b.1) / size,
    )
}

/// What the instrument shares across all its players.
#[derive(Clone, Copy)]
struct Horn {
    expression: tube::Expression,
    turns: Turns,
    rate: f32,
    dt: f32,
    /// The tube's wave impedance (Pa s/m^3).
    z: f32,
    /// The mouthpiece, a sample: the cup's stiffness and the throat's
    /// lightness (see [`Player::blow`]).
    cup: f32,
    throat: f32,
    /// The cup's give (m^3/Pa) and the mass of the throat's air
    /// (kg/m^4).
    give: f32,
    air: f32,
    /// How fast the breath follows the player, a sample: a tongued
    /// start, a stop.
    stop: f32,
    /// How fast vibrato grows once it starts, and the samples before.
    swell: f32,
    wait: u32,
    /// The samples a short note is blown, at the least.
    short: u64,
    /// The samples a tongue shuts off a breath that goes on: longer on a
    /// longer tube, which rings longer.
    shut: u32,
    /// The breath's low-pass, a sample.
    rush: f32,
    /// How fast a listener goes nearer to a muted bell, a sample.
    nearer: f32,
    /// How fast a tongue shuts the breath off, a sample.
    quick: f32,
    /// How much of what it hears the ear trims, a period.
    ear: f32,
    /// The share of the tube a loud wave steepens over ([`Patch::cylinder`]).
    cylinder: f32,
}

/// A length of tube for a note, and the lips for it.
#[derive(Clone, Copy)]
struct Tube {
    /// Samples a wave takes both ways (half of them out to the bell).
    round: f32,
    /// The walls' losses a round trip: a low-pass and a share.
    a: f32,
    loss: f32,
    /// What the lips push against at the note (Pa s/m^3), and how
    /// sharp the tube's resonance there is.
    against: f32,
    sharp: f32,
    /// What the bell lets out of the note, for each pascal of it in the
    /// cup.
    heard: f32,
}

/// One player: lips, a mouthpiece and a tube.
#[derive(Clone)]
struct Player {
    /// The wave on its way out to the bell (as it will reach it, a slot
    /// a sample from now on), and on its way back.
    out: Ring<f32>,
    back: Ring<f32>,
    /// What has reached the bell, as long as the bell's taps.
    bell: Ring<f32>,
    tube: Tube,
    /// The tube's length now, both ways in samples (a slide on its way to
    /// the note's), how much it grows a sample and for how many more.
    round: f32,
    longer: f32,
    sliding: u32,
    /// Which of the tube's resonances the lips are locked to.
    mode: u32,
    /// What no player holds still: the breath's own drift and the lips',
    /// each about nothing.
    drift: [f32; 2],
    /// Where the rolled tongue, the growling throat and the singing voice
    /// are, in turns; and how the area between the lips grows with how far
    /// they are apart (1 as a slit, 2 as a diamond).
    roll: [f32; 3],
    grows: f32,
    /// How far its lips wander.
    wanders: f32,
    /// The unevenness of its breath now.
    rush: f32,
    /// How many times a second this note is rocked, vibrato asked.
    rocks: f32,
    lp: f32,
    /// The note that sounds or is being moved to (Hz), and the lips' own
    /// frequency over it.
    note: f32,
    hz: f32,
    /// The lips: where they are (m, shut under zero), how fast they
    /// move, their frequency now and where it is going (a ratio a
    /// sample, and the samples left).
    x: f32,
    v: f32,
    lip: f32,
    glide: f32,
    glide_left: u32,
    /// The lips as set for the note: the gap's width (m), their
    /// stiffness (the pressure that moves them a metre), how sharp
    /// their resonance is, and how far apart they are held at the
    /// note's full breath (m).
    width: f32,
    stiff: f32,
    q: f32,
    apart: f32,
    /// The ear: how far it has leant the tube and the lips, and how far
    /// the tube was lengthened to begin with; what it hears of the
    /// cup's pressure (the note and what is near it, not its harmonics);
    /// the last sample of that and the samples since it last rose
    /// through nothing.
    lean: f32,
    pulled: f32,
    bend: f32,
    ear: Biquad,
    last: f32,
    since: f32,
    /// The mouthpiece: the pressure in the cup and the flow in the
    /// throat.
    cup: f32,
    flow: f32,
    /// The breath: the pressure in the mouth now, the note's own, and
    /// how fast a tongued start reaches it.
    mouth: f32,
    press: f32,
    tongue: f32,
    /// How much of the breath the tongue lets go at once.
    bite: f32,
    /// And the seconds in which it is blown up to the rest.
    opens: f32,
    breath: Breath,
    vib: Rock,
    /// Samples since the note began, those it lasts, those it has left
    /// and those at its end over which it is let fall; those a short
    /// note is blown, and those a sung note rises over.
    t: u64,
    long: u64,
    hold: u64,
    fall: u64,
    short: u64,
    rise: u64,
    /// Samples the tongue is still shut for.
    shut: u32,
    /// How far from the note the ear still takes what it hears for the
    /// note (a logarithm of pitch): three quarters of the way to the
    /// tube's next resonance at the most, so it never leans another
    /// resonance onto the note.
    window: f32,
    /// The last part of the wave sent to the bell: how many samples
    /// from now it reaches it, and its pressure.
    ahead: f32,
    was: f32,
    /// What a listener gets of this note's pressure at the bell; and how much
    /// nearer the listener is for what is in the bell, now and soon.
    level: f32,
    near: f32,
    near_to: f32,
    noise: White,
    follow: f32,
    age: u64,
}

impl Player {
    fn new(rate: f32, lowest: f32, taps: usize, seed: u32) -> Player {
        let len = ((2.5 * rate / lowest.max(1.0)) as usize + 8).next_power_of_two();
        Player {
            out: Ring::new(len),
            back: Ring::new(len),
            bell: Ring::new(taps.max(1)),
            tube: Tube {
                round: 4.0,
                a: 1.0,
                loss: 0.9,
                against: 1e7,
                sharp: 20.0,
                heard: 0.1,
            },
            round: 4.0,
            longer: 0.0,
            sliding: 0,
            mode: 2,
            drift: [0.0; 2],
            roll: [0.0; 3],
            grows: 1.0,
            wanders: 1.0,
            rush: 0.0,
            rocks: VIBRATO.1,
            lp: 0.0,
            note: 440.0,
            hz: 440.0,
            x: 0.0,
            v: 0.0,
            lip: 400.0,
            glide: 1.0,
            glide_left: 0,
            width: 0.012,
            stiff: 2e7,
            apart: 3e-4,
            q: 5.0,
            lean: 0.0,
            pulled: 0.0,
            bend: 1.0,
            ear: Biquad::bandpass(rate, 440.0, 4.0),
            last: 0.0,
            since: 0.0,
            cup: 0.0,
            flow: 0.0,
            mouth: 0.0,
            press: 0.0,
            tongue: 1.0,
            bite: 1.0,
            opens: 0.06,
            breath: Breath::Long,
            vib: Rock::default(),
            t: 0,
            long: 0,
            hold: 0,
            fall: 0,
            short: 0,
            rise: 0,
            shut: 0,
            window: 0.08,
            ahead: 0.0,
            was: 0.0,
            level: 0.0,
            near: 1.0,
            near_to: 1.0,
            noise: White::new(seed),
            follow: 0.0,
            age: 0,
        }
    }

    /// The pressure the player's breath is going to this sample, and how
    /// fast.
    fn blowing(&self, horn: &Horn) -> (f32, f32) {
        if self.hold == 0 {
            return (0.0, horn.stop);
        }
        // (The tongue is shut: a note tongued on lips still blowing.)
        if self.shut > 0 {
            return (0.0, horn.quick);
        }
        let through = self.t as f32 / self.long.max(1) as f32;
        match self.breath {
            Breath::Staccato if self.t >= self.short => (0.0, horn.stop),
            // (Begun at under half the breath, and at the note by the
            // end of its rise.)
            Breath::Sung => {
                let risen = (self.t as f32 / self.rise.max(1) as f32).min(1.0);
                (self.press * (0.45 + 0.55 * risen), self.tongue)
            }
            // (A soft start, and the note at its loudest two thirds
            // through.)
            Breath::Swell => {
                let grown = (through / 0.67).min(1.0);
                (self.press * (0.25 + 0.75 * grown * grown), self.tongue)
            }
            // (The breath gives out over the fall.)
            _ if self.falling() => (0.5 * self.press, horn.stop * 0.25),
            // (The tongue lets go of so much of the breath at once, and
            // the player blows the note up to the rest.)
            _ => {
                let grown = (-(self.t as f32) * horn.dt / self.opens).exp();
                (self.press * (1.0 - (1.0 - self.bite) * grown), self.tongue)
            }
        }
    }

    /// Whether a note let fall has begun to: its gesture's last part, while
    /// it is held.
    fn falling(&self) -> bool {
        self.fall > 0 && self.hold > 0 && self.t.saturating_add(self.fall) >= self.long
    }

    /// The pressure behind the lips, with what tongue, throat and voice make
    /// of the breath on its way to them.
    fn voiced(&mut self, horn: &Horn) -> f32 {
        let turns = &horn.turns;
        if turns.flutter + turns.growl + turns.sing <= 0.0 {
            return self.mouth;
        }
        let rough = 1.0 + 0.12 * self.drift.first().copied().unwrap_or(0.0);
        let sung = self.note * 2f32.powf(turns.sung_at / 12.0);
        let speeds = [ROLLED, GROWLED * rough.clamp(0.7, 1.4), sung];
        for (phase, hz) in self.roll.iter_mut().zip(speeds) {
            *phase = (*phase + hz * horn.dt).fract();
        }
        let [tongue, throat, voice] = self.roll.map(crate::osc::sin_turns);
        // (The tongue shuts the way for part of each roll; the throat's
        // folds let it through in puffs; a voice is the pressure swinging by
        // three tenths, as measured on a trombone.)
        let rolled = 1.0 - turns.flutter * (0.5 + 0.9 * tongue).clamp(0.0, 0.95);
        let growled = 1.0 - turns.growl * 0.45 * (0.5 + 0.5 * throat).powi(2);
        self.mouth * rolled * growled * (1.0 + 0.3 * turns.sing * voice)
    }

    /// One sample of the lips against the mouthpiece: `back` is the wave
    /// arriving from the tube. The wave sent out into the tube.
    ///
    /// The cup's pressure rises with what the lips let in and falls with
    /// what the throat takes; the throat's flow follows the cup's
    /// pressure over the tube's. Both are stepped backward (so a small
    /// cup on a big tube stays steady), which leaves the cup's pressure
    /// as so much with no flow through the lips plus so much for each
    /// unit of it: the lips' flow is then the root of a quadratic.
    fn blow(&mut self, horn: &Horn, back: f32) -> f32 {
        let (m, k) = (horn.cup, horn.throat);
        let light = 1.0 / (1.0 + k * horn.z);
        let over = 1.0 / (1.0 + m * light * k);
        let still = (self.cup - m * light * self.flow + m * light * k * 2.0 * back) * over;
        let each = m * over;
        // Bernoulli: the flow is the opening times the speed the
        // pressure across it gives the air.
        self.rush += horn.rush * (self.noise.sample() - self.rush);
        let hiss = 1.0 + HISS * horn.turns.air * self.rush;
        // (The opening is not a slit of one width: as the lips part it
        // widens too, the more so high and soft.)
        let apart = self.apart.max(1e-6);
        let parted = (self.x.max(0.0) / apart).min(20.0);
        let open = match parted > 0.0 {
            true => self.width * apart * parted.powf(self.grows) * (2.0 / RHO).sqrt() * hiss,
            false => 0.0,
        };
        let across = self.voiced(horn) - still;
        let (a2, drop) = (open * open, across.abs());
        let through = 0.5 * ((a2 * a2 * each * each + 4.0 * a2 * drop).sqrt() - a2 * each);
        let through = through * across.signum();
        self.cup = still + each * through;
        self.flow = light * (self.flow + k * (self.cup - 2.0 * back));
        // The lips: the player holds them so far apart for the breath
        // (against the breath itself, which would blow them wide), and
        // the pressure in the cup swings them about that on their
        // spring: pushed shut as it rises. (Shut, they press into each
        // other on the same spring.)
        let w = TAU * self.lip;
        let held = self.apart * (self.mouth / self.press.max(1.0)).max(0.0).sqrt();
        let push = -self.cup / self.stiff;
        self.v += horn.dt * (w * w * (push - self.x + held) - w / self.q * self.v);
        self.x += horn.dt * self.v;
        if !(self.x.is_finite() && self.v.is_finite() && self.cup.is_finite()) {
            (self.x, self.v, self.cup, self.flow) = (0.0, 0.0, 0.0, 0.0);
        }
        back + horn.z * self.flow
    }

    /// The ear: each time what it hears of the cup's pressure rises
    /// through nothing, a period has gone by; the tube is trimmed (the
    /// slide, the lips' hold on the note) by a share of how far that is
    /// from the note's.
    fn listen(&mut self, horn: &Horn) {
        let now = self.ear.run(self.cup);
        self.since += 1.0;
        if self.last <= 0.0 && now > 0.0 {
            let part = now / (now - self.last).max(1e-9);
            let period = self.since - part;
            self.since = part;
            // (Against the note as the vibrato has it now.)
            let off = (period * self.note * self.bend * horn.dt).ln();
            let steady = self.glide_left == 0 && !self.falling() && self.hold > 0;
            if steady && off.abs() < self.window && self.follow > 20.0 {
                self.lean = (self.lean + horn.ear * off).clamp(-LEAN, LEAN);
            }
        }
        self.last = now;
    }

    /// One sample: the wave reaching the bell, as near as this note is
    /// heard from.
    fn run(&mut self, horn: &Horn, bell: &Bell) -> f32 {
        if self.fall > 0 && self.hold > 0 && self.t.saturating_add(self.fall) == self.long {
            // The lips slacken an octave over the fall.
            let over = u32::try_from(self.fall).unwrap_or(u32::MAX);
            self.glide = 0.5f32.powf(1.0 / over as f32);
            self.glide_left = over;
        }
        if self.glide_left > 0 {
            self.hz *= self.glide;
            self.glide_left -= 1;
        }
        if self.breath != Breath::Sung {
            self.vib.depth_to = asked(horn.expression.vibrato);
        }
        // (As quick as is asked now, each note a little its own.)
        let speed = self.rocks * horn.turns.rock * horn.dt;
        (self.vib.rate, self.vib.rate_to) = (speed, speed);
        let x = SEMITONE * self.vib.step(horn.swell) * horn.expression.vibrato
            + (horn.expression.ratio - 1.0);
        self.bend = 1.0 + x;
        // The ear leans the tube and the lips together; the tube starts
        // as much longer as the lips will pull the note over it.
        if self.sliding > 0 {
            self.sliding -= 1;
            self.round += self.longer;
        } else {
            self.round = self.tube.round;
        }
        // (They move a few times a second: worked out every so many samples.)
        if self.t.is_multiple_of(SLOW) {
            for (drift, (_, hz)) in self.drift.iter_mut().zip(DRIFT) {
                // (Of the size of one at any rate.)
                let slow = TAU * hz * horn.dt * SLOW as f32;
                *drift += (6.0 * slow).sqrt() * self.noise.sample() - slow * *drift;
            }
        }
        let [wavers, slips] = self.drift.map(|d| d * horn.turns.unsteady);
        let far = 0.5 * self.round;
        let reach = far - (x + self.lean + horn.expression.set - self.pulled) * self.round;
        let slip = DRIFT[1].0 * self.wanders * slips;
        self.lip = (self.hz * self.bend * (1.0 + self.lean + horn.expression.set + slip))
            .clamp(5.0, 0.2 * horn.rate);
        self.shut = self.shut.saturating_sub(1);
        let (to, speed) = self.blowing(horn);
        let to = to * (1.0 + DRIFT[0].0 * wavers).max(0.0);
        self.mouth += (to * horn.expression.breath - self.mouth) * speed;
        // The wave coming back to the mouthpiece (a third-order Lagrange
        // read), less what the walls took.
        let came = self.back.read((reach - 1.0).max(1.0));
        self.lp += self.tube.a * (came - self.lp);
        if !self.lp.is_finite() {
            self.lp = 0.0;
        }
        let sent = self.blow(horn, self.tube.loss * self.lp);
        self.listen(horn);
        let sent = if sent.is_finite() { sent } else { 0.0 };
        // (The slot read now is the out line's oldest; `k` slots on is the
        // one that will be oldest `k` samples from now.)
        let oldest = self.out.len() - 1;
        // Out to the bell. What is sent now reaches it a tube's length
        // from now, and sooner by a share of the way for each pascal it
        // stands over the air at rest: so a rise, whose later part is
        // the faster, steepens on the way, and a fall is drawn out. No
        // part of the wave reaches the bell before the part sent ahead
        // of it: where it would have, the two arrive together, and that
        // is a shock, as steep as a wave gets. The line holds the wave
        // as it will reach the bell, a slot a sample, filled from the
        // last part's arrival to this one's.
        let sooner = (horn.cylinder * STEEPEN * sent * far).clamp(-0.45 * far, 0.45 * far);
        // (A shock is half a sample thick at the least: what is sent a
        // sample later arrives no less than half a sample later.)
        let due = (far - sooner).max(1.0).max(self.ahead - 0.5);
        self.ahead -= 1.0;
        if due > self.ahead {
            let (from, across) = (self.ahead, due - self.ahead);
            let first = (from.floor() + 1.0).max(0.0) as usize;
            for k in first..=due as usize {
                let part = (k as f32 - from) / across;
                if let Some(ago) = oldest.checked_sub(k) {
                    self.out.put(ago, self.was + (sent - self.was) * part);
                }
            }
            self.ahead = due;
        }
        self.was = sent;
        let arrived = self.out.back(oldest);
        // (It stays in its slot, as it was: the line moves on past it.)
        self.out.push(arrived);
        // The bell: what it sends back of all that has reached it.
        self.bell.push(arrived);
        let returned = bell.of(self.bell.window(self.bell.len()), 0);
        self.back
            .push(if returned.is_finite() { returned } else { 0.0 });
        if self.hold > 0 {
            self.hold -= 1;
        }
        self.t += 1;
        self.follow = self.cup.abs().max(self.follow * 0.9995);
        self.near += (self.near_to - self.near) * horn.nearer;
        self.level * self.near * arrived
    }

    /// Whether anything of it is left to hear.
    fn sounds(&self) -> bool {
        self.hold > 0 || self.follow > 0.5 || self.mouth > 1.0
    }
}

/// A brass instrument: players, each with lips on a tube of their own
/// and its bell. Mono; nothing allocates after [`Brass::new`].
#[derive(Clone)]
pub struct Brass {
    patch: Patch,
    horn: Horn,
    players: Vec<Player>,
    bell: Bell,
    /// The bell turned away: a low-pass, and its state.
    aside: f32,
    /// The beam: what is under it, and the pole of that low-pass.
    beam: f32,
    beam_pole: f32,
    /// How much more of what is over it stands in the beam, and the pole that
    /// takes the top off a bell that points elsewhere, as it points now.
    beams: f32,
    aside_pole: f32,
    /// What has reached the players' bells, each as near as it is heard
    /// from (as a player's own), and the samples since any of them sounded.
    reached: Ring<f32>,
    quiet: usize,
    /// What the bell lets out of the middle note of the range, for each
    /// pascal of it in the cup: what every note's is evened to.
    middle: f32,
    clock: u64,
    /// The lowest and the highest pitch it plays, in Hz.
    reach: (f32, f32),
    jitter: White,
}

impl Brass {
    /// The note just played, as it is `age` samples in: the lips blowing at
    /// their pressure, its vibrato grown.
    fn enter(&mut self, age: u64) {
        let (horn, bell) = (self.horn, &self.bell);
        if let Some(p) = self.players.iter_mut().max_by_key(|p| p.age) {
            p.t = age;
            p.mouth = p.press * self.horn.expression.breath;
            p.vib.grown(age);
            // (The lips take a few periods to lock to the tube: this note
            // alone is run that long, unheard, never more than a tenth of
            // a second.)
            let ahead = age.min((0.1 * horn.rate) as u64);
            for _ in 0..ahead {
                p.run(&horn, bell);
            }
        }
    }

    pub fn new(rate: f32, patch: Patch, seed: u32) -> Brass {
        let rate = tube::rate(rate);
        let (low, top) = patch.range();
        // (A fall and a rip go an octave under the note: the tube's
        // lines hold that.)
        let lowest = crate::hz(low) * 0.5;
        let bell = Bell::new(rate, &patch, crate::hz(top) * 2.5);
        let taps = bell.now.first().map_or(1, Vec::len);
        let players = (0..PLAYERS as u32)
            .map(|i| Player::new(rate, lowest, taps, seed ^ (i * 7919 + 13)))
            .collect();
        let dt = 1.0 / rate;
        let (radius, air) = patch.throat;
        let throat = PI * radius * radius;
        // A bigger instrument's short note is a longer one.
        let size = crate::hz(patch.pedal) / crate::hz(Patch::TRUMPET.pedal);
        let mut brass = Brass {
            patch,
            horn: Horn {
                expression: tube::Expression::new(1.0, 0.0, 1.0, 1.0),
                turns: Turns::default(),
                rate,
                dt,
                z: RHO * C / (PI * patch.bore * patch.bore),
                cup: dt * RHO * C * C / patch.cup,
                throat: dt * throat / (RHO * air),
                give: patch.cup / (RHO * C * C),
                air: RHO * air / throat,
                stop: coef(rate, 0.012),
                swell: coef(rate, 0.2),
                wait: (0.25 * rate) as u32,
                short: (0.09 * size.powf(-0.3) * rate) as u64,
                shut: (0.012 * size.powf(-0.4) * rate) as u32,
                rush: tube::pole(rate, RUSH),
                nearer: coef(rate, 0.02),
                quick: coef(rate, 0.002),
                ear: 0.15,
                cylinder: match patch.cylinder.is_finite() {
                    true => patch.cylinder.clamp(0.0, 1.0),
                    false => 1.0,
                },
            },
            players,
            reached: Ring::new(taps.max(1)),
            quiet: 0,
            bell,
            aside: 0.0,
            beam: 0.0,
            beams: 0.0,
            aside_pole: 1.0,
            beam_pole: tube::pole(rate, BEAM * C / (1.2266 * TAU * patch.bell)),
            middle: 1.0,
            clock: 0,
            reach: (crate::hz(low - 0.5), crate::hz(top + 0.5)),
            jitter: White::new(seed ^ 0x5bd1_e995),
        };
        let middle = crate::hz((0.5 * (low + top)).round());
        brass.middle = brass.tube(middle, patch.resonance(middle)).heard;
        brass.point();
        brass
    }

    pub fn patch(&self) -> &Patch {
        &self.patch
    }

    /// What the bell sends back now for a click, a sample a tap, the last
    /// first; and what it lets out.
    pub fn bell(&self) -> [&[f32]; 2] {
        self.bell.now.each_ref().map(Vec::as_slice)
    }

    /// The tube for a note of `hz` on resonance `mode`: as long as puts
    /// that resonance on the note, with what the bell, the mouthpiece and
    /// the walls each hold a wave back by.
    fn tube(&self, hz: f32, mode: u32) -> Tube {
        self.tube_at(hz, mode, &self.bell.sines)
    }

    /// The same with the bell as `sines` have it.
    fn tube_at(&self, hz: f32, mode: u32, sines: &Sines) -> Tube {
        let rate = self.horn.rate;
        let w = TAU * hz / rate;
        // The walls: a round trip of this tube loses so much at the
        // note and so much at its fourth harmonic.
        let long = C * (mode as f32 - 0.5) / hz;
        let kept = tube::walls(hz, self.patch.bore, long).clamp(0.3, 0.999);
        let ratio = ((1.0 - kept * kept) / (16.0 * kept * kept - 1.0))
            .max(1e-6)
            .sqrt();
        let corner = (hz / ratio).min(0.45 * rate);
        let a = 1.0 - (-TAU * corner / rate).exp();
        let b = 1.0 - a;
        let gain_at = a / (1.0 + b * b - 2.0 * b * w.cos()).max(1e-9).sqrt();
        let loss = (kept / gain_at.max(1e-3)).min(0.999);
        let walls = (b * w.sin()).atan2(1.0 - b * w.cos());
        // The bell (from its table) and the mouthpiece (a cup and a
        // throat closed by the lips: none for a long wave, half a turn
        // where they ring together, a turn far over it).
        let at = hz / STEP;
        let under = at as usize;
        let of = |sines: &Sines, k: usize| sines.get(k).copied().unwrap_or((0.0, PI, 1.0));
        let table = |k: usize| of(sines, k);
        let lag = |sines: &Sines| {
            let (l0, l1) = (of(sines, under).1, of(sines, under + 1).1);
            l0 + (l1 - l0) * (at - under as f32)
        };
        // (The tube is as long as the note asks of the bell as the player
        // has it; what a mute or a hand adds is trimmed to the resonance
        // nearest that, never a whole one up or down.)
        let (own, now) = (lag(&self.bell.own), lag(sines));
        let bell = now - TAU * ((now - own) / TAU).round();
        let (z, give, air) = (self.horn.z, self.horn.give, self.horn.air);
        // (As [`Player::blow`] steps them, with the lips shut: the wave
        // sent out into the tube over the wave that came.)
        let (m, k) = (self.horn.cup, self.horn.throat);
        let light = 1.0 / (1.0 + k * z);
        let step = 1.0 / (1.0 + m * light * k);
        let ago = (w.cos(), -w.sin());
        let throat = over((light * k, 0.0), (1.0 - light * ago.0, -light * ago.1));
        let turned = (
            ago.0 * throat.0 - ago.1 * throat.1,
            ago.0 * throat.1 + ago.1 * throat.0,
        );
        let cup = over(
            (
                2.0 * step * m * light * (turned.0 + k),
                2.0 * step * m * light * turned.1,
            ),
            (
                1.0 - step * ago.0 + step * m * light * turned.0,
                -step * ago.1 + step * m * light * turned.1,
            ),
        );
        let flow = (
            throat.0 * (cup.0 - 2.0) - throat.1 * cup.1,
            throat.0 * cup.1 + throat.1 * (cup.0 - 2.0),
        );
        let sends = (1.0 + z * flow.0, z * flow.1);
        let mouthpiece = (-sends.1.atan2(sends.0)).rem_euclid(TAU);
        let mut turns = mode as f32 - (bell + mouthpiece + walls) / TAU;
        // (A tube no shorter than a few samples: the next resonance.)
        while turns * rate / hz < 6.0 {
            turns += 1.0;
        }
        let round = turns * rate / hz;
        // What the lips push against at a frequency on this tube (the
        // tube seen through the throat, beside the cup), and what the
        // bell lets out of it for each pascal of it in the cup: the wave
        // sent down the tube, less the walls' share on the way, as the
        // bell lets it out, over the cup's pressure for that wave (the
        // tube's own, and the throat's air to move).
        let seen = |hz: f32| {
            let w = TAU * hz / rate;
            let omega = TAU * hz;
            let at = hz / STEP;
            let under = at as usize;
            let ((m0, l0, o0), (m1, l1, o1)) = (table(under), table(under + 1));
            let part = at - under as f32;
            let (bell, sent) = (l0 + (l1 - l0) * part, m0 + (m1 - m0) * part);
            let out = o0 + (o1 - o0) * part;
            let walls = a / (1.0 + b * b - 2.0 * b * w.cos()).max(1e-9).sqrt() * loss;
            let late = (b * w.sin()).atan2(1.0 - b * w.cos());
            let back = (walls * sent).min(0.98);
            let turn = -(bell + late + w * round);
            let (re, im) = (back * turn.cos(), back * turn.sin());
            let tube = over((z * (1.0 + re), z * im), (1.0 - re, -im));
            let past = over((1.0, 0.0), (tube.0, tube.1 + omega * air));
            let against = 1.0 / past.0.hypot(past.1 + omega * give).max(1e-12);
            let heavy = omega * air / z;
            let cupped = (1.0 + re + heavy * im).hypot(im + heavy * (1.0 - re));
            (against, walls.sqrt() * out / cupped.max(1e-3), back)
        };
        let (against, first, back) = seen(hz);
        // (Its second harmonic too, which on some notes is most of what
        // is heard: lips that shut each period let through about half
        // as much of it as of the note, and the tube answers it as it
        // does. How much of it there is depends on how the note is
        // played: the note is evened half way between none and that.)
        let (twice, second, _) = seen(2.0 * hz);
        let both = first.hypot(0.5 * twice / against * second);
        let heard = (first * both).sqrt();
        Tube {
            heard,
            round,
            a,
            loss,
            against,
            sharp: PI * turns * back.sqrt() / (1.0 - back),
        }
    }

    /// A note at `hz` (none out of its range), `vel`
    /// 0..1, lasting `hold` samples, played with `breath`. A slur is
    /// taken by the player sounding last; else the player already on
    /// that note plays it again, else one who is free, else whoever
    /// stopped first. A tongued note on lips still blowing (the same
    /// note again, or a ninth note) begins with the tongue shut.
    pub fn play(&mut self, breath: Breath, hz: f32, vel: f32, hold: u64) {
        self.play_from(breath, hz, vel, (hold, 0, 0));
    }

    /// `play` with the gate and the gesture apart: `(hold, span, age)`:
    /// held `hold` samples (or until `let_go`), its gesture (the rise of a
    /// swell, a fall's moment, a sung note's growth) written `span` long
    /// (0: the hold), and entered `age` samples in (a seek: the breath
    /// already blowing, the vibrato grown).
    pub fn play_from(
        &mut self,
        breath: Breath,
        hz: f32,
        vel: f32,
        (hold, span, age): (u64, u64, u64),
    ) {
        let gesture = if span > 0 { span } else { hold };
        // (No tube of it is long or short enough for a note out of its
        // range: nothing is played, rather than another pitch.)
        if !(hz.is_finite() && hz >= self.reach.0 && hz <= self.reach.1) {
            return;
        }
        self.clock += 1;
        let vel = crate::unit(vel);
        let (patch, horn, clock) = (self.patch, self.horn, self.clock);
        let rate = horn.rate;
        // (What the bell does with the note as the hand and the mutes are.)
        self.bell.settle();
        let (j1, j2) = (self.jitter.sample(), self.jitter.sample());
        // (A slur is taken from a note still held, or let go no longer
        // ago than a breath is still in the tube.)
        let near = (0.08 * rate) as u64;
        let last = self.players.iter().max_by_key(|p| p.age);
        let slurred = breath == Breath::Slur
            && last.is_some_and(|p| p.age > 0 && (p.hold > 0 || p.t < p.long.saturating_add(near)));
        // A slide goes on the resonance it is on as far as it is long.
        let mode = match last {
            Some(p) if slurred && horn.turns.slide > 0.06 && patch.slides(p.mode, hz) => p.mode,
            _ => patch.resonance(hz),
        };
        let tube = self.tube(hz, mode);
        // (How much of it is let out as the player has the bell who asks for
        // nothing: notes are evened by that, or a mute would be made up for.)
        let lets_out = self.tube_at(hz, mode, &self.bell.own).heard;
        // (By its lowest harmonics and by all of them, whichever is the less:
        // a mute that rings with a note takes little of it.)
        let comes = self.bell.nearer(hz).min(nearer(lets_out, tube.heard));
        let player = if slurred {
            self.players.iter_mut().max_by_key(|p| p.age)
        } else {
            self.players
                .iter_mut()
                .min_by_key(|p| (!crate::same_note(p.note, hz), p.hold > 0, p.age))
        };
        let Some(p) = player else {
            return;
        };
        let (soft, hard) = patch.breath;
        let (width, (gentle, free), leak) = patch.lips;
        let swing = gentle + (free - gentle) * vel.powf(patch.late);
        let (set, q) = lips(mode, patch.over, patch.exact);
        let high = (hz / crate::hz(patch.pedal + 24.0)).sqrt();
        p.note = hz;
        p.tube = tube;
        p.wanders = patch.wanders;
        // Measured on a trombone's players: the area goes as the height to
        // the power of one (low and loud) to over two (high and soft).
        let over = (12.0 * (hz / crate::hz(patch.pedal)).log2() / 31.0).clamp(0.0, 1.3);
        p.grows = (0.95 + 0.85 * over + 0.8 * (1.0 - vel).powi(2)).clamp(1.0, 2.4);
        p.ear.set(&[hz, 4.0, 0.0]);
        p.press = (soft + (hard - soft) * vel.powf(1.5)) * high;
        // The lips for the note and the breath. What their swing gives
        // back for what the cup's pressure does to them, in step with
        // it, is so much for lips of a stiffness of one: they are held
        // as stiff as makes that `swing` times what the tube takes, and
        // as far apart as leaks `leak` times it.
        let under = 1.0 - set * set;
        let size = under * under + set * set / (q * q);
        let given = p.grows * set * set * under / size;
        // (And out of step with it, which pulls the note over the
        // tube's resonance: the tube starts that much longer.)
        p.pulled = (swing * (set / q) / under / (2.0 * tube.sharp)).min(0.15);
        let speed = (2.0 * p.press / RHO).sqrt();
        (p.width, p.q) = (width, q);
        p.stiff = tube.against * width * speed * given / swing;
        p.apart = leak * RHO * speed / (tube.against * width);
        // What a listener gets: a soft note is brought nearer (half of
        // what the breath says in dB), so that it is heard, and every
        // note is as near as lets as much of it out as of any other (a
        // bell lets little of a low note out: the player blows a line
        // even, and the microphone is where it sounds even).
        let nearer = (3000.0 / p.press).powf(0.5);
        p.near_to = comes;
        let (low, top) = patch.range();
        let over = (hz / crate::hz(0.5 * (low + top))).log2().max(0.0);
        let eased = 10f32.powf(-patch.eases * over / 20.0);
        p.level = patch.gain * nearer * (self.middle / lets_out.max(1e-6)).clamp(0.25, 8.0) * eased;
        // The tongue lets the breath go all but at once, a soft note's
        // more gently.
        let start = match breath {
            Breath::Sung => 0.012,
            _ => 0.005 - 0.003 * vel,
        };
        // (With no tongue a fifth of it at once, with the hardest all.)
        let (own, tongue) = (patch.opens.0, horn.turns.tongue);
        p.bite = match tongue <= 1.0 {
            true => 0.2 + (own - 0.2) * tongue,
            false => own + (1.0 - own) * (tongue - 1.0),
        };
        p.opens = patch.opens.1.max(0.001);
        p.tongue = coef(rate, start);
        // A short note is blown until it has spoken: eight periods of a
        // low note, where that is longer.
        p.short = horn.short.max((8.0 * rate / hz) as u64);
        p.rise = (gesture / 3).clamp(1, (0.4 * rate) as u64);
        // (Three quarters of the way to the tube's next resonance up,
        // the nearer one: a neighbour is never taken for the note.)
        p.window = (0.75 * ((mode as f32 + 1.0) / mode as f32).ln()).min(0.08);
        p.breath = breath;
        p.t = 0;
        p.long = gesture.max(1);
        p.hold = hold.max(1);
        p.age = clock;
        // A note is let fall over its last third, a third of a second
        // at the most.
        p.fall = match breath {
            Breath::Fall => (gesture / 3).min((rate / 3.0) as u64),
            _ => 0,
        };
        p.vib.depth_to = if breath == Breath::Sung {
            VIBRATO.0
        } else {
            0.0
        };
        p.rocks = VIBRATO.1 * (1.0 + 0.05 * j1);
        p.vib.wait = horn.wait;
        let set = hz * set;
        if slurred {
            // The lips move to the new note as the valves do.
            let over = ((horn.turns.slide * rate) as u32).max(1);
            p.glide = (set / p.hz).powf(1.0 / over as f32);
            p.glide_left = over;
            // The slide moves with them on one resonance; to another the
            // valves go at once, and the breath carries on as it is.
            let moves = if mode == p.mode {
                over
            } else {
                (0.005 * rate) as u32 + 1
            };
            p.longer = (tube.round - p.round) / moves as f32;
            (p.sliding, p.mode, p.bite) = (moves, mode, 1.0);
            return;
        }
        p.vib.depth = 0.0;
        p.lean = 0.0;
        p.near = p.near_to;
        (p.sliding, p.mode, p.round) = (0, mode, tube.round);
        // (The tongue's stroke sets the lips going, as hard as it is.)
        // (A rip is let slip in, not struck.)
        let struck = if breath == Breath::Rip {
            0.0
        } else {
            patch.struck
        };
        p.v += struck * horn.turns.tongue * p.apart * TAU * set;
        // A note tongued on lips that are still blowing: the tongue
        // shuts the breath off first, for a hundredth of a second or two.
        if p.mouth > 1.0 {
            p.shut = horn.shut;
        }
        match breath {
            Breath::Rip => {
                let over = ((0.14 * rate) as u32)
                    .min(u32::try_from(hold).unwrap_or(u32::MAX))
                    .max(1);
                p.hz = set * 0.5;
                p.glide = 2f32.powf(1.0 / over as f32);
                p.glide_left = over;
            }
            _ => {
                p.hz = set * (1.0 + 0.003 * j2);
                p.glide_left = 0;
            }
        }
        if age > 0 {
            self.enter(age);
        }
    }

    /// The pressure in the mouthpiece of the tube for a note of `hz`
    /// with the lips shut, after a puff into the cup: what the tube
    /// rings at.
    #[cfg(test)]
    pub(crate) fn puff(&mut self, hz: f32, samples: usize) -> Vec<f32> {
        let tube = self.tube(hz, self.patch.resonance(hz));
        let (horn, bell) = (self.horn, &self.bell);
        let Some(p) = self.players.first_mut() else {
            return Vec::new();
        };
        (p.tube, p.round, p.note, p.width, p.cup) = (tube, tube.round, hz, 0.0, 1000.0);
        // (Nobody holds it, so no ear trims what rings.)
        p.hold = 0;
        (0..samples)
            .map(|_| {
                p.run(&horn, bell);
                p.cup
            })
            .collect()
    }

    /// The wave reaching the bell of whoever started playing last, as
    /// it reached it this sample (Pa).
    #[cfg(test)]
    pub(crate) fn reaching(&self) -> f32 {
        let last = self.players.iter().max_by_key(|p| p.age);
        last.map(|p| p.bell.back(0)).unwrap_or(0.0)
    }

    /// The pressure in the mouth of whoever started playing last (Pa).
    pub fn breath(&self) -> f32 {
        let last = self.players.iter().max_by_key(|p| p.age);
        last.map_or(0.0, |p| p.mouth)
    }

    /// Every note it plays, as its player plays it from this sample: blown
    /// `breath` times as hard as its breath asked (a quarter to twice), the
    /// lips or the jet set `embouchure` of a semitone off the note (-1 flat
    /// .. 1 sharp), its vibrato `vibrato` times as deep (none to four
    /// times), its pitch `ratio` times its note's (a lipped bend: two
    /// semitones each way at most).
    pub fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        self.horn.expression = tube::Expression::new(breath, embouchure, vibrato, ratio);
    }

    /// The players follow the bell as the hand and the mutes move in it: each
    /// keeps the tube as long as its note asks of the bell as it is now, and
    /// the lips as stiff against it as they were.
    fn follow(&mut self) {
        self.bell.settle();
        for k in 0..self.players.len() {
            let Some((note, mode)) = (self.players.get(k))
                .filter(|p| p.sounds())
                .map(|p| (p.note, p.mode))
            else {
                continue;
            };
            let tube = self.tube(note, mode);
            let lets_out = self.tube_at(note, mode, &self.bell.own).heard;
            let comes = self.bell.nearer(note).min(nearer(lets_out, tube.heard));
            if let Some(p) = self.players.get_mut(k) {
                p.near_to = comes;
                let harder = tube.against / p.tube.against.max(1.0);
                p.stiff *= harder;
                p.apart /= harder.max(1e-3);
                p.pulled = (p.pulled * p.tube.sharp / tube.sharp.max(1e-3)).min(0.15);
                p.tube = tube;
                p.sliding = p.sliding.max(MOVE);
                p.longer = (tube.round - p.round) / p.sliding as f32;
            }
        }
    }

    /// What the player does besides the notes, from this sample.
    pub fn turn(&mut self, turns: Turns) {
        self.horn.turns = turns.held();
        self.point();
    }

    /// Its bell where it points now: past who listens as far as its player
    /// has it, and from there on as far as is asked.
    fn point(&mut self) {
        let own = self.patch.turned;
        let away = own + (1.0 - own) * self.horn.turns.away;
        self.beams = (BEAM - 1.0) * (1.0 - away);
        self.aside_pole = match away > 0.0 {
            true => tube::pole(self.horn.rate, 0.4 * C / (self.patch.bell * away)),
            false => 1.0,
        };
    }

    /// Every note it holds let go now: each ends as a breath ends.
    pub fn let_go(&mut self) {
        for p in self.players.iter_mut().filter(|p| p.hold > 0) {
            p.hold = 1;
        }
    }

    pub fn choke(&mut self) {
        for p in &mut self.players {
            p.hold = 0;
        }
    }

    /// How loud the players are now.
    pub fn level(&self) -> f32 {
        self.players.iter().map(|p| p.follow * p.level).sum()
    }

    /// One sample: what the bells let out of all that has reached
    /// them (the bells are alike: one sum of the players' waves goes
    /// through one of them).
    pub fn run(&mut self) -> f32 {
        let horn = self.horn;
        let (own, turns) = (self.patch.hand, &horn.turns);
        let more = if turns.hand > 0.0 { 1.0 - own } else { own };
        let hand = own + turns.hand * more;
        let to = [hand, turns.mute, turns.cup, turns.harmon];
        if self.bell.step(to, horn.rate) {
            self.follow();
        }
        let bell = &self.bell;
        let mut reached = 0.0;
        let mut sounding = false;
        for p in self.players.iter_mut().filter(|p| p.sounds()) {
            reached += p.run(&horn, bell);
            sounding = true;
        }
        let half = self.reached.len();
        // (Nobody has sounded for as long as a bell holds a wave:
        // nothing is left in it.)
        if sounding {
            self.quiet = 0;
        } else if self.quiet > half {
            return 0.0;
        } else {
            self.quiet += 1;
        }
        self.reached
            .push(if reached.is_finite() { reached } else { 0.0 });
        let heard = self.bell.of(self.reached.window(half), 1);
        // Turned away, a bell keeps its top to itself: what is shorter than
        // it is wide goes where it points.
        // In its beam: more of what is over the corner where its end begins to
        // let waves go, none of that more from behind.
        self.beam += (heard - self.beam) * self.beam_pole;
        let heard = heard + self.beams * (heard - self.beam);
        // Pointed elsewhere, a bell keeps its top to itself: what is shorter
        // than it is wide goes where it points.
        self.aside += (heard - self.aside) * self.aside_pole;
        self.aside
    }
}
crate::restore_fields!(Brass {
    patch,
    horn,
    players,
    bell,
    aside,
    beam,
    beam_pole,
    beams,
    aside_pole,
    reached,
    quiet,
    middle,
    clock,
    reach,
    jitter
});
crate::restore_fields!(Player {
    out,
    back,
    bell,
    tube,
    round,
    longer,
    sliding,
    mode,
    drift,
    roll,
    grows,
    wanders,
    rush,
    rocks,
    lp,
    note,
    hz,
    x,
    v,
    lip,
    glide,
    glide_left,
    width,
    stiff,
    q,
    apart,
    lean,
    pulled,
    bend,
    ear,
    last,
    since,
    cup,
    flow,
    mouth,
    press,
    tongue,
    bite,
    opens,
    breath,
    vib,
    t,
    long,
    hold,
    fall,
    short,
    rise,
    shut,
    window,
    ahead,
    was,
    level,
    near,
    near_to,
    noise,
    follow,
    age
});
crate::restore_copy!(Patch);
crate::restore_copy!(Horn);
crate::restore_copy!(Tube);
crate::restore_copy!(Breath);
