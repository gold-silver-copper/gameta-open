//! Modern modal scores, not reconstructions. Each movement lasts ten bars.
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Song, seq::Seq};

#[derive(Clone, Copy)]
pub enum Piece {
    Lapidaria,
    Tessera,
    Oculus,
}
impl Piece {
    fn bpm(self) -> f32 {
        match self {
            Self::Lapidaria => 70.,
            Self::Tessera => 78.,
            Self::Oculus => 63.,
        }
    }
    pub fn span(self) -> f64 {
        10. * engine::music::bar_seconds(self.bpm())
    }
    fn ensemble(self) -> &'static [TrackSpec] {
        match self {
            Self::Lapidaria => &[
                (1, "Imperium", "horn", -0.3, 0.5, 0.49, true),
                (2, "Cives", "choir", 0.2, 0.7, 0.42, false),
                (3, "Aurum", "strings", 0.4, 0.5, 0.39, true),
                (4, "Marmor", "cello", 0., 0.4, 0.48, true),
                (5, "Malleus", "timpani", -0.1, 0.5, 0.53, false),
            ],
            Self::Tessera => &[
                (1, "Filum", "kanun", -0.38, 0.38, 0.52, true),
                (2, "Nodus", "pluck", 0.42, 0.23, 0.36, true),
                (3, "Aura", "flute", 0.18, 0.58, 0.46, true),
                (4, "Fictile", "viola", -0.13, 0.4, 0.42, true),
                (5, "Passus", "tapan", 0., 0.25, 0.55, false),
                (6, "Sol", "strings", 0.24, 0.52, 0.34, false),
            ],
            Self::Oculus => &[
                (1, "Vox", "chant", -0.16, 0.85, 0.57, true),
                (2, "Echo", "choir", 0.31, 0.87, 0.42, false),
                (3, "Radius", "horn", -0.42, 0.76, 0.38, true),
                (4, "Terra", "cello", 0., 0.62, 0.52, true),
                (5, "Aes", "bell", 0.38, 0.85, 0.41, false),
                (6, "Umbra", "timpani", 0., 0.75, 0.48, false),
            ],
        }
    }
}
impl Score for Piece {
    fn bars(&self) -> f64 {
        50.
    }
    fn groove(&self) -> (f64, f64) {
        (30., 40.)
    }
    fn ride(&self, _: f64, _: &mut Seq) {}
    fn gain(&self, beat: f64) -> f32 {
        ((200. - beat) / 7.).clamp(0., 1.) as f32
    }
    fn song(&self) -> Song {
        let mut p = Parts::default();
        for b in 0..50 {
            let t = 4. * f64::from(b);
            let act = b / 10;
            let i = b % 10;
            let forte = match act {
                0 => 0.62,
                2 => 0.53,
                3 => 0.89,
                _ => 0.72,
            };
            match self {
                Self::Lapidaria => {
                    // D Dorian: a dotted horn summons and an answering descent.
                    let (x, y) = match i {
                        0 | 5 => (50., 57.),
                        1 => (59., 60.),
                        2 | 6 => (62., 60.),
                        3 => (57., 55.),
                        7 => (53., 55.),
                        8 => (57., 52.),
                        _ => (52., 50.),
                    };
                    p.tone(4, t, 3.9, if i == 8 { 33. } else { 38. }, 0.67);
                    if act != 2 && (i < 4 || act == 3) {
                        p.tone(1, t, 1.38, x, forte);
                        p.tone(1, t + 1.5, 0.42, x, forte * 0.7);
                        p.tone(1, t + 2., 1.9, y, forte);
                    } else {
                        p.tone(2, t, 3.85, y, forte);
                    }
                    if act > 0 {
                        p.tone(3, t + 0.5, 3.3, 12. + x, 0.49);
                    }
                    if i < 9 && act != 2 {
                        for dt in [0., 2.75, 3.5] {
                            p.tone(5, t + dt, 0.47, 38., forte * 0.76);
                        }
                    }
                }
                Self::Tessera => {
                    // Two interlocking strands, a 3+3+2 dance in E Phrygian.
                    let (x, y) = match i {
                        0 | 4 => (64., 65.),
                        1 | 6 => (67., 71.),
                        2 => (69., 72.),
                        3 | 7 => (71., 69.),
                        5 => (65., 67.),
                        8 => (67., 65.),
                        _ => (65., 64.),
                    };
                    for (k, n) in [x, 71., y, 76., y, 71., x, y].into_iter().enumerate() {
                        let high = (k + act as usize).is_multiple_of(2);
                        if high || act != 2 {
                            p.tone(
                                if high { 1 } else { 2 },
                                t + 0.5 * k as f64,
                                0.45,
                                if high { n } else { n - 12. },
                                forte,
                            );
                        }
                    }
                    p.tone(4, t, 3.9, if i == 8 { 41. } else { 52. }, 0.63);
                    if act > 0 && i < 9 {
                        p.tone(3, t + 0.5, 1.8, y + 12., 0.63);
                        p.tone(3, t + 2.5, 1.35, x + 12., 0.54);
                    }
                    if act >= 2 {
                        p.tone(6, t, 3.87, y - 12., 0.47);
                    }
                    if act != 2 && i < 9 {
                        for dt in [0., 1.5, 3.] {
                            p.hit(5, t + dt, 0.65, stroke("tapan", "boom"), forte);
                        }
                    }
                }
                Self::Oculus => {
                    // A slow arch in G Mixolydian; the return contracts to a fifth.
                    let x = match i {
                        0 | 9 => 55.,
                        1 | 8 => 57.,
                        2 | 7 => 59.,
                        3 | 6 => 62.,
                        4 => 65.,
                        _ => 64.,
                    };
                    p.tone(4, t, 3.98, if i > 6 { 38. } else { 43. }, 0.6);
                    if act < 4 || i < 5 {
                        p.tone(1, t, if i == 4 { 2.4 } else { 3.75 }, x, forte);
                    }
                    if act >= 1 {
                        for n in [50., 55.] {
                            p.tone(2, t, 3.98, n, 0.44);
                        }
                    }
                    if matches!(act, 2 | 3) && i >= 4 {
                        p.tone(3, t + 0.75, 3., x - 12., forte);
                    }
                    if i % 5 == 0 {
                        p.tone(5, t, 3.9, x + 12., 0.72);
                    }
                    if i == 0 || act == 3 {
                        p.tone(6, t, 2., 31., forte);
                    }
                }
            }
        }
        p.sort();
        build_song(
            self.bpm(),
            Bus {
                lofi: 0.,
                echo: 0.15,
                level: 0.78,
            },
            50,
            self.ensemble(),
            |id| p.of(id).to_vec(),
        )
    }
}
