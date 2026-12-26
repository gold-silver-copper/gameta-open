//! Whoever plays on their breath has to take one.
//!
//! A note uses air for as long as it sounds, faster the harder it is played;
//! a silence, a quarter second or a sip between quick notes, fills the lungs again. Where a line would
//! go on longer than its player's air, the breaths are planned over the
//! whole of it, as a player marks a part: as few as will do, and two at
//! good places (a bar line, before a leap, after a long note) rather than
//! one at a bad one. The note before a breath is cut short, the one after
//! starts afresh.

use super::music::{Event, What};
use crate::pattern::time::{Q, Refused};
use std::collections::BTreeMap;

/// Seconds a breath takes where there is time for it, and the sip of one a
/// player snatches between quick notes.
const REFILL: f64 = 0.25;
const SIP: f64 = 0.06;

/// What of a note so long (seconds) is given up for a breath after it.
fn given(length: f64) -> f64 {
    (length / 2.0).clamp(SIP, REFILL)
}
/// Seconds a player can play at moderate force on one breath; none for those
/// who do not breathe (a bag holds the gaida's air; a choir's singers take
/// turns).
pub fn lungs(instrument: &str) -> Option<f64> {
    Some(match instrument {
        "horn" | "trombone" => 10.0,
        "trumpet" => 9.0,
        "tuba" => 7.0,
        "clarinet" => 12.0,
        "oboe" => 14.0,
        "flute" | "bansuri" => 7.5,
        "ney" => 6.0,
        _ => return None,
    })
}

/// How fast a note of this force uses air, against moderate force.
fn rate(vel: f64) -> f64 {
    (0.5 + vel.clamp(0.0, 1.0)) / 1.2
}

/// A note of a line, in beats.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tone {
    at: f64,
    end: f64,
    pitch: f32,
    vel: f64,
}

/// Where a breath may go in a run of notes: before note `next`, or inside
/// note `next - 1` at beat `at` (a held note taken again).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    at: f64,
    next: usize,
    inside: bool,
    /// Air used from the run's start up to here.
    used: f64,
    bar: bool,
    leap: bool,
    long: bool,
}

impl Place {
    /// How good a place it is to breathe, 0..1.
    fn good(&self) -> f64 {
        if self.inside {
            return if self.bar { 0.3 } else { 0.1 };
        }
        let mut g: f64 = 0.0;
        if self.bar {
            g += 0.6;
        }
        if self.leap {
            g += 0.4;
        }
        if self.long {
            g += 0.4;
        }
        g.min(1.0)
    }
}

/// The runs of a line between silences that refill, as index ranges.
fn runs(line: &[Tone], spb: f64) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    for (i, w) in line.windows(2).enumerate() {
        if let [a, b] = w
            && (b.at - a.end) * spb >= SIP - 1e-3
        {
            out.push((from, i + 1));
            from = i + 1;
        }
    }
    if !line.is_empty() {
        out.push((from, line.len()));
    }
    out
}

/// The places a breath may go in a run, in time, and the air the whole run
/// uses. `cap` decides which notes are held too long to finish.
fn places(run: &[Tone], spb: f64, cap: f64) -> (Vec<Place>, f64) {
    let mut out = Vec::new();
    let mut used = 0.0;
    let mut before: Option<&Tone> = None;
    for (i, t) in run.iter().enumerate() {
        if let Some(a) = before
            && (a.end - a.at) * spb >= 2.0 * SIP
        {
            out.push(Place {
                at: t.at,
                next: i,
                inside: false,
                used,
                bar: (t.at / 4.0).fract().abs() < 1e-9,
                leap: (t.pitch - a.pitch).abs() >= 5.0,
                long: {
                    let (was, next) = (a.end - a.at, t.end - t.at);
                    was >= 2.0 || (was >= 1.0 && was >= 2.0 * next)
                },
            });
        }
        let r = rate(t.vel) * spb;
        if (t.end - t.at) * r > 0.9 * cap {
            // (Taken again on a beat, a breath's length from either end.)
            let mut b = t.at.floor() + 1.0;
            while b < t.end {
                if (b - t.at) * spb >= 2.0 * REFILL && (t.end - b) * spb >= 2.0 * REFILL {
                    out.push(Place {
                        at: b,
                        next: i + 1,
                        inside: true,
                        used: used + (b - t.at) * r,
                        bar: (b / 4.0).fract().abs() < 1e-9,
                        leap: false,
                        long: false,
                    });
                }
                b += 1.0;
            }
        }
        used += (t.end - t.at) * r;
        before = Some(t);
    }
    (out, used)
}

/// Breaths that keep no stretch over `cap` (as near as can be where none
/// would): each costs 1 + 6(1 - good)², so two at good places are taken
/// before one at a bad place. Indices into `places`.
fn choose(places: &[Place], total: f64, cap: f64) -> Vec<usize> {
    if total <= cap {
        return Vec::new();
    }
    // Nodes: the start, each place, the end.
    let used = |k: usize| -> f64 {
        match k {
            0 => 0.0,
            k if k > places.len() => total,
            k => places.get(k - 1).map_or(total, |p| p.used),
        }
    };
    let cost = |k: usize| {
        places
            .get(k.wrapping_sub(1))
            .map_or(0.0, |p| 1.0 + 6.0 * (1.0 - p.good()).powi(2))
    };
    let n = places.len() + 2;
    let mut best: Vec<(f64, usize)> = vec![(0.0, 0); n];
    for k in 1..n {
        let mut b = (f64::INFINITY, 0);
        for j in 0..k {
            let over = (used(k) - used(j) - cap).max(0.0);
            let c = best.get(j).map_or(f64::INFINITY, |x| x.0) + 1000.0 * over + cost(k);
            if c < b.0 {
                b = (c, j);
            }
        }
        if let Some(x) = best.get_mut(k) {
            *x = b;
        }
    }
    let mut out = Vec::new();
    let mut k = best.get(n - 1).map_or(0, |x| x.1);
    while k > 0 {
        out.push(k - 1);
        k = best.get(k).map_or(0, |x| x.1);
    }
    out.reverse();
    out
}

/// The longest air (against `cap`) any stretch of a run uses between the
/// breaths taken.
#[cfg(test)]
fn longest(places: &[Place], total: f64, taken: &[usize]) -> f64 {
    let mut marks: Vec<f64> = vec![0.0];
    marks.extend(taken.iter().filter_map(|k| places.get(*k).map(|p| p.used)));
    marks.push(total);
    (marks.windows(2))
        .map(|w| match w {
            [a, b] => b - a,
            _ => 0.0,
        })
        .fold(0.0, f64::max)
}

fn beats(q: Q) -> f64 {
    4.0 * q.to_f64()
}

/// Beats as a time, to a 3840th of a bar.
fn time(b: f64) -> Q {
    let n = (b / 4.0 * 3840.0).round() as i64;
    Q::sixteenths(n).over(Q::bars(240)).unwrap_or(Q::ZERO)
}

/// A player's notes as lines that each hold one note at a time (a canon is
/// two): indices into `events`.
fn lines_of(events: &[Event], who: &str) -> Vec<Vec<usize>> {
    let mut own: Vec<(usize, f64, f64, f32)> = (events.iter().enumerate())
        .filter_map(|(i, e)| match (&e.what, &e.part) {
            (What::Note { pitch, .. }, Some(p)) if &**p == who => {
                Some((i, beats(e.at), beats(e.at) + beats(e.len), *pitch))
            }
            _ => None,
        })
        .collect();
    own.sort_by(|a, b| a.1.total_cmp(&b.1).then(b.3.total_cmp(&a.3)));
    let mut lines: Vec<(f64, f32, Vec<usize>)> = Vec::new();
    for (i, at, end, pitch) in own {
        let free = (lines.iter_mut())
            .filter(|l| l.0 <= at + 1e-9)
            .min_by(|a, b| (a.1 - pitch).abs().total_cmp(&(b.1 - pitch).abs()));
        match free {
            Some(l) => {
                l.0 = end;
                l.1 = pitch;
                l.2.push(i);
            }
            None => lines.push((end, pitch, vec![i])),
        }
    }
    lines.into_iter().map(|l| l.2).collect()
}

fn tones(events: &[Event], line: &[usize]) -> Vec<Tone> {
    (line.iter())
        .filter_map(|i| events.get(*i))
        .filter_map(|e| match e.what {
            What::Note { pitch, vel, .. } => Some(Tone {
                at: beats(e.at),
                end: beats(e.at) + beats(e.len),
                pitch,
                vel: f64::from(vel),
            }),
            _ => None,
        })
        .collect()
}

/// The notes of `who`, whose lungs hold `air`, with breaths taken where they
/// have to be.
pub fn breathe(events: &mut Vec<Event>, who: &str, air: f64, bpm: u32) -> Result<(), Refused> {
    let spb = 60.0 / f64::from(bpm.max(1));
    let gone = REFILL / spb;
    // (A note's breaths inside it, and where it is cut short at its end.)
    let mut inside: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    let mut shorten: BTreeMap<usize, f64> = BTreeMap::new();
    let mut fresh: Vec<usize> = Vec::new();
    for line in lines_of(events, who) {
        let tl = tones(events, &line);
        for (a, b) in runs(&tl, spb) {
            let (Some(run), Some(ids)) = (tl.get(a..b), line.get(a..b)) else {
                continue;
            };
            let (places, total) = places(run, spb, air);
            for k in choose(&places, total, air) {
                let Some(p) = places.get(k) else { continue };
                let id = p.next.checked_sub(1).and_then(|i| ids.get(i));
                match (id, ids.get(p.next)) {
                    (Some(id), _) if p.inside => inside.entry(*id).or_default().push(p.at),
                    (Some(id), Some(next)) => {
                        let length = run
                            .get(p.next.wrapping_sub(1))
                            .map_or(0.0, |t| t.end - t.at);
                        shorten.insert(*id, p.at - given(length * spb) / spb);
                        fresh.push(*next);
                    }
                    _ => {}
                }
            }
        }
    }
    // Taken again: the note in pieces between its breaths, each fresh.
    for (id, at) in inside {
        let Some(e) = events.get(id).cloned() else {
            continue;
        };
        let end = match shorten.remove(&id) {
            Some(b) => time(b),
            None => e.at.plus(e.len)?,
        };
        let mut starts = vec![e.at];
        starts.extend(at.iter().map(|b| time(*b)));
        for (k, start) in starts.iter().enumerate() {
            let to = at.get(k).map_or(end, |b| time(b - gone));
            if k == 0 {
                if let Some(first) = events.get_mut(id) {
                    first.len = to.minus(e.at)?;
                }
                continue;
            }
            // (What it says of itself goes on from there.)
            let whole = Event {
                len: start.minus(e.at)?.plus(e.len)?,
                ..e.clone()
            };
            let Some(mut again) = whole.within(*start, to)? else {
                continue;
            };
            if let What::Note { joined, .. } = &mut again.what {
                *joined = false;
            }
            events.push(again);
        }
    }
    for (id, to) in shorten {
        if let Some(e) = events.get_mut(id) {
            let end = time(to).max(e.at.plus(Q::ratio::<1, 64>().min(e.len))?);
            e.len = end.minus(e.at)?.min(e.len);
        }
    }
    for id in fresh {
        if let Some(What::Note { joined, .. }) = events.get_mut(id).map(|e| &mut e.what) {
            *joined = false;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(at: f64, len: f64, pitch: f32) -> Tone {
        Tone {
            at,
            end: at + len,
            pitch,
            vel: 0.7,
        }
    }

    /// Whether `taken` breathes a run as a player would: no stretch past
    /// its air, no more breaths than needed, each at the best of the places
    /// that would do as well.
    fn breathes(ps: &[Place], total: f64, cap: f64, taken: &[usize]) -> Result<(), String> {
        if longest(ps, total, taken) > cap + 1e-9 {
            return Err(format!(
                "a stretch of {} on {cap}",
                longest(ps, total, taken)
            ));
        }
        let best = choose(ps, total, cap);
        let cost = |t: &[usize]| {
            (t.iter().filter_map(|k| ps.get(*k)))
                .map(|p| 1.0 + 6.0 * (1.0 - p.good()).powi(2))
                .sum::<f64>()
        };
        if cost(taken) > cost(&best) + 1e-9 {
            return Err(format!(
                "{} breaths costing {:.2} where {} cost {:.2}",
                taken.len(),
                cost(taken),
                best.len(),
                cost(&best)
            ));
        }
        Ok(())
    }

    /// Thirty-two bars of a horn: quarter notes stepping, and every fourth bar a
    /// long note then a leap. Its air lasts about two and a half bars at 60.
    fn horn() -> Vec<Tone> {
        let mut out = Vec::new();
        for bar in 0..32 {
            let b = f64::from(bar) * 4.0;
            if bar % 4 == 3 {
                out.push(tone(b, 4.0, 62.0));
            } else {
                for k in 0..4 {
                    let pitch = if bar % 4 == 0 && k == 0 {
                        69.0
                    } else {
                        60.0 + (k % 3) as f32
                    };
                    out.push(tone(b + f64::from(k), 1.0, pitch));
                }
            }
        }
        out
    }

    #[test]
    fn a_player_breathes_where_it_best_can_as_little_as_it_must() {
        let (spb, cap) = (1.0, 10.0);
        let (ps, total) = places(&horn(), spb, cap);
        let taken = choose(&ps, total, cap);
        breathes(&ps, total, cap, &taken).unwrap();
        assert!(!taken.is_empty() && total > cap);
        let good = |k: &usize| ps[*k].good() >= 0.4;
        assert!(taken.iter().all(good), "at bar lines, leaps and long notes");
    }

    #[test]
    fn a_constant_breath_or_random_breaths_do_not_breathe() {
        let (spb, cap) = (1.0, 10.0);
        let (ps, total) = places(&horn(), spb, cap);
        let need = choose(&ps, total, cap).len();
        // Every so many places, always: too long, or more than needed.
        for every in [1, 2, 3, 5, 8] {
            let taken: Vec<usize> = (0..ps.len()).step_by(every).collect();
            let e = breathes(&ps, total, cap, &taken);
            assert!(e.is_err(), "every {every}th place passed");
            eprintln!("every {every}th: {}", e.unwrap_err());
        }
        let mut x = 11u64;
        let mut failed = 0;
        for _ in 0..200 {
            let mut pool: Vec<usize> = (0..ps.len()).collect();
            let mut taken: Vec<usize> = (0..need)
                .map(|_| {
                    x = x
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    pool.swap_remove(((x >> 33) as usize) % pool.len())
                })
                .collect();
            taken.sort_unstable();
            failed += usize::from(breathes(&ps, total, cap, &taken).is_err());
        }
        assert!(
            failed >= 199,
            "random breaths passed {} times of 200",
            200 - failed
        );
    }

    #[test]
    fn harder_playing_and_smaller_lungs_breathe_sooner() {
        let run: Vec<Tone> = (0..40).map(|k| tone(f64::from(k), 1.0, 60.0)).collect();
        let loud: Vec<Tone> = run.iter().map(|t| Tone { vel: 1.0, ..*t }).collect();
        let count = |r: &[Tone], cap: f64| {
            let (ps, total) = places(r, 1.0, cap);
            choose(&ps, total, cap).len()
        };
        assert!(count(&loud, 9.0) > count(&run, 9.0));
        assert!(count(&run, 6.0) > count(&run, 14.0));
        assert_eq!(count(&run[..8], 10.0), 0);
    }

    #[test]
    fn a_note_held_past_one_breath_is_taken_again() {
        let run = [tone(0.0, 32.0, 50.0)];
        let (ps, total) = places(&run, 1.0, 7.0);
        let taken = choose(&ps, total, 7.0);
        assert!(longest(&ps, total, &taken) <= 7.0);
        assert!(ps.iter().all(|p| p.inside));
    }

    #[test]
    fn nobody_plays_past_their_air_in_any_song() {
        use super::super::{GENRES, books, told};
        let mut breaths = 0;
        for genre in GENRES {
            for n in 0..40 {
                let page = books::write(genre, n).unwrap();
                let (song, _) = told("page", &page, books::shelf, false).unwrap();
                let spb = 60.0 / f64::from(song.bpm);
                for p in &song.players {
                    let Some(air) = p.air() else { continue };
                    let lines = lines_of(&song.music.events, &p.name);
                    // (Who of a section holds which note of a chord is a
                    // guess once they breathe apart: two may look like one.)
                    let most = if lines.len() > 1 { 1.5 } else { 1.25 };
                    for line in lines {
                        let tl = tones(&song.music.events, &line);
                        for (a, b) in runs(&tl, spb) {
                            let used: f64 = (tl[a..b].iter())
                                .map(|t| (t.end - t.at) * spb * rate(t.vel))
                                .sum();
                            assert!(used <= most * air, "{genre} {n} {}: {used:.1} s", p.name);
                            breaths += 1;
                        }
                    }
                }
            }
        }
        assert!(breaths > 500, "{breaths}");
    }
}
