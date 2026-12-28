//! The orchestra's parts (gameta's instruments, on a sheet):
//! the war and the return.

use synth::sheet::{Note, Seat, Sheet, Sound, TICKS, build_sheet};

pub const STRINGS: usize = 0;
pub const LOW: usize = 1;
pub const HORN: usize = 2;
pub const BRASS: usize = 3;
pub const CHOIR: usize = 4;
pub const TIMP: usize = 5;
const KIT: usize = 6;

/// (id, name, row, pan, room, level).
const SEATS: [Seat; 7] = [
    (1, "strings", "strings", 0.0, 0.6, 0.8),
    (2, "low", "strings", 0.0, 0.4, 0.8),
    (3, "horn", "horn", -0.3, 0.5, 0.8),
    (4, "brass", "trumpet", 0.3, 0.4, 0.8),
    (5, "choir", "choir", 0.0, 0.7, 0.8),
    (6, "timpani", "timpani", -0.2, 0.5, 0.8),
    (7, "kit", "kit", 0.1, 0.4, 1.13),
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

    pub fn drum(&mut self, beat: f64, word: &'static str, loud: f32) {
        if let Some(p) = self.notes.get_mut(KIT) {
            p.push(Note {
                at: ticks(beat),
                len: TICKS / 2,
                sound: Sound::Stroke(word),
                loud: loud.clamp(0.0, 1.0),
            });
        }
    }

    pub fn sheet(self, bpm: f32) -> Sheet {
        let mut notes = self.notes.into_iter();
        let bus = crate::score::PLAIN;
        build_sheet(bpm, bus, &SEATS, |_| notes.next().unwrap_or_default())
    }
}
