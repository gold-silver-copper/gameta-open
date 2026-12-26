//! A clavinet: sixty steel strings, a key under each. The key's rubber
//! tangent throws its string against an anvil and holds it there: it strikes
//! the string and is its end at once, so the string sets out swinging as a
//! whole about its other end, every partial at once, the higher the softer.
//! While the key is down it rings; when it comes up the string is let go into
//! the yarn wound round its far end and is still in a moment. Nothing of it is
//! heard but what two magnetic pickups hear, one by the bridge and one further
//! in, together or against each other; then a small amplifier.
//!
//! The strings' lengths are those of a modern design after it and the pickups'
//! places those it gives a Hohner D6 (TwinCl, R. Moore, MIT); how long a
//! string rings is measured on that design's recorded C4 and carried over the
//! keys by estimate, as is everything else here.

use crate::hz;
use crate::noise::White;
use crate::ring::Ring;
use crate::shape::soft;
use crate::string::KsString;
use crate::tines::along;
use crate::tube::{own, pole};

/// Its keys (MIDI): F1 to E6.
pub const RANGE: (f32, f32) = (29.0, 88.0);
pub const KEYS: usize = 60;

/// How long the lowest string is, and how much shorter each is (m); where the
/// pickups are from the bridge, and how much of a string each hears (m).
const LONG: (f32, f32) = (0.977, 0.01329);
const PICKUPS: (f32, f32) = (0.04, 0.12);
const HEARS: f32 = 0.008;
/// Seconds a held string rings.
const RINGS: [(f32, f32); 5] = [
    (29.0, 9.0),
    (48.0, 6.0),
    (60.0, 4.2),
    (72.0, 2.6),
    (88.0, 1.4),
];
/// Its inharmonicity.
const STIFF: [(f32, f32); 3] = [(29.0, 9.0e-5), (60.0, 4.0e-5), (88.0, 1.0e-4)];
/// Where it loses its top as it rings (Hz).
const DULLS: [(f32, f32); 4] = [
    (29.0, 9_000.0),
    (48.0, 15_000.0),
    (60.0, 20_000.0),
    (72.0, 22_000.0),
];
const BRIGHT: f32 = 0.96;
/// How even the keys are made (a level, by the note).
const LEVELS: [(f32, f32); 3] = [(29.0, 1.0), (60.0, 1.0), (88.0, 1.0)];
/// How sharply rubber meets the anvil: the top it leaves (Hz), struck as soft
/// and as hard as can be.
const MEETS: (f32, f32) = (450.0, 12_000.0);
/// Seconds a string rings in the yarn at middle C, and what a key that comes
/// up stirs of it.
const YARN: f32 = 0.045;
const STIRS: f32 = 0.07;
/// Under the mute bar: what of its ring and of its top (Hz) is left.
const MUTED: (f32, f32) = (0.04, 500.0);
/// The keys' noise in its case: how loud, how low (Hz), how short (s).
const KNOCK: (f32, f32, f32) = (0.05, 900.0, 0.006);
/// The amplifier: where its bottom and its top are turned (Hz), what is too
/// low for it, and how far it leans.
const TONE: (f32, f32) = (260.0, 2_200.0);
const LOWEST: f32 = 45.0;
const LEAN: f32 = 0.15;
const PUSH: f32 = 0.7;
const EVENS: f32 = 0.2;
const STILL: f32 = 1e-4;
const GAIN: f32 = 0.047;

/// How a key is struck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// How hard its rubber is, times its own (0.25 to 4).
    pub hammer: f32,
    /// -1 just tuned, 0 as it stands, 1 long out of tune.
    pub age: f32,
}

impl Blow {
    pub const PLAIN: Blow = Blow {
        hammer: 1.0,
        age: 0.0,
    };
}

/// What is set on all of it, sounding or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    /// The pickup by the bridge (0 to 1), and the one further in (-1, turned
    /// against it, to 1).
    pub thin: f32,
    pub round: f32,
    /// How far the mute bar is on (0 to 1).
    pub mute: f32,
    /// Times its own: how long strings ring (0.05 to 2), how long in the yarn
    /// (0.25 to 32), how loud its keys are (0 to 4).
    pub ring: f32,
    pub release: f32,
    pub knock: f32,
    /// Decibels: how hard it is driven (0 to 36), its bottom and its top (-18
    /// to 18).
    pub drive: f32,
    pub bass: f32,
    pub treble: f32,
}

impl Panel {
    pub const PLAIN: Panel = Panel {
        thin: 1.0,
        round: 0.35,
        mute: 0.0,
        ring: 1.0,
        release: 1.0,
        knock: 1.0,
        drive: 0.0,
        bass: 0.0,
        treble: 0.0,
    };

    fn held(self) -> Panel {
        let d = Panel::PLAIN;
        Panel {
            thin: held(self.thin, 0.0, 1.0, d.thin),
            round: held(self.round, -1.0, 1.0, d.round),
            mute: held(self.mute, 0.0, 1.0, d.mute),
            ring: held(self.ring, 0.05, 2.0, d.ring),
            release: held(self.release, 0.25, 32.0, d.release),
            knock: held(self.knock, 0.0, 4.0, d.knock),
            drive: held(self.drive, 0.0, 36.0, d.drive),
            bass: held(self.bass, -18.0, 18.0, d.bass),
            treble: held(self.treble, -18.0, 18.0, d.treble),
        }
    }
}

fn held(x: f32, lo: f32, hi: f32, or: f32) -> f32 {
    if x.is_finite() { x.clamp(lo, hi) } else { or }
}

fn factor(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[derive(Clone, Debug)]
struct Key {
    string: KsString,
    note: f32,
    freq: f32,
    open: f32,
    drift: f32,
    /// What its string is tuned to, and how far the mute bar is on it.
    /// (`stands`: unbent.)
    stands: f32,
    tuned: f32,
    muted: f32,
    /// What has come to the bridge, and how far back in it (periods) each
    /// pickup hears it come again.
    line: Ring<f32>,
    places: (f32, f32),
    period: f32,
    hears: f32,
    heard: f32,
    /// The throw: how hard, how far through (samples of a period), and how
    /// sharp.
    throws: f32,
    thrown: u32,
    sharp: f32,
    pushed: (f32, f32),
    live: bool,
    owner: Option<u64>,
    down: bool,
    when: u64,
    bend: f32,
    gain: f32,
    tilt: f32,
    dark: f32,
}

impl Key {
    fn new(rate: f32, note: f32, seed: u32) -> Key {
        let own = |which| 2.0 * own(seed, note as u32, which) - 1.0;
        let freq = hz(note);
        let open = along(&RINGS, note) as f32 * (1.0 + 0.12 * own(2));
        let mut string = KsString::new(rate, freq * 0.45, freq, open, BRIGHT, seed);
        string.stiffen(along(&STIFF, note) as f32);
        string.palm(Some(along(&DULLS, note) as f32));
        let long = LONG.0 - LONG.1 * (note - RANGE.0);
        // (A wave goes so fast along it.)
        let speed = 2.0 * long * freq;
        Key {
            string,
            note,
            freq,
            open,
            drift: own(9),
            stands: freq,
            tuned: freq,
            muted: 0.0,
            line: Ring::new((2.6 * rate / freq) as usize + 8),
            places: (PICKUPS.0 / long, PICKUPS.1 / long),
            period: rate / freq,
            hears: pole(rate, 0.44 * speed / HEARS),
            heard: 0.0,
            throws: 0.0,
            thrown: u32::MAX,
            sharp: 1.0,
            pushed: (0.0, 0.0),
            live: false,
            owner: None,
            down: false,
            when: 0,
            bend: 0.0,
            gain: 1.0,
            tilt: 0.0,
            dark: 0.0,
        }
    }

    /// Its string rings as the yarn, the mute bar and the setting let it.
    fn rings(&mut self, panel: &Panel) {
        let free = self.open * panel.ring * MUTED.0.powf(panel.mute);
        let yarn = YARN * (-(self.note - 60.0) / 40.0).exp2() * panel.release;
        self.string
            .damp(if self.down { free } else { yarn.min(free) });
    }

    /// The bar lies on it, or does not.
    fn mutes(&mut self, mute: f32) {
        if mute.to_bits() == self.muted.to_bits() {
            return;
        }
        self.muted = mute;
        let own = along(&DULLS, self.note) as f32;
        self.string.palm_on(Some(own * (MUTED.1 / own).powf(mute)));
    }

    /// What its tangent gives it now: over one period the whole string's
    /// swing about its far end, a wave that falls from one side to the other.
    fn push(&mut self) -> f32 {
        let n = self.period as u32;
        let to = if self.thrown < n {
            let way = (self.thrown as f32 + 0.5) / n as f32;
            self.thrown += 1;
            self.throws * (1.0 - 2.0 * way)
        } else {
            0.0
        };
        // (Rubber gives and comes back: twelve decibels an octave.)
        self.pushed.0 += self.sharp * (to - self.pushed.0);
        self.pushed.1 += self.sharp * (self.pushed.0 - self.pushed.1);
        self.pushed.1
    }

    fn sounds(&self) -> bool {
        self.thrown < self.period as u32
            || self.pushed.1.abs() > STILL
            || self.string.level() > STILL
    }

    fn up(&mut self, panel: &Panel) {
        (self.owner, self.down) = (None, false);
        // (The string springs back off its anvil.)
        (self.throws, self.thrown) = (STIRS * self.string.level().min(1.0), 0);
        self.rings(panel);
    }

    fn shade(&mut self, rate: f32, panel: &Panel, (bend, gain, tilt): (f32, f32, f32)) {
        self.gain = held(gain, 0.0, 16.0, 1.0);
        self.tilt = held(tilt, -1.0, 1.0, 0.0);
        let bend = held(bend, -12.0, 12.0, 0.0);
        if bend.to_bits() != self.bend.to_bits() {
            self.bend = bend;
            let freq = self.stands * (bend / 12.0).exp2();
            self.tuned = freq;
            self.string.retune(freq);
            self.period = rate / freq;
            // (A string tuned anew rings open.)
            self.rings(panel);
        }
    }
}

/// The instrument. Mono; allocates only in [`Clavinet::new`].
#[derive(Clone, Debug)]
pub struct Clavinet {
    rate: f32,
    keys: Vec<Key>,
    /// How many keys it is played with at once, and who was taken from.
    hands: usize,
    pressed: u64,
    steals: usize,
    panel: Panel,
    /// What of it glides: the pickups, the drive and what evens it, the bottom
    /// and the top.
    now: [f32; 6],
    to: [f32; 6],
    glide: f32,
    noise: White,
    knock: (f32, f32),
    fades: f32,
    knocks: f32,
    tone: (f32, f32),
    poles: (f32, f32),
    tilts: f32,
    blocked: f32,
    blocks: f32,
    silent: bool,
}

impl Clavinet {
    pub fn new(rate: f32, seed: u32) -> Clavinet {
        Clavinet::handed(rate, seed, KEYS)
    }

    /// One on which `hands` keys are held at once at most.
    pub fn handed(rate: f32, seed: u32, hands: usize) -> Clavinet {
        let rate = crate::tube::rate(rate);
        let d = Panel::PLAIN;
        let now = [d.thin, d.round, 1.0, 1.0, 1.0, 1.0];
        Clavinet {
            rate,
            keys: (0..KEYS)
                .map(|k| Key::new(rate, RANGE.0 + k as f32, seed))
                .collect(),
            hands: hands.clamp(1, KEYS),
            pressed: 0,
            steals: 0,
            panel: d,
            now,
            to: now,
            glide: pole(rate, 25.0),
            noise: White::new(seed ^ 0xD6),
            knock: (0.0, 0.0),
            fades: (-1.0 / (KNOCK.2 * rate)).exp(),
            knocks: pole(rate, KNOCK.1),
            tone: (0.0, 0.0),
            poles: (pole(rate, TONE.0), pole(rate, TONE.1)),
            tilts: pole(rate, 1_500.0),
            blocked: 0.0,
            blocks: pole(rate, LOWEST),
            silent: true,
        }
    }

    /// Sets the whole instrument, sounding or not.
    pub fn set(&mut self, panel: Panel) {
        let panel = panel.held();
        let was = std::mem::replace(&mut self.panel, panel);
        if panel == was {
            return;
        }
        self.to = [
            panel.thin,
            panel.round,
            factor(panel.drive),
            // (Driven, it is louder a little, and breaks up.)
            factor(-EVENS * panel.drive),
            factor(panel.bass),
            factor(panel.treble),
        ];
        if self.silent {
            self.now = self.to;
        }
        let bar = panel.mute.to_bits() != was.mute.to_bits();
        for key in self.keys.iter_mut().filter(|k| k.live) {
            if bar {
                key.mutes(panel.mute);
            }
            key.rings(&panel);
        }
    }

    /// Strikes the key of `note` (MIDI) at `vel` (0..1) for `owner`. False
    /// where there is none.
    pub fn play(&mut self, note: f32, vel: f32, owner: u64, how: Blow) -> bool {
        let vel = crate::unit(vel);
        let near = note.is_finite() && (RANGE.0 - 0.01..=RANGE.1 + 0.01).contains(&note);
        if !near || vel <= 0.0 {
            return false;
        }
        let (rate, panel) = (self.rate, self.panel);
        let at = (note - RANGE.0).round().max(0.0) as usize;
        self.frees(at);
        self.pressed += 1;
        let when = self.pressed;
        let Some(key) = self.keys.get_mut(at) else {
            return false;
        };
        key.when = when;
        (key.owner, key.down, key.live) = (Some(owner), true, true);
        (key.bend, key.gain, key.tilt) = (0.0, 1.0, 0.0);
        let hammer = held(how.hammer, 0.25, 4.0, 1.0);
        let age = held(how.age, -1.0, 1.0, 0.0);
        let worn = age.max(0.0);
        let cents = key.drift * (2.0 * (1.0 + age.min(0.0)) + 34.0 * worn * worn);
        let freq = key.freq * (cents / 1200.0).exp2();
        key.stands = freq;
        // (Tuning a string is dear, and most are struck as they stand.)
        if key.tuned.to_bits() != freq.to_bits() {
            key.tuned = freq;
            key.string.tune(freq, key.open);
            key.period = rate / freq;
        }
        key.mutes(panel.mute);
        key.rings(&panel);
        let sharp = MEETS.0 * (MEETS.1 / MEETS.0).powf(vel) * hammer;
        key.sharp = pole(rate, sharp);
        (key.throws, key.thrown) = (vel.powf(1.3) * along(&LEVELS, note) as f32, 0);
        self.knock.0 = self.knock.0.max(KNOCK.0 * vel * panel.knock);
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
        let of = self.panel;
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
        let panel = self.panel;
        let mine = |k: &&mut Key| k.down && k.owner == Some(owner);
        let Some(key) = self.keys.iter_mut().find(mine) else {
            return false;
        };
        key.up(&panel);
        self.knock.0 = self.knock.0.max(0.4 * KNOCK.0 * panel.knock);
        true
    }

    /// Bend (semitones), level (a factor) and tilt (-1 dark .. 1 bright) of
    /// every key an owner has, by its owner.
    pub fn express(&mut self, mut of: impl FnMut(u64) -> (f32, f32, f32)) {
        let (rate, panel) = (self.rate, self.panel);
        for key in self.keys.iter_mut().filter(|k| k.live) {
            if let Some(owner) = key.owner {
                key.shade(rate, &panel, of(owner));
            }
        }
    }

    pub fn express_one(&mut self, owner: u64, how: (f32, f32, f32)) {
        let (rate, panel) = (self.rate, self.panel);
        for key in self.keys.iter_mut().filter(|k| k.owner == Some(owner)) {
            key.shade(rate, &panel, how);
        }
    }

    pub fn quiet(&self) -> bool {
        self.silent
    }

    pub fn run(&mut self) -> f32 {
        for (now, to) in self.now.iter_mut().zip(self.to) {
            *now += self.glide * (to - *now);
        }
        let [thin, round, drive, evens, bass, treble] = self.now;
        let (mut sum, mut any) = (0.0f32, false);
        for key in self.keys.iter_mut().filter(|k| k.live) {
            any = true;
            let came = key.string.arrive();
            let push = key.push();
            key.string.leave(push);
            key.line.push(came);
            // (What passes a pickup on its way to the bridge passes it again,
            // turned over, on its way back.)
            let again = |place: f32| key.line.read(2.0 * place * key.period);
            let y = thin * (came - again(key.places.0)) + round * (came - again(key.places.1));
            key.heard += key.hears * (y - key.heard);
            let mut y = key.heard;
            key.dark += self.tilts * (y - key.dark);
            if key.tilt != 0.0 {
                y = key.dark + (1.0 + key.tilt) * (y - key.dark);
            }
            sum += key.gain * y;
            if !key.down && !key.sounds() {
                (key.live, key.owner) = (false, None);
                key.string.silence();
                key.line.clear();
                (key.heard, key.dark, key.pushed) = (0.0, 0.0, (0.0, 0.0));
                key.thrown = u32::MAX;
            }
        }
        // The keys in their case.
        if self.knock.0 > 1e-6 || self.knock.1.abs() > 1e-6 {
            any = true;
            let white = self.noise.sample();
            self.knock.1 += self.knocks * (white * self.knock.0 - self.knock.1);
            self.knock.0 *= self.fades;
            sum += self.knock.1;
        } else {
            self.knock = (0.0, 0.0);
        }
        // The amplifier: its bottom and its top, then what gives way.
        self.tone.0 += self.poles.0 * (sum - self.tone.0);
        self.tone.1 += self.poles.1 * (sum - self.tone.1);
        let y = sum + (bass - 1.0) * self.tone.0 + (treble - 1.0) * (sum - self.tone.1);
        let push = PUSH * drive;
        let y = (soft(push * y + LEAN) - soft(LEAN)) * evens / PUSH;
        self.blocked += self.blocks * (y - self.blocked);
        let y = GAIN * (y - self.blocked);
        if !y.is_finite() {
            for key in &mut self.keys {
                (key.live, key.owner, key.down) = (false, None, false);
                key.string.silence();
                key.line.clear();
                (key.heard, key.dark, key.pushed) = (0.0, 0.0, (0.0, 0.0));
            }
            (self.tone, self.knock, self.blocked) = ((0.0, 0.0), (0.0, 0.0), 0.0);
            self.silent = true;
            return 0.0;
        }
        self.silent = !any && self.blocked.abs() < 1e-5;
        y
    }
}

crate::restore_copy!(Panel);
crate::restore_fields!(Key {
    string,
    note,
    freq,
    open,
    drift,
    stands,
    tuned,
    muted,
    line,
    places,
    period,
    hears,
    heard,
    throws,
    thrown,
    sharp,
    pushed,
    live,
    owner,
    down,
    when,
    bend,
    gain,
    tilt,
    dark
});
crate::restore_fields!(Clavinet {
    rate,
    keys,
    hands,
    pressed,
    steals,
    panel,
    now,
    to,
    glide,
    noise,
    knock,
    fades,
    knocks,
    tone,
    poles,
    tilts,
    blocked,
    blocks,
    silent
});
