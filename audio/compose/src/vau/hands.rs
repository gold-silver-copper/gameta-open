//! Whoever holds chords has hands: from chord to chord they go to the
//! nearest good way of holding the next one.
//!
//! A page names chords, `(chords (1 1) (6 1 seven))`, and where they lie: the
//! octave they are written in. Which note is on top, how far apart they are
//! and who moves where is the player's. A note two chords share stays where
//! it is, the others go by a step or two and not all the same way, a seventh
//! falls, the first of the key is come to as home, and all of it keeps under
//! the tune. The chord heard is the chord named: every note of it, no other.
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
}

impl Manner {
    pub fn named(w: &str) -> Option<Manner> {
        Some(match w {
            "block" => Manner::Block,
            "close" => Manner::Close,
            "wide" => Manner::Wide,
            "four" => Manner::Four,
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
            | Instrument::Noise
            | Instrument::Deck => Manner::Block,
            _ if chair == Kind::Bass => Manner::Block,
            Instrument::Brass(_)
            | Instrument::Sound(
                S::Pipes
                | S::PipePad
                | S::Choir(_)
                | S::Bowed(_)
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
            (Manner::Wide, _) => (2, 16),
        }
    }

    fn span(self) -> i32 {
        match self {
            Manner::Close | Manner::Block => 16,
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
    /// Whether somebody has the bottom under it.
    pub floor: bool,
}

/// A way to hold a chord, and the cheapest way there so far.
struct Way {
    notes: Vec<i32>,
    cost: f32,
    from: usize,
}

/// The most ways of holding one chord that are gone into.
const WAYS: usize = 24;

/// The voices of each chord, low to high, after `before` (the chord held
/// last, and its voices): the cheapest way through all of them. None for a
/// chord that has no way under this hand: it is played as it is written.
pub fn voiced(chords: &[Asked], hand: &Hand, before: Option<(Chord, &[i32])>) -> Vec<Vec<i32>> {
    let hand = &Hand {
        middle: under(chords, hand),
        ..*hand
    };
    let mut all: Vec<Vec<Way>> = Vec::with_capacity(chords.len());
    let mut last = before.map(|b| b.0);
    let first = [Way {
        notes: before.map(|b| b.1.to_vec()).unwrap_or_default(),
        cost: 0.0,
        from: 0,
    }];
    for asked in chords {
        let home = |c: Chord| c.root.rem_euclid(12) == hand.key.rem_euclid(12);
        let arrives = home(asked.chord) && last.is_some_and(|l| !home(l));
        let mut here = ways(asked, hand, arrives);
        let froms: &[Way] = all.last().map_or(&first, |w| w);
        for w in &mut here {
            let mut best = (f32::INFINITY, 0);
            for (k, f) in froms.iter().enumerate() {
                if f.cost - 1.0 >= best.0 {
                    continue;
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
            let least = (froms.iter().enumerate()).min_by(|a, b| a.1.cost.total_cmp(&b.1.cost));
            here.push(Way {
                notes: Vec::new(),
                cost: least.map_or(0.0, |l| l.1.cost),
                from: least.map_or(0, |l| l.0),
            });
        }
        last = Some(asked.chord);
        all.push(here);
    }
    let mut k = (all.last().into_iter().flatten().enumerate())
        .min_by(|a, b| a.1.cost.total_cmp(&b.1.cost))
        .map_or(0, |w| w.0);
    let mut out = Vec::with_capacity(all.len());
    for ways in all.iter_mut().rev() {
        if let Some(w) = ways.get_mut(k) {
            k = w.from;
            out.push(std::mem::take(&mut w.notes));
        }
    }
    out.reverse();
    out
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
        Manner::Close | Manner::Block => (6.0, 50.0),
        Manner::Wide | Manner::Four => (9.0, 48.0),
    };
    let to = low.map_or(hand.middle, |l| l.0 as f32 - room);
    hand.middle.min(to.max(hand.middle - hand.down).max(floor))
}

/// The best ways to hold a chord by itself, each at its own cost.
fn ways(asked: &Asked, hand: &Hand, arrives: bool) -> Vec<Way> {
    let classes = asked.chord.tones.count_ones() as usize;
    let least = if hand.manner == Manner::Four { 4 } else { 3 };
    let n = asked.notes.max(classes).max(least);
    let from = hand.reach.0.max(hand.middle as i32 - 18);
    let to = hand.reach.1.min(hand.middle as i32 + 16);
    let tones: Vec<i32> = (from..=to).filter(|p| asked.chord.has_class(*p)).collect();
    let mut out = Vec::new();
    fill(
        &tones,
        n,
        asked.chord.tones,
        hand.manner,
        &mut Vec::new(),
        &mut out,
    );
    // (Mud only where there is nothing else.)
    let clean = |notes: &Vec<i32>| {
        let mut pairs = notes.iter().zip(notes.iter().skip(1));
        pairs.all(|(a, b)| !muddy(*a, *b))
    };
    if out.iter().any(clean) {
        out.retain(clean);
    }
    let mut out: Vec<Way> = (out.into_iter())
        .map(|notes| Way {
            cost: alone(&notes, asked, hand, arrives),
            notes,
            from: 0,
        })
        .collect();
    out.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    out.truncate(WAYS);
    out
}

/// Every hand of `n` of these notes that has all of `tones` in it.
fn fill(
    of: &[i32],
    n: usize,
    tones: u16,
    manner: Manner,
    held: &mut Vec<i32>,
    out: &mut Vec<Vec<i32>>,
) {
    if held.len() == n {
        let has = held.iter().fold(0u16, |t, p| t | 1 << p.rem_euclid(12));
        if has == tones {
            out.push(held.clone());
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
    // (Lower costs less than higher.)
    cost += off * off * if off < 0.0 { 0.06 } else { 0.12 };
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
    } else if asked.floor {
        cost += if is(low, &[0]) { 0.6 } else { 0.0 };
    } else if is(low, &[7, 6, 8]) {
        cost += 2.0;
    }
    // Under the tune: never its own note, and not rubbing at it.
    for (t, share) in &asked.tune {
        for p in notes {
            cost += share
                * match (p - t).abs() {
                    0 => 7.0,
                    1 => 2.5,
                    2 => 1.0,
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

/// Which voice of one hand goes to which of another, low to high: where one
/// has more, the ones that come or go are those that cost least.
fn paired(a: &[i32], b: &[i32]) -> Vec<(i32, i32)> {
    let sum = |a: &[i32], b: &[i32], without: usize| -> i32 {
        let kept = a.iter().enumerate().filter(|(k, _)| *k != without);
        kept.zip(b).map(|((_, x), y)| (x - y).abs()).sum()
    };
    let fewer = |more: &[i32], less: &[i32]| -> Vec<i32> {
        let mut more = more.to_vec();
        while more.len() > less.len() {
            let k = (0..more.len()).min_by_key(|k| sum(&more, less, *k));
            more.remove(k.unwrap_or(0));
        }
        more
    };
    let (a, b) = (fewer(a, b), fewer(b, a));
    a.into_iter().zip(b).collect()
}

/// What there is against going from one hand to another.
fn moved((was, from): (Chord, &[i32]), (asked, to): (&Asked, &[i32]), hand: &Hand) -> f32 {
    if from.is_empty() || from == to {
        return 0.0;
    }
    let chord = asked.chord;
    let pairs = paired(from, to);
    let mut cost: f32 = pairs.iter().map(|(a, b)| far(b - a)).sum();
    // (A hand is one weight whether it has three notes or four.)
    cost *= 3.5 / pairs.len().max(1) as f32;
    let up = pairs.iter().filter(|(a, b)| b > a).count();
    let down = pairs.iter().filter(|(a, b)| b < a).count();
    if up == pairs.len() || down == pairs.len() {
        cost += 9.0;
    }
    // Fifths and octaves side by side: one voice where there were two.
    let strict = if hand.manner == Manner::Four {
        4.0
    } else {
        1.5
    };
    for (i, (a, b)) in pairs.iter().enumerate() {
        for (c, d) in pairs.iter().skip(i + 1) {
            let hollow = matches!((c - a).rem_euclid(12), 0 | 7);
            if hollow && c - a == d - b && b != a {
                cost += strict;
            }
        }
    }
    // A seventh falls by a step or stays, and what leads home goes home.
    let seventh = was.tones.count_ones() == 4;
    let tonic = hand.key.rem_euclid(12);
    let leads = was.has_class(tonic - 1) && chord.has_class(tonic);
    for (a, b) in &pairs {
        let above = (a - was.root).rem_euclid(12);
        if seventh && matches!(above, 9..=11) && !(-2..=0).contains(&(b - a)) {
            cost += 2.5;
        }
        if leads && (a + 1 - tonic).rem_euclid(12) == 0 && !matches!(b - a, 0 | 1) {
            cost += 1.2;
        }
    }
    // Coming home, the outside voices close in or open out.
    let outside = pairs.first().zip(pairs.last());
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

/// A chord a player strikes: which events it is, low to high.
struct Strike {
    at: f64,
    end: f64,
    section: usize,
    chord: Chord,
    notes: Vec<usize>,
}

/// A pitch that is one of the twelve.
fn whole(p: f32) -> Option<i32> {
    (p == p.round()).then_some(p as i32)
}

/// The chords these players are given in a song, held as they hold them. Only
/// what the page names as a chord is anyone's to hold: a broken chord, a
/// bass's roots and every tune are left as they are.
pub fn lay(music: &mut Music, players: &[Player], key: i32) {
    if players.is_empty() {
        return;
    }
    let lines: Vec<f64> = (music.events.iter())
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| e.at.to_f64())
        .collect();
    for p in players {
        // (Each hears those before them as they are held by now.)
        let more = hold(music, p, key, &lines);
        if more.iter().any(|m| !m.is_empty()) {
            let was = std::mem::take(&mut music.events);
            for (e, more) in was.into_iter().zip(more) {
                let others = more.into_iter().map(|to| {
                    let mut e = e.clone();
                    if let What::Note { pitch, .. } = &mut e.what {
                        *pitch = to as f32;
                    }
                    e
                });
                let others: Vec<Event> = others.collect();
                music.events.push(e);
                music.events.extend(others);
            }
        }
    }
}

/// One player's chords put where they hold them; and for each event of the
/// music the voices there are above those that were written.
fn hold(music: &mut Music, p: &Player, key: i32, lines: &[f64]) -> Vec<Vec<i32>> {
    let mut more = vec![Vec::new(); music.events.len()];
    let strikes = strikes(music, &p.name, lines);
    if strikes.is_empty() {
        return more;
    }
    // What the others sound: from when, until when, which note, and whether
    // it is a tune's.
    let others: Vec<(f64, f64, i32, bool)> = (music.events.iter())
        .filter(|e| e.part.as_deref() != Some(&*p.name))
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => {
                let at = e.at.to_f64();
                let tune = e.pull != Pull::Chord;
                Some((at, at + e.len.to_f64(), pitch.round() as i32, tune))
            }
            _ => None,
        })
        .collect();
    let mut before: Option<(Chord, Vec<i32>)> = None;
    for scene in strikes.chunk_by(|a, b| a.section == b.section) {
        // Where the page has them, all of the scene's chords together.
        let (mut sum, mut time) = (0.0f64, 0.0f64);
        for s in scene {
            for i in &s.notes {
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
        let held: Vec<&[Strike]> = scene
            .chunk_by(|a, b| a.chord.tones == b.chord.tones && a.chord.root == b.chord.root)
            .collect();
        let asked: Vec<Asked> = (held.iter())
            .filter_map(|h| {
                let (one, end) = (h.first()?, h.last()?.end);
                let within = |o: &&(f64, f64, i32, bool)| o.0 < end && o.1 > one.at;
                let tune = (others.iter().filter(within))
                    .filter(|o| o.3)
                    .map(|o| {
                        let share = (o.1.min(end) - o.0.max(one.at)) / (end - one.at).max(1e-9);
                        (o.2, share as f32)
                    })
                    .collect();
                Some(Asked {
                    chord: one.chord,
                    notes: h.iter().map(|s| s.notes.len()).max().unwrap_or(0),
                    tune,
                    floor: others
                        .iter()
                        .any(|o| o.0 <= one.at && o.1 > one.at && (o.2 as f32) < middle - 9.0),
                })
            })
            .collect();
        let was = before.as_ref().map(|b| (b.0, &*b.1));
        let found = voiced(&asked, &hand, was);
        for ((strikes, asked), voices) in held.iter().zip(&asked).zip(found) {
            if voices.is_empty() {
                continue;
            }
            for i in strikes.iter() {
                for (k, n) in i.notes.iter().enumerate() {
                    if let (Some(e), Some(to)) = (music.events.get_mut(*n), voices.get(k))
                        && let What::Note { pitch, .. } = &mut e.what
                    {
                        *pitch = *to as f32;
                    }
                }
                let over = voices.get(i.notes.len()..).unwrap_or_default();
                if let Some(m) = i.notes.last().and_then(|n| more.get_mut(*n)) {
                    m.extend(over);
                }
            }
            before = Some((asked.chord, voices));
        }
    }
    more
}

/// The chords a player strikes, in time.
fn strikes(music: &Music, who: &str, lines: &[f64]) -> Vec<Strike> {
    let mut own: Vec<(Q, i32, usize)> = (music.events.iter().enumerate())
        .filter(|(_, e)| e.pull == Pull::Chord && e.part.as_deref() == Some(who))
        .filter_map(|(i, e)| match e.what {
            What::Note { pitch, .. } => Some((e.at, whole(pitch)?, i)),
            _ => None,
        })
        .collect();
    own.sort();
    let chord = |now: &[(Q, i32, usize)]| -> Option<Strike> {
        let low = now.first()?;
        let tones = now.iter().fold(0u16, |t, n| t | 1 << n.1.rem_euclid(12));
        let at = low.0.to_f64();
        let ends = now.iter().filter_map(|n| music.events.get(n.2));
        let long = ends.map(|e| e.len.to_f64()).fold(0.0, f64::max);
        let named = now.len() >= 3 && (2..=4).contains(&tones.count_ones());
        named.then(|| Strike {
            at,
            end: at + long,
            section: lines.partition_point(|l| *l <= at),
            chord: Chord {
                at: low.0,
                tones,
                root: low.1.rem_euclid(12),
            },
            notes: now.iter().map(|n| n.2).collect(),
        })
    };
    own.chunk_by(|a, b| a.0 == b.0).filter_map(chord).collect()
}

/// The notes of `who` that sound right up to bar `line` or over it, low to
/// high: what there is to hold on to where one scene goes over to the next.
pub fn sounding<'a>(music: &'a Music, who: &str, line: Q) -> Vec<&'a Event> {
    let pitch = |e: &Event| match e.what {
        What::Note { pitch, .. } => pitch,
        _ => 0.0,
    };
    let mut out: Vec<&Event> = (music.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. }) && e.part.as_deref() == Some(who))
        .filter(|e| e.at < line && e.at.plus(e.len).is_ok_and(|end| end >= line))
        .collect();
    out.sort_by(|a, b| pitch(a).total_cmp(&pitch(b)));
    out
}
