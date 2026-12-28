//! Whoever holds chords has hands: from chord to chord they go to the
//! nearest good way of holding the next one.
//!
//! A page names chords, `(chords (1 1) (6 1 seven))`, and where they lie: the
//! octave they are written in. Which note is on top, how far apart they are
//! and who moves where is the player's. A note two chords share stays where
//! it is, the others go by a step or two and not all the same way, a seventh
//! falls, the first of the key is come to as home, and all of it keeps under
//! the tune. The chord heard is the chord named: every note of it, no other (or
//! the two that say most of it: `(hands two)`).
//!
//! [`voiced`] is the whole of it, chords in and voices out; [`lay`] asks it
//! for each player of a song, scene by scene. A page that wants its chords
//! struck as they are written says `(hands block)` of the player, or `free`
//! of the chords.

use super::ground::Chord;
use super::music::{Event, Music, Pull, What};
use super::play::Instrument;
use crate::pattern::time::Q;
use crate::pattern::tower::genre::Sound;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use synth::instruments::Kind;

/// How a player holds a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    /// As it is written, the whole hand moved at once.
    Block,
    /// Its notes next to each other, under one hand.
    Close,
    /// Its notes apart, over two octaves.
    Wide,
    /// Four parts, each with a line of its own.
    Four,
    /// Two of its notes, over somebody who has the root ([`pair`]).
    Two,
}

impl Manner {
    pub fn named(w: &str) -> Option<Manner> {
        Some(match w {
            "block" => Manner::Block,
            "close" => Manner::Close,
            "wide" => Manner::Wide,
            "four" => Manner::Four,
            "two" => Manner::Two,
            _ => return None,
        })
    }

    /// How an instrument's player holds chords where the page does not say. A
    /// guitar's are a grip on the neck, and a bass's a chord by its fifth:
    /// both move as they are.
    pub fn of(instrument: Instrument, chair: Kind) -> Manner {
        use Sound as S;
        match instrument {
            Instrument::Sound(S::Guitar(_) | S::Wub(_) | S::Formant(..) | S::Acid)
            | Instrument::Kit(_)
            | Instrument::Gabber(_)
            | Instrument::Hand(_)
            | Instrument::Noise(_)
            | Instrument::Deck => Manner::Block,
            _ if chair == Kind::Bass => Manner::Block,
            Instrument::Brass(_)
            | Instrument::Sound(
                S::Pipes
                | S::PipePad
                | S::Choir(_)
                | S::BowedLow
                | S::Violin
                | S::Viola
                | S::Cello
                | S::Wood(_),
            ) => Manner::Four,
            _ if chair == Kind::Pad => Manner::Wide,
            _ => Manner::Close,
        }
    }

    /// How far a note may be from the one under it, the lowest pair of them
    /// first, and how far the highest from the lowest.
    fn apart(self, lowest: bool) -> (i32, i32) {
        match (self, lowest) {
            (Manner::Close | Manner::Block, _) => (2, 9),
            (Manner::Four, true) => (3, 19),
            (Manner::Four, false) => (2, 12),
            (Manner::Wide | Manner::Two, _) => (2, 16),
        }
    }

    fn span(self) -> i32 {
        match self {
            Manner::Close | Manner::Block | Manner::Two => 16,
            Manner::Wide | Manner::Four => 28,
        }
    }
}

/// Whose hands they are and where they are held.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub manner: Manner,
    /// The lowest and the highest note in reach.
    pub reach: (i32, i32),
    /// Where the page has its chords: the middle of them.
    pub middle: f32,
    /// How far under that it may go to leave a tune its place.
    pub down: f32,
    /// The first of the key.
    pub key: i32,
}

/// A chord to be held.
#[derive(Clone, Debug)]
pub struct Asked {
    pub chord: Chord,
    /// At least so many notes.
    pub notes: usize,
    /// What a tune sings over it, each note with its share of the chord's time.
    pub tune: Vec<(i32, f32)>,
    /// The lowest note anybody else has under it from moment to moment, each
    /// with its share of the chord's time: the bass, where one plays.
    pub bottom: Vec<(i32, f32)>,
    /// Whether it is struck, once or each time, with nobody there.
    pub bare: bool,
}

impl Asked {
    /// How much of its time these notes would be under the bass, or on him.
    fn under(&self, notes: &[i32]) -> f32 {
        let low = notes.first().copied().unwrap_or(i32::MAX);
        (self.bottom.iter().filter(|b| b.0 >= low))
            .map(|b| b.1)
            .sum()
    }

    /// Whether these notes stand on the root.
    fn rooted(&self, notes: &[i32]) -> bool {
        (notes.first()).is_none_or(|low| (low - self.chord.root).rem_euclid(12) == 0)
    }
}

/// A way to hold a chord, and the cheapest way there so far.
struct Way {
    notes: Rc<[i32]>,
    cost: f32,
    from: usize,
}

/// The most ways of holding one chord that are gone into.
const WAYS: usize = 24;

/// The hands there are for a chord, by its notes and how many: found once.
type Found = BTreeMap<(u16, usize), Vec<Rc<[i32]>>>;

/// The voices of each chord, low to high, after `before` (the chord held
/// last, and its voices): the cheapest way through all of them. None for a
/// chord that has no way under this hand: it is played as it is written.
pub fn voiced(chords: &[Asked], hand: &Hand, before: Option<(Chord, &[i32])>) -> Vec<Vec<i32>> {
    let hand = &Hand {
        middle: over(chords, hand).max(under(chords, hand)),
        ..*hand
    };
    let mut found = Found::new();
    let mut all: Vec<Vec<Way>> = Vec::with_capacity(chords.len());
    let mut last = before.map(|b| b.0);
    let first = [Way {
        notes: before.map(|b| b.1).unwrap_or_default().into(),
        cost: 0.0,
        from: 0,
    }];
    for asked in chords {
        let home = |c: Chord| c.root.rem_euclid(12) == hand.key.rem_euclid(12);
        let arrives = home(asked.chord) && last.is_some_and(|l| !home(l));
        let mut here = ways(asked, hand, (last.is_none(), arrives), &mut found);
        let froms: &[Way] = all.last().map_or(&first, |w| w);
        for w in &mut here {
            let mut best = (f32::INFINITY, 0);
            for (k, f) in froms.iter().enumerate() {
                // (Cheapest first; and coming home gives back one at most.)
                if f.cost - 1.0 >= best.0 {
                    break;
                }
                let step = last.map_or(0.0, |l| moved((l, &f.notes), (asked, &w.notes), hand));
                if f.cost + step < best.0 {
                    best = (f.cost + step, k);
                }
            }
            (w.cost, w.from) = (w.cost + best.0, best.1);
        }
        if here.is_empty() {
            // (Played as written: the next one starts from nowhere.)
            here.push(Way {
                notes: Rc::default(),
                cost: froms.first().map_or(0.0, |f| f.cost),
                from: 0,
            });
        }
        here.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        last = Some(asked.chord);
        all.push(here);
    }
    let mut k = 0;
    let mut out = Vec::with_capacity(all.len());
    for ways in all.iter().rev() {
        if let Some(w) = ways.get(k) {
            k = w.from;
            out.push(w.notes.to_vec());
        }
    }
    out.reverse();
    out
}

/// The two notes of a chord that say most of it: over a bass its third and its
/// seventh, or its fifth where it has none; with nobody under it (`bare`) its root
/// and its third. One with no third is its root and its fifth.
pub fn pair(chord: Chord, bare: bool) -> Chord {
    let of = |up: &[i32]| -> u16 {
        let there = up.iter().map(|u| (chord.root + u).rem_euclid(12));
        there
            .filter(|c| chord.has_class(*c))
            .map(|c| 1 << c)
            .next()
            .unwrap_or(0)
    };
    let (root, third) = (of(&[0]), of(&[3, 4]));
    let (fifth, seventh) = (of(&[7, 6, 8]), of(&[10, 11, 9]));
    let tones = match () {
        _ if third == 0 => root | fifth,
        _ if bare => root | third,
        _ if seventh != 0 => third | seventh,
        _ => third | fifth,
    };
    // (What has no two of them is left as it is.)
    let tones = if tones.count_ones() == 2 {
        tones
    } else {
        chord.tones
    };
    Chord { tones, ..chord }
}

/// How low the middle of a hand can be, so that all of it is over the bass.
fn over(chords: &[Asked], hand: &Hand) -> f32 {
    let mut low: Vec<(i32, f32)> = chords.iter().flat_map(|c| &c.bottom).copied().collect();
    low.sort_by_key(|b| b.0);
    let time: f32 = low.iter().map(|b| b.1).sum();
    if time < 0.2 * chords.len() as f32 {
        return f32::MIN;
    }
    // (Over its highest notes but for a few.)
    let mut left = 0.8 * time;
    let high = low.iter().find(|b| {
        left -= b.1;
        left <= 0.0
    });
    let room = match hand.manner {
        Manner::Close | Manner::Block | Manner::Two => 5.0,
        Manner::Wide | Manner::Four => 7.0,
    };
    high.map_or(f32::MIN, |h| (h.0 as f32 + room).min(hand.middle + 10.0))
}

/// Where the middle of a hand goes: where the page has it, or as far under
/// that as leaves the tune its own place, but not down to the bass.
fn under(chords: &[Asked], hand: &Hand) -> f32 {
    let mut sung: Vec<(i32, f32)> = (chords.iter().flat_map(|c| &c.tune))
        .filter(|t| t.0 as f32 >= hand.middle - 2.0)
        .copied()
        .collect();
    sung.sort_by_key(|t| t.0);
    let time: f32 = sung.iter().map(|t| t.1).sum();
    if time < 0.2 * chords.len() as f32 {
        return hand.middle;
    }
    // (Its lowest notes but for a few.)
    let mut left = 0.2 * time;
    let low = sung.iter().find(|t| {
        left -= t.1;
        left <= 0.0
    });
    let (room, floor) = match hand.manner {
        Manner::Close | Manner::Block | Manner::Two => (6.0, 50.0),
        Manner::Wide | Manner::Four => (9.0, 48.0),
    };
    let to = low.map_or(hand.middle, |l| l.0 as f32 - room);
    hand.middle.min(to.max(hand.middle - hand.down).max(floor))
}

/// The best ways to hold a chord by itself, each at its own cost.
fn ways(asked: &Asked, hand: &Hand, place: (bool, bool), found: &mut Found) -> Vec<Way> {
    let tones = asked.chord.tones;
    let four = hand.manner == Manner::Four;
    let least = match hand.manner {
        Manner::Two => 2,
        _ => asked.notes.max(tones.count_ones() as usize).max(3),
    };
    let n = if four { least.max(4) } else { least };
    let mut out = held_in(n, asked, hand, place, found);
    // (Over a bass the fourth part can be his; and a tuba has not the room for
    // four on every root.)
    if least < n {
        let fewer = held_in(least, asked, hand, place, found).into_iter();
        out.extend(fewer.map(|w| Way {
            cost: w.cost + 1.5,
            ..w
        }));
    }
    // (On another note than the root, where no bass is, only where there is no
    // other way; then under him, if he does come in, no longer than there is no
    // way round, a hair aside; and as a song begins on the root if that leaves
    // it.)
    let rooted = |out: &mut Vec<Way>| {
        if out.iter().any(|w| asked.rooted(&w.notes)) {
            out.retain(|w| asked.rooted(&w.notes));
        }
    };
    if asked.bare {
        rooted(&mut out);
    }
    let least = out.iter().map(|w| asked.under(&w.notes));
    let least = least.fold(f32::INFINITY, f32::min);
    out.retain(|w| asked.under(&w.notes) <= least + 0.01);
    if place.0 {
        rooted(&mut out);
    }
    // (And mud only where all of that leaves nothing else.)
    let clean = |w: &Way| {
        let mut pairs = w.notes.iter().zip(w.notes.iter().skip(1));
        pairs.all(|(a, b)| !muddy(*a, *b))
    };
    if out.iter().any(clean) {
        out.retain(clean);
    }
    out.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    out.truncate(WAYS);
    out
}

/// The ways to hold a chord in so many notes.
fn held_in(
    n: usize,
    asked: &Asked,
    hand: &Hand,
    place: (bool, bool),
    found: &mut Found,
) -> Vec<Way> {
    let tones = asked.chord.tones;
    let all = found.entry((tones, n)).or_insert_with(|| {
        let from = hand.reach.0.max(hand.middle as i32 - 18);
        let to = hand.reach.1.min(hand.middle as i32 + 16);
        let of: Vec<i32> = (from..=to).filter(|p| asked.chord.has_class(*p)).collect();
        let mut out = Vec::new();
        fill(&of, n, tones, hand.manner, &mut Vec::new(), &mut out);
        out
    });
    let out = (all.iter()).map(|notes| Way {
        cost: alone(notes, asked, hand, place.1),
        notes: notes.clone(),
        from: 0,
    });
    out.collect()
}

/// Every hand of `n` of these notes that has all of `tones` in it.
fn fill(
    of: &[i32],
    n: usize,
    tones: u16,
    manner: Manner,
    held: &mut Vec<i32>,
    out: &mut Vec<Rc<[i32]>>,
) {
    if held.len() == n {
        let has = held.iter().fold(0u16, |t, p| t | 1 << p.rem_euclid(12));
        if has == tones {
            out.push(held.as_slice().into());
        }
        return;
    }
    for (k, p) in of.iter().enumerate() {
        if let (Some(low), Some(under)) = (held.first(), held.last()) {
            let (least, most) = manner.apart(held.len() == 1);
            if p - low > manner.span() || p - under > most {
                break;
            }
            if p - under < least {
                continue;
            }
        }
        held.push(*p);
        fill(
            of.get(k + 1..).unwrap_or_default(),
            n,
            tones,
            manner,
            held,
            out,
        );
        held.pop();
    }
}

/// How far apart two notes have to be, the lower of them this low, not to
/// growl at each other.
fn clear(low: i32) -> i32 {
    match low {
        ..40 => 12,
        40..46 => 7,
        46..48 => 5,
        48..50 => 4,
        50..53 => 3,
        _ => 0,
    }
}

/// Whether two notes together are mud.
pub fn muddy(low: i32, high: i32) -> bool {
    high - low < clear(low)
}

/// What there is against a way of holding a chord, whatever came before.
fn alone(notes: &[i32], asked: &Asked, hand: &Hand, arrives: bool) -> f32 {
    let (Some(low), Some(top)) = (notes.first().copied(), notes.last().copied()) else {
        return 0.0;
    };
    let chord = asked.chord;
    let is = |p: i32, up: &[i32]| up.contains(&(p - chord.root).rem_euclid(12));
    let mut cost = 0.0;
    // Where the page has it.
    let mean = notes.iter().sum::<i32>() as f32 / notes.len() as f32;
    let off = mean - hand.middle;
    // (Lower costs less than higher, but not where little is left of it.)
    let lower = if hand.down < 5.0 { 0.12 } else { 0.06 };
    cost += off * off * if off < 0.0 { lower } else { 0.12 };
    // Clear below, and spaced as the manner has it.
    for (a, b) in notes.iter().zip(notes.iter().skip(1)) {
        cost += 10.0 * (clear(*a) - (b - a)).max(0) as f32;
        cost += match hand.manner {
            Manner::Wide => 0.8 * (5 - (b - a)).max(0) as f32,
            Manner::Four => 0.6 * (3 - (b - a)).max(0) as f32,
            _ => 0.0,
        };
    }
    let span = top - low;
    cost += match hand.manner {
        Manner::Wide => 0.6 * (15 - span).max(0) as f32 + 0.4 * (span - 22).max(0) as f32,
        Manner::Four => 0.4 * (14 - span).max(0) as f32 + 0.3 * (span - 24).max(0) as f32,
        _ => 0.5 * (span - 12).max(0) as f32,
    };
    // What is there twice.
    for (i, p) in notes.iter().enumerate() {
        if notes
            .iter()
            .skip(i + 1)
            .any(|q| (q - p).rem_euclid(12) == 0)
        {
            let leads = (p + 1 - hand.key).rem_euclid(12) == 0;
            cost += match () {
                _ if is(*p, &[0]) => 0.0,
                _ if leads => 4.0,
                _ if is(*p, &[7, 6, 8]) => 0.3,
                _ if is(*p, &[3, 4]) => 1.2,
                _ => 3.0,
            };
        }
    }
    // The bass has the root; without one the chord stands on its own feet.
    if arrives {
        cost += if is(low, &[0]) { 0.0 } else { 2.0 };
        cost += match () {
            _ if is(top, &[0]) => 0.0,
            _ if is(top, &[3, 4]) => 0.4,
            _ => 0.8,
        };
    } else if !asked.bare && is(low, &[0]) {
        cost += 0.6;
    }
    // Over the bass, all of it: a voice under him turns the chord round.
    for (b, share) in &asked.bottom {
        for p in notes {
            cost += share
                * match p.cmp(b) {
                    std::cmp::Ordering::Less => 9.0,
                    std::cmp::Ordering::Equal => 1.0,
                    std::cmp::Ordering::Greater => 0.0,
                };
        }
    }
    // Under the tune: never its own note, and not rubbing at it.
    for (t, share) in &asked.tune {
        for p in notes {
            cost += share
                * match (p - t).abs() {
                    0 => 7.0,
                    1 => 4.0,
                    2 => 1.5,
                    _ => 0.0,
                };
            // (A tune under the hand's middle is one of the low voices: what
            // is well over it does not cover it.)
            let under = (*t as f32) < hand.middle - 5.0;
            if p > t && (!under || p - t <= 4) {
                cost += share * (4.0 + 0.2 * (p - t) as f32);
            }
        }
    }
    cost
}

/// What it costs one voice to go so far.
fn far(d: i32) -> f32 {
    match d.abs() {
        0 => 0.0,
        1 => 0.7,
        2 => 1.1,
        3 => 2.2,
        4 => 3.2,
        d => 4.5 + 1.5 * (d - 5) as f32,
    }
}

/// Which note of the hand that has one more is left out, so that the others
/// go to the other hand's, low to high, by the shortest way (none, if they
/// have as many).
fn odd(a: &[i32], b: &[i32]) -> (Option<usize>, Option<usize>) {
    let without = |more: &[i32], less: &[i32]| {
        (0..more.len()).min_by_key(|k| -> i32 {
            let kept = more.iter().enumerate().filter(|(i, _)| i != k);
            kept.zip(less).map(|((_, x), y)| (x - y).abs()).sum()
        })
    };
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Equal => (None, None),
        std::cmp::Ordering::Greater => (without(a, b), None),
        std::cmp::Ordering::Less => (None, without(b, a)),
    }
}

/// What there is against going from one hand to another.
fn moved((was, from): (Chord, &[i32]), (asked, to): (&Asked, &[i32]), hand: &Hand) -> f32 {
    if from.is_empty() || from == to {
        return 0.0;
    }
    let other = if from.len() == to.len() { 0.0 } else { 0.8 };
    let chord = asked.chord;
    let (no, nor) = odd(from, to);
    let kept = |of: &[i32], no: Option<usize>, k: usize| -> Option<i32> {
        let k = k + usize::from(no.is_some_and(|n| k >= n));
        of.get(k).copied()
    };
    let pairs = || (0..).map_while(|k| kept(from, no, k).zip(kept(to, nor, k)));
    let many = pairs().count();
    let mut cost: f32 = pairs().map(|(a, b)| far(b - a)).sum();
    // (A hand is one weight whether it has three notes or four.)
    cost = other + cost * 3.5 / many.max(1) as f32;
    let up = pairs().filter(|(a, b)| b > a).count();
    let down = pairs().filter(|(a, b)| b < a).count();
    if up == many || down == many {
        cost += 9.0;
    }
    // Fifths and octaves side by side: one voice where there were two.
    let strict = if hand.manner == Manner::Four {
        4.0
    } else {
        1.5
    };
    for (i, (a, b)) in pairs().enumerate() {
        for (c, d) in pairs().skip(i + 1) {
            let hollow = matches!((c - a).rem_euclid(12), 0 | 7);
            if hollow && c - a == d - b && b != a {
                cost += strict;
            }
        }
    }
    // A seventh falls by a step or stays, and what leads home goes home.
    let seventh = was.tones.count_ones() == 4 || hand.manner == Manner::Two;
    let tonic = hand.key.rem_euclid(12);
    let leads = was.has_class(tonic - 1) && chord.has_class(tonic);
    for (a, b) in pairs() {
        let above = (a - was.root).rem_euclid(12);
        if seventh && matches!(above, 9..=11) && !(-2..=0).contains(&(b - a)) {
            cost += 2.5;
        }
        if leads && (a + 1 - tonic).rem_euclid(12) == 0 && !matches!(b - a, 0 | 1) {
            cost += 1.2;
        }
    }
    // Coming home, the outside voices close in or open out.
    let outside = pairs().next().zip(pairs().last());
    if chord.root.rem_euclid(12) == tonic
        && let Some(((a, b), (c, d))) = outside
        && (b - a).signum() * (d - c).signum() < 0
    {
        cost -= 1.0;
    }
    cost
}

/// A player with hands: who, how they hold a chord, and what they reach.
#[derive(Clone, Debug)]
pub struct Player {
    pub name: Rc<str>,
    pub manner: Manner,
    pub reach: (i32, i32),
    /// How far they may go under where the page has their chords.
    pub down: f32,
}

/// A chord a player strikes: which events it is, low to high, and the class
/// of each.
struct Strike {
    at: f64,
    end: f64,
    section: usize,
    chord: Chord,
    notes: Vec<(usize, i32)>,
    /// Whether all of them last as long.
    even: bool,
}

/// The most notes of a chord that a hand spaces: one with more in it has been
/// spaced by the page.
const MOST: usize = 4;

/// The chords these players are given in a song, held as they hold them. Only
/// what the page names as a chord is anyone's to hold: a broken chord, a
/// bass's roots and every tune are left as they are.
///   Everyone hears the others as the page has them, so it is nothing to
/// anybody who is named first.
pub fn lay(music: &mut Music, players: &[Player], key: i32) {
    if players.is_empty() {
        return;
    }
    let lines: Vec<f64> = (music.events.iter())
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| e.at.to_f64())
        .collect();
    let mut sung: Vec<Sung> = (music.events.iter())
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => Some(Sung {
                who: e.part.as_deref(),
                at: e.at.to_f64(),
                end: e.at.to_f64() + e.len.to_f64(),
                pitch: pitch.round() as i32,
                tune: e.pull != Pull::Chord,
                height: f64::INFINITY,
            }),
            _ => None,
        })
        .collect();
    sung.sort_by(|a, b| a.at.total_cmp(&b.at));
    // (A tuba that plays the roots of the chords holds none.)
    let hands: Vec<(&Player, Vec<Vec<Strike>>)> = (players.iter())
        .map(|p| (p, strikes(music, &p.name, &lines)))
        .filter(|h| !h.1.is_empty())
        .collect();
    // (Who has the bottom is asked scene by scene: what somebody plays in one
    // is nothing to the chords of another.)
    let scene = |at: f64| lines.partition_point(|l| *l <= at);
    let mut holds: BTreeSet<(usize, &str)> = BTreeSet::new();
    for (p, lines_of) in &hands {
        holds.extend(lines_of.iter().flatten().map(|s| (s.section, &*p.name)));
    }
    let heights = heights(&sung, scene);
    for s in &mut sung {
        let there = s.who.map(|w| (scene(s.at), w));
        if let Some(there) = there.filter(|t| !holds.contains(t)) {
            s.height = heights.get(&there).copied().unwrap_or(f64::INFINITY);
        }
    }
    // (Which note each event of a chord is now, and those there are besides.)
    let mut now: BTreeMap<usize, Vec<i32>> = BTreeMap::new();
    for (p, lines_of) in &hands {
        let others: Vec<&Sung> = sung.iter().filter(|s| s.who != Some(&*p.name)).collect();
        for chords in lines_of {
            hold(chords, &others, (p, &heights), key, &mut now, music);
        }
    }
    if now.is_empty() {
        return;
    }
    let was = std::mem::take(&mut music.events);
    music.events = Vec::with_capacity(was.len() + now.len());
    for (k, e) in was.into_iter().enumerate() {
        let Some(voices) = now.get(&k) else {
            music.events.push(e);
            continue;
        };
        for to in voices {
            let mut e = e.clone();
            if let What::Note { pitch, .. } = &mut e.what {
                *pitch = *to as f32;
            }
            music.events.push(e);
        }
    }
}

/// A note somebody sounds, from when until when.
struct Sung<'a> {
    who: Option<&'a str>,
    at: f64,
    end: f64,
    pitch: i32,
    /// Whether it is a tune's, and not one of a chord.
    tune: bool,
    /// How high its player is in that scene; one who holds chords in it is out
    /// of this.
    height: f64,
}

/// A player lower than this in a scene has the bottom, under every hand that
/// is higher than he is: g under middle c. (A hand that is lower is a bass
/// itself, by whatever name: monks on their fifths under a cello.)
const LOW: f64 = 55.0;

/// How high somebody is in one scene, on the whole.
type Heights<'a> = BTreeMap<(usize, &'a str), f64>;

fn heights<'a>(sung: &[Sung<'a>], scene: impl Fn(f64) -> usize) -> Heights<'a> {
    let mut all: BTreeMap<(usize, &str), (f64, f64)> = BTreeMap::new();
    for s in sung {
        if let Some(who) = s.who {
            let (sum, time) = all.entry((scene(s.at), who)).or_default();
            *sum += f64::from(s.pitch) * (s.end - s.at);
            *time += s.end - s.at;
        }
    }
    let mean = |(who, (sum, time)): ((usize, &'a str), (f64, f64))| {
        (time > 0.0).then_some((who, sum / time))
    };
    all.into_iter().filter_map(mean).collect()
}

/// The lowest of these notes from moment to moment between two times, each
/// with its share of them.
fn bottom(notes: &[&Sung], from: f64, to: f64) -> Vec<(i32, f32)> {
    let mut cuts: Vec<f64> = notes.iter().flat_map(|n| [n.at, n.end]).collect();
    cuts.retain(|c| *c > from && *c < to);
    cuts.extend([from, to]);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut out: BTreeMap<i32, f64> = BTreeMap::new();
    for (a, b) in cuts.iter().zip(cuts.iter().skip(1)) {
        let there = notes.iter().filter(|n| n.at <= *a && n.end >= *b);
        if let Some(p) = there.map(|n| n.pitch).min() {
            *out.entry(p).or_default() += b - a;
        }
    }
    let share = |t: f64| (t / (to - from).max(1e-9)) as f32;
    out.into_iter().map(|(p, t)| (p, share(t))).collect()
}

/// One line of a player's chords, one after another, put where they hold
/// them.
fn hold(
    strikes: &[Strike],
    others: &[&Sung],
    (p, heights): (&Player, &Heights),
    key: i32,
    now: &mut BTreeMap<usize, Vec<i32>>,
    music: &Music,
) {
    let mut before: Option<(Chord, Vec<i32>)> = None;
    // (Those that sound, as the chords go by.)
    let mut sounding: Vec<&Sung> = Vec::new();
    let mut coming = others.iter().copied().peekable();
    for scene in strikes.chunk_by(|a, b| a.section == b.section) {
        let there = scene.first().map_or(0, |s| s.section);
        let height = heights.get(&(there, &*p.name)).copied();
        let height = height.unwrap_or(f64::INFINITY);
        // Where the page has them, all of the scene's chords together.
        let (mut sum, mut time) = (0.0f64, 0.0f64);
        for s in scene {
            for (i, _) in &s.notes {
                if let Some(What::Note { pitch, .. }) = music.events.get(*i).map(|e| &e.what) {
                    sum += f64::from(*pitch) * (s.end - s.at);
                    time += s.end - s.at;
                }
            }
        }
        let (lo, hi) = (p.reach.0 as f32, p.reach.1 as f32);
        let room = (0.5 * (hi - lo)).clamp(0.0, 9.0);
        let middle = ((sum / time.max(1e-9)) as f32).clamp(lo + room, hi - room);
        let hand = Hand {
            manner: p.manner,
            reach: p.reach,
            middle,
            down: p.down,
            key,
        };
        // (Struck again, or gone on with, a chord is one chord.)
        let same = |a: &Strike, b: &Strike| {
            let of = |s: &Strike| (s.chord.tones, s.chord.root, s.notes.len());
            of(a) == of(b)
        };
        let held: Vec<&[Strike]> = scene.chunk_by(same).collect();
        let asked: Vec<Asked> = (held.iter())
            .filter_map(|h| {
                let one = h.first()?;
                let end = h.iter().map(|s| s.end).fold(one.end, f64::max);
                sounding.retain(|o| o.end > one.at);
                while let Some(o) = coming.next_if(|o| o.at < end) {
                    if o.end > one.at {
                        sounding.push(o);
                    }
                }
                let over = || sounding.iter().filter(|o| o.at < end);
                let long = (end - one.at).max(1e-9);
                let tune = over().filter(|o| o.tune).map(|o| {
                    let share = (o.end.min(end) - o.at.max(one.at)) / long;
                    (o.pitch, share as f32)
                });
                let low: Vec<&Sung> = over()
                    .filter(|o| o.height < height.min(LOW))
                    .copied()
                    .collect();
                let bare = |s: &Strike| {
                    let there = bottom(&low, s.at, s.end);
                    there.iter().map(|b| b.1).sum::<f32>() < 0.5
                };
                let bare = h.iter().any(bare);
                let chord = match p.manner {
                    Manner::Two => pair(one.chord, bare),
                    _ => one.chord,
                };
                Some(Asked {
                    chord,
                    notes: one.notes.len(),
                    tune: tune.collect(),
                    bottom: bottom(&low, one.at, end),
                    bare,
                })
            })
            .collect();
        let was = before.as_ref().map(|b| (b.0, &*b.1));
        let found = voiced(&asked, &hand, was);
        for ((strikes, asked), voices) in held.iter().zip(&asked).zip(found) {
            if voices.is_empty() {
                continue;
            }
            for s in strikes.iter() {
                given(&s.notes, &voices, s.even, now);
            }
            before = Some((asked.chord, voices));
        }
    }
}

/// Each voice given to the note of the page that it is: of its own class, so
/// that what is written to last longer is the same note still. What is written
/// twice and held once takes a voice that is left, if it lasts as long as the
/// others; and what is left then doubles the note it is an octave of.
fn given(notes: &[(usize, i32)], voices: &[i32], even: bool, now: &mut BTreeMap<usize, Vec<i32>>) {
    let mut left: Vec<i32> = voices.to_vec();
    let mut own: Vec<Vec<i32>> = Vec::with_capacity(notes.len());
    for (_, class) in notes {
        let k = left.iter().position(|v| v.rem_euclid(12) == *class);
        own.push(k.map(|k| left.remove(k)).into_iter().collect());
    }
    for o in own.iter_mut().filter(|o| even && o.is_empty()) {
        if !left.is_empty() {
            o.push(left.remove(0));
        }
    }
    for v in left {
        let k = notes.iter().rposition(|n| n.1 == v.rem_euclid(12));
        if let Some(o) = k.and_then(|k| own.get_mut(k)) {
            o.push(v);
        }
    }
    for ((i, _), own) in notes.iter().zip(own) {
        now.insert(*i, own);
    }
}

/// The chords a player strikes, in time: one line of them, and another for
/// what they strike beside it, the lower first. Each is a chord by itself.
fn strikes(music: &Music, who: &str, lines: &[f64]) -> Vec<Vec<Strike>> {
    let whole = |p: f32| (p == p.round()).then_some(p as i32);
    let mut own: Vec<(&Event, i32, usize)> = (music.events.iter().enumerate())
        .filter(|(_, e)| e.pull == Pull::Chord && e.part.as_deref() == Some(who))
        .filter_map(|(i, e)| match e.what {
            What::Note { pitch, .. } => Some((e, whole(pitch)?, i)),
            _ => None,
        })
        .collect();
    let from = |e: &Event| (e.at, e.by.file.clone(), e.by.line, e.by.col);
    own.sort_by(|a, b| from(a.0).cmp(&from(b.0)).then(a.1.cmp(&b.1)));
    let chord = |now: &[(&Event, i32, usize)]| -> Option<Strike> {
        let (first, low, _) = now.first()?;
        let tones = now.iter().fold(0u16, |t, n| t | 1 << n.1.rem_euclid(12));
        let at = first.at.to_f64();
        let long = now.iter().map(|n| n.0.len.to_f64()).fold(0.0, f64::max);
        let named = (3..=MOST).contains(&now.len()) && tones.count_ones() >= 2;
        named.then(|| Strike {
            at,
            end: at + long,
            section: lines.partition_point(|l| *l <= at),
            chord: Chord {
                at: first.at,
                tones,
                root: low.rem_euclid(12),
            },
            notes: now.iter().map(|n| (n.2, n.1.rem_euclid(12))).collect(),
            even: now.iter().all(|n| n.0.len == first.len),
        })
    };
    let mut all: Vec<Vec<Strike>> = Vec::new();
    for now in own.chunk_by(|a, b| a.0.at == b.0.at) {
        let mut beside: Vec<(i32, Strike)> = (now.chunk_by(|a, b| a.0.by == b.0.by))
            .filter_map(|c| Some((c.first()?.1, chord(c)?)))
            .collect();
        beside.sort_by_key(|c| c.0);
        for (k, (_, c)) in beside.into_iter().enumerate() {
            match all.get_mut(k) {
                Some(line) => line.push(c),
                None => all.push(vec![c]),
            }
        }
    }
    all
}

/// Which notes `who` has struck last before bar `line` and which of them go
/// on into a chord over it: those that are in it; if none is, the highest,
/// which will have to go somewhere; all of them if there is no chord. As
/// places in the music, low to high.
///   Asked once the chords are held ([`lay`]), it names the voices that are
/// heard: whoever holds one over a line holds that.
pub fn staying(music: &Music, who: &str, line: Q, on: Option<Chord>) -> Vec<usize> {
    let mut last: Vec<(usize, f32, Q)> = (music.events.iter().enumerate())
        .filter(|(_, e)| e.part.as_deref() == Some(who) && e.at < line)
        .filter_map(|(i, e)| match e.what {
            What::Note { pitch, .. } => Some((i, pitch, e.at)),
            _ => None,
        })
        .collect();
    let struck = last.iter().map(|n| n.2).max();
    // (Struck a hair apart is struck together.)
    let hair = Q::ratio::<1, 64>();
    last.retain(|n| struck.is_some_and(|s| s.minus(n.2).is_ok_and(|d| d <= hair)));
    last.sort_by(|a, b| a.1.total_cmp(&b.1));
    if let Some(on) = on {
        if last.iter().any(|n| on.has(n.1)) {
            last.retain(|n| on.has(n.1));
        } else {
            last = last.split_off(last.len().saturating_sub(1));
        }
    }
    last.into_iter().map(|n| n.0).collect()
}
