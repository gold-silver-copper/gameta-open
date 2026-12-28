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
//! - **how the bow is drawn**: each stroke goes the other way to the last,
//!   at the pace its notes ask for, however long it is;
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

use super::size::{OUT, node_by};
use super::string::{STOPS, Stop};
use super::{Bow, Cello, Feel, Hand, Playing, STRINGS, Size};
use crate::noise::White;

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
    /// How long the finger is on its way from the note it is slurred to
    /// (seconds, late in that one; 0: the next finger simply lands).
    pub slide: f32,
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
}

/// Bench only: what a player was given (size, seed, notes, turns).
pub type Given = (Size, u32, Vec<Ask>, Turns);
thread_local! {
    pub static EXACT: std::cell::RefCell<Vec<Given>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl Ask {
    pub const fn new(at: f64, len: f64, pitch: f32) -> Ask {
        Ask {
            at,
            len,
            pitch,
            slur: false,
            slide: 0.0,
            loud: 0.0,
            tone: 1.0,
            accent: 0.0,
            vibrato: 0.0,
            string: None,
        }
    }
}

/// What the player is asked to turn while playing, each as a line over time
/// (seconds, and where it is then), read before anything is planned: how hard
/// the bow leans (1 the player's own), where it is drawn (-1 an octave of the
/// way toward the fingerboard, 1 toward the bridge), and how wide the finger
/// rocks (1 its own).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turns {
    pub force: Vec<(f64, f32)>,
    pub place: Vec<(f64, f32)>,
    pub vibrato: Vec<(f64, f32)>,
    /// How much of a heavy mute is on the bridge (0 none, 1 all of it).
    pub mute: Vec<(f64, f32)>,
    /// How fast the finger rocks, and how far the hands drift (1 their own).
    pub rock: Vec<(f64, f32)>,
    pub unsteady: Vec<(f64, f32)>,
    /// How a note begins: -1 let in softly, 1 bitten as hard as it goes.
    pub attack: Vec<(f64, f32)>,
    /// How old the strings are: -1 new, 1 dead ([`Cello::age`]).
    pub age: Vec<(f64, f32)>,
    /// The body against the size's own ([`Size::built`]), the same all through.
    pub body: [f32; 3],
}

/// Where a line is at `t`; `own` if there is none.
fn turned(line: &[(f64, f32)], t: f64, own: f32) -> f32 {
    let k = line.partition_point(|p| p.0 <= t);
    match (k.checked_sub(1).and_then(|k| line.get(k)), line.get(k)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0).max(1e-9)) as f32,
        (Some(p), None) | (None, Some(p)) => p.1,
        (None, None) => own,
    }
}

impl Turns {
    /// How near the bridge the bow is at `t`, times where it would be.
    fn near(&self, t: f64) -> f32 {
        2f32.powf(-turned(&self.place, t, 0.0))
    }

    /// Whether the bow's hand is moved between these.
    fn moves(&self, from: f64, to: f64) -> bool {
        [&self.force, &self.place].into_iter().any(|l| {
            let (a, b) = (turned(l, from, 0.0), turned(l, to, 0.0));
            a != b || l.iter().any(|p| from < p.0 && p.0 < to && p.1 != a)
        })
    }
}

/// How long the finger travels into note `i` (seconds): late in the note it is
/// slurred from, of which it leaves a quarter alone at least.
fn slid(asks: &[Ask], i: usize) -> f64 {
    let from = i.checked_sub(1).and_then(|j| asks.get(j));
    match (from, asks.get(i)) {
        (Some(from), Some(a)) if a.slur && a.slide > 0.0 && a.pitch != from.pitch => {
            f64::from(a.slide).min(0.75 * from.len)
        }
        _ => 0.0,
    }
}

/// How often a bow that is turned within a note is put anew (seconds).
const PUT: f64 = 0.04;
/// How often an arm is reckoned anew (samples of its own rate): between, bow and
/// fingers go straight on. (They move under 15 times a second. Every second sample
/// they were a seventh of what a bowed player costs in a browser.)
const REACH: u64 = 16;
/// The most lines for which it is tried out who shares an instrument with whom.
const MANY: usize = 6;
/// The most bows on one instrument. (Four were heard, blind, where a chord stands
/// alone: duller and narrower than four cellos, 5 dB less over 3.5 kHz. It has no
/// idle string left to ring along.)
const BOWS: u32 = 2;
/// How often a mute that is moved is put anew (samples).
const MUTES: u64 = 64;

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
/// How much lighter the bow leans while a finger slides under it (a share).
const LIGHTER: f32 = 0.8;
/// A note slurred from one of its own pitch is leaned on anew (portato). How
/// long the bow takes to let up before it (seconds, periods of the note where
/// that is longer, and at most this share of the note before): a heavy string
/// is slow to lose its swing, and under a bow that slows sooner than it does
/// it slips more than once a period. How many periods at least the bow leans
/// in over; how much of the stroke's rise has gone by on the beat;
/// how far over its level it leans in at no more than a mezzo-forte (dB), and
/// how much of how loud the note is goes into the lean as well; and over
/// how long it eases back to the note's own level (seconds). (Not under it: a
/// phrase that sank to 0.8 of itself was 3 dB softer than its note held.)
const LETS_UP: (f64, f64, f64) = (0.09, 12.0, 0.4);
const GOES_IN: f64 = 10.0;
const EARLY: f64 = 0.35;
const LEANS_IN: (f32, f32) = (6.0, 0.5);
const EASES: f64 = 0.6;
/// What it costs to slide to another string than the finger is on.
const ASTRAY: f32 = 8.0;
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

    /// How far off its note a place `over` semitones up `string` sounds
    /// (cents), between two places between theirs.
    pub fn at(&self, string: usize, over: f32) -> f32 {
        let over = over.clamp(0.0, (Ear::PLACES - 1) as f32);
        let k = over.floor() as usize;
        let known = |k: usize| {
            let k = k.min(Ear::PLACES - 1);
            (self.off.get(string).and_then(|s| s.get(k)))
                .copied()
                .unwrap_or(0.0)
        };
        known(k) + (known(k + 1) - known(k)) * (over - k as f32)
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

/// How far a hand has come at share `s` of its time: no jerk at either end.
fn eased(s: f32) -> f32 {
    s * s * s * (10.0 + s * (6.0 * s - 15.0))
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
        self.from + (self.to - self.from) * eased(s)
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

/// The cellist, with the piece planned: one instrument, and an arm to each line
/// that is played on it. (Two notes of a chord on one cello share its body and its
/// idle strings, two thirds of what a player costs.)
#[derive(Clone)]
pub struct Cellist {
    cello: Cello,
    arms: Vec<Arm>,
    /// From when on which arm has which string (seconds, string, arm), where there
    /// are several.
    whose: Vec<(f64, usize, usize)>,
    turn: usize,
    has: [usize; STRINGS],
}

/// Where an arm is at one moment: its bow, and the fingers on every string.
#[derive(Clone, Copy)]
struct Moved {
    bow: Bow,
    stops: [[Stop; STOPS]; STRINGS],
}

impl Moved {
    const OFF: Moved = Moved {
        bow: Bow::UP,
        stops: [[Stop::OFF; STOPS]; STRINGS],
    };

    /// `x` of the way from here `to` there.
    fn toward(&self, to: &Moved, x: f32) -> Moved {
        let by = |a: f32, b: f32| a + x * (b - a);
        let (a, b) = (&self.bow, &to.bow);
        let mut out = Moved {
            bow: Bow {
                speed: by(a.speed, b.speed),
                force: by(a.force, b.force),
                place: by(a.place, b.place),
                angle: by(a.angle, b.angle),
                along: by(a.along, b.along),
                flat: by(a.flat, b.flat),
            },
            stops: self.stops,
        };
        let stops = out.stops.iter_mut().flatten();
        for (s, to) in stops.zip(to.stops.iter().flatten()) {
            s.at = by(s.at, to.at);
            s.firm = by(s.firm, to.firm);
        }
        out
    }
}

/// One line planned: a bow, and the fingers that go with it.
#[derive(Clone)]
struct Arm {
    /// How fast this player's hand rocks a held note, times the size's own;
    /// how far the hands drift, likewise; and the strings' age.
    rock: Track,
    unsteady: Track,
    /// The weight and the place the page asks for ([`Turns`]).
    weight: Track,
    near: Track,
    age: Track,
    speed: Track,
    force: Track,
    place: Track,
    angle: Track,
    flat: Track,
    slots: Vec<[Slot; STOPS]>,
    rocked: Vec<Rocked>,
    rocking: usize,
    /// How wide it rocks, times what was planned.
    shake: Track,
    /// The mute on the bridge.
    mute: Track,
    phase: f32,
    wander: [Wander; 4],
    lies: Vec<Lies>,
    /// Which string each note is on, its period (seconds) and when it starts;
    /// which of them is played, and what the arm feels of it.
    notes: Vec<(f64, usize, f32)>,
    note: usize,
    feel: Feel,
    /// The bow as it last was.
    bow: Bow,
    /// Where bow and fingers were when last reckoned, and where they go from there.
    was: Moved,
    to: Moved,
    /// Whether it has not been reckoned yet since it began or was taken up.
    fresh: bool,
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
        // (A string it cannot be played on is not insisted on.)
        let mut all = ways(ask, size);
        if all.is_empty() && ask.string.is_some() {
            all = ways(
                &Ask {
                    string: None,
                    ..*ask
                },
                size,
            );
        }
        let row = (all.into_iter())
            .map(|(lies, own)| match before {
                None => (lies, own, 0),
                Some((prev, was)) => {
                    let gap = ask.at - was.at;
                    let best = (prev.iter().enumerate())
                        .map(|(k, (from, cost, _))| {
                            let astray = ask.slur && ask.slide > 0.0 && from.string != lies.string;
                            let goes = step(from, &lies, ask.slur, gap, shift);
                            (k, cost + goes + if astray { ASTRAY } else { 0.0 })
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
        Cellist::with_ear(rate, seed, asks, Size::CELLO.ear)
    }

    /// [`Cellist::new`], on an instrument of `size` and with that size's
    /// hand and bow.
    pub fn of(size: &Size, rate: f32, seed: u32, asks: &[Ask]) -> Cellist {
        Cellist::with_ear_of(size, rate, seed, asks, size.ear)
    }

    /// A cellist on an instrument of `size` who has played `asks` through `times` times first,
    /// listening: after each time through, every place that sounded off
    /// its note is put that much the other way, and each open string is
    /// put right at its peg. The cellist, ready to play it again, and
    /// what was learned.
    pub fn rehearsed_of(
        size: &Size,
        rate: f32,
        seed: u32,
        asks: &[Ask],
        times: usize,
    ) -> (Cellist, Ear) {
        Cellist::rehearsed_turned(size, rate, seed, asks, times, &Turns::default())
    }

    /// The same, turning what is asked while playing: known from the start.
    pub fn rehearsed_turned(
        size: &Size,
        rate: f32,
        seed: u32,
        asks: &[Ask],
        times: usize,
        turns: &Turns,
    ) -> (Cellist, Ear) {
        let open: [f32; STRINGS] = std::array::from_fn(|s| size.midi(s));
        let mut ear = *size.ear;
        for _ in 0..times {
            let mut player = Cellist::planned(size, rate, seed, asks, &ear, turns);
            let rate = player.cello.rate();
            let mut heard: Vec<Vec<f32>> = vec![Vec::new(); STRINGS * Ear::PLACES];
            let mut pull = Vec::new();
            let mut note = 0;
            let frames = ((player.ends() + 0.1) * f64::from(rate)) as u64;
            for n in 0..frames {
                player.run();
                let t = n as f64 / f64::from(rate);
                let (Some(a), Some(l)) = (asks.get(note), player.lies().get(note).copied()) else {
                    break;
                };
                // (What is listened to: the note once it has settled.)
                let away = slid(asks, note + 1);
                let (from, to) = (a.at + 0.4 * a.len, a.at + a.len - 0.005 - away);
                let s = usize::from(l.string);
                if t >= to {
                    let over = a.pitch - open.get(s).copied().unwrap_or(a.pitch);
                    let missed = (player.arms.first().and_then(|a| a.missed.get(note)))
                        .copied()
                        .unwrap_or(0.0);
                    let key = s * Ear::PLACES + over.round().clamp(0.0, 24.0) as usize;
                    if let (Some(c), Some(h)) = (
                        cents_off(&pull, rate, crate::hz(a.pitch)),
                        heard.get_mut(key),
                    ) {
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
        (Cellist::planned(size, rate, seed, asks, &ear, turns), ear)
    }

    /// [`Cellist::new`], with what an ear has learned of the instrument.
    pub fn with_ear(rate: f32, seed: u32, asks: &[Ask], ear: &Ear) -> Cellist {
        Cellist::with_ear_of(&Size::CELLO, rate, seed, asks, ear)
    }

    /// [`Cellist::with_ear`], on an instrument of `size`.
    pub fn with_ear_of(size: &Size, rate: f32, seed: u32, asks: &[Ask], ear: &Ear) -> Cellist {
        Cellist::planned(size, rate, seed, asks, ear, &Turns::default())
    }

    /// The whole part planned, with what is to be turned while playing it.
    pub fn planned(
        size: &Size,
        rate: f32,
        seed: u32,
        asks: &[Ask],
        ear: &Ear,
        turns: &Turns,
    ) -> Cellist {
        Cellist::together(size, rate, seed, &[asks.to_vec()], ear, turns)
    }

    /// Several lines on as few instruments as have a string for every note that
    /// sounds. (Which lines go together is tried out: the halves of a chord may
    /// want one string where its first and its third do not.)
    pub fn shared(
        size: &Size,
        rate: f32,
        seed: u32,
        lines: &[Vec<Ask>],
        turns: &Turns,
    ) -> Vec<Cellist> {
        let alone = |l: &Vec<Ask>| Cellist::planned(size, rate, seed, l, size.ear, turns);
        if lines.len() < 2 || lines.len() > MANY {
            return lines.iter().map(alone).collect();
        }
        // Every set of lines (a bit a line) that one instrument can play.
        let of = |set: usize| {
            let own = (0..lines.len()).filter(|k| set >> k & 1 == 1);
            own.filter_map(|k| lines.get(k).cloned())
                .collect::<Vec<_>>()
        };
        let whole = (1usize << lines.len()) - 1;
        let fits: Vec<Option<Vec<Vec<Ask>>>> = (0..=whole)
            .map(|set| match set.count_ones() {
                0 => None,
                1 => Some(of(set)),
                n if n > BOWS => None,
                _ => apart(size, &of(set)),
            })
            .collect();
        // The fewest that are all of them: for every set, the one its lowest line
        // is in, and how many it takes.
        let mut best = vec![(0usize, 0usize); whole + 1];
        for set in 1..=whole {
            let low = set & set.wrapping_neg();
            let mut found = (usize::MAX, low);
            for first in (1..=set).filter(|f| f & set == *f && f & low != 0) {
                let rest = best.get(set ^ first).map_or(usize::MAX, |b| b.0);
                if fits.get(first).is_some_and(Option::is_some) && rest < found.0.saturating_sub(1)
                {
                    found = (rest + 1, first);
                }
            }
            if let Some(b) = best.get_mut(set) {
                *b = found;
            }
        }
        let (mut set, mut out) = (whole, Vec::new());
        while let Some((_, first)) = best.get(set).copied().filter(|_| set != 0) {
            match fits.get(first).and_then(Option::as_ref).map(Vec::as_slice) {
                Some([one]) => out.push(alone(one)),
                Some(some) => out.push(Cellist::together(size, rate, seed, some, size.ear, turns)),
                None => break,
            }
            set ^= first;
        }
        out
    }

    /// `lines` on one instrument, an arm to each. (Each note where [`apart`] puts it.)
    fn together(
        size: &Size,
        rate: f32,
        seed: u32,
        lines: &[Vec<Ask>],
        ear: &Ear,
        turns: &Turns,
    ) -> Cellist {
        let (own, size) = (size, &size.built(turns.body));
        let mut cello = Cello::of(size, rate, seed);
        for s in 0..STRINGS {
            cello.retune(s, -ear.at(s, 0.0));
        }
        let rate = cello.rate();
        let lies: Vec<Vec<Lies>> = lines.iter().map(|l| fingering_of(size, l)).collect();
        if turns.body != [0.0; 3] {
            let mut notes: Vec<(usize, f32, f64)> = Vec::new();
            let all = lines.iter().flatten().zip(lies.iter().flatten());
            for (a, l) in all {
                let (s, hz) = (usize::from(l.string), crate::hz(a.pitch));
                match notes.iter_mut().find(|n| (n.0, n.1) == (s, hz)) {
                    Some(n) => n.2 += a.len,
                    None => notes.push((s, hz, a.len)),
                }
            }
            cello.as_loud_as(&Cello::of(own, rate, seed), &notes);
        }
        let mut whose = Vec::new();
        if lines.len() > 1 {
            for (arm, (asks, lies)) in lines.iter().zip(&lies).enumerate() {
                let on = |(a, l): (&Ask, &Lies)| (a.at - LEAN.1, usize::from(l.string), arm);
                whose.extend(asks.iter().zip(lies).map(on));
            }
            whose.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let arms = (lines.iter().zip(lies))
            .map(|(asks, lies)| Arm::planned(&cello, seed, asks, lies, ear, turns))
            .collect();
        cello.age(turned(&turns.age, 0.0, 0.0));
        cello.mute(turned(&turns.mute, 0.0, 0.0));
        Cellist {
            cello,
            arms,
            whose,
            turn: 0,
            has: [0; STRINGS],
        }
    }
}

impl Arm {
    /// One line planned on `cello`, each note where it `lies`.
    fn planned(
        cello: &Cello,
        seed: u32,
        asks: &[Ask],
        lies: Vec<Lies>,
        ear: &Ear,
        turns: &Turns,
    ) -> Arm {
        let (size, rate) = (cello.size(), cello.rate());
        let how = size.player;
        let open: [f32; STRINGS] = std::array::from_fn(|s| size.midi(s));
        let mut hands = White::new(seed ^ 0x51ed_270b);
        let mut speed = Track::new(0.0);
        let mut force = Track::new(0.0);
        let mut place = Track::new(how.place * size.length);
        let mut flat = Track::new(how.tilted(1.0, 1.0));
        let first = lies.first().map_or(1.5, |l| f32::from(l.string));
        let mut angle = Track::new(size.on(first));
        let slot = || Slot {
            at: Track::new(0.0),
            firm: Track::new(0.0),
        };
        let mut slots: Vec<[Slot; STOPS]> = (0..STRINGS).map(|_| [slot(), slot()]).collect();
        let mut rocked: Vec<Rocked> = Vec::new();
        let mut missed = vec![0.0f32; asks.len()];
        let mut notes: Vec<(f64, usize, f32)> = (asks.iter().zip(&lies))
            .map(|(a, l)| (a.at, usize::from(l.string), 1.0 / crate::hz(a.pitch)))
            .collect();
        // (How long the finger slides into each note: along one string only.)
        let way_in = |i: usize| {
            let on = |i: usize| lies.get(i).map(|l| l.string);
            if i > 0 && on(i - 1) == on(i) {
                slid(asks, i)
            } else {
                0.0
            }
        };
        // Which slot of each string holds its finger now, and which finger
        // that is (0: none down).
        let mut held = [(0usize, 0u8); STRINGS];
        // Which way the bow goes, and the last note's end.
        let (mut way, mut last_end) = (-1.0f32, f64::NEG_INFINITY);
        let mut known: Vec<((usize, u32), [f32; 14])> = Vec::new();
        let mut i = 0;
        while let Some(ask) = asks.get(i) {
            // The stroke: this note and every note slurred on from it.
            let mut n = 1;
            while asks.get(i + n).is_some_and(|a| a.slur) {
                n += 1;
            }
            let stroke = asks.get(i..i + n).unwrap_or(&[]);
            let where_ = lies.get(i..i + n).unwrap_or(&[]);
            way = -way;
            let rested = ask.at > last_end + 0.08;
            // (A note of its own pitch under the same bow: the finger stays,
            // and the bow lets up and leans in anew. Seconds it lets up over.)
            let anew = |i: usize| {
                let from = i.checked_sub(1)?;
                let (was, a) = (asks.get(from)?, asks.get(i)?);
                let stays = lies.get(from)?.string == lies.get(i)?.string && was.pitch == a.pitch;
                let period = 1.0 / f64::from(crate::hz(a.pitch));
                (a.slur && stays)
                    .then(|| LETS_UP.0.max(LETS_UP.1 * period).min(LETS_UP.2 * was.len))
            };
            let (mut leant, mut drawn) = (0.0, 0.0);
            for (k, (a, l)) in stroke.iter().zip(where_).enumerate() {
                let s = usize::from(l.string);
                let z = cello.z(s);
                let sounding = Self::sounding(a, l, &open);
                // (Reckoned once for each note there is: a song has a few hundred
                // of a score or two.)
                let key = (s, a.pitch.to_bits());
                if !known.iter().any(|n| n.0 == key) {
                    let long = sounding * size.length;
                    known.push((key, cello.nodes(s, crate::hz(a.pitch)).map(|n| n / long)));
                }
                let nodes = known.iter().find(|n| n.0 == key).map_or([0.0; 14], |n| n.1);
                // (Never far over the fingerboard, whoever asks; and as loud
                // wherever it is.)
                let most = OUT * how.place;
                let on_node = |t: f64| {
                    node_by(
                        &nodes,
                        how.near(a.loud, turns.near(t)).clamp(0.04, most),
                        most,
                    )
                };
                let near = on_node(a.at);
                let v = how.pace(z, sounding, a.loud, a.len as f32) * near;
                let lean = Playing::presses(turned(&turns.force, a.at, 1.0));
                let press = lean * how.weight * a.tone.clamp(0.3, 2.5) * z * v / near;
                let on = a.at;
                let again = if k > 0 { anew(i + k) } else { None };
                // (How long the start of it takes, before anything else is
                // done with the bow.)
                let mut begins = 0.12;
                if k == 0 {
                    // (Let in, a note takes twice as long; bitten, half.)
                    let attack = turned(&turns.attack, a.at, 0.0);
                    let bite = press * (how.bite + 0.3 * a.accent) * 1.4f32.powf(attack);
                    // (A bow that gathers speed more slowly presses less as it
                    // starts: a clean start asks for a weight that goes with
                    // the bow's acceleration, Guettler's wedge.)
                    let gathers =
                        f64::from(how.gathers(a.len as f32, a.accent) * 2f32.powf(-attack));
                    // (And never less than catches the string: under half a
                    // plain bow's weight it starts letting go twice a
                    // period, and goes on so for as long as it is drawn.
                    // Once caught, it holds under a quarter.)
                    let catches = how.catches * how.weight * z * v / near;
                    let eased = |quick: f64| {
                        let start = (bite * (quick / gathers) as f32).clamp(0.45 * press, bite);
                        start.max(catches)
                    };
                    if rested {
                        // (From rest: the hair laid on the string, then
                        // drawn.)
                        let over = gathers
                            .max(f64::from(how.rises(z, near)).min(0.5 * a.len))
                            .max(0.03);
                        force.key(on - 0.06, eased(0.045), 0.05);
                        speed.key(on - 0.01, way * v, over);
                        force.key(on + over, press, BITES);
                        begins = over + BITES;
                    } else {
                        // (A string speaks soonest under a bow that
                        // gathers speed gently: the heavier the string and
                        // the further the bow along its sounding length,
                        // the longer it wants. The bow slows to stillness
                        // over the end of the note before, turns, and
                        // gathers speed again, its weight on throughout.)
                        let rise = (how.rise * f64::from(z * near))
                            .max(0.03)
                            .min((0.7 * a.len).max(1e-4));
                        let quick = rise;
                        let rise = rise.max(gathers.min(0.5 * a.len));
                        let before = asks.get((i + k).wrapping_sub(1)).map_or(a.len, |b| b.len);
                        let lead = quick.min(0.25 * before);
                        speed.key(on - lead, 0.0, lead);
                        speed.key(on, way * v, rise);
                        force.key(on - 0.1 * lead, eased(quick.max(0.04)), 0.5 * lead);
                        force.key(on + rise, press, rise.min(BITES));
                        begins = rise + rise.min(BITES);
                    }
                } else if let Some(over) = again {
                    // (It never stops nor leaves the string, and lets up more
                    // of its speed than of its weight: too light for its
                    // speed, the string would go over to its octave.)
                    let long = GOES_IN / f64::from(crate::hz(a.pitch));
                    let rise = f64::from(how.rises(z, near)).clamp(0.05, 0.14);
                    let rise = rise.max(long).min(0.35 * a.len);
                    let turn = on - EARLY * rise;
                    let into = 10f32.powf((LEANS_IN.0 + LEANS_IN.1 * a.loud) / 20.0);
                    let into = into.clamp(1.1, 2.1) * (1.0 + 0.2 * a.accent);
                    let ease = EASES.min(0.4 * a.len);
                    speed.key(turn - over, way * how.dips * v.min(drawn), over);
                    force.key(turn - over, how.dips.sqrt() * press.min(leant), over);
                    speed.key(turn, way * v * into, rise);
                    force.key(turn, press * into, rise);
                    speed.key(turn + rise, way * v, ease);
                    force.key(turn + rise, press, ease);
                    begins = rise + ease;
                } else {
                    speed.key(on - 0.02, way * v, 0.05);
                    force.key(on - 0.02, press, 0.05);
                }
                // (A finger that slides: the bow goes with it, lighter.)
                let slides = way_in(i + k);
                if slides > 0.0 {
                    force.key(on - slides, LIGHTER * press.min(leant), 0.3 * slides);
                }
                (leant, drawn) = (press, v);
                let (goes, over) = if slides > 0.0 {
                    (on - slides, slides)
                } else {
                    (on - 0.05, 0.12)
                };
                place.key(goes, near * sounding * size.length, over);
                flat.key(goes, how.tilted(10f32.powf(a.loud / 20.0), sounding), over);
                // (Turned within the note: the bow is put anew as it goes,
                // slower and heavier the nearer the bridge it comes, as it was
                // for where the note began; and not before the stroke has
                // begun, firmly whatever is asked, and caught the string.)
                let lets_up = anew(i + k + 1).map_or(0.0, |over| over + PUT);
                let (from, to) = (
                    on + begins,
                    a.at + a.len - PUT - way_in(i + k + 1) - lets_up,
                );
                if turns.moves(a.at, to) {
                    let steps = ((to - from) / PUT).floor().max(0.0) as usize;
                    for t in (0..steps).map(|k| from + PUT * k as f64) {
                        let then = on_node(t + PUT);
                        let by =
                            Playing::presses(turned(&turns.force, t + PUT, 1.0)) / lean.max(1e-3);
                        force.key(t, press * by * near / then, PUT);
                        speed.key(t, way * v * then / near, PUT);
                        place.key(t, then * sounding * size.length, PUT);
                    }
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
                let nut = open.get(s).copied().unwrap_or(a.pitch);
                if slides > 0.0 {
                    // (It leaves slowly, hurries, and arrives slowly, on the
                    // note's own time. An open string has its finger at the
                    // nut.)
                    let left = on - slides;
                    if finger == 0
                        && let Some(sl) = slots.get_mut(s).and_then(|x| x.get_mut(now))
                    {
                        sl.at.key(left - LAND, cello.stop(s, crate::hz(nut)), 0.0);
                        sl.firm.key(left - LAND, 0.0, 0.0);
                        sl.firm.key(left - 0.9 * LAND, 1.0, LAND);
                    }
                    if l.finger == 0
                        && let Some(sl) = slots.get_mut(s).and_then(|x| x.get_mut(now))
                    {
                        sl.at.key(left, cello.stop(s, crate::hz(nut)), slides);
                    }
                    // (A hand that slides does not rock.)
                    if let Some(r) = rocked.last_mut()
                        && r.string == s
                    {
                        r.to = r.to.min(left);
                    }
                    // (The arm goes on feeling for one slip a period, of the
                    // note as it is by then.)
                    let was = asks
                        .get((i + k).wrapping_sub(1))
                        .map_or(a.pitch, |b| b.pitch);
                    for j in 0..8 {
                        let u = (j as f32 + 0.5) / 8.0;
                        let pitch = was + (a.pitch - was) * eased(u);
                        notes.push((left + slides * f64::from(u), s, 1.0 / crate::hz(pitch)));
                    }
                }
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
                    let stays = again.is_some() && finger != 0;
                    let off = match (i + k).checked_sub(1).and_then(|j| missed.get(j)) {
                        Some(off) if stays => *off,
                        _ => TRUE * hands.sample(),
                    };
                    if let Some(m) = missed.get_mut(i + k) {
                        *m = off;
                    }
                    let over = a.pitch - open.get(s).copied().unwrap_or(a.pitch);
                    let hz = crate::hz(a.pitch) * 2f32.powf((off - ear.at(s, over)) / 1200.0);
                    let at = cello.stop(s, hz);
                    let lands = if slurred { on - 0.6 * LAND } else { on - AHEAD };
                    if finger != 0 && slides <= 0.0 && !stays {
                        // (The other slot: this finger lands as that one
                        // lifts. Going down the string the new one is
                        // behind the old and is there first.)
                        if let Some(old) = slots.get_mut(s).and_then(|x| x.get_mut(now)) {
                            old.firm.key(lands + 0.4 * LAND, 0.0, LIFT);
                        }
                        now = (now + 1) % STOPS;
                    }
                    let slot = slots.get_mut(s).and_then(|x| x.get_mut(now));
                    if slides > 0.0 {
                        if let Some(sl) = slot {
                            sl.at.key(on - slides, at, slides);
                        }
                    } else if let Some(sl) = slot.filter(|_| !stays) {
                        sl.at.key(lands - LAND, at, 0.0);
                        sl.firm.key(lands - LAND, 0.0, 0.0);
                        sl.firm.key(lands - 0.9 * LAND, 1.0, LAND);
                    }
                    if let Some(h) = held.get_mut(s) {
                        *h = (now, l.finger);
                    }
                    // (A hand whose finger stays goes on rocking it.)
                    let rocks = rocked
                        .last_mut()
                        .filter(|r| stays && r.slot == now && r.string == s && r.to >= on);
                    if let Some(r) = rocks {
                        r.to = on + a.len;
                    } else if a.vibrato > 0.0 && a.len > WAITS + 0.1 {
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
            last_end = stroke.last().map_or(ask.at, |a| a.at + a.len);
            // (A rest after it: the bow comes off the string.)
            let next = asks.get(i + n).map_or(f64::INFINITY, |a| a.at);
            if next > last_end + 0.08 {
                force.key(last_end - 0.03, 0.0, 0.09);
                speed.key(last_end + 0.02, 0.0, 0.1);
            }
            i += n;
        }
        for t in [&mut speed, &mut force, &mut place, &mut angle, &mut flat] {
            t.ready();
        }
        let along_line = |line: &[(f64, f32)], own: f32| {
            let mut track = Track::new(turned(line, 0.0, own));
            for w in line.windows(2) {
                if let [a, b] = w {
                    track.key(a.0, b.1, b.0 - a.0);
                }
            }
            track.ready();
            track
        };
        let pressed: Vec<_> = (turns.force.iter())
            .map(|p| (p.0, Playing::presses(p.1)))
            .collect();
        let [shake, mute, rock, unsteady, age, weight, near] = [
            (&turns.vibrato, 1.0),
            (&turns.mute, 0.0),
            (&turns.rock, 1.0),
            (&turns.unsteady, 1.0),
            (&turns.age, 0.0),
            (&pressed, 1.0),
            (&turns.place, 0.0),
        ]
        .map(|(line, own)| along_line(line, own));
        for s in slots.iter_mut().flatten() {
            s.at.ready();
            s.firm.ready();
        }
        notes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ends = asks.iter().map(|a| a.at + a.len).fold(0.0, f64::max);
        Arm {
            rock,
            unsteady,
            weight,
            near,
            age,
            speed,
            force,
            place,
            angle,
            flat,
            slots,
            rocked,
            rocking: 0,
            shake,
            mute,
            phase: 0.0,
            wander: [
                Wander::new(rate / REACH as f32, 2.5, seed ^ 0x1111),
                Wander::new(rate / REACH as f32, 3.5, seed ^ 0x2222),
                Wander::new(rate / REACH as f32, 1.5, seed ^ 0x3333),
                Wander::new(rate / REACH as f32, 0.8, seed ^ 0x4444),
            ],
            lies,
            notes,
            note: 0,
            feel: Feel::NEW,
            bow: Bow::UP,
            was: Moved::OFF,
            to: Moved::OFF,
            fresh: true,
            missed,
            frame: 0,
            ends,
        }
    }

    /// How much of its string `ask` leaves sounding where it `lies` (1: open).
    fn sounding(ask: &Ask, lies: &Lies, open: &[f32; STRINGS]) -> f32 {
        let under = open.get(usize::from(lies.string)).copied();
        match under {
            Some(under) if lies.finger != 0 => 2f32.powf(-(ask.pitch - under).max(0.0) / 12.0),
            _ => 1.0,
        }
    }

    /// Taken up `at` the frame `frame`: where the bow is then, and the string it
    /// draws, if it does (the string, its pitch).
    fn take_up(&mut self, frame: u64, rate: f32) -> (Bow, Option<(usize, f32)>) {
        (self.frame, self.fresh) = (frame, true);
        let t = frame as f64 / f64::from(rate);
        let bow = Bow {
            speed: self.speed.at(t),
            force: self.force.at(t),
            place: self.place.at(t),
            angle: self.angle.at(t),
            flat: self.flat.at(t),
            ..Bow::UP
        };
        while self.notes.get(self.note + 1).is_some_and(|n| n.0 <= t) {
            self.note += 1;
        }
        let draws = (self.notes.get(self.note).copied())
            .filter(|n| bow.force > 0.0 && (n.0 + 0.02..self.ends).contains(&t))
            .map(|n| (n.1, 1.0 / n.2));
        (bow, draws)
    }

    /// The arm feels the string of the note that is played, as the sample just
    /// run left it.
    fn feels(&mut self, cello: &Cello) {
        if let Some((_, string, period)) = self.notes.get(self.note).copied() {
            let slides = cello.felt(string).1 != 0.0;
            let back = cello.size().player.feels.2;
            self.feel.step(slides, period, back, 1.0 / cello.rate());
        }
    }

    /// The string of the note that is played.
    fn string(&self) -> usize {
        self.notes.get(self.note).map_or(0, |n| n.1)
    }

    /// Where the bow and the hand are for the next `steps` samples (one or two).
    fn moves(&mut self, how: &Playing, rate: f32, steps: u32) -> Hand {
        let into = self.frame % REACH;
        if into == 0 {
            // (Begun, or taken up: it is where it is.)
            self.was = if self.fresh {
                self.fresh = false;
                self.reckoned(how, rate, self.frame, 0)
            } else {
                self.to
            };
            self.to = self.reckoned(how, rate, self.frame + REACH, REACH as u32);
        }
        let x = (into as f32 + 0.5 * (steps - 1) as f32) / REACH as f32;
        self.frame += u64::from(steps);
        let now = self.was.toward(&self.to, x);
        self.bow = now.bow;
        Hand {
            stops: now.stops,
            ..Hand::OFF
        }
    }

    /// Where bow and fingers are at frame `frame`, `steps` samples after they were
    /// last reckoned.
    fn reckoned(&mut self, how: &Playing, rate: f32, frame: u64, steps: u32) -> Moved {
        let n = steps as f32;
        let t = frame as f64 / f64::from(rate);
        let [w_speed, w_force, w_place, w_rock] = self.wander.each_mut().map(Wander::step);
        let by = how.wander * self.unsteady.at(t);
        let wander = (by * WANDER.0, by * WANDER.1, by * WANDER.2);
        let bow = Bow {
            speed: self.speed.at(t) * (1.0 + wander.0 * w_speed),
            force: (self.force.at(t) * (1.0 + wander.1 * w_force)).max(0.0),
            place: self.place.at(t) * (1.0 + wander.2 * w_place),
            angle: self.angle.at(t),
            flat: self.flat.at(t),
            ..Bow::UP
        };
        // The hand's rocking: one hand, so one phase, a little unsteady.
        self.phase += n * how.rock * self.rock.at(t) * (1.0 + 0.06 * w_rock) / rate;
        self.phase -= self.phase.floor();
        while self.rocked.get(self.rocking).is_some_and(|r| r.to <= t) {
            self.rocking += 1;
        }
        while self.notes.get(self.note + 1).is_some_and(|n| n.0 <= t) {
            self.note += 1;
        }
        let shake = self.shake.at(t);
        let rock = self
            .rocked
            .get(self.rocking)
            .copied()
            .filter(|r| r.from <= t);
        let mut stops = Moved::OFF.stops;
        for (s, (slots, own)) in self.slots.iter_mut().zip(&mut stops).enumerate() {
            for (k, (slot, stop)) in slots.iter_mut().zip(own).enumerate() {
                let mut at = slot.at.at(t);
                if let Some(r) = rock.filter(|r| r.string == s && r.slot == k) {
                    let grown = (((t - r.from) / GROWS) as f32).clamp(0.0, 1.0);
                    let fades = (((r.to - t) / 0.06) as f32).clamp(0.0, 1.0);
                    let cents =
                        shake * r.wide * grown * fades * (std::f32::consts::TAU * self.phase).sin();
                    // (A longer string is a lower note. Up to 25 cents the
                    // power's first terms do, within 0.001 of one.)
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
        let asked = || (self.weight.at(t), self.near.at(t));
        Moved {
            bow: how.leaning(bow, &self.feel, asked),
            stops,
        }
    }
}

impl Cellist {
    /// Taken up `at` seconds into the piece, by a player still at its start
    /// (a seek): the bow and the hand are where they are then, and the string
    /// under a bow that draws already sings.
    pub fn take_up(&mut self, at: f64) {
        let rate = self.cello.rate();
        // (Where an arm is reckoned anew.)
        let frame = ((at.max(0.0) * f64::from(rate)) as u64) / REACH * REACH;
        if frame == 0 {
            return;
        }
        self.wears(frame as f64 / f64::from(rate));
        for arm in &mut self.arms {
            if let (bow, Some((string, hz))) = arm.take_up(frame, rate) {
                self.cello.sing(string, hz, &bow);
            }
        }
    }

    /// The mute and the strings' age as they are at `t`: the same to every arm.
    fn wears(&mut self, t: f64) {
        if let Some(arm) = self.arms.first_mut() {
            self.cello.mute(arm.mute.at(t));
            self.cello.age(arm.age.at(t));
        }
    }

    /// Where the player put each note (of the first line).
    pub fn lies(&self) -> &[Lies] {
        self.arms.first().map_or(&[], |a| &a.lies)
    }

    /// Where each arm put the notes of its line.
    #[cfg(test)]
    pub(crate) fn lines(&self) -> impl Iterator<Item = &[Lies]> {
        self.arms.iter().map(|a| a.lies.as_slice())
    }

    /// Whether there is nothing to play.
    pub fn is_idle(&self) -> bool {
        self.arms.iter().all(|a| a.lies.is_empty())
    }

    /// The first arm's bow as it was for the last sample.
    pub fn bow(&self) -> Bow {
        self.arms.first().map_or(Bow::UP, |a| a.bow)
    }

    /// When the last note ends (seconds).
    pub fn ends(&self) -> f64 {
        self.arms.iter().map(|a| a.ends).fold(0.0, f64::max)
    }

    pub fn cello(&self) -> &Cello {
        &self.cello
    }

    /// Whether every planned note has ended and both strings and body are quiet.
    pub fn quiet(&self) -> bool {
        let frame = self.arms.first().map_or(0, |a| a.frame);
        let t = frame as f64 / f64::from(self.cello.rate());
        t > self.ends() + 0.15 && !self.cello.sounds()
    }

    /// Where the bows and the hand are for the next `steps` samples (one or two).
    fn moves(&mut self, steps: u32) -> Hand {
        let (how, rate) = (self.cello.size().player, self.cello.rate());
        let mut hands = [Hand::OFF; STRINGS];
        for (arm, hand) in self.arms.iter_mut().zip(&mut hands) {
            *hand = arm.moves(&how, rate, steps);
        }
        let Some(arm) = self.arms.first() else {
            return Hand::OFF;
        };
        let t = (arm.frame as f64 - 0.5 * f64::from(steps + 1)) / f64::from(rate);
        if arm.frame % MUTES < 3 {
            self.wears(t);
        }
        // (Each string has the fingers of the arm that plays it next, or did last.)
        while let Some((from, string, arm)) = self.whose.get(self.turn).copied()
            && from <= t
        {
            if let Some(h) = self.has.get_mut(string) {
                *h = arm;
            }
            self.turn += 1;
        }
        let mut hand = Hand::OFF;
        for (s, (stops, arm)) in hand.stops.iter_mut().zip(&self.has).enumerate() {
            if let Some(own) = hands.get(*arm).and_then(|h| h.stops.get(s)) {
                *stops = *own;
            }
        }
        hand
    }

    /// One sample under the bows and `hand`, and the arms feel it.
    fn draws(&mut self, hand: &Hand) -> [f32; 2] {
        // (Alone, a bow crosses the strings as it leans; beside others each stays
        // on its own.)
        let several = self.arms.len() > 1;
        let mut bows = [(Bow::UP, None); STRINGS];
        for (b, arm) in bows.iter_mut().zip(&self.arms) {
            *b = (arm.bow, several.then(|| arm.string()));
        }
        let bows = bows.get(..self.arms.len()).unwrap_or(&bows);
        let heard = self.cello.run_all(bows, hand);
        for arm in &mut self.arms {
            arm.feels(&self.cello);
        }
        heard
    }

    /// The next two samples of what two microphones hear, the bow and the hand
    /// moved once for both (they move under 15 times a second).
    pub fn run_pair(&mut self) -> [[f32; 2]; 2] {
        let hand = self.moves(2);
        [self.draws(&hand), self.draws(&hand)]
    }

    /// The next sample of what two microphones hear.
    pub fn run(&mut self) -> [f32; 2] {
        let hand = self.moves(1);
        self.draws(&hand)
    }
}

/// `lines` with a string to every note, no two that sound together on one; as near
/// as can be to where each line would lie alone. None where there is no such way.
fn apart(size: &Size, lines: &[Vec<Ask>]) -> Option<Vec<Vec<Ask>>> {
    if lines.len() > STRINGS {
        return None;
    }
    let mut out = lines.to_vec();
    let alone: Vec<Vec<Lies>> = lines.iter().map(|l| fingering_of(size, l)).collect();
    let mut order: Vec<(usize, usize)> = (lines.iter().enumerate())
        .flat_map(|(k, l)| (0..l.len()).map(move |i| (k, i)))
        .collect();
    let at = |&(k, i): &(usize, usize)| {
        (lines.get(k).and_then(|l| l.get(i))).map_or((0.0, 0.0), |a| (a.at, a.at + a.len))
    };
    order.sort_by(|a, b| at(a).0.total_cmp(&at(b).0));
    // Until when each string is taken, and by which line.
    let mut taken = [(f64::NEG_INFINITY, usize::MAX); STRINGS];
    let mut rest = order.as_slice();
    while let Some(first) = rest.first() {
        let on = at(first).0;
        let n = rest.partition_point(|x| at(x).0 < on + 0.02);
        let (now, later) = rest.split_at(n);
        rest = later;
        // Every way to put these on strings of their own.
        let mut ways: Vec<(f32, Vec<usize>)> = vec![(0.0, Vec::new())];
        for &(k, i) in now {
            let a = lines.get(k)?.get(i)?;
            let near = f32::from(alone.get(k)?.get(i)?.string);
            let mut more = Vec::new();
            for (cost, strings) in &ways {
                for (s, (until, by)) in taken.iter().enumerate() {
                    let up = a.pitch - size.midi(s);
                    let free = *by == k || *until <= a.at + 0.02;
                    let asked = a.string.is_none_or(|w| usize::from(w) == s);
                    if !free
                        || !asked
                        || strings.contains(&s)
                        || !(-0.5..=f32::from(size.player.up)).contains(&up)
                    {
                        continue;
                    }
                    let far = (s as f32 - near).powi(2) + 0.2 * (up - 9.0).max(0.0);
                    let mut with = strings.clone();
                    with.push(s);
                    more.push((cost + far, with));
                }
            }
            ways = more;
        }
        let best = ways.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?.1;
        for (x, s) in now.iter().zip(best) {
            *taken.get_mut(s)? = (at(x).1, x.0);
            out.get_mut(x.0)?.get_mut(x.1)?.string = Some(s as u8);
        }
    }
    Some(out)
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
        for (a, b) in self.arms.iter_mut().zip(&made.arms) {
            a.restore(b);
        }
        (self.turn, self.has) = (made.turn, made.has);
    }
}

impl crate::Restore for Arm {
    fn restore(&mut self, made: &Arm) {
        self.speed.restore(&made.speed);
        self.force.restore(&made.force);
        self.place.restore(&made.place);
        self.angle.restore(&made.angle);
        self.flat.restore(&made.flat);
        self.shake.restore(&made.shake);
        self.mute.restore(&made.mute);
        self.rock.restore(&made.rock);
        self.unsteady.restore(&made.unsteady);
        self.weight.restore(&made.weight);
        self.near.restore(&made.near);
        self.age.restore(&made.age);
        for (a, b) in self.slots.iter_mut().zip(&made.slots) {
            a.restore(b);
        }
        self.rocking = made.rocking;
        self.phase = made.phase;
        self.wander.restore(&made.wander);
        (self.note, self.feel) = (made.note, made.feel);
        self.bow = made.bow;
        (self.was, self.to, self.fresh) = (made.was, made.to, made.fresh);
        self.frame = made.frame;
    }
}
