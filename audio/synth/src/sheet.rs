//! A sheet: plain notes for players named by their catalogue row, and how each sits in
//! the mix. [`Sheet::song`] writes it into a [`Song`] on the engine's desk. It is for
//! who has notes and wants them played as they stand (a demo's score, a film's), with
//! no page and no composer.

use crate::fx::desk::{Desk, Space, Track};
use crate::fx::{Echo, Room, Utility};
use crate::instruments::node::catalogue::named;
use crate::song::{Beat, Curve, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use dsp::pan::equal_power;

/// Ticks a beat: a note's place and length are counted in these.
pub const TICKS: u32 = 960;

/// What a note asks of a player: a pitch (MIDI; fractions bend), or one of its strokes
/// by its word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Pitch(f32),
    Stroke(&'static str),
}

/// A note any row can be asked for, whatever its kind of hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Ticks from the start, and how many it lasts.
    pub at: u32,
    pub len: u32,
    pub sound: Sound,
    /// How hard it is played (0..1).
    pub loud: f32,
}

/// `ticks` as beats.
pub fn beat(ticks: u32) -> Beat {
    Beat::parts::<TICKS>(i64::from(ticks))
}

/// One player: a row of the catalogue, its seat and its notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// Who it is on this sheet, each once (1..): kept playing where a changed sheet
    /// still has it ([`crate::mixer::Host::continue_at`]).
    pub id: u32,
    /// Its row's name ([`crate::instruments::node::catalogue`]).
    pub row: &'static str,
    /// Its level over the row's own (dB).
    pub level: f32,
    /// -1 left .. 1 right, as loud wherever it sits.
    pub pan: f32,
    /// Its sends after the fader (dB; none: no send).
    pub room: Option<f32>,
    pub echo: Option<f32>,
    /// How its level is ridden (ticks, dB on top), straight from point to point
    /// ([`ridden`]). None: it stays.
    pub ride: Vec<(u32, f32)>,
    pub notes: Vec<Note>,
}

/// Players at one tempo in one room.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// Beats a minute.
    pub bpm: f32,
    /// How loud the mix goes into the master (dB).
    pub level: f32,
    pub players: Vec<Player>,
}

/// A factor as decibels, silence at the bottom of a fader.
pub fn db(gain: f32) -> f32 {
    20.0 * gain.max(1.6e-5).log10()
}

/// The fader (dB) and the balance that place a sound at `pan` as [`equal_power`] does.
fn seat(level: f32, pan: f32) -> (f32, f32) {
    let (l, r) = equal_power(pan);
    let (near, far) = (l.max(r), l.min(r));
    (level + db(near), (1.0 - far / near).copysign(pan))
}

/// Ticks between two looks at what a level is ridden by: 2.6 ms at 120 a minute.
const LOOK: u32 = 5;
/// How far (dB) a ride may be from what it was drawn from.
const NEAR: f32 = 0.05;

/// The ride `gain` is, a factor at each beat up to tick `end`: as few points as keep
/// within [`NEAR`] of every look at it. None where it never leaves 1.
pub fn ridden(end: u32, gain: impl Fn(f64) -> f32) -> Vec<(u32, f32)> {
    let look = |t: u32| (t, db(gain(f64::from(t) / f64::from(TICKS))));
    let mut points = vec![look(0)];
    let (mut from, mut last) = (look(0), look(0));
    // (The slopes from `from` that have passed near every look since.)
    let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
    for t in (LOOK..=end).step_by(LOOK as usize) {
        let now = look(t);
        let slope = |p: (u32, f32), by: f32| (p.1 + by - from.1) / (p.0 - from.0) as f32;
        let straight = slope(now, 0.0);
        if (low..=high).contains(&straight) {
            low = low.max(slope(now, -NEAR));
            high = high.min(slope(now, NEAR));
        } else {
            points.push(last);
            from = last;
            low = slope(now, -NEAR);
            high = slope(now, NEAR);
        }
        last = now;
    }
    points.push(last);
    points.dedup();
    if points.iter().all(|p| p.1.abs() < NEAR) {
        points.clear();
    }
    points
}

impl Sheet {
    /// The same with player `id` alone.
    pub fn only(&self, id: u32) -> Sheet {
        let mut one = self.clone();
        one.players.retain(|p| p.id == id);
        one
    }

    /// The room it is played in, its echo a dotted eighth.
    fn space(&self) -> Space {
        Space {
            decay: 2.4,
            damp: 0.42,
            predelay: 0.015,
            echo: (0.75 * 60.0 / self.bpm).min(1.8),
            feedback: 0.36,
            echo_low: 260.0,
            ..Space::PLAIN
        }
    }

    /// The song it is, at `rate` frames a second.
    pub fn song(&self, rate: u32) -> Result<Song, String> {
        let tempo = Tempo::hold((self.bpm * 1000.0).round() as u32);
        let map = tempo
            .and_then(|t| TempoMap::anchored(rate, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, t)]))
            .map_err(|e| format!("{} bpm: {e:?}", self.bpm))?;
        let mut s = SongBuilder::new(map);
        // (Named by scope, the desk first: a changed sheet's song has the same nodes.)
        s.scope(1);
        let desk = Desk::new(&mut s, self.space());
        s.bind(desk.bus(), Utility::GAIN, Curve::constant(self.level));
        s.bind(desk.room(), Room::BASS, Curve::constant(1.0));
        s.bind(desk.room(), Room::EARLY, Curve::constant(0.35));
        s.bind(desk.room(), Room::LOW_CUT, Curve::constant(180.0));
        s.bind(desk.echo(), Echo::PING, Curve::constant(0.8));
        for p in &self.players {
            s.scope(p.id.saturating_add(1));
            let row = named(p.row).ok_or_else(|| format!("no player \"{}\"", p.row))?;
            let own = row
                .level()
                .ok_or_else(|| format!("\"{}\" has no authored level", p.row))?;
            let (level, pan) = seat(own + p.level, p.pan);
            let track = Track {
                level,
                pan,
                room: p.room,
                echo: p.echo,
                ..Track::PLAIN
            };
            for pair in row.play(&mut s, &p.notes)? {
                let strip = desk.track(&mut s, pair, track);
                if !p.ride.is_empty() {
                    let ride = p.ride.iter().map(|(t, by)| (beat(*t), level + by));
                    s.unbind(strip.fader(), Utility::GAIN);
                    s.bind(strip.fader(), Utility::GAIN, Curve::new(ride));
                }
            }
        }
        s.build().map_err(|e| format!("{e:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `ride` says at tick `t`.
    fn at(ride: &[(u32, f32)], t: u32) -> f32 {
        let i = ride.partition_point(|p| p.0 <= t);
        match (ride[i - 1], ride.get(i)) {
            ((a, x), Some(&(b, y))) => x + (y - x) * (t - a) as f32 / (b - a) as f32,
            ((_, x), None) => x,
        }
    }

    /// A kick's duck in every beat, drawn with few points, is the duck it was drawn from.
    #[test]
    fn a_ride_is_what_it_was_drawn_from() {
        let duck = |b: f64| 1.0 - 0.6 * (-b.fract() * 9.0).exp() as f32;
        let ride = ridden(16 * TICKS, duck);
        for t in (0..16 * TICKS).step_by(LOOK as usize) {
            let (is, was) = (at(&ride, t), db(duck(f64::from(t) / f64::from(TICKS))));
            assert!((is - was).abs() < 2.0 * NEAR, "tick {t}: {is} for {was}");
        }
        assert!(ride.len() < 16 * 24, "{} points for 16 beats", ride.len());
        assert!(ridden(16 * TICKS, |_| 1.0).is_empty());
    }

    /// A seat is as loud and as far to a side as equal power has it.
    #[test]
    fn a_seat_is_at_equal_power() {
        for pan in [-1.0, -0.4, 0.0, 0.25, 0.9] {
            let (level, b) = seat(0.0, pan);
            let g = 10f32.powf(level / 20.0);
            let (l, r) = equal_power(pan);
            assert!((g * (1.0 - b).min(1.0) - l).abs() < 1e-3, "{pan}");
            assert!((g * (1.0 + b).min(1.0) - r).abs() < 1e-3, "{pan}");
        }
    }

    /// A player who isn't in the catalogue, and a stroke a player hasn't, are said.
    #[test]
    fn who_is_not_there_is_refused() {
        let sheet = |row, sound| Sheet {
            bpm: 120.0,
            level: 0.0,
            players: vec![Player {
                id: 1,
                row,
                level: 0.0,
                pan: 0.0,
                room: None,
                echo: None,
                ride: Vec::new(),
                notes: vec![Note {
                    at: 0,
                    len: TICKS,
                    sound,
                    loud: 0.8,
                }],
            }],
        };
        assert!(sheet("horn", Sound::Pitch(50.0)).song(44_100).is_ok());
        assert!(sheet("tapan", Sound::Stroke("boom")).song(44_100).is_ok());
        assert!(sheet("kazoo", Sound::Pitch(50.0)).song(44_100).is_err());
        assert!(
            sheet("tapan", Sound::Stroke("tickle"))
                .song(44_100)
                .is_err()
        );
    }
}
