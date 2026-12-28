//! A pianist's foot is on the pedal, without being told.
//!
//! It comes up as the harmony changes and goes down again a moment later, once
//! the new notes are struck: what the hands let go rings on until the next
//! chord, and no chord runs into another. In quick changes it goes halfway; a
//! dry passage, a riff and a silence have none. What a page says of `pedal`,
//! the player's or a gesture's, goes before it.

use super::breathe::{beats, time};
use super::music::{Event, What};
use super::ways::Piece;
use crate::pattern::time::{Q, Refused};

/// Seconds from a chord to the foot going down after it: a quick change, and one
/// of two seconds and more.
const AFTER: (f64, f64) = (0.06, 0.12);
/// Seconds a harmony lasts that is worth the pedal at all, and all of it.
const WORTH: (f64, f64) = (0.35, 0.7);
/// Strokes a second that take half a pedal, and that take none.
const FAST: (f64, f64) = (4.5, 9.0);
/// Seconds under which a note is dry whatever comes after it, and under which it
/// is if it lasts less than half the way to the next.
const DRY: (f64, f64) = (0.12, 0.3);
/// Beats without a new note after which the foot leaves with the last of them.
const REST: f64 = 1.0;
/// Struck so near one another (beats), notes are struck together.
const HAIR: f64 = 1.0 / 16.0;

/// Notes struck together, in beats: when, until when, and which.
#[derive(Clone, Debug)]
struct Stroke {
    at: f64,
    end: f64,
    notes: Vec<i32>,
    /// Let go at once, as written.
    short: bool,
}

/// Strokes over one harmony, from its first until the foot comes up.
#[derive(Debug, Default)]
struct Catch {
    strokes: Vec<Stroke>,
    end: f64,
}

/// Whether these two run into one another under a pedal: a step apart where they
/// lie, or the sharp side of an octave.
fn clash(a: i32, b: i32) -> bool {
    matches!((a - b).abs(), 1 | 2 | 13)
}

impl Catch {
    /// Whether `s` goes on over this harmony: its own notes again, or others of
    /// a chord broken upwards.
    fn takes(&self, s: &Stroke) -> bool {
        let held = || self.strokes.iter().flat_map(|s| &s.notes).copied();
        let has = |n: i32| held().any(|h| (h - n).rem_euclid(12) == 0);
        let new: Vec<i32> = s.notes.iter().copied().filter(|n| !has(*n)).collect();
        let lowest = held().min().unwrap_or(i32::MAX);
        let fits = |n: &i32| *n > lowest && !held().any(|h| clash(h, *n));
        new.is_empty() || (s.notes.len() < 3 && new.iter().all(fits))
    }

    /// How far down the foot goes: 0, a half or 1.
    fn depth(&self, spb: f64) -> f64 {
        let long = self.strokes.first().map_or(0.0, |s| self.end - s.at) * spb;
        let count = self.strokes.len();
        let next = self.strokes.iter().skip(1).map(|s| s.at);
        let dry = (self.strokes.iter().zip(next.chain([self.end]))).filter(|(s, next)| {
            let lasts = (s.end - s.at) * spb;
            let gap = lasts < DRY.1 && s.end - s.at < 0.5 * (next - s.at);
            s.short || lasts < DRY.0 || gap
        });
        let again = (self.strokes.iter().zip(self.strokes.iter().skip(1)))
            .filter(|(a, b)| a.notes == b.notes);
        let (dry, again) = (dry.count(), again.count());
        // (A beat in seconds is a rounded number: on a mark to a hair is not over it.)
        let fast = count as f64 / long.max(1e-9) - 1e-6;
        // (The same again and again, and not slowly, is a riff.)
        let riff = count >= 3 && 2 * again >= count - 1 && fast > 3.0;
        if long < WORTH.0 || 2 * dry > count || riff || (count > 2 && fast > FAST.1) {
            0.0
        } else if long < WORTH.1 || (count > 2 && fast > FAST.0) {
            0.5
        } else {
            1.0
        }
    }
}

/// What `who` strikes, in time.
fn strokes(events: &[Event], who: &str) -> Vec<Stroke> {
    let mut all: Vec<Stroke> = (events.iter())
        .filter(|e| e.part.as_deref() == Some(who))
        .filter_map(|e| match e.what {
            What::Note { pitch, short, .. } => Some(Stroke {
                at: beats(e.at),
                end: beats(e.at) + beats(e.len),
                notes: vec![pitch.round() as i32],
                short,
            }),
            _ => None,
        })
        .collect();
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut out: Vec<Stroke> = Vec::new();
    for s in all {
        match out.last_mut().filter(|o| s.at - o.at <= HAIR) {
            Some(o) => {
                o.end = o.end.max(s.end);
                o.short &= s.short;
                o.notes.extend(s.notes);
            }
            None => out.push(s),
        }
    }
    out
}

/// The harmonies they go through, each until the next, or until a rest.
fn catches(strokes: Vec<Stroke>) -> Vec<Catch> {
    let mut all: Vec<Catch> = Vec::new();
    for s in strokes {
        let rests = |c: &Catch| {
            let last = c.strokes.iter().map(|s| s.end).fold(0.0, f64::max);
            (s.at - last > REST).then_some(last)
        };
        if let Some(c) = all.last_mut() {
            let rest = rests(c);
            c.end = rest.unwrap_or(s.at);
            if rest.is_none() && c.takes(&s) {
                c.strokes.push(s);
                continue;
            }
        }
        all.push(Catch {
            strokes: vec![s],
            end: 0.0,
        });
    }
    if let Some(c) = all.last_mut() {
        c.end = c.strokes.iter().map(|s| s.end).fold(0.0, f64::max);
    }
    all
}

/// Where `who`'s foot is through a song at `bpm`: piece by piece, up between
/// them. Where everyone stops, or they are out, it is up as well.
pub fn pedal(events: &[Event], who: &str, bpm: u32) -> Result<Vec<Piece>, Refused> {
    let spb = 60.0 / f64::from(bpm.max(1));
    let mut stops: Vec<(f64, f64)> = (events.iter())
        .filter(|e| match &e.what {
            What::Hush => true,
            What::Out(out) => out.iter().any(|w| **w == *who),
            _ => false,
        })
        .map(|e| (beats(e.at), beats(e.at) + beats(e.len)))
        .collect();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Piece> = Vec::new();
    let mut put = |a: f64, b: f64, to: f64| {
        let (at, end) = (time(a), time(b));
        let last = out.last().map_or(Q::ZERO, |p| p.end);
        if at > last {
            out.push(Piece {
                at: last,
                end: at,
                from: 0.0,
                to: 0.0,
            });
        }
        let at = at.max(last);
        if end > at {
            out.push(Piece {
                at,
                end,
                from: to,
                to,
            });
        }
    };
    let caught = catches(strokes(events, who));
    for c in &caught {
        let Some(first) = c.strokes.first() else {
            continue;
        };
        let depth = c.depth(spb);
        let long = (c.end - first.at) * spb;
        let after = AFTER.0 + (AFTER.1 - AFTER.0) * (long / 2.0).min(1.0);
        let mut from = first.at + after / spb;
        let over = stops.iter().filter(|s| s.1 > first.at && s.0 < c.end);
        for (stop, on) in over.copied().chain([(c.end, c.end)]) {
            if depth > 0.0 && stop > from {
                put(from, stop, depth);
            }
            from = from.max(on);
        }
    }
    // (And it is up when they are done.)
    if let Some(end) = caught.last().map(|c| c.end) {
        put(end, end + 4.0, 0.0);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a grand's foot is at these bars, in a page of four bars.
    fn foot(line: &str, says: &str, at: &[f64]) -> Vec<f32> {
        let text = format!(
            "(song t (bpm 80) (key d minor) (players (it grand {says})) (section 4 full (it {line})))"
        );
        let p = super::super::piece_of("test", 0, text.clone())
            .unwrap_or_else(|e| panic!("{e}: {text}"));
        let turned = p.score.turned(0);
        let line = turned.iter().find(|t| t.word == "pedal");
        (at.iter())
            .map(|b| line.map_or(0.0, |l| l.at(time(4.0 * b)).unwrap_or(0.0)))
            .collect()
    }

    #[test]
    fn a_pianist_changes_the_pedal_after_the_chord() {
        // (A bar is three seconds: up as the second chord comes, down a tenth of
        // a second later, and at the end up.)
        let chords = "(chords (1 1) (4 1) (5 1) (1 1))";
        let seen = foot(chords, "", &[0.005, 0.5, 0.98, 1.005, 1.1, 1.9, 2.005, 2.1]);
        assert_eq!(seen, [0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
        // (What the page says goes before.)
        assert_eq!(foot(chords, "(pedal 0)", &[0.5, 1.5]), [0.0; 2]);
        assert_eq!(foot(chords, "(pedal 0.5)", &[0.005, 1.005]), [0.5; 2]);
        let own = format!("(shaped pedal (shape 0.25) {chords})");
        assert_eq!(foot(&own, "", &[0.5, 1.5]), [0.25; 2]);
        // (Given back to the player, it is their foot again.)
        let back = format!("(shaped pedal (shape -) {chords})");
        assert_eq!(foot(&back, "", &[0.5, 1.005, 1.1]), [1.0, 0.0, 1.0]);
    }

    fn stroke(at: f64, len: f64, notes: &[i32]) -> Stroke {
        Stroke {
            at,
            end: at + len,
            notes: notes.to_vec(),
            short: false,
        }
    }

    /// How deep, for each harmony, at two strokes a second a beat.
    fn deep(strokes: Vec<Stroke>) -> Vec<f64> {
        catches(strokes).iter().map(|c| c.depth(0.5)).collect()
    }

    #[test]
    fn a_broken_chord_is_one_and_a_tune_is_none() {
        let broken = |low: i32, at: f64| {
            let up = [0, 7, 12, 15, 19, 15, 12, 7].into_iter().enumerate();
            up.map(move |(k, n)| stroke(at + 0.5 * k as f64, 0.5, &[low + n]))
        };
        let two: Vec<Stroke> = broken(38, 0.0).chain(broken(43, 4.0)).collect();
        assert_eq!(deep(two), [1.0, 1.0]);
        // (A quick scale is as dry as it is written.)
        let scale = [62, 64, 65, 67, 69, 71].iter().enumerate();
        let scale = scale.map(|(k, n)| stroke(0.5 * k as f64, 0.5, &[*n]));
        assert!(deep(scale.collect()).iter().all(|d| *d == 0.0));
        // (So are a chord let go at once, and the same one hammered.)
        let hit = |k: i32, each: f64, len: f64| stroke(each * f64::from(k), len, &[50, 57, 65]);
        assert_eq!(deep((0..4).map(|k| hit(k, 1.0, 0.2)).collect()), [0.0]);
        assert_eq!(deep((0..8).map(|k| hit(k, 0.5, 0.5)).collect()), [0.0]);
        // (And one let go long before the next.)
        assert_eq!(deep((0..4).map(|k| hit(k, 2.0, 0.5)).collect()), [0.0; 4]);
        // (A rest is silent, and what comes after it is caught anew.)
        let far = catches(vec![hit(0, 1.0, 1.0), hit(8, 1.0, 1.0)]);
        assert_eq!(far.iter().map(|c| c.end).collect::<Vec<_>>(), [1.0, 9.0]);
    }

    #[test]
    fn as_fast_as_a_mark_is_not_faster_wherever_it_begins() {
        // Strokes `each` so many beats, every one held for half a beat or more, and
        // another harmony after them.
        let depth = |same: bool, bpm: f64, each: f64, from: f64, count: usize| {
            let up = [0, 7, 12, 15, 19, 15, 12, 7].into_iter().cycle();
            let mut all: Vec<Stroke> = (up.take(count).enumerate())
                .map(|(k, n)| {
                    let chord = if same { vec![50, 57, 65] } else { vec![50 + n] };
                    stroke(from + each * k as f64, each.max(0.5), &chord)
                })
                .collect();
            all.push(stroke(from + each * count as f64, 4.0, &[49, 53, 56]));
            catches(all).first().map(|c| c.depth(60.0 / bpm))
        };
        for (from, count) in (0..64).flat_map(|b| (4..9).map(move |n| (f64::from(b) / 6.0, n))) {
            for (same, bpm, each, deep) in [
                // (The same again: three a second, and a little more, which is a riff.)
                (true, 90.0, 0.5, 1.0),
                (true, 180.0, 1.0, 1.0),
                (true, 91.0, 0.5, 0.0),
                // (Broken: four and a half a second, and nine.)
                (false, 135.0, 0.5, 1.0),
                (false, 136.0, 0.5, 0.5),
                (false, 135.0, 0.25, 0.5),
                (false, 136.0, 0.25, 0.0),
            ] {
                let seen = depth(same, bpm, each, from, count);
                assert_eq!(
                    seen,
                    Some(deep),
                    "{count} from beat {from}, {each} each at {bpm}"
                );
            }
        }
    }
}
