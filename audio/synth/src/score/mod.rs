//! Declarative composed scores played on gameta's latest `audio/instruments`,
//! `audio/song`, `audio/dsp` and `audio/play` crates.
//!
//! Scores describe notes at tick offsets across named tracks with strips,
//! sends, inserts, bus groups and kick-triggered ducking. Every built-in
//! instrument runs as a real [`crate::song::Node`] instantiated from
//! `crate::instruments::node`, and custom voices implement [`Voice`].

pub mod inst;
pub mod seq;

pub use inst::{Instrument, Sound, Voice, drum};
pub use seq::{Duck, Glue, Group, Inserts, Seq, Sounding, Track as SeqTrack, export};

use std::sync::{Arc, Mutex};

/// Ticks per beat: a note's place and length are counted in these.
pub const TICKS: u32 = 960;
/// Beats in a bar.
pub const BAR: u32 = 4;
/// Upper bounds for form sizing.
pub const MAX_SECTION_BARS: u32 = 64;
pub const MAX_SECTIONS: usize = 24;
/// Highest MIDI key used by scores.
pub const MAX_KEY: i32 = 108;

/// A note on a timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Ticks from the start (of the song, or of the clip that holds it).
    pub at: u32,
    /// Ticks it lasts.
    pub len: u32,
    pub sound: Sound,
    /// 0..1: how hard it is played.
    pub loud: f32,
}

/// A scale: semitones of each step above the tonic.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scale {
    pub name: String,
    pub steps: Vec<f32>,
}

/// Named scales.
pub const SCALES: [(&str, &[f32]); 16] = [
    ("minor", &[0., 2., 3., 5., 7., 8., 10.]),
    ("major", &[0., 2., 4., 5., 7., 9., 11.]),
    ("dorian", &[0., 2., 3., 5., 7., 9., 10.]),
    ("phrygian", &[0., 1., 3., 5., 7., 8., 10.]),
    ("lydian", &[0., 2., 4., 6., 7., 9., 11.]),
    ("mixolydian", &[0., 2., 4., 5., 7., 9., 10.]),
    ("locrian", &[0., 1., 3., 5., 6., 8., 10.]),
    ("harmonic", &[0., 2., 3., 5., 7., 8., 11.]),
    ("hijaz", &[0., 1., 4., 5., 7., 8., 10.]),
    ("bhairav", &[0., 1., 4., 5., 7., 8., 11.]),
    ("bayati", &[0., 1.5, 3., 5., 7., 8., 10.]),
    ("rast", &[0., 2., 3.5, 5., 7., 9., 10.5]),
    ("pentatonic", &[0., 2., 4., 7., 9.]),
    ("minorpent", &[0., 3., 5., 7., 10.]),
    ("pelog", &[0., 1.2, 2.7, 5.4, 6.75, 7.85, 9.5]),
    ("slendro", &[0., 2.4, 4.8, 7.2, 9.6]),
];

impl Scale {
    /// The scale called `name` in [`SCALES`].
    pub fn named(name: &str) -> Option<Scale> {
        let (name, steps) = SCALES.iter().find(|(n, _)| *n == name)?;
        Some(Scale {
            name: (*name).to_string(),
            steps: steps.to_vec(),
        })
    }

    /// Semitones above the tonic of scale degree `d` (any integer).
    pub fn degree(&self, d: i32) -> f32 {
        let n = self.steps.len().max(1) as i32;
        let pc = self.steps.get(d.rem_euclid(n) as usize).copied();
        pc.unwrap_or(0.0) + 12.0 * d.div_euclid(n) as f32
    }

    /// Rounded whole-semitone steps, cached for callers needing `'static`.
    pub fn whole(&self) -> &'static [i32] {
        static KEPT: Mutex<Vec<&'static [i32]>> = Mutex::new(Vec::new());
        let steps: Vec<i32> = self.steps.iter().map(|s| s.round() as i32).collect();
        let Ok(mut kept) = KEPT.lock() else {
            return &[0, 2, 3, 5, 7, 8, 10];
        };
        if let Some(found) = kept.iter().find(|k| ***k == *steps) {
            return found;
        }
        let new: &'static [i32] = Box::leak(steps.into_boxed_slice());
        kept.push(new);
        new
    }
}

/// Who plays in a section, as flags of [`Section::parts`].
pub mod parts {
    pub const DRUMS: u8 = 1;
    pub const RIFF: u8 = 2;
    pub const LEAD: u8 = 4;
    pub const PAD: u8 = 8;
    pub const BASS: u8 = 16;
    pub const HALF: u8 = 32;
    pub const OPEN: u8 = 64;
    pub const RUSH: u8 = 128;
    pub const ALL: u8 = DRUMS | RIFF | LEAD | PAD | BASS;
    pub const WORDS: [(u8, &str); 8] = [
        (DRUMS, "drums"),
        (RIFF, "riff"),
        (LEAD, "lead"),
        (PAD, "pad"),
        (BASS, "bass"),
        (HALF, "half"),
        (OPEN, "open"),
        (RUSH, "rush"),
    ];
}

/// A part of the form.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: String,
    pub bars: u32,
    pub energy: f32,
    pub parts: u8,
    pub prog: usize,
    pub rest: Vec<String>,
}

/// Master bus treatment for a song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bus {
    /// Tape warmth / high roll-off, 0..1.
    pub lofi: f32,
    /// Echo send level, 0..1.
    pub echo: f32,
    /// Master bus input gain (1.0 unity).
    pub level: f32,
}

impl Default for Bus {
    fn default() -> Bus {
        Bus {
            lofi: 0.0,
            echo: 0.0,
            level: 1.0,
        }
    }
}

/// A fader with mute and solo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub level: f32,
    pub mute: bool,
    pub solo: bool,
}

impl Default for Strip {
    fn default() -> Strip {
        Strip {
            level: 0.8,
            mute: false,
            solo: false,
        }
    }
}

/// A run of notes on a track.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub at: u32,
    pub bars: u32,
    pub notes: Arc<[Note]>,
    pub frozen: bool,
}

/// A track: one instrument instance with its strip and clips.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: u64,
    pub name: String,
    pub instrument: Instrument,
    /// -1 left .. 1 right.
    pub pan: f32,
    /// Reverb send, 0..1.
    pub room: f32,
    /// Monophonic phrasing hint.
    pub mono: bool,
    pub strip: Strip,
    pub clips: Vec<Clip>,
    pub writer: Option<(usize, usize)>,
}

impl Track {
    /// A new track on `instrument` with default strip settings.
    pub fn new(id: u64, name: impl Into<String>, instrument: Instrument) -> Track {
        Track {
            id,
            name: name.into(),
            instrument,
            pan: 0.0,
            room: 0.0,
            mono: false,
            strip: Strip::default(),
            clips: Vec::new(),
            writer: None,
        }
    }

    /// All notes flattened to song-relative tick positions, sorted by time.
    pub fn all_notes(&self) -> Vec<Note> {
        let bar_ticks = BAR * TICKS;
        let mut out = Vec::new();
        for c in &self.clips {
            let off = c.at.saturating_mul(bar_ticks);
            for n in c.notes.iter() {
                out.push(Note {
                    at: off.saturating_add(n.at),
                    ..*n
                });
            }
        }
        out.sort_by_key(|n| n.at);
        out
    }

    /// Replaces the track's clips with one clip holding `notes` starting at bar 0.
    pub fn set_notes(&mut self, mut notes: Vec<Note>) {
        notes.sort_by_key(|n| n.at);
        let bar_ticks = BAR * TICKS;
        let end = notes
            .iter()
            .map(|n| n.at.saturating_add(n.len))
            .max()
            .unwrap_or(0);
        let bars = end.div_ceil(bar_ticks).max(1);
        self.clips = vec![Clip {
            at: 0,
            bars,
            notes: notes.into(),
            frozen: false,
        }];
    }
}

/// Writer tag kept for score metadata.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    #[default]
    Wheels,
    Grammar,
    Field,
}

/// Band member metadata.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub by: By,
    pub role: String,
    pub instrument: Instrument,
    pub plays: bool,
}

/// A composed song: tempo, bus, key/scale, form, chords, and tracks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub bpm: f32,
    pub bus: Bus,
    pub key: i32,
    pub root: i32,
    pub scale: Scale,
    pub form: Vec<Section>,
    pub progressions: Vec<Vec<i32>>,
    pub chord_bars: u32,
    pub chords: Vec<i32>,
    pub band: Vec<Member>,
    pub tracks: Vec<Track>,
}

impl Song {
    pub fn lay_chords(&mut self) {
        let n = self.progressions.len().max(1);
        let mut chords = Vec::new();
        for sec in &self.form {
            let prog = self.progressions.get(sec.prog % n);
            let prog = prog.map_or(&[0][..], |p| p.as_slice());
            for bar in 0..sec.bars {
                let i = (bar / self.chord_bars.max(1)) as usize % prog.len().max(1);
                chords.push(prog.get(i).copied().unwrap_or(0));
            }
        }
        self.chords = chords;
    }

    pub fn member(&self, by: By, role: &str) -> Option<&Member> {
        self.band.iter().find(|m| m.by == by && m.role == role)
    }

    pub fn bars(&self) -> u32 {
        if !self.chords.is_empty() {
            return self.chords.len() as u32;
        }
        let form_bars: u32 = self.form.iter().map(|s| s.bars).sum();
        if form_bars > 0 {
            return form_bars;
        }
        self.tracks
            .iter()
            .flat_map(|t| t.clips.iter().map(|c| c.at.saturating_add(c.bars)))
            .max()
            .unwrap_or(0)
    }

    pub fn seconds(&self) -> f32 {
        self.bars() as f32 * BAR as f32 * 60.0 / self.bpm.max(1.0)
    }

    pub fn degree(&self, d: i32) -> i32 {
        self.scale.degree(d).round() as i32
    }

    pub fn section_at(&self, bar: u32) -> Option<(&Section, u32)> {
        let (bar, mut first) = (u64::from(bar), 0u64);
        for s in &self.form {
            let end = first + u64::from(s.bars);
            if bar < end {
                return Some((s, (bar - first) as u32));
            }
            first = end;
        }
        None
    }

    pub fn chord_tones(&self, bar: usize) -> [i32; 3] {
        let c = self.chords.get(bar).copied().unwrap_or(0);
        [0, 2, 4].map(|k| {
            let above = i64::from(self.degree(c.saturating_add(k)));
            (i64::from(self.key) + above).rem_euclid(12) as i32
        })
    }

    pub fn chord_name(&self, bar: usize) -> String {
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
        ];
        let [root, third, fifth] = self.chord_tones(bar);
        let name = NAMES.get(root as usize).copied().unwrap_or("?");
        let kind = match ((third - root).rem_euclid(12), (fifth - root).rem_euclid(12)) {
            (3, 6) => "dim",
            (3, _) => "m",
            (4, 8) => "+",
            _ => "",
        };
        format!("{name}{kind}")
    }

    pub fn key_name(&self) -> String {
        let mut one = self.clone();
        one.chords = vec![0];
        one.tracks.clear();
        one.chord_name(0)
    }

    pub fn track(&self, id: u64) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn track_mut(&mut self, id: u64) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }
}
