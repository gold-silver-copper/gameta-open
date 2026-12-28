//! Diatonic octave species, not modern chord progressions: two tetrachords
//! separated by a tone. Different rhythmic feet set off each procession.
use super::{Study, Study::*};
use engine::music::{Parts, Score};
use synth::sheet::{Bus, Sheet, Sound, build_sheet};
pub(super) struct Ode(pub Study);
const BARS: usize = 60;
impl Ode {
    fn band(&self) -> &'static [&'static str] {
        match self.0 {
            Clay => &["kanun", "pluck", "flute", "tapan", "bodhran", "strings"],
            Bronze => &["glass", "vibes", "bell", "strings", "strings", "kanun"],
            Marble => &[
                "choir", "chant", "horn", "flute", "strings", "strings", "timpani",
            ],
        }
    }
}
impl Score for Ode {
    fn bars(&self) -> f64 {
        BARS as f64
    }
    fn groove(&self) -> (f64, f64) {
        (24., 36.)
    }
    fn gain(&self, b: f64) -> f32 {
        ((self.bars() * 4. - b) / 7.).clamp(0., 1.) as f32
    }
    fn sheet(&self) -> Sheet {
        let mut p = Parts::default();
        for bar in 0..BARS {
            let t = bar as f64 * 4.;
            let scene = bar / 12;
            let line = bar % 12;
            let cadence = line == 11;
            let lift = match scene {
                0 => 0.58,
                1 => 0.73,
                2 => 0.64,
                3 => 0.88,
                _ => 0.75 - 0.03 * line as f32,
            };
            let (a, b, c) = match line % 6 {
                0 => (7., 5., 3.),
                1 => (5., 3., 1.),
                2 => (0., 3., 5.),
                3 => (8., 10., 12.),
                4 => (10., 8., 7.),
                _ => (3., 1., 0.),
            };
            match self.0 {
                Clay => {
                    p.tone(6, t, 3.95, if line == 10 { 47. } else { 40. }, 0.44);
                    for (dt, n) in [(0., a), (1.5, b), (3., c)] {
                        p.tone_human(1, t + dt, 0.86, 64. + n, lift);
                        if scene != 2 && !cadence {
                            p.tone(2, t + dt + 0.5, 0.42, 52. + n, 0.56);
                        }
                    }
                    if scene != 0 || line > 5 {
                        p.tone(3, t, 1.9, 64. + a, lift);
                        p.tone(3, t + 2., 1.8, 64. + c, lift * 0.8);
                    }
                    if !cadence && scene != 2 {
                        p.hit(4, t, 1., Sound::Stroke("boom"), lift);
                        for dt in [1.5, 3.] {
                            p.hit(5, t + dt, 0.5, Sound::Stroke("tap"), lift);
                        }
                    }
                }
                Bronze => {
                    // Five teeth against four; return to unison at the barline.
                    let base = if line % 4 == 2 { 45. } else { 38. };
                    p.tone(4, t, 3.88, base, 0.58);
                    if line % 3 == 0 {
                        p.tone(3, t, 3.8, 62. + c, 0.48);
                    }
                    if scene >= 2 {
                        p.tone(5, t, 3.86, 50. + b, 0.43);
                    }
                    for (k, n) in [a, b, 7., c, 12.].into_iter().enumerate() {
                        if !cadence || k == 0 {
                            p.tone_human(1, t + k as f64 * 0.8, 0.73, 62. + n, lift);
                        }
                    }
                    for (k, n) in [c, 7., b, a].into_iter().enumerate() {
                        let beat = t + k as f64;
                        p.tone(2, beat, 0.97, 50. + n, 0.54);
                        if matches!(scene, 1 | 3) {
                            p.tone(6, beat + 0.5, 0.44, 62. + n, lift);
                        }
                    }
                }
                Marble => {
                    let n = match line {
                        0 | 6 => 0.,
                        1 | 5 | 10 => 2.,
                        2 | 7 => 3.,
                        3 | 8 => 5.,
                        4 | 9 => 7.,
                        _ => 0.,
                    };
                    p.tone(5, t, 3.92, 38., 0.52);
                    p.tone(2, t, 3.6, 50. + n, lift);
                    if scene != 1 {
                        for pitch in [50. + n, 57., 62. + n] {
                            p.tone(1, t, 3.98, pitch, 0.47);
                        }
                    }
                    if scene >= 2 {
                        p.tone(6, t, 3.93, 57. + if cadence { 0. } else { 5. }, 0.42);
                    }
                    if scene == 3 || line % 4 == 0 {
                        p.tone(3, t, 2.7, 50. + n, lift);
                        p.tone(7, t, 1.6, 38., lift);
                    }
                    if !cadence && scene != 4 {
                        p.tone(4, t + 1., 1.8, 62. + n, lift);
                        p.tone(4, t + 3., 0.85, 69., 0.5);
                    }
                }
            }
        }
        p.sort();
        let tracks: Vec<_> = self
            .band()
            .iter()
            .enumerate()
            .map(|(i, &name)| {
                (
                    (i + 1) as u64,
                    name,
                    name,
                    (i as f32 - 3.) * 0.13,
                    0.49,
                    match name {
                        "bodhran" => 1.138,
                        "glass" => 0.443,
                        "chant" => 0.469,
                        _ => 0.52,
                    },
                )
            })
            .collect();
        build_sheet(
            80.,
            Bus {
                level: 0.78,
                echo: 0.14,
                tape: 0.,
            },
            &tracks,
            |id| p.of(id).to_vec(),
        )
    }
}
#[test]
fn scores_are_playable() {
    for study in [Clay, Bronze, Marble] {
        let ode = Ode(study);
        let song = ode.sheet();
        assert_eq!(song.players.len(), ode.band().len());
        for tr in song.players {
            let notes = tr.notes;
            assert!(!notes.is_empty(), "{}", tr.name);
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= engine::music::BAR * BARS as u32);
                assert!(n.loud > 0. && n.loud <= 1.);
                if let synth::sheet::Sound::Pitch(v) = n.sound {
                    assert!((24.0..=96.).contains(&v));
                }
            }
        }
    }
}

#[test]
fn all_three_scores_render_finite_audible_stereo() {
    use crate::greek::{Antikythera, Demo, Meander, Parthenon};
    for score in [Meander::SCORE, Antikythera::SCORE, Parthenon::SCORE] {
        let audio = engine::music::render_slice(score, 0., 1.);
        assert!(audio.iter().all(|v| v.is_finite()));
        for channel in [0, 1] {
            assert!(
                audio
                    .iter()
                    .skip(channel)
                    .step_by(2)
                    .any(|v| v.abs() > 0.001)
            );
        }
    }
}
