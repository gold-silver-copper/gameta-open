//! A call from one ridge answered by the next. D Dorian with a raised
//! fourth, falling back to natural minor when the colour darkens.
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Song, seq::Seq};

pub struct Music;
pub const BPM: f32 = 80.;
pub const BARS: u32 = 64;
const TRACKS: [TrackSpec; 7] = [
    (1, "call", "fiddle", -0.17, 0.51, 0.53, true),
    (2, "answer", "strings", 0.2, 0.45, 0.54, true),
    (3, "open fifth", "strings", 0., 0.55, 0.29, false),
    (4, "dance", "pluck", 0.32, 0.33, 0.46, false),
    (5, "procession", "tapan", -0.06, 0.23, 0.37, false),
    (6, "hill", "choir", -0.25, 0.75, 0.32, false),
    (7, "dew", "bell", 0.42, 0.76, 0.22, false),
];

// (scale degree from D4, eighths). The lifted fourth resolves upward;
// the two answers land first on the fifth and then on the tonic.
const AIR: [&[(usize, u8)]; 8] = [
    &[(4, 3), (3, 1), (4, 2), (5, 2)],
    &[(6, 2), (5, 1), (4, 1), (2, 3)],
    &[(1, 1), (2, 1), (4, 2), (3, 1), (4, 3)],
    &[(5, 2), (4, 5)],
    &[(7, 3), (6, 1), (5, 2), (4, 2)],
    &[(2, 2), (3, 1), (4, 1), (1, 3)],
    &[(2, 3), (1, 1), (0, 2), (1, 2)],
    &[(0, 6)],
];

impl Score for Music {
    fn song(&self) -> Song {
        let mut p = Parts::default();
        let drum = stroke("tapan", "boom");
        for bar in 0..BARS {
            let at = 4. * f64::from(bar);
            let dark = (24..40).contains(&bar) || bar >= 56;
            let scale = if dark {
                [62., 64., 65., 67., 69., 70., 72., 74.]
            } else {
                [62., 64., 65., 68., 69., 71., 72., 74.]
            };
            let dance = (12..52).contains(&bar);
            let crest = (40..52).contains(&bar);
            let root = match bar % 8 {
                1 | 5 => 48.,
                4 if dark => 46.,
                6 => 45.,
                _ => 50.,
            };
            if bar % 2 == 0 {
                for n in [38., 45.] {
                    p.tone_human(3, at, 7.92, n, 0.55);
                }
                if dark || crest {
                    p.tone(6, at + 0.12, 7.6, root + 12., 0.5);
                }
            }
            if bar % 4 == 0 {
                p.tone(7, at, 2., if bar % 8 == 0 { 86. } else { 81. }, 0.48);
            }
            if dance {
                for (dt, interval) in [(0., 0.), (1.5, 7.), (3., 12.)] {
                    p.tone_human(4, at + dt, 0.68, root + interval, 0.68);
                    p.hit(5, at + dt, 0.33, drum, if dt == 0. { 0.68 } else { 0.34 });
                }
                if crest {
                    for dt in [0.5, 2., 3.5] {
                        p.tone_human(4, at + dt, 0.39, root + 19., 0.46);
                    }
                }
            }
            let low = bar < 4 || (bar % 8 >= 4 && !crest) || bar >= 60;
            let mut t = at;
            for &(degree, eighths) in AIR.get((bar % 8) as usize).copied().unwrap_or_default() {
                let note = scale.get(degree).copied().unwrap_or(62.);
                let dur = f64::from(eighths) * 0.5;
                let turn = bar % 8 == 2 && degree == 4 && dance;
                if turn {
                    p.tone_human(1, t, 0.11, note + 2., 0.49);
                }
                let shift = if turn { 0.125 } else { 0. };
                p.tone_human(
                    if low { 2 } else { 1 },
                    t + shift,
                    dur - shift - 0.04,
                    note - if low { 12. } else { 0. },
                    if eighths > 1 { 0.76 } else { 0.59 },
                );
                if crest && eighths > 1 {
                    p.tone_human(2, t, dur - 0.06, note - 12., 0.53);
                }
                t += dur;
            }
        }
        p.sort();
        build_song(
            BPM,
            Bus {
                lofi: 0.,
                echo: 0.12,
                level: 0.82,
            },
            BARS as usize,
            &TRACKS,
            |id| p.of(id).to_vec(),
        )
    }
    fn bars(&self) -> f64 {
        f64::from(BARS)
    }
    fn groove(&self) -> (f64, f64) {
        (40., 48.)
    }
    fn ride(&self, _beat: f64, _seq: &mut Seq) {}
    fn gain(&self, beat: f64) -> f32 {
        2.8 * beat.min((self.bars() * 4. - beat) / 6.).clamp(0., 1.) as f32
    }
}

#[test]
fn every_scene_sings() {
    use engine::music::{render_slice, rms};
    let song = Music.song();
    assert_eq!(song.tracks.len(), TRACKS.len());
    for t in crate::pysanka::timeline::scene_starts() {
        let buf = render_slice(&Music, t, 1.6);
        assert!(
            buf.iter().all(|s| s.is_finite()) && rms(&buf) > 0.0001,
            "silent at {t}"
        );
    }
}
