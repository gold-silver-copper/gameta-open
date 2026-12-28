//! A sheet: plain notes for players named by their catalogue row, and how each sits in
//! the mix. [`Sheet::song`] writes it into a [`Song`] on the engine's desk. It is for
//! who has notes and wants them played as they stand (a demo's score, a film's), with
//! no page and no composer.

use crate::fx::desk::{Desk, Space, Track};
use crate::fx::{Echo, Room, Utility};
use crate::instruments::node::catalogue::{Plain, named};
use crate::song::{Beat, Curve, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use dsp::pan::equal_power;

/// One player: a row of the catalogue, its seat and its notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// Its row's name ([`crate::instruments::node::catalogue`]).
    pub row: &'static str,
    /// Its level over the row's own (dB).
    pub level: f32,
    /// -1 left .. 1 right, as loud wherever it sits.
    pub pan: f32,
    /// Its sends after the fader (dB; none: no send).
    pub room: Option<f32>,
    pub echo: Option<f32>,
    pub notes: Vec<Plain>,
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

/// The fader (dB) and the balance that place a sound at `pan` as [`equal_power`] does.
fn seat(level: f32, pan: f32) -> (f32, f32) {
    let (l, r) = equal_power(pan);
    let (near, far) = (l.max(r), l.min(r));
    (
        level + 20.0 * near.log10(),
        (1.0 - far / near).copysign(pan),
    )
}

impl Sheet {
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
        let desk = Desk::new(&mut s, self.space());
        s.bind(desk.bus(), Utility::GAIN, Curve::constant(self.level));
        s.bind(desk.room(), Room::BASS, Curve::constant(1.0));
        s.bind(desk.room(), Room::EARLY, Curve::constant(0.35));
        s.bind(desk.room(), Room::LOW_CUT, Curve::constant(180.0));
        s.bind(desk.echo(), Echo::PING, Curve::constant(0.8));
        for p in &self.players {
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
                desk.track(&mut s, pair, track);
            }
        }
        s.build().map_err(|e| format!("{e:?}"))
    }
}
