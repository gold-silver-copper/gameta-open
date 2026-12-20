//! Six sets of choices, not six composers. Masks read right to left:
//! the low bit strikes the downbeat. Each pair is a call and an answer.
use super::genre::{
    BandSpec, Feel, Figure::*, FormSpec, GenreSpec, HarmonySpec, PartSpec, Pulse, RhythmSpec,
    SectionSpec, Shape::*, VoiceSpec,
};
use super::{
    Band, KitPlayer, ListedPlayer, PadPlayer, RoleMask, Scale::*, electric, electronic, plain_desk,
};
use crate::score::{
    Role::{self, *},
    Strip,
};
use fx::desk::Track;
use instruments::{
    Kind::*,
    node::{
        self,
        Drum::{self, *},
        band, bowed, kit, pad, struck,
    },
};

const FULL: RoleMask = RoleMask::ALL;
const AIR: RoleMask = RoleMask::NONE.with(Pad).with(Lead).with(Colour);
const TRIO: RoleMask = RoleMask::NONE.with(Bass).with(Lead).with(Chords);
const RIFF: RoleMask = RoleMask::NONE.with(Bass).with(Drums).with(Chords);
const TIME: f32 = crate::settings::Length::USUAL as f32;
const SPACE: &[(Role, f32)] = &[(Open, 0.35), (Quiet, 0.42), (Lift, 0.7), (Close, 0.45)];
const MARCH: &[(Role, f32)] = &[(Open, 0.6), (Quiet, 0.55), (Lift, 0.85), (Close, 0.5)];
const fn section(
    name: &'static str,
    role: Role,
    bars: u16,
    energy: f32,
    active: RoleMask,
) -> SectionSpec {
    SectionSpec {
        name,
        role,
        bars,
        energy,
        active,
    }
}
const fn lane(drum: Drum, call: u32, answer: u32, velocity: f32) -> Pulse {
    Pulse {
        drum,
        masks: [call, answer],
        velocity,
    }
}
const ROOT: PartSpec = PartSpec {
    figure: Root,
    range: (26, 49),
    masks: [0x1111, 0x1151],
    density: 1.0,
    octave: 0.08,
    short: 0.0,
    accent: 0.42,
    joined: 0.2,
    glide: 0.0,
};
const KEYS: PartSpec = PartSpec {
    figure: Stack,
    range: (46, 69),
    masks: [0x0101, 0x0141],
    density: 0.85,
    short: 0.18,
    joined: 0.0,
    octave: 0.0,
    ..ROOT
};
const THEME: PartSpec = PartSpec {
    figure: Motif,
    range: (61, 84),
    density: 0.89,
    joined: 0.48,
    accent: 0.3,
    ..ROOT
};
const HELD: PartSpec = PartSpec {
    figure: Sustain,
    range: (48, 71),
    octave: 0.0,
    joined: 0.0,
    ..ROOT
};
const SPARK: PartSpec = PartSpec {
    figure: Arpeggio,
    range: (68, 91),
    masks: [0x0440, 0x4004],
    density: 0.58,
    short: 0.42,
    joined: 0.0,
    ..ROOT
};

pub const TRAP: GenreSpec = GenreSpec {
    name: "trap",
    form: FormSpec {
        tempo: (130.0, 160.0),
        key: (3, 10),
        target_secs: TIME,
        sections: &[
            section("intro", Open, 4, 0.3, AIR),
            section("verse", Hard, 16, 0.84, FULL),
            section("hook", Hard, 8, 0.96, RIFF.with(Colour)),
            section("breakdown", Quiet, 8, 0.42, AIR.with(Drums)),
            section("return", Hard, 16, 1.0, FULL),
            section("outro", Close, 4, 0.35, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian],
        rows: &[[0, 0, 5, 6], [0, 2, 5, 4], [0, 1, 0, 6]],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        groove: &[
            lane(Kick, 0x0441, 0x2041, 0.98),
            lane(Clap, 0x0100, 0x0100, 0.83),
            lane(Hat, 0x5555, 0x5d55, 0.62),
            lane(OpenHat, 0, 0x0400, 0.57),
            lane(Cowbell, 0x0400, 0x0040, 0.43),
        ],
        roll: 0.48,
        roll_rate: 12,
        fill: 0.4,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0441, 0x2041],
            glide: 0.38,
            octave: 0.17,
            ..ROOT
        },
        chords: PartSpec {
            density: 0.58,
            masks: [1, 0x0041],
            ..KEYS
        },
        lead: PartSpec {
            density: 0.45,
            ..THEME
        },
        pad: HELD,
        colour: SPARK,
        lengths: &[4, 6, 8, 8],
        riser: false,
    },
    band: BandSpec {
        players: bells,
        decay: 1.55,
        drive: 0.24,
    },
};

pub const DUBSTEP: GenreSpec = GenreSpec {
    name: "dubstep",
    form: FormSpec {
        tempo: (138.0, 150.0),
        key: (2, 7),
        target_secs: TIME,
        sections: &[
            section("intro", Open, 8, 0.35, AIR.with(Drums)),
            section("build", Lift, 8, 0.82, FULL),
            section("gap", Gap, 1, 0.0, RoleMask::NONE),
            section("drop", Hard, 24, 0.94, RIFF),
            section("breakdown", Quiet, 12, 0.43, AIR),
            section("build", Lift, 8, 0.86, FULL),
            section("gap", Gap, 1, 0.0, RoleMask::NONE),
            section("drop", Hard, 24, 1.0, RIFF.with(Lead)),
            section("outro", Close, 8, 0.37, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian],
        rows: &[[0, 5, 3, 0], [0, 0, 6, 5]],
        shapes: &[Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 2,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        groove: &[
            lane(Kick, 0x401, 0x481, 1.0),
            lane(Hat, 0x5555, 0x1555, 0.6),
            lane(OpenHat, 0, 0x4000, 0.64),
            lane(Crash, 1, 0, 0.77),
        ],
        roll: 0.08,
        roll_rate: 8,
        fill: 0.9,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x1101, 0x4511],
            joined: 0.82,
            glide: 0.26,
            octave: 0.2,
            ..ROOT
        },
        chords: PartSpec {
            figure: Arpeggio,
            range: (30, 53),
            masks: [0x1141, 0x0505],
            short: 0.23,
            glide: 0.25,
            joined: 0.7,
            ..ROOT
        },
        lead: THEME,
        pad: HELD,
        colour: SPARK,
        lengths: &[4, 4, 8, 8],
        riser: true,
    },
    band: BandSpec {
        players: electronic,
        decay: 3.5,
        drive: 0.36,
    },
};

const CHUG: PartSpec = PartSpec {
    masks: [0x498b, 0x9165],
    short: 0.88,
    accent: 0.67,
    octave: 0.0,
    joined: 0.0,
    ..ROOT
};
pub const THALL: GenreSpec = GenreSpec {
    name: "thall",
    form: FormSpec {
        tempo: (85.0, 135.0),
        key: (3, 7),
        target_secs: TIME,
        sections: &[
            section("pickup", Open, 2, 0.55, RIFF),
            section("riff", Hard, 8, 0.95, RIFF.with(Lead)),
            section("void", Quiet, 4, 0.35, AIR),
            section("breakdown", Hard, 8, 1.0, FULL),
            section("riff", Hard, 8, 0.95, RIFF),
            section("end", Close, 2, 0.55, TRIO),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Phrygian, Locrian, Chromatic],
        rows: &[[0, 0, 1, 0], [0, 1, 0, 3]],
        shapes: &[Semitones(&[0, 7]), Semitones(&[0, 1])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        groove: &[
            lane(Kick, 0x498b, 0x9165, 1.0),
            lane(China, 0x0111, 0x0101, 0.78),
            lane(Ghost, 0x40, 0x2000, 0.45),
            lane(FloorTom, 0, 0x4000, 0.71),
        ],
        roll: 0.0,
        roll_rate: 8,
        fill: 0.74,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: CHUG,
        chords: PartSpec {
            figure: Stack,
            range: (27, 50),
            glide: 0.09,
            ..CHUG
        },
        lead: PartSpec {
            density: 0.38,
            glide: 0.45,
            range: (68, 91),
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.2,
            ..SPARK
        },
        lengths: &[3, 4, 6, 8],
        riser: false,
    },
    band: BandSpec {
        players: electric,
        decay: 1.15,
        drive: 0.33,
    },
};

fn bells() -> Band {
    let keys = |role, name| ListedPlayer {
        role,
        name,
        recipe: node::Grand::new(),
        pitch: None,
    };
    Band::with_desk("bells and sub", plain_desk())
        .seat(
            KitPlayer::new(kit::TR808, 1),
            Strip::plain(Track {
                level: -4.0,
                ..Track::LOW
            }),
        )
        .seat(
            ListedPlayer {
                role: Bass,
                name: "808",
                recipe: node::Band::new(band::SUB_808),
                pitch: Some(node::Band::PITCH),
            },
            Strip::plain(Track {
                level: -3.0,
                ..Track::LOW
            }),
        )
        .seat(
            keys(Chords, "piano"),
            Strip::plain(Track {
                level: -6.0,
                room: Some(-14.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            keys(Lead, "keys"),
            Strip::plain(Track {
                level: -5.0,
                room: Some(-12.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            PadPlayer {
                role: Pad,
                name: "pad",
                setting: pad::WARM.pad,
            },
            Strip::plain(Track {
                level: -10.0,
                room: Some(-10.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            ListedPlayer {
                role: Colour,
                name: "music box",
                recipe: node::Bars::new(struck::MUSIC_BOX),
                pitch: None,
            },
            Strip::plain(Track {
                level: -9.0,
                room: Some(-11.0),
                ..Track::PLAIN
            }),
        )
}

// Older colours share a keyboard, a drum room and a high bell. Either
// continuous strings or a square lead can sit over the harpsichord.
fn chamber() -> Band {
    let keys = |role, name, preset| ListedPlayer {
        role,
        name,
        recipe: node::Band::new(preset),
        pitch: Some(node::Band::PITCH),
    };
    Band::with_desk("chamber", plain_desk())
        .seat(
            KitPlayer::new(kit::STAGE, 0),
            Strip::plain(Track {
                level: -6.0,
                ..Track::LOW
            }),
        )
        .seat(
            keys(Bass, "continuo", band::PICKED_BASS),
            Strip::plain(Track::LOW),
        )
        .seat(
            keys(Chords, "plucked keys", band::HARPSICHORD),
            Strip::plain(Track {
                level: -7.0,
                room: Some(-14.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            PadPlayer {
                role: Pad,
                name: "strings",
                setting: pad::DARK.pad,
            },
            Strip::plain(Track {
                level: -10.0,
                room: Some(-9.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            ListedPlayer {
                role: Colour,
                name: "bell",
                recipe: node::Bars::new(struck::BELL),
                pitch: None,
            },
            Strip::plain(Track {
                level: -12.0,
                room: Some(-8.0),
                ..Track::PLAIN
            }),
        )
}
fn court() -> Band {
    chamber().seat(
        ListedPlayer {
            role: Lead,
            name: "violin",
            recipe: node::Strings::new(bowed::VIOLIN),
            pitch: Some(node::Strings::PITCH),
        },
        Strip::plain(Track {
            level: -5.0,
            room: Some(-11.0),
            ..Track::PLAIN
        }),
    )
}
fn castle() -> Band {
    chamber().seat(
        ListedPlayer {
            role: Lead,
            name: "square",
            recipe: node::Band::new(band::SQUARE_LEAD),
            pitch: Some(node::Band::PITCH),
        },
        Strip::plain(Track {
            level: -7.0,
            room: Some(-9.0),
            ..Track::PLAIN
        }),
    )
}

pub const DUNGEON_SYNTH: GenreSpec = GenreSpec {
    name: "dungeon synth",
    form: FormSpec {
        tempo: (70.0, 100.0),
        key: (0, 11),
        target_secs: TIME,
        sections: &[
            section("threshold", Open, 4, 0.3, AIR),
            section("theme", Quiet, 8, 0.55, TRIO.with(Pad)),
            section("march", Hard, 8, 0.8, FULL),
            section("interlude", Quiet, 4, 0.35, AIR),
            section("theme", Quiet, 8, 0.65, TRIO.with(Pad)),
            section("march", Hard, 8, 0.9, FULL),
            section("outro", Close, 4, 0.3, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Dorian, Phrygian],
        rows: &[[0, 5, 2, 6], [0, 3, 4, 0], [0, 6, 5, 4], [0, 2, 3, 4]],
        shapes: &[Degrees(&[0, 2, 4])],
        bars_per_chord: 2,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::Straight,
        groove: &[
            lane(Timpani, 0x11, 0x51, 0.88),
            lane(FloorTom, 0x04, 0x44, 0.73),
            lane(Ride, 0x55, 0x55, 0.52),
        ],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.45,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x101, 0x1101],
            range: (32, 55),
            ..ROOT
        },
        chords: PartSpec {
            figure: Arpeggio,
            masks: [0x5555, 0x5155],
            density: 1.0,
            ..KEYS
        },
        lead: PartSpec {
            range: (58, 81),
            joined: 0.74,
            ..THEME
        },
        pad: HELD,
        colour: SPARK,
        lengths: &[4, 4, 8, 8, 6, 12],
        riser: false,
    },
    band: BandSpec {
        players: castle,
        decay: 3.4,
        drive: 0.07,
    },
};

pub const BLACK_METAL: GenreSpec = GenreSpec {
    name: "black metal",
    form: FormSpec {
        tempo: (145.0, 180.0),
        key: (1, 9),
        target_secs: TIME,
        sections: &[
            section("intro", Open, 4, 0.45, AIR),
            section("verse", Hard, 16, 0.8, RIFF.with(Lead)),
            section("chorus", Hard, 16, 1.0, FULL),
            section("open", Quiet, 8, 0.35, AIR.with(Bass)),
            section("verse", Hard, 16, 0.85, RIFF.with(Lead)),
            section("chorus", Hard, 16, 1.0, FULL),
            section("outro", Close, 4, 0.5, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian, HarmonicMinor],
        rows: &[[0, 5, 6, 4], [0, 2, 5, 4], [0, 6, 5, 6], [0, 3, 5, 4]],
        shapes: &[Degrees(&[0, 4]), Degrees(&[0, 2])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 32,
        feel: Feel::Double,
        groove: &[
            lane(Kick, 0x11111111, 0x15111111, 0.97),
            lane(Crash, 0x01010101, 0x01000100, 0.8),
            lane(Ride, 0x10101010, 0x11111111, 0.63),
            lane(Snare, 0x22222222, 0x22222222, 0.77),
        ],
        roll: 0.0,
        roll_rate: 8,
        fill: 0.74,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x5555, 0x5555],
            ..ROOT
        },
        chords: PartSpec {
            figure: Stack,
            masks: [0xffff, 0xefff],
            density: 1.0,
            joined: 0.92,
            short: 0.0,
            range: (40, 63),
            ..KEYS
        },
        lead: PartSpec {
            density: 1.0,
            joined: 0.75,
            ..THEME
        },
        pad: PartSpec {
            range: (60, 83),
            ..HELD
        },
        colour: SPARK,
        lengths: &[4, 4, 8, 8, 6],
        riser: false,
    },
    band: BandSpec {
        players: electric,
        decay: 2.6,
        drive: 0.34,
    },
};

pub const BAROQUE: GenreSpec = GenreSpec {
    name: "baroque",
    form: FormSpec {
        tempo: (95.0, 130.0),
        key: (0, 11),
        target_secs: TIME,
        sections: &[
            section("ritornello", Hard, 8, 0.8, FULL),
            section("episode", Quiet, 8, 0.5, TRIO),
            section("ritornello", Hard, 8, 0.85, FULL),
            section("episode", Quiet, 8, 0.55, TRIO.with(Pad)),
            section("ritornello", Hard, 8, 1.0, FULL),
            section("cadence", Close, 2, 0.7, FULL),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Major, HarmonicMinor, Dorian],
        rows: &[[0, 3, 4, 0], [0, 5, 1, 4], [0, 4, 5, 3], [0, 1, 4, 0]],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::Straight,
        groove: &[lane(Timpani, 1, 0x11, 0.73), lane(Ghost, 0x20, 0x22, 0.41)],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.14,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            figure: Arpeggio,
            masks: [0x1111, 0x5111],
            range: (36, 59),
            octave: 0.0,
            ..ROOT
        },
        chords: PartSpec {
            masks: [0x1111, 0x1151],
            density: 1.0,
            short: 0.32,
            ..KEYS
        },
        lead: PartSpec {
            density: 1.0,
            joined: 0.62,
            range: (62, 85),
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.4,
            ..SPARK
        },
        lengths: &[2, 2, 2, 4, 4],
        riser: false,
    },
    band: BandSpec {
        players: court,
        decay: 1.8,
        drive: 0.04,
    },
};

pub const ALL_GENRES: [&GenreSpec; 6] = [
    &TRAP,
    &DUBSTEP,
    &THALL,
    &DUNGEON_SYNTH,
    &BLACK_METAL,
    &BAROQUE,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::Line;
    use crate::score::Score;
    use crate::time::Q;
    use crate::tower::compose::{arrange, compose, perform, plan};
    use crate::tower::{Arrangement, Report, TowerLock, eight_oh_eight};
    use std::collections::BTreeSet;

    const HYBRIDS: [GenreSpec; 3] = [
        GenreSpec {
            rhythm: THALL.rhythm,
            harmony: TRAP.harmony,
            band: DUBSTEP.band,
            ..THALL
        },
        GenreSpec {
            rhythm: TRAP.rhythm,
            band: TRAP.band,
            ..BAROQUE
        },
        GenreSpec {
            voices: THALL.voices,
            band: DUBSTEP.band,
            ..BLACK_METAL
        },
    ];

    // Independently recover the performed lines. A lost note cannot be
    // covered by a second copy of another at a different time or pitch.
    fn accounting(
        arr: &Arrangement,
        score: &Score<TowerLock>,
        reports: &[Report],
    ) -> (usize, usize) {
        let mut expected = Vec::new();
        let mut actual = Vec::new();
        let mut given = 0;
        let mut missed = 0;
        assert_eq!(arr.tracks.len(), reports.len());
        for (track, r) in arr.tracks.iter().zip(reports) {
            assert_eq!(
                (r.name, r.role, r.given),
                (track.name, track.role, track.music.count())
            );
            let lost: BTreeSet<_> = r.missed.iter().map(|x| x.0).collect();
            assert_eq!(r.missed.len(), lost.len());
            assert!(lost.iter().all(|i| *i < r.given));
            given += r.given;
            missed += lost.len();
            match &track.music {
                Line::Notes(_, voices) => {
                    assert_eq!(voices.len(), r.voices.len());
                    let mut i = 0;
                    for (voice, seat) in voices.iter().zip(&r.voices) {
                        let mut until = Q::ZERO;
                        for n in voice {
                            assert!(n.at >= until && n.len > Q::ZERO);
                            until = n.at.plus(n.len).unwrap();
                            let section = arr
                                .plan
                                .sections
                                .iter()
                                .find(|s| s.span.holds(n.at))
                                .unwrap();
                            assert!(
                                section.active.contains(track.role) && until <= section.span.to()
                            );
                            if !lost.contains(&i) {
                                let seat = seat.as_ref().unwrap();
                                let pitch = n.v.pitch + (12 * seat.octaves) as f32;
                                expected.push((seat.part, n.at, n.len, pitch.to_bits(), "note"));
                            }
                            i += 1;
                        }
                    }
                }
                Line::Drums(ns) => {
                    for (i, n) in ns.iter().enumerate() {
                        if !lost.contains(&i) {
                            expected.push((track.name, n.at, n.len, 0, n.v.drum.word()));
                        }
                    }
                }
                Line::Sweeps(ns) => {
                    for (i, n) in ns.iter().enumerate() {
                        if !lost.contains(&i) {
                            expected.push((track.name, n.at, n.len, 0, "sweep"));
                        }
                    }
                }
            }
        }
        for (name, _, part) in score.parts() {
            match part.line(score.chart.bpm.get()).unwrap() {
                Line::Notes(_, voices) => {
                    for n in voices.iter().flatten() {
                        actual.push((*name, n.at, n.len, n.v.pitch.to_bits(), "note"));
                    }
                }
                Line::Drums(ns) => {
                    for n in ns {
                        actual.push((*name, n.at, n.len, 0, n.v.drum.word()));
                    }
                }
                Line::Sweeps(ns) => {
                    for n in ns {
                        actual.push((*name, n.at, n.len, 0, "sweep"));
                    }
                }
            }
        }
        expected.sort();
        actual.sort();
        assert_eq!(actual, expected);
        assert_eq!(given, actual.len() + missed);
        (given, missed)
    }

    fn cpu() -> Option<u64> {
        std::fs::read_to_string("/proc/thread-self/schedstat")
            .ok()?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }

    fn check(spec: &GenreSpec, band: Band, seed: u64, label: &str) {
        let target = Some(32.0);
        let arr = compose(spec, seed, target).unwrap();
        assert_eq!(arr, compose(spec, seed, target).unwrap());
        arr.plan.validate().unwrap();
        let (score, reports) = band.perform(&arr).unwrap();
        let (again, second) = perform(spec, &band, seed, target).unwrap();
        assert_eq!(score, again);
        assert_eq!(reports, second);
        let (given, missed) = accounting(&arr, &score, &reports);
        let start = std::time::Instant::now();
        let before = cpu();
        // Includes lowering, mixing and collecting the entire stereo result.
        let audio = crate::measure::render(&score, 0.0).unwrap();
        let elapsed = before.zip(cpu()).map_or_else(
            || start.elapsed().as_secs_f64(),
            |(a, b)| b.saturating_sub(a) as f64 * 1e-9,
        );
        let seconds = audio.len() as f64 / (2.0 * f64::from(crate::lower::RATE));
        let mut reasons = std::collections::BTreeMap::new();
        for (_, why) in reports.iter().flat_map(|r| &r.missed) {
            *reasons.entry(*why).or_insert(0usize) += 1;
        }
        println!(
            "genre {} {label} {} given {given} missed {missed} cpu {:.4} {reasons:?}",
            spec.name,
            band.name,
            elapsed / seconds
        );
        assert!(elapsed < seconds);
        assert!(audio.iter().all(|v| v.is_finite()) && audio.iter().any(|v| v.abs() > 1e-4));
    }

    fn matrix(spec: &GenreSpec) {
        for band in [electric(), electronic(), eight_oh_eight()] {
            check(spec, band, 1, "cross");
        }
        check(spec, spec.band.build(), 1, "own");
    }
    #[test]
    fn trap_bands() {
        matrix(&TRAP);
    }
    #[test]
    fn dubstep_bands() {
        matrix(&DUBSTEP);
    }
    #[test]
    fn thall_bands() {
        matrix(&THALL);
    }
    #[test]
    fn dungeon_bands() {
        matrix(&DUNGEON_SYNTH);
    }
    #[test]
    fn black_bands() {
        matrix(&BLACK_METAL);
    }
    #[test]
    fn baroque_bands() {
        matrix(&BAROQUE);
    }
    #[test]
    fn invented_bands() {
        for spec in HYBRIDS {
            check(&spec, spec.band.build(), 2, "hybrid");
        }
    }

    #[test]
    fn duration_rounds_once_and_names_have_no_effect() {
        for spec in ALL_GENRES {
            for seed in 1..=6 {
                for target in [Some(90.0), None, Some(360.0)] {
                    let p = plan(spec, seed, target).unwrap();
                    let bars =
                        f64::from(target.unwrap_or(spec.form.target_secs)) * p.bpm.get() / 240.0;
                    assert!((p.end.to_f64() - bars).abs() <= 0.5);
                }
            }
            let renamed = GenreSpec {
                name: "unheard",
                ..*spec
            };
            assert_eq!(
                compose(spec, 5, None).unwrap(),
                compose(&renamed, 5, None).unwrap()
            );
        }
    }

    fn kit_line(a: &Arrangement) -> &Line {
        &a.tracks.iter().find(|t| t.role == Drums).unwrap().music
    }
    fn histogram(a: &Arrangement) -> [usize; 12] {
        let mut bins = [0; 12];
        for t in &a.tracks {
            if let Line::Notes(_, voices) = &t.music {
                for n in voices.iter().flatten() {
                    bins[n.v.pitch as usize % 12] += 1;
                }
            }
        }
        bins
    }

    #[test]
    fn swaps_move_the_donors_factor_not_another_random_stream() {
        let form = GenreSpec {
            form: BAROQUE.form,
            ..TRAP
        };
        let [harmonic, classical, metal] = HYBRIDS;
        let mut changes = [0; 3];
        for seed in 1..=6 {
            let make = |spec: &GenreSpec| compose(spec, seed, None).unwrap();
            let a = make(&BAROQUE);
            let b = make(&form);
            let c = make(&TRAP);
            assert_eq!(a.plan.bpm, b.plan.bpm);
            assert_eq!(a.plan.sections, b.plan.sections);
            assert_ne!(b.plan.sections, c.plan.sections);
            assert_ne!(b.plan.bpm, c.plan.bpm);
            let swapped = make(&classical);
            assert_eq!(swapped.plan, a.plan);
            // Donor evaluated on the recipient's form: entire stroke
            // streams, including roll rates, must agree, not just density.
            let control = arrange(&TRAP, &a.plan, seed).unwrap();
            assert_eq!(kit_line(&swapped), kit_line(&control));
            assert_ne!(kit_line(&swapped), kit_line(&a));
            assert_ne!(kit_line(&swapped).count(), kit_line(&a).count());
            assert_eq!(histogram(&swapped), histogram(&a));
            changes[0] += 1;
            let old = make(&THALL);
            let h = make(&harmonic);
            assert_eq!(old.plan.sections, h.plan.sections);
            assert_eq!(kit_line(&old), kit_line(&h));
            assert_eq!(h.plan.scale, c.plan.scale);
            let mask = c.plan.scale.pitch_classes(h.plan.key);
            let bins = histogram(&h);
            assert!(
                bins.iter()
                    .enumerate()
                    .all(|(i, &count)| count == 0 || mask & (1 << i) != 0)
            );
            assert_ne!(histogram(&old), bins);
            changes[1] += 1;
            let m = make(&metal);
            let original = make(&BLACK_METAL);
            assert_eq!(m.plan.sections, original.plan.sections);
            assert_eq!(m.plan.chords, original.plan.chords);
            assert_eq!(kit_line(&m), kit_line(&original));
            assert_ne!(m.tracks, original.tracks);
            changes[2] += 1;
        }
        println!("donor rhythm, harmony, voices: {changes:?}; form follows donor on every seed");
    }
}
