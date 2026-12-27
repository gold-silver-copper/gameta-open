//! A harpsichord: wire strings plucked by quills, up to three to a key, on
//! one soundboard.
//!
//! What is here was measured on open recordings of four instruments (after
//! Flemish, French and English makers and an Italian one; VCSL, CC0), and the
//! pluck is that of the 1547 Trasuntino's model (arXiv 2612.14918): a quill
//! catches the string, bends it, scraping a little, and slips off it in some
//! 50 microseconds. So a harpsichord is bright in its pluck and not after:
//! the middle of its power lies between 1 and 3 kHz in the first 40 ms and
//! under 700 Hz a third of a second later, at middle C.
//!
//! The registers. A key has a string at its pitch (8'), a second one plucked
//! further from the end (the second 8', rounder), and one an octave up (4').
//! Each is drawn or not ([`Stops`]); drawn together they are plucked one a few
//! milliseconds after the other, as their jacks are staggered. As it stands
//! one 8' sounds. The buff stop lays leather on the 8' strings: their upper
//! partials are gone at once.
//!
//! The quill lets go at one force, however the key is struck: touch changes
//! little (measured on the 1788 Taskin: a decibel or two on quill, up to 11 on
//! leather). How much, is [`Pluck::touch`].
//!
//! The strings of all keys end on one bridge: what a key's strings do
//! together goes to the board soon, what they do against each other rings on,
//! and strings that are free answer a little. The key and its jack are heard
//! in the wood before the pluck, and the jack as it falls back.
//!
//! Fitted, not measured: the wood over 1 kHz, how much the bridge takes, how
//! loud the action is.

use crate::hz;
use crate::modal::Modal;
use crate::noise::White;
use crate::ring::Ring;
use crate::string::KsString;
use crate::tines::along;
use crate::tube::{own, pole};

/// The keys: F1 to F6 (MIDI).
pub const RANGE: (f32, f32) = (29.0, 89.0);
pub const KEYS: usize = 61;
/// The strings of a key: the 8', the second 8', the 4'.
const CHOIRS: usize = 3;
/// How each stands to the note, how far along the string its quill plucks it,
/// and seconds after the first it is plucked.
const PITCHES: [f32; CHOIRS] = [0.0, 0.0, 12.0];
const PLACES: [f32; CHOIRS] = [0.13, 0.21, 0.15];
const STAGGER: [f32; CHOIRS] = [0.0, 0.004, 0.007];
/// The longest way (samples) from the quill to the near end and back.
const COMB: usize = 1536;
/// Seconds a string rings, in the end and at first (measured, by the note).
const RINGS: [(f32, f32); 6] = [
    (29.0, 22.0),
    (48.0, 15.0),
    (60.0, 9.0),
    (72.0, 6.5),
    (84.0, 4.5),
    (101.0, 2.2),
];
const PROMPT: [(f32, f32); 6] = [
    (29.0, 9.0),
    (48.0, 8.0),
    (60.0, 6.0),
    (72.0, 3.4),
    (84.0, 2.1),
    (101.0, 1.0),
];
/// The inharmonicity of its wire (measured, by the note).
const STIFF: [(f32, f32); 5] = [
    (29.0, 2.5e-4),
    (48.0, 1.0e-4),
    (60.0, 6.0e-5),
    (76.0, 6.0e-5),
    (101.0, 2.5e-4),
];
/// How much of the bridge is one for all keys.
const SHARED: f32 = 0.25;
/// The wood: resonances measured on the Flemish instrument between its
/// partials and as its jacks fall (Hz, seconds to 60 dB under, level), and
/// over 1 kHz a thinned set of their kind.
const WOOD: [(f32, f32, f32); 28] = [
    (76.0, 1.2, 0.5),
    (95.0, 0.9, 0.7),
    (106.0, 0.9, 0.9),
    (125.0, 0.8, 0.8),
    (142.0, 0.65, 0.9),
    (163.0, 0.6, 0.5),
    (174.0, 0.7, 0.7),
    (203.0, 0.55, 1.0),
    (219.0, 0.55, 0.9),
    (230.0, 0.6, 0.6),
    (250.0, 0.5, 0.5),
    (275.0, 0.55, 0.5),
    (313.0, 0.55, 0.45),
    (372.0, 0.5, 0.5),
    (418.0, 0.5, 0.5),
    (470.0, 0.6, 0.55),
    (520.0, 0.6, 0.6),
    (552.0, 0.5, 0.6),
    (583.0, 0.55, 0.7),
    (635.0, 0.5, 0.7),
    (711.0, 0.4, 0.8),
    (763.0, 0.35, 0.8),
    (873.0, 0.3, 0.9),
    (1_020.0, 0.25, 1.0),
    (1_260.0, 0.2, 1.1),
    (1_610.0, 0.16, 1.2),
    (2_080.0, 0.12, 1.3),
    (2_750.0, 0.09, 1.3),
];
/// What of the bridge's motion the wood's resonances colour, how hard a pluck
/// knocks it, a key's own noise, and a jack falling back.
const BODY: f32 = 0.0014;
const KNOCK: f32 = 0.0035;
const ACTION: (f32, f32) = (0.013, 0.004);
const FALLS: (f32, f32) = (0.03, 0.006);
/// Seconds a quill bends the string before it slips, and seconds the slip
/// takes (a hard quill's).
const LOADS: f32 = 0.004;
const SLIPS: f32 = 0.000_05;
/// The middling stroke touch is counted from, and how hard the quill pulls
/// there (a firm one, at the touch it has, pulls as 0.97).
const MIDDLING: (f32, f32) = (0.6, 0.924);
/// How much the quill scrapes.
const SCRAPE: f32 = 0.05;
/// Under what pitch the board hardly moves the air (Hz), and where its top
/// falls away.
const AIR: (f32, f32) = (55.0, 9_000.0);
/// Seconds a string rings under its damper in the middle of the keys.
const DAMPED: f32 = 0.09;
const HUSHED: f32 = 0.01;
/// Seconds a staccato key is held.
const SHORT: f32 = 0.05;
/// Under this a key is over.
const STILL: f32 = 3e-4;
const GAIN: f32 = 0.0945;
/// How little a wire loses its top, and how much more a thin board gives of
/// what lies over 2 kHz (fitted to the first 40 ms measured).
const BRIGHT: f32 = 0.93;
const CRISP: f32 = 1.7;
/// Over what pitch the board gives less, and how much (Hz, a share).
const EASES: (f32, f32) = (600.0, 0.5);
/// Where a low string loses its top as it rings (Hz, by the note; none from C5
/// up): partial 8 rings 2 to 7 s at C3, 1.5 to 4 at C4.
const WOUND: [(f32, f32); 5] = [
    (29.0, 2_400.0),
    (36.0, 3_100.0),
    (48.0, 8_300.0),
    (60.0, 17_000.0),
    (72.0, 22_000.0),
];

/// Which registers sound, each from 0 (in) to 1 (drawn), and the buff stop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stops {
    pub eight: f32,
    pub second: f32,
    pub four: f32,
    pub buff: f32,
}

/// How a key is plucked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pluck {
    pub stops: Stops,
    /// How hard the plectrum is, times its own: 0.25 leather, 4 metal.
    pub quill: f32,
    /// How much of a key's force is heard: 0 none, 1 as a piano's.
    pub touch: f32,
    /// -1 just tuned, 0 as it stands, 1 long out of tune.
    pub age: f32,
}

impl Pluck {
    pub const PLAIN: Pluck = Pluck {
        stops: Stops {
            eight: 1.0,
            second: 0.0,
            four: 0.0,
            buff: 0.0,
        },
        quill: 1.0,
        touch: 0.15,
        age: 0.0,
    };

    fn held(self) -> Pluck {
        let to = |x: f32, lo: f32, hi: f32, or: f32| {
            if x.is_finite() { x.clamp(lo, hi) } else { or }
        };
        let d = Pluck::PLAIN;
        Pluck {
            stops: Stops {
                eight: to(self.stops.eight, 0.0, 1.0, d.stops.eight),
                second: to(self.stops.second, 0.0, 1.0, d.stops.second),
                four: to(self.stops.four, 0.0, 1.0, d.stops.four),
                buff: to(self.stops.buff, 0.0, 1.0, d.stops.buff),
            },
            quill: to(self.quill, 0.25, 4.0, d.quill),
            touch: to(self.touch, 0.0, 1.0, d.touch),
            age: to(self.age, -1.0, 1.0, d.age),
        }
    }
}

/// What is set for the whole instrument while it sounds, times its own: how
/// long strings ring, how long under their dampers, how loud the action is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub ring: f32,
    pub release: f32,
    pub knock: f32,
}

impl Stand {
    pub const PLAIN: Stand = Stand {
        ring: 1.0,
        release: 1.0,
        knock: 1.0,
    };

    fn held(self) -> Stand {
        let to = |x: f32, lo: f32, hi: f32| if x.is_finite() { x.clamp(lo, hi) } else { 1.0 };
        Stand {
            ring: to(self.ring, 0.05, 2.0),
            release: to(self.release, 0.25, 32.0),
            knock: to(self.knock, 0.0, 4.0),
        }
    }
}

/// One string, its quill, and the way from the quill to its near end.
#[derive(Clone, Debug)]
struct Wire {
    string: KsString,
    freq: f32,
    open: f32,
    /// The root of what the bridge takes of it a pass.
    gives: f32,
    /// How hard its quill pulls (0: its register is in), and samples: until
    /// it begins, since it began, the loading, the slip.
    pull: f32,
    wait: u32,
    age: u32,
    loads: u32,
    slips: f32,
    on: bool,
    gap: usize,
    comb: Ring<f32>,
    came: f32,
    pushed: u32,
}

impl Wire {
    fn new(rate: f32, note: f32, choir: usize, seed: u32) -> Wire {
        let own = |which| 2.0 * own(seed, note as u32 * 3 + choir as u32, which) - 1.0;
        let pitch = note + PITCHES.get(choir).copied().unwrap_or(0.0);
        // (No two choirs are one: a cent or so apart.)
        let freq = hz(pitch + 0.012 * own(1));
        let open = along(&RINGS, pitch) as f32 * (1.0 + 0.15 * own(2));
        let mut string = KsString::new(rate, freq * 0.45, freq, open, BRIGHT, seed ^ choir as u32);
        string.stiffen(along(&STIFF, pitch) as f32);
        string.palm((pitch < 72.0).then(|| along(&WOUND, pitch) as f32));
        let pass = |t60: f64| 0.001f64.powf(1.0 / (t60 * f64::from(freq)));
        let takes = pass(along(&RINGS, pitch)) - pass(along(&PROMPT, pitch));
        let place = PLACES.get(choir).copied().unwrap_or(0.13);
        Wire {
            string,
            freq,
            open,
            gives: takes.max(0.0).sqrt() as f32,
            pull: 0.0,
            wait: 0,
            age: 0,
            loads: 1,
            slips: 1.0,
            on: false,
            gap: ((place * rate / freq).round() as usize).clamp(1, COMB - 1),
            comb: Ring::new(((place * rate / freq) as usize + 8).min(COMB)),
            came: 0.0,
            pushed: 0,
        }
    }

    /// The quill's force on the string this sample.
    fn force(&mut self, noise: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let t = self.age;
        self.age += 1;
        if t < self.loads {
            let way = t as f32 / self.loads as f32;
            let scrape = SCRAPE * ((way - 0.3) / 0.7).max(0.0) * noise;
            return self.pull * (way.powf(1.9) + scrape);
        }
        let past = (t - self.loads) as f32 + 0.5;
        if past >= self.slips {
            self.on = false;
            return 0.0;
        }
        self.pull * 0.5 * (1.0 + (std::f32::consts::PI * past / self.slips).cos())
    }

    fn sounds(&self) -> bool {
        self.on || self.pushed > 0 || self.string.level() > STILL
    }
}

#[derive(Clone, Debug)]
struct Key {
    wires: [Wire; CHOIRS],
    note: f32,
    owner: Option<u64>,
    down: bool,
    when: u64,
    /// Samples a staccato key is yet held.
    short: Option<u32>,
    live: bool,
    buff: f32,
    /// Its note's own bend (semitones), level and tilt.
    bend: f32,
    gain: f32,
    tilt: f32,
    drift: f32,
}

/// A harpsichord. Mono (one board); allocates only in [`Harpsichord::new`].
#[derive(Clone, Debug)]
pub struct Harpsichord {
    rate: f32,
    low: f32,
    keys: Vec<Key>,
    /// How many keys it is played with at once, and who was taken from.
    hands: usize,
    pressed: u64,
    steals: usize,
    stand: Stand,
    wood: Modal<28>,
    noise: White,
    /// The action's noise: how loud now, and as it swells.
    action: (f32, f32),
    fades: (f32, f32),
    falls: f32,
    act: f32,
    crisp: f32,
    eased: f32,
    eases: f32,
    top: (f32, f32),
    air: (f32, f32),
    poles: (f32, f32, f32),
    silent: bool,
}

impl Harpsichord {
    pub fn new(rate: f32, seed: u32) -> Harpsichord {
        Harpsichord::spanning(rate, seed, RANGE)
    }

    /// It, held with `hands` keys at once at most.
    pub fn handed(self, hands: usize) -> Harpsichord {
        Harpsichord {
            hands: hands.clamp(1, KEYS),
            ..self
        }
    }

    /// One with only the keys from the one note to the other (MIDI).
    pub fn spanning(rate: f32, seed: u32, (from, to): (f32, f32)) -> Harpsichord {
        let rate = crate::tube::rate(rate);
        let held = |x: f32| {
            if x.is_finite() {
                x.clamp(RANGE.0, RANGE.1).round()
            } else {
                RANGE.0
            }
        };
        let low = held(from);
        let keys = (0..(held(to) - low).max(0.0) as usize + 1)
            .map(|k| {
                let note = low + k as f32;
                Key {
                    wires: std::array::from_fn(|c| Wire::new(rate, note, c, seed)),
                    note,
                    owner: None,
                    down: false,
                    when: 0,
                    short: None,
                    live: false,
                    buff: 0.0,
                    bend: 0.0,
                    gain: 1.0,
                    tilt: 0.0,
                    drift: 2.0 * own(seed, note as u32, 9) - 1.0,
                }
            })
            .collect();
        Harpsichord {
            rate,
            low,
            keys,
            hands: KEYS,
            pressed: 0,
            steals: 0,
            stand: Stand::PLAIN,
            wood: Modal::new(rate, WOOD),
            noise: White::new(seed ^ 0x7A11),
            action: (0.0, 0.0),
            fades: (
                (-1.0 / (ACTION.1 * rate)).exp(),
                (-1.0 / (FALLS.1 * rate)).exp(),
            ),
            falls: 0.0,
            act: 0.0,
            crisp: 0.0,
            eased: 0.0,
            eases: pole(rate, EASES.0),
            top: (0.0, 0.0),
            air: (0.0, 0.0),
            poles: (pole(rate, AIR.0), pole(rate, AIR.1), pole(rate, 2_200.0)),
            silent: true,
        }
    }

    /// Sets the whole instrument, sounding or not.
    pub fn stand(&mut self, stand: Stand) {
        let stand = stand.held();
        let was = std::mem::replace(&mut self.stand, stand);
        if (was.ring, was.release) != (stand.ring, stand.release) {
            for key in self.keys.iter_mut().filter(|k| k.live) {
                key.rings(&stand);
            }
        }
    }

    /// Plucks the key of `note` (MIDI) at `vel` (0..1) for `owner`; `short`
    /// lets it go at once. False where no key was touched.
    pub fn play(
        &mut self,
        note: f32,
        vel: f32,
        short: bool,
        owner: Option<u64>,
        how: Pluck,
    ) -> bool {
        let how = how.held();
        let vel = crate::unit(vel);
        let near = note.is_finite() && (RANGE.0 - 0.01..=RANGE.1 + 0.01).contains(&note);
        let rate = self.rate;
        if !near || vel <= 0.0 {
            return false;
        }
        let at = (note - self.low).round();
        if at < 0.0 {
            return false;
        }
        let at = at as usize;
        self.frees(at);
        self.pressed += 1;
        let when = self.pressed;
        let Some(key) = self.keys.get_mut(at) else {
            return false;
        };
        key.when = when;
        (key.owner, key.down, key.live) = (owner, true, true);
        key.short = short.then_some((SHORT * rate) as u32);
        (key.bend, key.gain, key.tilt) = (0.0, 1.0, 0.0);
        let force = MIDDLING.1 * (1.0 + how.touch * (vel / MIDDLING.0 - 1.0)).max(0.0);
        let Stops {
            eight,
            second,
            four,
            buff,
        } = how.stops;
        key.buff = buff;
        // (A cent or two between keys as it stands, up to a fifth of a tone.)
        let worn = how.age.max(0.0);
        let cents = key.drift * (1.5 * (1.0 + how.age.min(0.0)) + 32.0 * worn * worn);
        for (c, (wire, drawn)) in key.wires.iter_mut().zip([eight, second, four]).enumerate() {
            wire.pull = drawn * force;
            wire.on = wire.pull > 1e-3;
            // (Its leather lies on the 8' strings.)
            let buff = if c == 2 { 0.0 } else { buff };
            wire.string.set_bright(BRIGHT - 0.4 * buff);
            let tuned = wire.freq * ((cents * (1.0 - 0.4 * c as f32)) / 1200.0).exp2();
            wire.string.tune(tuned, wire.open);
            if wire.on {
                wire.wait = (STAGGER.get(c).copied().unwrap_or(0.0) * rate) as u32;
                wire.age = 0;
                wire.loads = (LOADS * rate).max(1.0) as u32;
                wire.slips = (SLIPS / (how.quill * how.quill) * rate).max(1.0);
                wire.pushed =
                    wire.wait + wire.loads + wire.slips as u32 + 2 * (rate / wire.freq) as u32 + 8;
            }
        }
        key.rings(&self.stand);
        self.action.0 = self
            .action
            .0
            .max(ACTION.0 * (0.6 + 0.4 * vel) * self.stand.knock);
        self.silent = false;
        true
    }

    /// The oldest key comes up where as many are down as there are hands for,
    /// if the key about to be played is not one of them.
    fn frees(&mut self, at: usize) {
        let down = self.keys.iter().filter(|k| k.down).count();
        if down < self.hands || self.keys.get(at).is_none_or(|k| k.down) {
            return;
        }
        let of = self.stand;
        let held = self.keys.iter_mut().filter(|k| k.down);
        if let Some(key) = held.min_by_key(|k| k.when) {
            key.up(&of);
            self.steals += 1;
        }
    }

    /// Keys taken from under a hand since the last call.
    pub fn steals(&mut self) -> usize {
        std::mem::take(&mut self.steals)
    }

    /// The key `owner` holds comes up. True if there is one.
    pub fn let_go(&mut self, owner: u64) -> bool {
        let stand = self.stand;
        let Some(key) = self.keys.iter_mut().find(|k| k.owner == Some(owner)) else {
            return false;
        };
        key.up(&stand);
        self.falls = self.falls.max(FALLS.0 * stand.knock);
        true
    }

    /// Bend (semitones), level (a factor) and tilt (-1 dark .. 1 bright) of
    /// every key an owner has, by its owner.
    pub fn express(&mut self, mut of: impl FnMut(u64) -> (f32, f32, f32)) {
        for key in self.keys.iter_mut().filter(|k| k.live) {
            if let Some(owner) = key.owner {
                key.shade(of(owner));
            }
        }
    }

    pub fn express_one(&mut self, owner: u64, how: (f32, f32, f32)) {
        for key in self.keys.iter_mut().filter(|k| k.owner == Some(owner)) {
            key.shade(how);
        }
    }

    /// Every string stopped at once, with no jack heard.
    pub fn choke(&mut self) {
        (self.action, self.falls) = ((0.0, 0.0), 0.0);
        for key in self.keys.iter_mut().filter(|k| k.live) {
            (key.owner, key.down, key.short) = (None, false, None);
            for wire in &mut key.wires {
                wire.on = false;
                wire.string.damp(HUSHED);
            }
        }
        self.wood.damp(0.05);
    }

    pub fn quiet(&self) -> bool {
        self.silent
    }

    pub fn run(&mut self) -> f32 {
        let (mut bridge, mut any, mut fell) = (0.0f32, false, false);
        for key in self.keys.iter_mut().filter(|k| k.live) {
            any = true;
            if let Some(left) = key.short {
                key.short = left.checked_sub(1);
                if left == 0 {
                    key.up(&self.stand);
                    fell = true;
                }
            }
            for wire in &mut key.wires {
                wire.came = wire.string.arrive();
                bridge += wire.gives * wire.came;
            }
        }
        if fell {
            self.falls = self.falls.max(FALLS.0 * self.stand.knock);
        }
        let white = self.noise.sample();
        let (mut out, mut knock) = (0.0f32, 0.0f32);
        for key in self.keys.iter_mut().filter(|k| k.live) {
            let sum: f32 = key.wires.iter().map(|w| w.gives * w.came).sum();
            let takes = (1.0 - SHARED) * sum + SHARED * bridge;
            let (mut heard, mut still) = (0.0, true);
            for wire in &mut key.wires {
                let push = wire.force(white);
                let back = wire.comb.back(wire.gap.saturating_sub(1));
                wire.comb.push(push);
                wire.pushed = wire.pushed.saturating_sub(1);
                wire.string.leave(push - back - wire.gives * takes);
                heard += wire.came;
                knock += key.gain * (push - back);
                still &= !wire.sounds();
            }
            out += heard * key.gain;
            if still && !key.down {
                key.live = false;
                key.owner = None;
                for wire in &mut key.wires {
                    wire.string.silence();
                    wire.comb.clear();
                }
            }
        }
        // The action: a key's and its jack's way up, and the jack's fall.
        if self.action.0 > 1e-6 || self.action.1 > 1e-6 || self.falls > 1e-6 {
            any = true;
        }
        self.action.1 += 0.05 * (self.action.0 - self.action.1);
        self.action.0 *= self.fades.0;
        self.falls *= self.fades.1;
        self.act += self.poles.2 * (white * (self.action.1 + self.falls) - self.act);
        let wood = self
            .wood
            .run(BODY * out + KNOCK * knock * self.stand.knock + self.act);
        any |= self.wood.level() > 1e-5;
        // The board's own reach: neither the lowest nor the highest.
        let y = out + wood;
        self.eased += self.eases * (y - self.eased);
        let y = self.eased + EASES.1 * (y - self.eased);
        self.crisp += self.poles.2 * (y - self.crisp);
        let y = y + CRISP * (y - self.crisp);
        self.top.0 += self.poles.1 * (y - self.top.0);
        self.air.0 += self.poles.0 * (self.top.0 - self.air.0);
        let y = self.top.0 - self.air.0;
        self.air.1 += self.poles.0 * (y - self.air.1);
        let y = GAIN * (y - self.air.1);
        if !y.is_finite() {
            self.choke();
            for key in &mut self.keys {
                key.live = false;
                for wire in &mut key.wires {
                    wire.string.silence();
                    wire.comb.clear();
                }
            }
            self.wood.silence();
            (self.top, self.air) = ((0.0, 0.0), (0.0, 0.0));
            (self.act, self.crisp, self.eased) = (0.0, 0.0, 0.0);
            self.silent = true;
            return 0.0;
        }
        self.silent = !any;
        y
    }
}

impl Key {
    /// Its strings ring as its damper, its leather and the setting let them.
    fn rings(&mut self, stand: &Stand) {
        let shut = DAMPED * (-(self.note - 60.0) / 40.0).exp2() * stand.release;
        for (c, wire) in self.wires.iter_mut().enumerate() {
            let buff = if c == 2 { 0.0 } else { self.buff };
            let free = wire.open * stand.ring * (1.0 - 0.8 * buff);
            wire.string
                .damp(if self.down { free } else { shut.min(free) });
        }
    }

    fn up(&mut self, stand: &Stand) {
        (self.owner, self.down, self.short) = (None, false, None);
        self.rings(stand);
    }

    fn shade(&mut self, (bend, gain, tilt): (f32, f32, f32)) {
        self.gain = if gain.is_finite() {
            gain.clamp(0.0, 16.0)
        } else {
            1.0
        };
        let bend = if bend.is_finite() {
            bend.clamp(-12.0, 12.0)
        } else {
            0.0
        };
        let tilt = if tilt.is_finite() {
            tilt.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if bend.to_bits() != self.bend.to_bits() {
            self.bend = bend;
            for wire in &mut self.wires {
                wire.string.retune(wire.freq * (bend / 12.0).exp2());
            }
        }
        if tilt.to_bits() != self.tilt.to_bits() {
            self.tilt = tilt;
            for (c, wire) in self.wires.iter_mut().enumerate() {
                let buff = if c == 2 { 0.0 } else { self.buff };
                let bright = BRIGHT - 0.4 * buff + if tilt < 0.0 { 0.3 } else { 0.06 } * tilt;
                wire.string.set_bright(bright.clamp(0.3, 1.0));
            }
        }
    }
}

crate::restore_fields!(Harpsichord {
    rate,
    low,
    keys,
    hands,
    pressed,
    steals,
    stand,
    wood,
    noise,
    action,
    fades,
    falls,
    act,
    crisp,
    eased,
    eases,
    top,
    air,
    poles,
    silent
});
crate::restore_fields!(Key {
    wires,
    note,
    owner,
    down,
    when,
    short,
    live,
    buff,
    bend,
    gain,
    tilt,
    drift
});
crate::restore_fields!(Wire {
    string,
    freq,
    open,
    gives,
    pull,
    wait,
    age,
    loads,
    slips,
    on,
    gap,
    comb,
    came,
    pushed
});
crate::restore_copy!(Stand);
