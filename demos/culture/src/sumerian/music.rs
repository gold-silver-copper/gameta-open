//! Modern modal variations, not reconstructions of ancient performances.
use crate::sumerian::Work;
use engine::music::{Parts, Score};
use synth::sheet::{Bus, Seat, Sheet, Sound, build_sheet};

pub const BPM: f32 = 68.;
pub const BARS: u32 = 48;
impl Work {
    fn instruments(self) -> &'static [&'static str] {
        match self {
            Self::Tablet => &["kanun", "struck darbuka", "bansuri", "dark choir", "pluck"],
            Self::Temple => &["horn", "tapan", "chant", "strings", "timpani", "subbass"],
            Self::Seal => &[
                "kanun",
                "struck darbuka",
                "flute",
                "strings",
                "gong",
                "bell",
            ],
        }
    }
}
impl Score for Work {
    fn sheet(&self) -> Sheet {
        let mut p = Parts::default();
        let specs: Vec<Seat> = self
            .instruments()
            .iter()
            .zip(1..)
            .map(|(&name, id)| {
                let pan = match id {
                    1 => -0.21,
                    3 => 0.22,
                    5 => 0.13,
                    _ => 0.,
                };
                (
                    id,
                    name,
                    name,
                    pan,
                    if id == 2 { 0.22 } else { 0.48 },
                    match name {
                        "chant" => 0.469,
                        "dark choir" => 0.293,
                        _ if id < 4 => 0.52,
                        _ => 0.31,
                    },
                )
            })
            .collect();
        let (low, high) = if matches!(self, Self::Temple) {
            (Sound::Stroke("boom"), Sound::Stroke("switch"))
        } else {
            (Sound::Stroke("doum"), Sound::Stroke("tek"))
        };
        // Eighth-note cells: a reed's short-long cut, a procession and a revolving 3+3+2.
        let (root, mode, cell): (f32, [i32; 7], &[(usize, u8)]) = match self {
            Self::Tablet => (
                62.,
                [0, 1, 3, 5, 7, 8, 10],
                &[(4, 1), (3, 2), (1, 1), (2, 1), (1, 1), (0, 2)],
            ),
            Self::Temple => (
                50.,
                [0, 2, 3, 5, 7, 9, 10],
                &[(0, 3), (4, 1), (5, 2), (4, 2)],
            ),
            Self::Seal => (
                65.,
                [0, 2, 4, 5, 7, 9, 10],
                &[(4, 2), (6, 1), (5, 2), (3, 1), (2, 2)],
            ),
        };
        for bar in 0..BARS {
            let at = 4. * f64::from(bar);
            let degree = match bar % 8 {
                1 | 4 => 2,
                2 | 5 => 3,
                6 => 1,
                _ => 0,
            };
            let note = |i: usize| {
                root + mode.get(i % 7).copied().unwrap_or_default() as f32 + 12. * (i / 7) as f32
            };
            let bass = note(degree) - 12.;
            let full = (24..40).contains(&bar);
            let answer = bar % 4 >= 2;
            let mut t = at;
            for &(step, eighths) in cell {
                let dur = 0.5 * f64::from(eighths);
                let key = if bar % 8 == 7 {
                    0
                } else if answer {
                    6 - step
                } else {
                    step + degree
                };
                if bar % 8 != 7 || t == at {
                    p.tone_human(
                        if answer { 3 } else { 1 },
                        t,
                        if bar % 8 == 7 { 3.6 } else { dur * 0.91 },
                        note(key),
                        0.67,
                    );
                    if full {
                        p.tone(1, t + 0.05, dur * 0.74, note(key) - 12., 0.39);
                    }
                }
                t += dur;
            }
            if bar >= 4 {
                p.tone(4, at, 3.94, bass, 0.55);
            }
            if (8..44).contains(&bar) {
                p.hit(2, at, 0.45, low, 0.81);
                for off in [1.5, 3., 3.5] {
                    if full || off < 3.5 {
                        p.hit(2, at + off, 0.32, high, 0.53);
                    }
                }
            }
            match self {
                Self::Tablet => {
                    for off in [0., 1., 2.5] {
                        p.tone(
                            5,
                            at + off,
                            0.47,
                            if off == 1. { bass + 7. } else { bass },
                            0.58,
                        );
                    }
                }
                Self::Temple => {
                    p.tone(5, at, 1.8, bass, 0.68);
                    if full {
                        p.tone(5, at + 2., 1.5, bass + 7., 0.52);
                    }
                    if (12..44).contains(&bar) {
                        p.tone(6, at, 3.8, bass - 12., 0.45);
                    }
                }
                Self::Seal => {
                    if bar % 4 == 0 {
                        p.tone(5, at, 3.8, bass, 0.6);
                    }
                    if answer {
                        p.tone(6, at + 2.5, 1.4, note(4 + degree) + 12., 0.41);
                    }
                }
            }
        }
        p.sort();
        build_sheet(
            BPM,
            Bus {
                tape: 0.,
                echo: 0.13,
                level: 0.85,
            },
            &specs,
            |id| p.of(id).to_vec(),
        )
    }
    fn bars(&self) -> f64 {
        f64::from(BARS)
    }
    fn groove(&self) -> (f64, f64) {
        (24., 32.)
    }
    fn gain(&self, beat: f64) -> f32 {
        2.4 * beat.min((self.bars() * 4. - beat) / 5.).clamp(0., 1.) as f32
    }
}

#[test]
fn scored_parts_and_scene_audio() {
    use engine::music::{BAR, render_slice, rms};
    for work in [&Work::Tablet, &Work::Temple, &Work::Seal] {
        let song = work.sheet();
        assert_eq!(song.players.len(), work.instruments().len());
        for track in song.players {
            let notes = track.notes;
            assert!(!notes.is_empty(), "{}", track.name);
            assert!(
                notes.iter().all(|n| n.len > 0
                    && n.at + n.len <= BARS * BAR
                    && (0.0..=1.0).contains(&n.loud))
            );
        }
        for t in crate::sumerian::starts() {
            let samples = render_slice(work, t, 1.2);
            assert!(samples.iter().all(|v| v.is_finite()) && rms(&samples) > 0.0001);
        }
    }
}
