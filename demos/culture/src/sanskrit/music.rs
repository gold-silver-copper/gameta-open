use crate::sanskrit::Art;
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Song, seq::Seq};

// Five movements, each three cycles of tintal (or six of kaharva).
// Pitches relative to sa; each phrase spans eight beats including breath.
const BHAIRAV: [[i8; 8]; 4] = [
    [0, 1, 0, 4, 5, 4, 1, 0],
    [4, 5, 7, 8, 7, 5, 4, 5],
    [7, 8, 11, 12, 11, 8, 7, 5],
    [4, 5, 4, 1, 0, -1, 1, 0],
];
const BHUPALI: [[i8; 8]; 4] = [
    [0, 2, 4, 7, 4, 2, -3, 0],
    [4, 7, 9, 12, 9, 7, 4, 7],
    [12, 14, 12, 9, 7, 9, 7, 4],
    [7, 4, 2, 4, 2, 0, -3, 0],
];
const YAMAN: [[i8; 8]; 4] = [
    [-1, 2, 4, 6, 4, 2, -1, 0],
    [4, 6, 9, 11, 9, 7, 6, 4],
    [9, 11, 12, 14, 12, 11, 9, 7],
    [6, 4, 2, 4, 2, -1, 2, 0],
];
impl Art {
    pub fn bpm(self) -> f32 {
        match self {
            Self::Bronze => 84.,
            Self::Leaf => 92.,
            Self::Sky => 76.,
        }
    }
    pub fn span(self) -> f64 {
        2880. / f64::from(self.bpm())
    }
}
impl Score for Art {
    fn song(&self) -> Song {
        let (sa, phrases, bass, beat, accent, voice) = match self {
            Self::Bronze => (62., BHAIRAV, "bowl", "darbuka", "temple bell", "chant"),
            Self::Leaf => (60., BHUPALI, "strings", "darbuka", "tapan", "choir"),
            Self::Sky => (57., YAMAN, "cello", "bowl", "gong", "chant"),
        };
        let flute = if *self == Self::Sky {
            "flute"
        } else {
            "bansuri"
        };
        let specs: [TrackSpec; 6] = [
            (1, "breath", flute, -0.15, 0.48, 0.57, true),
            (2, "answer", "kanun", 0.23, 0.35, 0.46, false),
            (3, "sa pa", bass, -0.26, 0.54, 0.32, false),
            (4, "cycle", beat, 0.13, 0.24, 0.39, false),
            (5, "sam", accent, -0.1, 0.66, 0.26, false),
            (6, "drone", voice, 0., 0.72, 0.32, false),
        ];
        let mut p = Parts::default();
        let doum = stroke("darbuka", "doum");
        let tek = stroke("darbuka", "tek");
        for cycle in 0..15 {
            let at = f64::from(cycle) * 16.;
            let movement = cycle / 3;
            let open = (3..14).contains(&cycle);
            let peak = movement == 3;
            for half in 0..2 {
                let start = at + f64::from(half) * 8.;
                p.tone(3, start, 7.9, sa - 12., 0.57);
                p.tone(3, start + 0.13, 7.65, sa - 5., 0.33);
                if cycle % 3 != 1 || peak {
                    p.tone(6, start, 7.7, sa - if half == 0 { 12. } else { 5. }, 0.46);
                }
                if half == 0 || *self == Self::Leaf {
                    if *self == Self::Leaf {
                        p.hit(5, start, 0.5, stroke("tapan", "boom"), 0.67);
                    } else {
                        p.tone(
                            5,
                            start,
                            4.,
                            sa + if *self == Self::Sky { -12. } else { 12. },
                            0.44,
                        );
                    }
                }
                if open {
                    for i in 0..8 {
                        let t = start + f64::from(i);
                        let empty = if *self == Self::Leaf {
                            i >= 4
                        } else {
                            half == 1 && i < 4
                        };
                        if *self == Self::Sky {
                            if i % 4 == 0 {
                                p.tone(4, t, 3., sa + if empty { 7. } else { 0. }, 0.45);
                            }
                        } else {
                            let low = !empty && matches!(i, 0 | 3 | 4 | 6);
                            p.hit(
                                4,
                                t,
                                0.28,
                                if low { doum } else { tek },
                                if i % 4 == 0 { 0.62 } else { 0.36 },
                            );
                            if peak && i % 2 == 1 {
                                p.hit(4, t + 0.5, 0.2, tek, 0.26);
                            }
                        }
                    }
                }
                let phrase = if cycle == 14 {
                    3
                } else {
                    (cycle + half + movement) % 4
                };
                let notes = phrases.get(phrase as usize).copied().unwrap_or_default();
                let mut t = start;
                for (i, (step, dur)) in notes
                    .into_iter()
                    .zip([1.5, 0.5, 1., 0.5, 1.5, 0.5, 0.5, 2.])
                    .enumerate()
                {
                    let pitch = sa + f32::from(step);
                    if open || dur >= 1. {
                        let lead = if half == 1 && !peak { 2 } else { 1 };
                        p.tone_human(
                            lead,
                            t,
                            dur - 0.08,
                            pitch,
                            if dur >= 1. { 0.72 } else { 0.52 },
                        );
                    }
                    if peak || (i % 2 == 0 && movement == 2) {
                        p.tone_human(2, t + 0.25, 0.24, pitch - 12., 0.43);
                    }
                    t += dur;
                }
            }
        }
        p.sort();
        build_song(
            self.bpm(),
            Bus {
                lofi: 0.,
                echo: 0.12,
                level: 0.85,
            },
            60,
            &specs,
            |id| p.of(id).to_vec(),
        )
    }
    fn bars(&self) -> f64 {
        60.
    }
    fn groove(&self) -> (f64, f64) {
        (36., 48.)
    }
    fn ride(&self, _: f64, _: &mut Seq) {}
    fn gain(&self, b: f64) -> f32 {
        2.4 * b.min((240. - b) / 6.).clamp(0., 1.) as f32
    }
}
