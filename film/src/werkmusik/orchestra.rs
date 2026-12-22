//! The orchestra's parts (gameta's instruments, compiled into the song graph):
//! the war and the return.

use synth::score::{Instrument, Note, Section, Song, Sound, TICKS, Track};

pub const STRINGS: usize = 0;
pub const LOW: usize = 1;
pub const HORN: usize = 2;
pub const BRASS: usize = 3;
pub const CHOIR: usize = 4;
pub const TIMP: usize = 5;
const KIT: usize = 6;

/// (name, instrument, pan, room).
const TRACKS: [(&str, &str, f32, f32); 7] = [
    ("strings", "strings", 0.0, 0.6),
    ("low", "strings", 0.0, 0.4),
    ("horn", "horn", -0.3, 0.5),
    ("brass", "brass", 0.3, 0.4),
    ("choir", "choir", 0.0, 0.7),
    ("timpani", "timpani", -0.2, 0.5),
    ("kit", "storm kit", 0.1, 0.4),
];

#[derive(Default)]
pub struct Parts {
    notes: [Vec<Note>; 7],
}

fn ticks(beats: f64) -> u32 {
    (beats.max(0.0) * f64::from(TICKS)) as u32
}

impl Parts {
    pub fn is_empty(&self) -> bool {
        self.notes.iter().all(Vec::is_empty)
    }

    pub fn note(&mut self, part: usize, beat: f64, len: f32, pitch: f32, loud: f32) {
        if let Some(p) = self.notes.get_mut(part) {
            p.push(Note {
                at: ticks(beat),
                len: ticks(f64::from(len)).max(1),
                sound: Sound::Pitch(pitch),
                loud: loud.clamp(0.0, 1.0),
            });
        }
    }

    pub fn drum(&mut self, beat: f64, word: &str, loud: f32) {
        if let (Some(sound), Some(p)) = (synth::score::drum(word), self.notes.get_mut(KIT)) {
            p.push(Note {
                at: ticks(beat),
                len: TICKS / 2,
                sound,
                loud: loud.clamp(0.0, 1.0),
            });
        }
    }

    pub fn song(self, bpm: f32, bars: u32) -> Result<Song, String> {
        let mut song = Song {
            bpm,
            key: 2,
            root: 38,
            form: vec![Section {
                name: "werk".into(),
                bars,
                energy: 1.0,
                parts: 0xff,
                prog: 0,
                rest: vec![],
            }],
            chords: vec![0; bars as usize],
            chord_bars: 1,
            ..Song::default()
        };
        for (id, ((name, inst, pan, room), notes)) in
            TRACKS.into_iter().zip(self.notes).enumerate()
        {
            let instrument =
                Instrument::named(inst).ok_or_else(|| format!("no instrument {inst}"))?;
            let mut track = Track::new(id as u64 + 1, name, instrument);
            track.pan = pan;
            track.room = room;
            track.set_notes(notes);
            song.tracks.push(track);
        }
        Ok(song)
    }
}
