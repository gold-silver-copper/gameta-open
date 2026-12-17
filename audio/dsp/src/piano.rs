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
/// reflection from the near end: an eighth of A0's string at 96 kHz.
const COMB: usize = 512;
/// The strings the pedal frees to answer the board: one a pitch from
/// C3, how much of the board drives them, how long they ring, and how
/// much of them is heard.
const SYMPATHY: usize = 12;
const SYMPATHY_LOW: f32 = 48.0;
const SYMPATHY_IN: f32 = 0.0025;
const SYMPATHY_RING: f32 = 7.0;
const SYMPATHY_OUT: f32 = 1.0;
/// Seconds a damped string rings: the bass dampers, the top ones, and a
/// hand letting go of everything at once.
const DAMPED: (f32, f32) = (0.45, 0.15);
const HUSHED: f32 = 0.03;
/// The longest a staccato key stays down (seconds), and how much faster
/// its damper takes the note.
const STACCATO: (f32, f32) = (0.09, 0.6);
/// Under this a note is over and its strings are free.
const STILL: f32 = 2e-5;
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
/// The bridge's sound heard past the board's modes, and where its top
/// is taken off (Hz).
const DIRECT: (f32, f32) = (0.55, 5500.0);
/// How far the bass is to the left and the top to the right (-1..1).
const WIDTH: f32 = 0.3;
/// The key's knock on the keybed: how loud played hardest, its corner
/// (Hz), how fast it dies (seconds).
const THUMP: (f32, f32, f32) = (0.3, 220.0, 0.012);
/// The whole instrument's loudness.
const GAIN: f32 = 0.35;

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

/// The hammer: thrown at the strings, on felt that stiffens as it is
/// squeezed. Everything in samples, a hammer of mass 1.
#[derive(Clone, Copy, Debug, Default)]
struct Hammer {
    /// How far the felt is squeezed, and how fast the hammer moves.
    squeeze: f32,
    speed: f32,
    /// The felt's stiffness and its power, and how much of the push the
    /// strings take away (how fast they give under it).
    stiff: f32,
    power: f32,
    gives: f32,
    /// What its push is to the strings.
    scale: f32,
    /// Samples it may yet be on the strings.
    left: u32,
}

impl Hammer {
    /// Thrown at `vel` (0..1), its felt such that a stroke at full speed
    /// on a wall would be on it for `contact` samples.
    fn throw(&mut self, vel: f32, contact: f32, power: f32) {
        let contact = contact.max(4.0);
        // (On a wall: squeezed to 1 / 2.6 at full speed, and on it for
        // about 2.6 times that over its speed.)
        let peak = 1.0f32 / 2.6;
        let speed = 1.0 / contact;
        *self = Hammer {
            squeeze: 0.0,
            speed: speed * vel,
            stiff: (power + 1.0) * speed * speed / (2.0 * peak.powf(power + 1.0)),
            power,
            gives: 0.12 * contact,
            // (About 1 at its peak, at full speed, whatever its felt.)
            scale: 0.25 * contact * contact,
            left: (8.0 * contact) as u32,
        };
    }

    /// Its push this sample.
    fn push(&mut self) -> f32 {
        if self.left == 0 {
            return 0.0;
        }
        self.left -= 1;
        let force = match self.squeeze > 0.0 {
            true => self.stiff * self.squeeze.powf(self.power),
            false => 0.0,
        };
        self.speed -= force;
        self.squeeze += self.speed - self.gives * force;
        // (Thrown back off the strings: it is gone.)
        if self.squeeze <= 0.0 && self.speed <= 0.0 {
            self.left = 0;
        }
        if force.is_finite() {
            force * self.scale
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
#[derive(Clone)]
struct Key {
    strings: [KsString; STRINGS],
    /// How many strings it has, how much of the hammer each takes, how
    /// much of each the board hears, and what of what they bring the
    /// bridge together it takes from each.
    count: usize,
    share: [f32; STRINGS],
    hear: [f32; STRINGS],
    gives: f32,
    /// How loud the note is voiced for its place on the keys.
    loud: f32,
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
    damper: bool,
    choked: bool,
    hammer: Hammer,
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
            gives: 0.0,
            note: 0.0,
            freq: [440.0; STRINGS],
            rings: 1.0,
            damped: 1.0,
            owner: None,
            hold: 0,
            pedalled: false,
            damper: true,
            choked: false,
            hammer: Hammer::default(),
            comb: Ring::new(COMB),
            gap: 1,
            pushing: 0,
            pan: (1.0, 1.0),
            level: 0.0,
            gain: 1.0,
            tilt: 0.0,
        }
    }

    fn sounds(&self) -> bool {
        self.count > 0 && (self.hammer.on() || self.pushing > 0 || self.level > STILL)
    }

    /// The damper comes down on the strings (`on`) or is lifted.
    fn damp(&mut self, on: bool) {
        if on == self.damper {
            return;
        }
        self.damper = on;
        for (string, freq) in self.strings.iter_mut().zip(self.freq).take(self.count) {
            match on {
                true => string.damp(self.damped),
                false => string.tune(freq, self.rings),
            }
        }
    }
}

/// A concert grand piano ([`crate::piano`]). Stereo; allocates only in
/// [`Piano::new`].
#[derive(Clone)]
pub struct Piano {
    rate: f32,
    keys: Vec<Key>,
    /// The pedal held down by hand ([`Piano::pedal`]), and whether it is
    /// down now (by hand or by a pedalled note).
    held: bool,
    down: bool,
    sympathy: Vec<KsString>,
    sympathy_freq: [f32; SYMPATHY],
    sympathy_rings: bool,
    sympathy_level: f32,
    board: (Modal<10>, Modal<10>),
    top: [(f32, f32); 2],
    direct: f32,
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
        let mut sympathy = Vec::with_capacity(SYMPATHY);
        for (k, f) in sympathy_freq.iter_mut().enumerate() {
            let note = SYMPATHY_LOW + k as f32;
            *f = hz(stretched(note));
            let mut s = KsString::new(rate, *f * 0.9, *f, 0.2, bright(note), seed ^ 0x51ab_0000);
            s.stiffen(stiffness(note));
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
            held: false,
            down: false,
            sympathy,
            sympathy_freq,
            sympathy_rings: false,
            sympathy_level: 0.0,
            board: (
                Modal::new(rate, modes(1.0)),
                Modal::new(rate, modes(BOARD_RIGHT)),
            ),
            top: [(0.0, 0.0); 2],
            direct: pole(rate, DIRECT.1),
            steady: [0.0; 2],
            slow: pole(rate, 20.0),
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
        let f = crate::hz(stretched(note));
        // Each string a little off the others, its own way for its note.
        let id = (note * 8.0).round() as i32 as u32;
        let spread = match one {
            true => 0.3,
            false => 0.4 + 1.2 * own(id, 0, 11),
        };
        let rings = rings(f);
        let prompt = (0.25 * rings).clamp(0.6, 3.0);
        let pass = |t60: f32| 0.001f32.powf(1.0 / (t60.max(0.01) * f));
        let b = stiffness(note);
        let bright = bright(note);
        for j in 0..count {
            let place = j as f32 - 0.5 * (count as f32 - 1.0);
            let cents = place * spread / (count as f32 - 1.0).max(1.0)
                + 0.15 * (own(id, j as u32, 5) - 0.5);
            let freq = f * (cents / 1200.0).exp2();
            if let (Some(string), Some(slot)) = (key.strings.get_mut(j), key.freq.get_mut(j)) {
                *slot = freq;
                if !same {
                    string.set_bright(bright);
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
        key.gives = (pass(rings) - pass(prompt)).max(0.0) / count as f32;
        key.note = note;
        key.rings = rings;
        key.loud = voiced(note);
        let at = ((note - RANGE.0) / (UNDAMPED - RANGE.0)).clamp(0.0, 1.0);
        let staccato = touch == Touch::Staccato;
        key.damped =
            (DAMPED.0 + (DAMPED.1 - DAMPED.0) * at) * if staccato { STACCATO.1 } else { 1.0 };
        key.damper = false;
        key.choked = false;
        // The hammer: its felt harder up the keys, on the strings for
        // less time; shifted by the soft pedal onto softer felt, and off
        // a three-string note's first string.
        let soft = touch == Touch::UnaCorda;
        let up = ((note - RANGE.0) / (RANGE.1 - RANGE.0)).clamp(0.0, 1.0);
        let power = 2.3 + 0.7 * up;
        // (The felt's soft outer layer, which a soft stroke hardly gets
        // through: on top of Hertz's law, contact times measured on
        // grands are some two and a half times longer pp than ff. The
        // top octaves' hammers are small and hard, with little of it.)
        let top = ((note - 84.0) / 24.0).clamp(0.0, 1.0);
        let layer = (1.0 + 0.6 * (1.0 - vel) * (1.0 - top)) * (1.0 - 0.5 * top);
        let contact = 0.0007 * (f / 440.0).powf(-0.35) * layer * if soft { 1.45 } else { 1.0 };
        key.hammer
            .throw(vel * if soft { 0.8 } else { 1.0 }, contact * rate, power);
        // (The board hears a string's swing across it less than its
        // swing up and down.)
        key.hear = match one {
            true => [1.0, 0.4, 0.0],
            false => [1.0; STRINGS],
        };
        key.share = match (one, count, soft) {
            (true, ..) => [1.0, 0.3, 0.0],
            (false, 2, false) => [1.0, 0.72, 0.0],
            (false, 2, true) => [0.3, 0.72, 0.0],
            (false, _, false) => [1.0, 0.76, 0.88],
            (false, _, true) => [0.0, 0.76, 0.88],
        };
        // (An eighth of the way along, nearer the end at the top.)
        let place = 0.125 - 0.045 * top;
        key.gap = ((place * rate / f).round() as usize).clamp(1, COMB - 1);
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
        if key.pedalled {
            self.down = true;
        }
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
        if tilt.to_bits() == k.tilt.to_bits() {
            return;
        }
        k.tilt = tilt;
        let b = (bright(k.note) + 0.06 * tilt).clamp(0.5, 0.995);
        for s in k.strings.iter_mut().take(k.count) {
            s.set_bright(b);
        }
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

    /// The sustain pedal pressed (`true`) or let up by hand; a pedalled
    /// note ([`Touch::Pedalled`]) holds it down too while its key is.
    pub fn pedal(&mut self, down: bool) {
        self.held = down;
    }

    /// Every key and the pedal let go, and every string damped at once.
    pub fn choke(&mut self) {
        self.held = false;
        self.down = false;
        self.thump = 0.0;
        for k in &mut self.keys {
            k.hold = 0;
            k.pedalled = false;
            k.pushing = 0;
            k.hammer.left = 0;
            k.comb.clear();
            k.damper = true;
            k.choked = true;
            for s in k.strings.iter_mut().take(k.count) {
                s.damp(HUSHED);
            }
        }
        for s in &mut self.sympathy {
            s.damp(HUSHED);
        }
        self.sympathy_rings = false;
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
        let down = self.held || self.keys.iter().any(|k| k.pedalled && k.hold > 0);
        self.down = down;
        let (mut left, mut right) = (0.0f32, 0.0f32);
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
                let free = key.hold > 0 || down || key.note >= UNDAMPED;
                key.damp(!free);
            }
            // The hammer's push, less itself come back from the near end.
            let push = key.hammer.push();
            let back = key.comb.back(key.gap.saturating_sub(1));
            key.comb.push(push);
            key.pushing = key.pushing.saturating_sub(1);
            let input = key.loud * (push - back);
            // The strings and their bridge.
            let count = key.count;
            let (mut sum, mut heard) = (0.0, 0.0);
            for (s, hear) in key.strings.iter_mut().zip(key.hear).take(count) {
                let y = s.arrive();
                sum += y;
                heard += hear * y;
            }
            let mut level = 0.0f32;
            for (s, share) in key.strings.iter_mut().zip(key.share).take(count) {
                s.leave(share * input - key.gives * sum);
                level = level.max(s.level());
            }
            key.level = level;
            left += key.pan.0 * heard * key.gain;
            right += key.pan.1 * heard * key.gain;
        }
        // The pedal's strings: free while it is down, damped once it is up.
        if down != self.sympathy_rings {
            self.sympathy_rings = down;
            for (s, f) in self.sympathy.iter_mut().zip(self.sympathy_freq) {
                match down {
                    true => s.tune(f, SYMPATHY_RING),
                    false => s.damp(DAMPED.0),
                }
            }
        }
        let mut sympathy = 0.0;
        let drive = match down {
            true => SYMPATHY_IN * (left + right),
            false => 0.0,
        };
        if down || self.sympathy_level > STILL {
            let mut level = 0.0f32;
            for s in &mut self.sympathy {
                sympathy += s.run(drive);
                level = level.max(s.level());
            }
            self.sympathy_level = level;
        }
        let sympathy = SYMPATHY_OUT * sympathy;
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
            left + 0.5 * sympathy + thump,
            right + 0.5 * sympathy + thump,
        ];
        let heard = [self.board.0.run(board[0]), self.board.1.run(board[1])];
        let mut out = [0.0f32; 2];
        for (((o, b), h), (top, steady)) in out
            .iter_mut()
            .zip(board)
            .zip(heard)
            .zip(self.top.iter_mut().zip(self.steady.iter_mut()))
        {
            top.0 += self.direct * (b - top.0);
            top.1 += self.direct * (top.0 - top.1);
            if top.0.abs() < 1e-20 && top.1.abs() < 1e-20 {
                *top = (0.0, 0.0);
            }
            let moved = DIRECT.0 * top.1 + h;
            *steady += self.slow * (moved - *steady);
            *o = GAIN * (moved - *steady);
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
            self.steady = [0.0; 2];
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

/// How long a string of `f` Hz rings undamped (seconds, its aftersound;
/// the prompt sound's a quarter of that, 0.6 s to 3 s).
fn rings(f: f32) -> f32 {
    (16.0 * (261.6 / f.max(1.0)).powf(0.8)).clamp(1.2, 25.0)
}

/// How bright a note's strings are (their loss over their partials).
fn bright(note: f32) -> f32 {
    0.86 + 0.1 * ((note - RANGE.0) / (RANGE.1 - RANGE.0)).clamp(0.0, 1.0)
}

/// How loud a note is voiced, for its place on the keys: as a voicer
/// evens a grand, the short-lived top and the bass (whose strength is
/// low, where it is heard least) brought up to the middle.
fn voiced(note: f32) -> f32 {
    let bass = ((60.0 - note) / 27.0).max(0.0);
    let top = ((note - 72.0) / 24.0).max(0.0);
    1.0 + 0.9 * bass * bass + 1.2 * top * top
}
crate::restore_fields!(Piano {
    rate,
    keys,
    held,
    down,
    sympathy,
    sympathy_freq,
    sympathy_rings,
    sympathy_level,
    board,
    top,
    direct,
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
    loud,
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
    comb,
    gap,
    pushing,
    pan,
    level,
    gain,
    tilt
});
crate::restore_copy!(Hammer);
