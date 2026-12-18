//! The soundtrack: an original score for VOYAGERS, played on gameta's
//! instruments. Each era has its own band, its own meter and its own mode,
//! and one call runs through all of them: a falling fourth and a rising
//! fifth (B, E, B), first blown on a shell trumpet.
//!
//! - I, canoes (0-56 s, 6/4 at 90, E minor pentatonic): the conch's call,
//!   interlocking log drums (high and low slit drums, a mokugyo) over a
//!   pahu, a chant on three notes, a nose flute.
//! - II, sail (56-116 s, 6/8 at a dotted 66, D Dorian): the ship's bell
//!   rung in pairs, a fiddle shanty answered by a concertina, upright bass
//!   and bodhran; the call returns on the bell.
//! - III, up (116-156 s, 4/4 at 72, E Lydian: a tone up at the launch):
//!   a timpani roll and the brass call at liftoff, then strings and a choir
//!   on E, F#/E, C#m, G#m; hushed round the Moon.
//! - IV, out (156-232 s, 4/4 at 60): a lone synthesizer over a sub drone,
//!   long notes in E Lydian, one note held for the Pale Blue Dot, and the
//!   conch's call again on the synthesizer, an octave up, as the probes
//!   leave.
//!
//! The song runs at 60 BPM (a beat is a second) and every note is placed
//! at its real second; [`Music::tempo`] gives the pictures the acts' bars.

use engine::clock::{Tempo, TempoMap};
use engine::music::{Score, T, envelope, humanize, onsets};
use score as song;
use score::inst as instruments;
use score::seq as mixer;
use score::{Note, Song, Sound, Track};
use std::collections::BTreeMap;

pub const SONG_SECONDS: f64 = 232.0;
const SONG_BPM: f32 = 60.0;
const SONG_BARS: f64 = SONG_SECONDS / 4.0;
/// The breath before the launch.
const BREATH: (f64, f64) = (115.4, 116.0);

/// The acts: start (s), BPM, beats a bar, bars.
const ACTS: [(f64, f64, f64, u32); 4] = [
    (0.0, 90.0, 6.0, 14),
    (56.0, 99.0, 3.0, 33),
    (116.0, 72.0, 4.0, 12),
    (156.0, 60.0, 4.0, 19),
];

/// One bar: its start (s), seconds a beat, beats, act (0..4), its number
/// in the act and in the song.
#[derive(Clone, Copy, Debug)]
struct Bar {
    start: f64,
    beat: f64,
    beats: f64,
    act: usize,
    n: u32,
    i: u32,
}

impl Bar {
    fn at(&self, beat: f64) -> f64 {
        self.start + beat * self.beat
    }
    fn len(&self) -> f64 {
        self.beats * self.beat
    }
}

fn bars() -> &'static [Bar] {
    static BARS: std::sync::OnceLock<Vec<Bar>> = std::sync::OnceLock::new();
    BARS.get_or_init(|| {
        let mut out = Vec::new();
        for (act, &(start, bpm, beats, n)) in ACTS.iter().enumerate() {
            let beat = 60.0 / bpm;
            for k in 0..n {
                out.push(Bar {
                    start: start + f64::from(k) * beats * beat,
                    beat,
                    beats,
                    act,
                    n: k,
                    i: out.len() as u32,
                });
            }
        }
        out
    })
}

fn tick(s: f64) -> u32 {
    (s.max(0.0) * f64::from(T)).round() as u32
}

// ---------------------------------------------------------------- tracks

const CONCH: u64 = 1;
const PAHU: u64 = 2;
const LOG_LO: u64 = 3;
const LOG_HI: u64 = 4;
const MOKU: u64 = 5;
const CHANT: u64 = 6;
const NOSE: u64 = 7;
const BELL: u64 = 8;
const FIDDLE: u64 = 9;
const REED: u64 = 10;
const BASS: u64 = 11;
const BODHRAN: u64 = 12;
const TIMPANI: u64 = 13;
const BRASS: u64 = 14;
const STRINGS: u64 = 15;
const CHOIR: u64 = 16;
const CELLO: u64 = 17;
const SYNTH: u64 = 18;
const SUB: u64 = 19;

/// (id, name, instrument, pan, room, level, mono).
pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 19] = [
    (CONCH, "conch", "horn", 0.0, 0.85, 0.5, true),
    (PAHU, "pahu", "cajon", 0.0, 0.35, 0.8, false),
    (LOG_LO, "log low", "woodblock", -0.3, 0.4, 0.55, false),
    (LOG_HI, "log high", "woodblock", 0.3, 0.4, 0.45, false),
    (MOKU, "mokugyo", "mokugyo", 0.15, 0.45, 0.5, false),
    (CHANT, "chant", "chant", -0.1, 0.7, 0.45, false),
    (NOSE, "nose flute", "flute", 0.25, 0.75, 0.42, true),
    (BELL, "ship's bell", "bell", 0.35, 0.7, 0.6, false),
    (FIDDLE, "fiddle", "fiddle", -0.2, 0.45, 0.5, true),
    (REED, "concertina", "reed", 0.2, 0.45, 0.42, false),
    (BASS, "bass", "upright", 0.0, 0.25, 0.55, true),
    (BODHRAN, "bodhran", "bodhran", 0.05, 0.3, 0.7, false),
    (TIMPANI, "timpani", "timpani", 0.0, 0.6, 0.6, false),
    (BRASS, "brass", "brass", 0.1, 0.7, 0.45, false),
    (STRINGS, "strings", "strings", 0.0, 0.75, 0.5, false),
    (CHOIR, "choir", "choir", 0.0, 0.85, 0.45, false),
    (CELLO, "low strings", "upright", -0.1, 0.6, 0.4, true),
    (SYNTH, "synth", "synth lead", 0.0, 0.85, 0.42, true),
    (SUB, "sub", "sub", 0.0, 0.0, 0.32, true),
];

struct Strokes {
    pahu: Option<Sound>,
    pahu_slap: Option<Sound>,
    lo: Option<Sound>,
    hi: Option<Sound>,
    moku: Option<Sound>,
    bom: Option<Sound>,
    tap: Option<Sound>,
    rim: Option<Sound>,
}

fn stroke(inst: &str, word: &str) -> Option<Sound> {
    let k = instruments::Instrument::named(inst)?.drum(word)?;
    Some(Sound::Drum(k))
}

impl Strokes {
    fn new() -> Strokes {
        Strokes {
            pahu: stroke("cajon", "bass"),
            pahu_slap: stroke("cajon", "slap"),
            lo: stroke("woodblock", "low"),
            hi: stroke("woodblock", "high"),
            moku: stroke("mokugyo", "hit"),
            bom: stroke("bodhran", "bodhran"),
            tap: stroke("bodhran", "bodhran tap"),
            rim: stroke("bodhran", "bodhran rim"),
        }
    }
}

#[derive(Default)]
struct Parts {
    notes: BTreeMap<u64, Vec<Note>>,
}

impl Parts {
    fn tone(&mut self, id: u64, at: f64, len: f64, midi: f32, loud: f32) {
        self.notes.entry(id).or_default().push(Note {
            at: tick(at),
            len: tick(len).max(1),
            sound: Sound::Pitch(midi),
            loud: loud.clamp(0.0, 1.0),
        });
    }

    fn hit(&mut self, id: u64, at: f64, sound: Option<Sound>, loud: f32) {
        if let Some(sound) = sound {
            let wobble = humanize(tick(at), id as u32);
            self.notes.entry(id).or_default().push(Note {
                at: tick(at),
                len: tick(0.2),
                sound,
                loud: (loud * wobble).clamp(0.0, 1.0),
            });
        }
    }

    fn of(&self, id: u64) -> &[Note] {
        self.notes.get(&id).map_or(&[], Vec::as_slice)
    }
}

fn pick<const N: usize, X: Copy>(table: &[X; N], k: u32) -> Option<X> {
    table.get(k as usize % N.max(1)).copied()
}

// ---------------------------------------------------------------- the call

/// The call: (beat offset, beats long, semitones from its root B).
const CALL: [(f64, f64, f32); 3] = [(0.0, 1.5, 0.0), (1.5, 2.0, -7.0), (3.5, 3.0, 0.0)];

fn call(p: &mut Parts, id: u64, at: f64, beat: f64, root: f32, loud: f32) {
    for (b, len, d) in CALL {
        p.tone(id, at + b * beat, len * beat, root + d, loud);
    }
}

// ---------------------------------------------------------------- I. canoes

/// The chant's lines: (pulse of twelve, pulses long, MIDI) over two bars.
const CHANT_LINE: [&[(u32, u32, f32)]; 2] = [
    &[(0, 3, 64.0), (3, 3, 64.0), (6, 2, 67.0), (8, 4, 64.0)],
    &[(0, 3, 69.0), (3, 3, 67.0), (6, 3, 64.0), (9, 3, 62.0)],
];

/// The nose flute over four bars: (bar, pulse, pulses long, MIDI).
const FLUTE: [(u32, u32, u32, f32); 9] = [
    (0, 0, 6, 76.0),
    (0, 6, 3, 79.0),
    (0, 9, 3, 81.0),
    (1, 0, 9, 79.0),
    (2, 0, 4, 76.0),
    (2, 4, 2, 74.0),
    (2, 6, 6, 71.0),
    (3, 0, 6, 74.0),
    (3, 6, 6, 76.0),
];

fn canoes(p: &mut Parts, b: &Bar, s: &Strokes) {
    let pulse = b.len() / 12.0;
    let at = |k: u32| b.at(0.0) + f64::from(k) * pulse;
    let n = b.n;
    // The conch at the scenes' starts (0, 10 s, 26 s, 44 s fall in bars
    // 0, 2, 6, 11).
    if [0, 2, 6, 11].contains(&n) {
        call(
            p,
            CONCH,
            b.start + if n == 2 { 2.0 } else { 0.3 },
            0.62,
            59.0,
            0.8,
        );
    }
    // The pahu, from the second bar.
    if n >= 1 {
        for (k, l) in [(0, 0.9), (7, 0.6)] {
            p.hit(PAHU, at(k), s.pahu, l);
        }
        if n % 2 == 1 && n >= 3 {
            p.hit(PAHU, at(10), s.pahu_slap, 0.45);
        }
    }
    // The logs interlock: low on 1 4 7 9 10, high in the gaps.
    if n >= 2 {
        for k in [0, 3, 6, 8, 9] {
            p.hit(LOG_LO, at(k), s.lo, 0.6);
        }
    }
    if n >= 3 {
        for k in [2, 5, 7, 10, 11] {
            p.hit(LOG_HI, at(k), s.hi, if k == 7 { 0.65 } else { 0.45 });
        }
    }
    if n >= 6 {
        for k in [1, 4, 11] {
            p.hit(MOKU, at(k), s.moku, 0.4);
        }
    }
    // The chant, from East Polynesia.
    if n >= 6 {
        if let Some(line) = pick(&CHANT_LINE, n) {
            for &(k, len, m) in line {
                p.tone(CHANT, at(k), f64::from(len) * pulse * 0.95, m, 0.55);
                p.tone(CHANT, at(k), f64::from(len) * pulse * 0.95, m - 12.0, 0.35);
            }
        }
    } else if n >= 1 {
        // Before it, a hummed drone on E.
        p.tone(CHANT, b.start, b.len(), 52.0, 0.5);
    }
    // The nose flute over the open ocean (bars 7-10, 11-13).
    if n >= 7 {
        for &(bar, k, len, m) in &FLUTE {
            if bar == (n - 7) % 4 {
                p.tone(NOSE, at(k), f64::from(len) * pulse, m, 0.5);
            }
        }
    }
}

// ---------------------------------------------------------------- II. sail

/// The shanty in D Dorian: eight bars of 6/8, (eighth, eighths long, MIDI).
const SHANTY: [&[(u32, u32, f32)]; 8] = [
    &[(0, 2, 62.0), (2, 1, 65.0), (3, 2, 69.0), (5, 1, 67.0)],
    &[(0, 3, 71.0), (3, 2, 69.0), (5, 1, 67.0)],
    &[(0, 2, 65.0), (2, 1, 67.0), (3, 2, 69.0), (5, 1, 65.0)],
    &[(0, 3, 64.0), (3, 3, 60.0)],
    &[(0, 2, 62.0), (2, 1, 65.0), (3, 2, 69.0), (5, 1, 72.0)],
    &[(0, 3, 74.0), (3, 2, 72.0), (5, 1, 71.0)],
    &[(0, 2, 69.0), (2, 1, 67.0), (3, 2, 65.0), (5, 1, 64.0)],
    &[(0, 6, 62.0)],
];

/// The concertina's answer, a bar behind (bars 1, 3, 5, 7 of the eight).
const ANSWER: [&[(u32, u32, f32)]; 4] = [
    &[(0, 1, 74.0), (1, 1, 72.0), (2, 1, 71.0), (3, 3, 69.0)],
    &[(0, 2, 67.0), (2, 1, 69.0), (3, 3, 64.0)],
    &[(0, 1, 76.0), (1, 1, 77.0), (2, 1, 76.0), (3, 3, 74.0)],
    &[(0, 3, 65.0), (3, 3, 69.0)],
];

/// The chords, a bar each: (bass root, triad). Dm G Dm C / Dm G F Dm.
const SAIL_CHORDS: [(f32, [f32; 3]); 8] = [
    (38.0, [62.0, 65.0, 69.0]),
    (43.0, [62.0, 67.0, 71.0]),
    (38.0, [62.0, 65.0, 69.0]),
    (36.0, [60.0, 64.0, 67.0]),
    (38.0, [62.0, 65.0, 69.0]),
    (43.0, [62.0, 67.0, 71.0]),
    (41.0, [60.0, 65.0, 69.0]),
    (38.0, [62.0, 65.0, 69.0]),
];

fn sail(p: &mut Parts, b: &Bar, s: &Strokes) {
    let e = b.len() / 6.0;
    let at = |k: u32| b.at(0.0) + f64::from(k) * e;
    let n = b.n;
    let k8 = n % 8;
    // The scenes: Magellan 0-8, Cook 9-17, the logbooks 18-26, the winds
    // 27-32 (bars of 1.82 s).
    let logbooks = (18..27).contains(&n);
    // The ship's bell in pairs at each scene and every four bars.
    if n.is_multiple_of(4) || [9, 18, 27].contains(&n) {
        p.tone(BELL, at(0), 2.0, 79.0, 0.85);
        p.tone(BELL, at(1), 2.0, 79.0, 0.7);
    }
    // The bell rings the call when the logbooks open.
    if n == 18 {
        call(p, BELL, at(2), e * 1.5, 71.0, 0.5);
    }
    if let Some((root, triad)) = pick(&SAIL_CHORDS, k8) {
        p.tone(BASS, at(0), e * 2.5, root, 0.7);
        p.tone(BASS, at(3), e * 2.5, root + 7.0, 0.55);
        if !logbooks || n >= 22 {
            for k in [0, 3] {
                for m in triad {
                    p.tone(REED, at(k) + 0.01, e * 2.6, m - 12.0, 0.32);
                }
            }
        }
    }
    // The bodhran: the jig's pulse, a tap between, a rim at the end.
    for (k, sound, l) in [
        (0, s.bom, 0.8),
        (1, s.tap, 0.35),
        (2, s.tap, 0.4),
        (3, s.bom, 0.6),
        (4, s.tap, 0.35),
        (5, s.rim, 0.45),
    ] {
        if !(logbooks && n < 22 && k % 3 != 0) {
            p.hit(BODHRAN, at(k), sound, l);
        }
    }
    // The fiddle sings the shanty; the concertina answers it.
    let lead = |p: &mut Parts, id: u64, line: &[(u32, u32, f32)], shift: f32, loud: f32| {
        for &(k, len, m) in line {
            p.tone(id, at(k), f64::from(len) * e * 0.92, m + shift, loud);
        }
    };
    if !logbooks {
        if let Some(line) = pick(&SHANTY, k8) {
            lead(p, FIDDLE, line, 0.0, 0.6);
            if n >= 27 {
                lead(p, REED, line, 12.0, 0.35);
            }
        }
        if k8 % 2 == 1
            && let Some(line) = ANSWER.get((k8 / 2) as usize)
            && n < 27
        {
            lead(p, REED, line, 0.0, 0.42);
        }
    } else if let Some(line) = pick(&SHANTY, k8) {
        // Under the logbooks the tune passes to the concertina, quieter.
        lead(p, REED, line, 0.0, 0.4);
    }
}

// ---------------------------------------------------------------- III. up

/// The chords in E Lydian, a bar each: (bass, voicing). E, F#/E, C#m,
/// G#m; round the Moon E add9 held; B, E home.
const UP_CHORDS: [(f32, [f32; 4]); 4] = [
    (40.0, [64.0, 68.0, 71.0, 76.0]),
    (40.0, [66.0, 70.0, 73.0, 78.0]),
    (37.0, [61.0, 64.0, 68.0, 73.0]),
    (44.0, [63.0, 68.0, 71.0, 75.0]),
];

fn up(p: &mut Parts, b: &Bar) {
    let beat = b.beat;
    let n = b.n;
    // Liftoff: a timpani roll into the downbeat, the brass call over it.
    if n == 0 {
        for k in 0..12 {
            let x = f64::from(k) / 12.0;
            p.tone(
                TIMPANI,
                b.start - 0.55 + x * 0.55,
                0.3,
                40.0,
                0.35 + 0.5 * x as f32,
            );
        }
        p.tone(TIMPANI, b.start, 2.0, 40.0, 0.95);
        call(p, BRASS, b.at(0.5), beat, 71.0, 0.7);
        call(p, BRASS, b.at(0.5), beat, 68.0, 0.45);
    }
    // The Moon (bars 7-9 from 140 s): hushed, E add9 held.
    let moon = (7..10).contains(&n);
    let (bass, voicing) = if moon {
        (40.0, [64.0, 66.0, 71.0, 78.0])
    } else if n == 10 {
        (47.0, [63.0, 66.0, 71.0, 75.0])
    } else if n == 11 {
        (40.0, [64.0, 68.0, 71.0, 76.0])
    } else {
        pick(&UP_CHORDS, n).unwrap_or((40.0, [64.0, 68.0, 71.0, 76.0]))
    };
    let loud = if moon {
        0.35
    } else {
        0.55 + 0.05 * (n % 4) as f32
    };
    for m in voicing {
        p.tone(STRINGS, b.start, b.len() + 0.15, m, loud);
    }
    p.tone(
        CELLO,
        b.start,
        b.len() * 0.95,
        bass,
        if moon { 0.3 } else { 0.55 },
    );
    if n >= 2 {
        p.tone(
            CHOIR,
            b.start,
            b.len() + 0.2,
            voicing[3] + 12.0,
            if moon { 0.25 } else { 0.4 },
        );
    }
    // The strings' line over the translunar coast: long rising notes.
    if (2..7).contains(&n) {
        let line = [76.0, 78.0, 80.0, 83.0, 85.0];
        if let Some(m) = line.get((n - 2) as usize) {
            p.tone(STRINGS, b.at(1.0), b.len() - beat, *m + 12.0, 0.4);
        }
    }
    // Timpani on the homecoming and the splashdown.
    if n == 10 || n == 11 {
        p.tone(
            TIMPANI,
            b.start,
            1.5,
            if n == 10 { 47.0 } else { 40.0 },
            0.7,
        );
    }
}

// ---------------------------------------------------------------- IV. out

/// The synthesizer's line, a note a bar or two: (bar of the act, beat,
/// beats long, MIDI) in E Lydian.
const SYNTH_LINE: [(u32, f64, f64, f32); 16] = [
    (0, 0.0, 6.0, 71.0),
    (1, 2.0, 2.0, 73.0),
    (2, 0.0, 4.0, 75.0),
    (3, 0.0, 3.0, 78.0),
    (3, 3.0, 1.0, 76.0),
    (4, 0.0, 6.0, 75.0),
    (5, 2.0, 2.0, 71.0),
    (6, 0.0, 4.0, 73.0),
    (7, 0.0, 2.0, 75.0),
    (7, 2.0, 2.0, 78.0),
    (8, 0.0, 8.0, 82.0),
    (10, 0.0, 4.0, 80.0),
    // The Pale Blue Dot: one note.
    (11, 0.0, 12.0, 83.0),
    (14, 0.0, 9.0, 88.0),
    (16, 2.0, 2.0, 90.0),
    (18, 0.0, 4.0, 83.0),
];

fn out(p: &mut Parts, b: &Bar) {
    let n = b.n;
    // The drone, E and B, dropping out for the dot.
    if !(11..14).contains(&n) {
        p.tone(SUB, b.start, b.len() + 0.1, 28.0, 0.5);
    }
    for &(bar, beat, len, m) in &SYNTH_LINE {
        if bar == n {
            p.tone(SYNTH, b.at(beat), len * b.beat, m, 0.55);
        }
    }
    // Out past the heliopause, the conch's call on the synthesizer.
    if n == 15 {
        call(p, SYNTH, b.at(0.0), 1.0, 83.0, 0.5);
    }
    if n == 17 {
        call(p, SYNTH, b.at(0.0), 1.2, 71.0, 0.45);
    }
}

fn compose() -> Parts {
    let s = Strokes::new();
    let mut p = Parts::default();
    for b in bars() {
        match b.act {
            0 => canoes(&mut p, b, &s),
            1 => sail(&mut p, b, &s),
            2 => up(&mut p, b),
            _ => out(&mut p, b),
        }
    }
    // The breath: nothing starts in it, and what sounds into it is cut
    // (the timpani's roll, placed in it on purpose, is kept).
    let (lo, hi) = (tick(BREATH.0), tick(BREATH.1));
    for (id, part) in &mut p.notes {
        if *id != TIMPANI {
            part.retain(|n| !(n.at >= lo && n.at < hi));
            for n in part.iter_mut() {
                if n.at < lo && n.at + n.len > lo {
                    n.len = lo - n.at;
                }
            }
        }
        part.sort_by_key(|n| n.at);
    }
    p
}

fn parts() -> &'static Parts {
    static PARTS: std::sync::OnceLock<Parts> = std::sync::OnceLock::new();
    PARTS.get_or_init(compose)
}

pub fn song() -> Song {
    let p = parts();
    let bars = SONG_BARS.ceil() as u32;
    let mut tracks = Vec::new();
    for (id, name, inst, pan, room, level, mono) in TRACKS {
        let Some(instrument) = instruments::Instrument::named(inst) else {
            eprintln!("music: no instrument {inst}");
            continue;
        };
        let mut t = Track::new(id, name, instrument);
        t.pan = pan;
        t.room = room;
        t.mono = mono;
        t.strip.level = level;
        t.set_notes(p.of(id).to_vec());
        tracks.push(t);
    }
    Song {
        bpm: SONG_BPM,
        bus: song::Bus {
            lofi: 0.0,
            echo: 0.18,
            level: 0.8,
        },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}

// ---------------------------------------------------------------- pulse

/// What the music is doing at a moment, for the pictures: envelopes, each
/// 1 on a note's onset and decaying. `kick` the low drums, `lead` the
/// era's melody, `drone` the held sounds, `bell` the bells and logs.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pulse {
    pub kick: f32,
    pub lead: f32,
    pub drone: f32,
    pub bell: f32,
}

struct Events {
    kick: Vec<f64>,
    lead: Vec<f64>,
    drone: Vec<f64>,
    bell: Vec<f64>,
}

fn events() -> &'static Events {
    static EVENTS: std::sync::OnceLock<Events> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| {
        let p = parts();
        let of = |ids: &[u64]| {
            let all: Vec<Note> = ids
                .iter()
                .flat_map(|&id| p.of(id).iter().cloned())
                .collect();
            onsets(&all, SONG_BPM)
        };
        Events {
            kick: of(&[PAHU, BODHRAN, TIMPANI]),
            lead: of(&[NOSE, FIDDLE, BRASS, SYNTH, CONCH]),
            drone: of(&[CHANT, STRINGS, SUB, CHOIR]),
            bell: of(&[BELL, LOG_HI, MOKU, LOG_LO]),
        }
    })
}

pub fn pulse(t: f64) -> Pulse {
    let e = events();
    Pulse {
        kick: envelope(&e.kick, t, 8.0),
        lead: envelope(&e.lead, t, 3.0),
        drone: envelope(&e.drone, t, 1.5),
        bell: envelope(&e.bell, t, 5.0),
    }
}

// ---------------------------------------------------------------- the mix

pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        SONG_BARS
    }

    /// Eight bars of the shanty, in song bars of four seconds.
    fn groove(&self) -> (f64, f64) {
        let at = |i: usize| bars().get(i).map_or(0.0, |b| b.start / 4.0);
        (at(14 + 8), at(14 + 16))
    }

    fn ride(&self, _beat: f64, _seq: &mut mixer::Seq) {}

    fn gain(&self, beat: f64) -> f32 {
        let t = beat;
        let breath = if t >= BREATH.0 && t < BREATH.1 {
            0.1
        } else {
            1.0
        };
        let end = ((SONG_SECONDS - t) / 2.0).clamp(0.0, 1.0) as f32;
        breath * end
    }

    fn tempo(&self) -> TempoMap {
        TempoMap {
            tempos: bars()
                .iter()
                .map(|b| Tempo {
                    bar: f64::from(b.i),
                    bpm: 60.0 / b.beat,
                    beats: b.beats,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::SR;

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len().max(1) as f32).sqrt()
    }

    #[test]
    fn no_template_instruments() {
        for (_, _, inst, ..) in TRACKS {
            assert!(
                ![
                    "saw pluck",
                    "saw lead",
                    "tight kit",
                    "storm kit",
                    "dark pads",
                    "air pads",
                    "808 bass"
                ]
                .contains(&inst),
                "{inst}"
            );
        }
    }

    /// The bars tile the song and the tempo map says the same.
    #[test]
    fn the_acts_tile_the_song() {
        let b = bars();
        let last = b.last().map_or(0.0, |b| b.start + b.len());
        assert!((last - SONG_SECONDS).abs() < 1e-6, "{last}");
        let map = Music.tempo();
        for bar in b {
            assert!(
                (map.seconds_at(f64::from(bar.i)) - bar.start).abs() < 1e-6,
                "bar {}",
                bar.i
            );
        }
        assert!(
            (map.seconds_at(14.0) - 56.0).abs() < 1e-6
                && (map.seconds_at(59.0) - 156.0).abs() < 1e-6
        );
    }

    /// Each part, soloed where the score has it play, is heard.
    #[test]
    fn every_part_sounds() {
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument exists");
        let mut quiet = Vec::new();
        for (id, ..) in TRACKS {
            let Some(first) = parts()
                .of(id)
                .first()
                .map(|n| f64::from(n.at) / f64::from(T))
            else {
                quiet.push((id, 0.0));
                continue;
            };
            let mut seq = mixer::Seq::of(&s);
            seq.warm();
            for tr in &mut seq.tracks {
                tr.strip.mute = tr.id != id;
            }
            seq.seek((first - 0.02).max(0.0));
            let mut buf = vec![0.0f32; (SR * 3.0) as usize * 2];
            play::Render::render(&mut seq, &mut buf);
            let level = rms(&buf);
            if level < 0.003 {
                quiet.push((id, level));
            }
        }
        assert!(quiet.is_empty(), "silent parts: {quiet:?}");
    }

    /// The key change at the launch: Act II's notes are D Dorian's, Act
    /// III's E Lydian's (no D natural, no F natural).
    #[test]
    fn the_key_changes_at_the_launch() {
        let classes = |ids: &[u64], a: f64, b: f64| {
            let mut v: Vec<i32> = ids
                .iter()
                .flat_map(|&id| parts().of(id).iter())
                .filter(|n| {
                    let s = f64::from(n.at) / f64::from(T);
                    s >= a && s < b
                })
                .filter_map(|n| match n.sound {
                    Sound::Pitch(m) => Some((m.round() as i32).rem_euclid(12)),
                    _ => None,
                })
                .collect();
            v.sort();
            v.dedup();
            v
        };
        let dorian = [0, 2, 4, 5, 7, 9, 11];
        let sail = classes(&[FIDDLE, REED, BASS], 56.0, 115.0);
        assert!(sail.iter().all(|c| dorian.contains(c)), "{sail:?}");
        let lydian = [4, 6, 8, 10, 11, 1, 3];
        let up = classes(&[STRINGS, CELLO, CHOIR, BRASS, SYNTH], 116.0, 232.0);
        assert!(up.iter().all(|c| lydian.contains(c)), "{up:?}");
    }

    #[test]
    fn pulse_follows_the_notes() {
        let first = events()
            .kick
            .iter()
            .copied()
            .find(|&t| t > 10.0)
            .unwrap_or(10.0);
        assert!(pulse(first + 0.01).kick > 0.8);
        assert!(pulse(BREATH.0 + 0.3).lead < 0.5);
    }
}
