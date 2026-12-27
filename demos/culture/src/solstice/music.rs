//! Original modal score for SOLSTICE on gameta's instruments: 50 bars of
//! 4/4 at 60 BPM (200 s = 3:20; 10 bars / 40 s per scene).
//!
//! - Act I  (0-10, Mist & Ogham): D Dorian — bansuri, kanun, deep cello drone, soft bodhran
//! - Act II (10-20, Timber Shrine): D Dorian — flute, strings, liturgical chant ison, temple bell
//! - Act III (20-30, Solstice Chamber): D Lydian/Dorian dawn — horn, dark choir, bowl shimmer, timpani
//! - Act IV (30-40, Kintsugi Heart): D Hirajoshi (D-E-F-A-Bb) — kanun, bowl, cello, tapan forge strikes
//! - Act V  (40-50, Eclipse Sanctuary): D Aeolian -> D open fifth — full mythic ensemble & gong

use engine::music::{Parts as NoteMap, Score, build_song, envelope, stroke};
use synth::score::{Song, Sound};
use std::sync::OnceLock;

pub const BPM: f32 = 60.0;
pub const BARS: f64 = 50.0;
pub const BAR_SECONDS: f64 = 240.0 / 60.0;
pub const SCENE_BARS: f64 = 10.0;

const SUB: u64 = 1;
const CELLO: u64 = 2;
const STRINGS: u64 = 3;
const BANSURI: u64 = 4;
const FLUTE: u64 = 5;
const KANUN: u64 = 6;
const HORN: u64 = 7;
const CHANT: u64 = 8;
const DCHOIR: u64 = 9;
const BOWL: u64 = 10;
const TBELL: u64 = 11;
const GONG: u64 = 12;
const BODHRAN: u64 = 13;
const TAPAN: u64 = 14;
const TIMPANI: u64 = 15;

pub const TRACKS: [(u64, &str, &str, f32, f32, f32, bool); 15] = [
    (SUB, "sub", "subbass", 0.0, 0.0, 0.44, true),
    (CELLO, "cello", "cello", -0.18, 0.58, 0.48, false),
    (STRINGS, "strings", "strings", 0.22, 0.65, 0.42, false),
    (BANSURI, "bansuri", "bansuri", -0.26, 0.72, 0.44, false),
    (FLUTE, "flute", "flute", 0.28, 0.68, 0.40, false),
    (KANUN, "kanun", "kanun", -0.34, 0.55, 0.44, false),
    (HORN, "horn", "horn", -0.12, 0.78, 0.46, false),
    (CHANT, "chant", "chant", 0.0, 0.86, 0.42, false),
    (DCHOIR, "dark choir", "dark choir", 0.05, 0.88, 0.40, false),
    (BOWL, "bowl", "bowl", 0.32, 0.84, 0.40, false),
    (TBELL, "temple bell", "temple bell", -0.30, 0.82, 0.40, false),
    (GONG, "gong", "gong", 0.0, 0.85, 0.44, false),
    (BODHRAN, "bodhran", "bodhran", 0.14, 0.44, 0.50, false),
    (TAPAN, "tapan", "tapan", -0.06, 0.48, 0.56, false),
    (TIMPANI, "timpani", "timpani", -0.04, 0.62, 0.48, false),
];

/// Which of the 5 scenes a bar belongs to.
pub fn scene_of(bar: f64) -> usize {
    ((bar / SCENE_BARS).floor() as isize).clamp(0, 4) as usize
}

struct Hits {
    boom: Option<Sound>,
    bom: Option<Sound>,
    tap: Option<Sound>,
    rim: Option<Sound>,
}

fn hits() -> Hits {
    Hits {
        boom: stroke("tapan", "boom"),
        bom: stroke("bodhran", "boom"),
        tap: stroke("bodhran", "tap"),
        rim: stroke("bodhran", "rim"),
    }
}

fn deg(scale: &[f32; 8], idx: usize) -> f32 {
    scale.get(idx % scale.len()).copied().unwrap_or(62.0)
}

fn step_of(mel: &[usize; 10], idx: usize) -> usize {
    mel.get(idx % mel.len()).copied().unwrap_or(0)
}

fn shimmer_at(arr: &[f32; 5], idx: usize) -> f32 {
    arr.get(idx % arr.len()).copied().unwrap_or(74.0)
}

fn compose() -> NoteMap {
    let mut p = NoteMap::default();
    let h = hits();

    // Scale tables in D (MIDI D4 = 62):
    // Dorian:    D  E  F  G  A  B  C  D
    let dorian = [62.0_f32, 64.0, 65.0, 67.0, 69.0, 71.0, 72.0, 74.0];
    // Hirajoshi: D  E  F  A  Bb D  E  F
    let hira = [62.0_f32, 64.0, 65.0, 69.0, 70.0, 74.0, 76.0, 77.0];
    // Aeolian:   D  E  F  G  A  Bb C  D
    let aeol = [62.0_f32, 64.0, 65.0, 67.0, 69.0, 70.0, 72.0, 74.0];

    let mel_a = [0_usize, 2, 4, 3, 2, 1, 0, 4, 5, 4];
    let mel_b = [4_usize, 5, 7, 5, 4, 2, 3, 4, 2, 0];
    let mel_c = [0_usize, 4, 7, 6, 4, 3, 4, 5, 7, 4];
    let mel_d = [0_usize, 1, 2, 3, 4, 3, 2, 1, 3, 0];
    let mel_e = [4_usize, 5, 4, 2, 3, 2, 0, 4, 2, 0];

    for bar in 0..50usize {
        let act = bar / 10;
        let k = bar % 10;
        let at = bar as f64 * 4.0;
        let last_two = bar >= 48;

        // Deep D/A/F/G bass drone & pedal foundation.
        let bass = match (act, k % 4) {
            (0, 0 | 1) => 38.0, // D2
            (0, 2) => 43.0,     // G2
            (0, _) => 45.0,     // A2
            (1, 0 | 1) => 38.0,
            (1, 2) => 41.0,     // F2
            (1, _) => 45.0,
            (2, 0) => 38.0,
            (2, 1) => 40.0,     // E2
            (2, 2) => 45.0,
            (2, _) => 43.0,
            (3, 0 | 1) => 38.0,
            (3, 2) => 46.0,     // Bb2
            (3, _) => 45.0,
            (_, 0 | 1) => 38.0,
            (_, 2) => 46.0,
            _ => 45.0,
        };

        if !last_two {
            p.tone(SUB, at, 3.85, bass, if act >= 2 { 0.72 } else { 0.52 });
            p.tone(CELLO, at, 3.8, bass + 12.0, 0.56);
            if k % 2 == 1 {
                p.tone(CELLO, at + 2.0, 1.85, bass + 19.0, 0.44);
            }
        } else {
            // Final two bars settle cleanly on open D.
            p.tone(SUB, at, 3.9, 38.0, if bar == 48 { 0.55 } else { 0.35 });
            p.tone(CELLO, at, 3.9, 50.0, if bar == 48 { 0.50 } else { 0.34 });
        }

        // Act-specific textures & melodic calls.
        match act {
            // I: Mist & Ogham (Shan Shui + Ogham + Futhark)
            0 => {
                let m0 = step_of(&mel_a, k);
                let d0 = deg(&dorian, m0);
                let d1 = deg(&dorian, step_of(&mel_a, k + 1));
                p.tone_human(BANSURI, at + 0.5, 2.2, d0, 0.62);
                if k >= 2 {
                    p.tone_human(BANSURI, at + 2.75, 1.1, d1, 0.48);
                }
                // Kanun water ripples.
                for step in 0..4usize {
                    let note = deg(&dorian, m0 + step * 2) - 12.0;
                    p.tone_human(
                        KANUN,
                        at + step as f64,
                        0.9,
                        note,
                        0.36 + 0.04 * (step % 2) as f32,
                    );
                }
                if k == 0 || k == 5 {
                    p.tone(BOWL, at, 3.9, 62.0, 0.55);
                }
                if k >= 3 {
                    p.hit(BODHRAN, at, 0.5, h.bom, 0.48);
                    p.hit(BODHRAN, at + 2.5, 0.4, h.tap, 0.36);
                    if k % 2 == 1 {
                        p.hit(BODHRAN, at + 3.5, 0.3, h.rim, 0.32);
                    }
                }
            }
            // II: The Timber Shrine (Tserkva + Shan Shui + Galdr)
            1 => {
                let d0 = deg(&dorian, step_of(&mel_b, k));
                let d1 = deg(&dorian, step_of(&mel_b, k + 2));
                p.tone_human(FLUTE, at + 0.25, 1.6, d0 + 12.0, 0.54);
                p.tone_human(FLUTE, at + 2.0, 1.7, d1, 0.48);
                // Carpathian liturgical ison chant + warm strings.
                p.tone(CHANT, at, 3.9, 50.0, 0.52);
                p.tone(STRINGS, at, 3.85, bass + 24.0, 0.46);
                p.tone(STRINGS, at + 1.0, 2.8, d0, 0.38);
                // Timber-joinery & bell cadence.
                if k % 2 == 0 {
                    p.tone(TBELL, at, 3.6, 62.0 + if k % 4 == 0 { 0.0 } else { 7.0 }, 0.56);
                }
                p.hit(BODHRAN, at, 0.5, h.bom, 0.54);
                p.hit(BODHRAN, at + 1.5, 0.35, h.tap, 0.42);
                p.hit(BODHRAN, at + 2.5, 0.4, h.bom, 0.48);
                p.hit(BODHRAN, at + 3.5, 0.3, h.rim, 0.38);
                if k % 2 == 1 {
                    p.hit(TAPAN, at, 0.6, h.boom, 0.52);
                }
            }
            // III: Solstice Chamber (Newgrange + Galdr Prism + Futhark)
            2 => {
                let d0 = deg(&dorian, step_of(&mel_c, k));
                // Rising bronze horn calling down the solstice shaft.
                if k % 2 == 0 {
                    p.tone_human(HORN, at, 3.4, d0 - 12.0, 0.66);
                } else {
                    p.tone_human(HORN, at + 1.0, 2.5, d0 - 5.0, 0.58);
                }
                p.tone(CHANT, at, 3.9, 57.0, 0.50);
                p.tone(DCHOIR, at, 3.9, 50.0, 0.54);
                // Spectral crystal harmonics in bowl + kanun + flute.
                let shimmer = [74.0_f32, 76.0, 79.0, 81.0, 86.0];
                p.tone(BOWL, at + 0.5, 3.4, shimmer_at(&shimmer, k), 0.54);
                p.tone_human(KANUN, at + 1.5, 1.4, shimmer_at(&shimmer, k + 2) - 12.0, 0.46);
                p.tone_human(FLUTE, at + 2.0, 1.8, d0, 0.44);
                p.tone(TIMPANI, at, 1.2, 38.0, 0.64);
                if k >= 4 {
                    p.tone(TIMPANI, at + 2.5, 1.0, 45.0, 0.54);
                }
                if k == 0 || k == 6 {
                    p.tone(GONG, at, 3.9, 50.0, 0.58);
                }
            }
            // IV: Kintsugi Heart (Kintsugi + Galdr + Futhark + Tserkva)
            3 => {
                let m0 = step_of(&mel_d, k);
                let h0 = deg(&hira, m0);
                let h1 = deg(&hira, step_of(&mel_d, k + 1));
                // Rapid golden kanun arpeggios as molten gold flows along the cracks.
                for step in 0..8usize {
                    let note = deg(&hira, m0 + step) - if step % 3 == 0 { 12.0 } else { 0.0 };
                    p.tone_human(
                        KANUN,
                        at + step as f64 * 0.5,
                        0.48,
                        note,
                        0.42 + 0.10 * ((step % 4 == 0) as u8 as f32),
                    );
                }
                p.tone_human(BANSURI, at + 0.5, 2.5, h0, 0.56);
                p.tone(BOWL, at, 3.8, h1, 0.58);
                p.tone(STRINGS, at, 3.8, bass + 24.0, 0.44);
                // Forge heartbeat in tapan + timpani + temple bell.
                p.hit(TAPAN, at, 0.6, h.boom, 0.68);
                p.hit(TAPAN, at + 2.0, 0.6, h.boom, 0.60);
                p.hit(BODHRAN, at + 1.0, 0.35, h.tap, 0.46);
                p.hit(BODHRAN, at + 3.0, 0.35, h.rim, 0.44);
                p.tone(TIMPANI, at + 3.5, 0.5, 45.0, 0.54);
                if k % 3 == 0 {
                    p.tone(TBELL, at, 3.6, h0, 0.56);
                }
            }
            // V: Eclipse Sanctuary (All Seven Unified)
            _ => {
                let m0 = step_of(&mel_e, k);
                let a0 = deg(&aeol, m0);
                if !last_two {
                    p.tone_human(HORN, at, 3.6, a0 - 12.0, 0.72);
                    p.tone(DCHOIR, at, 3.9, 50.0, 0.64);
                    p.tone(CHANT, at, 3.9, 57.0, 0.56);
                    p.tone(STRINGS, at, 3.9, a0, 0.54);
                    p.tone_human(BANSURI, at + 1.0, 2.6, a0 + 12.0, 0.52);
                    for step in 0..4usize {
                        p.tone_human(
                            KANUN,
                            at + step as f64,
                            0.92,
                            deg(&aeol, m0 + step * 2),
                            0.44,
                        );
                    }
                    p.hit(TAPAN, at, 0.6, h.boom, 0.72);
                    p.hit(BODHRAN, at + 1.0, 0.35, h.bom, 0.52);
                    p.hit(TAPAN, at + 2.0, 0.6, h.boom, 0.66);
                    p.hit(BODHRAN, at + 3.0, 0.35, h.rim, 0.46);
                    p.tone(TIMPANI, at, 1.4, bass, 0.68);
                    if k == 0 || k == 4 {
                        p.tone(GONG, at, 3.9, 50.0, 0.72);
                        p.tone(TBELL, at, 3.8, 62.0, 0.62);
                    }
                } else {
                    // Resolving radiant D-A open fifth + singing bowl.
                    p.tone(CHANT, at, 3.9, 50.0, if bar == 48 { 0.48 } else { 0.28 });
                    p.tone(STRINGS, at, 3.9, 69.0, if bar == 48 { 0.46 } else { 0.26 });
                    p.tone(BOWL, at, 3.9, 74.0, if bar == 48 { 0.56 } else { 0.38 });
                    if bar == 48 {
                        p.tone(TBELL, at, 3.9, 62.0, 0.52);
                    }
                }
            }
        }
    }

    p.sort();
    p
}

pub struct Cues {
    pub drum: Vec<f64>,
    pub bell: Vec<f64>,
    pub horn: Vec<f64>,
}

fn cues() -> &'static Cues {
    static CUES: OnceLock<Cues> = OnceLock::new();
    CUES.get_or_init(|| {
        let p = compose();
        Cues {
            drum: p.onsets_of(&[TAPAN, BODHRAN, TIMPANI], BPM),
            bell: p.onsets_of(&[TBELL, BOWL, GONG], BPM),
            horn: p.onsets_of(&[HORN, BANSURI, FLUTE], BPM),
        }
    })
}

/// Musical pulse envelopes at time `t` seconds: `(drum, bell, horn)`.
pub fn pulse(t: f64) -> (f32, f32, f32) {
    let c = cues();
    (
        envelope(&c.drum, t, 3.8),
        envelope(&c.bell, t, 1.4),
        envelope(&c.horn, t, 1.8),
    )
}

pub struct Music;

impl Score for Music {
    fn song(&self) -> Song {
        let p = compose();
        let bus = synth::score::Bus {
            level: 0.80,
            echo: 0.16,
            lofi: 0.0,
        };
        build_song(BPM, bus, BARS as usize, &TRACKS, |id| p.of(id).to_vec())
    }

    fn bars(&self) -> f64 {
        BARS
    }

    fn groove(&self) -> (f64, f64) {
        // Explore loop: rich Act IV/V transition bars 36..44.
        (36.0, 44.0)
    }

    fn ride(&self, _beat: f64, _seq: &mut synth::score::seq::Seq) {}

    fn gain(&self, beat: f64) -> f32 {
        let fade_in = (beat / 2.0).clamp(0.0, 1.0);
        let fade_out = ((BARS * 4.0 - beat) / 7.0).clamp(0.0, 1.0);
        (fade_in.min(fade_out)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_instruments_and_strokes_resolve() {
        for &(_, _, inst, _, _, _, _) in &TRACKS {
            assert!(
                synth::score::Instrument::named(inst).is_some(),
                "unknown instrument: {inst}"
            );
        }
        assert!(stroke("tapan", "boom").is_some());
        assert!(stroke("bodhran", "boom").is_some());
        assert!(stroke("bodhran", "tap").is_some());
        assert!(stroke("bodhran", "rim").is_some());
    }

    #[test]
    fn score_has_expected_length_and_audible_audio() {
        let len = engine::music::length(&Music);
        assert!((len - 200.0).abs() < 1e-3, "len={len}");
        let s = Music.song();
        assert_eq!(s.tracks.len(), TRACKS.len());
        let p = compose();
        let max_tick = BARS as u32 * engine::music::BAR;
        for &(id, name, ..) in &TRACKS {
            let notes = p.of(id);
            assert!(!notes.is_empty(), "empty track {name}");
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= max_tick, "out of bounds in {name}");
            }
        }
        // Sample one 1.5s slice in each act to confirm non-silent finite render
        // and same-run determinism.
        let mut act_rms = [0.0_f32; 5];
        for (act, slot) in act_rms.iter_mut().enumerate() {
            let t0 = act as f64 * 40.0 + 4.0;
            let buf = engine::music::render_slice(&Music, t0, 1.5);
            assert!(buf.iter().all(|x| x.is_finite()));
            let r = engine::music::rms(&buf);
            let pk = engine::music::peak(&buf);
            assert!(r > 0.001, "act {act} silent");
            assert!(pk < 0.99, "act {act} clipped: {pk}");
            *slot = r;
        }
        assert!(
            act_rms[4] > act_rms[0],
            "finale should rise above opening mist: {act_rms:?}"
        );
        // Same-run determinism: rendering the same slice twice produces identical samples.
        let a = engine::music::render_slice(&Music, 12.0, 0.5);
        let b = engine::music::render_slice(&Music, 12.0, 0.5);
        assert_eq!(a, b);
    }
}
