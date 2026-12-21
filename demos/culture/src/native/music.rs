//! Original pentatonic miniatures. Synth flute and skin voices stand in for
//! breath and a hand drum; these are arrangements, not field recordings.
use crate::native::Study;
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Seq, Song};

pub const BARS: usize = 50;
impl Study {
    pub fn bpm(self) -> f32 {
        match self {
            Self::Stone => 64.,
            Self::Shell => 78.,
            Self::Cedar => 72.,
        }
    }
    fn root(self) -> f32 {
        match self {
            Self::Stone => 62.,
            Self::Shell => 65.,
            Self::Cedar => 60.,
        }
    }
    fn band(self) -> &'static [TrackSpec] {
        match self {
            Self::Stone => &[
                (1, "breath", "flute", -0.17, 0.53, 0.64, true),
                (2, "rock", "strings", 0., 0.44, 0.41, true),
                (3, "skin", "bodhran", 0.11, 0.23, 0.57, false),
                (4, "echo", "bansuri", 0.4, 0.76, 0.52, true),
                (5, "strike", "tapan", -0.28, 0.51, 0.59, false),
            ],
            Self::Shell => &[
                (1, "breath", "flute", 0.17, 0.45, 0.57, true),
                (2, "warp", "cello", 0., 0.23, 0.42, true),
                (3, "skin", "bodhran", 0., 0.31, 0.52, false),
                (4, "weft", "pluck", -0.32, 0.33, 0.44, true),
                (5, "nacre", "vibes", 0.38, 0.66, 0.41, false),
                (6, "current", "choir", -0.1, 0.65, 0.36, false),
            ],
            Self::Cedar => &[
                (1, "breath", "flute", 0.19, 0.62, 0.56, true),
                (2, "grain", "cello", 0., 0.38, 0.44, true),
                (3, "hide", "tapan", 0., 0.35, 0.6, false),
                (4, "wood", "mokugyo", -0.41, 0.32, 0.43, false),
                (5, "surf", "timpani", 0.18, 0.59, 0.47, false),
                (6, "fog", "horn", -0.23, 0.56, 0.52, true),
                (7, "resonance", "chant", 0.32, 0.68, 0.38, true),
            ],
        }
    }
}
impl Score for Study {
    fn bars(&self) -> f64 {
        BARS as f64
    }
    fn groove(&self) -> (f64, f64) {
        (20., 30.)
    }
    fn ride(&self, _: f64, _: &mut Seq) {}
    fn gain(&self, beat: f64) -> f32 {
        ((self.bars() * 4. - beat) / 8.).clamp(0., 1.) as f32
    }
    fn song(&self) -> Song {
        let mut p = Parts::default();
        let root = self.root();
        for b in 0..BARS {
            let t = 4. * b as f64;
            let act = b / 10;
            let k = b % 10;
            let strength = match act {
                0 | 4 => 0.52,
                2 => 0.85,
                _ => 0.69,
            };
            let offset = match k {
                1 | 6 => 3.,
                2 | 4 => 7.,
                3 | 8 => 5.,
                7 => 10.,
                _ => 0.,
            };
            let bass = root - 24. + offset;
            p.tone(2, t, 3.86, bass, 0.62);
            if k == 9 {
                p.tone(1, t, 2.8, root, 0.52);
                continue;
            }
            let [a, c, d] = match self {
                Self::Stone => [offset, if act == 2 { 12. } else { 7. }, 5.],
                Self::Shell => [5., offset, if k.is_multiple_of(2) { 10. } else { 7. }],
                Self::Cedar => [10., 7., offset],
            };
            if k.is_multiple_of(2) || act == 2 {
                for (dt, len, n) in [(0.08, 1.28, a), (1.5, 0.42, c), (2., 1.63, d)] {
                    p.tone_human(1, t + dt, len, root + n, strength);
                }
            }
            if act != 4 || k < 5 {
                let skin = if *self == Self::Cedar {
                    stroke("tapan", "boom")
                } else {
                    stroke("bodhran", "bodhran")
                };
                p.hit(3, t, 0.8, skin, strength);
                if act > 0 && act < 4 {
                    p.hit(3, t + 2.5, 0.4, skin, 0.48);
                }
            }
            match self {
                Self::Stone => {
                    if !k.is_multiple_of(2) {
                        p.tone(4, t, 1.42, root + d, 0.62);
                        p.tone(4, t + 1.6, 2.1, root + a, 0.53);
                    }
                    if act == 2 || k == 0 {
                        p.hit(5, t + 3., 0.84, stroke("tapan", "boom"), strength);
                    }
                }
                Self::Shell => {
                    for (i, n) in [a, c, d, c, a, d].into_iter().enumerate() {
                        p.tone_human(4, t + 0.5 + i as f64 * 0.5, 0.36, root + n - 12., 0.6);
                    }
                    p.tone(5, t + 1.25, 2.5, root + c + 12., 0.44);
                    if act >= 2 {
                        p.tone(6, t, 3.9, root + d - 12., 0.58);
                    }
                }
                Self::Cedar => {
                    for dt in [0.75, 1.5, 3.] {
                        p.hit(4, t + dt, 0.4, stroke("mokugyo", "hit"), strength);
                    }
                    if act == 3 || k.is_multiple_of(2) {
                        p.tone(5, t + 2., 1.9, bass, 0.71);
                    }
                    if !k.is_multiple_of(2) {
                        p.tone(6, t, 3.5, root + d - 12., strength);
                    }
                    if act >= 1 {
                        p.tone(7, t + 0.5, 3.3, root + c - 12., 0.51);
                    }
                }
            }
        }
        p.sort();
        build_song(
            self.bpm(),
            Bus {
                lofi: 0.,
                echo: 0.14,
                level: 0.78,
            },
            BARS,
            self.band(),
            |id| p.of(id).to_vec(),
        )
    }
}
#[test]
fn pentatonic_parts_fit_the_score() {
    for s in [Study::Stone, Study::Shell, Study::Cedar] {
        let song = s.song();
        assert!((150.0..=195.0).contains(&engine::music::length(&s)));
        assert_eq!(song.tracks.len(), s.band().len());
        for tr in song.tracks {
            let notes = tr.all_notes();
            assert!(!notes.is_empty(), "{}", tr.name);
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= BARS as u32 * engine::music::BAR);
                assert!(n.loud > 0. && n.loud <= 1.);
                if let synth::score::Sound::Pitch(m) = n.sound {
                    assert!([0., 3., 5., 7., 10.].contains(&(m - s.root()).rem_euclid(12.)));
                }
            }
        }
    }
}
