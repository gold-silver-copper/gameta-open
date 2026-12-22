//! Shared rhythmic, harmonic, breath-cut, and song-building helpers for demoscene scores.

use engine::music::{BAR, S16, T, hit, pitch};
use synth::score::{self as song, Note, Song};

/// Emit drum hits of `kind` at each 16th-note step in `steps` within bar starting at `b0`.
pub fn hit_steps(out: &mut Vec<Note>, b0: u32, steps: &[u32], kind: &str, loud: f32) {
    for &i in steps {
        out.extend(hit(b0 + i * S16, kind, loud));
    }
}

/// Clap + layered snare on beats 2 and 4 (16th steps 4 and 12).
pub fn clap_snare(snare: &mut Vec<Note>, b0: u32, snare_loud: f32) {
    for i in [4, 12] {
        snare.extend(hit(b0 + i * S16, "cl", 0.85));
        snare.extend(hit(b0 + i * S16, "s", snare_loud));
    }
}

/// Classic syncopated acoustic breakbeat pattern (kick + snare + ghosts).
pub fn breakbeat(kick: &mut Vec<Note>, snare: &mut Vec<Note>, b0: u32) {
    hit_steps(kick, b0, &[0, 10], "ak", 1.0);
    kick.extend(hit(b0 + 7 * S16, "ak", 0.7));
    hit_steps(snare, b0, &[4, 12], "as", 0.95);
    hit_steps(snare, b0, &[6, 9, 15], "ag", 0.45);
}

/// Crash cymbal + sub boom on the downbeat.
pub fn crash_boom(perc: &mut Vec<Note>, b0: u32, boom_loud: f32) {
    perc.extend(hit(b0, "cr", 0.9));
    perc.extend(hit(b0, "boom", boom_loud));
}

/// Four-sixteenth descending tom fill on beat 4 (steps 12..=15).
pub fn toms_fill(perc: &mut Vec<Note>, b0: u32) {
    for (i, w) in [(12, "t1"), (13, "t1"), (14, "t2"), (15, "t3")] {
        perc.extend(hit(b0 + i * S16, w, 0.8));
    }
}

/// Tightening 16th-to-32nd snare roll swelling from `lo` to `lo + span` across a bar.
pub fn snare_roll(snare: &mut Vec<Note>, b0: u32, lo: f32, span: f32) {
    for i in 0..16u32 {
        let loud = lo + span * i as f32 / 15.0;
        let at = b0 + i * S16;
        snare.extend(hit(at, "s", loud));
        if i >= 8 {
            snare.extend(hit(at + S16 / 2, "s", loud * 0.9));
        }
    }
}

/// Standard 16th-note hi-hat groove with optional open hats on off-beats (`i % 4 == 2`).
pub fn hats_16(out: &mut Vec<Note>, b0: u32, open: bool, even_loud: f32, odd_loud: f32) {
    for i in 0..16u32 {
        let is_open = open && i % 4 == 2;
        let loud = if is_open {
            0.6
        } else if i % 2 == 0 {
            even_loud
        } else {
            odd_loud
        };
        out.extend(hit(b0 + i * S16, if is_open { "o" } else { "h" }, loud));
    }
}

/// Syncopated 808 sub-bass groove over `root` (beats 0, 6, 10 +oct, 14).
pub fn sub_groove(out: &mut Vec<Note>, b0: u32, root: i32) {
    out.push(pitch(b0, 6 * S16, root, 0.95));
    for i in [6u32, 10, 14] {
        let oct = if i == 10 { 12 } else { 0 };
        out.push(pitch(b0 + i * S16, 2 * S16, root + oct, 0.75));
    }
}

/// Off-beat reese bass stabs an octave above `root`.
pub fn offbeat_reese(out: &mut Vec<Note>, b0: u32, root: i32) {
    for i in [2u32, 6, 10, 14] {
        out.push(pitch(b0 + i * S16, 2 * S16, root + 12, 0.8));
    }
}

/// Emit all tones of `voicing` shifted by `shift` semitones across `dur`.
pub fn chord_voicing(out: &mut Vec<Note>, b0: u32, dur: u32, voicing: &[i32], shift: i32, loud: f32) {
    for &n in voicing {
        out.push(pitch(b0, dur, n + shift, loud));
    }
}

/// Silence the final beat `[bar*BAR + 3*T, (bar+1)*BAR)` across `parts`, trimming held notes.
pub fn cut_breath<'a>(parts: impl IntoIterator<Item = &'a mut Vec<Note>>, bar: u32) {
    let (lo, hi) = (bar * BAR + 3 * T, (bar + 1) * BAR);
    for part in parts {
        part.retain(|n| n.at < lo || n.at >= hi);
        for n in part.iter_mut() {
            if n.at < lo && n.at + n.len > lo {
                n.len = lo - n.at;
            }
        }
    }
}

/// Assemble a `Song` with standard bus settings and bar chord slots.
pub fn build_song(
    bpm: f32,
    bars: u32,
    lofi: f32,
    echo: f32,
    level: f32,
    tracks: Vec<song::Track>,
) -> Song {
    Song {
        bpm,
        bus: song::Bus { lofi, echo, level },
        chords: vec![0; bars as usize],
        tracks,
        ..Song::default()
    }
}
