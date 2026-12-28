//! A cello, as a thing: four strings over a bridge on a body, a bow, and
//! the fingers of a hand. And its family: the same thing at a violin's
//! size, a viola's and a double bass's ([`Size`]).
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
pub mod feel;
pub mod friction;
pub mod player;
pub mod size;
pub mod string;
pub mod stroke;

pub use body::{Body, EARS, STRINGS};
pub use feel::Feel;
pub use player::{Ask, Cellist, Ear, Lies, Turns};
pub use size::{Playing, Size, Wood};
pub use string::{STOPS, Stop, Strung};
pub use stroke::{Bowing, Drawing, Pluck};
use string::{Hair, Str};

/// The cello's own figures ([`Size::CELLO`]): its strings' sounding
/// length, nut to bridge (m); the angle from one string to the next over
/// the bridge (radians); how long the bow's hair is (m).
pub const LENGTH: f32 = Size::CELLO.length;
pub const APART: f32 = Size::CELLO.apart;
pub const HAIR: f32 = Size::CELLO.hair;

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
    /// string at -1.5 of that. ([`Bow::on`]; [`Size::on`] for a size
    /// that is not the cello's.)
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

    /// The angle of a bow level on string `string` of a cello (lowest 0;
    /// between two strings for a half: 1.5 is the middle pair's double
    /// stop).
    pub fn on(string: f32) -> f32 {
        (string - 1.5) * APART
    }
}

/// The hands this sample: the left hand's fingers on each string, and what
/// pulls each string aside, a fingertip's pluck or the stick's blow (none
/// under the ordinary bow).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub stops: [[Stop; STOPS]; STRINGS],
    pub pulls: [Pull; STRINGS],
}

/// A push across a string: how far from the bridge (m), and how hard (N,
/// its sign the way it goes). What is pulled aside slowly and let go at
/// once is plucked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub place: f32,
    pub force: f32,
}

impl Pull {
    pub const NONE: Pull = Pull { place: 0.1, force: 0.0 };
}

impl Hand {
    /// A hand off the strings.
    pub const OFF: Hand = Hand {
        stops: [[Stop::OFF; STOPS]; STRINGS],
        pulls: [Pull::NONE; STRINGS],
    };
}

/// The cello, or another of its family ([`Size`]).
#[derive(Clone, Debug)]
pub struct Cello {
    size: Size,
    normals: [(f32, f32); 2],
    in_flight: u32,
    strings: Vec<Str>,
    body: Body,
    rate: f32,
    slow: Option<body::Slow>,
}

impl Cello {
    /// A cello at `rate`; `seed` draws its body's plate modes and its
    /// rosin. Nothing allocates after this.
    pub fn new(rate: f32, seed: u32) -> Cello {
        Cello::of(&Size::CELLO, rate, seed)
    }

    /// An instrument of `size` at `rate`, as [`Cello::new`] makes a cello.
    pub fn of(size: &Size, rate: f32, seed: u32) -> Cello {
        let rate = crate::rate(rate);
        let strings = (size.strings.iter().enumerate())
            .map(|(i, s)| Str::new(rate, *s, seed ^ (i as u32 * 7919 + 17)))
            .collect();
        let made = |rate| Body::of(&size.body, rate, size.strings.map(|s| s.z), seed);
        let (body, slow) = match CASE.load(std::sync::atomic::Ordering::Relaxed) {
            0 => (made(rate), None),
            case => {
                let (b, s) = made(rate).slowed(made(0.5 * rate), case == 1);
                (b, Some(s))
            }
        };
        Cello {
            size: *size,
            normals: size.normals(),
            in_flight: 0,
            strings,
            body,
            rate,
            slow,
        }
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// Which of the family it is.
    pub fn size(&self) -> &Size {
        &self.size
    }

    /// Where a finger goes on `string` for it to sound `hz`: the sounding
    /// length it leaves ([`Stop::at`]). (At the string's open pitch or
    /// under: the nut.)
    pub fn stop(&self, string: usize, hz: f32) -> f32 {
        self.strings
            .get(string)
            .map_or(0.0, |s| s.length(hz).min(s.open()))
    }

    /// The first nodes of partials 2 to 15 of `string` sounding `hz`, the furthest
    /// from the bridge first (m from it): where a bow is clear of whistling.
    /// (With the middle of its hair on one, 28 strokes in a hundred let a high
    /// partial or a second slip grow; half way between two, 52; wherever the
    /// player's own place was, 47. Five sizes, every string, six notes, three
    /// weights, 26 places. The box has no part in it.)
    pub fn nodes(&self, string: usize, hz: f32) -> [f32; 14] {
        let node = |s: &Str, k: usize| s.node(hz, k as f32 + 2.0) * self.size.length / s.open();
        self.strings.get(string).map_or([0.0; 14], |s| std::array::from_fn(|k| node(s, k)))
    }

    /// How far from `k` times the note partial `k` of `string` lies by itself,
    /// stopped to sound `hz` ([`Str::stretched`]).
    pub fn stretched(&self, string: usize, hz: f32, k: f32) -> f32 {
        self.strings.get(string).map_or(1.0, |s| s.stretched(hz, k))
    }

    /// A peg turned: `string` tuned `cents` from where it was made.
    pub fn retune(&mut self, string: usize, cents: f32) {
        let made = self.size.hz(string);
        if let Some(s) = self.strings.get_mut(string) {
            s.tune(made * 2f32.powf(cents.clamp(-100.0, 100.0) / 1200.0));
        }
    }

    /// Where a finger that stops a string leaves `hz` sounding is, as a
    /// share of the string from the bridge (1 for an open string).
    pub fn sounding(&self, string: usize, hz: f32) -> f32 {
        let open = self.strings.get(string).map_or(1.0, Str::open);
        (self.stop(string, hz) / open.max(1.0)).clamp(0.0, 1.0)
    }

    /// Its body as loud as `other`'s under `notes` ([`Body::loud`]): which of
    /// them fall on a mode is worth up to 8 dB.
    pub fn as_loud_as(&mut self, other: &Cello, notes: &[(usize, f32, f64)]) {
        let [own, wanted] = [&self.body, &other.body].map(|b| b.loud(self.rate, notes));
        if own > 0.0 {
            self.body.louder((wanted / own).sqrt());
        }
    }

    /// The strings as old as `age` says: -1 new, 0 as they were made, 1 dead.
    /// An old string loses its top sooner, and its pitch is kept.
    pub fn age(&mut self, age: f32) {
        for s in &mut self.strings {
            s.age(age);
        }
    }

    /// A mute on the bridge ([`Body::mute`]): 0 none, 1 a heavy one.
    pub fn mute(&mut self, on: f32) {
        self.body.mute(on);
    }

    /// `string` already singing `hz` under `bow`, as if it had been drawn for
    /// a while ([`Str::sing`]).
    pub fn sing(&mut self, string: usize, hz: f32, bow: &Bow) {
        let at = self.stop(string, hz);
        let (place, whole) = (bow.place, self.size.length * self.sounding(string, hz));
        if let Some(s) = self.strings.get_mut(string) {
            s.sing(at, bow.speed, place / whole.max(1e-3));
        }
        self.in_flight = (self.rate / 20.0) as u32 + 16;
    }

    /// The wave impedance of `string` (kg/s).
    pub fn z(&self, string: usize) -> f32 {
        self.strings.get(string).map_or(1.0, Str::z)
    }

    /// The open pitch of `string` of a cello (Hz). ([`Size::hz`] for any
    /// of the family.)
    pub fn open(string: usize) -> f32 {
        Size::CELLO.hz(string)
    }

    /// How a bow's weight falls on a cello's strings ([`Size::weight`]).
    pub fn weight(angle: f32, force: f32) -> [f32; STRINGS] {
        Size::CELLO.weight(angle, force)
    }

    /// One sample: what two microphones hear.
    pub fn run(&mut self, bow: &Bow, hand: &Hand) -> [f32; EARS] {
        // (A bow that is nowhere is off the strings; one that asks for
        // more than an arm has is held to an arm's most.)
        let pulled = hand.pulls.iter().any(|p| p.force != 0.0);
        if bow.force <= 0.0 && !pulled && !self.sounds() {
            return [0.0; EARS];
        }
        let whole = [bow.speed, bow.force, bow.place, bow.angle, bow.along, bow.flat];
        let bow = if whole.iter().all(|v| v.is_finite()) {
            Bow {
                speed: bow.speed.clamp(-4.0, 4.0),
                force: bow.force.clamp(0.0, 40.0),
                place: bow.place.clamp(0.01, 0.3_f32.min(0.45 * self.size.length)),
                ..*bow
            }
        } else {
            Bow::UP
        };
        let size = &self.size;
        let weight = if bow.force > 0.0 {
            // The followers measure arrivals, not waves still travelling
            // from the bow. Allow a round trip at the lowest tuning (20 Hz)
            // before consulting them, even for a one-sample impulse.
            self.in_flight = (self.rate / 20.0) as u32 + 16;
            size.pressed(bow.angle, bow.force, self.normals)
        } else {
            self.in_flight = self.in_flight.saturating_sub(1);
            [0.0; STRINGS]
        };
        if pulled {
            self.in_flight = (self.rate / 20.0) as u32 + 16;
        }
        let a = bow.along.clamp(0.03, size.hair - 0.03);
        let spring = size.hair_ea * (1.0 / a + 1.0 / (size.hair - a));
        let mut arriving = [0.0f32; STRINGS];
        let played = (hand.stops.iter().zip(&hand.pulls)).zip(&weight).zip(&mut arriving);
        for (s, (((stops, pull), force), out)) in self.strings.iter_mut().zip(played) {
            if pull.force != 0.0 && pull.force.is_finite() && pull.place.is_finite() {
                let at = pull.place.clamp(0.0, size.length) / size.length * s.open();
                s.pull_aside(at, pull.force.clamp(-40.0, 40.0));
            }
            let hair = (*force > 0.0).then(|| Hair {
                speed: bow.speed,
                force: *force,
                at: bow.place / size.length * s.open(),
                wide: size.ribbon * bow.flat.clamp(0.05, 1.0) / size.length * s.open(),
                grit: size.grit,
                spring,
            });
            *out = s.arrive(stops, hair);
        }
        let (bridge, heard) = match &mut self.slow {
            None => self.body.run(arriving),
            Some(how) => self.body.run_slow(how, arriving),
        };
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
        self.in_flight != 0 || self.body.sounds() || self.strings.iter().any(Str::sounds)
    }

    /// Everything stopped dead.
    pub fn still(&mut self) {
        self.in_flight = 0;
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

crate::restore_copy!(Size);
impl crate::Restore for Option<body::Slow> {
    fn restore(&mut self, made: &Self) {
        *self = *made;
    }
}
crate::restore_copy!(Bow);
crate::restore_copy!(Hand);
crate::restore_copy!(Pull);
crate::restore_fields!(Cello {
    size,
    normals,
    in_flight,
    strings,
    body,
    rate,
    slow
});

/// A bow can leave before the first wave reaches the bridge. Silence at
/// the microphones then must not freeze the wave in the delay line.
#[test]
fn a_brief_touch_reaches_the_bridge_after_the_bow_lifts() {
    for size in Size::ALL {
        let mut instrument = Cello::of(&size, 88_200.0, 1);
        let bow = Bow {
            speed: 0.2,
            angle: size.on(0.0),
            force: 1.0,
            ..Bow::UP
        };
        instrument.run(&bow, &Hand::OFF);
        assert!((0..4410).any(|_| {
            let [left, right] = instrument.run(&Bow::UP, &Hand::OFF);
            left.abs().max(right.abs()) > 1e-8
        }), "{} lost an impulse", size.name);
    }
}

/// (Scratch.) How the next instrument made is reckoned: 0 as ever, 1 its whole body at
/// half its rate, 2 its modes over 800 Hz.
pub static CASE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// (Scratch.) The four ways: name, its number for [`CASE`], and how many steps a sample.
pub const WAYS: [(&str, u8, usize); 4] = [("double", 0, 2), ("normal", 0, 1), ("body-normal", 1, 2), ("high-normal", 2, 2)];

fn way(case: u8) {
    CASE.store(case, std::sync::atomic::Ordering::Relaxed);
}

/// (Scratch.) A line played, at 48 kHz, stereo.
pub fn line(size: &Size, asks: &[Ask], (_, case, over): (&str, u8, usize), secs: f64) -> Vec<[f32; 2]> {
    way(case);
    let mut p = Cellist::of(size, 48_000.0 * over as f32, 7, asks);
    way(0);
    let mut down = [crate::Resampler::<2>::new(), crate::Resampler::<2>::new()];
    (0..(secs * 48_000.0) as usize)
        .map(|_| {
            if over == 1 {
                return p.run();
            }
            for _ in 0..2 {
                let [l, r] = p.run();
                down[0].push(l);
                down[1].push(r);
            }
            [down[0].down(), down[1].down()]
        })
        .collect()
}

/// (Scratch.) What each way costs, and whether four plucked strings only get quieter.
pub fn rates(clock: &dyn Fn() -> f64, say: &mut dyn FnMut(String)) {
    use std::hint::black_box;
    let few = |s: Size| Size { body: Size::LOW.body, ..s };
    let all = [("violin", Size::VIOLIN), ("cello", Size::CELLO), ("bass", Size::BASS), ("low", Size::LOW), ("bass with low's body", few(Size::BASS))];
    let ready = |size: &Size, (_, case, over): (&str, u8, usize)| {
        way(case);
        let c = Cello::of(size, 48_000.0 * over as f32, 1);
        way(0);
        c
    };
    for (name, size) in &all {
        let mut said = format!("RATE|{name}");
        for w in WAYS {
            let mut c = ready(size, w);
            let mut hand = Hand::OFF;
            hand.stops[1][0] = Stop { at: c.stop(1, size.hz(1) * 1.26), firm: 1.0 };
            let force = if size.length < 0.5 { 0.6 } else { 1.2 };
            let bow = Bow { speed: 0.25, force, place: 0.1 * size.length, angle: size.on(1.0), ..Bow::UP };
            for _ in 0..48_000 * w.2 {
                c.run(&bow, &hand);
            }
            let mut best = f64::MAX;
            for _ in 0..9 {
                let mut c = c.clone();
                let t = clock();
                for _ in 0..48_000 * w.2 {
                    black_box(c.run(black_box(&bow), black_box(&hand)));
                }
                best = best.min(clock() - t);
            }
            said += &format!("|{} {best:.1}", w.0);
        }
        say(said);
    }
    for (name, size) in &all[..3] {
        for w in WAYS {
            let mut c = ready(size, w);
            let mut hand = Hand::OFF;
            for p in &mut hand.pulls {
                *p = Pull { place: 0.17 * size.length, force: 1.0 };
            }
            let step = 48_000 * w.2;
            for _ in 0..step / 100 {
                c.run(&Bow::UP, &hand);
            }
            let mut loud = Vec::new();
            for _ in 0..40 {
                let mut sum = 0.0f64;
                for _ in 0..step / 5 {
                    let [l, r] = c.run(&Bow::UP, &Hand::OFF);
                    sum += f64::from(l * l + r * r);
                }
                loud.push(10.0 * (sum / (step / 5) as f64).max(1e-30).log10());
            }
            let mut least = f64::MAX;
            let rises = loud.iter().map(|x| { least = least.min(*x); x - least }).fold(0.0, f64::max);
            let at = |k: usize| loud.get(k).copied().unwrap_or(0.0) - loud[0];
            say(format!("PLUCK|{name}|{}|first {:.1} dB|after 1 s {:+.1}|2 s {:+.1}|4 s {:+.1}|7.8 s {:+.1}|most it ever rose {rises:.2} dB", w.0, loud[0], at(5), at(10), at(20), at(39)));
        }
    }
}
