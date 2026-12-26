//! A concert grand piano: felt hammers on unisons of stiff steel strings
//! on one spruce soundboard, with dampers, a sustain pedal and a soft one.
//!
//! The string is the guitar's ([`KsString`]), stiff as piano wire is
//! (its inharmonicity B about 1.5e-4 through the bass and tenor, rising
//! to 1e-2 at the top: a high note's upper partials run far sharp), and
//! tuned stretched as a piano tuner stretches it (Railsback: the lowest
//! notes some 18 cents flat, the highest some 22 sharp), so its octaves
//! beat as little as a piano's do.
//!
//! A note is one, two or three strings a cent or so apart on one bridge
//! (one string from A0 to B1, two to F3, three above; a one-string note's
//! two strings are its one string's two ways of swinging, up and down and
//! side to side). Every sample the bridge takes what they bring it
//! together and gives each its share back turned over (as
//! [`crate::plucked`] does), so what they do together goes to the
//! soundboard fast (the loud prompt sound) and what they do against each
//! other stays on the strings (the long, softer aftersound, beating as
//! the strings drift in and out of step): a piano's two-stage decay,
//! with no second voice added for it. The hammer never meets the strings
//! of a note quite evenly, and that is what gives the aftersound its
//! start.
//!
//! The hammer is a mass thrown at the strings on felt that stiffens as
//! it is squeezed (Hertz: the force is the squeeze to a power, 2.3 in
//! the bass to 3 at the top, after Chaigne and Askenfelt), the strings
//! taking its push away as they move. Played harder it squeezes the felt
//! further, where it is stiffer, and leaves sooner: a loud note's push
//! is short and sharp and rings the upper partials, a soft one's long and
//! round and rings little but the lowest. It strikes an eighth of the
//! way along the string (nearer the end at the top), so the partials that
//! stand still there (the eighth, the sixteenth) are not rung. A hard
//! stroke also knocks the key on its bed: a short thump in the board.
//!
//! The soundboard is ten resonances of spruce from 52 Hz to 2.4 kHz, and
//! the rest of the bridge's sound with its top taken off; it is heard
//! from where the player sits, the bass a little to the left of the
//! treble (two sides of the board, a little apart in their modes).
//!
//! Dampers: a note's damper falls on its strings when its key comes up
//! (felt: the bass rings on for some half a second, the top of the
//! dampers for a sixth of one), but for the notes from F6 up, which have
//! none. The sustain pedal ([`Touch::Pedalled`], [`Piano::pedal`]) lifts
//! every damper while it is down, and twelve more strings (one of every
//! pitch, an octave under middle C's) are free to answer the board: what
//! is played rings them where their partials meet its own. They are only
//! ever driven, never driving (nothing they give goes back into what
//! drives them), and they lose a little each pass: whatever is played,
//! they cannot grow without end. The soft pedal ([`Touch::UnaCorda`])
//! shifts the hammers so a three-string note's first string is not struck
//! (it rings from the bridge) and a softer part of the felt meets the
//! rest: quieter and darker.
//!
//! Fitted, not measured: how long the strings ring and the hammer's
//! contact times (of the order measured on grands: some 2 ms in the
//! bass to a sixth of a millisecond at the top played hard, two and a
//! half times as long played softly), the board's
//! modes, how much of the hammer each string takes, the pedal's
//! strings' coupling, the loudness by register. Not in the model: the
//! key's own noise, the frame, the lid, the room.

use crate::hz;
use crate::modal::Modal;
use crate::noise::White;
use crate::pan::equal_power;
use crate::ring::Ring;
use crate::string::KsString;
use crate::tines::along;
use crate::tube::{own, pole};

/// The keys: A0 to C8 (MIDI).
pub const RANGE: (f32, f32) = (21.0, 108.0);
/// The notes that sound at once: a new note past them takes the quietest
/// of those whose keys are up (else the quietest of all).
pub const NOTES: usize = 32;
/// The keys of a grand: the most notes that can ring at once (a note
/// struck again is its own strings).
pub const KEYS: usize = 88;
/// The most strings a note has.
const STRINGS: usize = 3;
/// The lowest note with two strings, with three, and with no damper.
const BICHORD: f32 = 36.0;
const TRICHORD: f32 = 54.0;
const UNDAMPED: f32 = 89.0;
/// The longest gap (samples) between the hammer's push and its
/// reflection from the near end: the furthest place it strikes of A0's
/// string at 96 kHz.
const COMB: usize = 1024;
/// The strings the pedal frees to answer the bridge: one a pitch from C2.
const SYMPATHY: usize = 24;
const SYMPATHY_LOW: f32 = 36.0;
/// How firmly they are tied to it, against a struck note's.
const LOOSE: f32 = 0.5;
/// How loud they are heard: each stands for some ten of a grand's strings.
const SYMPATHY_OUT: f32 = 3.0;
/// How much of the bridge is one for all strings (0: each note has its own).
const SHARED: f32 = 0.3;
/// How much of a string's sideways swing the bridge takes, against its swing
/// up and down.
const SIDEWAYS: f32 = 0.08;
/// The hammers (Chabassier, Chaigne and Joly 2013, table III: D#1, C2, F3,
/// C#5, G6; from C5 up lighter than theirs, whose shanks are weighed in: with
/// theirs the hammer lies on a treble string too long to ring what a Steinway
/// B rings), by the note: weight (kg), the felt's stiffness (N m^-p) and its
/// power, and how fast all of a note's strings give under a push (m/s a N,
/// one over twice their impedance).
const HEADS: [(f32, f32); 7] = [
    (27.0, 0.012),
    (36.0, 0.0102),
    (53.0, 0.009),
    (60.0, 0.0085),
    (73.0, 0.0036),
    (91.0, 0.0038),
    (108.0, 0.003),
];
/// (Harder than the table's but in the tenor, fitted to how bright a Steinway
/// B is struck hard, and at the top so that a soft stroke still speaks.)
const FELTS: [(f32, f32); 7] = [
    (27.0, 1.6e9),
    (36.0, 7.0e9),
    (53.0, 4.0e9),
    (73.0, 1.2e12),
    (91.0, 2.5e12),
    (96.0, 6.0e12),
    (108.0, 2.0e13),
];
const POWERS: [(f32, f32); 5] = [
    (27.0, 2.4),
    (36.0, 2.27),
    (53.0, 2.4),
    (73.0, 2.6),
    (91.0, 3.0),
];
const GIVES: [(f32, f32); 5] = [
    (27.0, 0.0425),
    (36.0, 0.0606),
    (53.0, 0.0725),
    (73.0, 0.0885),
    (91.0, 0.111),
];
/// A hammer's speed played as hard as can be (m/s), the longest it stays by
/// the strings (seconds), and how much the felt keeps of what squeezes it (s/m).
const SPEED: f32 = 4.5;
const LONGEST: f32 = 0.03;
/// How a hammer's speed goes with the loudness asked (a power).
const FORCE: f32 = 1.2;
/// How much softer the felt's outer layer is, which a soft stroke hardly gets
/// through (a power of the loudness, by the note; the small hard hammers of the
/// top have next to none).
const LAYER: [(f32, f32); 5] = [
    (48.0, 3.2),
    (60.0, 3.4),
    (73.0, 4.8),
    (81.0, 2.4),
    (91.0, 0.2),
];
/// How much stiffer the felt is than the table's, struck hard (fitted to how
/// bright the measured Steinway is then).
const VOICE: f32 = 2.2;
/// Where a wound string loses its top as it rings (Hz, by the note; none from
/// C5 up): its high partials are gone first.
const WOUND: [(f32, f32); 5] = [
    (21.0, 8_000.0),
    (36.0, 11_000.0),
    (48.0, 15_000.0),
    (60.0, 20_000.0),
    (72.0, 24_000.0),
];
const KEEPS: f32 = 0.12;
/// Where along the string the hammer lands, and how many times nearer the
/// end or the middle it can be set to.
const PLACE: (f32, f32) = (0.122, 2.2);
/// Seconds a damped string rings: the bass dampers, the top ones, and a
/// hand letting go of everything at once.
const DAMPED: (f32, f32) = (0.45, 0.15);
const HUSHED: f32 = 0.03;
/// The longest a staccato key stays down (seconds), and how much faster
/// its damper takes the note.
const STACCATO: (f32, f32) = (0.09, 0.6);
/// Under this a note is over and its strings are free.
const STILL: f32 = 1e-4;
/// The soundboard's modes: Hz, ring (seconds: broad, a Q of 4 low down
/// to 10 up where they crowd), and how strongly each is heard; the right
/// side's are this much higher.
const BOARD: [(f32, f32, f32); 10] = [
    (52.0, 0.17, 0.9),
    (88.0, 0.15, 1.0),
    (135.0, 0.11, 0.9),
    (205.0, 0.086, 0.8),
    (310.0, 0.064, 0.7),
    (460.0, 0.048, 0.6),
    (690.0, 0.032, 0.5),
    (1040.0, 0.021, 0.4),
    (1550.0, 0.014, 0.3),
    (2350.0, 0.0094, 0.25),
];
const BOARD_RIGHT: f32 = 1.035;
/// The wood itself, knocked by every hammer: resonances measured between the
/// partials of a Steinway B's top notes, the same from note to note (Hz,
/// seconds to 60 dB under, level), and over 650 Hz a thinned set of its kind.
const WOOD: [(f32, f32, f32); 26] = [
    (61.0, 0.67, 0.35),
    (76.0, 0.8, 0.90),
    (96.0, 0.76, 0.60),
    (113.0, 0.95, 0.64),
    (153.0, 0.54, 0.35),
    (176.0, 0.7, 0.32),
    (186.0, 0.58, 0.32),
    (216.0, 0.55, 0.48),
    (229.0, 0.75, 0.40),
    (246.0, 0.7, 0.36),
    (271.0, 0.48, 0.40),
    (303.0, 0.57, 0.88),
    (322.0, 0.45, 0.63),
    (349.0, 0.4, 0.94),
    (358.0, 0.38, 0.63),
    (407.0, 0.34, 1.23),
    (478.0, 0.38, 1.01),
    (513.0, 0.5, 1.13),
    (567.0, 0.4, 1.13),
    (621.0, 0.3, 1.26),
    (742.0, 0.28, 2.13),
    (893.0, 0.24, 2.13),
    (1_087.0, 0.2, 5.79),
    (1_342.0, 0.17, 6.24),
    (1_690.0, 0.14, 16.79),
    (2_130.0, 0.11, 16.79),
];
/// How hard the hammers knock the wood.
const WOODEN: f32 = 0.0100;
/// And by the note, against its strings: a small hammer knocks less.
const KNOCKS: [(f32, f32); 5] = [
    (36.0, 1.6),
    (60.0, 1.3),
    (72.0, 1.0),
    (84.0, 1.0),
    (96.0, 1.4),
];
/// How much of what a low string's stretching gives the bridge is heard: the
/// sums and differences of its partials (Bank and Chabassier's phantoms).
const PHANTOM: f32 = 0.02;
/// Seconds a string rings undamped, in the end and at first, while its
/// strings move together (a Steinway B, measured, by the note).
const RINGS: [(f32, f32); 8] = [
    (21.0, 45.0),
    (36.0, 32.0),
    (48.0, 20.0),
    (60.0, 17.0),
    (72.0, 14.0),
    (84.0, 9.0),
    (96.0, 6.5),
    (108.0, 2.5),
];
const PROMPT: [(f32, f32); 8] = [
    (21.0, 2.6),
    (36.0, 2.9),
    (48.0, 3.9),
    (60.0, 3.0),
    (72.0, 2.85),
    (84.0, 2.1),
    (96.0, 1.7),
    (108.0, 0.8),
];
/// Under what pitch the board hardly moves the air (Hz).
const AIR: f32 = 38.0;
/// A lid shut: where the sound's top is taken off (Hz), and how much of the
/// bridge's own sound is left.
const SHUT: (f32, f32) = (1_300.0, 0.6);
/// Cents a note is off its tuning and its strings off one another, worn out.
const WORN: (f32, f32) = (24.0, 9.0);
/// Seconds a string rings with felt laid over it.
const FELTED: f32 = 0.22;
/// The bridge's sound heard past the board's modes, and where its top
/// is taken off (Hz).
const DIRECT: (f32, f32) = (3.2, 6500.0);
/// How far the bass is to the left and the top to the right (-1..1).
const WIDTH: f32 = 0.3;
/// How loud each register is voiced.
const VOICED: [(f32, f32); 20] = [
    (24.0, 2.8),
    (29.0, 2.4),
    // (The last key of one string, and the first of two.)
    (35.0, 2.15),
    (36.0, 3.6),
    (40.0, 3.1),
    (44.0, 2.5),
    (48.0, 2.23),
    // (The last of two, and the first of three.)
    (53.0, 2.43),
    (54.0, 1.41),
    (57.0, 1.41),
    (60.0, 1.4),
    (66.0, 1.37),
    (72.0, 1.32),
    (78.0, 1.19),
    (84.0, 1.02),
    (96.0, 0.66),
    (101.0, 2.05),
    (102.0, 1.25),
    (106.0, 1.45),
    (108.0, 2.0),
];
/// The key's knock on the keybed: how loud played hardest, its corner
/// (Hz), how fast it dies (seconds).
const THUMP: (f32, f32, f32) = (4.5, 220.0, 0.012);
/// The whole instrument's loudness.
const GAIN: f32 = 0.0102;

/// What a key asked of [`Piano::play`] came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Not played: no key was touched.
    Refused,
    /// Struck: on a key another owner held down (`from_held`) or not.
    Took { from_held: bool },
}

/// How a key is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// A key pressed and let go: its damper falls when it comes up.
    Note,
    /// A key played with the sustain pedal down: the pedal is down while
    /// it is held, and no damper falls until the pedal comes up.
    Pedalled,
    /// With the soft pedal (una corda): the hammers shifted, quieter and
    /// darker.
    UnaCorda,
    /// A key let go at once.
    Staccato,
}

/// How a stroke is made: its hammer and the strings it meets, each as the
/// piano stands at its own value here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// How hard the felt is, times its own (0.25 to 4).
    pub hammer: f32,
    /// Where it lands: -1 nearer the end (thin), 1 nearer the middle (round).
    pub place: f32,
    /// How much felt is laid over the strings: 0 none, 1 all of it.
    pub mute: f32,
    /// How far a note's strings are tuned apart, times their own (0 to 8).
    pub spread: f32,
    /// -1 just tuned, 0 as it stands, 1 worn out.
    pub age: f32,
}

impl Blow {
    pub const PLAIN: Blow = Blow {
        hammer: 1.0,
        place: 0.0,
        mute: 0.0,
        spread: 1.0,
        age: 0.0,
    };

    fn held(self) -> Blow {
        let to = |x: f32, lo: f32, hi: f32, or: f32| {
            if x.is_finite() { x.clamp(lo, hi) } else { or }
        };
        Blow {
            hammer: to(self.hammer, 0.25, 4.0, 1.0),
            place: to(self.place, -1.0, 1.0, 0.0),
            mute: to(self.mute, 0.0, 1.0, 0.0),
            spread: to(self.spread, 0.0, 8.0, 1.0),
            age: to(self.age, -1.0, 1.0, 0.0),
        }
    }
}

/// What is set for the whole piano while it sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// The right pedal: 0 up, 1 down; between them the dampers brush.
    pub pedal: f32,
    /// How long strings ring, and how long under their dampers, times their
    /// own (0.05 to 2, 0.25 to 16).
    pub ring: f32,
    pub release: f32,
    /// How loud the wood is knocked, times its own (0 to 4).
    pub knock: f32,
    /// The lid: 0 shut, 1 open.
    pub lid: f32,
}

impl Stand {
    pub const PLAIN: Stand = Stand {
        pedal: 0.0,
        ring: 1.0,
        release: 1.0,
        knock: 1.0,
        lid: 1.0,
    };

    fn held(self) -> Stand {
        let to = |x: f32, lo: f32, hi: f32, or: f32| {
            if x.is_finite() { x.clamp(lo, hi) } else { or }
        };
        Stand {
            pedal: to(self.pedal, 0.0, 1.0, 0.0),
            ring: to(self.ring, 0.05, 2.0, 1.0),
            release: to(self.release, 0.25, 16.0, 1.0),
            knock: to(self.knock, 0.0, 4.0, 1.0),
            lid: to(self.lid, 0.0, 1.0, 1.0),
        }
    }
}

/// The hammer: a mass thrown at the strings on felt that stiffens as it is
/// squeezed. In metres, seconds and kilograms.
#[derive(Clone, Copy, Debug, Default)]
struct Hammer {
    /// How far the felt is squeezed, and how fast the hammer moves.
    squeeze: f32,
    speed: f32,
    mass: f32,
    stiff: f32,
    power: f32,
    /// How fast the strings give under a push.
    gives: f32,
    steps: u32,
    /// Samples it may yet be on the strings.
    left: u32,
}

impl Hammer {
    /// Its push this sample, as the wave it sends each way along the strings
    /// (m/s), the strings moving at `under` where it lies.
    fn push(&mut self, under: f32, rate: f32) -> f32 {
        if self.left == 0 {
            return 0.0;
        }
        self.left -= 1;
        let dt = 1.0 / (rate * self.steps as f32);
        let mut given = 0.0;
        let mut closing = 0.0;
        for _ in 0..self.steps {
            let force = if self.squeeze > 0.0 {
                // (What squeezes the felt fast meets more than what lets go.)
                let hold = (1.0 + KEEPS * closing).clamp(0.4, 1.8);
                self.stiff * self.squeeze.powf(self.power) * hold
            } else {
                0.0
            };
            let wave = force * self.gives;
            given += wave;
            self.speed -= force / self.mass * dt;
            closing = self.speed - under - wave;
            self.squeeze += closing * dt;
        }
        // (Thrown back off the strings: it is gone.)
        if self.squeeze <= 0.0 && self.speed <= 0.0 {
            self.left = 0;
        }
        let given = given / self.steps as f32;
        if given.is_finite() {
            given
        } else {
            self.left = 0;
            0.0
        }
    }

    fn on(&self) -> bool {
        self.left > 0
    }
}

/// A note: its strings, the hammer on them, its damper.
#[derive(Clone, Debug)]
struct Key {
    strings: [KsString; STRINGS],
    /// How many strings it has, how much of the hammer each takes, how
    /// much of each the board hears, and what of what they bring the
    /// bridge together it takes from each.
    count: usize,
    share: [f32; STRINGS],
    hear: [f32; STRINGS],
    /// (As its root: what two strings give each other is the product.)
    gives: f32,
    came: [f32; STRINGS],
    /// How loud the note is voiced for its place on the keys.
    loud: f32,
    /// How much of its hammer the wood takes.
    knocks: f32,
    /// The note (MIDI), its tuning (Hz) and how long its strings ring
    /// undamped and damped.
    note: f32,
    freq: [f32; STRINGS],
    rings: f32,
    damped: f32,
    /// The name it was played by, how long its key is yet down
    /// (samples), whether it holds the pedal, whether its damper is on
    /// its strings, and when it was struck.
    owner: Option<u64>,
    hold: u64,
    pedalled: bool,
    damper: f32,
    choked: bool,
    hammer: Hammer,
    /// Samples a wave takes to come back from the bridge to the hammer.
    round: usize,
    /// The hammer's push, kept to be taken off again as it comes back
    /// from the string's near end (the comb of the strike's place).
    comb: Ring<f32>,
    gap: usize,
    /// Samples yet that the hammer's push is on its way round.
    pushing: u32,
    /// Where it is heard (left, right gains).
    pan: (f32, f32),
    level: f32,
    /// Its note's own level (a factor) and how much brighter or darker its
    /// strings are than its place on the keys makes them (-1 .. 1).
    gain: f32,
    tilt: f32,
    /// What of it lies under the tilt's corner.
    dark: f32,
}

impl Key {
    fn new(rate: f32, seed: u32) -> Key {
        let lowest = hz(RANGE.0 - 1.0);
        Key {
            strings: std::array::from_fn(|j| {
                KsString::new(rate, lowest, 440.0, 1.0, 0.85, seed ^ (j as u32 * 7919 + 1))
            }),
            count: 0,
            share: [0.0; STRINGS],
            hear: [1.0; STRINGS],
            loud: 1.0,
            knocks: 1.0,
            gives: 0.0,
            came: [0.0; STRINGS],
            note: 0.0,
            freq: [440.0; STRINGS],
            rings: 1.0,
            damped: 1.0,
            owner: None,
            hold: 0,
            pedalled: false,
            damper: 1.0,
            choked: false,
            hammer: Hammer::default(),
            round: 1,
            comb: Ring::new(COMB),
            gap: 1,
            pushing: 0,
            pan: (1.0, 1.0),
            level: 0.0,
            gain: 1.0,
            tilt: 0.0,
            dark: 0.0,
        }
    }

    fn sounds(&self) -> bool {
        self.count > 0 && (self.hammer.on() || self.pushing > 0 || self.level > STILL)
    }

    /// The damper lies on the strings as far as `on` (0 lifted, 1 down).
    fn damp(&mut self, on: f32, stand: &Stand) {
        if on == self.damper {
            return;
        }
        self.damper = on;
        self.sets(stand);
    }

    /// Its strings ring as its damper and the piano's setting let them.
    fn sets(&mut self, stand: &Stand) {
        let free = self.rings * stand.ring;
        let shut = (self.damped * stand.release).min(free);
        // (Felt that only brushes takes little: the last of the way is most.)
        let on = self.damper * self.damper;
        let t60 = (free.ln() * (1.0 - on) + shut.ln() * on).exp();
        for string in self.strings.iter_mut().take(self.count) {
            string.damp(t60);
        }
    }
}

/// A concert grand piano ([`crate::piano`]). Stereo; allocates only in
/// [`Piano::new`].
#[derive(Clone, Debug)]
pub struct Piano {
    rate: f32,
    keys: Vec<Key>,
    /// How it is set, and how far the pedal is down now (by hand or by a
    /// pedalled note).
    stand: Stand,
    down: f32,
    sympathy: Vec<KsString>,
    sympathy_freq: [f32; SYMPATHY],
    sympathy_gives: [f32; SYMPATHY],
    sympathy_came: [f32; SYMPATHY],
    sympathy_loud: [f32; SYMPATHY],
    sympathy_damper: f32,
    sympathy_level: f32,
    wood: Modal<26>,
    knock: f32,
    lid: f32,
    glide: f32,
    air: [f32; 2],
    airy: f32,
    tilts: f32,
    board: (Modal<10>, Modal<10>),
    top: [(f32, f32); 2],
    direct: f32,
    shut: f32,
    steady: [f32; 2],
    slow: f32,
    thump: f32,
    thump_falls: f32,
    thump_lp: (f32, f32),
    thump_pole: f32,
    noise: White,
}

impl Piano {
    pub fn new(rate: f32, seed: u32) -> Piano {
        Piano::keyed(rate, seed, NOTES)
    }

    /// One with `keys` keys to play notes on (1 to [`KEYS`]): as many
    /// notes as ring at once, a note struck again on its own strings.
    pub fn keyed(rate: f32, seed: u32, keys: usize) -> Piano {
        let rate = crate::tube::rate(rate);
        let keys = (0..keys.clamp(1, KEYS) as u32)
            .map(|k| Key::new(rate, seed.wrapping_add(k.wrapping_mul(2_654_435_761))))
            .collect();
        let mut sympathy_freq = [0.0; SYMPATHY];
        let mut sympathy_gives = [0.0; SYMPATHY];
        let mut sympathy_loud = [0.0; SYMPATHY];
        let mut sympathy = Vec::with_capacity(SYMPATHY);
        let tied = sympathy_freq
            .iter_mut()
            .zip(&mut sympathy_gives)
            .zip(&mut sympathy_loud);
        for (k, ((f, gives), loud)) in tied.enumerate() {
            let note = SYMPATHY_LOW + k as f32;
            *f = hz(stretched(note));
            let rings = along(&RINGS, note) as f32;
            let mut s = KsString::new(rate, *f * 0.9, *f, rings, bright(note), seed ^ 0x51ab_0000);
            s.stiffen(stiffness(note));
            s.damp(DAMPED.0);
            *gives = LOOSE * bridge(note, *f, 1);
            *loud = voiced(note);
            sympathy.push(s);
        }
        let modes = |by: f32| {
            BOARD.map(|(f, t60, gain)| {
                let keeps = 0.001f32.powf(1.0 / (t60.max(1e-3) * rate));
                (f * by, t60, gain * (1.0 - keeps))
            })
        };
        Piano {
            rate,
            keys,
            stand: Stand::PLAIN,
            down: 0.0,
            sympathy,
            sympathy_freq,
            sympathy_gives,
            sympathy_came: [0.0; SYMPATHY],
            sympathy_loud,
            sympathy_damper: 1.0,
            sympathy_level: 0.0,
            wood: Modal::new(rate, WOOD),
            knock: 1.0,
            lid: 1.0,
            glide: crate::smooth::coef(rate, 0.02),
            air: [0.0; 2],
            airy: pole(rate, AIR),
            tilts: pole(rate, 800.0),
            board: (
                Modal::new(rate, modes(1.0)),
                Modal::new(rate, modes(BOARD_RIGHT)),
            ),
            top: [(0.0, 0.0); 2],
            direct: pole(rate, DIRECT.1),
            shut: pole(rate, SHUT.0),
            steady: [0.0; 2],
            slow: pole(rate, AIR),
            thump: 0.0,
            thump_falls: (-1.0 / (THUMP.2 * rate)).exp(),
            thump_lp: (0.0, 0.0),
            thump_pole: pole(rate, THUMP.1),
            noise: White::new(seed ^ 0x7b3d_91e5),
        }
    }

    /// A key at `hz` (none outside [`RANGE`]), `vel` 0..1, held down
    /// `hold` samples, played as `touch` says, for `owner` (whoever plays
    /// it: the key is theirs, let go by them, [`Piano::let_go`]). Struck
    /// again while it sounds, it is the same strings (and now `owner`'s).
    /// What happened: refused (a pitch off the keys, a velocity of
    /// nothing: no key is touched), or struck, taking a key another owner
    /// held down or not.
    pub fn play(
        &mut self,
        touch: Touch,
        hz: f32,
        vel: f32,
        hold: u64,
        owner: Option<u64>,
    ) -> Pressed {
        self.play_with(touch, hz, vel, hold, owner, Blow::PLAIN)
    }

    /// The same with a stroke of its own ([`Blow`]).
    pub fn play_with(
        &mut self,
        touch: Touch,
        hz: f32,
        vel: f32,
        hold: u64,
        owner: Option<u64>,
        blow: Blow,
    ) -> Pressed {
        let blow = blow.held();
        let stand = self.stand;
        let note = 69.0 + 12.0 * (hz / 440.0).log2();
        if !(note.is_finite() && (RANGE.0 - 0.01..=RANGE.1 + 0.01).contains(&note)) {
            return Pressed::Refused;
        }
        let vel = crate::unit(vel);
        if vel <= 0.0 {
            return Pressed::Refused;
        }
        let rate = self.rate;
        let Some(k) = self.key_for(note) else {
            return Pressed::Refused;
        };
        let Some(key) = self.keys.get_mut(k) else {
            return Pressed::Refused;
        };
        let same = key.count > 0 && (key.note - note).abs() < 0.01;
        // (A key another note holds down, taken for this one.)
        let took = !same && key.hold > 0 && key.sounds();
        if !same {
            for string in &mut key.strings {
                string.silence();
            }
            key.comb.clear();
            key.level = 0.0;
        }
        // (A one-string note's two are its one string's two ways.)
        let count = if note < TRICHORD { 2 } else { 3 };
        let one = note < BICHORD;
        // Each string a little off the others, its own way for its note.
        let id = (note * 8.0).round() as i32 as u32;
        let worn = blow.age.max(0.0);
        let astray =
            (1.5 * (1.0 + blow.age.min(0.0)) + WORN.0 * worn * worn) * (2.0 * own(id, 1, 23) - 1.0);
        let f = crate::hz(stretched(note) + astray / 100.0);
        let apart = blow.spread * (1.0 + 0.7 * blow.age.min(0.0));
        let spread = match one {
            true => 0.3,
            false => 0.15 + 0.4 * own(id, 0, 11),
        } * apart
            + WORN.1 * worn * own(id, 2, 11);
        let open = along(&RINGS, note) as f32;
        let rings = (open.ln() * (1.0 - blow.mute) + FELTED.min(open).ln() * blow.mute).exp();
        let b = stiffness(note);
        let bright = (bright(note) - 0.35 * blow.mute).max(0.4);
        for j in 0..count {
            let place = j as f32 - 0.5 * (count as f32 - 1.0);
            let cents = place * spread / (count as f32 - 1.0).max(1.0)
                + 0.08 * apart * (own(id, j as u32, 5) - 0.5);
            let freq = f * (cents / 1200.0).exp2();
            if let (Some(string), Some(slot)) = (key.strings.get_mut(j), key.freq.get_mut(j)) {
                *slot = freq;
                string.set_bright(bright);
                string.palm((note < 72.0).then(|| along(&WOUND, note) as f32));
                if !same {
                    string.stiffen(b);
                }
                string.tune(freq, rings);
            }
        }
        // (A string this note has not, left from another, is still.)
        for string in key.strings.iter_mut().skip(count) {
            string.silence();
        }
        key.count = count;
        key.gives = bridge(note, f, if one { 1 } else { count });
        key.note = note;
        key.rings = rings;
        key.loud = voiced(note);
        key.knocks = along(&KNOCKS, note) as f32;
        let at = ((note - RANGE.0) / (UNDAMPED - RANGE.0)).clamp(0.0, 1.0);
        let staccato = touch == Touch::Staccato;
        key.damped =
            (DAMPED.0 + (DAMPED.1 - DAMPED.0) * at) * if staccato { STACCATO.1 } else { 1.0 };
        key.damper = 0.0;
        key.choked = false;
        key.sets(&stand);
        // The hammer: shifted by the soft pedal onto softer felt, and off a
        // three-string note's first string.
        let soft = touch == Touch::UnaCorda;
        let hard = blow.hammer * (1.0 + 0.6 * worn) * if soft { 0.6 } else { 1.0 };
        key.hammer = Hammer {
            squeeze: 0.0,
            speed: SPEED * vel.powf(FORCE) * if soft { 0.8 } else { 1.0 },
            mass: along(&HEADS, note) as f32,
            // (How long it lies on the strings goes with the felt's
            // stiffness to about a third: a third as long is as hard again.)
            stiff: along(&FELTS, note) as f32
                * VOICE
                * hard.powi(3)
                * vel.powf(along(&LAYER, note) as f32),
            power: along(&POWERS, note) as f32,
            gives: along(&GIVES, note) as f32,
            steps: ((16.0 + 8.0 * hard) * 48_000.0 / rate)
                .ceil()
                .clamp(4.0, 64.0) as u32,
            left: (LONGEST * rate) as u32,
        };
        // (The board hears a string's swing across it less than its
        // swing up and down.)
        // (Nor two strings of a note alike: were they, what they do against
        // each other, which rings on, would never be heard.)
        key.hear = match (one, count) {
            (true, _) => [1.0, 1.0, 0.0],
            (_, 2) => [1.25, 0.35, 0.0],
            _ => [1.6, 0.3, 1.1],
        };
        key.share = match (one, count, soft) {
            (true, ..) => [1.0, 0.95, 0.0],
            (false, 2, false) => [1.0, 0.4, 0.0],
            (false, 2, true) => [0.3, 0.72, 0.0],
            (false, _, false) => [1.0, 0.15, 0.55],
            (false, _, true) => [0.0, 0.76, 0.88],
        };
        // (An eighth of the way along, nearer the end at the top.)
        let top = ((note - 84.0) / 24.0).clamp(0.0, 1.0);
        let place = (PLACE.0 - 0.04 * top) * PLACE.1.powf(blow.place);
        key.gap = ((place * rate / f).round() as usize).clamp(1, COMB - 1);
        key.round = ((rate / f).round() as usize).saturating_sub(key.gap + 1);
        // (Until it has come round the string once, its strings read
        // silent: it sounds.)
        key.pushing = key.hammer.left + key.gap as u32 + (rate / f) as u32;
        let hold = match staccato {
            true => hold.min((STACCATO.0 * rate) as u64),
            false => hold,
        };
        (key.hold, key.owner) = (hold.max(1), owner);
        (key.gain, key.tilt) = (1.0, 0.0);
        key.pedalled = touch == Touch::Pedalled;
        let pan = ((note - 64.0) / 44.0).clamp(-1.0, 1.0) * WIDTH;
        let (l, r) = equal_power(pan);
        key.pan = (l * std::f32::consts::SQRT_2, r * std::f32::consts::SQRT_2);
        key.level = key.level.max(STILL * 2.0);
        // The key on its bed: a hard stroke knocks.
        self.thump += THUMP.0 * vel * vel * vel;
        Pressed::Took { from_held: took }
    }

    /// Every key held down by an owner, given its owner's own level (a
    /// factor) and brightness (-1 darker .. 1 brighter than its place on
    /// the keys makes it) for this sample.
    pub fn express(&mut self, mut of: impl FnMut(u64) -> (f32, f32)) {
        for k in self.keys.iter_mut().filter(|k| k.hold > 0) {
            if let Some(owner) = k.owner {
                let (gain, tilt) = of(owner);
                Self::shade(k, gain, tilt);
            }
        }
    }

    /// `owner`'s key (if it still has one) given that level and brightness.
    pub fn express_one(&mut self, owner: u64, gain: f32, tilt: f32) {
        if let Some(k) = self
            .keys
            .iter_mut()
            .find(|k| k.owner == Some(owner) && k.hold > 0)
        {
            Self::shade(k, gain, tilt);
        }
    }

    fn shade(k: &mut Key, gain: f32, tilt: f32) {
        k.gain = if gain.is_finite() { gain.max(0.0) } else { 1.0 };
        let tilt = if tilt.is_finite() {
            tilt.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        k.tilt = tilt;
    }

    /// The key a note is played on: the one that sounds that note (its
    /// strings), else one that is silent, else the quietest whose key is
    /// up, else the quietest.
    fn key_for(&self, note: f32) -> Option<usize> {
        let keys = || self.keys.iter().enumerate();
        let same = keys().find(|(_, k)| k.count > 0 && (k.note - note).abs() < 0.01 && k.sounds());
        let free = || keys().find(|(_, k)| !k.sounds() && !(k.pedalled && k.hold > 0));
        let quiet = |a: &(usize, &Key), b: &(usize, &Key)| a.1.level.total_cmp(&b.1.level);
        let up = || keys().filter(|(_, k)| k.hold == 0).min_by(quiet);
        let any = || keys().min_by(quiet);
        same.or_else(free).or_else(up).or_else(any).map(|(k, _)| k)
    }

    /// Whether `owner` still has a key held down.
    pub fn holds(&self, owner: u64) -> bool {
        self.keys
            .iter()
            .any(|k| k.owner == Some(owner) && k.hold > 0)
    }

    /// Whether any key is held down by an owner.
    pub fn held(&self) -> bool {
        self.keys.iter().any(|k| k.owner.is_some() && k.hold > 0)
    }

    /// `owner`'s key comes up (if it still has one: a key taken by another
    /// owner, or struck again by one, is theirs). Whether one did.
    pub fn let_go(&mut self, owner: u64) -> bool {
        let named = |k: &&mut Key| k.owner == Some(owner) && k.hold > 0;
        match self.keys.iter_mut().find(named) {
            Some(k) => {
                k.hold = 0;
                true
            }
            None => false,
        }
    }

    /// The sustain pedal: 0 up, 1 down, between them the dampers brush the
    /// strings; a pedalled note ([`Touch::Pedalled`]) holds it down too while
    /// its key is.
    pub fn pedal(&mut self, down: f32) {
        self.stand(Stand {
            pedal: down,
            ..self.stand
        });
    }

    /// Sets the whole piano, sounding or not.
    pub fn stand(&mut self, stand: Stand) {
        let stand = stand.held();
        let was = std::mem::replace(&mut self.stand, stand);
        if (was.ring, was.release) != (stand.ring, stand.release) {
            for key in self.keys.iter_mut().filter(|k| k.count > 0 && !k.choked) {
                key.sets(&stand);
            }
            // (Set again where they are heard next.)
            self.sympathy_damper = -1.0;
        }
    }

    /// Every key and the pedal let go, and every string damped at once.
    pub fn choke(&mut self) {
        self.stand.pedal = 0.0;
        self.down = 0.0;
        self.thump = 0.0;
        for k in &mut self.keys {
            k.hold = 0;
            k.pedalled = false;
            k.pushing = 0;
            k.hammer.left = 0;
            k.comb.clear();
            k.damper = 1.0;
            k.choked = true;
            for s in k.strings.iter_mut().take(k.count) {
                s.damp(HUSHED);
            }
        }
        for s in &mut self.sympathy {
            s.damp(HUSHED);
        }
        self.sympathy_damper = 1.0;
        self.wood.silence();
    }

    /// How loud it rings now (its strings' peak).
    pub fn level(&self) -> f32 {
        let keys = (self.keys.iter().filter(|k| k.count > 0))
            .map(|k| k.level)
            .fold(0.0, f32::max);
        keys.max(self.sympathy_level)
    }

    /// One sample: left and right.
    pub fn run(&mut self) -> (f32, f32) {
        let pedalled = self.keys.iter().any(|k| k.pedalled && k.hold > 0);
        let down = if pedalled { 1.0 } else { self.stand.pedal };
        self.down = down;
        let (mut left, mut right) = (0.0f32, 0.0f32);
        // What every string brings the bridge.
        let mut bridge = 0.0f32;
        let mut struck = 0u32;
        for key in &mut self.keys {
            // (A key gone silent stops rendering, but a pedalled key keeps
            // holding the sustain pedal until its written hold expires.)
            if !key.sounds() {
                key.count = 0;
                key.choked = false;
                if key.pedalled && key.hold > 0 {
                    key.hold -= 1;
                } else {
                    (key.hold, key.pedalled) = (0, false);
                }
                continue;
            }
            // The key: down, or up with its damper on its strings unless
            // the pedal lifts it (or the note has none). A choked key stays
            // hushed even above UNDAMPED.
            if key.hold > 0 {
                key.hold -= 1;
            }
            if !key.choked {
                let free = key.hold > 0 || key.note >= UNDAMPED;
                key.damp(if free { 0.0 } else { 1.0 - down }, &self.stand);
            }
            let at = key.note - SYMPATHY_LOW;
            if (0.0..SYMPATHY as f32 - 0.5).contains(&at) {
                struck |= 1 << at.round() as u32;
            }
            let mut sum = 0.0;
            // (A one-string note's sideways swing hardly moves the bridge:
            // it has its own small loss there, and rings on when the other is
            // gone.)
            let tied = if key.note < BICHORD { 1 } else { key.count };
            for (k, (s, came)) in key.strings.iter_mut().zip(&mut key.came).enumerate() {
                if k < key.count {
                    *came = s.arrive();
                    sum += if k < tied { *came } else { 0.0 };
                }
            }
            bridge += key.gives * sum;
        }
        // The pedal's strings: free while it is down (but for those a key
        // has struck: they are that key's).
        let damper = 1.0 - down;
        if damper != self.sympathy_damper {
            self.sympathy_damper = damper;
            let on = damper * damper;
            for (k, s) in self.sympathy.iter_mut().enumerate() {
                let rings = along(&RINGS, SYMPATHY_LOW + k as f32) as f32 * self.stand.ring;
                let shut = DAMPED.0 * self.stand.release;
                s.damp((rings.ln() * (1.0 - on) + shut.min(rings).ln() * on).exp());
            }
        }
        let answers = down > 0.0 || self.sympathy_level > STILL;
        if answers {
            let all = self.sympathy.iter_mut().zip(&mut self.sympathy_came);
            for ((s, came), gives) in all.zip(self.sympathy_gives) {
                *came = s.arrive();
                bridge += gives * *came;
            }
        }
        // (What a free string answers is turned over against what drives it, and
        // it is heard from another place of the board: taken as adding.)
        // And what it gives each back: less what they bring it together.
        let mut knock = 0.0;
        for key in self.keys.iter_mut().filter(|k| k.count > 0) {
            let count = key.count;
            let (mut sum, mut heard, mut under) = (0.0, 0.0, 0.0);
            let tied = if key.note < BICHORD { 1 } else { count };
            let strings = key.strings.iter().zip(key.came).zip(key.hear);
            for (k, ((s, came), hear)) in strings.take(count).enumerate() {
                sum += if k < tied { came } else { 0.0 };
                heard += hear * came;
                under += came - s.sent(key.round);
            }
            // The hammer's push, less itself come back from the near end.
            let back = key.comb.back(key.gap.saturating_sub(1));
            let under = under / count as f32 - back;
            let push = key.hammer.push(under, self.rate);
            key.comb.push(push);
            key.pushing = key.pushing.saturating_sub(1);
            knock += push * key.gain * key.knocks;
            let input = push - back;
            let takes = key.gives * ((1.0 - SHARED) * key.gives * sum + SHARED * bridge);
            let mut level = 0.0f32;
            let strings = key.strings.iter_mut().zip(key.share).zip(key.came);
            for (k, ((s, share), came)) in strings.take(count).enumerate() {
                let lost = if k < tied {
                    takes
                } else {
                    SIDEWAYS * key.gives * key.gives * came
                };
                s.leave(share * input - lost);
                level = level.max(s.level());
            }
            key.level = level;
            // (A low string stretches as it swings, and pulls the bridge by
            // the square of its swing.)
            let heard = if key.note < 60.0 {
                heard + PHANTOM * heard * heard
            } else {
                heard
            };
            // (Darker or brighter, as its note asks: what lies over 800 Hz.)
            key.dark += self.tilts * (heard - key.dark);
            let heard = if key.tilt == 0.0 {
                heard
            } else {
                key.dark + (1.0 + key.tilt) * (heard - key.dark)
            };
            left += key.pan.0 * heard * key.gain * key.loud;
            right += key.pan.1 * heard * key.gain * key.loud;
        }
        let mut sympathy = 0.0;
        if answers {
            let mut level = 0.0f32;
            let all = self.sympathy.iter_mut().zip(self.sympathy_came);
            let voiced = self.sympathy_gives.into_iter().zip(self.sympathy_loud);
            for (k, ((s, came), (gives, loud))) in all.zip(voiced).enumerate() {
                let its = struck & (1 << k) == 0;
                let brought = (1.0 - SHARED) * gives * came + SHARED * bridge;
                s.leave(if its { -gives * brought } else { -0.02 * came });
                sympathy += if its { loud * came } else { 0.0 };
                level = level.max(s.level());
            }
            self.sympathy_level = level;
        }
        // The key on its bed: a moment of low noise into the board.
        let mut thump = 0.0;
        if self.thump > 1e-6 {
            let n = self.noise.sample() * self.thump;
            self.thump_lp.0 += self.thump_pole * (n - self.thump_lp.0);
            self.thump_lp.1 += self.thump_pole * (self.thump_lp.0 - self.thump_lp.1);
            thump = self.thump_lp.1;
            self.thump *= self.thump_falls;
        } else {
            (self.thump, self.thump_lp) = (0.0, (0.0, 0.0));
        }
        let board = [
            left - SYMPATHY_OUT * sympathy + thump,
            right - SYMPATHY_OUT * sympathy + thump,
        ];
        self.knock += self.glide * (self.stand.knock - self.knock);
        self.lid += self.glide * (self.stand.lid - self.lid);
        let wood = WOODEN * self.knock * self.wood.run(knock);
        let shut = 1.0 - self.lid;
        let direct = DIRECT.0 * (1.0 - (1.0 - SHUT.1) * shut);
        let edge = self.direct + (self.shut - self.direct) * shut;
        let heard = [self.board.0.run(board[0]), self.board.1.run(board[1])];
        let mut out = [0.0f32; 2];
        for (((o, b), h), (top, steady)) in out
            .iter_mut()
            .zip(board)
            .zip(heard)
            .zip(self.top.iter_mut().zip(self.steady.iter_mut()))
        {
            top.0 += edge * (b - top.0);
            top.1 += edge * (top.0 - top.1);
            if top.0.abs() < 1e-20 && top.1.abs() < 1e-20 {
                *top = (0.0, 0.0);
            }
            let moved = direct * top.1 + h + wood;
            *steady += self.slow * (moved - *steady);
            *o = moved - *steady;
        }
        // (A board this size hardly moves the air at its lowest notes.)
        for (o, air) in out.iter_mut().zip(&mut self.air) {
            *air += self.airy * (*o - *air);
            *o = GAIN * (*o - *air);
        }
        let [l, r] = out;
        if !(l.is_finite() && r.is_finite()) {
            self.choke();
            for k in &mut self.keys {
                for s in &mut k.strings {
                    s.silence();
                }
                k.count = 0;
                k.level = 0.0;
            }
            for s in &mut self.sympathy {
                s.silence();
            }
            self.sympathy_level = 0.0;
            self.thump_lp = (0.0, 0.0);
            self.top = [(0.0, 0.0); 2];
            (self.steady, self.air) = ([0.0; 2], [0.0; 2]);
            self.wood.silence();
            self.board.0.silence();
            self.board.1.silence();
            return (0.0, 0.0);
        }
        (l, r)
    }
}

/// A note (MIDI) as a piano is tuned: stretched, the bass flat and the
/// top sharp (Railsback), in MIDI.
pub fn stretched(note: f32) -> f32 {
    let cents = match note < 60.0 {
        true => -18.0 * ((60.0 - note) / 39.0).powi(2),
        false => 22.0 * ((note - 60.0) / 48.0).powi(2),
    };
    note + cents / 100.0
}

/// The inharmonicity B of a note's strings: about 1.5e-4 through the
/// wound bass and the tenor, doubling every nine semitones above C3, to
/// 1e-2 at the top.
pub fn stiffness(note: f32) -> f32 {
    let b = match note < 48.0 {
        true => 1.5e-4 * (1.0 + 0.5 * (48.0 - note) / 27.0),
        false => 1.5e-4 * ((note - 48.0) / 9.0).exp2(),
    };
    b.clamp(1e-4, 1e-2)
}

/// The root of what the bridge takes a pass of what `count` strings of a note
/// at `f` Hz bring it together, from each: what makes its first sound fall
/// faster ([`PROMPT`]) than its last ([`RINGS`]).
fn bridge(note: f32, f: f32, count: usize) -> f32 {
    let pass = |t60: f64| 0.001f64.powf(1.0 / (t60 * f64::from(f.max(1.0))));
    let takes = pass(along(&RINGS, note)) - pass(along(&PROMPT, note));
    (takes.max(0.0) / count.max(1) as f64).sqrt() as f32
}

/// How bright a note's strings are (their loss over their partials).
fn bright(note: f32) -> f32 {
    0.86 + 0.1 * ((note - RANGE.0) / (RANGE.1 - RANGE.0)).clamp(0.0, 1.0)
}

/// How loud a note is voiced, for its place on the keys: as a voicer evens a
/// grand, the short-lived top and the bass (whose strength is low, where it is
/// heard least) brought up to the middle.
fn voiced(note: f32) -> f32 {
    along(&VOICED, note) as f32
}
crate::restore_fields!(Piano {
    rate,
    keys,
    stand,
    down,
    sympathy,
    sympathy_freq,
    sympathy_gives,
    sympathy_came,
    sympathy_loud,
    sympathy_damper,
    sympathy_level,
    wood,
    knock,
    lid,
    glide,
    air,
    airy,
    tilts,
    board,
    top,
    direct,
    shut,
    steady,
    slow,
    thump,
    thump_falls,
    thump_lp,
    thump_pole,
    noise
});
crate::restore_fields!(Key {
    strings,
    count,
    share,
    hear,
    gives,
    came,
    loud,
    knocks,
    note,
    freq,
    rings,
    damped,
    owner,
    hold,
    pedalled,
    damper,
    choked,
    hammer,
    round,
    comb,
    gap,
    pushing,
    pan,
    level,
    gain,
    tilt,
    dark
});
crate::restore_copy!(Hammer, Stand);
