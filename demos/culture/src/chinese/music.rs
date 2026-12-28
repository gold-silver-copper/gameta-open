use engine::music::{Parts, Score};
use synth::sheet::{Bus, Sheet, Sound, build_sheet};

pub enum Music {
    Ink,
    Bronze,
    Timber,
}

impl Music {
    fn voices(&self) -> &'static [&'static str] {
        match self {
            Self::Ink => &["flute", "kanun", "strings", "strings", "temple bell"],
            Self::Bronze => &[
                "gong", "gong", "bell", "mokugyo", "timpani", "strings", "horn",
            ],
            Self::Timber => &["kanun", "bansuri", "mokugyo", "vibes", "bell", "strings"],
        }
    }
}

impl Score for Music {
    fn sheet(&self) -> Sheet {
        let specs: Vec<_> = self
            .voices()
            .iter()
            .enumerate()
            .map(|(i, &name)| {
                let pan = match i % 3 {
                    1 => -0.31,
                    2 => 0.28,
                    _ => 0.,
                };
                (
                    i as u64,
                    name,
                    name,
                    pan,
                    0.46,
                    if i == 0 { 0.56 } else { 0.38 },
                )
            })
            .collect();
        let mut p = Parts::default();
        // Relative Gong and Yu on the same five pitches. Each twelve-bar
        // panel has a four-bar call, varied response and thinning cadence.
        let (bpm, call) = match self {
            Self::Ink => (80., [72., 76., 79., 74., 69., 67., 64., 60.]),
            Self::Bronze => (76., [57., 52., 48., 55., 52., 50., 48., 45.]),
            Self::Timber => (92., [60., 67., 69., 72., 76., 74., 67., 60.]),
        };
        for bar in 0_usize..60 {
            let at = 4. * bar as f64;
            let panel = bar / 12;
            let degree = match bar % 12 {
                n @ 0..=7 => n,
                n => n - 4,
            };
            let note = |offset: usize| call.get((degree + offset) % 8).copied().unwrap_or(60.);
            let root = note(0);
            let busy = (1..=3).contains(&panel) && bar % 12 < 10;
            // (The wooden fish: it has one stroke.)
            let (fish, len, loud, knocks): (_, _, _, &[f64]) = match self {
                Self::Bronze if busy => (3, 0.3, 0.47, &[0.25, 1.75, 3.25]),
                Self::Timber if busy => (2, 0.24, 0.36, &[0., 0.75, 1.5, 2., 3.]),
                Self::Timber => (2, 0.24, 0.36, &[0.]),
                _ => (0, 0., 0., &[]),
            };
            for dt in knocks {
                p.hit(fish, at + dt, len, Sound::Stroke("hit"), loud);
            }
            let mut play = |id, dt, len, key, loud| p.tone_human(id, at + dt, len, key, loud);
            match self {
                Self::Ink => {
                    if bar % 4 == 0 {
                        play(4, 0., 3., 79., 0.4);
                    }
                    if bar % 2 == 0 {
                        play(2, 0., 7.7, if bar % 8 == 4 { 45. } else { 36. }, 0.52);
                    }
                    play(1, 0., 1.5, root - 12., 0.6);
                    if busy {
                        play(3, 0., 3.8, root - 12., 0.32);
                        play(1, 2.5, 0.9, note(2), 0.43);
                    }
                    if bar % 4 != 3 {
                        play(0, 0.5, 1.85, root, 0.68);
                        play(0, 2.5, 1.25, note(if panel == 2 { 3 } else { 1 }), 0.59);
                    }
                }
                Self::Bronze => {
                    if bar % 3 == 0 {
                        play(0, 0., 3.8, 45., 0.6);
                    } else {
                        play(1, 1.5, 2.2, root, 0.49);
                    }
                    play(5, 0., 3.9, root - 12., 0.57);
                    play(2, 3., 0.8, note(2) + 12., 0.48);
                    if busy {
                        for dt in [0., 1.5, 3.] {
                            play(4, dt, 0.72, root - 12., 0.61);
                        }
                        if bar % 2 == 0 {
                            play(6, 0.5, 2.9, root, 0.55);
                        }
                    }
                }
                Self::Timber => {
                    play(5, 0., 3.85, root - 12., 0.4);
                    if bar % 3 == 0 {
                        play(4, 0., 2., 72., 0.42);
                    }
                    for (i, dt) in [0., 0.75, 1.5, 2., 3.].into_iter().enumerate() {
                        play(0, dt, 0.44, note(i), 0.62);
                    }
                    if busy {
                        play(1, 0.25, 2.5, root, 0.64);
                        play(3, 2.75, 1., note(1) + 12., 0.5);
                    }
                }
            }
        }
        p.sort();
        build_sheet(
            bpm,
            Bus {
                tape: 0.,
                echo: 0.13,
                level: 0.83,
            },
            &specs,
            |id| p.of(id).to_vec(),
        )
    }
    fn bars(&self) -> f64 {
        60.
    }
    fn groove(&self) -> (f64, f64) {
        (24., 48.)
    }
    fn gain(&self, beat: f64) -> f32 {
        2.4 * beat.min((240. - beat) / 8.).clamp(0., 1.) as f32
    }
}

#[test]
fn parts_and_phrases() {
    use engine::music::{BAR, render_slice, rms};
    for score in [&Music::Ink, &Music::Bronze, &Music::Timber] {
        let song = score.sheet();
        assert_eq!(song.players.len(), score.voices().len());
        for track in song.players {
            let notes = track.notes;
            assert!(!notes.is_empty());
            assert!(notes.windows(2).all(|p| p[0].at <= p[1].at));
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= 60 * BAR && (0.0..=1.0).contains(&n.loud));
                if let Sound::Pitch(key) = n.sound {
                    assert!([0., 2., 4., 7., 9.].contains(&(key % 12.)));
                }
            }
        }
        for t in super::starts(score) {
            let buf = render_slice(score, t, 1.4);
            assert!(buf.iter().all(|x| x.is_finite()) && rms(&buf) > 0.0001);
        }
    }
}
