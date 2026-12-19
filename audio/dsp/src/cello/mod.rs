//! A cello, as a thing: four strings over a bridge on a body, a bow, and
//! the fingers of a hand.
//!
//! Nothing here is a note. The instrument has a state (how every string is
//! moving, how the body is ringing) and the player has a bow and fingers,
//! each somewhere, doing something, every sample: the bow moving at some
//! speed, pressing with some weight, so far from the bridge, leaning at
//! some angle across the strings (which is what says which string it is
//! on, or which two); each finger on some string at some place, pressing
//! so hard. What is heard follows from that:
//!
//! - a string under the moving bow sticks to the hair and slips, once a
//!   period when the bow is drawn well ([`friction`]): the note, and
//!   everything a bow can do wrong to it;
//! - the strings pull on the bridge, the body's modes answer, and the
//!   bridge moves the other strings ([`body`]): open strings ring with
//!   what is played, a note left on a string rings until something stops
//!   it, a note near the body's strongest mode wolfs;
//! - the bow leaning from one string to the next presses both on the way:
//!   a crossing, a double stop, or the slip between;
//! - a finger landing, lifting, sliding, rocking is a point on the string
//!   that moves or comes and goes ([`string`]).
//!
//! Units are the world's: metres a second, newtons, kilograms a second,
//! hertz. Run it at twice the rate that is listened to or more: a string's
//! corner is sharper than half an ordinary rate holds.

pub mod body;
pub mod friction;
pub mod player;
pub mod string;

pub use body::{Body, EARS, STRINGS};
pub use player::{Ask, Cellist, Ear, Lies};
pub use string::{STOPS, Stop};
use string::{Hair, Str, Strung};

/// The strings' sounding length, nut to bridge (m).
pub const LENGTH: f32 = 0.69;
/// The four strings, lowest first: C2, G2, D3, A3.
const STRUNG: [Strung; STRINGS] = [
    Strung {
        hz: 65.406,
        z: 1.44,
        ring: (3.2, 0.072),
        stiff: 6e-5,
    },
    Strung {
        hz: 97.999,
        z: 1.0,
        ring: (2.8, 0.066),
        stiff: 4e-5,
    },
    Strung {
        hz: 146.832,
        z: 0.67,
        ring: (2.2, 0.057),
        stiff: 3e-5,
    },
    Strung {
        hz: 220.0,
        z: 0.56,
        ring: (1.8, 0.051),
        stiff: 2e-5,
    },
];
/// The strings lie on an arc over the bridge: its radius (m), and the
/// angle from one string to the next (radians).
const ARC: f32 = 0.065;
pub const APART: f32 = 0.25;
/// The hair: how long it is and how wide its ribbon (m), and how stiff
/// along itself (N: its stretch modulus times its section; a place a from
/// the frog is held by both ends, EA (1/a + 1/(L - a))).
pub const HAIR: f32 = 0.65;
const RIBBON: f32 = 0.010;
const HAIR_EA: f32 = 4.5e4;
/// How stiff the hair and a string are together against the bow's weight
/// (N/m): what says how far a pressed bow sinks, and so when it reaches a
/// second string.
const SPRING: f32 = 2500.0;

/// The bow this sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bow {
    /// How fast the hair moves across the strings (m/s; its sign the
    /// stroke's direction).
    pub speed: f32,
    /// The weight on the strings (N), all of them together.
    pub force: f32,
    /// How far from the bridge the hair is (m).
    pub place: f32,
    /// How the bow leans across the strings (radians): 0 between the two
    /// middle strings, each string [`APART`] from the next, the lowest
    /// string at -1.5 of that. ([`Bow::on`].)
    pub angle: f32,
    /// Where on the hair the strings are, from the frog (m): the hair is
    /// stiffest near its ends.
    pub along: f32,
    /// How much of the hair's width lies on the string: 1 flat, less as
    /// the stick is tilted.
    pub flat: f32,
}

impl Bow {
    /// A bow off the strings.
    pub const UP: Bow = Bow {
        speed: 0.0,
        force: 0.0,
        place: 0.07,
        angle: 0.0,
        along: 0.3,
        flat: 1.0,
    };

    /// The angle of a bow level on string `string` (lowest 0; between
    /// two strings for a half: 1.5 is the middle pair's double stop).
    pub fn on(string: f32) -> f32 {
        (string - 1.5) * APART
    }
}

/// The left hand this sample: the fingers on each string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub stops: [[Stop; STOPS]; STRINGS],
}

impl Hand {
    /// A hand off the strings.
    pub const OFF: Hand = Hand {
        stops: [[Stop::OFF; STOPS]; STRINGS],
    };
}

/// The cello.
#[derive(Clone)]
pub struct Cello {
    strings: Vec<Str>,
    body: Body,
    rate: f32,
}

impl Cello {
    /// A cello at `rate`; `seed` draws its body's plate modes and its
    /// rosin. Nothing allocates after this.
    pub fn new(rate: f32, seed: u32) -> Cello {
        let rate = crate::rate(rate);
        let strings = (STRUNG.iter().enumerate())
            .map(|(i, s)| Str::new(rate, *s, seed ^ (i as u32 * 7919 + 17)))
            .collect();
        Cello {
            strings,
            body: Body::new(rate, STRUNG.map(|s| s.z), seed),
            rate,
        }
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// Where a finger goes on `string` for it to sound `hz`: the sounding
    /// length it leaves ([`Stop::at`]). (At the string's open pitch or
    /// under: the nut.)
    pub fn stop(&self, string: usize, hz: f32) -> f32 {
        self.strings
            .get(string)
            .map_or(0.0, |s| s.length(hz).min(s.open()))
    }

    /// A peg turned: `string` tuned `cents` from where it was made.
    pub fn retune(&mut self, string: usize, cents: f32) {
        if let Some(s) = self.strings.get_mut(string) {
            s.tune(Cello::open(string) * 2f32.powf(cents.clamp(-100.0, 100.0) / 1200.0));
        }
    }

    /// The wave impedance of `string` (kg/s).
    pub fn z(&self, string: usize) -> f32 {
        self.strings.get(string).map_or(1.0, Str::z)
    }

    /// The open pitch of `string` (Hz).
    pub fn open(string: usize) -> f32 {
        STRUNG.get(string).map_or(0.0, |s| s.hz)
    }

    /// How the bow's weight falls on the strings: the hair is a straight
    /// line leaning at `angle` over strings that lie on an arc, and sinks
    /// until what it presses holds its weight.
    pub fn weight(angle: f32, force: f32) -> [f32; STRINGS] {
        let mut under = [0.0f32; STRINGS];
        for (s, h) in under.iter_mut().enumerate() {
            *h = ARC * (1.0 - (angle - Bow::on(s as f32)).cos());
        }
        let mut share = [0.0f32; STRINGS];
        if force.is_nan() || force <= 0.0 {
            return share;
        }
        // The depth at which the strings it has reached hold the weight:
        // reached in order of how far under they lie.
        let mut order = [0usize, 1, 2, 3];
        order.sort_by(|a, b| {
            let (ha, hb) = (under.get(*a), under.get(*b));
            ha.partial_cmp(&hb).unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut depth = 0.0;
        let mut sum = 0.0;
        for (n, s) in order.iter().enumerate() {
            let h = under.get(*s).copied().unwrap_or(0.0);
            if n > 0 && depth <= h {
                break;
            }
            sum += h;
            depth = (force / SPRING + sum) / (n + 1) as f32;
        }
        for (w, h) in share.iter_mut().zip(&under) {
            *w = SPRING * (depth - h).max(0.0);
        }
        share
    }

    /// One sample: what two microphones hear.
    pub fn run(&mut self, bow: &Bow, hand: &Hand) -> [f32; EARS] {
        // (A bow that is nowhere is off the strings; one that asks for
        // more than an arm has is held to an arm's most.)
        let whole = [bow.speed, bow.force, bow.place, bow.angle, bow.along, bow.flat];
        let bow = if whole.iter().all(|v| v.is_finite()) {
            Bow {
                speed: bow.speed.clamp(-4.0, 4.0),
                force: bow.force.clamp(0.0, 40.0),
                place: bow.place.clamp(0.01, 0.3),
                ..*bow
            }
        } else {
            Bow::UP
        };
        let weight = Cello::weight(bow.angle, bow.force);
        let a = bow.along.clamp(0.03, HAIR - 0.03);
        let spring = HAIR_EA * (1.0 / a + 1.0 / (HAIR - a));
        let mut arriving = [0.0f32; STRINGS];
        let played = hand.stops.iter().zip(&weight).zip(&mut arriving);
        for (s, ((stops, force), out)) in self.strings.iter_mut().zip(played) {
            let hair = (*force > 0.0).then(|| Hair {
                speed: bow.speed,
                force: *force,
                at: bow.place / LENGTH * s.open(),
                wide: RIBBON * bow.flat.clamp(0.05, 1.0) / LENGTH * s.open(),
                spring,
            });
            *out = s.arrive(stops, hair);
        }
        let (bridge, heard) = self.body.run(arriving);
        for (s, v) in self.strings.iter_mut().zip(&bridge) {
            s.depart(*v);
        }
        heard
    }

    /// For whoever measures: the bow's force along string `string` now
    /// (N), how fast that string slides under the hair (m/s; 0 stuck), and
    /// the string's pull on the bridge (N).
    pub fn felt(&self, string: usize) -> (f32, f32, f32) {
        self.strings
            .get(string)
            .map_or((0.0, 0.0, 0.0), |s| (s.pull, s.slip, s.force(0.0)))
    }

    /// How readily the bridge moves at `hz` under `string` (m/s a newton).
    pub fn ready(&self, hz: f32, string: usize) -> f32 {
        self.body.ready(self.rate, hz, string)
    }

    /// Whether anything of it still moves.
    pub fn sounds(&self) -> bool {
        self.body.sounds() || self.strings.iter().any(Str::sounds)
    }

    /// Everything stopped dead.
    pub fn still(&mut self) {
        self.body.still();
        for s in &mut self.strings {
            s.still();
        }
    }
}

/// For whoever measures: whether a string moved as a well-bowed string
/// does over a stretch of samples (four periods or more). `slipping` is
/// whether it slid under the hair at each sample ([`Cello::felt`]),
/// `period` its period in samples. Well bowed (Helmholtz's motion), the
/// string lets go of the hair once a period, for one stretch: so its
/// sliding, laid over one period, is one heap (seven tenths of it or
/// more; a little may lie either side, where the corner's ripples shake
/// the string loose for a moment), and it slides at all, and less than
/// half the time.
pub fn one_slip(slipping: &[bool], period: f32) -> bool {
    const BINS: usize = 40;
    let mut when = [0u32; BINS];
    for (i, s) in slipping.iter().enumerate() {
        let phase = (i as f32 / period).fract();
        if *s && let Some(b) = when.get_mut((phase * BINS as f32) as usize % BINS) {
            *b += 1;
        }
    }
    let all: u32 = when.iter().sum();
    let top = when.iter().copied().max().unwrap_or(0);
    let share = all as f32 / slipping.len().max(1) as f32;
    if !(share > 0.01 && share < 0.5) {
        return false;
    }
    // The heaps: runs of places where it slides more than a tenth as
    // often as where it slides most, round the period's end too.
    let high = |k: usize| when.get(k % BINS).copied().unwrap_or(0) * 10 > top;
    let Some(start) = (0..BINS).find(|k| !high(*k)) else {
        return false;
    };
    let (mut most, mut heap) = (0u32, 0u32);
    for k in start..start + BINS {
        if high(k) {
            heap += when.get(k % BINS).copied().unwrap_or(0);
            most = most.max(heap);
        } else {
            heap = 0;
        }
    }
    most as f32 >= 0.7 * all as f32
}
