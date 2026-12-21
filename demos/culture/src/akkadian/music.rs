//! Original responses to the seven-string tuning tradition, not transcriptions.
use crate::akkadian::Panel;
use engine::music::{Parts, Score, TrackSpec, build_song, stroke};
use synth::score::{Bus, Song, seq::Seq};

const LAW: &[TrackSpec] = &[
    (1, "decree", "horn", -0.2, 0.55, 0.51, true),
    (2, "assembly", "dark choir", 0.24, 0.65, 0.42, false),
    (3, "stone", "cello", 0., 0.32, 0.45, false),
    (4, "seal", "timpani", 0., 0.47, 0.4, false),
    (5, "stylus", "darbuka", 0.22, 0.26, 0.38, false),
];
const WAY: &[TrackSpec] = &[
    (1, "glaze", "kanun", -0.27, 0.35, 0.52, false),
    (2, "swifts", "flute", 0.3, 0.51, 0.45, true),
    (3, "lapis", "strings", 0., 0.4, 0.34, false),
    (4, "stride", "tapan", -0.12, 0.3, 0.42, false),
    (5, "claws", "darbuka", 0.23, 0.25, 0.45, false),
    (6, "gate", "horn", 0., 0.65, 0.43, true),
];
const SKY: &[TrackSpec] = &[
    (1, "orbits", "kanun", -0.27, 0.63, 0.44, false),
    (2, "wind", "bansuri", 0.22, 0.65, 0.5, true),
    (3, "horizon", "cello", 0., 0.47, 0.45, false),
    (4, "venus", "bell", 0.38, 0.74, 0.28, false),
    (5, "eclipse", "gong", 0., 0.73, 0.32, false),
    (6, "watch", "chant", -0.15, 0.69, 0.37, true),
];

impl Panel {
    fn ensemble(self) -> (&'static [TrackSpec], f32) {
        match self {
            Self::Law => (LAW, 78.),
            Self::Way => (WAY, 94.),
            Self::Sky => (SKY, 83.),
        }
    }
}

impl Score for Panel {
    fn song(&self) -> Song {
        let (tracks, bpm) = self.ensemble();
        let mut p = Parts::default();
        let doum = stroke("darbuka", "doum");
        let tek = stroke("darbuka", "tek");
        let boom = stroke("tapan", "boom");
        for bar in 0..60u32 {
            let at = f64::from(bar) * 4.;
            let reply = bar % 4 >= 2;
            let crest = (36..48).contains(&bar);
            let middle = (12..52).contains(&bar);
            let root = match self {
                Self::Law => 38.,
                Self::Way => 43.,
                Self::Sky => 41.,
            };
            let bass = root
                + match bar % 8 {
                    2 | 3 => -2.,
                    5 => 5.,
                    6 => -5.,
                    _ => 0.,
                };
            p.tone_human(3, at, 3.88, bass, 0.6);
            if bar % 2 == 0 {
                p.tone_human(3, at, 7.89, root + 7., 0.41);
            }
            match self {
                Self::Law => {
                    let call = match bar % 4 {
                        0 => [(0., 1.4, 7.), (1.5, 0.46, 8.), (2., 1.82, 7.)],
                        1 => [(0., 0.9, 5.), (1., 0.94, 3.), (2., 1.5, 1.)],
                        2 => [(0., 0.91, 0.), (1., 1.43, 5.), (2.5, 1.4, 3.)],
                        _ => [(0., 0.44, 3.), (0.5, 0.45, 1.), (1., 2.85, 0.)],
                    };
                    for (dt, len, n) in call {
                        p.tone_human(
                            if reply { 2 } else { 1 },
                            at + dt,
                            len,
                            root + 12. + n,
                            0.71,
                        );
                    }
                    if crest {
                        p.tone(2, at, 3.8, bass + 24., 0.38);
                    }
                    if bar % 4 == 0 || middle {
                        p.tone_human(4, at, 1.4, bass, 0.64);
                    }
                    if middle {
                        for dt in [1.5, 2., 3.5] {
                            p.hit(5, at + dt, 0.28, if dt == 2. { doum } else { tek }, 0.52);
                        }
                    }
                }
                Self::Way => {
                    let run = if reply {
                        [12., 10., 9., 7., 5., 4., 2., 0.]
                    } else {
                        [0., 7., 4., 5., 7., 9., 7., 4.]
                    };
                    for (i, n) in run.into_iter().enumerate() {
                        if middle || i % 2 == 0 {
                            p.tone_human(1, at + i as f64 * 0.5, 0.43, root + 12. + n, 0.68);
                        }
                    }
                    if reply || crest {
                        for (dt, n, len) in [
                            (0., 7., 1.42),
                            (1.5, 9., 0.42),
                            (2., if reply { 4. } else { 12. }, 1.86),
                        ] {
                            p.tone_human(2, at + dt, len, root + 24. + n, 0.59);
                        }
                    }
                    if middle {
                        for dt in [0., 1.5, 3.] {
                            p.hit(4, at + dt, 0.35, boom, 0.66);
                            p.hit(5, at + dt + 0.5, 0.25, tek, 0.55);
                        }
                    }
                    if bar % 4 == 0 || crest {
                        p.tone_human(6, at, 2.85, bass + 12., 0.6);
                    }
                }
                Self::Sky => {
                    // A five-eighth orbit drifts through the four-beat watch.
                    for i in 0..8 {
                        let k = bar * 8 + i;
                        let n = match k % 5 {
                            0 => 0.,
                            1 => 7.,
                            2 => 14.,
                            3 => 10.,
                            _ => 3.,
                        };
                        if k % 5 < 2 || crest {
                            p.tone_human(1, at + f64::from(i) * 0.5, 0.47, root + 24. + n, 0.53);
                        }
                    }
                    if reply {
                        p.tone_human(2, at, 1.35, root + 29., 0.63);
                        p.tone_human(
                            2,
                            at + 1.5,
                            2.35,
                            root + if bar % 2 == 0 { 27. } else { 24. },
                            0.58,
                        );
                    }
                    if bar % 3 == 0 {
                        p.tone_human(4, at, 1.85, root + 31., 0.51);
                    }
                    if bar % 12 == 0 {
                        p.tone(5, at, 5., root, 0.63);
                    }
                    if middle && !reply {
                        p.tone(6, at, 3.85, bass + 12., 0.52);
                    }
                }
            }
        }
        p.sort();
        build_song(
            bpm,
            Bus {
                lofi: 0.,
                echo: 0.14,
                level: 0.83,
            },
            60,
            tracks,
            |id| p.of(id).to_vec(),
        )
    }
    fn bars(&self) -> f64 {
        60.
    }
    fn groove(&self) -> (f64, f64) {
        (36., 44.)
    }
    fn ride(&self, _: f64, _: &mut Seq) {}
    fn gain(&self, beat: f64) -> f32 {
        2.55 * beat.min((240. - beat) / 7.).clamp(0., 1.) as f32
    }
}

#[test]
fn every_instrument_plays_in_bounds() {
    use engine::music::BAR;
    for panel in [Panel::Law, Panel::Way, Panel::Sky] {
        let song = panel.song();
        assert_eq!(song.tracks.len(), panel.ensemble().0.len());
        for track in song.tracks {
            let notes: Vec<_> = track.clips.iter().flat_map(|c| c.notes.iter()).collect();
            assert!(!notes.is_empty(), "{}", track.name);
            assert!(notes.windows(2).all(|n| n[0].at <= n[1].at));
            assert!(
                notes.iter().all(|n| n.len > 0
                    && n.at + n.len <= 60 * BAR
                    && (0.0..=1.0).contains(&n.loud))
            );
        }
    }
}
