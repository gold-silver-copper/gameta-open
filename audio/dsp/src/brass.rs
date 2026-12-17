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
//! the mouth: a tongued note lets it go at once (and shuts it off first,
//! on lips still blowing); a sung note begins at under half of it and
//! is blown up to the note, and its vibrato is the lips rocking.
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
//! Sources: McIntyre, Schumacher and Woodhouse 1983 (an instrument as a
//! nonlinear valve against a reflection function); Adachi and Sato 1996
//! and Velut and others 2017 (the lips and their numbers); Fletcher and
//! Rossing, Campbell 2004 (brass acoustics; the bell's cutoff; the
//! mouthpiece); Levine and Schwinger 1948 (the open end); Hirschberg and
//! others 1996, Msallam and others 2000 (the wave steepening); J. O.
//! Smith, Physical Audio Signal Processing (tubes as delay lines, a horn
//! as slices).
//!
//! Not in the model: the walls' losses beyond one low-pass a round trip,
//! the bends and the valves' own bores (a tube is as long as the note
//! asks, not one of seven), the backbore as anything but tube, the wave
//! in the bell as anything but plane, the lips as more than one mass
//! (their second, sideways motion), the player's mouth and throat, a
//! mute, a hand in the bell.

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

/// The density of air (kg/m^3).
const RHO: f32 = 1.2;
/// How much faster a wave's crest travels for each pascal it stands over
/// the air at rest, as a share of the speed of sound: (γ + 1) / 2γP.
const STEEPEN: f32 = 8.46e-6;
/// How uneven the air through the lips is: the hiss in a blown note.
const HISS: f32 = 0.02;

/// How far the pitch rocks either side of a note that is sung, in
/// semitones, and how many times a second.
const VIBRATO: (f32, f32) = (0.12, 5.0);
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
    /// steepens the less, so that only the hardest notes blare). The
    /// trumpet's and the tuba's whole tube; the horn's, a long cone,
    /// the least (set by measuring how each grows brighter from pp to
    /// ff).
    pub cylinder: f32,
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
        lips: (0.012, (6.0, 9.0), 1.5),
        exact: 11.0,
        over: 0.4,
        breath: (1200.0, 9000.0),
        cylinder: 1.0,
        gain: 1.2e-3,
    };
    /// A tenor trombone.
    pub const TROMBONE: Patch = Patch {
        pedal: 34.0,
        top: 74.0,
        bore: 0.0069,
        bell: 0.108,
        flare: 0.7,
        shape: 0.7,
        cup: 1.5e-5,
        throat: (0.0033, 0.02),
        lips: (0.018, (6.0, 9.0), 1.5),
        exact: 11.0,
        over: 0.4,
        breath: (1200.0, 9000.0),
        cylinder: 0.55,
        gain: 1.6e-3,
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
        lips: (0.011, (6.0, 9.0), 1.5),
        exact: 11.0,
        over: 0.4,
        breath: (1200.0, 9000.0),
        cylinder: 0.45,
        gain: 2.0e-3,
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
        lips: (0.028, (6.0, 9.0), 1.5),
        exact: 11.0,
        over: 0.4,
        breath: (1200.0, 9000.0),
        cylinder: 1.0,
        gain: 8e-3,
    };

    /// The lowest and the highest note it plays (MIDI): the second
    /// resonance of its longest tube (every valve down, the slide out),
    /// and its top.
    pub fn range(&self) -> (f32, f32) {
        (self.pedal + 6.0, self.top)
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

/// The wave the bell sends back for a click sent into it, and the wave
/// it lets out at its rim, a sample a tap each: the flare cut into slices a wave crosses in half a sample (so
/// both ways through one is a sample), worked at twice the rate, a part of the
/// wave turned back wherever the tube widens, and an open end after the
/// last that turns back what is too long a wave to leave it.
fn bell(rate: f32, patch: &Patch) -> (Vec<f32>, Vec<f32>) {
    let dx = C / (2.0 * rate);
    let slices = ((patch.flare / dx).round() as usize).clamp(2, 100_000);
    let wide = (patch.bell / patch.bore).max(1.01).powf(1.0 / patch.shape);
    let past = patch.flare / (wide - 1.0);
    let scale = patch.bell * past.powf(patch.shape);
    let area = |slice: usize| {
        if slice == 0 {
            return PI * patch.bore * patch.bore;
        }
        let left = (patch.flare - (slice as f32 - 0.5) * dx).max(0.0);
        let radius = scale * (left + past).powf(-patch.shape);
        PI * radius * radius
    };
    // What each widening turns back of a wave going out.
    let turns: Vec<f32> = (0..slices)
        .map(|j| {
            let (a, b) = (area(j), area(j + 1));
            (a - b) / (a + b)
        })
        .collect();
    // The open end: it turns a wave back upside down, all of a long one
    // and less of a short one (Levine and Schwinger's end, as one pole).
    let end = 1.0 - (-C / (1.2266 * patch.bell * 2.0 * rate)).exp();
    let taps = slices + slices / 2 + 32;
    let (mut out, mut back) = (vec![0.0f32; slices], vec![0.0f32; slices]);
    let (mut right, mut left) = (out.clone(), back.clone());
    let mut open = 0.0;
    let mut twice = Vec::with_capacity(2 * taps);
    let mut gone = Vec::with_capacity(2 * taps);
    for t in 0..2 * taps {
        if let Some(first) = out.first_mut() {
            *first = if t == 0 { 1.0 } else { 0.0 };
        }
        let waves = out.iter().zip(&back).zip(&turns);
        for (((f, b), k), (r, l)) in waves.zip(right.iter_mut().zip(left.iter_mut())) {
            *r = (1.0 + k) * f - k * b;
            *l = k * f + (1.0 - k) * b;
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
        gone.push(reached - open);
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
                sum
            })
            .collect()
    };
    // (None of a standing pressure gets out: what is left of one in so
    // many taps is taken off them all.)
    let mut gone = halved(&gone);
    let left = gone.iter().sum::<f32>() / gone.len().max(1) as f32;
    for tap in &mut gone {
        *tap -= left;
    }
    (halved(&twice), gone)
}

/// What a bell does with a sine of each frequency, a frequency every
/// [`STEP`] Hz from none to `top`: how much of it `back` sends back, how
/// far behind in radians (half a turn for the longest waves: an open end
/// turns a wave upside down; more the deeper into the flare a shorter
/// wave gets), and how much of it `out` lets out.
fn of_sines(rate: f32, back: &[f32], out: &[f32], top: f32) -> Vec<(f32, f32, f32)> {
    let count = (top / STEP) as usize + 2;
    let mut lag = PI;
    (0..count)
        .map(|k| {
            let w = TAU * STEP * k as f32 / rate;
            let (sin, cos) = w.sin_cos();
            let (mut re, mut im) = (0.0f32, 0.0f32);
            let (mut ore, mut oim) = (0.0f32, 0.0f32);
            let (mut c, mut s) = (1.0f32, 0.0f32);
            for (tap, gone) in back.iter().zip(out) {
                re += tap * c;
                im -= tap * s;
                ore += gone * c;
                oim -= gone * s;
                (c, s) = (c * cos - s * sin, s * cos + c * sin);
            }
            let now = -im.atan2(re);
            lag += (now - lag + PI).rem_euclid(TAU) - PI;
            (re.hypot(im), lag, ore.hypot(oim))
        })
        .collect()
}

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

/// `a` over `b`, as complex numbers.
fn over(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let size = (b.0 * b.0 + b.1 * b.1).max(1e-30);
    (
        (a.0 * b.0 + a.1 * b.1) / size,
        (a.1 * b.0 - a.0 * b.1) / size,
    )
}

/// What the instrument works out once for every player.
#[derive(Clone, Copy)]
struct Horn {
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
    /// Samples a wave takes out to the bell (whole) and back.
    lead: usize,
    reach: f32,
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
    /// What a listener gets of this note's pressure at the bell.
    level: f32,
    noise: White,
    follow: f32,
    age: u64,
    /// The note's own breath (times what its breath asked), lip or jet set
    /// (a share of the note: a lipped note sharp or flat), vibrato depth
    /// (times the player's) and pitch (a ratio).
    blow: f32,
    set: f32,
    deep: f32,
    push: f32,
}

impl Player {
    fn new(rate: f32, lowest: f32, taps: usize, seed: u32) -> Player {
        let len = ((2.5 * rate / lowest.max(1.0)) as usize + 8).next_power_of_two();
        Player {
            out: Ring::new(len),
            back: Ring::new(len),
            bell: Ring::new(taps.max(1)),
            tube: Tube {
                lead: 2,
                reach: 2.0,
                round: 4.0,
                a: 1.0,
                loss: 0.9,
                against: 1e7,
                sharp: 20.0,
                heard: 0.1,
            },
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
            noise: White::new(seed),
            follow: 0.0,
            age: 0,
            blow: 1.0,
            set: 0.0,
            deep: 1.0,
            push: 1.0,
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
            _ => (self.press, self.tongue),
        }
    }

    /// Whether a note let fall has begun to: its gesture's last part, while
    /// it is held.
    fn falling(&self) -> bool {
        self.fall > 0 && self.hold > 0 && self.t.saturating_add(self.fall) >= self.long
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
        let hiss = 1.0 + HISS * self.noise.sample();
        let open = self.width * self.x.max(0.0) * (2.0 / RHO).sqrt() * hiss;
        let across = self.mouth - still;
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
    /// `taps`: what the bell sends back for a click, oldest first (the last
    /// tap is the one a sample back).
    fn run(&mut self, horn: &Horn, taps: &[f32]) -> f32 {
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
        let x = SEMITONE * self.vib.step(horn.swell) * self.deep + (self.push - 1.0);
        self.bend = 1.0 + x;
        // The ear leans the tube and the lips together; the tube starts
        // as much longer as the lips will pull the note over it.
        let reach = self.tube.reach - (x + self.lean + self.set - self.pulled) * self.tube.round;
        self.lip = (self.hz * self.bend * (1.0 + self.lean + self.set)).clamp(5.0, 0.2 * horn.rate);
        self.shut = self.shut.saturating_sub(1);
        let (to, speed) = self.blowing(horn);
        self.mouth += (to * self.blow - self.mouth) * speed;
        // The wave coming back to the mouthpiece (a third-order Lagrange
        // read), less what the walls took.
        let came = self.back.read(reach - 1.0);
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
        let far = self.tube.lead as f32;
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
        let returned = dot(self.bell.window(self.bell.len()), taps);
        self.back
            .push(if returned.is_finite() { returned } else { 0.0 });
        if self.hold > 0 {
            self.hold -= 1;
        }
        self.t += 1;
        self.follow = self.cup.abs().max(self.follow * 0.9995);
        self.level * arrived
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
    /// What the bell sends back and lets out for a click, a tap a sample
    /// (the first a sample back); the same oldest first, as the rings'
    /// windows are dotted with them; and how far behind it sends a sine of
    /// each frequency.
    taps: Vec<f32>,
    lets_out: Vec<f32>,
    taps_oldest: Vec<f32>,
    lets_out_oldest: Vec<f32>,
    /// What has reached the players' bells, each as near as it is heard
    /// from (as a player's own), and the samples since any of them sounded.
    reached: Ring<f32>,
    quiet: usize,
    of_sines: Vec<(f32, f32, f32)>,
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
        let (horn, taps) = (self.horn, self.taps_oldest.as_slice());
        if let Some(p) = self.players.iter_mut().max_by_key(|p| p.age) {
            p.t = age;
            p.mouth = p.press * p.blow;
            p.vib.grown(age);
            // (The lips take a few periods to lock to the tube: this note
            // alone is run that long, unheard, never more than a tenth of
            // a second.)
            let ahead = age.min((0.1 * horn.rate) as u64);
            for _ in 0..ahead {
                p.run(&horn, taps);
            }
        }
    }

    pub fn new(rate: f32, patch: Patch, seed: u32) -> Brass {
        let rate = tube::rate(rate);
        let (low, top) = patch.range();
        // (A fall and a rip go an octave under the note: the tube's
        // lines hold that.)
        let lowest = crate::hz(low) * 0.5;
        let (taps, lets_out) = bell(rate, &patch);
        let of_sines = of_sines(rate, &taps, &lets_out, crate::hz(top) * 2.5);
        let players = (0..PLAYERS as u32)
            .map(|i| Player::new(rate, lowest, taps.len(), seed ^ (i * 7919 + 13)))
            .collect();
        let dt = 1.0 / rate;
        let (radius, air) = patch.throat;
        let throat = PI * radius * radius;
        // A bigger instrument's short note is a longer one.
        let size = crate::hz(patch.pedal) / crate::hz(Patch::TRUMPET.pedal);
        let mut brass = Brass {
            patch,
            horn: Horn {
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
                quick: coef(rate, 0.002),
                ear: 0.15,
                cylinder: match patch.cylinder.is_finite() {
                    true => patch.cylinder.clamp(0.0, 1.0),
                    false => 1.0,
                },
            },
            players,
            reached: Ring::new(lets_out.len().max(1)),
            quiet: 0,
            taps_oldest: taps.iter().rev().copied().collect(),
            lets_out_oldest: lets_out.iter().rev().copied().collect(),
            taps,
            lets_out,
            of_sines,
            middle: 1.0,
            clock: 0,
            reach: (crate::hz(low - 0.5), crate::hz(top + 0.5)),
            jitter: White::new(seed ^ 0x5bd1_e995),
        };
        let middle = crate::hz((0.5 * (low + top)).round());
        brass.middle = brass.tube(middle, patch.resonance(middle)).heard;
        brass
    }

    pub fn patch(&self) -> &Patch {
        &self.patch
    }

    /// What the bell sends back for a click, a sample a tap.
    pub fn bell(&self) -> &[f32] {
        &self.taps
    }

    /// What the bell lets out at its rim for a click, a sample a tap.
    pub fn lets_out(&self) -> &[f32] {
        &self.lets_out
    }

    /// The tube for a note of `hz` on resonance `mode`: as long as puts
    /// that resonance on the note, with what the bell, the mouthpiece and
    /// the walls each hold a wave back by.
    fn tube(&self, hz: f32, mode: u32) -> Tube {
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
        let table = |k: usize| self.of_sines.get(k).copied().unwrap_or((0.0, PI, 1.0));
        let ((_, l0, _), (_, l1, _)) = (table(under), table(under + 1));
        let bell = l0 + (l1 - l0) * (at - under as f32);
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
        let lead = ((round * 0.5) as usize).max(1);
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
            lead,
            reach: round - lead as f32,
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
        let tube = self.tube(hz, patch.resonance(hz));
        let (j1, j2) = (self.jitter.sample(), self.jitter.sample());
        // (A slur is taken from a note still held, or let go no longer
        // ago than a breath is still in the tube.)
        let near = (0.08 * rate) as u64;
        let last = self.players.iter().max_by_key(|p| p.age);
        let slurred = breath == Breath::Slur
            && last.is_some_and(|p| p.age > 0 && (p.hold > 0 || p.t < p.long.saturating_add(near)));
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
        let swing = gentle + (free - gentle) * vel;
        let mode = patch.resonance(hz);
        let (set, q) = lips(mode, patch.over, patch.exact);
        let high = (hz / crate::hz(patch.pedal + 24.0)).sqrt();
        p.note = hz;
        p.tube = tube;
        p.ear.set(&[hz, 4.0, 0.0]);
        p.press = (soft + (hard - soft) * vel.powf(1.5)) * high;
        // The lips for the note and the breath. What their swing gives
        // back for what the cup's pressure does to them, in step with
        // it, is so much for lips of a stiffness of one: they are held
        // as stiff as makes that `swing` times what the tube takes, and
        // as far apart as leaks `leak` times it.
        let under = 1.0 - set * set;
        let size = under * under + set * set / (q * q);
        let given = set * set * under / size;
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
        p.level = patch.gain * nearer * (self.middle / tube.heard.max(1e-6)).clamp(0.25, 8.0);
        // The tongue lets the breath go all but at once, a soft note's
        // more gently.
        let start = match breath {
            Breath::Sung => 0.012,
            _ => 0.005 - 0.003 * vel,
        };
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
        let turns = VIBRATO.1 * (1.0 + 0.05 * j1) / rate;
        (p.vib.wait, p.vib.rate, p.vib.rate_to) = (horn.wait, turns, turns);
        let set = hz * set;
        if slurred {
            // The lips move to the new note as the valves do.
            let over = ((0.03 * rate) as u32).max(1);
            p.glide = (set / p.hz).powf(1.0 / over as f32);
            p.glide_left = over;
            return;
        }
        p.vib.depth = 0.0;
        p.lean = 0.0;
        // A note tongued on lips that are still blowing: the tongue
        // shuts the breath off first, for a hundredth of a second.
        if p.mouth > 1.0 {
            p.shut = (0.012 * rate) as u32;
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
        let (horn, taps) = (self.horn, self.taps_oldest.as_slice());
        let Some(p) = self.players.first_mut() else {
            return Vec::new();
        };
        (p.tube, p.note, p.width, p.cup) = (tube, hz, 0.0, 1000.0);
        p.hold = samples as u64;
        (0..samples)
            .map(|_| {
                p.run(&horn, taps);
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

    /// Every player stops blowing.
    /// Every note it plays, as its player plays it from this sample: blown
    /// `breath` times as hard as its breath asked (a quarter to twice), the
    /// lips or the jet set `embouchure` of a semitone off the note (-1 flat
    /// .. 1 sharp), its vibrato `vibrato` times as deep (none to four
    /// times), its pitch `ratio` times its note's (a lipped bend: two
    /// semitones each way at most).
    pub fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        let held =
            |x: f32, lo: f32, hi: f32, or: f32| if x.is_finite() { x.clamp(lo, hi) } else { or };
        let breath = held(breath, 0.25, 2.0, 1.0);
        let set = held(embouchure, -1.0, 1.0, 0.0) * (2f32.powf(1.0 / 12.0) - 1.0);
        let vibrato = held(vibrato, 0.0, 4.0, 1.0);
        let ratio = held(ratio, 0.89, 1.123, 1.0);
        for p in &mut self.players {
            (p.blow, p.set, p.deep, p.push) = (breath, set, vibrato, ratio);
        }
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
        let (horn, taps) = (self.horn, self.taps_oldest.as_slice());
        let mut reached = 0.0;
        let mut sounding = false;
        for p in self.players.iter_mut().filter(|p| p.sounds()) {
            reached += p.run(&horn, taps);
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
        dot(self.reached.window(half), &self.lets_out_oldest)
    }
}
crate::restore_fields!(Brass {
    patch,
    horn,
    players,
    taps,
    lets_out,
    taps_oldest,
    lets_out_oldest,
    reached,
    quiet,
    of_sines,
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
    noise,
    follow,
    age,
    blow,
    set,
    deep,
    push
});
crate::restore_copy!(Patch);
crate::restore_copy!(Horn);
crate::restore_copy!(Tube);
crate::restore_copy!(Breath);
