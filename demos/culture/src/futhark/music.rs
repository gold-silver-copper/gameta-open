//! A responsorial air. D drone throughout; the second and sixth drop by
//! a semitone in the forge and the ice. Three plus three plus two on skin.
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Song, seq::Seq};
pub struct Music;
pub const BPM: f32 = 60.;
pub const BARS: usize = 50;
// Score's catalogue exposes the bowed registers as cello / double bass,
// not the separate tower node recipes. Keep both lines monophonic.
const BAND: [TrackSpec; 11] = [
    (1, "call", "horn", -0.32, 0.62, 0.45, true),
    (2, "solo cello", "cello", 0.25, 0.4, 0.51, true),
    (3, "solo bass", "double bass", 0., 0.24, 0.64, true),
    (4, "galdr", "chant", -0.08, 0.62, 0.54, true),
    (5, "answer", "dark choir", 0.15, 0.8, 0.41, false),
    (6, "hide", "tapan", -0.12, 0.35, 0.64, false),
    (7, "skin", "bodhran", 0.31, 0.29, 0.55, false),
    (8, "thunder", "timpani", 0., 0.55, 0.55, false),
    (9, "gate", "gong", 0., 0.82, 0.63, false),
    (10, "rime", "bell", -0.4, 0.77, 0.38, false),
    (11, "lyre", "pluck", 0.29, 0.42, 0.39, false),
];
impl Score for Music {
    fn bars(&self) -> f64 {
        BARS as f64
    }
    fn groove(&self) -> (f64, f64) {
        (30., 40.)
    }
    fn ride(&self, _: f64, _: &mut Seq) {}
    fn gain(&self, beat: f64) -> f32 {
        ((self.bars() * 4. - beat) / 6.).clamp(0., 1.) as f32
    }
    fn song(&self) -> Song {
        let mut p = Parts::default();
        for b in 0..BARS {
            let t = b as f64 * 4.;
            let act = b / 10;
            let bar = b % 10;
            let (ii, vi) = if matches!(act, 1 | 2) {
                (1., 8.)
            } else {
                (2., 9.)
            };
            let (root, answer) = match bar {
                0 | 4 => (0., 7.),
                1 | 5 => (3., ii),
                2 => (5., vi),
                3 => (ii, 0.),
                6 => (7., 10.),
                7 => (vi, 5.),
                8 => (ii, 7.),
                _ => (0., 0.),
            };
            let strength = match act {
                1 | 3 => 0.94,
                2 => 0.55,
                _ => 0.75,
            };
            if bar == 0 {
                p.tone(9, t, 7.5, 38., 0.74);
            }
            p.tone(3, t, 3.96, if bar == 8 { 33. } else { 26. }, 0.69);
            p.tone_human(2, t, 2.8, 50. + root, strength);
            if bar != 9 {
                p.tone(2, t + 3., 0.88, 50. + answer, 0.52);
            }
            if act != 2 && bar < 9 {
                let voice = if bar % 4 < 2 { 4 } else { 1 };
                p.tone(voice, t + 0.06, 1.86, 50. + answer, strength);
                p.tone(voice, t + 2., 1.84, 50. + root, 0.67);
                if act != 4 || bar < 5 {
                    p.hit(6, t, 1., stroke("tapan", "boom"), strength);
                    for (dt, word) in [(1.5, "bodhran"), (3., "bodhran tap"), (3.5, "bodhran rim")]
                    {
                        if dt < 3.5 || act == 1 || act == 3 {
                            p.hit(7, t + dt, 0.4, stroke("bodhran", word), strength * 0.82);
                        }
                    }
                }
            }
            if bar >= 4 || act == 3 {
                for n in [50. + root, 57.] {
                    p.tone(5, t, 3.9, n, 0.54);
                }
            }
            if matches!(act, 1 | 3) && bar < 9 {
                for dt in [0., 1.5, 3.] {
                    p.tone(8, t + dt, 0.9, 38. + root, 0.61);
                }
            }
            if act == 2 || bar % 4 == 0 {
                p.tone(10, t + 0.5, 3.4, 74. + answer, 0.58);
            }
            if bar < 9 && (act != 4 || bar < 6) {
                for (k, n) in [root, 7., answer, 12., answer, 7.].into_iter().enumerate() {
                    if act == 1 || k % 2 == 0 || act == 2 {
                        p.tone_human(11, t + 0.48 + k as f64 * 0.5, 0.45, 62. + n, 0.54);
                    }
                }
            }
        }
        p.sort();
        build_song(
            BPM,
            Bus {
                lofi: 0.,
                echo: 0.16,
                level: 0.79,
            },
            BARS,
            &BAND,
            |id| p.of(id).to_vec(),
        )
    }
}
#[test]
fn all_voices_enter() {
    let song = Music.song();
    assert_eq!(song.tracks.len(), BAND.len());
    for tr in song.tracks {
        assert!(!tr.all_notes().is_empty(), "{}", tr.name);
    }
    assert!((180.0..=210.0).contains(&engine::music::length(&Music)));
}
