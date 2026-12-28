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
//! lets what is over its cutoff out: the wave goes through its shape, cut
//! into thin slices, with an open end after the last ([`crate::flare`]).
//! The tube and the lips on it are [`crate::tube`]'s. Nothing writes the buzz in: it is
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
//! follows with tube and lips, and a listener goes nearer by most of what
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

use crate::blown::{self, Blower, Lungs, VIBRATO};
use crate::flare::{ASKED, Flare, Within, disc, radius};
use crate::held;
use crate::noise::White;
use crate::smooth::coef;
use crate::tube::{self, Blown, Breath, C, Cup, Cut, End, Mouth, Reed, Tube, over, times};

use std::f32::consts::{PI, TAU};
use std::ops::{Deref, DerefMut};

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
/// The least breath (Pa) in a mouth that is still blowing.
const BLOWING: f32 = 1.0;
/// How far the lips drift, as a share of their frequency.
const SLIPS: f32 = 0.004;
/// How many times stronger a short wave is before the bell than all round: it
/// leaves the flare where that opens past 45 degrees, and so goes into a cone
/// that wide, a share of `(1 - cos 45) / 2` of all directions.
const BEAM: f32 = 2.613;
/// How many times a second a rolled tongue breaks the breath, and a
/// growling throat (which is rougher the less even it is).
const ROLLED: f32 = 26.0;
const GROWLED: f32 = 68.0;
/// The step, in Hz, of the table of the bell's lag as its player has it.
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
/// between two resonances. (Four tenths of the way from the resonance under the
/// note's to its own, and as sharp as 11 on the tube's first.)
fn lips(mode: u32) -> (f32, f32) {
    let mode = mode.max(2) as f32;
    (1.0 - 0.6 / mode, 11.0 * mode.sqrt())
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
    /// The lips, as the player sets them for each note: how freely they swing for the softest and
    /// the hardest note (how many times over what the tube takes from
    /// them their swing gives back: they are held just so stiff for the
    /// note and the breath, and a hard note's swing shuts them for more
    /// of each period); and how far apart they are held (what leaks
    /// through them at rest, in the same measure: wider for more
    /// breath).
    pub lips: ((f32, f32), f32),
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
        lips: ((7.0, 9.6), 1.31),
        late: 1.0,
        opens: (0.65, 0.06),
        struck: 2.77,
        wanders: 2.5,
        breath: (750.0, 14400.0),
        cylinder: 1.0,
        hand_in: false,
        hand: 0.0,
        turned: 0.2,
        eases: 0.0,
        gain: 7.2e-4,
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
        lips: ((6.5, 25.6), 1.4),
        late: 3.75,
        // (A recorded trombone's top opens in a tenth of a second and more.)
        opens: (0.5, 0.12),
        struck: 4.3,
        wanders: 1.0,
        breath: (1480.0, 11350.0),
        cylinder: 0.184,
        hand_in: false,
        hand: 0.0,
        turned: 0.65,
        eases: 0.0,
        gain: 1.72e-3,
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
        lips: ((7.0, 12.0), 1.92),
        late: 1.97,
        opens: (0.65, 0.06),
        struck: 1.5,
        wanders: 1.0,
        breath: (980.0, 7400.0),
        cylinder: 0.12,
        hand_in: true,
        // (A gap 23 mm in radius: with it a horn's resonances go on over 750
        // Hz, as Dell and others 2010 measured them.)
        hand: 0.25,
        turned: 0.35,
        eases: 2.5,
        gain: 2.34e-3,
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
        lips: ((11.7, 22.8), 1.69),
        late: 4.96,
        opens: (0.65, 0.06),
        struck: 1.93,
        wanders: 0.35,
        breath: (1890.0, 13000.0),
        cylinder: 0.14,
        hand_in: false,
        hand: 0.0,
        turned: 0.8,
        eases: 0.0,
        gain: 4.82e-3,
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

/// How far off the bell's wall a straight mute's corks hold it, and how wide
/// its hollow body is, as shares of the bell's radius: the two together put
/// the one resonance it adds to a trombone where it was measured, at 66 Hz
/// (Velut and others 2017), under every note that is played.
const GAP: f32 = 0.03;
const BODY: f32 = 0.52;
/// How much of what an open bell lets out comes through the walls of a
/// straight or a cup mute, and of a harmon. (With none, a pitch the hollow body
/// swallows would lose all its odd harmonics, and be heard an octave up; and a
/// harmon's is what makes it thin: it takes the bottom of what the stem lets out,
/// coming half a turn from it.)
const WALLS: (f32, f32) = (0.15, 0.12);
/// How far in a hand touches, and what it takes of a wave a slice of it all but
/// shut; a plunger's rubber; and what a mute takes on its way in. (With none, the
/// room behind it rings among the notes, and the lips leave a note for the other
/// side of that.)
const FLESH: (f32, f32) = (0.72, 0.03);
const RUBBER: (f32, f32) = (0.61, 0.1);
const LOOSE: f32 = 0.3;
/// What a straight mute's end, a cup's felt and a harmon's cork take of a wave a
/// slice of the cup, or of the stem; and over what (Hz) a harmon keeps its top to itself. (Of hard walls
/// alone, a trumpet's stem whistles at 4350 Hz.)
const LINED: [f32; 3] = [0.015, 0.06, 0.02];
const CORKED: f32 = 5000.0;
/// How many places of each slice of the bell are looked at: what stands in it
/// begins and ends where it does, not where a slice does.
const LOOKS: usize = 4;
/// The samples from one place of a moving hand to the next, and from one time
/// the players follow it to the next.
const MOVE: u32 = 16;
const FOLLOW: u32 = 64;

impl Patch {
    /// The bell's own radius `left` metres before its rim.
    fn wall(&self, left: f32) -> f32 {
        let wide = (self.bell / self.bore).max(1.01).powf(1.0 / self.shape);
        let past = self.flare / (wide - 1.0);
        self.bell * (past / (left.max(0.0) + past)).powf(self.shape)
    }

    /// How long a mute is in this bell (m), and how far before the rim it ends.
    fn mute(&self) -> (f32, f32) {
        (1.7 * self.bell, 0.1 * self.bell)
    }

    /// The radius a hand (or a plunger) in as far as `hand` (0 none, 1 stopped)
    /// leaves: from the whole rim to a chink two hundredths of it, each step in
    /// leaving the same share. (A horn player's stands in the way sooner: a
    /// quarter in, where it is held, it leaves 0.15 of the rim.)
    fn room(&self, hand: f32) -> f32 {
        let held = 0.152_f32;
        self.bell
            * match (self.hand_in, hand <= 0.25) {
                (true, true) => held.powf(4.0 * hand),
                (true, false) => held * (0.02 / held).powf((hand - 0.25) / 0.75),
                (false, _) => 0.02f32.powf(hand),
            }
    }

    /// How little room the air has `left` metres before the rim, where the bell
    /// is `wall` wide (one over the area open to it), with so much of a straight,
    /// a cup and a harmon mute there, and a hand that leaves the area `hand`, or
    /// `over` a mute.
    fn resists(&self, left: f32, wall: f32, mutes: [f32; 3], (hand, over): (f32, f32)) -> f32 {
        let (bell, whole) = (self.bell, disc(wall));
        let (long, end) = self.mute();
        // The hand: a horn player's from a bell's radius before the rim to a
        // third of one, where the bell is still narrow enough to be closed; a
        // plunger before the rim.
        let near = left < 0.12 * bell;
        let held = match self.hand_in {
            true => left > 0.35 * bell && left < bell,
            false => near,
        };
        let open = 1.0 - mutes.iter().sum::<f32>();
        let all = open / if held { whole.min(hand) } else { whole };
        if open >= 1.0 {
            return all;
        }
        let inside = left > end && left < end + long;
        // A straight mute is a cone on three corks: the air goes round it
        // through a thin gap (and its hollow body rings beside it).
        let gap = match inside {
            true => whole.min(TAU * wall * GAP * bell),
            false => whole,
        };
        // A cup mute is one with a cup that stands close to the rim.
        let cup = match left <= end {
            true => whole.min(TAU * bell * 0.07 * bell),
            false => gap,
        };
        // A harmon is corked tight: all the air goes through its hollow body
        // and out of a thin stem.
        let harmon = match (left - end) / long {
            x if x < 0.3 => disc(0.06 * bell),
            x if x < 0.9 => disc(0.55 * bell),
            x if x < 1.0 => disc(0.2 * bell),
            _ => whole,
        };
        let muted = mutes.iter().zip([gap, cup, harmon]);
        let past = |(share, area): (&f32, f32)| share / if near { area.min(over) } else { area };
        all + muted.map(past).sum::<f32>()
    }
}

crate::restored! {
    /// The bell, and where the hand and the mutes in it are.
    #[derive(Clone)]
    struct Bell {
        patch: Patch,
        rate: f32,
        /// How far before the rim each place looked at is, and how wide the wall
        /// is there.
        places: Vec<(f32, f32)>,
        at: [f32; 4],
        /// The samples it has been played, and whether it has moved since the
        /// players followed it.
        t: u32,
        moved: bool,
        /// Its shape now, and as the player has it who asks for nothing.
        flare: Flare,
        own: Flare,
        /// How far behind that one sends a sine back, one every [`STEP`] Hz
        /// (half a turn for the longest: an open end turns a wave upside down;
        /// more the deeper into the flare a shorter wave gets).
        lags: Vec<f32>,
    }
}

impl Bell {
    fn new(rate: f32, patch: &Patch, top: f32) -> Bell {
        let slice = C / rate;
        // (The last slice is half as long as the others: its end lets go of a
        // wave as it comes, and sends it back the next sample.)
        let slices = ((patch.flare / slice + 0.5).round() as usize).clamp(2, 100_000);
        let places = (0..slices).rev().flat_map(|after| {
            let (from, long) = match after {
                0 => (0.0, 0.5 * slice),
                _ => ((after as f32 - 0.5) * slice, slice),
            };
            (0..LOOKS).map(move |k| from + long * (k as f32 + 0.5) / LOOKS as f32)
        });
        let (long, end) = patch.mute();
        let body = (patch.flare - end - long) / slice;
        let flare = Flare::new(slices, body as usize, (2.0 * long / slice) as usize);
        let mut bell = Bell {
            patch: *patch,
            rate,
            places: places.map(|left| (left, patch.wall(left))).collect(),
            at: [patch.hand, 0.0, 0.0, 0.0],
            t: 0,
            moved: false,
            own: flare.clone(),
            flare,
            lags: Vec::new(),
        };
        bell.shape(0);
        bell.flare.stands(rate);
        bell.own.clone_from(&bell.flare);
        let mut lag = PI;
        for k in 0..(top / STEP) as usize / ASKED + 1 {
            let asked = std::array::from_fn(|i| TAU * STEP * (k * ASKED + i) as f32 / rate);
            for (re, im) in bell.own.answers(asked)[0] {
                lag = nearest(-im.atan2(re), lag);
                bell.lags.push(lag);
            }
        }
        bell
    }

    /// Its shape with the hand and the mutes where they are, reached in `left`
    /// samples.
    fn shape(&mut self, left: u32) {
        let (patch, slice) = (self.patch, C / self.rate);
        let [hand, mutes @ ..] = self.at;
        let most = mutes.iter().sum::<f32>().max(1.0);
        let mutes = mutes.map(|m| m / most);
        // (Laid over a mute's end, a hand is as far in as it is farther in than
        // its player has it.)
        let over = ((hand - patch.hand) / (1.0 - patch.hand).max(0.1)).clamp(0.0, 1.0);
        let over = disc(patch.bell * 0.02f32.powf(over));
        let hands = (disc(patch.room(hand)), over);
        // (Each slice as wide as what it covers resists on the whole. Its walls
        // rub, a narrow way's more.)
        let rubs = 3e-5 * 500f32.sqrt() * slice;
        let filled = mutes.iter().sum::<f32>();
        let loose = LOOSE * (8.0 * filled.min(1.0 - filled)).clamp(0.0, 1.0);
        let (touches, takes) = if patch.hand_in { FLESH } else { RUBBER };
        let soaks = if hand > touches {
            loose.max(takes)
        } else {
            loose
        };
        let [straight, cup, harmon] = mutes;
        let (long, end) = patch.mute();
        let stem = end + 0.3 * long;
        let slices = self.places.as_chunks::<LOOKS>().0.iter().map(|places| {
            let resists = |(left, wall): &(f32, f32)| patch.resists(*left, *wall, mutes, hands);
            let area = LOOKS as f32 / places.iter().map(resists).sum::<f32>();
            let [(left, wall), ..] = *places;
            let shut = (1.0 - area / disc(wall)).clamp(0.0, 1.0);
            let felt = if left < 0.4 * patch.bell { 1.0 } else { 0.0 };
            let cork = if left < stem { 1.0 } else { 0.0 };
            let [ends, cups, stems] = LINED;
            let lined = felt * (straight * ends + cup * cups) + cork * harmon * stems;
            let leaves = 1.0 - rubs / radius(area).min(0.02);
            (area, leaves * (1.0 - soaks * shut) * (1.0 - lined))
        });
        let rim = radius(1.0 / patch.resists(0.0, patch.bell, mutes, hands));
        self.flare.shape(
            self.rate,
            left,
            std::iter::once((disc(patch.bore), 1.0)).chain(slices),
            (straight + cup) * disc(BODY * patch.bell),
            (rim, patch.bell),
            // (What an open bell lets out: of a wave much shorter than it all, which
            // spreads from the bore to the rim; and of longer ones less, twice over. A
            // harmon's cork holds back a little more of the long ones.)
            (
                patch.bore / patch.bell * ((straight + cup) * WALLS.0 + harmon * WALLS.1),
                (1.45 + 0.35 * harmon) * C / patch.flare,
            ),
        );
    }

    /// One sample on: the hand and the mutes on their way to `to`, all the way
    /// in a twentieth of a second at the quickest. Whether the players are to
    /// follow.
    fn step(&mut self, to: [f32; 4]) -> bool {
        self.t = self.t.wrapping_add(1);
        self.flare.goes();
        if to != self.at && self.t.is_multiple_of(MOVE) {
            let far = MOVE as f32 * 20.0 / self.rate;
            for (at, to) in self.at.iter_mut().zip(to) {
                *at += (to - *at).clamp(-far, far);
            }
            self.shape(FOLLOW);
            self.moved = true;
        }
        self.t.is_multiple_of(FOLLOW) && std::mem::take(&mut self.moved)
    }
}

/// How far in a mute is, asked for so much of it. (It is in the bell or it is not:
/// less than half in it is out, and from there on it is pushed home. Hung
/// between, it sends too little of a wave back for lips to stand on.)
fn seated(mute: f32) -> f32 {
    if mute < 0.5 { 0.0 } else { 0.86 + 0.14 * mute }
}

/// `angle`, so many whole turns on as is nearest `to`.
fn nearest(angle: f32, to: f32) -> f32 {
    angle + TAU * ((to - angle) / TAU).round()
}

/// How much nearer a listener goes to a note of which the bell lets out
/// `heard` where the player's own lets out `own`: all but an eighth of the first
/// 10 dB lost and a third of the rest, so that a mute is another sound and not a
/// lost one, and what is all but shut in stays so (and as much farther off where
/// what is in the bell rings with the note).
fn nearer(own: f32, heard: f32) -> f32 {
    let lost = own / heard.max(1e-9);
    (lost.min(3.0).powf(0.88) * (lost / 3.0).max(1.0).powf(0.35)).clamp(0.4, 20.0)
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
    /// How a note begins: -1 let in softly, 0 the player's own way, 1 as hard
    /// as he can.
    pub attack: f32,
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
            attack: 0.0,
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
        Turns {
            hand: held(self.hand, -1.0, 1.0, own.hand),
            mute: held(self.mute, 0.0, 1.0, own.mute),
            cup: held(self.cup, 0.0, 1.0, own.cup),
            harmon: held(self.harmon, 0.0, 1.0, own.harmon),
            away: held(self.away, 0.0, 1.0, own.away),
            air: held(self.air, 0.0, 6.0, own.air),
            unsteady: held(self.unsteady, 0.0, 4.0, own.unsteady),
            attack: held(self.attack, -1.0, 1.0, own.attack),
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

/// What the instrument shares across all its players.
#[derive(Clone, Copy)]
struct Horn {
    lungs: Lungs,
    turns: Turns,
    dt: f32,
    /// The tube's wave impedance (Pa s/m^3).
    z: f32,
    cup: Cup,
    /// The cup's give (m^3/Pa) and the mass of the throat's air
    /// (kg/m^4).
    give: f32,
    air: f32,
    /// The samples a short note is blown, at the least.
    short: u64,
    /// The samples a tongue shuts off a breath that goes on: longer on a
    /// longer tube, which rings longer.
    shut: u32,
    /// How far the lips drift, as a share of their frequency.
    slips: f32,
    /// The breath's low-pass, a sample.
    rush: f32,
    /// How fast a listener goes nearer to a muted bell, a sample.
    nearer: f32,
    /// The most samples a soft wave takes from the lips to the bell, on the longest
    /// tube of it, bent as far as it goes.
    far: f32,
}

/// A length of tube for a note.
#[derive(Clone, Copy)]
struct Fitted {
    cut: Cut,
    /// What the lips push against at the note (Pa s/m^3), and how
    /// sharp the tube's resonance there is.
    against: f32,
    sharp: f32,
    /// What the bell lets out of the note, for each pascal of it in the cup;
    /// and of a note with all its harmonics, each half as strong in the tube as
    /// one an octave under it.
    heard: f32,
    lets: f32,
}

crate::restored! {
    /// One player: lips, a mouthpiece and a tube.
    #[derive(Clone)]
    struct Player {
        blower: Blower,
        tube: Tube,
        cut: Cut,
        /// The tube's length now, both ways in samples (a slide on its way to
        /// the note's), how much it grows a sample and for how many more.
        round: f32,
        longer: f32,
        sliding: u32,
        /// Which of the tube's resonances the lips are locked to.
        mode: u32,
        /// Where the rolled tongue, the growling throat and the singing voice
        /// are, in turns.
        roll: [f32; 3],
        /// The unevenness of its breath now.
        rush: f32,
        /// The lips' own frequency as the note has it, where that is going (a
        /// ratio a sample, and the samples left).
        hz: f32,
        glide: f32,
        glide_left: u32,
        /// What leaks through the lips held apart at the note's full breath, for
        /// so much as the tube takes; and how far their swing pulls the note
        /// over a resonance of a sharpness of one.
        leaks: f32,
        pulls: f32,
        /// How wide they are held apart against this tube; and where that and how
        /// far the tube is lengthened are bound for, and how near a listener is at
        /// the most.
        wide: f32,
        bound: (f32, f32, f32),
        /// How far the tube was lengthened to begin with, and the note's bend
        /// now (a ratio).
        pulled: f32,
        bend: f32,
        /// How far from the note the ear still takes what it hears for the
        /// note (a logarithm of pitch): three quarters of the way to the
        /// tube's next resonance at the most, so it never leans another
        /// resonance onto the note.
        window: f32,
        /// What the bell lets out of its note as the player has it who asks for
        /// nothing (its lowest harmonics, and all), and how much nearer the
        /// listener is for what is in it, now and soon.
        own: (f32, f32),
        near: f32,
        near_to: f32,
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
    fn new(rate: f32, lowest: f32, cut: Cut, flare: &Flare, seed: u32) -> Player {
        let mut tube = Tube::new((2.5 * rate / lowest.max(1.0)) as usize);
        (tube.off, tube.bell) = (0.0, Within::new(flare));
        Player {
            blower: Blower::new(rate, seed),
            tube,
            cut,
            round: 4.0,
            longer: 0.0,
            sliding: 0,
            mode: 2,
            roll: [0.0; 3],
            rush: 0.0,
            hz: 440.0,
            glide: 1.0,
            glide_left: 0,
            leaks: 0.0,
            pulls: 0.0,
            wide: 0.0,
            pulled: 0.0,
            bound: (0.0, 0.0, f32::MAX),
            bend: 1.0,
            window: 0.08,
            own: (1.0, 1.0),
            near: 1.0,
            near_to: 1.0,
        }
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

    /// The tube `fitted` for its note, with the lips as they are held on it.
    fn takes(&mut self, fitted: &Fitted, near: f32) {
        let mouth = self.cut.mouth;
        self.cut = fitted.cut;
        self.cut.mouth = mouth;
        let pulled = (self.pulls / fitted.sharp.max(1e-3)).min(0.15);
        self.bound = (self.leaks / fitted.against, pulled, near);
    }

    /// `part` of the way on to what the tube it has taken asks: how wide the lips
    /// are held (which stay where they are: how far open that is goes by how far
    /// apart they are held), and how much longer the tube is for their pull.
    fn goes(&mut self, part: f32) {
        let was = self.wide;
        let (wide, pulled, near) = self.bound;
        // (Who listens steps back as fast as a bell opens: he would hear it open
        // from as near as he had to come to hear it shut.)
        self.near += (near - self.near).min(0.0) * part;
        if part < 1.0 {
            self.wide += (wide - self.wide) * part;
            self.pulled += (pulled - self.pulled) * part;
        } else {
            (self.wide, self.pulled) = (wide, pulled);
        }
        if was > 0.0 {
            self.tube.off *= was / self.wide;
            self.tube.moves *= was / self.wide;
        }
    }

    /// One sample: what the bell lets out, as near as this note is heard from.
    fn run(&mut self, horn: &Horn, bell: &Flare) -> f32 {
        if self.glide_left > 0 {
            self.hz *= self.glide;
            self.glide_left -= 1;
        }
        let x = SEMITONE
            * self.blower.rocked(&horn.lungs, horn.turns.rock)
            * horn.lungs.expression.vibrato
            + (horn.lungs.expression.ratio - 1.0);
        self.bend = 1.0 + x;
        // The ear leans the tube and the lips together; the tube starts
        // as much longer as the lips will pull the note over it.
        if self.sliding > 0 {
            self.sliding -= 1;
            self.round += self.longer;
            self.goes(1.0 / (self.sliding + 1) as f32);
        } else {
            self.round = self.cut.round;
        }
        self.blower.breathe(&horn.lungs, horn.turns.unsteady);
        let [_, slips] = self.drift.map(|d| d * horn.turns.unsteady);
        let off = self.ear.lean + horn.lungs.expression.set;
        let slip = horn.slips * slips;
        let lip = (self.hz * self.bend * (1.0 + off + slip)).clamp(5.0, 0.2 * horn.lungs.rate);
        self.rush += horn.rush * (self.noise.sample() - self.rush);
        let blown = Blown {
            breath: self.voiced(horn),
            reach: self.round * (1.0 - x - off + self.pulled),
            wide: self.wide * (1.0 + HISS * horn.turns.air * self.rush),
            quick: TAU * lip * horn.dt,
            // (The player holds them so far apart for the breath, against the
            // breath itself, which would blow them wide.)
            rest: (self.mouth / self.press.max(1.0)).max(0.0).sqrt(),
        };
        self.tube.run(&self.cut, blown, Some(bell));
        let cup = self.tube.p;
        // (While the lips go to another note it hears neither.)
        let steady = self.glide_left == 0 && self.follow > 20.0;
        let window = if steady { self.window } else { 0.0 };
        self.blower
            .listen(&horn.lungs, cup, self.bend, window, LEAN);
        self.passes(cup.abs());
        self.near += (self.near_to - self.near) * horn.nearer;
        self.level * self.near * self.tube.bell.lets
    }

    /// Whether anything of it is left to hear.
    fn sounds(&self) -> bool {
        self.hold > 0 || self.follow > 0.5 || self.mouth > 1.0
    }
}

crate::restored! {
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
        /// What the bell lets out of the middle note of the range, for each
        /// pascal of it in the cup: what every note's is evened to.
        middle: f32,
        clock: u64,
        /// The lowest and the highest pitch it plays, in Hz.
        reach: (f32, f32),
        jitter: White,
    }
}

impl Brass {
    /// The note just played, as it is `age` samples in: the lips blowing at
    /// their pressure, its vibrato grown.
    fn enter(&mut self, age: u64) {
        let (horn, bell) = (self.horn, &self.bell.flare);
        if let Some(p) = self.players.iter_mut().max_by_key(|p| p.age) {
            p.enter(&horn.lungs, age);
            // (The lips take a few periods to lock to the tube: this note
            // alone is run that long, unheard, never more than a tenth of
            // a second.)
            let ahead = age.min((0.1 * horn.lungs.rate) as u64);
            for _ in 0..ahead {
                p.run(&horn, bell);
            }
        }
    }

    pub fn new(rate: f32, patch: Patch, seed: u32) -> Brass {
        let rate = tube::rate(rate);
        let (low, top) = patch.range();
        // (The tube's lines hold an octave under it: a mute or a slide
        // makes the tube longer than the note asks.)
        let lowest = crate::hz(low) * 0.5;
        let bell = Bell::new(rate, &patch, crate::hz(top) * 2.5);
        let dt = 1.0 / rate;
        let (radius, air) = patch.throat;
        let throat = disc(radius);
        // A bigger instrument's short note is a longer one.
        let size = crate::hz(patch.pedal) / crate::hz(Patch::TRUMPET.pedal);
        let mut brass = Brass {
            patch,
            horn: Horn {
                lungs: Lungs::new(rate),
                turns: Turns::default(),
                dt,
                z: RHO * C / disc(patch.bore),
                cup: Cup::new(
                    dt * RHO * C * C / patch.cup,
                    dt * throat / (RHO * air),
                    RHO * C / disc(patch.bore),
                ),
                give: patch.cup / (RHO * C * C),
                air: RHO * air / throat,
                short: (0.09 * size.powf(-0.3) * rate) as u64,
                shut: (0.012 * size.powf(-0.4) * rate) as u32,
                slips: SLIPS * patch.wanders,
                rush: tube::pole(rate, RUSH),
                nearer: coef(rate, 0.02),
                far: 4.0,
            },
            players: Vec::with_capacity(blown::PLAYERS),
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
        let fitted = brass.fit(middle, patch.resonance(middle), &brass.bell.own);
        brass.middle = fitted.heard;
        let notes = (low.ceil() as i32..=top as i32).map(|n| crate::hz(n as f32));
        let round = |hz| {
            brass
                .fit(hz, patch.resonance(hz), &brass.bell.own)
                .cut
                .round
        };
        brass.horn.far = 0.6 * notes.map(round).fold(4.0, f32::max);
        for i in 0..blown::PLAYERS as u32 {
            let seed = seed ^ (i * 7919 + 13);
            let player = Player::new(rate, lowest, fitted.cut, &brass.bell.own, seed);
            brass.players.push(player);
        }
        brass.point();
        brass
    }

    /// What the bell sends back now for a click, a sample a tap, and what it
    /// lets out.
    #[cfg(test)]
    pub(crate) fn bell(&self) -> [Vec<f32>; 2] {
        let mut within = Within::new(&self.bell.flare);
        let ring = |k: i32| {
            let back = within.run(&self.bell.flare, if k == 0 { 1.0 } else { 0.0 });
            (back, within.lets)
        };
        let (back, out) = (0..8000).map(ring).unzip();
        [back, out]
    }

    /// The tube for a note of `hz` on resonance `mode`, its bell of the shape
    /// `flare`: as long as puts that resonance on the note, with what the bell,
    /// the mouthpiece and the walls each hold a wave back by.
    fn fit(&self, hz: f32, mode: u32, flare: &Flare) -> Fitted {
        let (rate, patch, horn) = (self.horn.lungs.rate, self.patch, self.horn);
        let turns: [f32; ASKED] =
            std::array::from_fn(|k| (TAU * hz * (k + 1) as f32 / rate).min(PI));
        let [back, out] = flare.answers(turns);
        let size = |(re, im): (f32, f32)| re.hypot(im);
        // (What a mute or a hand adds to the bell's lag is trimmed to the
        // resonance nearest the player's own, never a whole one up or down.)
        let [first, second, ..] = back;
        let own = self.bell.lags.get((hz / STEP).round() as usize);
        let behind = nearest(-first.1.atan2(first.0), own.copied().unwrap_or(PI));
        // The walls: a round trip of this tube loses so much at the note and so
        // much at its fourth harmonic.
        let long = C * (mode as f32 - 0.5) / hz;
        let kept = tube::walls(hz, patch.bore, long).clamp(0.5, 0.999).powi(2);
        let over_note = ((16.0 * kept - 1.0) / (1.0 - kept)).sqrt();
        let mouth = Mouth::Reed(Reed {
            own: 1.0,
            cup: Some(horn.cup),
            ..Reed::follows(rate, hz)
        });
        let bore = (patch.bore, long, over_note);
        let end = End::Bell(behind, size(first));
        let mut cut = Cut::new((rate, hz), mode as f32, bore, (1.0, end), mouth);
        // (Over all of the way to the bell, or as much of it as is a cylinder.)
        cut.steepens(horn.far, held(patch.cylinder, 0.0, 1.0, 1.0) * STEEPEN);
        // What the lips push against at a frequency on this tube (the
        // tube seen through the throat, beside the cup), and what the
        // bell lets out of it for each pascal of it in the cup: the wave
        // sent down the tube, less the walls' share on the way, as the
        // bell lets it out, over the cup's pressure for that wave (the
        // tube's own, and the throat's air to move).
        let (z, give, air) = (horn.z, horn.give, horn.air);
        let seen = |w: f32, back: (f32, f32), out: (f32, f32)| {
            let omega = w * rate;
            let (walls, late) = cut.walls(w);
            let sent = size(back).max(1e-9);
            let kept = (walls * sent).min(0.98);
            let (sin, cos) = (late + w * cut.round).sin_cos();
            let (re, im) = times(back, (cos * kept / sent, -sin * kept / sent));
            let tube = over((z * (1.0 + re), z * im), (1.0 - re, -im));
            let past = over((1.0, 0.0), (tube.0, tube.1 + omega * air));
            let against = 1.0 / past.0.hypot(past.1 + omega * give).max(1e-12);
            let heavy = omega * air / z;
            let cupped = (1.0 + re + heavy * im).hypot(im + heavy * (1.0 - re));
            (against, walls.sqrt() * size(out) / cupped.max(1e-3), kept)
        };
        let (against, once, kept) = seen(turns[0], first, out[0]);
        // (Its second harmonic too, which on some notes is most of what
        // is heard: lips that shut each period let through about half
        // as much of it as of the note, and the tube answers it as it
        // does. How much of it there is depends on how the note is
        // played: the note is evened half way between none and that.)
        let (twice, more, _) = seen(turns[1], second, out[1]);
        let both = once.hypot(0.5 * twice / against * more);
        let lets = out
            .iter()
            .enumerate()
            .map(|(k, out)| (size(*out) / (k + 1) as f32).powi(2));
        Fitted {
            cut,
            against,
            sharp: PI * cut.round * hz / rate * kept.sqrt() / (1.0 - kept),
            heard: (once * both).sqrt(),
            lets: lets.sum::<f32>().sqrt(),
        }
    }

    /// The tube for a note with the bell as it is now, and how much nearer a
    /// listener goes than to the player's `own`, which lets so much of it out. (By
    /// its lowest harmonics and by all of them, whichever is the less: a mute
    /// that rings with a note takes little of it.)
    fn fits(&self, hz: f32, mode: u32, own: (f32, f32)) -> (Fitted, f32) {
        let now = self.fit(hz, mode, &self.bell.flare);
        let comes = nearer(own.0, now.heard).min(nearer(own.1, now.lets));
        (now, comes)
    }

    /// A note at `hz` (none out of its range), `vel`
    /// 0..1, lasting `hold` samples, played with `breath`. A slur is
    /// taken by the player sounding last; else the player already on
    /// that note plays it again, else one who is free, else whoever
    /// stopped first. A tongued note on lips still blowing (the same
    /// note again, or a third note) begins with the tongue shut.
    pub fn play(&mut self, breath: Breath, hz: f32, vel: f32, hold: u64) {
        self.play_from(breath, hz, vel, (hold, 0));
    }

    /// `play` entered `age` samples in (a seek: the breath already blowing,
    /// the vibrato grown): `(hold, age)`, held `hold` samples or until
    /// `let_go`.
    pub fn play_from(&mut self, breath: Breath, hz: f32, vel: f32, (hold, age): (u64, u64)) {
        // (No tube of it is long or short enough for a note out of its
        // range: nothing is played, rather than another pitch.)
        if !(hz.is_finite() && hz >= self.reach.0 && hz <= self.reach.1) {
            return;
        }
        self.clock += 1;
        let vel = crate::unit(vel);
        let (patch, horn, clock) = (self.patch, self.horn, self.clock);
        let rate = horn.lungs.rate;
        let (j1, j2) = (self.jitter.sample(), self.jitter.sample());
        // (A slur is taken from a mouth that still blows; with none it is a
        // tongued note.)
        let last = blown::last(&self.players);
        let slurred = breath == Breath::Slur && last.is_some_and(|p| p.mouth > BLOWING);
        // A slide goes on the resonance it is on as far as it is long.
        let mode = match last {
            Some(p) if slurred && horn.turns.slide > 0.06 && patch.slides(p.mode, hz) => p.mode,
            _ => patch.resonance(hz),
        };
        // (How much of it is let out as the player has the bell who asks for
        // nothing: notes are evened by that, or a mute would be made up for.)
        let own = self.fit(hz, mode, &self.bell.own);
        let own = (own.heard, own.lets);
        let (tube, comes) = self.fits(hz, mode, own);
        let Some(p) = blown::taker(&mut self.players, slurred, hz) else {
            return;
        };
        let (soft, hard) = patch.breath;
        let ((gentle, free), leak) = patch.lips;
        let swing = gentle + (free - gentle) * vel.powf(patch.late);
        let (set, q) = lips(mode);
        let high = (hz / crate::hz(patch.pedal + 24.0)).sqrt();
        p.begin(breath, hz, hold, clock);
        p.own = own;
        // Measured on a trombone's players: the area goes as the height to
        // the power of one (low and loud) to over two (high and soft).
        let over = (12.0 * (hz / crate::hz(patch.pedal)).log2() / 31.0).clamp(0.0, 1.3);
        let grows = (0.95 + 0.85 * over + 0.8 * (1.0 - vel).powi(2)).clamp(1.0, 2.4);
        p.press = (soft + (hard - soft) * vel.powf(1.5)) * high;
        // The lips for the note and the breath. What their swing gives
        // back for what the cup's pressure does to them, in step with
        // it, is so much for lips of a stiffness of one: they are held
        // as stiff as makes that `swing` times what the tube takes, and
        // as far apart as leaks `leak` times it.
        let under = 1.0 - set * set;
        let size = under * under + set * set / (q * q);
        let given = grows * set * set * under / size;
        // (And out of step with it, which pulls the note over the
        // tube's resonance: the tube starts that much longer.)
        p.pulls = swing * (set / q) / under / 2.0;
        p.leaks = 2.0 * leak * p.press.sqrt();
        // (The pressure in the cup alone moves them: shut, as it rises.)
        let shuts = (0.0, swing / (2.0 * leak * p.press * given));
        if let Mouth::Reed(lips) = &mut p.cut.mouth {
            (lips.dies, lips.grows, lips.shuts) = (1.0 / q, grows, shuts);
        }
        p.takes(&tube, f32::MAX);
        p.goes(1.0);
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
        p.level = patch.gain * nearer * (self.middle / own.0.max(1e-6)).clamp(0.25, 8.0) * eased;
        // The tongue lets the breath go all but at once, a soft note's
        // more gently.
        p.bite = blown::bites(patch.opens.0, horn.turns.attack);
        p.opens = 1.0 / (patch.opens.1.max(0.001) * rate);
        p.tongue = coef(rate, 0.005 - 0.003 * vel);
        // A short note is blown until it has spoken: eight periods of a
        // low note, where that is longer.
        p.short = horn.short.max((8.0 * rate / hz) as u64);
        // (Three quarters of the way to the tube's next resonance up,
        // the nearer one: a neighbour is never taken for the note.)
        p.window = (0.75 * ((mode as f32 + 1.0) / mode as f32).ln()).min(0.08);
        p.rocks = VIBRATO.1 * (1.0 + 0.05 * j1);
        p.vib.wait = horn.lungs.wait;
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
            p.longer = (p.cut.round - p.round) / moves as f32;
            (p.sliding, p.mode, p.bite) = (moves, mode, 1.0);
            return;
        }
        p.vib.depth = 0.0;
        p.ear.lean = 0.0;
        p.near = p.near_to;
        (p.sliding, p.mode, p.round) = (0, mode, p.cut.round);
        // (The tongue's stroke sets the lips going, as hard as it is.)
        p.tube.moves += patch.struck * (1.0 + horn.turns.attack) * TAU * set / rate;
        // A note tongued on lips that are still blowing: the tongue
        // shuts the breath off first, for a hundredth of a second or two.
        if p.mouth > BLOWING {
            p.shut = horn.shut;
        }
        p.hz = set * (1.0 + 0.003 * j2);
        p.glide_left = 0;
        if age > 0 {
            self.enter(age);
        }
    }

    /// The pressure in the mouthpiece of the tube for a note of `hz`
    /// with the lips shut, after a puff into the cup: what the tube
    /// rings at.
    #[cfg(test)]
    pub(crate) fn puff(&mut self, hz: f32, samples: usize) -> Vec<f32> {
        let tube = self.fit(hz, self.patch.resonance(hz), &self.bell.flare);
        let (horn, bell) = (self.horn, &self.bell.flare);
        let Some(p) = self.players.first_mut() else {
            return Vec::new();
        };
        p.takes(&tube, f32::MAX);
        p.goes(1.0);
        (p.round, p.note, p.wide, p.tube.p) = (p.cut.round, hz, 0.0, 1000.0);
        // (Nobody holds it, so no ear trims what rings.)
        p.hold = 0;
        (0..samples)
            .map(|_| {
                p.run(&horn, bell);
                p.tube.p
            })
            .collect()
    }

    /// The wave reaching the bell of whoever started playing last, as
    /// it reached it this sample (Pa).
    #[cfg(test)]
    pub(crate) fn reaching(&self) -> f32 {
        let last = blown::last(&self.players);
        last.map_or(0.0, |p| p.tube.arrived)
    }

    /// The pressure in the mouth of whoever started playing last (Pa).
    pub fn breath(&self) -> f32 {
        let last = blown::last(&self.players);
        last.map_or(0.0, |p| p.mouth)
    }

    /// Every note it plays, as its player plays it from this sample: blown
    /// `breath` times as hard as its breath asked (a quarter to twice), the
    /// lips or the jet set `embouchure` of a semitone off the note (-1 flat
    /// .. 1 sharp), its vibrato `vibrato` times as deep (none to four
    /// times), its pitch `ratio` times its note's (a lipped bend: two
    /// semitones each way at most).
    pub fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        self.horn.lungs.expression = tube::Expression::new(breath, embouchure, vibrato, ratio);
    }

    /// The players follow the bell as the hand and the mutes move in it: each
    /// keeps the tube as long as its note asks of the bell as it is now, and
    /// the lips as stiff against it as they were.
    fn follow(&mut self) {
        for k in 0..self.players.len() {
            let Some((note, mode, own)) = (self.players.get(k))
                .filter(|p| p.sounds())
                .map(|p| (p.note, p.mode, p.own))
            else {
                continue;
            };
            let (tube, comes) = self.fits(note, mode, own);
            if let Some(p) = self.players.get_mut(k) {
                p.near_to = comes;
                p.takes(&tube, comes);
                p.sliding = p.sliding.max(FOLLOW);
                p.longer = (p.cut.round - p.round) / p.sliding as f32;
            }
        }
    }

    /// What the player does besides the notes, from this sample. (Whoever has no
    /// note takes a mute up before he plays: with nothing in the bell to hear it
    /// go in, it is there.)
    pub fn turn(&mut self, turns: Turns) {
        self.horn.turns = turns.held();
        let to = self.asked();
        if to != self.bell.at && !self.players.iter().any(Player::sounds) {
            self.bell.at = to;
            self.bell.shape(0);
        }
        self.point();
    }

    /// Where the hand and the mutes are asked to be.
    fn asked(&self) -> [f32; 4] {
        let (own, turns) = (self.patch.hand, &self.horn.turns);
        let more = if turns.hand > 0.0 { 1.0 - own } else { own };
        let [straight, cup, harmon] = [turns.mute, turns.cup, turns.harmon].map(seated);
        [own + turns.hand * more, straight, cup, harmon]
    }

    /// Its bell where it points now: past who listens as far as its player
    /// has it, and from there on as far as is asked.
    fn point(&mut self) {
        let own = self.patch.turned;
        let away = own + (1.0 - own) * self.horn.turns.away;
        self.beams = (BEAM - 1.0) * (1.0 - away);
        // (And a harmon keeps its top to itself, wherever it points, as far as it
        // is in.)
        let keeps = away * self.patch.bell / (0.4 * C) + self.bell.at[3] / CORKED;
        self.aside_pole = match keeps > 0.0 {
            true => tube::pole(self.horn.lungs.rate, 1.0 / keeps),
            false => 1.0,
        };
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

    /// One sample.
    pub fn run(&mut self) -> f32 {
        let (horn, to) = (self.horn, self.asked());
        let corked = self.bell.at[3];
        if self.bell.step(to) {
            self.follow();
        }
        if corked != self.bell.at[3] {
            self.point();
        }
        let bell = &self.bell.flare;
        let mut heard = 0.0;
        for p in self.players.iter_mut().filter(|p| p.sounds()) {
            heard += p.run(&horn, bell);
        }
        // Turned away, a bell keeps its top to itself: what is shorter than
        // it is wide goes where it points.
        // In its beam: more of what is over the corner where its end begins to
        // let waves go, none of that more from behind.
        self.beam += (heard - self.beam) * self.beam_pole;
        let heard = heard + self.beams * (heard - self.beam);
        // Pointed elsewhere, a bell keeps its top to itself: what is shorter
        // than it is wide goes where it points.
        self.aside += (heard - self.aside) * self.aside_pole;
        // (And who listens goes nearer to a bell turned away, to one with a mute
        // in it and to a hand half in: another sound, about as loud. A plunger
        // swells the low notes by itself.)
        let turns = &self.horn.turns;
        let hand = turns.hand.max(0.0);
        let held = match self.patch.hand_in {
            true => 2.31 * hand * (0.91 - hand),
            false => 0.42 * hand + 0.62 * turns.cup.powi(3),
        };
        let muted = 0.42 * turns.mute.powi(3) + 1.3 * turns.harmon.powi(6);
        self.aside * (1.0 + 0.4 * turns.away + held + muted)
    }
}
crate::restore_copy!(Patch);
crate::restore_copy!(Horn);
