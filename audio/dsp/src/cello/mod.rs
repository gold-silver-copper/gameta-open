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
        Cello {
            size: *size,
            normals: size.normals(),
            in_flight: 0,
            strings,
            body: Body::of(&size.body, rate, size.strings.map(|s| s.z), seed),
            rate,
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
crate::restore_copy!(Bow);
crate::restore_copy!(Hand);
crate::restore_copy!(Pull);
crate::restore_fields!(Cello {
    size,
    normals,
    in_flight,
    strings,
    body,
    rate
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

/// (Scratch.) What each part of an instrument costs: its body, the string that is
/// bowed, a string that only rings along. In ms for a second of sound.
pub fn split(clock: &dyn Fn() -> f64, say: &mut dyn FnMut(String)) {
    use std::hint::black_box;
    for size in Size::ALL.into_iter().chain([Size::LOW]) {
        let rate = 48_000.0 * size.over as f32;
        let n = rate as usize;
        let mut made = Cello::of(&size, rate, 1);
        let hz = size.hz(1) * 1.26;
        let mut hand = Hand::OFF;
        hand.stops[1][0] = Stop { at: made.stop(1, hz), firm: 1.0 };
        let bow = Bow { speed: 0.25, force: size.leaning_of(), place: 0.1 * size.length, angle: size.on(1.0), ..Bow::UP };
        for _ in 0..n {
            made.run(&bow, &hand);
        }
        // What goes to and fro for a second, kept for the parts by themselves.
        let mut c = made.clone();
        let (mut came, mut went) = (vec![[0.0f32; STRINGS]; n], vec![[0.0f32; STRINGS]; n]);
        let weight = c.size.pressed(bow.angle, bow.force, c.normals);
        let a = bow.along;
        let spring = size.hair_ea * (1.0 / a + 1.0 / (size.hair - a));
        let hairs = |k: usize, s: &Str| (weight[k] > 0.0).then(|| Hair {
            speed: bow.speed, force: weight[k], at: bow.place / size.length * s.open(),
            wide: size.ribbon / size.length * s.open(), grit: size.grit, spring,
        });
        for i in 0..n {
            for k in 0..STRINGS {
                let hair = hairs(k, &c.strings[k]);
                came[i][k] = c.strings[k].arrive(&hand.stops[k], hair);
            }
            went[i] = c.body.run(came[i]).0;
            for k in 0..STRINGS {
                c.strings[k].depart(went[i][k]);
            }
        }
        let loud = came.iter().map(|x| x[1].abs()).fold(0.0, f32::max);
        let mut best = [f64::MAX; 6];
        for _ in 0..7 {
            let mut c = made.clone();
            let t = clock();
            for _ in 0..n { black_box(c.run(black_box(&bow), black_box(&hand))); }
            best[0] = best[0].min(clock() - t);
            let mut body = made.body.clone();
            let t = clock();
            for x in &came { black_box(body.run(black_box(*x))); }
            best[1] = best[1].min(clock() - t);
            for k in 0..STRINGS {
                let mut s = made.strings[k].clone();
                let hair = hairs(k, &s);
                let t = clock();
                for w in &went {
                    black_box(s.arrive(black_box(&hand.stops[k]), hair));
                    s.depart(w[k]);
                }
                best[2 + k] = best[2 + k].min(clock() - t);
            }
        }
        let idle = (best[2] + best[4] + best[5]) / 3.0;
        let sum = best[1..].iter().sum::<f64>();
        say(format!("BOW|{}|whole {:.1}|body {:.1} = {:.0} %|bowed string {:.1} = {:.0} %|an idle string {:.1} = {:.0} %|parts together {:.1}|pressed {:?}|loudest {loud:.4}", size.name,
            best[0], best[1], 100.0 * best[1] / best[0], best[3], 100.0 * best[3] / best[0], idle, 100.0 * idle / best[0], sum, weight));
    }
}

impl Size {
    fn leaning_of(&self) -> f32 {
        if self.length < 0.5 { 0.6 } else { 1.2 }
    }
}
