//! Original Carpatho-Rusyn folk score for RUSHNYK (120 BPM, 96 bars = 192 s / 3:12).
//!
//! Contrasts lively syncopated Carpathian *kolomyika* dances (2/4–4/4 phrasing
//! with offbeat *skochky* accompaniment, flying fiddle ornaments, hammered-dulcimer
//! *kanun* tremolos, and *tapan*/*bodhran* percussion) against lyrical *dumka*
//! interludes in D Dorian, Carpathian Lydian-minor (raised 4th G#), and a luminous
//! D Major sunset resolution.

use engine::music::{Parts as NoteMap, Score, TrackSpec, build_song, envelope, onsets, stroke};
use synth::score as song;
use synth::score::seq as mixer;
use synth::score::{Note, Song, Sound};
use std::sync::OnceLock;

pub const BPM: f32 = 120.0;
/// Total length in 4/4 bars (paired 2/4 kolomyika measures).
pub const BARS: f64 = 96.0;
/// Seconds per bar at 120 BPM.
pub const BAR_SECONDS: f64 = 2.0;

/// Scene start bars (synchronized with `timeline::SCENES`).
pub const S1_BAR: f64 = 0.0;  // 0:00 — Homespun Linen (Polotno)
pub const S2_BAR: f64 = 18.0; // 0:36 — Wallpaper Symmetries (Vyshyvanka)
pub const S3_BAR: f64 = 38.0; // 1:16 — Derevo Zhyttia (Tree of Life)
pub const S4_BAR: f64 = 58.0; // 1:56 — Kylym Loom (Kylym)
pub const S5_BAR: f64 = 78.0; // 2:36 — The Ritual Cloth (Obereh)

// ---------------------------------------------------------------- tracks

const BASS: u64 = 1;
const CELLO: u64 = 2;
const VIOLA: u64 = 3;
const VIOLIN: u64 = 4;
const FIDDLE: u64 = 5;
const STRINGS: u64 = 6;
const KANUN: u64 = 7;
const ACCORDION: u64 = 8;
const BANSURI: u64 = 9;
const CHOIR: u64 = 10;
const BELL: u64 = 11;
const TBELL: u64 = 12;
const TAPAN: u64 = 13;
const BODHRAN: u64 = 14;

/// 14 authentic acoustic/folk tracks: `(id, name, instrument, pan, room, level, mono)`.
pub const TRACKS: [TrackSpec; 14] = [
    (BASS, "upright bass", "upright", -0.08, 0.35, 0.44, true),
    (CELLO, "cello drone", "cello", -0.22, 0.55, 0.36, false),
    (VIOLA, "viola", "viola", 0.18, 0.55, 0.34, false),
    (VIOLIN, "violin", "violin", -0.14, 0.62, 0.38, false),
    (FIDDLE, "fiddle", "fiddle", 0.10, 0.48, 0.42, false),
    (STRINGS, "strings", "strings", 0.0, 0.72, 0.32, false),
    (KANUN, "kanun", "kanun", 0.28, 0.52, 0.36, false),
    (ACCORDION, "bayan reed", "harmonica", -0.26, 0.45, 0.30, false),
    (BANSURI, "sopilka flute", "bansuri", 0.06, 0.65, 0.38, true),
    (CHOIR, "choir", "choir", 0.0, 0.78, 0.30, false),
    (BELL, "bell", "bell", 0.36, 0.72, 0.24, false),
    (TBELL, "temple bell", "temple bell", -0.34, 0.78, 0.30, false),
    (TAPAN, "tapan", "tapan", -0.05, 0.42, 0.44, false),
    (BODHRAN, "bodhran", "bodhran", 0.12, 0.36, 0.44, false),
];

// ---------------------------------------------------------------- scales

/// D Dorian: D E F G A B C
const DORIAN: [f32; 7] = [0.0, 2.0, 3.0, 5.0, 7.0, 9.0, 10.0];
/// Carpathian / Hutsul Lydian-minor (raised 4th G#, major 6th B): D E F G# A B C
const CARPATHIAN: [f32; 7] = [0.0, 2.0, 3.0, 6.0, 7.0, 9.0, 10.0];
/// D Major (luminous finale resolution): D E F# G A B C#
const MAJOR: [f32; 7] = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0];

#[derive(Clone, Copy)]
enum Mode {
    Dorian,
    Carpathian,
    Major,
}

/// MIDI pitch for scale degree `d` (7 = one octave) in `mode`, with D2 = 38 at `octave = 0`.
fn deg(mode: Mode, d: i32, octave: i32) -> f32 {
    let scale = match mode {
        Mode::Dorian => &DORIAN,
        Mode::Carpathian => &CARPATHIAN,
        Mode::Major => &MAJOR,
    };
    let oct = d.div_euclid(7) + octave;
    let step = scale.get(d.rem_euclid(7) as usize).copied().unwrap_or(0.0);
    38.0 + 12.0 * oct as f32 + step
}

#[derive(Clone, Default)]
struct Parts(NoteMap);

impl Parts {
    fn tone(&mut self, id: u64, beat: f64, len: f64, midi: f32, loud: f32) {
        self.0.tone_human(id, beat, len, midi, loud);
    }

    fn hit(&mut self, id: u64, beat: f64, sound: Option<Sound>, loud: f32) {
        self.0.hit(id, beat, 0.4, sound, loud);
    }

    fn of(&self, id: u64) -> &[Note] {
        self.0.of(id)
    }
}

struct Drums {
    tapan_boom: Option<Sound>,
    tapan_switch: Option<Sound>,
    bodhran_bom: Option<Sound>,
    bodhran_tap: Option<Sound>,
    bodhran_rim: Option<Sound>,
}

impl Drums {
    fn load() -> Drums {
        Drums {
            tapan_boom: stroke("tapan", "boom"),
            tapan_switch: stroke("tapan", "switch"),
            bodhran_bom: stroke("bodhran", "bodhran"),
            bodhran_tap: stroke("bodhran", "bodhran tap"),
            bodhran_rim: stroke("bodhran", "bodhran rim"),
        }
    }
}

/// Act I (Bars 0..18): *POLOTNO* — intimate *dumka* opening in D Dorian.
/// Warm cello fifth drone, wooden flute (*bansuri*) weaving melody, hammered *kanun*
/// arpeggios, and gentle *bodhran* stitch-needle pulse building toward the dance.
fn compose_linen(p: &mut Parts, d: &Drums) {
    // Open fifth cello drone (D2-A2) breathing every 2 bars
    for bar in (0..18).step_by(2) {
        let b = f64::from(bar) * 4.0;
        let swell = if bar < 4 { 0.42 } else { 0.56 };
        p.tone(CELLO, b, 7.6, deg(Mode::Dorian, 0, 0), swell);
        p.tone(CELLO, b + 0.04, 7.5, deg(Mode::Dorian, 4, 0), swell * 0.72);
        if bar >= 6 {
            p.tone(BASS, b, 3.8, deg(Mode::Dorian, 0, 0), 0.48);
            p.tone(BASS, b + 4.0, 3.8, deg(Mode::Dorian, if bar % 4 == 2 { 6 } else { 4 }, -1), 0.42);
        }
    }

    // Hammered *kanun* (tsymbaly) arpeggiated linen warp-and-weft shuttle pattern
    let arp: [i32; 8] = [0, 4, 7, 9, 11, 9, 7, 4];
    for bar in 0..18 {
        let b = f64::from(bar) * 4.0;
        let shift = match bar % 8 {
            4 | 5 => 2, // F major color
            6 => -1,    // C major cadence
            _ => 0,
        };
        let vel = if bar < 2 { 0.36 } else { 0.48 };
        for (i, &deg_off) in arp.iter().enumerate() {
            let at = b + i as f64 * 0.5;
            if bar == 0 && i < 2 {
                continue;
            }
            p.tone(KANUN, at, 0.75, deg(Mode::Dorian, deg_off + shift, 2), vel * if i % 2 == 0 { 1.0 } else { 0.78 });
        }
    }

    // Wooden shepherd flute (*bansuri*) lyrical *dumka* melody (bars 2..18)
    // Phrases of 4 bars: plaintive rising fifth, ornamental turn, sighing Dorian descent
    let phrase_a: [(f64, f64, i32, f32); 12] = [
        (0.0, 1.5, 4, 0.62),
        (1.5, 0.5, 5, 0.54),
        (2.0, 1.0, 6, 0.60),
        (3.0, 1.0, 7, 0.66),
        (4.0, 1.5, 9, 0.68),
        (5.5, 0.5, 8, 0.56),
        (6.0, 1.5, 7, 0.62),
        (7.5, 0.5, 6, 0.52),
        (8.0, 1.5, 5, 0.60),
        (9.5, 0.5, 4, 0.54),
        (10.0, 2.0, 2, 0.58),
        (12.0, 3.6, 0, 0.64),
    ];
    for &start_bar in &[2, 10] {
        let base = f64::from(start_bar) * 4.0;
        for &(off, len, deg_i, vel) in &phrase_a {
            p.tone(BANSURI, base + off, len * 0.94, deg(Mode::Dorian, deg_i, 2), vel);
        }
    }

    // Warm viola inner counter-voice entering at bar 6
    for bar in 6..18 {
        let b = f64::from(bar) * 4.0;
        let deg_v = match bar % 4 {
            0 => 2,
            1 => 4,
            2 => 5,
            _ => 4,
        };
        p.tone(VIOLA, b, 3.7, deg(Mode::Dorian, deg_v, 1), 0.44);
    }

    // Bodhran weaving pulse: soft heartbeat from bar 1, building to brisk needle clicks by bar 14
    for bar in 1..18 {
        let b = f64::from(bar) * 4.0;
        let intensity = ((f64::from(bar) / 16.0).clamp(0.35, 1.0)) as f32;
        p.hit(BODHRAN, b, d.bodhran_bom, 0.55 * intensity);
        p.hit(BODHRAN, b + 1.5, d.bodhran_tap, 0.34 * intensity);
        p.hit(BODHRAN, b + 2.0, d.bodhran_bom, 0.45 * intensity);
        p.hit(BODHRAN, b + 3.0, d.bodhran_rim, 0.38 * intensity);
        if bar >= 10 {
            p.hit(BODHRAN, b + 3.5, d.bodhran_tap, 0.36 * intensity);
        }
        if bar >= 14 {
            p.hit(TAPAN, b, d.tapan_boom, 0.52);
            p.hit(TAPAN, b + 2.0, d.tapan_switch, 0.44);
            p.hit(TAPAN, b + 3.5, d.tapan_switch, 0.38);
        }
    }

    // Delicate bell shimmer marking the RUSHNYK title crest (bar 4) and scene transition (bar 16)
    p.tone(TBELL, 4.0 * 4.0, 5.0, deg(Mode::Dorian, 7, 2), 0.46);
    p.tone(BELL, 16.0 * 4.0, 3.0, deg(Mode::Dorian, 11, 2), 0.38);
}

/// Act II (Bars 18..38): *VYSHYVANKA* — spirited Carpatho-Rusyn *Kolomyika*!
/// Syncopated 2/4–4/4 fiddle melodies, offbeat accordion *skochky* chords, driving tapan
/// & bodhran, pivoting from D Dorian (p2mm, bars 18..26) into Carpathian raised-4th minor
/// (cmm & p4m, bars 26..38).
fn compose_kolomyika(p: &mut Parts, d: &Drums, start_bar: i32, end_bar: i32, climax: bool) {
    // Classic Kolomyika 2-bar (8-beat) dance motif: 4+4+6 rhythmic cadence
    // Each entry: (beat_offset, len_beats, scale_degree, velocity)
    let motif_a: [(f64, f64, i32, f32); 14] = [
        (0.0, 0.45, 7, 0.74),
        (0.5, 0.45, 9, 0.66),
        (1.0, 0.45, 10, 0.72),
        (1.5, 0.45, 9, 0.64),
        (2.0, 0.45, 7, 0.72),
        (2.5, 0.45, 6, 0.64),
        (3.0, 0.90, 4, 0.76),
        (4.0, 0.45, 5, 0.70),
        (4.5, 0.45, 6, 0.64),
        (5.0, 0.45, 7, 0.74),
        (5.5, 0.45, 5, 0.62),
        (6.0, 0.45, 4, 0.70),
        (6.5, 0.45, 2, 0.64),
        (7.0, 0.90, 0, 0.78),
    ];
    let motif_b: [(f64, f64, i32, f32); 14] = [
        (0.0, 0.45, 4, 0.72),
        (0.5, 0.45, 7, 0.68),
        (1.0, 0.45, 9, 0.76),
        (1.5, 0.45, 11, 0.72),
        (2.0, 0.45, 10, 0.74),
        (2.5, 0.45, 9, 0.66),
        (3.0, 0.90, 7, 0.78),
        (4.0, 0.45, 9, 0.72),
        (4.5, 0.45, 7, 0.66),
        (5.0, 0.45, 6, 0.72),
        (5.5, 0.45, 4, 0.66),
        (6.0, 0.45, 3, 0.74),
        (6.5, 0.45, 2, 0.68),
        (7.0, 0.90, 0, 0.80),
    ];

    let chord_roots: [i32; 4] = [0, 2, -1, 0]; // D, F, C, D

    for bar in start_bar..end_bar {
        let rel = bar - start_bar;
        let b = f64::from(bar) * 4.0;
        let mode = if climax || rel >= 8 {
            Mode::Carpathian
        } else {
            Mode::Dorian
        };
        let root = chord_roots
            .get((rel / 2) as usize % chord_roots.len())
            .copied()
            .unwrap_or(0);
        let energy = if climax { 1.0 } else { 0.86 };

        // 1. Bouncing Carpathian *double bass* on beats 1 & 3 (root - fifth)
        p.tone(BASS, b, 0.85, deg(mode, root, 0), 0.68 * energy);
        p.tone(BASS, b + 2.0, 0.85, deg(mode, root + 4, 0), 0.62 * energy);

        // 2. Accordion offbeat *skochky* (oom-PAH-oom-PAH) on beats 2 & 4
        for &off in &[1.0, 3.0] {
            p.tone(ACCORDION, b + off, 0.52, deg(mode, root, 1), 0.48 * energy);
            p.tone(ACCORDION, b + off, 0.52, deg(mode, root + 2, 1), 0.42 * energy);
            p.tone(ACCORDION, b + off, 0.52, deg(mode, root + 4, 1), 0.44 * energy);
        }

        // 3. Viola percussive rhythmic chop reinforcing the accordion
        for &off in &[1.0, 3.0] {
            p.tone(VIOLA, b + off, 0.42, deg(mode, root + 4, 1), 0.44 * energy);
        }

        // 4. Driving *tapan* + *bodhran* Carpathian dance groove
        p.hit(TAPAN, b, d.tapan_boom, 0.72 * energy);
        p.hit(TAPAN, b + 1.0, d.tapan_switch, 0.56 * energy);
        p.hit(TAPAN, b + 2.0, d.tapan_boom, 0.66 * energy);
        p.hit(TAPAN, b + 2.5, d.tapan_boom, 0.44 * energy);
        p.hit(TAPAN, b + 3.0, d.tapan_switch, 0.62 * energy);
        if rel % 2 == 1 {
            p.hit(TAPAN, b + 3.5, d.tapan_switch, 0.52 * energy);
        }

        p.hit(BODHRAN, b, d.bodhran_bom, 0.52 * energy);
        p.hit(BODHRAN, b + 0.5, d.bodhran_tap, 0.36 * energy);
        p.hit(BODHRAN, b + 1.5, d.bodhran_rim, 0.42 * energy);
        p.hit(BODHRAN, b + 2.0, d.bodhran_bom, 0.48 * energy);
        p.hit(BODHRAN, b + 3.5, d.bodhran_rim, 0.44 * energy);

        // 5. Sparkling *kanun* (tsymbaly) 16th-feel shuttle embroidery arpeggio
        let kanun_pat: [i32; 8] = [0, 4, 7, 4, 2, 4, 7, 9];
        for (i, &k) in kanun_pat.iter().enumerate() {
            let at = b + i as f64 * 0.5;
            p.tone(KANUN, at, 0.45, deg(mode, root + k, 2), (0.42 + if i % 4 == 0 { 0.12 } else { 0.0 }) * energy);
        }

        // 6. Flying *fiddle* melody on every 2-bar kolomyika phrase
        if rel % 2 == 0 && bar + 1 < end_bar {
            let motif = if (rel / 2) % 2 == 0 { &motif_a } else { &motif_b };
            let oct_lift = if climax && (rel % 8 >= 4) { 1 } else { 0 };
            for &(off, len, dg, vel) in motif {
                p.tone(FIDDLE, b + off, len, deg(mode, dg, 2 + oct_lift), vel * energy);
            }
            // In climax (Scene 4 Kylym Loom), bansuri & solo violin join in call-and-response!
            if climax && (rel % 4 == 2) {
                for &(off, len, dg, vel) in motif.iter().take(7) {
                    p.tone(BANSURI, b + off, len * 1.1, deg(mode, dg + 2, 2), vel * 0.62);
                }
            }
            if climax && (rel % 4 == 0) {
                p.tone(STRINGS, b, 7.6, deg(mode, root, 1), 0.36);
                p.tone(STRINGS, b, 7.6, deg(mode, root + 4, 1), 0.34);
            }
        }

        // Phrase marker chime on every 4 bars
        if rel % 4 == 0 {
            p.tone(BELL, b, 2.5, deg(mode, 7, 3), 0.36 * energy);
        }
    }
}

/// Act III (Bars 38..58): *DEREVO ZHYTTIA* — Ceremonial Tree of Life *dumka* in three rising tiers:
/// - Bars 38..44: Earthen *Vazon* roots (deep cello, bass, resonant temple bell, choir drone)
/// - Bars 44..52: Blossoming Trunk & Songbirds (solo violin + solo viola paired bird-duet)
/// - Bars 52..58: Radiant Solar Crown (soaring choir, warm strings, sparkling bell & kanun halo)
fn compose_tree_of_life(p: &mut Parts, d: &Drums) {
    // Deep ceremonial pedal foundation
    for bar in (38..58).step_by(2) {
        let b = f64::from(bar) * 4.0;
        let tier = if bar < 44 { 0 } else if bar < 52 { 1 } else { 2 };
        let root = match (bar - 38) / 2 {
            0 | 1 => 0,  // D
            2 => 2,      // F
            3 => 3,      // G
            4 => 4,      // A
            5 => 2,      // F
            6 => 3,      // G
            7 | 8 => 4,  // A (soaring solar crown)
            _ => 0,      // D home
        };
        let mode = if tier == 2 { Mode::Major } else { Mode::Dorian };

        p.tone(BASS, b, 7.6, deg(mode, root, 0), 0.56);
        p.tone(CELLO, b, 7.6, deg(mode, root, 0), 0.52);
        p.tone(CELLO, b + 0.06, 7.5, deg(mode, root + 4, 0), 0.44);

        // Sacred Carpathian polyphonic *choir* unfolding from root fifths into radiant triads
        let choir_vel = match tier {
            0 => 0.38,
            1 => 0.48,
            _ => 0.60,
        };
        p.tone(CHOIR, b, 7.8, deg(mode, root, 1), choir_vel);
        p.tone(CHOIR, b, 7.8, deg(mode, root + 4, 1), choir_vel * 0.88);
        if tier >= 1 {
            p.tone(CHOIR, b, 7.8, deg(mode, root + 2, 2), choir_vel * 0.78);
        }
        if tier == 2 {
            p.tone(STRINGS, b, 7.8, deg(mode, root + 7, 1), 0.50);
            p.tone(STRINGS, b, 7.8, deg(mode, root + 9, 1), 0.44);
        }

        // Ceremonial temple bell on tier transitions
        if bar == 38 || bar == 44 || bar == 52 {
            p.tone(TBELL, b, 6.0, deg(mode, root + 7, 2), 0.54);
        }
    }

    // Tier 2 (bars 42..56): Mirrored Songbird Duet (*solo violin* & *solo viola*)
    let bird_vln: [(f64, f64, i32, f32); 10] = [
        (0.0, 1.5, 7, 0.62),
        (1.5, 0.5, 8, 0.55),
        (2.0, 1.0, 9, 0.64),
        (3.0, 1.0, 11, 0.68),
        (4.0, 2.0, 10, 0.62),
        (6.0, 1.0, 9, 0.58),
        (7.0, 1.0, 7, 0.56),
        (8.0, 1.5, 9, 0.64),
        (9.5, 0.5, 7, 0.56),
        (10.0, 2.0, 4, 0.60),
    ];
    let bird_vla: [(f64, f64, i32, f32); 10] = [
        (1.0, 1.5, 4, 0.52),
        (2.5, 0.5, 5, 0.48),
        (3.0, 1.0, 6, 0.54),
        (4.0, 1.5, 7, 0.58),
        (5.5, 0.5, 6, 0.50),
        (6.0, 2.0, 5, 0.54),
        (8.0, 1.0, 4, 0.52),
        (9.0, 1.0, 5, 0.50),
        (10.0, 1.0, 4, 0.52),
        (11.0, 1.0, 2, 0.48),
    ];
    for &(start, mode) in &[(42, Mode::Dorian), (50, Mode::Major)] {
        let base = f64::from(start) * 4.0;
        for &(off, len, dg, vel) in &bird_vln {
            p.tone(VIOLIN, base + off, len * 0.94, deg(mode, dg, 2), vel);
        }
        for &(off, len, dg, vel) in &bird_vla {
            p.tone(VIOLA, base + off, len * 0.94, deg(mode, dg, 1), vel);
        }
    }

    // Gentle ascending *kanun* & *bell* halo + stately *tapan* heartbeat
    for bar in 38..58 {
        let b = f64::from(bar) * 4.0;
        let mode = if bar >= 52 { Mode::Major } else { Mode::Dorian };
        p.hit(TAPAN, b, d.tapan_boom, 0.42);
        if bar >= 46 {
            p.hit(BODHRAN, b + 2.0, d.bodhran_tap, 0.34);
        }
        for step in 0..4 {
            let deg_k = match step {
                0 => 0,
                1 => 4,
                2 => 7,
                _ => 9,
            };
            p.tone(KANUN, b + f64::from(step), 1.4, deg(mode, deg_k, 2), 0.36);
        }
        if bar >= 52 {
            p.tone(BELL, b + 1.0, 2.4, deg(Mode::Major, 7 + (bar % 4) * 2, 3), 0.34);
        }
    }
}

/// Act V (Bars 78..96): *THE RITUAL CLOTH* — Golden-hour panoramic twilight finale.
/// Warm lush strings, Carpathian choir, lyrical solo violin & bansuri recapitulation
/// resolving from D Dorian into luminous D Major, fading gently over the final 3 bars.
fn compose_finale(p: &mut Parts, d: &Drums) {
    for bar in (78..94).step_by(2) {
        let b = f64::from(bar) * 4.0;
        let idx = (bar - 78) / 2;
        // Resolution to luminous D Major on bar 86!
        let mode = if bar >= 86 { Mode::Major } else { Mode::Dorian };
        let root = match idx {
            0 => 0, // D
            1 => 2, // F
            2 => 3, // G
            3 => 4, // A
            4 => 0, // D Major bloom!
            5 => 3, // G
            6 => 4, // A
            _ => 0, // D final cadence
        };
        let fade = if bar >= 92 { 0.62 } else { 1.0 };

        p.tone(BASS, b, 7.6, deg(mode, root, 0), 0.50 * fade);
        p.tone(CELLO, b, 7.6, deg(mode, root, 0), 0.46 * fade);
        p.tone(CELLO, b, 7.6, deg(mode, root + 4, 0), 0.40 * fade);

        p.tone(STRINGS, b, 7.8, deg(mode, root, 1), 0.48 * fade);
        p.tone(STRINGS, b, 7.8, deg(mode, root + 2, 1), 0.42 * fade);
        p.tone(STRINGS, b, 7.8, deg(mode, root + 4, 1), 0.46 * fade);
        p.tone(STRINGS, b, 7.8, deg(mode, root + 7, 1), 0.38 * fade);

        p.tone(CHOIR, b, 7.8, deg(mode, root + 4, 1), 0.42 * fade);
        p.tone(CHOIR, b, 7.8, deg(mode, root + 7, 1), 0.36 * fade);
    }

    // Soaring golden-hour solo violin recapitulation of the opening *dumka* theme
    let theme: [(f64, f64, i32, f32); 12] = [
        (0.0, 2.0, 4, 0.64),
        (2.0, 1.0, 5, 0.56),
        (3.0, 1.0, 6, 0.60),
        (4.0, 2.0, 7, 0.68),
        (6.0, 2.0, 9, 0.70),
        (8.0, 2.0, 7, 0.64),
        (10.0, 2.0, 5, 0.58),
        (12.0, 2.0, 4, 0.62),
        (14.0, 2.0, 2, 0.56),
        (16.0, 4.0, 0, 0.64),
        (20.0, 4.0, 4, 0.58),
        (24.0, 6.0, 7, 0.56),
    ];
    let base = 78.0 * 4.0;
    for &(off, len, dg, vel) in &theme {
        let mode = if base + off >= 86.0 * 4.0 {
            Mode::Major
        } else {
            Mode::Dorian
        };
        p.tone(VIOLIN, base + off, len * 0.96, deg(mode, dg, 2), vel);
        if off >= 16.0 {
            // Wooden flute echoes a gentle harmony a third below as dusk falls
            p.tone(BANSURI, base + off + 0.5, len * 0.85, deg(Mode::Major, dg - 2, 2), vel * 0.62);
        }
    }

    // Golden-thread bell glints & gentle kanun twilight shimmer
    for bar in 78..94 {
        let b = f64::from(bar) * 4.0;
        let mode = if bar >= 86 { Mode::Major } else { Mode::Dorian };
        let vel = if bar >= 90 { 0.24 } else { 0.36 };
        p.tone(KANUN, b, 1.8, deg(mode, 0, 2), vel);
        p.tone(KANUN, b + 1.0, 1.8, deg(mode, 4, 2), vel * 0.9);
        p.tone(KANUN, b + 2.0, 1.8, deg(mode, 7, 2), vel);
        p.tone(KANUN, b + 3.0, 1.8, deg(mode, 9, 2), vel * 0.85);
        if bar % 2 == 0 {
            p.tone(BELL, b, 3.0, deg(mode, 7, 3), vel * 0.85);
        }
        if bar < 86 {
            p.hit(TAPAN, b, d.tapan_boom, 0.32);
        }
    }

    // Final resonant ceremonial D Major chord & temple bell ringing out into silence (bars 92..96)
    let end_b = 92.0 * 4.0;
    p.tone(TBELL, end_b, 12.0, deg(Mode::Major, 0, 2), 0.48);
    p.tone(STRINGS, end_b, 12.0, deg(Mode::Major, 0, 1), 0.42);
    p.tone(STRINGS, end_b, 12.0, deg(Mode::Major, 2, 1), 0.36);
    p.tone(STRINGS, end_b, 12.0, deg(Mode::Major, 4, 1), 0.40);
    p.tone(CHOIR, end_b, 12.0, deg(Mode::Major, 7, 1), 0.34);
}

fn parts() -> &'static Parts {
    static PARTS: OnceLock<Parts> = OnceLock::new();
    PARTS.get_or_init(|| {
        let mut p = Parts::default();
        let d = Drums::load();
        compose_linen(&mut p, &d);
        compose_kolomyika(&mut p, &d, S2_BAR as i32, S3_BAR as i32, false);
        compose_tree_of_life(&mut p, &d);
        compose_kolomyika(&mut p, &d, S4_BAR as i32, S5_BAR as i32, true);
        compose_finale(&mut p, &d);
        p
    })
}

/// Builds the full gameta `Song` for RUSHNYK.
pub fn song() -> Song {
    let p = parts();
    let bus = song::Bus {
        echo: 0.16,
        ..synth::song::Bus::default()
    };
    build_song(BPM, bus, BARS as usize, &TRACKS, |id| p.of(id).to_vec())
}

/// Cached drum onset pulse for crisp beat-locked needle stitching and tapestry thumps.
pub struct Pulse {
    pub drum: f32,
    pub fiddle: f32,
}

pub fn pulse(seconds: f64) -> Pulse {
    static DRUMS: OnceLock<Vec<f64>> = OnceLock::new();
    static FIDDLES: OnceLock<Vec<f64>> = OnceLock::new();
    let drums = DRUMS.get_or_init(|| {
        let mut v = onsets(parts().of(TAPAN), BPM);
        v.extend(onsets(parts().of(BODHRAN), BPM));
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    });
    let fiddles = FIDDLES.get_or_init(|| onsets(parts().of(FIDDLE), BPM));
    Pulse {
        drum: envelope(drums, seconds, 8.0),
        fiddle: envelope(fiddles, seconds, 6.0),
    }
}

/// The RUSHNYK soundtrack as an `engine::music::Score`.
pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        song()
    }

    fn bars(&self) -> f64 {
        BARS
    }

    fn groove(&self) -> (f64, f64) {
        // Joyful 8-bar Carpathian Kolomyika loop in Explore mode.
        (20.0, 28.0)
    }

    fn ride(&self, beat: f64, seq: &mut mixer::Seq) {
        let bar = beat / 4.0;
        // Subtle rhythmic breath on sustained pads during Kolomyika dances
        let in_dance = (S2_BAR..S3_BAR).contains(&bar) || (S4_BAR..S5_BAR).contains(&bar);
        let beat_frac = beat.fract();
        let duck = if in_dance {
            1.0 - 0.14 * (-beat_frac * 9.0).exp() as f32
        } else {
            1.0
        };
        for tr in &mut seq.tracks {
            if let Some(&(_, _, _, _, _, base, _)) = TRACKS.iter().find(|s| s.0 == tr.id) {
                let scale = match tr.id {
                    STRINGS | CHOIR | CELLO => duck,
                    _ => 1.0,
                };
                tr.strip.level = base * scale;
            }
        }
    }

    fn gain(&self, beat: f64) -> f32 {
        let bar = beat / 4.0;
        let fade_in = (beat / 1.0).clamp(0.0, 1.0);
        let fade_out = ((BARS - bar) / 3.0).clamp(0.0, 1.0);
        (fade_in * fade_out) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::{SR, T, TEMPLATE_INSTRUMENTS, peak, render_slice, rms, silent_parts};

    #[test]
    fn length_and_scene_boundaries_agree() {
        let len = engine::music::length(&Music);
        assert!((len - BARS * BAR_SECONDS).abs() < 1e-9, "len={len}");
        assert!((180.0..=210.0).contains(&len), "expected 3:00-3:30, got {len}s");
    }

    #[test]
    fn no_template_instruments_used() {
        for (_, _, inst, ..) in TRACKS {
            assert!(!TEMPLATE_INSTRUMENTS.contains(&inst), "template instrument: {inst}");
        }
    }

    #[test]
    fn every_instrument_exists_and_sounds() {
        let s = song();
        assert_eq!(s.tracks.len(), TRACKS.len(), "every instrument must resolve in catalogue");
        let quiet = silent_parts(
            &s,
            TRACKS.iter().map(|&(id, ..)| {
                (
                    id,
                    parts()
                        .of(id)
                        .first()
                        .map(|n| f64::from(n.at) / f64::from(T) - 0.02),
                )
            }),
            2.5,
            0.001,
            rms,
        );
        assert!(quiet.is_empty(), "silent tracks: {quiet:?}");
    }

    #[test]
    fn rendered_audio_is_finite_non_silent_and_unclipped() {
        // Check a representative slice from every scene for finite, non-silent, unclipped audio.
        for &(scene_bar, label) in &[
            (2.0, "linen"),
            (22.0, "vyshyvanka"),
            (46.0, "derevo_zhyttia"),
            (64.0, "kylym"),
            (84.0, "ritual_cloth"),
        ] {
            let buf = render_slice(&Music, scene_bar * BAR_SECONDS, 4.0);
            assert!(buf.iter().all(|x| x.is_finite()), "non-finite sample in {label}");
            let r = rms(&buf);
            let pk = peak(&buf);
            assert!(r > 0.015, "{label} too quiet: rms={r:.4}");
            assert!(pk < 0.96, "{label} clipping: peak={pk:.4}");
        }
        let _ = SR;
    }
}
