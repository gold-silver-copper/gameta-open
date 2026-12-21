use crate::celtic::scene::Study;
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Song, seq::Seq};

const REEL: &[TrackSpec] = &[
    (1, "Bow", "fiddle", -0.28, 0.32, 0.53, true),
    (2, "Breath", "flute", 0.24, 0.45, 0.44, true),
    (3, "Wire", "kanun", 0.35, 0.31, 0.42, false),
    (4, "Skin", "bodhran", -0.14, 0.19, 0.63, false),
    (5, "Open D", "strings", 0., 0.48, 0.42, false),
];
const AIR: &[TrackSpec] = &[
    (1, "Wind", "flute", -0.13, 0.68, 0.55, true),
    (2, "Tide", "cello", 0.13, 0.52, 0.54, true),
    (3, "Footsteps", "bodhran", 0., 0.43, 0.54, false),
    (4, "Headland", "horn", 0.37, 0.68, 0.47, true),
    (5, "Mist", "dark choir", -0.2, 0.82, 0.38, false),
];
const OFFICE: &[TrackSpec] = &[
    (1, "Cantor", "chant", 0., 0.71, 0.65, true),
    (2, "Respond", "choir", -0.21, 0.82, 0.47, false),
    (3, "First light", "horn", 0.22, 0.7, 0.49, true),
    (4, "Earth", "cello", -0.12, 0.53, 0.55, true),
    (5, "Stone", "timpani", 0., 0.69, 0.49, false),
    (6, "Sun", "bell", 0.35, 0.85, 0.4, false),
];

impl Study {
    fn band(self) -> &'static [TrackSpec] {
        match self {
            Self::Knotwork => REEL,
            Self::Ogham => AIR,
            Self::Newgrange => OFFICE,
        }
    }
    fn bar(self, p: &mut Parts, b: usize) {
        let t = 4. * b as f64;
        let act = b * 4 / self.bars() as usize;
        let cadence = b % 8 == 7;
        let lift = if act == 2 { 0.82 } else { 0.65 };
        // Each two-bar question resolves by a different route back to D.
        let (x, y) = match b % 8 {
            0 => (0., 7.),
            1 => (9., 7.),
            2 => (5., 2.),
            3 => (10., 9.),
            4 => (12., 10.),
            5 => (7., 5.),
            6 => (2., 7.),
            _ => (0., 0.),
        };
        match self {
            Self::Knotwork => {
                // D Dorian reel: alternate the two strains, then play in octaves.
                let lead = if act == 1 || b % 4 == 3 { 2 } else { 1 };
                let turn = if act == 1 || act == 2 {
                    [x, 12., 10., 9., y, 5., 3., 2.]
                } else {
                    [x, 2., 3., 7., y, 9., 7., 5.]
                };
                for (i, n) in turn.into_iter().enumerate() {
                    let at = t + i as f64 * 0.5;
                    if !cadence || i == 0 {
                        p.tone_human(lead, at, if cadence { 3.4 } else { 0.44 }, 62. + n, lift);
                        if act == 2 && i.is_multiple_of(2) {
                            p.tone(3 - lead, at, 0.8, 74. + n, 0.39);
                        }
                    }
                    if i.is_multiple_of(2) {
                        p.tone_human(
                            3,
                            at,
                            0.86,
                            50. + if i == 0 {
                                x
                            } else if i == 2 {
                                7.
                            } else {
                                y
                            },
                            0.59,
                        );
                    }
                    if (i.is_multiple_of(2) || act == 2) && !cadence {
                        p.hit(
                            4,
                            at,
                            0.3,
                            stroke(
                                "bodhran",
                                if i.is_multiple_of(4) {
                                    "bodhran"
                                } else {
                                    "bodhran tap"
                                },
                            ),
                            lift,
                        );
                    }
                }
                for n in [38., 45.] {
                    p.tone(5, t, 3.9, n, 0.48);
                }
            }
            Self::Ogham => {
                // A Mixolydian: the G natural belongs to the descending answer.
                p.tone(
                    2,
                    t,
                    3.85,
                    45. + if b.is_multiple_of(2) { 0. } else { x },
                    0.62,
                );
                p.tone_human(1, t, 1.8, 69. + x, lift);
                if !cadence {
                    p.tone(1, t + 2., 0.41, 73., 0.53);
                    p.tone(1, t + 2.5, 1.2, 69. + y, lift);
                    for dt in [0., 1.5, 3.] {
                        if act != 0 || dt == 0. {
                            p.hit(
                                3,
                                t + dt,
                                0.46,
                                stroke("bodhran", if dt == 0. { "bodhran" } else { "bodhran rim" }),
                                0.57,
                            );
                        }
                    }
                }
                if b % 2 == 1 {
                    p.tone(4, t + 1., 2.81, 57. + y, 0.57);
                }
                if act >= 1 {
                    for n in [45., 52. + if act == 2 { 3. } else { 0. }] {
                        p.tone(5, t, 3.96, n, 0.49);
                    }
                }
            }
            Self::Newgrange => {
                // D Dorian plainsong; voices enter from the passage in pairs.
                p.tone(4, t, 3.94, if b % 4 == 2 { 45. } else { 38. }, 0.67);
                p.tone(1, t, 2.83, 50. + x, 0.71);
                if !cadence {
                    p.tone(1, t + 3., 0.89, 53., 0.54);
                }
                if act > 0 {
                    for n in [50. + y, 57.] {
                        p.tone(2, t, 3.88, n, 0.52);
                    }
                }
                if act >= 2 {
                    p.tone(3, t + 0.5, 3.3, 50. + y, lift);
                }
                if b.is_multiple_of(2) || act == 2 {
                    p.tone(5, t, 2., 38., lift);
                }
                if b.is_multiple_of(4) || act == 3 {
                    p.tone(6, t + 0.5, 3.4, 62. + x, 0.57);
                }
            }
        }
    }
}
impl Score for Study {
    fn bars(&self) -> f64 {
        match self {
            Self::Knotwork => 80.,
            Self::Ogham => 56.,
            Self::Newgrange => 40.,
        }
    }
    fn groove(&self) -> (f64, f64) {
        (self.bars() / 2., self.bars() / 2. + 8.)
    }
    fn ride(&self, _: f64, _: &mut Seq) {}
    fn gain(&self, beat: f64) -> f32 {
        ((self.bars() * 4. - beat) / 6.).clamp(0., 1.) as f32
    }
    fn song(&self) -> Song {
        let bpm = match self {
            Self::Knotwork => 112.,
            Self::Ogham => 80.,
            Self::Newgrange => 54.,
        };
        let bars = self.bars() as usize;
        let mut p = Parts::default();
        for b in 0..bars {
            self.bar(&mut p, b);
        }
        p.sort();
        build_song(
            bpm,
            Bus {
                lofi: 0.,
                echo: 0.13,
                level: 0.76,
            },
            bars,
            self.band(),
            |id| p.of(id).to_vec(),
        )
    }
}
#[test]
fn playable_modal_scores() {
    for study in [Study::Knotwork, Study::Ogham, Study::Newgrange] {
        let song = study.song();
        assert_eq!(song.tracks.len(), study.band().len());
        let (a, b) = study.groove();
        assert!(a < b && b <= study.bars());
        for tr in song.tracks {
            let notes = tr.all_notes();
            assert!(!notes.is_empty(), "{}", tr.name);
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= study.bars() as u32 * engine::music::BAR);
                assert!(n.loud > 0. && n.loud <= 1.);
                if let synth::score::Sound::Pitch(m) = n.sound {
                    assert!((24.0..=96.).contains(&m));
                    let (tonic, third) = if matches!(study, Study::Ogham) {
                        (9, 4)
                    } else {
                        (2, 3)
                    };
                    assert!([0, 2, third, 5, 7, 9, 10].contains(&((m as i32 - tonic) % 12)));
                }
            }
        }
    }
}
