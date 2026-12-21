//! D in-sen (lacquer and sea), F hirajoshi (cedar).
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Seq, Song};
#[derive(Clone, Copy)]
pub enum Suite {
    Kintsugi,
    Kumiko,
    Ukiyo,
}
const LACQUER: &[TrackSpec] = &[
    (1, "thread", "kanun", -0.24, 0.43, 0.52, false),
    (2, "kiln", "bowl", 0.18, 0.6, 0.4, false),
    (3, "light", "temple bell", 0.3, 0.75, 0.35, false),
    (4, "earth", "cello", 0., 0.36, 0.56, true),
    (5, "tap", "mokugyo", -0.36, 0.4, 0.39, false),
];
const CEDAR: &[TrackSpec] = &[
    (1, "splints", "kanun", 0.2, 0.33, 0.47, false),
    (2, "wind", "flute", -0.28, 0.48, 0.46, true),
    (3, "echo", "bansuri", 0.32, 0.42, 0.48, true),
    (4, "paper", "strings", 0., 0.54, 0.38, false),
    (5, "join", "mokugyo", 0.14, 0.29, 0.39, false),
    (6, "flecks", "vibes", -0.21, 0.6, 0.38, false),
];
const SEA: &[TrackSpec] = &[
    (1, "spray", "kanun", 0.24, 0.42, 0.45, false),
    (2, "wind", "flute", -0.28, 0.46, 0.5, true),
    (3, "horizon", "gong", 0.32, 0.8, 0.4, false),
    (4, "current", "strings", 0., 0.6, 0.44, false),
    (5, "breaker", "tapan", -0.16, 0.36, 0.62, false),
    (6, "swell", "timpani", 0., 0.5, 0.5, false),
];
impl Score for Suite {
    fn bars(&self) -> f64 {
        50.
    }
    fn groove(&self) -> (f64, f64) {
        (30., 40.)
    }
    fn ride(&self, _: f64, _: &mut Seq) {}
    fn gain(&self, beat: f64) -> f32 {
        ((200. - beat) / 6.).clamp(0., 1.) as f32
    }
    fn song(&self) -> Song {
        let (bpm, band, tonic, second, third, last) = match self {
            Self::Kintsugi => (crate::japanese::Kintsugi::BPM, LACQUER, 50., 1., 5., 10.),
            Self::Kumiko => (crate::japanese::Kumiko::BPM, CEDAR, 53., 2., 3., 8.),
            Self::Ukiyo => (crate::japanese::Ukiyo::BPM, SEA, 50., 1., 5., 10.),
        };
        let mut p = Parts::default();
        for bar in 0..50 {
            let t = bar as f64 * 4.;
            let act = bar / 10;
            let k = bar % 10;
            let (a, b) = match k {
                0 => (0., second),
                1 => (third, 7.),
                2 => (last, 7.),
                3 => (third, second),
                4 => (0., 7.),
                5 => (12., last),
                6 => (7., third),
                7 => (second, third),
                8 => (7., second),
                _ => (0., 0.),
            };
            let root = tonic
                + if k == 9 {
                    0.
                } else if act == 2 {
                    b
                } else {
                    a
                };
            let reply = tonic + if act == 2 { a } else { b };
            let strong = matches!(act, 1 | 3);
            let bass = tonic - 12. + if matches!(k, 2 | 5 | 8) { 7. } else { 0. };
            p.tone(4, t, 3.85, bass, 0.62);
            if bar == 49 {
                p.tone(1, t, 3.5, tonic + 12., 0.65);
                break;
            }
            match self {
                Self::Kintsugi => {
                    if k % 2 == 0 {
                        p.tone(2, t, 5.4, root, 0.61);
                    }
                    if k == 0 || k == 7 {
                        p.tone(3, t + 0.5, 5., reply + 12., 0.54);
                    }
                    p.tone_human(1, t + 0.75, 1.45, root + 12., 0.73);
                    if k != 9 {
                        p.tone(1, t + 2.5, 1., reply + 12., 0.51);
                    }
                    if strong {
                        p.hit(5, t + 3.25, 0.4, stroke("mokugyo", "hit"), 0.58);
                        p.tone(1, t + 2.38, 0.1, root + 12., 0.44);
                    }
                }
                Self::Kumiko => {
                    let wind = if k % 4 < 2 { 2 } else { 3 };
                    p.tone_human(wind, t + 0.25, 1.6, root + 12., 0.66);
                    p.tone(wind, t + 2., 1.5, reply + 12., 0.55);
                    for (i, n) in [root, tonic + 7., reply, tonic + 12., reply, tonic + 7.]
                        .into_iter()
                        .enumerate()
                    {
                        if strong || i % 2 == 0 {
                            p.tone_human(1, t + i as f64 * 0.625, 0.57, n, 0.64);
                        }
                    }
                    if k % 2 == 1 {
                        p.tone(6, t + 1.5, 2., reply + 24., 0.46);
                    }
                    p.hit(5, t + 3.5, 0.3, stroke("mokugyo", "hit"), 0.48);
                }
                Self::Ukiyo => {
                    if k == 0 {
                        p.tone(3, t, 7., tonic - 12., 0.72);
                    }
                    if k < 8 {
                        p.tone(2, t + 0.5, 2.85, reply + 12., 0.6);
                    }
                    p.tone(6, t, 1.3, bass, 0.64);
                    for dt in [0., 1.5, 3.] {
                        if strong || dt == 0. {
                            p.hit(5, t + dt, 0.75, stroke("tapan", "boom"), 0.76);
                        }
                    }
                    for (i, n) in [
                        tonic,
                        root,
                        reply,
                        root + 12.,
                        reply + 12.,
                        tonic + 12.,
                        reply,
                        root,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if act == 3 || i < 4 {
                            p.tone_human(1, t + i as f64 * 0.5, 0.49, n, 0.6);
                        }
                    }
                }
            }
        }
        p.sort();
        build_song(
            bpm,
            Bus {
                lofi: 0.,
                echo: 0.15,
                level: 0.78,
            },
            50,
            band,
            |id| p.of(id).to_vec(),
        )
    }
}
#[test]
fn scores_are_playable_and_modal() {
    for (suite, voices, tonic, mode) in [
        (Suite::Kintsugi, 5, 50, [0, 1, 5, 7, 10]),
        (Suite::Kumiko, 6, 53, [0, 2, 3, 7, 8]),
        (Suite::Ukiyo, 6, 50, [0, 1, 5, 7, 10]),
    ] {
        let song = suite.song();
        assert_eq!(song.tracks.len(), voices);
        for track in song.tracks {
            let notes = track.all_notes();
            assert!(!notes.is_empty(), "{}", track.name);
            for n in notes {
                assert!(n.len > 0 && n.at + n.len <= 50 * engine::music::BAR);
                assert!(n.loud > 0. && n.loud <= 1.);
                if let synth::score::Sound::Pitch(m) = n.sound {
                    assert!((24.0..=96.).contains(&m));
                    assert!(mode.contains(&(m as i32 - tonic).rem_euclid(12)));
                }
            }
        }
        let buf = engine::music::solo_render(&suite.song(), 1, 0., 2.);
        assert!(engine::music::rms(&buf) > 1e-6 && buf.iter().all(|v| v.is_finite()));
    }
}
