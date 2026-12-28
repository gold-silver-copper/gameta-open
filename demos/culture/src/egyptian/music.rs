//! Contemporary modal settings, not reconstructions of ancient music.
use engine::music::{Bus, Parts, Score, Seat, build_sheet};
use synth::sheet::{Sheet, Sound};
#[derive(Clone, Copy)]
pub enum Rite {
    Cartouche,
    Karnak,
    Duat,
}
impl Rite {
    fn bpm(self) -> f32 {
        match self {
            Self::Cartouche => 74.,
            Self::Karnak => 68.,
            Self::Duat => 62.,
        }
    }
    pub fn span(self) -> f64 {
        12. * 240. / f64::from(self.bpm())
    }
    fn band(self) -> &'static [Seat] {
        match self {
            Self::Cartouche => &[
                (1, "filigree", "kanun", -0.3, 0.45, 0.55),
                (2, "wind", "bansuri", 0.18, 0.55, 0.52),
                (3, "pot", "struck darbuka", 0.1, 0.28, 0.5),
                (4, "sand", "strings", 0., 0.55, 0.44),
                (5, "glint", "bell", 0.38, 0.7, 0.33),
            ],
            Self::Karnak => &[
                (1, "summons", "horn", -0.22, 0.6, 0.54),
                (2, "litany", "choir", 0.16, 0.8, 0.5),
                (3, "thunder", "timpani", 0.32, 0.54, 0.5),
                (4, "procession", "strings", -0.24, 0.5, 0.47),
                (5, "steps", "tapan", 0.08, 0.44, 0.57),
                (6, "foundation", "subbass", 0., 0.1, 0.38),
            ],
            Self::Duat => &[
                (1, "night", "dark choir", 0., 0.75, 0.472),
                (2, "steersman", "chant", -0.2, 0.62, 0.496),
                (3, "oars", "kanun", 0.28, 0.55, 0.43),
                (4, "ibis", "flute", 0.14, 0.68, 0.48),
                (5, "hour", "gong", 0., 0.8, 0.5),
                (6, "stars", "vibes", -0.34, 0.74, 0.36),
            ],
        }
    }
}
impl Score for Rite {
    fn bars(&self) -> f64 {
        48.
    }
    fn groove(&self) -> (f64, f64) {
        (24., 36.)
    }
    fn gain(&self, b: f64) -> f32 {
        ((192. - b) / 6.).clamp(0., 1.) as f32
    }
    fn sheet(&self) -> Sheet {
        let mut p = Parts::default();
        for bar in 0..48 {
            let t = bar as f64 * 4.;
            let act = bar / 12;
            let k = bar % 12;
            let third = if matches!(self, Self::Duat) || act == 2 {
                3.
            } else {
                4.
            };
            let (a, b) = match k {
                0 => (0., 1.),
                1 => (third, 5.),
                2 => (7., 8.),
                3 => (7., 5.),
                4 => (third, 1.),
                5 => (0., 7.),
                6 => (8., 10.),
                7 => (12., 10.),
                8 => (8., 7.),
                9 => (5., third),
                10 => (1., 0.),
                _ => (0., 0.),
            };
            let arc = match act {
                0 => 0.56,
                1 => 0.73,
                2 => 0.88,
                _ => 0.77 - 0.03 * k as f32,
            };
            match self {
                Self::Cartouche => {
                    p.tone(4, t, 3.9, 50., 0.52);
                    if k % 4 == 0 {
                        p.tone(5, t, 3., 74. + a, arc);
                    }
                    for (i, n) in [a, 7., b, 12., 7., b, a, 0.].into_iter().enumerate() {
                        if act == 2 || i % 3 != 1 {
                            p.tone_human(1, t + 0.5 * i as f64, 0.4, 62. + n, arc);
                        }
                    }
                    if k % 3 != 0 {
                        p.tone(2, t, 1.4, 62. + a, arc);
                        p.tone(2, t + 1.5, 2.35, 62. + b, arc);
                    }
                    if k < 11 {
                        for (dt, w) in [
                            (0., "doum"),
                            (0.5, "tek"),
                            (1.5, "ka"),
                            (2., "doum"),
                            (3., "tek"),
                        ] {
                            p.hit(3, t + dt, 0.4, Sound::Stroke(w), arc);
                        }
                    }
                }
                Self::Karnak => {
                    p.tone(6, t, 3.8, 26., 0.54);
                    p.tone(4, t, 2.8, 38. + a, arc);
                    p.tone(4, t + 3., 0.9, 38. + b, arc);
                    if k % 4 < 2 {
                        p.tone(1, t, 3.6, 50. + b, arc);
                    } else {
                        for n in [a, 7.] {
                            p.tone(2, t, 3.92, 50. + n, arc);
                        }
                    }
                    if act != 0 || k > 5 {
                        p.hit(5, t, 1., Sound::Stroke("boom"), arc);
                    }
                    for dt in [0., 1.5, 3.] {
                        if act == 2 || k % 3 == 0 {
                            p.tone(3, t + dt, 0.88, 38. + a, arc);
                        }
                    }
                }
                Self::Duat => {
                    if k % 4 == 0 {
                        p.tone(5, t, 7.9, 38., arc);
                    }
                    for n in [0., 7.] {
                        p.tone(1, t, 3.95, 50. + n, 0.51);
                    }
                    if k % 4 < 2 {
                        p.tone(2, t, 3.75, 50. + a, arc);
                    } else {
                        p.tone(4, t + 0.5, 1.3, 62. + b, arc);
                        p.tone(4, t + 2., 1.9, 62. + a, arc);
                    }
                    for (dt, n) in [(0., a), (1.5, b), (3., 7.)] {
                        p.tone_human(3, t + dt, 0.72, 62. + n, arc);
                    }
                    if act != 1 || k % 2 == 0 {
                        p.tone(6, t + 0.75, 2.8, 74. + b, 0.47);
                    }
                }
            }
        }
        p.sort();
        build_sheet(
            self.bpm(),
            Bus {
                tape: 0.,
                echo: 0.16,
                level: 0.77,
            },
            self.band(),
            |id| p.of(id).to_vec(),
        )
    }
}
#[test]
fn every_voice_has_playable_notes() {
    for rite in [Rite::Cartouche, Rite::Karnak, Rite::Duat] {
        let song = rite.sheet();
        assert_eq!(song.players.len(), rite.band().len());
        for track in song.players {
            let notes = track.notes;
            assert!(!notes.is_empty(), "{}", track.name);
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= 48 * engine::music::BAR);
                assert!(n.loud > 0. && n.loud <= 1.);
                if let synth::sheet::Sound::Pitch(midi) = n.sound {
                    assert!((24.0..=96.0).contains(&midi));
                    let degree = (midi as i32 - 2).rem_euclid(12);
                    assert!(matches!(degree, 0 | 1 | 3 | 4 | 5 | 7 | 8 | 10));
                }
            }
        }
    }
}

#[test]
fn all_three_scores_sound_in_every_movement() {
    use engine::music::{render_slice, rms};
    for rite in [&Rite::Cartouche, &Rite::Karnak, &Rite::Duat] {
        for act in 0..4 {
            let audio = render_slice(rite, f64::from(act) * rite.span(), 0.5);
            assert!(audio.iter().all(|sample| sample.is_finite()));
            assert!(rms(&audio) > 1e-5);
        }
    }
}
