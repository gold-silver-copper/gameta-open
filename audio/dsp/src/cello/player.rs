//! A cellist: someone with a bow in one hand and four fingers on the other,
//! reading a line of notes and playing it on a [`Cello`]. (Or a violinist,
//! a violist, a bassist: the same player on an instrument of another
//! [`Size`], with that size's hand and bow.)
//!
//! The score says what and when; the player decides how, as a player does,
//! before playing a note:
//!
//! - **where each note lies**: which string, which finger, the hand in
//!   which position, so that the hand moves as little as it can, crosses
//!   as few strings, and uses an open string where there is one;
//! - **how the bow is shared out**: each stroke goes the other way to the
//!   last; a stroke has only the bow's length to spend, so a long stroke
//!   is slower and nearer the bridge for the same loudness, and the bow is
//!   steered back toward its middle when it has wandered to an end;
//! - **how hard to press**: enough for the string to keep its one slip a
//!   period at that speed and place, more for a harder tone.
//!
//! Then the body does it, continuously: the arm turns the bow over a few
//! hundredths of a second at each change, easing its weight through the
//! turn; it leans the bow from string to string ahead of the note, so
//! that two strings sound together for a moment in a crossing; fingers
//! land a little before the bow needs them and hammer down or peel off
//! under a slur; a finger that is not needed stays where it is, and its
//! string rings on; the hand rocks a held note once it has had time to
//! settle; and nothing is ever quite still: speed, weight and place
//! wander, and every finger lands a few cents from true.

use super::string::{FIRM, STOPS, Stop};
use super::{Bow, Cello, Finger, Hand, STRINGS, Size};
use crate::noise::White;

/// What the bow hand does for a note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stroke {
    /// The bow drawn for as long as the note lasts.
    #[default]
    Drawn,
    /// No bow: a finger draws the string aside and lets it go
    /// (pizzicato, [`Pizzicato`]). The note then lasts as long as the
    /// string rings under its stopping finger, whatever is written.
    Plucked,
    /// The bow shaken: small quick strokes back and forth near its tip
    /// for as long as the note lasts, its weight on the string
    /// throughout (the arm's own tremolo, [`Tremolo`]). A tremolo written
    /// stroke by stroke needs no word: it is a row of short notes, and
    /// each is bowed the other way to the last as any note is.
    Shaken,
    /// A short stroke: the bow bites, moves for a moment and stops on the
    /// string, its weight still on. The still hair holds the string and
    /// stops its sound, however long the note is written (staccato,
    /// [`Staccato`]).
    Short,
}

/// Where a finger plucks: this share of the string's whole length from
/// the bridge (over the end of the fingerboard), and never past four
/// tenths of what sounds. How far aside a plain pizzicato draws the
/// string there: this share of its length (3 mm on a cello). How long a
/// finger takes to settle on a string (seconds), and how long to draw it
/// aside: this many periods of the instrument's lowest string (drawn
/// quicker, the drawing itself is heard: it is a push on the bridge as
/// the letting go is). And how deep in the fingertip the string lies (m):
/// the hold lets go over the time the string, free at once, would take to
/// move that far.
const PLUCKS: f32 = 0.2;
const ASIDE: f32 = 0.004;
const LAYS: f32 = 0.002;
const DRAWS: f32 = 1.5;
const PAD: f32 = 0.001;

/// A pizzicato, as a finger makes it: laid on the string, drawn aside,
/// its hold let go. On which string, how far from the bridge (m), how
/// fast the finger moves across (m/s), for how long it draws and how
/// long its letting go takes (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pizzicato {
    pub string: usize,
    pub place: f32,
    pub speed: f32,
    pub draws: f32,
    pub lets: f32,
}

impl Pizzicato {
    /// How long a finger takes to draw a string of an instrument of
    /// `size` aside (seconds): what a player who has no warning of a note
    /// is late by, and one who has starts early by.
    pub fn time(size: &Size) -> f32 {
        DRAWS / size.hz(0).max(20.0)
    }

    /// A pizzicato on `string` of an instrument of `size`, `sounding` of
    /// the string's length left to sound by the finger that stops it (1:
    /// open), `loud` dB from a plain one, the string drawn aside over
    /// `draws` seconds ([`Pizzicato::time`]). (A louder one is also let go
    /// more sharply: a string pulled harder slides out from under the
    /// finger sooner.)
    pub fn of(size: &Size, string: usize, sounding: f32, loud: f32, draws: f32) -> Pizzicato {
        let sounding = sounding.clamp(0.05, 1.0) * size.length;
        let place = (PLUCKS * size.length).min(0.4 * sounding);
        let far = ASIDE * size.length * 10f32.powf(loud.clamp(-40.0, 20.0) / 20.0);
        // The string pulls back as a spring does (its tension, over the
        // lengths either side of the finger) and slides under the finger
        // as under a damper: it has slid back a little by the time it is
        // let go, which a hand allows for. (The finger's speed swells and
        // falls over the draw: half its most, on average.)
        let z = size.z(string);
        let spring =
            2.0 * size.length * size.hz(string) * z * (1.0 / place + 1.0 / (sounding - place));
        let slides = 2.0 * FIRM * z / spring;
        let draws = draws.max(1e-3);
        Pizzicato {
            string,
            place,
            speed: 2.0 * far / draws * (0.5 * draws / slides).exp(),
            draws,
            // (Free at once under a pull F, the string moves off at
            // F / 2Z.)
            lets: PAD * 2.0 * z / (spring * far),
        }
    }

    /// How long all of it takes, from the finger's first touch to the
    /// string's being free (seconds).
    pub fn takes(&self) -> f32 {
        LAYS + self.draws + self.lets
    }

    /// The finger, `t` seconds after it first touches the string.
    pub fn finger(&self, t: f32) -> Finger {
        let held = LAYS + self.draws;
        let firm = if t < held {
            t / LAYS
        } else {
            1.0 - (t - held) / self.lets.max(1e-5)
        };
        let s = ((t - LAYS) / self.draws).clamp(0.0, 1.0);
        let swell = (std::f32::consts::PI * s).sin();
        Finger {
            string: self.string,
            place: self.place,
            speed: self.speed * swell * swell,
            firm: firm.clamp(0.0, 1.0),
        }
    }
}

/// How many strokes a second an arm shakes a bow by itself, and the
/// fewest periods of its note a stroke lasts (a string takes its time to
/// speak: a double bass's tremolo is slower). What share of a stroke the
/// bow spends turning; and where on the hair it is shaken: this share of
/// the hair from the frog (near the tip, where a bow is lightest).
const SHAKES: f32 = 13.0;
const SPEAKS: f32 = 6.0;
const TURNS: f32 = 0.4;
const TIP: f32 = 0.8;

/// The arm's own tremolo: the bow going back and forth, each stroke this
/// long (seconds). Only the bow's speed is its: the weight stays on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tremolo {
    pub stroke: f32,
}

impl Tremolo {
    /// On a note of `hz`, for as long as it lasts.
    pub fn of(hz: f32) -> Tremolo {
        Tremolo {
            stroke: (1.0 / SHAKES).max(SPEAKS / hz.max(20.0)),
        }
    }

    /// On a note of `hz` known to last `len` seconds: a whole number of
    /// strokes (two at least), the last ending as the note does.
    pub fn lasting(hz: f32, len: f32) -> Tremolo {
        let strokes = (len / Tremolo::of(hz).stroke).round().max(2.0);
        Tremolo {
            stroke: len.max(1e-3) / strokes,
        }
    }

    /// How many strokes there are in `len` seconds of it.
    pub fn strokes(&self, len: f32) -> usize {
        (len / self.stroke).round().max(1.0) as usize
    }

    /// How long the bow takes to turn (seconds).
    pub fn turn(&self) -> f32 {
        TURNS * self.stroke
    }

    /// Where on the hair of an instrument of `size` it is played (m from
    /// the frog).
    pub fn along(size: &Size) -> f32 {
        TIP * size.player.hair
    }

    /// Which way the bow goes `t` seconds in and how fast, as a share of
    /// the stroke's speed: 1 the way it set off, -1 the other, through 0
    /// at each turn (every [`Tremolo::stroke`] seconds), turning as a
    /// hand does (no jerk at either end).
    pub fn way(&self, t: f32) -> f32 {
        let turn = (t / self.stroke).round();
        if turn < 1.0 {
            return 1.0;
        }
        let s = ((t - turn * self.stroke) / self.turn() + 0.5).clamp(0.0, 1.0);
        let eased = s * s * s * (10.0 + s * (6.0 * s - 15.0));
        let before = if turn as u32 % 2 == 1 { 1.0 } else { -1.0 };
        before * (1.0 - 2.0 * eased)
    }
}

/// A short stroke: from its start the bow goes for this many periods of
/// its note, and this long at least (seconds: a string takes its time to
/// speak); then it stops over this long.
const GOES: (f32, f32) = (8.0, 0.08);
const HALTS: f32 = 0.03;

/// A short stroke of the bow (staccato): for how long it goes, from the
/// note's start to its beginning to stop, and how long it takes to stop
/// (seconds). Its weight stays on the string, before and after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staccato {
    pub goes: f32,
    pub halts: f32,
}

impl Staccato {
    /// On a note of `hz` written `len` seconds long (a note too short for
    /// it is all stroke).
    pub fn of(hz: f32, len: f32) -> Staccato {
        Staccato {
            goes: (GOES.0 / hz.max(20.0))
                .max(GOES.1)
                .min(len - HALTS)
                .max(0.02),
            halts: HALTS,
        }
    }

    /// How long the bow moves, from the note's start to its being still.
    pub fn moves(&self) -> f32 {
        self.goes + self.halts
    }
}

/// A note as the score has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ask {
    /// When it starts and how long it lasts (seconds).
    pub at: f64,
    pub len: f64,
    /// Its pitch (MIDI; any fraction).
    pub pitch: f32,
    /// Under the same bow as the note before it.
    pub slur: bool,
    /// How loud, in dB from a plain mezzo-forte.
    pub loud: f32,
    /// How hard the tone: 1 plain, under it airy, over it pressed.
    pub tone: f32,
    /// How much the bow bites as the note starts: 0 none.
    pub accent: f32,
    /// How much the finger rocks it once it is held: 0 none, 1 a full
    /// vibrato.
    pub vibrato: f32,
    /// The string it is to be played on (lowest 0), where the player is
    /// not to choose.
    pub string: Option<u8>,
    /// What the bow hand does for it.
    pub how: Stroke,
    /// Where the bow is drawn, as a share of where the player draws a
    /// plain note: 1 plain; under it nearer the bridge (sul ponticello,
    /// [`PONTICELLO`]); over it out over the fingerboard (sul tasto,
    /// [`TASTO`]). The bow goes as much slower or faster, as an arm's
    /// does for the same loudness; its weight is the same.
    pub place: f32,
}

impl Ask {
    pub const fn new(at: f64, len: f64, pitch: f32) -> Ask {
        Ask {
            at,
            len,
            pitch,
            slur: false,
            loud: 0.0,
            tone: 1.0,
            accent: 0.0,
            vibrato: 0.0,
            string: None,
            how: Stroke::Drawn,
            place: 1.0,
        }
    }
}

/// Where a bow is drawn sul ponticello and sul tasto, as shares of where
/// the player draws a plain note ([`Ask::place`]): about 4 and 19
/// hundredths of the string for a player whose plain place is 10.5. And
/// how near the bridge and how far from it a bow so placed may be, as
/// shares of the string.
pub const PONTICELLO: f32 = 0.4;
pub const TASTO: f32 = 1.8;
const PLACED: (f32, f32) = (0.02, 0.25);

/// The place of a bow that would be drawn at `near` of the string,
/// placed `place` of that ([`Ask::place`]). (1 is `near` itself.)
pub fn placed(near: f32, place: f32) -> f32 {
    if !place.is_finite() {
        near
    } else {
        (near * place).clamp(PLACED.0, PLACED.1)
    }
}

/// A stroke starts with more weight than it goes on with (a string
/// speaks sooner under a bow that bites: [`super::Playing::bite`]), let
/// off over this long (seconds).
const BITES: f64 = 0.07;
/// How long the arm takes to lean the bow to the next string
/// (and to one further), and how long a finger takes to land and to lift
/// (seconds).
const LEAN: (f64, f64) = (0.070, 0.110);
const LAND: f64 = 0.012;
const LIFT: f64 = 0.022;
/// How long before a separate bow its finger is down.
const AHEAD: f64 = 0.030;
/// How long the hand waits before it rocks a held note, and how long the
/// rocking takes to grow (seconds).
const WAITS: f64 = 0.14;
const GROWS: f64 = 0.30;
/// How far a finger lands from true (cents, at most), and how far speed,
/// weight and place wander (shares).
const TRUE: f32 = 4.0;
const WANDER: (f32, f32, f32) = (0.03, 0.08, 0.04);

/// Where a note lies on the instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lies {
    pub string: u8,
    /// The finger (1 to 4; 0: the open string), and the hand's place:
    /// semitones from the nut to its first finger.
    pub finger: u8,
    pub hand: i8,
}

/// What a player has learned of an instrument by ear: how far from its
/// note each place on each string sounded under the bow, in cents (by
/// string, and by semitones over the open string; 0: the open string
/// itself, which is put right at its peg). A string under a bow does not
/// sound quite the pitch its length says: the bow's weight pulls it flat,
/// the width of the hair a little sharp, and the body, near its own
/// resonances, either way. Nobody plays in tune by measuring the string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ear {
    pub off: [[f32; Ear::PLACES]; STRINGS],
}

impl Ear {
    pub const PLACES: usize = 25;
    /// An ear that has heard nothing yet.
    pub const NEW: Ear = Ear {
        off: [[0.0; Ear::PLACES]; STRINGS],
    };

    fn at(&self, string: usize, over: f32) -> f32 {
        let k = over.round().clamp(0.0, (Ear::PLACES - 1) as f32) as usize;
        (self.off.get(string).and_then(|s| s.get(k)))
            .copied()
            .unwrap_or(0.0)
    }
}

/// How far `x` is from `hz` (cents; within 70 either way), by the lag at
/// which it is most like itself. None where it is too short to say.
fn cents_off(x: &[f32], rate: f32, hz: f32) -> Option<f32> {
    let (lo, hi) = (
        (rate / (hz * 1.041)) as usize,
        (rate / (hz / 1.041)) as usize + 1,
    );
    if lo < 2 || x.len() < 3 * hi {
        return None;
    }
    let like = |lag: usize| -> f32 { x.iter().zip(x.iter().skip(lag)).map(|(a, b)| a * b).sum() };
    let best = (lo..=hi).max_by(|a, b| like(*a).total_cmp(&like(*b)))?;
    let (a, b, c) = (like(best - 1), like(best), like(best + 1));
    let bend = a - 2.0 * b + c;
    let frac = if bend < 0.0 {
        0.5 * (a - c) / bend
    } else {
        0.0
    };
    Some(1200.0 * (rate / (best as f32 + frac.clamp(-1.0, 1.0)) / hz).log2())
}

/// A value that moves: from where it is to each target in turn, each over
/// its own time, as a hand moves (no jerk at either end).
#[derive(Clone)]
struct Track {
    keys: Vec<(f64, f32, f64)>,
    next: usize,
    from: f32,
    to: f32,
    since: f64,
    over: f64,
}

impl Track {
    fn new(start: f32) -> Track {
        Track {
            keys: Vec::new(),
            next: 0,
            from: start,
            to: start,
            since: 0.0,
            over: 0.0,
        }
    }

    /// From `at`, move to `to` over `over` seconds.
    fn key(&mut self, at: f64, to: f32, over: f64) {
        self.keys.push((at.max(0.0), to, over.max(0.0)));
    }

    fn ready(&mut self) {
        self.keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    fn value(&self, t: f64) -> f32 {
        if self.over <= 0.0 {
            return self.to;
        }
        let s = (((t - self.since) / self.over) as f32).clamp(0.0, 1.0);
        let eased = s * s * s * (10.0 + s * (6.0 * s - 15.0));
        self.from + (self.to - self.from) * eased
    }

    fn at(&mut self, t: f64) -> f32 {
        while let Some((at, to, over)) = self.keys.get(self.next).copied() {
            if at > t {
                break;
            }
            self.from = self.value(at);
            (self.to, self.since, self.over) = (to, at, over);
            self.next += 1;
        }
        self.value(t)
    }
}

/// A slow wander round 0, about one unit wide: noise through two
/// low-passes, as an arm's unsteadiness is.
#[derive(Clone)]
struct Wander {
    noise: White,
    a: f32,
    one: f32,
    two: f32,
    scale: f32,
}

impl Wander {
    fn new(rate: f32, hz: f32, seed: u32) -> Wander {
        let a = 1.0 - (-std::f32::consts::TAU * hz / rate).exp();
        Wander {
            noise: White::new(seed),
            a,
            one: 0.0,
            two: 0.0,
            // (What two low-passes leave of white noise, undone.)
            scale: 2.0 / a.sqrt().max(1e-6),
        }
    }

    fn step(&mut self) -> f32 {
        self.one += self.a * (self.noise.sample() - self.one);
        self.two += self.a * (self.one - self.two);
        (self.two * self.scale).clamp(-3.0, 3.0)
    }
}

/// A finger's place on a string through time.
#[derive(Clone)]
struct Slot {
    at: Track,
    firm: Track,
}

/// A held note's vibrato: on which string and slot, from when to when, how
/// wide (cents).
#[derive(Clone, Copy)]
struct Rocked {
    string: usize,
    slot: usize,
    from: f64,
    to: f64,
    wide: f32,
}

/// The cellist, with the piece planned.
#[derive(Clone)]
pub struct Cellist {
    cello: Cello,
    /// How fast this player's hand rocks a held note (a second).
    rock: f32,
    speed: Track,
    force: Track,
    place: Track,
    angle: Track,
    slots: Vec<[Slot; STOPS]>,
    rocked: Vec<Rocked>,
    rocking: usize,
    /// The pizzicatos, each with when its finger first touches the string
    /// (seconds), and the one that is next or under way.
    plucks: Vec<(f64, Pizzicato)>,
    plucking: usize,
    phase: f32,
    wander: [Wander; 4],
    lies: Vec<Lies>,
    /// The bow as it last was.
    bow: Bow,
    /// How far from true each finger was put down (cents; 0 for an open
    /// string).
    missed: Vec<f32>,
    frame: u64,
    ends: f64,
}

/// Every way `ask` can lie on an instrument of `size`, each with what it
/// costs to play there.
fn ways(ask: &Ask, size: &Size) -> Vec<(Lies, f32)> {
    let hand_of = &size.player;
    let (high, top) = (i32::from(hand_of.high), i32::from(hand_of.top));
    let mut out = Vec::new();
    for s in 0..STRINGS {
        if ask.string.is_some_and(|k| usize::from(k) != s) {
            continue;
        }
        let up = (ask.pitch - size.midi(s)).round() as i32;
        if !(0..=i32::from(hand_of.up)).contains(&up) {
            continue;
        }
        if up == 0 {
            // (An open string, the hand anywhere.)
            for hand in 1..=hand_of.high.saturating_add(1) {
                let lies = Lies {
                    string: s as u8,
                    finger: 0,
                    hand,
                };
                // (A held note that is to be rocked wants a finger.)
                out.push((lies, 0.6 * ask.vibrato));
            }
            continue;
        }
        for (finger, reach, hard) in hand_of.fingers.iter().copied() {
            let hand = up - i32::from(reach);
            if !(1..=top).contains(&hand) {
                continue;
            }
            let cost = 0.25
                + 0.12 * hand as f32
                + hard
                + if finger == 4 { 0.08 } else { 0.0 }
                + if hand > high { 1.5 } else { 0.0 }
                + if hand < i32::from(hand_of.low) {
                    0.3
                } else {
                    0.0
                };
            let lies = Lies {
                string: s as u8,
                finger,
                hand: hand as i8,
            };
            out.push((lies, cost));
        }
    }
    out
}

/// What it costs to go from `a` to `b`, `slur` under one bow, with `gap`
/// seconds from the one note's start to the other's; `shift` what moving
/// the hand costs ([`super::Playing::shift`]).
fn step(a: &Lies, b: &Lies, slur: bool, gap: f64, shift: (f32, f32)) -> f32 {
    let mut cost = 0.0;
    let moved = (i32::from(a.hand) - i32::from(b.hand)).abs() as f32;
    if moved > 0.0 {
        cost += shift.0 + shift.1 * moved;
        if slur {
            cost += 0.8;
        }
        if gap < 0.16 {
            cost += 2.0;
        }
    }
    let over = (i32::from(a.string) - i32::from(b.string)).abs() as f32;
    cost += match over as i32 {
        0 => 0.0,
        1 => 0.2,
        _ => 1.0 * over + if slur { 1.5 } else { 0.0 },
    };
    // (One finger cannot be on two strings at once: it hops.)
    if a.finger != 0 && a.finger == b.finger && a.string != b.string {
        cost += 0.8;
    }
    cost
}

/// Where each note of `asks` lies on a cello: the cheapest way through
/// all of them.
pub fn fingering(asks: &[Ask]) -> Vec<Lies> {
    fingering_of(&Size::CELLO, asks)
}

/// Where each note of `asks` lies on an instrument of `size`, under that
/// size's hand: the cheapest way through all of them.
pub fn fingering_of(size: &Size, asks: &[Ask]) -> Vec<Lies> {
    let shift = size.player.shift;
    let mut table: Vec<Vec<(Lies, f32, usize)>> = Vec::with_capacity(asks.len());
    for (i, ask) in asks.iter().enumerate() {
        let before = i
            .checked_sub(1)
            .and_then(|j| Some((table.get(j)?, asks.get(j)?)));
        let row = (ways(ask, size).into_iter())
            .map(|(lies, own)| match before {
                None => (lies, own, 0),
                Some((prev, was)) => {
                    let gap = ask.at - was.at;
                    let best = (prev.iter().enumerate())
                        .map(|(k, (from, cost, _))| {
                            (k, cost + step(from, &lies, ask.slur, gap, shift))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .unwrap_or((0, 0.0));
                    (lies, own + best.1, best.0)
                }
            })
            .collect();
        table.push(row);
    }
    let mut lies = Vec::with_capacity(asks.len());
    let mut k = (table.last())
        .and_then(|row| {
            let best = row
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.1.total_cmp(&b.1.1));
            best.map(|(k, _)| k)
        })
        .unwrap_or(0);
    for row in table.iter().rev() {
        let fallback = Lies {
            string: 0,
            finger: 0,
            hand: 1,
        };
        let (l, _, from) = row.get(k).copied().unwrap_or((fallback, 0.0, 0));
        lies.push(l);
        k = from;
    }
    lies.reverse();
    lies
}

impl Cellist {
    /// A cellist at `rate` (the cello's own: twice what is listened to, or
    /// more) who has read `asks` (in the order they start) and planned
    /// them. `seed` is the instrument and the unsteadiness of the hands.
    pub fn new(rate: f32, seed: u32, asks: &[Ask]) -> Cellist {
        Cellist::with_ear(rate, seed, asks, &Ear::NEW)
    }

    /// [`Cellist::new`], on an instrument of `size` and with that size's
    /// hand and bow.
    pub fn of(size: &Size, rate: f32, seed: u32, asks: &[Ask]) -> Cellist {
        Cellist::with_ear_of(size, rate, seed, asks, &Ear::NEW)
    }

    /// A cellist who has played `asks` through `times` times first,
    /// listening: after each time through, every place that sounded off
    /// its note is put that much the other way, and each open string is
    /// put right at its peg. The cellist, ready to play it again, and
    /// what was learned.
    pub fn rehearsed(rate: f32, seed: u32, asks: &[Ask], times: usize) -> (Cellist, Ear) {
        Cellist::rehearsed_of(&Size::CELLO, rate, seed, asks, times)
    }

    /// [`Cellist::rehearsed`], on an instrument of `size`.
    pub fn rehearsed_of(
        size: &Size,
        rate: f32,
        seed: u32,
        asks: &[Ask],
        times: usize,
    ) -> (Cellist, Ear) {
        let open: [f32; STRINGS] = std::array::from_fn(|s| size.midi(s));
        let mut ear = Ear::NEW;
        for _ in 0..times {
            let mut player = Cellist::with_ear_of(size, rate, seed, asks, &ear);
            let rate = player.cello.rate();
            let mut heard: Vec<Vec<f32>> = vec![Vec::new(); STRINGS * Ear::PLACES];
            let mut pull = Vec::new();
            let mut note = 0;
            let frames = ((player.ends + 0.1) * f64::from(rate)) as u64;
            for n in 0..frames {
                player.run();
                let t = n as f64 / f64::from(rate);
                let (Some(a), Some(l)) = (asks.get(note), player.lies.get(note).copied()) else {
                    break;
                };
                // (What is listened to: the note once it has settled.)
                let (from, to) = (a.at + 0.4 * a.len, a.at + a.len - 0.005);
                let s = usize::from(l.string);
                if t >= to {
                    let over = a.pitch - open.get(s).copied().unwrap_or(a.pitch);
                    let missed = player.missed.get(note).copied().unwrap_or(0.0);
                    let key = s * Ear::PLACES + over.round().clamp(0.0, 24.0) as usize;
                    // (What is learned is where the bow puts a note: a
                    // plucked one teaches nothing of that.)
                    if a.how != Stroke::Plucked
                        && let (Some(c), Some(h)) = (
                            cents_off(&pull, rate, crate::hz(a.pitch)),
                            heard.get_mut(key),
                        )
                    {
                        h.push(c - missed);
                    }
                    pull.clear();
                    note += 1;
                    // (Notes that start together: the first is listened to.)
                    while asks.get(note).is_some_and(|b| b.at + 0.4 * b.len < t) {
                        note += 1;
                    }
                } else if t >= from {
                    pull.push(player.cello.felt(s).2);
                }
            }
            for (key, h) in heard.iter_mut().enumerate().filter(|h| !h.1.is_empty()) {
                h.sort_by(f32::total_cmp);
                let middle = h.get(h.len() / 2).copied().unwrap_or(0.0);
                if let Some(o) = ear
                    .off
                    .get_mut(key / Ear::PLACES)
                    .and_then(|s| s.get_mut(key % Ear::PLACES))
                {
                    *o = (*o + 0.9 * middle).clamp(-80.0, 80.0);
                }
            }
        }
        (Cellist::with_ear_of(size, rate, seed, asks, &ear), ear)
    }

    /// [`Cellist::new`], with what an ear has learned of the instrument.
    pub fn with_ear(rate: f32, seed: u32, asks: &[Ask], ear: &Ear) -> Cellist {
        Cellist::with_ear_of(&Size::CELLO, rate, seed, asks, ear)
    }

    /// [`Cellist::with_ear`], on an instrument of `size`.
    pub fn with_ear_of(size: &Size, rate: f32, seed: u32, asks: &[Ask], ear: &Ear) -> Cellist {
        let how = size.player;
        let open: [f32; STRINGS] = std::array::from_fn(|s| size.midi(s));
        let mut cello = Cello::of(size, rate, seed);
        for s in 0..STRINGS {
            cello.retune(s, -ear.at(s, 0.0));
        }
        let rate = cello.rate();
        let lies = fingering_of(size, asks);
        let mut hands = White::new(seed ^ 0x51ed_270b);
        let mut speed = Track::new(0.0);
        let mut force = Track::new(0.0);
        let mut place = Track::new(how.place * size.length);
        let first = lies.first().map_or(1.5, |l| f32::from(l.string));
        let mut angle = Track::new(size.on(first));
        let slot = || Slot {
            at: Track::new(0.0),
            firm: Track::new(0.0),
        };
        let mut slots: Vec<[Slot; STOPS]> = (0..STRINGS).map(|_| [slot(), slot()]).collect();
        let mut rocked = Vec::new();
        let mut plucks = Vec::new();
        let mut missed = vec![0.0f32; asks.len()];
        // Which slot of each string holds its finger now, and which finger
        // that is (0: none down).
        let mut held = [(0usize, 0u8); STRINGS];
        // Where the bow is along its hair (m from the frog), which way it
        // goes, and the last note's end.
        let (mut along, mut way, mut last_end) = (0.5 * how.hair, -1.0f32, f64::NEG_INFINITY);
        let mut i = 0;
        while let Some(ask) = asks.get(i) {
            // The stroke: this note and every note slurred on from it. (A
            // plucked note is no stroke of the bow: it is by itself, and
            // the bow goes the way it would have gone.)
            let plucked = ask.how == Stroke::Plucked;
            // (A shaken note is by itself too: its strokes are its own.)
            let shaken = (ask.how == Stroke::Shaken)
                .then(|| Tremolo::lasting(crate::hz(ask.pitch), ask.len as f32));
            let short = (ask.how == Stroke::Short)
                .then(|| Staccato::of(crate::hz(ask.pitch), ask.len as f32));
            let mut n = 1;
            while ask.how == Stroke::Drawn
                && asks
                    .get(i + n)
                    .is_some_and(|a| a.slur && a.how == Stroke::Drawn)
            {
                n += 1;
            }
            let stroke = asks.get(i..i + n).unwrap_or(&[]);
            let where_ = lies.get(i..i + n).unwrap_or(&[]);
            if !plucked {
                way = -way;
            }
            let rested = ask.at > last_end + 0.08;
            // What each note of it wants of the bow.
            let wants: Vec<(f32, f32)> = (stroke.iter().zip(where_))
                .map(|(a, l)| {
                    let z = cello.z(usize::from(l.string));
                    // (A heavier string gives more for the same bow: the
                    // arm evens them half way.)
                    let drive = how.plain * 10f32.powf(a.loud / 20.0) * (how.even / z).sqrt();
                    let near = placed(
                        (how.place * 10f32.powf(-a.loud / 45.0)).clamp(0.05, 0.17),
                        a.place,
                    );
                    (drive * near, near)
                })
                .collect();
            // What the stroke would spend of the bow, and what it has: the
            // bow is slowed (and brought nearer the bridge, to be as loud)
            // where it would run out, and steered toward its middle.
            // (A shaken bow spends a stroke of its tremolo, and comes back.)
            let lasts = |a: &Ask| {
                shaken.map_or(short.map_or(a.len, |s| f64::from(s.moves())), |t| {
                    f64::from(t.stroke)
                })
            };
            let spends = |a: &Ask| lasts(a) as f32;
            let spend: f32 = (stroke.iter().zip(&wants))
                .map(|(a, w)| w.0 * spends(a))
                .sum();
            let room = if way > 0.0 {
                how.hair - how.ends - along
            } else {
                along - how.ends
            };
            let middle = (0.5 * how.hair - along) * way / (0.5 * how.hair);
            let steer = (1.0 + 0.35 * middle).clamp(0.7, 1.4);
            let fit = (steer)
                .min(room.max(0.02) / spend.max(1e-6))
                .clamp(0.2, 1.4);
            let mut t_bow = along;
            for (k, ((a, l), (v, near))) in stroke.iter().zip(where_).zip(&wants).enumerate() {
                let s = usize::from(l.string);
                let z = cello.z(s);
                let v = v * fit;
                let near = if a.place == 1.0 {
                    (near * fit).clamp(0.04, 0.2)
                } else {
                    (near * fit).clamp(PLACED.0, PLACED.1)
                };
                let sounding = if l.finger == 0 {
                    1.0
                } else {
                    2f32.powf(-(a.pitch - open.get(s).copied().unwrap_or(a.pitch)) / 12.0)
                };
                let press = how.weight * a.tone.clamp(0.3, 2.5) * z * v * sounding / near;
                let on = a.at;
                // How long before the note its finger is down.
                let mut ahead = AHEAD;
                if plucked {
                    // (The string is drawn aside in half the time since
                    // the note before at most, and is free as the note
                    // starts.)
                    let since =
                        (i.checked_sub(1).and_then(|j| asks.get(j))).map_or(on, |b| on - b.at);
                    let draws = Pizzicato::time(size).min(0.5 * since as f32).max(0.004);
                    let pluck = Pizzicato::of(size, s, sounding, a.loud, draws);
                    ahead += f64::from(pluck.takes());
                    plucks.push((on - f64::from(pluck.takes()), pluck));
                } else if k == 0 {
                    let bite = press * (how.bite + 0.3 * a.accent);
                    if rested {
                        // (From rest: the hair laid on the string, then
                        // drawn.)
                        force.key(on - 0.06, bite, 0.05);
                        speed.key(on - 0.01, way * v, 0.05 / f64::from(1.0 + a.accent));
                    } else {
                        // (A string speaks soonest under a bow that
                        // gathers speed gently: the heavier the string and
                        // the further the bow along its sounding length,
                        // the longer it wants. The bow slows to stillness
                        // over the end of the note before, turns, and
                        // gathers speed again, its weight on throughout.)
                        let rise = (how.rise * f64::from(z * near / sounding))
                            .max(0.03)
                            .min((0.7 * lasts(a)).max(1e-4));
                        // (After a shaken note: its last stroke.)
                        let before =
                            asks.get((i + k).wrapping_sub(1))
                                .map_or(a.len, |b| match b.how {
                                    Stroke::Shaken => f64::from(
                                        Tremolo::lasting(crate::hz(b.pitch), b.len as f32).stroke,
                                    ),
                                    _ => b.len,
                                });
                        let lead = rise.min(0.25 * before);
                        speed.key(on - lead, 0.0, lead);
                        speed.key(on, way * v, rise);
                        force.key(on - 0.1 * lead, bite, 0.5 * lead);
                        force.key(on + rise, press, rise);
                    }
                    if rested {
                        force.key(on + 0.05, press, BITES);
                    }
                } else {
                    speed.key(on - 0.02, way * v, 0.05);
                    force.key(on - 0.02, press, 0.05);
                }
                if let Some(shake) = shaken {
                    // The arm's own tremolo: at the end of each stroke the
                    // bow turns and goes the other way as fast, its weight
                    // on the string as it was. (It ends where it began, a
                    // stroke more or less.)
                    let turn = f64::from(shake.turn());
                    for j in 1..shake.strokes(a.len as f32) {
                        way = -way;
                        speed.key(
                            on + j as f64 * f64::from(shake.stroke) - 0.5 * turn,
                            way * v,
                            turn,
                        );
                    }
                    place.key(on - 0.05, near * size.length, 0.12);
                } else if let Some(brief) = short {
                    // A short stroke: the bow goes and stops where it is,
                    // on the string, its weight as it was.
                    speed.key(on + f64::from(brief.goes), 0.0, f64::from(brief.halts));
                    place.key(on - 0.05, near * size.length, 0.12);
                    t_bow += way * v * (brief.goes + 0.5 * brief.halts);
                } else if !plucked {
                    place.key(on - 0.05, near * size.length, 0.12);
                    t_bow += way * v * a.len as f32;
                }
                // The lean: to this note's string, ahead of it.
                let was = if k == 0 {
                    i.checked_sub(1)
                } else {
                    Some(i + k - 1)
                };
                let from = was.and_then(|j| lies.get(j)).map_or(l.string, |p| p.string);
                let far = (i32::from(from) - i32::from(l.string)).abs();
                if far > 0 || i + k == 0 {
                    let over = if far > 1 { LEAN.1 } else { LEAN.0 };
                    angle.key(on - 0.6 * over, size.on(f32::from(l.string)), over);
                }
                // The finger.
                let (mut now, finger) = held.get(s).copied().unwrap_or((0, 0));
                let slurred = k > 0;
                if l.finger == 0 {
                    // (An open string: whatever was on it lifts.)
                    if finger != 0
                        && let Some(sl) = slots.get_mut(s).and_then(|x| x.get_mut(now))
                    {
                        sl.firm.key(on - 0.5 * LIFT, 0.0, LIFT);
                    }
                    if let Some(h) = held.get_mut(s) {
                        *h = (now, 0);
                    }
                } else {
                    let off = TRUE * hands.sample();
                    if let Some(m) = missed.get_mut(i + k) {
                        *m = off;
                    }
                    let over = a.pitch - open.get(s).copied().unwrap_or(a.pitch);
                    // (What the ear has learned is how far the bow pulls
                    // a note: a plucked string sounds its length.)
                    let learned = if plucked { 0.0 } else { ear.at(s, over) };
                    let hz = crate::hz(a.pitch) * 2f32.powf((off - learned) / 1200.0);
                    let at = cello.stop(s, hz);
                    let lands = if slurred { on - 0.6 * LAND } else { on - ahead };
                    if finger != 0 {
                        // (The other slot: this finger lands as that one
                        // lifts. Going down the string the new one is
                        // behind the old and is there first.)
                        if let Some(old) = slots.get_mut(s).and_then(|x| x.get_mut(now)) {
                            old.firm.key(lands + 0.4 * LAND, 0.0, LIFT);
                        }
                        now = (now + 1) % STOPS;
                    }
                    if let Some(sl) = slots.get_mut(s).and_then(|x| x.get_mut(now)) {
                        sl.at.key(lands - LAND, at, 0.0);
                        sl.firm.key(lands - LAND, 0.0, 0.0);
                        sl.firm.key(lands - 0.9 * LAND, 1.0, LAND);
                    }
                    if let Some(h) = held.get_mut(s) {
                        *h = (now, l.finger);
                    }
                    if a.vibrato > 0.0 && a.len > WAITS + 0.1 {
                        rocked.push(Rocked {
                            string: s,
                            slot: now,
                            from: on + WAITS,
                            to: on + a.len,
                            wide: how.wide * a.vibrato,
                        });
                    }
                    // A finger is on one string: where this one was on
                    // another, it left that one to come here; and a hand
                    // that moves takes every finger with it.
                    for (other, h) in held.iter_mut().enumerate() {
                        let moved = was
                            .and_then(|j| lies.get(j))
                            .is_some_and(|p| p.finger != 0 && p.hand != l.hand);
                        if other != s && h.1 != 0 && (h.1 == l.finger || moved) {
                            if let Some(sl) = slots.get_mut(other).and_then(|x| x.get_mut(h.0)) {
                                sl.firm.key(lands - 1.5 * LIFT, 0.0, LIFT);
                            }
                            h.1 = 0;
                        }
                    }
                }
            }
            along = t_bow.clamp(how.ends, how.hair - how.ends);
            last_end = stroke.last().map_or(ask.at, |a| a.at + a.len);
            // (A rest after it: the bow comes off the string.)
            let next = asks.get(i + n).map_or(f64::INFINITY, |a| a.at);
            if plucked {
                // (The bow is off the string already, and the next bowed
                // note starts from rest.)
                last_end = f64::NEG_INFINITY;
            } else if next > last_end + 0.08 {
                force.key(last_end - 0.03, 0.0, 0.09);
                speed.key(last_end + 0.02, 0.0, 0.1);
            } else if asks.get(i + n).is_some_and(|a| a.how == Stroke::Plucked) {
                // (A plucked note straight after: the bow is off the
                // string before the finger is on it.)
                force.key(last_end - 0.1, 0.0, 0.05);
                speed.key(last_end - 0.05, 0.0, 0.05);
            }
            i += n;
        }
        for t in [&mut speed, &mut force, &mut place, &mut angle] {
            t.ready();
        }
        for s in slots.iter_mut().flatten() {
            s.at.ready();
            s.firm.ready();
        }
        let ends = asks.iter().map(|a| a.at + a.len).fold(0.0, f64::max);
        Cellist {
            cello,
            rock: how.rock,
            speed,
            force,
            place,
            angle,
            slots,
            rocked,
            rocking: 0,
            plucks,
            plucking: 0,
            phase: 0.0,
            wander: [
                Wander::new(rate, 2.5, seed ^ 0x1111),
                Wander::new(rate, 3.5, seed ^ 0x2222),
                Wander::new(rate, 1.5, seed ^ 0x3333),
                Wander::new(rate, 0.8, seed ^ 0x4444),
            ],
            lies,
            bow: Bow::UP,
            missed,
            frame: 0,
            ends,
        }
    }

    /// Where the player put each note.
    pub fn lies(&self) -> &[Lies] {
        &self.lies
    }

    /// The bow as it was for the last sample.
    pub fn bow(&self) -> Bow {
        self.bow
    }

    /// When the last note ends (seconds).
    pub fn ends(&self) -> f64 {
        self.ends
    }

    pub fn cello(&self) -> &Cello {
        &self.cello
    }

    /// Whether every planned note has ended and both strings and body are quiet.
    pub fn quiet(&self) -> bool {
        let t = self.frame as f64 / f64::from(self.cello.rate());
        t > self.ends + 0.15 && !self.cello.sounds()
    }

    /// The plucking finger at `t` seconds: on the string for the
    /// pizzicato that is under way, off it between them.
    fn pluck(&mut self, t: f64) -> Finger {
        while (self.plucks.get(self.plucking)).is_some_and(|(at, p)| at + f64::from(p.takes()) <= t)
        {
            self.plucking += 1;
        }
        (self.plucks.get(self.plucking).filter(|p| p.0 <= t))
            .map_or(Finger::OFF, |(at, p)| p.finger((t - at) as f32))
    }

    /// Two consecutive oversampled steps sharing one control-rate bow/hand evaluation.
    /// Bow, hand, and wander bandwidths are <15 Hz, so evaluating them once per 44.1 kHz
    /// sample instead of twice at 88.2 kHz preserves kinematics while halving control work.
    pub fn run_pair(&mut self) -> [[f32; 2]; 2] {
        let rate = self.cello.rate();
        let t = (self.frame as f64 + 0.5) / f64::from(rate);
        self.frame += 2;
        let [w_speed, w_force, w_place, w_rock] = &mut self.wander;
        let wander = WANDER;
        let bow = Bow {
            speed: self.speed.at(t) * (1.0 + wander.0 * w_speed.step()),
            force: (self.force.at(t) * (1.0 + wander.1 * w_force.step())).max(0.0),
            place: self.place.at(t) * (1.0 + wander.2 * w_place.step()),
            angle: self.angle.at(t),
            ..Bow::UP
        };
        let _ = (w_speed.step(), w_force.step(), w_place.step());
        let wr = w_rock.step();
        let _ = w_rock.step();
        self.phase += 2.0 * self.rock * (1.0 + 0.06 * wr) / rate;
        self.phase -= self.phase.floor();
        while self.rocked.get(self.rocking).is_some_and(|r| r.to <= t) {
            self.rocking += 1;
        }
        let rock = self
            .rocked
            .get(self.rocking)
            .copied()
            .filter(|r| r.from <= t);
        let mut hand = Hand::OFF;
        for (s, (slots, stops)) in self.slots.iter_mut().zip(&mut hand.stops).enumerate() {
            for (k, (slot, stop)) in slots.iter_mut().zip(stops).enumerate() {
                let mut at = slot.at.at(t);
                if let Some(r) = rock.filter(|r| r.string == s && r.slot == k) {
                    let grown = (((t - r.from) / GROWS) as f32).clamp(0.0, 1.0);
                    let fades = (((r.to - t) / 0.06) as f32).clamp(0.0, 1.0);
                    let cents = r.wide * grown * fades * (std::f32::consts::TAU * self.phase).sin();
                    if cents.abs() <= 25.0 {
                        let x = -cents * (std::f32::consts::LN_2 / 1200.0);
                        at *= 1.0 + x * (1.0 + 0.5 * x);
                    } else {
                        at *= 2f32.powf(-cents / 1200.0);
                    }
                }
                *stop = Stop {
                    at,
                    firm: slot.firm.at(t),
                };
            }
        }
        hand.pluck = self.pluck(t);
        self.bow = bow;
        let a = self.cello.run(&bow, &hand);
        let b = self.cello.run(&bow, &hand);
        [a, b]
    }

    /// The next sample of what two microphones hear.
    pub fn run(&mut self) -> [f32; 2] {
        let rate = self.cello.rate();
        let t = self.frame as f64 / f64::from(rate);
        self.frame += 1;
        let [w_speed, w_force, w_place, w_rock] = &mut self.wander;
        let wander = WANDER;
        let bow = Bow {
            speed: self.speed.at(t) * (1.0 + wander.0 * w_speed.step()),
            force: (self.force.at(t) * (1.0 + wander.1 * w_force.step())).max(0.0),
            place: self.place.at(t) * (1.0 + wander.2 * w_place.step()),
            angle: self.angle.at(t),
            ..Bow::UP
        };
        // The hand's rocking: one hand, so one phase, a little unsteady.
        self.phase += self.rock * (1.0 + 0.06 * w_rock.step()) / rate;
        self.phase -= self.phase.floor();
        while self.rocked.get(self.rocking).is_some_and(|r| r.to <= t) {
            self.rocking += 1;
        }
        let rock = self
            .rocked
            .get(self.rocking)
            .copied()
            .filter(|r| r.from <= t);
        let mut hand = Hand::OFF;
        for (s, (slots, stops)) in self.slots.iter_mut().zip(&mut hand.stops).enumerate() {
            for (k, (slot, stop)) in slots.iter_mut().zip(stops).enumerate() {
                let mut at = slot.at.at(t);
                if let Some(r) = rock.filter(|r| r.string == s && r.slot == k) {
                    let grown = (((t - r.from) / GROWS) as f32).clamp(0.0, 1.0);
                    let fades = (((r.to - t) / 0.06) as f32).clamp(0.0, 1.0);
                    let cents = r.wide * grown * fades * (std::f32::consts::TAU * self.phase).sin();
                    // (A longer string is a lower note.)
                    // Quadratic exp on the ordinary vibrato range (the
                    // omitted terms cost under 0.001 cent at 25 cents).
                    // A custom player's wider vibrato keeps the full law.
                    at *= if cents.abs() <= 25.0 {
                        let x = -cents * (std::f32::consts::LN_2 / 1200.0);
                        1.0 + x * (1.0 + 0.5 * x)
                    } else {
                        2f32.powf(-cents / 1200.0)
                    };
                }
                *stop = Stop {
                    at,
                    firm: slot.firm.at(t),
                };
            }
        }
        hand.pluck = self.pluck(t);
        self.bow = bow;
        self.cello.run(&bow, &hand)
    }
}

impl crate::Restore for Track {
    fn restore(&mut self, made: &Track) {
        self.next = made.next;
        self.from = made.from;
        self.to = made.to;
        self.since = made.since;
        self.over = made.over;
    }
}

crate::restore_fields!(Wander {
    noise,
    a,
    one,
    two,
    scale
});
crate::restore_fields!(Slot { at, firm });

impl crate::Restore for Cellist {
    fn restore(&mut self, made: &Cellist) {
        self.cello.restore(&made.cello);
        self.speed.restore(&made.speed);
        self.force.restore(&made.force);
        self.place.restore(&made.place);
        self.angle.restore(&made.angle);
        for (a, b) in self.slots.iter_mut().zip(&made.slots) {
            a.restore(b);
        }
        self.rocking = made.rocking;
        self.plucking = made.plucking;
        self.phase = made.phase;
        self.wander.restore(&made.wander);
        self.bow = made.bow;
        self.frame = made.frame;
    }
}
