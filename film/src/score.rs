//! The score every film plays: one theme, written by hand on gameta's instruments,
//! carried through the whole war: a clock's tick on every beat under it all,
//! the theme alone on a horn, then marching, then frozen, then burning, then
//! a lament; at zero hour it turns to D major. 72 bpm, D minor, every scene
//! a whole number of bars.

use synth::sheet::{Bus, Note, Seat, Sheet, Sound, TICKS, build_sheet, start};

pub const BPM: f32 = 72.0;
/// Seconds in a bar of 4/4.
pub const BAR_SECONDS: f32 = 4.0 * 60.0 / BPM;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    /// The tick, the low pedal and one bell a bar: the clock.
    Clock,
    /// No drums, no tick: choir and strings, very soft, the theme slowed.
    Lament,
    /// D major, the theme on strings and horn, no drums: the morning after.
    Morning,
    /// Drone and choir, a timpani roll swelling.
    Dawn,
    /// Strings over a low pedal, the horn theme.
    Elegy,
    /// The theme on brass over marching drums.
    March,
    /// Timpani ostinato, brass stabs, the whole band.
    Battle,
    /// Choir and organ pedal, slow.
    Requiem,
    /// D major: the theme in full, bells.
    Triumph,
}

const T: u32 = TICKS; // a beat
const B: u32 = 4 * T; // a bar

/// D minor's chords as (root MIDI, third, fifth): Dm Bb Gm A, then Dm F C A.
const MINOR: [[f32; 3]; 8] = [
    [50.0, 53.0, 57.0],
    [46.0, 50.0, 53.0],
    [43.0, 46.0, 50.0],
    [45.0, 49.0, 52.0],
    [50.0, 53.0, 57.0],
    [41.0, 45.0, 48.0],
    [48.0, 52.0, 55.0],
    [45.0, 49.0, 52.0],
];
/// D major: D Bb C D, G D A D.
const MAJOR: [[f32; 3]; 8] = [
    [50.0, 54.0, 57.0],
    [46.0, 50.0, 53.0],
    [48.0, 52.0, 55.0],
    [50.0, 54.0, 57.0],
    [43.0, 47.0, 50.0],
    [50.0, 54.0, 57.0],
    [45.0, 49.0, 52.0],
    [50.0, 54.0, 57.0],
];

/// The theme, a bar each: (pitch, beats) pairs.
const THEME: [&[(f32, f32)]; 8] = [
    &[(62.0, 2.0), (65.0, 1.0), (69.0, 1.0)],
    &[(70.0, 3.0), (69.0, 1.0)],
    &[(67.0, 2.0), (65.0, 1.0), (64.0, 1.0)],
    &[(64.0, 2.0), (61.0, 2.0)],
    &[(62.0, 1.5), (62.0, 0.5), (65.0, 1.0), (69.0, 1.0)],
    &[(72.0, 3.0), (69.0, 1.0)],
    &[(67.0, 1.0), (69.0, 1.0), (70.0, 1.0), (67.0, 1.0)],
    &[(69.0, 4.0)],
];
const THEME_MAJOR: [&[(f32, f32)]; 8] = [
    &[(62.0, 2.0), (66.0, 1.0), (69.0, 1.0)],
    &[(74.0, 3.0), (70.0, 1.0)],
    &[(72.0, 2.0), (67.0, 1.0), (64.0, 1.0)],
    &[(66.0, 4.0)],
    &[(67.0, 2.0), (71.0, 1.0), (74.0, 1.0)],
    &[(78.0, 3.0), (74.0, 1.0)],
    &[(73.0, 2.0), (69.0, 1.0), (76.0, 1.0)],
    &[(74.0, 4.0)],
];

impl Mood {
    fn major(self) -> bool {
        matches!(self, Mood::Triumph | Mood::Morning)
    }

    /// Whether two moods can sound at once in bar `bar` of the theme: no note of the one's
    /// chord is a semitone from one of the other's.
    pub fn stands_with(self, other: Mood, bar: usize) -> bool {
        let (a, b) = (chord(self.major(), bar % 8), chord(other.major(), bar % 8));
        a.iter().all(|x| b.iter().all(|y| ![1.0, 11.0].contains(&(x - y).rem_euclid(12.0))))
    }
}

/// The chord of the theme's bar `i` (0..8), in major or in minor.
fn chord(major: bool, i: usize) -> [f32; 3] {
    let chords = if major { MAJOR } else { MINOR };
    chords.get(i).copied().unwrap_or(chords[0])
}

struct Parts {
    strings: Vec<Note>,
    low: Vec<Note>,
    horn: Vec<Note>,
    brass: Vec<Note>,
    choir: Vec<Note>,
    timp: Vec<Note>,
    kit: Vec<Note>,
    bell: Vec<Note>,
    tick: Vec<Note>,
}

fn n(at: u32, len: u32, pitch: f32, loud: f32) -> Note {
    Note { at, len, sound: Sound::Pitch(pitch), loud }
}

fn drum(at: u32, word: &'static str, loud: f32) -> Note {
    Note { at, len: T / 2, sound: Sound::Stroke(word), loud }
}

/// The band: (id, name, row, pan, room, level).
const SEATS: [Seat; 9] = [
    (1, "tick", "tight kit", 0.0, 0.15, 1.197),
    (2, "strings", "strings", 0.0, 0.6, 0.8),
    (3, "low", "organ pedal", 0.0, 0.3, 0.8),
    (4, "horn", "horn", -0.3, 0.5, 0.8),
    (5, "brass", "trumpet", 0.3, 0.4, 0.8),
    (6, "choir", "choir", 0.0, 0.7, 0.8),
    (7, "timpani", "timpani", -0.2, 0.5, 0.8),
    (8, "kit", "kit", 0.1, 0.4, 1.13),
    (9, "bell", "bell", 0.2, 0.6, 0.8),
];
/// The mix it goes into: no tape, no echo.
pub const PLAIN: Bus = Bus { tape: 0.0, echo: 0.0, level: 1.0 };

/// The sheet for a running order of (bars, mood).
pub fn sheet(order: &[(u32, Mood)], tick: bool) -> Sheet {
    let mut p = Parts {
        strings: vec![],
        low: vec![],
        horn: vec![],
        brass: vec![],
        choir: vec![],
        timp: vec![],
        kit: vec![],
        bell: vec![],
        tick: vec![],
    };
    let mut bar0 = 0u32;
    let mut phrase = 0usize;
    for (k, &(bars, mood)) in order.iter().enumerate() {
        let last = k + 1 == order.len();
        for b in 0..bars {
            let at = (bar0 + b) * B;
            let i = (phrase + b as usize) % 8;
            let major = mood.major() || (last && b + 1 == bars);
            let chord = chord(major, i);
            let rise = (b as f32 + 1.0) / bars as f32;
            let [r, third, fifth] = chord;
            // Strings: the chord, open-voiced, a bar long, swelling.
            let loud = match mood {
                Mood::Dawn => 0.35,
                Mood::Elegy | Mood::Requiem | Mood::Morning => 0.5,
                Mood::Clock | Mood::Lament => 0.3,
                _ => 0.65,
            } + 0.15 * rise;
            for pitch in [r + 12.0, fifth + 12.0, third + 24.0, r + 24.0] {
                p.strings.push(n(at, B, pitch, loud));
            }
            // The low pedal.
            p.low.push(n(at, B, r - 12.0, if mood == Mood::Lament { 0.4 } else { 0.7 }));
            // The clock's tick under everything but the lament.
            if tick && mood != Mood::Lament {
                for beat in 0..4u32 {
                    let loud = if mood == Mood::Clock { 0.75 } else { 0.35 };
                    p.tick.push(drum(at + beat * T, if beat % 2 == 0 { "cl" } else { "h" }, loud));
                }
            }
            match mood {
                Mood::Clock => {
                    p.bell.push(n(at, B, r + 36.0, 0.35));
                    if b + 1 == bars {
                        for s in 0..16u32 {
                            p.timp.push(n(at + s * B / 16, B / 16, 38.0, 0.15 + 0.5 * s as f32 / 16.0));
                        }
                    }
                }
                Mood::Lament => {
                    for pitch in [r + 12.0, third + 12.0, fifth + 12.0] {
                        p.choir.push(n(at, B, pitch, 0.35));
                    }
                    if b % 2 == 0
                        && let Some(bar) = THEME.get((i / 2) % 8)
                        && let Some(&(pitch, _)) = bar.first()
                    {
                        p.horn.push(n(at, 2 * B, pitch - 12.0, 0.45));
                    }
                }
                Mood::Morning => {
                    if let Some(bar) = THEME_MAJOR.get(i) {
                        let mut t = 0;
                        for &(pitch, beats) in bar.iter() {
                            let len = (beats * T as f32) as u32;
                            p.horn.push(n(at + t, len, pitch - 12.0, 0.55));
                            p.strings.push(n(at + t, len, pitch, 0.4));
                            t += len;
                        }
                    }
                    if b == 0 || b + 1 == bars {
                        p.bell.push(n(at, B, r + 36.0, 0.4));
                    }
                }
                Mood::Dawn => {
                    p.choir.push(n(at, B, r + 12.0, 0.4 + 0.3 * rise));
                    p.choir.push(n(at, B, fifth + 12.0, 0.35 + 0.3 * rise));
                    // A timpani roll building to the next scene.
                    let strokes = 8 + 8 * (b + 1 == bars) as u32;
                    for s in 0..strokes {
                        let step = B / strokes;
                        p.timp.push(n(at + s * step, step, 38.0, 0.2 + 0.6 * rise * s as f32 / strokes as f32));
                    }
                }
                Mood::Elegy => {
                    if let Some(bar) = THEME.get(i) {
                        let mut t = 0;
                        for &(pitch, beats) in bar.iter() {
                            let len = (beats * T as f32) as u32;
                            p.horn.push(n(at + t, len, pitch - 12.0, 0.6));
                            t += len;
                        }
                    }
                }
                Mood::March | Mood::Battle | Mood::Triumph => {
                    let theme = if mood == Mood::Triumph { THEME_MAJOR } else { THEME };
                    if let Some(bar) = theme.get(i) {
                        let mut t = 0;
                        for &(pitch, beats) in bar.iter() {
                            let len = (beats * T as f32) as u32;
                            p.brass.push(n(at + t, len, pitch - 12.0, 0.75));
                            p.horn.push(n(at + t, len, pitch - 12.0 - 5.0 * (mood == Mood::Battle) as u32 as f32, 0.55));
                            t += len;
                        }
                    }
                    // Drums: a march's snare and bass drum; in battle the
                    // timpani hammer eighths on the root and fifth.
                    for beat in 0..4u32 {
                        let at = at + beat * T;
                        p.kit.push(drum(at, "k", if beat % 2 == 0 { 0.8 } else { 0.5 }));
                        if beat % 2 == 1 {
                            p.kit.push(drum(at, "s", 0.7));
                        }
                        if beat == 3 && mood != Mood::Triumph {
                            for s in 1..4u32 {
                                p.kit.push(drum(at + s * T / 4, "s", 0.35 + 0.1 * s as f32));
                            }
                        }
                    }
                    if mood == Mood::Battle {
                        for e in 0..8u32 {
                            let pitch = if e % 4 == 3 { 45.0 } else { 38.0 };
                            p.timp.push(n(at + e * T / 2, T / 2, pitch, 0.55 + 0.3 * (e % 2 == 0) as u32 as f32));
                        }
                        // Brass stabs on the off-beats.
                        for pitch in [r + 12.0, third + 12.0, fifth + 12.0] {
                            p.brass.push(n(at + T + T / 2, T / 2, pitch, 0.7));
                            p.brass.push(n(at + 3 * T + T / 2, T / 2, pitch, 0.7));
                        }
                    }
                    if mood == Mood::Triumph {
                        p.kit.push(drum(at, "cr", 0.6));
                        for (s, pitch) in [r + 36.0, fifth + 36.0, third + 36.0, r + 48.0].iter().enumerate() {
                            p.bell.push(n(at + s as u32 * T, T, *pitch, 0.4));
                        }
                    }
                }
                Mood::Requiem => {
                    for pitch in [r + 12.0, third + 12.0, fifth + 12.0, r + 24.0] {
                        p.choir.push(n(at, B, pitch, 0.5 + 0.2 * rise));
                    }
                    if b % 2 == 0 {
                        p.timp.push(n(at, T * 2, 38.0, 0.4));
                    }
                }
            }
            if b == 0 && k > 0 && !matches!(mood, Mood::Lament | Mood::Clock | Mood::Morning) {
                p.kit.push(drum(at, "cr", 0.5));
                p.timp.push(n(at, T, 38.0, 0.8));
            }
        }
        bar0 += bars;
        phrase += bars as usize;
    }
    let mut notes = [p.tick, p.strings, p.low, p.horn, p.brass, p.choir, p.timp, p.kit, p.bell].into_iter();
    build_sheet(BPM, PLAIN, &SEATS, |_| notes.next().unwrap_or_default())
}

/// Starts the score on `out`; what it returns keeps it playing.
pub fn play(out: &synth::play::Out, order: &[(u32, Mood)], tick: bool) -> Box<dyn std::any::Any> {
    match sheet(order, tick).song(dsp::SR as u32).and_then(|song| start(&song, 0)) {
        Ok((_, engine)) => Box::new(out.music(engine)),
        Err(e) => {
            eprintln!("ww2demo: no score: {e}");
            Box::new(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_score_renders_loud_and_finite() {
        let order = [(2, Mood::Clock), (2, Mood::Battle), (2, Mood::Lament), (2, Mood::Morning)];
        let song = sheet(&order, true).song(dsp::SR as u32).unwrap_or_else(|e| panic!("{e}"));
        let (_, mut seq) = start(&song, 0).unwrap_or_else(|e| panic!("{e}"));
        let mut buf = vec![0.0f32; 2 * 4410];
        let mut peaks = vec![];
        for _ in 0..(8.0 * BAR_SECONDS * 10.0) as usize {
            buf.fill(0.0);
            synth::play::Render::render(&mut seq, &mut buf);
            assert!(buf.iter().all(|s| s.is_finite()));
            peaks.push(buf.iter().fold(0.0f32, |m, s| m.max(s.abs())));
        }
        let quarter = peaks.len() / 4;
        for (i, part) in peaks.chunks(quarter).take(4).enumerate() {
            let p = part.iter().fold(0.0f32, |m, s| m.max(*s));
            eprintln!("mood {i}: peak {p:.3}");
            assert!(p > 0.02, "mood {i} silent");
        }
    }
}
