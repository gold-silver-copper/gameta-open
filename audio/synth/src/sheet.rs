//! A sheet: plain notes for players named by their catalogue row, and how each sits in
//! the mix. [`Sheet::song`] writes it into a [`Song`] on the engine's desk. It is for
//! who has notes and wants them played as they stand (a demo's score, a film's), with
//! no page and no composer.

use crate::fx::desk::{Desk, Space, Track, Via};
use crate::fx::{Both, Compressor, Ducker, Echo, HighPass, Room, Tape, Utility};
use crate::instruments::node::catalogue::named;
use crate::mixer::{Config, Host, Refusal, Render};
use crate::song::{Beat, Curve, EngineFrame, Pair, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use dsp::pan::equal_power;
use std::sync::Arc;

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

/// A player who is in no catalogue: a film's own.
pub trait Plays: std::fmt::Debug + Send + Sync {
    /// Adds it with `notes` to play, and gives back what it sounds on.
    fn play(&self, s: &mut SongBuilder, notes: &[Note]) -> Result<Vec<Pair>, String>;
}

/// Who sits in a seat.
#[derive(Clone, Debug)]
pub enum Who {
    /// A row of the catalogue ([`crate::instruments::node::catalogue`]), at its own level.
    Row(&'static str),
    Own(Arc<dyn Plays>),
}

/// One player: who it is, its seat and its notes.
#[derive(Clone, Debug)]
pub struct Player {
    /// Who it is on this sheet, each once: kept playing where a changed sheet
    /// still has it ([`crate::mixer::Host::continue_at`]).
    pub id: u64,
    /// What its score calls it.
    pub name: &'static str,
    pub who: Who,
    /// Its level over its own (dB).
    pub level: f32,
    /// -1 left .. 1 right, as loud wherever it sits.
    pub pan: f32,
    /// Its sends after the fader (dB; none: no send).
    pub room: Option<f32>,
    pub echo: Option<f32>,
    /// Its lows are cut under this (Hz).
    pub cut: Option<f32>,
    /// It is pressed down by another.
    pub duck: Option<Duck>,
    /// Which of the sheet's groups it is mixed in (none: straight into the mix).
    pub group: Option<usize>,
    /// Which of the stems it is heard on by itself, at its fader ([`STEMS`]).
    pub stem: Option<u16>,
    /// How its level is ridden (ticks, dB on top), straight from point to point
    /// ([`ridden`]). None: it stays.
    pub ride: Vec<(u32, f32)>,
    pub notes: Vec<Note>,
}

/// The channel the first stem goes out on: the mix is on the two before it.
pub const STEMS: u16 = 2;

/// Pressed down by `depth` (0..1, times how hard it is struck) where player `by` strikes
/// at `over` or harder, and let go in `release` seconds (a time constant). `by` is
/// pressed by nobody itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duck {
    pub by: u64,
    pub depth: f32,
    pub release: f32,
    pub over: f32,
}

/// A group's compressor: decibels, a ratio, seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glue {
    pub threshold: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    pub makeup: f32,
}

/// Players at one tempo in one room.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// Beats a minute.
    pub bpm: f32,
    /// How loud the mix goes into the master (dB).
    pub level: f32,
    /// How worn the tape it is on (0 none, 1 worn out).
    pub tape: f32,
    /// The groups players are mixed in, each held together by its glue.
    pub groups: Vec<Glue>,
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

/// A group on `desk`, held together by `g`: what goes into it.
fn glued(s: &mut SongBuilder, desk: &Desk, g: Glue) -> Pair {
    let c = s.add(Compressor::new());
    s.bind(c, Compressor::THRESHOLD, Curve::constant(g.threshold));
    s.bind(c, Compressor::RATIO, Curve::constant(g.ratio));
    s.bind(c, Compressor::ATTACK, Curve::constant(g.attack));
    s.bind(c, Compressor::RELEASE, Curve::constant(g.release));
    s.bind(c, Compressor::KNEE, Curve::constant(4.0));
    s.bind(c, Compressor::MAKEUP, Curve::constant(g.makeup));
    s.wire(c.pair(), desk.bus().pair());
    c.pair()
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
    let slope =
        |from: (u32, f32), to: (u32, f32), by: f32| (to.1 + by - from.1) / (to.0 - from.0) as f32;
    let (mut from, mut last) = (look(0), look(0));
    // (The slopes from `from` that have passed near every look since.)
    let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
    for t in (LOOK..=end).step_by(LOOK as usize) {
        let now = look(t);
        if !(low..=high).contains(&slope(from, now, 0.0)) {
            points.push(last);
            (from, low, high) = (last, f32::NEG_INFINITY, f32::INFINITY);
        }
        low = low.max(slope(from, now, -NEAR));
        high = high.min(slope(from, now, NEAR));
        last = now;
    }
    points.push(last);
    points.dedup();
    if points.iter().all(|p| p.1.abs() < NEAR) {
        points.clear();
    }
    points
}

/// How long (ticks) a swell takes to come to the next note's level, before it sounds.
const SWELL: u32 = TICKS / 16;

/// The ride that has each of `notes` at its loudness to the power of `by`, the loudest
/// of those that begin together.
fn swelled(notes: &[Note], by: f32) -> Vec<(u32, f32)> {
    let mut levels = std::collections::BTreeMap::new();
    for n in notes {
        let to = db(n.loud.powf(by));
        let level = levels.entry(n.at).or_insert(to);
        *level = to.max(*level);
    }
    let mut ride: Vec<(u32, f32)> = Vec::new();
    for (at, to) in levels {
        if let Some(&(before, from)) = ride.last() {
            let leaves = at.saturating_sub(SWELL);
            if leaves > before {
                ride.push((leaves, from));
            }
        }
        ride.push((at, to));
    }
    ride
}

/// What `ride` says from tick `from` to `to`, a point at each end.
pub fn cut(ride: &[(u32, f32)], from: u32, to: u32) -> Vec<(u32, f32)> {
    let (Some(first), Some(last)) = (ride.first(), ride.last()) else {
        return Vec::new();
    };
    let at = |t: u32| {
        let i = ride.partition_point(|p| p.0 <= t);
        let before = i.checked_sub(1).and_then(|i| ride.get(i)).unwrap_or(first);
        let after = ride.get(i).unwrap_or(last);
        let way =
            (t.saturating_sub(before.0)) as f32 / after.0.saturating_sub(before.0).max(1) as f32;
        (t, before.1 + (after.1 - before.1) * way.min(1.0))
    };
    let inside = ride.iter().filter(|p| p.0 > from && p.0 < to).copied();
    [at(from)]
        .into_iter()
        .chain(inside)
        .chain([at(to)])
        .collect()
}

impl Sheet {
    /// `ids` ridden by `gain`, a factor at each beat up to beat `end`.
    pub fn ride(&mut self, ids: &[u64], end: f64, gain: impl Fn(f64) -> f32) {
        if ids.is_empty() {
            return;
        }
        let ride = ridden((end * f64::from(TICKS)) as u32, gain);
        for p in self.players.iter_mut().filter(|p| ids.contains(&p.id)) {
            p.ride.clone_from(&ride);
        }
    }

    /// Player `id` ridden note by note, each as loud as it is written to the power of
    /// `by`: the swell pedal of an organ, for who sounds alike however it is struck.
    pub fn swell(&mut self, id: u64, by: f32) {
        for p in self.players.iter_mut().filter(|p| p.id == id) {
            p.ride = swelled(&p.notes, by);
        }
    }

    /// The same with player `id` alone.
    pub fn only(&self, id: u64) -> Sheet {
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

    /// What stands in `p`'s strip before its fader: its cut, then who presses it.
    fn inserted(
        &self,
        s: &mut SongBuilder,
        p: &Player,
        sounding: &[(u64, Pair)],
    ) -> Result<Option<Via>, String> {
        let cut = p.cut.map(|hz| {
            let cut = s.add(HighPass::new());
            s.bind(cut, HighPass::CUTOFF, Curve::constant(hz));
            cut.pair()
        });
        let duck = match p.duck {
            Some(d) => {
                let by = sounding.iter().find(|x| x.0 == d.by);
                let (_, by) =
                    by.ok_or_else(|| format!("{}: nobody {} to press it", p.name, d.by))?;
                let duck = s.add(Ducker::new());
                s.bind(duck, Ducker::DEPTH, Curve::constant(d.depth));
                s.bind(duck, Ducker::RELEASE, Curve::constant(d.release));
                s.onsets_over(*by, duck, d.over);
                Some(duck.pair())
            }
            None => None,
        };
        Ok(match (cut, duck) {
            (Some(cut), Some(duck)) => {
                s.wire(cut, duck);
                Some((cut, duck))
            }
            (one, other) => one.or(other).map(|x| (x, x)),
        })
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
        let mut desk = Desk::new(&mut s, self.space());
        s.bind(desk.bus(), Utility::GAIN, Curve::constant(self.level));
        if self.tape > 0.0 {
            let tape = s.add(Both::<Tape>::new());
            s.bind(tape, Both::port(Tape::AMOUNT), Curve::constant(self.tape));
            desk.insert(&mut s, tape);
        }
        s.bind(desk.room(), Room::BASS, Curve::constant(1.0));
        s.bind(desk.room(), Room::EARLY, Curve::constant(0.35));
        s.bind(desk.room(), Room::LOW_CUT, Curve::constant(180.0));
        s.bind(desk.echo(), Echo::PING, Curve::constant(0.8));
        let groups: Vec<_> = self
            .groups
            .iter()
            .map(|g| glued(&mut s, &desk, *g))
            .collect();
        // (Who presses others comes before them.)
        let (first, then): (Vec<_>, Vec<_>) = self.players.iter().partition(|p| p.duck.is_none());
        let mut sounding: Vec<(u64, Pair)> = Vec::new();
        for p in first.into_iter().chain(then) {
            s.scope(u32::try_from(p.id + 2).unwrap_or(0));
            let (own, sounds) = match &p.who {
                Who::Row(name) => {
                    let row = named(name).ok_or_else(|| format!("no player \"{name}\""))?;
                    let own = row
                        .level()
                        .ok_or_else(|| format!("\"{name}\" has no authored level"))?;
                    (own, row.play(&mut s, &p.notes)?)
                }
                Who::Own(own) => (0.0, own.play(&mut s, &p.notes)?),
            };
            let (level, pan) = seat(own + p.level, p.pan);
            let track = Track {
                level,
                pan,
                room: p.room,
                echo: p.echo,
                ..Track::PLAIN
            };
            sounding.extend(sounds.first().map(|pair| (p.id, *pair)));
            for pair in sounds {
                let via = self.inserted(&mut s, p, &sounding)?;
                let strip = desk.strip(&mut s, pair, track, via);
                let fader = strip.fader();
                if let Some(group) = p.group {
                    let group = *groups
                        .get(group)
                        .ok_or_else(|| format!("no group {group}"))?;
                    s.unwire(fader.pair(), desk.bus().pair());
                    s.wire(fader.pair(), group);
                }
                if let Some(stem) = p.stem {
                    s.output(fader, 0, STEMS + stem);
                    s.output(fader, 1, STEMS + stem);
                }
                if !p.ride.is_empty() {
                    let ride = p.ride.iter().map(|(t, by)| (beat(*t), level + by));
                    s.unbind(fader, Utility::GAIN);
                    s.bind(fader, Utility::GAIN, Curve::new(ride));
                }
            }
        }
        s.build().map_err(|e| format!("{e:?}"))
    }
}

/// How much of a player goes into the room and into the echo (0..1), as its sends (dB):
/// what comes back of them is reckoned on the player's side.
pub mod send {
    fn at(much: f32, back: f32) -> Option<f32> {
        (much > 0.0).then(|| super::db(much * back))
    }

    pub fn room(much: f32) -> Option<f32> {
        at(much, 0.55)
    }

    pub fn echo(much: f32) -> Option<f32> {
        at(much, 0.175)
    }
}

/// One player's seat: `(id, name, row, pan, room, level)`, its row in the catalogue, its
/// room send and its level (over the row's own) as factors.
pub type Seat = (u64, &'static str, &'static str, f32, f32, f32);

/// The mix a sheet goes into: how worn the tape it is on (0..1), how much of everyone
/// goes into the echo (0..1), and how loud it goes into the master (a factor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bus {
    pub tape: f32,
    pub echo: f32,
    pub level: f32,
}

/// The sheet of `seats`, each with the notes `notes_for` gives it.
pub fn build_sheet(
    bpm: f32,
    bus: Bus,
    seats: &[Seat],
    mut notes_for: impl FnMut(u64) -> Vec<Note>,
) -> Sheet {
    let players = seats
        .iter()
        .map(|&(id, name, row, pan, room, level)| Player {
            id,
            name,
            who: Who::Row(row),
            level: db(level),
            pan,
            room: send::room(room),
            echo: send::echo(bus.echo),
            cut: None,
            duck: None,
            group: None,
            stem: None,
            ride: Vec::new(),
            notes: notes_for(id),
        })
        .collect();
    Sheet {
        bpm,
        level: db(bus.level),
        tape: bus.tape,
        groups: Vec::new(),
        players,
    }
}

/// An engine of its own for `song`, standing at song frame `from`.
pub fn start(song: &Song, from: u64) -> Result<(Host, Render), String> {
    let cfg = Config {
        rate: song.rate(),
        channels: song.channels().max(2),
        ..Config::default()
    };
    let said = |e: Refusal| format!("the engine: {e:?}");
    let (mut host, engine) = Host::new(&cfg).map_err(said)?;
    host.seek_at(song, EngineFrame(0), SongFrame(from))
        .map_err(said)?;
    Ok((host, Render::new(engine)))
}

/// An engine by itself on an output: a song from its start to its end.
impl crate::play::Render for Render {
    fn render(&mut self, out: &mut [f32]) {
        self.pull(out, 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A swell is at each note's own level when it begins and stays there until just
    /// before the next; of two that begin together the louder counts.
    #[test]
    fn a_swell_has_every_note_as_loud_as_written() {
        let note = |at: u32, loud: f32| Note {
            at,
            len: TICKS,
            sound: Sound::Pitch(38.0),
            loud,
        };
        let notes = [
            note(2 * TICKS, 0.25),
            note(0, 0.5),
            note(2 * TICKS, 0.1),
            note(2 * TICKS + 10, 1.0),
        ];
        let ride = swelled(&notes, 2.0);
        for (t, loud) in [
            (0, 0.5f32),
            (2 * TICKS - SWELL, 0.5),
            (2 * TICKS, 0.25),
            (2 * TICKS + 10, 1.0),
            (9 * TICKS, 1.0),
        ] {
            let is = cut(&ride, t, t + 1)[0].1;
            assert!((is - db(loud * loud)).abs() < 0.01, "tick {t}: {is}");
        }
        assert!(ride.windows(2).all(|w| w[0].0 < w[1].0), "{ride:?}");
        assert!(swelled(&[], 2.0).is_empty());
    }

    /// A kick's duck in every beat, drawn with few points, is the duck it was drawn from.
    #[test]
    fn a_ride_is_what_it_was_drawn_from() {
        let duck = |b: f64| 1.0 - 0.6 * (-b.fract() * 9.0).exp() as f32;
        let ride = ridden(16 * TICKS, duck);
        for t in (0..16 * TICKS).step_by(LOOK as usize) {
            let (is, was) = (
                cut(&ride, t, t + 1)[0].1,
                db(duck(f64::from(t) / f64::from(TICKS))),
            );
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

    /// One player with one note, two bars long.
    fn one(row: &'static str, sound: Sound) -> Sheet {
        Sheet {
            bpm: 120.0,
            level: 0.0,
            tape: 0.3,
            groups: Vec::new(),
            players: vec![Player {
                id: 1,
                name: "one",
                who: Who::Row(row),
                level: 0.0,
                pan: 0.0,
                room: None,
                echo: None,
                cut: None,
                duck: None,
                group: None,
                stem: None,
                ride: Vec::new(),
                notes: vec![Note {
                    at: 0,
                    len: 8 * TICKS,
                    sound,
                    loud: 0.8,
                }],
            }],
        }
    }

    /// A player who isn't in the catalogue, and a stroke a player hasn't, are said.
    #[test]
    fn who_is_not_there_is_refused() {
        assert!(one("horn", Sound::Pitch(50.0)).song(44_100).is_ok());
        assert!(one("tapan", Sound::Stroke("boom")).song(44_100).is_ok());
        assert!(one("kazoo", Sound::Pitch(50.0)).song(44_100).is_err());
        assert!(one("tapan", Sound::Stroke("tickle")).song(44_100).is_err());
    }

    /// Sent into the middle of a note, a horn sounds on, and a bell is not struck again.
    #[test]
    fn a_jump_strikes_nothing_again() {
        let after_a_jump = |row| {
            let song = one(row, Sound::Pitch(60.0)).song(44_100).unwrap();
            let (_host, mut render) = start(&song, 44_100).unwrap();
            let mut out = vec![0.0; 2 * 44_100];
            render.pull(&mut out, 2);
            crate::test_support::rms(&out)
        };
        assert!(after_a_jump("horn") > 0.01);
        assert!(after_a_jump("bell") < 1e-4);
    }

    /// A note written into a sheet that plays leaves what rings as it was.
    #[test]
    fn a_changed_sheet_rings_on() {
        let play = |change: bool| {
            let mut sheet = one("bell", Sound::Pitch(60.0));
            let song = sheet.song(44_100).unwrap();
            let (mut host, mut render) = start(&song, 0).unwrap();
            let mut out = vec![0.0; 2 * 22_016];
            render.pull(&mut out, 2);
            if change {
                let player = &mut sheet.players[0];
                let first = player.notes[0];
                let later = |k: u32| Note {
                    at: (4 + k) * TICKS,
                    ..first
                };
                player.notes.extend((0..3).map(later));
                let song = sheet.song(44_100).unwrap();
                host.continue_at(&song, render.engine().now()).unwrap();
            }
            render.pull(&mut out, 2);
            out
        };
        let (still, changed) = (play(false), play(true));
        assert!(crate::test_support::rms(&still) > 1e-3);
        assert_eq!(still, changed);
    }

    /// Two horns: the second pressed by the first's loud notes, on stems of their own.
    #[test]
    fn a_loud_note_presses_another_and_a_soft_one_does_not() {
        let second_after = |loud: f32| {
            let mut sheet = one("horn", Sound::Pitch(50.0));
            sheet.groups.push(Glue {
                threshold: -12.0,
                ratio: 3.0,
                attack: 0.005,
                release: 0.12,
                makeup: 0.0,
            });
            let mut other = sheet.players[0].clone();
            other.id = 2;
            other.duck = Some(Duck {
                by: 1,
                depth: 1.0,
                release: 0.5,
                over: 0.5,
            });
            other.cut = Some(100.0);
            other.group = Some(0);
            other.stem = Some(0);
            sheet.players[0].notes[0].at = 2 * TICKS;
            sheet.players[0].notes[0].loud = loud;
            sheet.players.push(other);
            let song = sheet.song(44_100).unwrap();
            assert_eq!(song.channels(), 3);
            let (_host, mut render) = start(&song, 0).unwrap();
            let mut out = vec![0.0; 3 * 44_100];
            render.pull(&mut out, 3);
            // (The first strikes at one second: a tenth after it.)
            render.pull(&mut out[..3 * 4_410], 3);
            let stem: Vec<f32> = out[..3 * 4_410]
                .iter()
                .skip(2)
                .step_by(3)
                .copied()
                .collect();
            crate::test_support::rms(&stem)
        };
        let (soft, loud) = (second_after(0.4), second_after(0.9));
        assert!(soft > 0.01, "{soft}");
        assert!(loud < 0.5 * soft, "{loud} under {soft}");
    }
}
