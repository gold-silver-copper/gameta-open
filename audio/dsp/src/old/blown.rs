//! Whoever blows: what a brass player and a woodwind player do alike,
//! whatever their mouth is on ([`crate::old::brass`], [`crate::wind`]). A breath
//! that rises and stops, a tongue that shuts it off and lets it go, an ear
//! that hears how far the tube is off the note, vibrato, and the drift that
//! nobody holds still.

use crate::filter::Biquad;
use crate::modulate::Rock;
use crate::noise::White;
use crate::part::Part as _;
use crate::smooth::coef;
use crate::old::tube::{Breath, Expression};
use std::f32::consts::TAU;
use std::ops::{Deref, DerefMut};

/// Players an instrument has, each with a mouth and a tube of his own: one
/// for the note, and one whose last note still rings out under it. (Of one
/// alone the tube would change with the old note in it, which clicks.)
pub(crate) const PLAYERS: usize = 2;
/// How far vibrato asked for rocks a note either way (a lip's in semitones, a
/// reed's as a share of the breath), and how many times a second.
pub(crate) const VIBRATO: (f32, f32) = (0.12, 5.0);
/// How far the breath drifts, as a share of it; how many times a second it
/// and the lips do, and every so many samples it is worked out.
const DRIFT: f32 = 0.03;
const DRIFTS: [f32; 2] = [2.0, 3.0];
const SLOW: u64 = 32;
/// How much of what it hears the ear trims, a period.
const EAR: f32 = 0.15;

/// How deep a note is rocked where the page asks for `vibrato` times the
/// player's own, which is none: from nothing at one to all of it at four.
fn rocked(vibrato: f32) -> f32 {
    VIBRATO.0 * ((vibrato - 1.0) / 3.0).clamp(0.0, 1.0)
}

/// What the players of an instrument share.
#[derive(Clone, Copy)]
pub(crate) struct Lungs {
    pub expression: Expression,
    pub rate: f32,
    /// How fast the breath follows the player, a sample: a stop, and a
    /// tongue shutting it off.
    pub stop: f32,
    pub quick: f32,
    /// How fast vibrato grows once it starts, and the samples before.
    pub swell: f32,
    pub wait: u32,
}
crate::restore_copy!(Lungs);

impl Lungs {
    pub fn new(rate: f32) -> Lungs {
        Lungs {
            expression: Expression::new(1.0, 0.0, 1.0, 1.0),
            rate,
            stop: coef(rate, 0.012),
            quick: coef(rate, 0.002),
            swell: coef(rate, 0.2),
            wait: (0.25 * rate) as u32,
        }
    }
}

crate::restored! {
    /// The ear of who plays a tube, or voices a pipe: how far it has trimmed
    /// it; what it hears (the note and what is near it, not its harmonics),
    /// the last sample of that and the samples since it last rose through
    /// nothing.
    #[derive(Clone, Debug)]
    pub(crate) struct Ear {
        pub lean: f32,
        hears: Biquad,
        last: f32,
        since: f32,
    }
}

impl Ear {
    pub fn new(rate: f32) -> Ear {
        Ear {
            lean: 0.0,
            hears: Biquad::bandpass(rate, 440.0, 4.0),
            last: 0.0,
            since: 0.0,
        }
    }

    /// It listens for `hz`.
    pub fn tuned(&mut self, hz: f32) {
        self.hears.set(&[hz, 4.0, 0.0]);
    }

    /// Each time what it hears of `sound` rises through nothing a period has
    /// gone by: how far (a logarithm of pitch) that is under a note of `turns`
    /// periods a sample.
    pub fn hears(&mut self, sound: f32, turns: f32) -> Option<f32> {
        let now = self.hears.run(sound);
        self.since += 1.0;
        let rose = self.last <= 0.0 && now > 0.0;
        let off = rose.then(|| {
            let part = now / (now - self.last).max(1e-9);
            let period = self.since - part;
            self.since = part;
            (period * turns).ln()
        });
        self.last = now;
        off
    }

    /// The tube trimmed by a share of that, no further than `most`.
    pub fn trims(&mut self, off: f32, most: f32) {
        self.lean = (self.lean + EAR * off).clamp(-most, most);
    }
}

crate::restored! {
    /// One who blows.
    #[derive(Clone)]
    pub(crate) struct Blower {
        /// The note that sounds or is being moved to (Hz).
        pub note: f32,
        pub ear: Ear,
        /// The breath in the mouth now, the note's own, and how fast a
        /// tongued start reaches it.
        pub mouth: f32,
        pub press: f32,
        pub tongue: f32,
        /// How much of it the tongue lets go at once, and how fast the player
        /// blows it up to the rest, a sample.
        pub bite: f32,
        pub opens: f32,
        /// The push a tongued note starts with, and the samples it lasts.
        pub pushed: f32,
        pub burst: u64,
        pub breath: Breath,
        pub vib: Rock,
        /// How many times a second this note is rocked, vibrato asked.
        pub rocks: f32,
        /// The drift of the breath and of the lips, each about nothing.
        pub drift: [f32; 2],
        /// Samples since the note began, those it has left, those a short
        /// note is blown, those the tongue is shut for.
        pub t: u64,
        pub hold: u64,
        pub short: u64,
        pub shut: u32,
        /// What a listener gets of the note.
        pub level: f32,
        pub noise: White,
        /// How loud the tube is.
        pub follow: f32,
        /// When the note was asked for, of all of the instrument's.
        pub age: u64,
    }
}

/// How much of its breath a note has at once, begun `attack` harder than the
/// player's own way, `own`: let in softly (-1) a fifth, as hard as he can (1)
/// all.
pub(crate) fn bites(own: f32, attack: f32) -> f32 {
    match attack <= 0.0 {
        true => own + (own - 0.2) * attack,
        false => own + (1.0 - own) * attack,
    }
}

impl Blower {
    pub fn new(rate: f32, seed: u32) -> Blower {
        Blower {
            note: 440.0,
            ear: Ear::new(rate),
            mouth: 0.0,
            press: 0.0,
            tongue: 1.0,
            bite: 1.0,
            opens: 0.0,
            pushed: 0.0,
            burst: 0,
            breath: Breath::Long,
            vib: Rock::default(),
            rocks: VIBRATO.1,
            drift: [0.0; 2],
            t: 0,
            hold: 0,
            short: 0,
            shut: 0,
            level: 0.0,
            noise: White::new(seed),
            follow: 0.0,
            age: 0,
        }
    }

    /// The note `hz` begun, or taken up, for `hold` samples.
    pub fn begin(&mut self, breath: Breath, hz: f32, hold: u64, age: u64) {
        self.note = hz;
        self.ear.tuned(hz);
        (self.breath, self.t, self.hold, self.age) = (breath, 0, hold.max(1), age);
    }

    /// The breath the player is going to this sample, and how fast.
    fn blowing(&self, lungs: &Lungs) -> (f32, f32) {
        if self.hold == 0 {
            return (0.0, lungs.stop);
        }
        // (The tongue is shut: a note tongued on a mouth still blowing.)
        if self.shut > 0 {
            return (0.0, lungs.quick);
        }
        // (A push: the breath held up behind the tongue; of which, let go in
        // part, the breath comes as the note's does.)
        if self.t < self.burst {
            let whole = self.bite >= 1.0;
            return (self.pushed, if whole { lungs.quick } else { self.tongue });
        }
        // (The tongue lets go of so much of the breath at once, and the
        // player blows the note up to the rest.)
        let left = match self.bite < 1.0 {
            true => (1.0 - self.bite) * (-(self.t as f32) * self.opens).exp(),
            false => 0.0,
        };
        (self.press * (1.0 - left), self.tongue)
    }

    /// One sample of breath, straying `strays` times as far as a player
    /// does: the breath he is going to.
    pub fn breathe(&mut self, lungs: &Lungs, strays: f32) -> f32 {
        self.shut = self.shut.saturating_sub(1);
        // (A short note is over once it has been blown, however long it was
        // written: its player is free when the tube has rung out.)
        if self.breath == Breath::Staccato && self.t >= self.short {
            self.hold = 0;
        }
        if strays > 0.0 && self.t.is_multiple_of(SLOW) {
            for (drift, hz) in self.drift.iter_mut().zip(DRIFTS) {
                // (Of the size of one at any rate.)
                let slow = TAU * hz * SLOW as f32 / lungs.rate;
                *drift += (6.0 * slow).sqrt() * self.noise.sample() - slow * *drift;
            }
        }
        let [wavers, _] = self.drift;
        let (to, speed) = self.blowing(lungs);
        let to = to * (1.0 + DRIFT * strays * wavers).max(0.0);
        self.mouth += (to * lungs.expression.breath - self.mouth) * speed;
        to
    }

    /// What the note is rocked by now, `rock` times as quick as the player's
    /// own (as quick as is asked now, each note a little its own).
    pub fn rocked(&mut self, lungs: &Lungs, rock: f32) -> f32 {
        let speed = self.rocks * rock / lungs.rate;
        self.vib.depth_to = rocked(lungs.expression.vibrato);
        (self.vib.rate, self.vib.rate_to) = (speed, speed);
        self.vib.step(lungs.swell)
    }

    /// The ear trims the tube by what it hears of `sound`, the pressure at the
    /// mouth, against the note (`bend` times it just now), no further than
    /// `most`. What is `window` off or more is another note.
    pub fn listen(&mut self, lungs: &Lungs, sound: f32, bend: f32, window: f32, most: f32) {
        let off = self.ear.hears(sound, self.note * bend / lungs.rate);
        if let Some(off) = off.filter(|off| self.hold > 0 && off.abs() < window) {
            self.ear.trims(off, most);
        }
    }

    /// A sample gone by, the tube as loud as `sound`.
    pub fn passes(&mut self, sound: f32) {
        self.hold = self.hold.saturating_sub(1);
        self.t += 1;
        self.follow = sound.max(self.follow * 0.9995);
    }

    /// As it is `age` samples into its note: the breath at its pressure, its
    /// vibrato grown.
    pub fn enter(&mut self, lungs: &Lungs, age: u64) {
        self.t = age;
        self.mouth = self.press * lungs.expression.breath;
        self.vib.grown(age);
    }

    /// Its note let go: it ends as a breath ends.
    pub fn let_go(&mut self) {
        self.hold = self.hold.min(1);
    }
}

/// Who has played last.
pub(crate) fn last<P: Deref<Target = Blower>>(players: &[P]) -> Option<&P> {
    players.iter().max_by_key(|p| p.age)
}

/// Who plays a note of `hz`: `slurred`, who has played last; else who is on
/// that note already, else who is free, else who stopped first.
pub(crate) fn taker<P>(players: &mut [P], slurred: bool, hz: f32) -> Option<&mut P>
where
    P: DerefMut<Target = Blower>,
{
    match slurred {
        true => players.iter_mut().max_by_key(|p| p.age),
        false => players
            .iter_mut()
            .min_by_key(|p| (!crate::same_note(p.note, hz), p.hold > 0, p.age)),
    }
}
