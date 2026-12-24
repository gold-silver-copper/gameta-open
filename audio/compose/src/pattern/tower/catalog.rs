//! The three composers behind the game door. Each pair of masks is a
//! call and an answer; the low bit strikes the downbeat.
use super::genre::{
    Counterpoint, Feel, Figure::*, FillStyle, FormSpec, GenreSpec, HarmonySpec, Idiom, Modulation,
    PartSpec, Pulse, RhythmSpec, SectionSpec, Shape::*, VoiceSpec,
};
use super::{RoleMask, Scale::*};
use crate::pattern::score::Role::{self, *};
use synth::instruments::{
    Kind::*,
    node::Drum::{self, *},
};

const FULL: RoleMask = RoleMask::ALL;
const AIR: RoleMask = RoleMask::NONE.with(Pad).with(Lead).with(Colour);
const AIR_KEYS: RoleMask = AIR.with(Chords);
const TRIO: RoleMask = RoleMask::NONE.with(Bass).with(Lead).with(Chords);
const QUARTET: RoleMask = TRIO.with(Colour);
const RIFF: RoleMask = RoleMask::NONE.with(Bass).with(Drums).with(Chords);
const TIME: f32 = 170.0;
const MARCH: &[(Role, f32)] = &[(Open, 0.6), (Quiet, 0.55), (Lift, 0.85), (Close, 0.5)];
const COURT_DENSITY: &[(Role, f32)] = &[(Open, 0.35), (Quiet, 0.0), (Lift, 0.5), (Close, 0.55)];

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
    octave: 0.0,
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

// --- DUNGEON SYNTH ---
const DS_SEC_MARCH: &[SectionSpec] = &[
    section("threshold", Open, 4, 0.30, AIR),
    section("theme", Quiet, 8, 0.55, TRIO.with(Pad)),
    section("march", Hard, 8, 0.82, FULL),
    section("interlude", Quiet, 4, 0.36, AIR),
    section("procession", Lift, 2, 0.73, FULL),
    section("march", Hard, 8, 0.92, FULL),
    section("outro", Close, 4, 0.30, AIR),
];
const DS_SEC_BALLAD: &[SectionSpec] = &[
    section("mist", Open, 4, 0.30, AIR),
    section("ballad", Hard, 10, 0.76, QUARTET.with(Pad).with(Drums)),
    section("hearth", Quiet, 6, 0.45, AIR_KEYS),
    section("ballad", Hard, 10, 0.88, FULL),
    section("outro", Close, 4, 0.30, AIR),
];
const DS_SEC_KEEP: &[SectionSpec] = &[
    section("gate", Open, 2, 0.34, AIR_KEYS),
    section("keep", Hard, 8, 0.82, FULL),
    section("crypt", Quiet, 6, 0.40, AIR),
    section("climb", Lift, 2, 0.74, FULL),
    section("citadel", Hard, 10, 0.94, FULL),
    section("dusk", Close, 4, 0.32, AIR),
];
const DS_GROOVE_MARCH: &[Pulse] = &[
    lane(Timpani, 0x11, 0x51, 0.82),
    lane(FloorTom, 0x04, 0x44, 0.68),
    lane(Ride, 0x55, 0x55, 0.44),
];
const DS_GROOVE_TOLL: &[Pulse] = &[
    lane(Timpani, 0x01, 0x11, 0.78),
    lane(FloorTom, 0x10, 0x50, 0.62),
];
const DS_GROOVE_PROCESSION: &[Pulse] = &[
    lane(Timpani, 0x11, 0x15, 0.80),
    lane(FloorTom, 0x44, 0x44, 0.64),
    lane(Ride, 0x11, 0x51, 0.40),
];

pub const DUNGEON_SYNTH: GenreSpec = GenreSpec {
    name: "dungeon synth",
    form: FormSpec {
        tempo: (64.0, 108.0),
        key: (0, 11),
        target_secs: TIME,
        sections: DS_SEC_MARCH,
        archetypes: &[DS_SEC_MARCH, DS_SEC_BALLAD, DS_SEC_KEEP],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Dorian, Phrygian, Lydian, Major],
        rows: &[[0, 5, 2, 6], [0, 3, 4, 0], [0, 6, 5, 4], [0, 2, 3, 4]],
        progressions: &[
            &[0, 5, 2, 6],
            &[0, 3, 4, 0],
            &[0, 6, 5, 4],
            &[0, 2, 3, 4],
            &[0, 6, 5, 6],
            &[0, 5, 6, 3, 0, 4, 5, 0],
            &[0, 3, 6, 2, 5, 1, 4, 0],
        ],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 4])],
        bars_per_chord: 2,
        rhythm_bars: &[1, 2, 4],
        borrow: 0.28,
        modulation: Modulation::Any,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::None,
        feel_shift: false,
        groove: DS_GROOVE_MARCH,
        grooves: &[DS_GROOVE_MARCH, DS_GROOVE_TOLL, DS_GROOVE_PROCESSION],
        swing: (0.0, 0.12),
        riff_cycles: &[],
        fills: &[FillStyle::Cadence, FillStyle::None, FillStyle::TomRun],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.35,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0101, 0x1101],
            range: (32, 55),
            ..ROOT
        },
        chords: PartSpec {
            figure: Arpeggio,
            masks: [0x5555, 0x5155],
            density: 0.94,
            ..KEYS
        },
        lead: PartSpec {
            range: (58, 81),
            joined: 0.74,
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.55,
            ..SPARK
        },
        lengths: &[4, 6, 8, 12],
        idioms: &[
            Idiom::ModalDrone,
            Idiom::Lyric,
            Idiom::ArpCascade,
            Idiom::Fugue,
        ],
        counterpoint: Counterpoint::CanonFifth,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: false,
    },
    decay: 3.4,
};

// --- BLACK METAL ---
const BM_SEC_CLASSIC: &[SectionSpec] = &[
    section("intro", Open, 4, 0.45, AIR),
    section("verse", Hard, 16, 0.84, RIFF.with(Lead)),
    section("chorus", Hard, 16, 1.0, FULL),
    section("open", Quiet, 8, 0.36, AIR.with(Bass)),
    section("rally", Lift, 4, 0.77, FULL),
    section("verse", Hard, 16, 0.88, RIFF.with(Lead)),
    section("chorus", Hard, 16, 1.0, FULL),
    section("outro", Close, 4, 0.48, AIR),
];
const BM_SEC_ATMOS: &[SectionSpec] = &[
    section("frost", Open, 8, 0.38, AIR_KEYS),
    section("storm", Hard, 20, 0.92, FULL),
    section("clearing", Quiet, 10, 0.36, AIR.with(Bass)),
    section("ascent", Lift, 4, 0.80, FULL),
    section("blizzard", Hard, 24, 1.0, FULL),
    section("ash", Close, 8, 0.42, AIR),
];
const BM_SEC_RAW: &[SectionSpec] = &[
    section("intro", Open, 2, 0.55, RIFF),
    section("assault", Hard, 16, 0.94, RIFF.with(Lead)),
    section("chorus", Hard, 12, 1.0, FULL),
    section("dirge", Quiet, 6, 0.42, AIR.with(Bass)),
    section("assault", Hard, 16, 1.0, FULL),
    section("outro", Close, 4, 0.50, RIFF),
];
const BM_SEC_TRIPTYCH: &[SectionSpec] = &[
    section("prelude", Open, 6, 0.40, AIR_KEYS),
    section("part1", Hard, 16, 0.90, FULL),
    section("interlude", Quiet, 8, 0.34, AIR),
    section("part2", Hard, 16, 0.96, RIFF.with(Lead).with(Colour)),
    section("finale", Hard, 16, 1.0, FULL),
    section("coda", Close, 6, 0.42, AIR),
];
// Five contrasting black-metal grooves so songs don't share one identical blast!
const BM_GROOVE_BLAST: &[Pulse] = &[
    lane(Kick, 0x1111_1111, 0x1511_1111, 0.97),
    lane(Crash, 0x0101_0101, 0x0100_0100, 0.78),
    lane(Ride, 0x1010_1010, 0x1111_1111, 0.62),
    lane(Snare, 0x2222_2222, 0x2222_2222, 0.76),
];
const BM_GROOVE_DBEAT: &[Pulse] = &[
    lane(Kick, 0x0105_0105, 0x1105_0105, 0.98),
    lane(Crash, 0x0101_0101, 0x0101_0101, 0.80),
    lane(Snare, 0x0010_0010, 0x1010_0010, 0.88),
    lane(FloorTom, 0x0000_0000, 0x4000_0000, 0.72),
];
const BM_GROOVE_DOOM_STOMP: &[Pulse] = &[
    lane(Kick, 0x0001_0001, 0x0101_0001, 0.98),
    lane(Ride, 0x0101_0101, 0x0101_0101, 0.66),
    lane(Crash, 0x0000_0001, 0x0001_0000, 0.80),
    lane(FloorTom, 0x0000_0100, 0x0100_0100, 0.74),
];
const BM_GROOVE_GALLOP: &[Pulse] = &[
    lane(Kick, 0x1151_1151, 0x5151_1151, 0.97),
    lane(Ride, 0x1111_1111, 0x1111_1111, 0.64),
    lane(Crash, 0x0001_0001, 0x0100_0001, 0.78),
    lane(Snare, 0x0100_0100, 0x0100_0100, 0.84),
];
const BM_GROOVE_FROST: &[Pulse] = &[
    lane(Kick, 0x5555_5555, 0x5555_5555, 0.94),
    lane(Crash, 0x0001_0001, 0x0001_0101, 0.76),
    lane(Snare, 0x0010_0010, 0x0110_0010, 0.82),
    lane(Ride, 0x0101_0101, 0x1101_0101, 0.58),
];

pub const BLACK_METAL: GenreSpec = GenreSpec {
    name: "black metal",
    form: FormSpec {
        tempo: (118.0, 192.0),
        key: (0, 11),
        target_secs: TIME,
        sections: BM_SEC_CLASSIC,
        archetypes: &[BM_SEC_CLASSIC, BM_SEC_ATMOS, BM_SEC_RAW, BM_SEC_TRIPTYCH],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian, HarmonicMinor, Dorian, Lydian, Locrian],
        rows: &[[0, 5, 6, 4], [0, 2, 5, 4], [0, 6, 5, 6], [0, 3, 5, 4]],
        progressions: &[
            &[0, 5, 6, 4],
            &[0, 2, 5, 4],
            &[0, 6, 5, 6],
            &[0, 3, 5, 4],
            &[0, 1, 5, 6],
            &[0, 5, 2, 6],
            &[0, 4, 5, 3],
            &[0, 6, 3, 5, 0, 6, 4, 5],
            &[0, 1, 0, 6, 0, 5, 1, 0],
        ],
        shapes: &[Degrees(&[0, 4]), Degrees(&[0, 2, 4]), Degrees(&[0, 2])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.28,
        modulation: Modulation::ModalShift,
    },
    rhythm: RhythmSpec {
        grid: 32,
        feel: Feel::Double,
        feel_shift: true,
        groove: BM_GROOVE_BLAST,
        grooves: &[
            BM_GROOVE_BLAST,
            BM_GROOVE_DBEAT,
            BM_GROOVE_DOOM_STOMP,
            BM_GROOVE_GALLOP,
            BM_GROOVE_FROST,
        ],
        swing: (0.0, 0.04),
        riff_cycles: &[],
        fills: &[
            FillStyle::DoubleKick,
            FillStyle::TomRun,
            FillStyle::SnareRush,
            FillStyle::DropOut,
        ],
        roll: 0.0,
        roll_rate: 8,
        fill: 0.65,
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
            density: 0.92,
            joined: 0.78,
            ..THEME
        },
        pad: PartSpec {
            range: (60, 83),
            ..HELD
        },
        colour: PartSpec {
            density: 0.45,
            ..SPARK
        },
        lengths: &[2, 4, 6, 8],
        idioms: &[
            Idiom::Tremolo,
            Idiom::ModalDrone,
            Idiom::Lyric,
            Idiom::Fugue,
            Idiom::Chug,
        ],
        counterpoint: Counterpoint::OctaveDouble,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: false,
    },
    decay: 2.6,
};

// --- BAROQUE ---
// Authentic Baroque forms with terraced dynamics (forte ritornello vs piano episode).
const BAR_SEC_RITORNELLO: &[SectionSpec] = &[
    section("ritornello", Hard, 8, 0.90, FULL),
    section("episode", Quiet, 8, 0.36, QUARTET),
    section("ritornello", Hard, 8, 0.94, FULL),
    section("episode", Quiet, 8, 0.38, TRIO.with(Pad)),
    section("sequence", Lift, 2, 0.74, QUARTET.with(Pad)),
    section("ritornello", Hard, 8, 1.00, FULL),
    section("cadence", Close, 2, 0.56, QUARTET.with(Pad)),
];
const BAR_SEC_FUGUE: &[SectionSpec] = &[
    section("subject", Open, 4, 0.36, TRIO),
    section("exposition", Hard, 8, 0.90, FULL),
    section("episode", Quiet, 8, 0.38, QUARTET),
    section("stretto", Hard, 10, 0.96, FULL),
    section("episode", Quiet, 6, 0.38, TRIO.with(Pad)),
    section("finale", Hard, 8, 1.00, FULL),
    section("cadence", Close, 2, 0.58, QUARTET.with(Pad)),
];
const BAR_SEC_SUITE: &[SectionSpec] = &[
    section("prelude", Open, 4, 0.36, AIR_KEYS),
    section("allemande", Hard, 12, 0.90, FULL),
    section("sarabande", Quiet, 8, 0.36, QUARTET.with(Pad)),
    section("gigue", Hard, 12, 0.98, FULL),
    section("cadence", Close, 4, 0.54, QUARTET.with(Pad)),
];
const BAR_SEC_PASSACAGLIA: &[SectionSpec] = &[
    section("ground", Open, 4, 0.36, TRIO),
    section("var1", Hard, 8, 0.88, QUARTET.with(Drums)),
    section("var2", Quiet, 8, 0.38, TRIO.with(Pad)),
    section("var3", Hard, 8, 0.94, FULL),
    section("var4", Hard, 8, 1.00, FULL),
    section("cadence", Close, 4, 0.56, QUARTET.with(Pad)),
];
// Subtle orchestral timpani on strong cadential beats only (zero snare/rock kit).
const BAR_GROOVE_TIMPANI: &[Pulse] = &[lane(Timpani, 0x01, 0x11, 0.36)];
const BAR_GROOVE_CEREMONIAL: &[Pulse] = &[lane(Timpani, 0x11, 0x15, 0.40)];
const BAR_GROOVE_MARCH: &[Pulse] = &[lane(Timpani, 0x01, 0x51, 0.38)];

pub const BAROQUE: GenreSpec = GenreSpec {
    name: "baroque",
    form: FormSpec {
        tempo: (76.0, 134.0),
        key: (0, 11),
        target_secs: TIME,
        sections: BAR_SEC_RITORNELLO,
        archetypes: &[
            BAR_SEC_RITORNELLO,
            BAR_SEC_FUGUE,
            BAR_SEC_SUITE,
            BAR_SEC_PASSACAGLIA,
        ],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[HarmonicMinor, Major, Dorian, Aeolian],
        rows: &[[0, 3, 4, 0], [0, 5, 1, 4], [0, 4, 5, 3], [0, 1, 4, 0]],
        progressions: &[
            &[0, 3, 4, 0],
            &[0, 6, 5, 4],
            &[0, 5, 1, 4],
            &[0, 3, 6, 2, 5, 1, 4, 0],
            &[0, 4, 5, 2, 3, 0, 3, 4],
            &[0, 4, 5, 3, 0, 3, 4, 0],
            &[0, 4, 0, 3, 4, 0],
            &[0, 1, 4, 0, 5, 1, 4, 0],
        ],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.14,
        modulation: Modulation::Dominant,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::None,
        feel_shift: false,
        groove: BAR_GROOVE_TIMPANI,
        grooves: &[BAR_GROOVE_TIMPANI, BAR_GROOVE_CEREMONIAL, BAR_GROOVE_MARCH],
        swing: (0.0, 0.08),
        riff_cycles: &[],
        fills: &[FillStyle::None, FillStyle::Cadence],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.18,
        density: COURT_DENSITY,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            figure: Arpeggio,
            masks: [0x1111, 0x5111],
            range: (36, 55),
            octave: 0.0,
            short: 0.08,
            joined: 0.55,
            ..ROOT
        },
        chords: PartSpec {
            figure: Arpeggio,
            masks: [0x5555, 0x5155],
            range: (48, 69),
            density: 0.92,
            short: 0.16,
            joined: 0.35,
            ..KEYS
        },
        lead: PartSpec {
            density: 0.95,
            joined: 0.72,
            range: (62, 81),
            ..THEME
        },
        pad: PartSpec {
            range: (48, 67),
            density: 0.85,
            ..HELD
        },
        colour: PartSpec {
            range: (48, 69),
            density: 0.85,
            joined: 0.65,
            short: 0.12,
            ..SPARK
        },
        lengths: &[2, 2, 4, 4],
        idioms: &[Idiom::Fugue, Idiom::ArpCascade, Idiom::Lyric],
        counterpoint: Counterpoint::CanonFifth,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: false,
    },
    decay: 1.9,
};

#[cfg(test)]
pub const ALL_GENRES: [&GenreSpec; 3] = [&DUNGEON_SYNTH, &BLACK_METAL, &BAROQUE];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::line::Line;
    use crate::pattern::tower::compose::{arrange, compose, plan};
    use crate::pattern::tower::tests::check;
    use crate::pattern::tower::{Arrangement, eight_oh_eight, electric, electronic};

    const HYBRIDS: [GenreSpec; 3] = [
        GenreSpec {
            harmony: HarmonySpec {
                modulation: Modulation::None,
                ..DUNGEON_SYNTH.harmony
            },
            ..BLACK_METAL
        },
        GenreSpec {
            rhythm: BLACK_METAL.rhythm,
            ..BAROQUE
        },
        GenreSpec {
            voices: BAROQUE.voices,
            ..BLACK_METAL
        },
    ];

    #[test]
    fn invented_bands() {
        for (spec, band) in HYBRIDS
            .into_iter()
            .zip([electric(), electronic(), eight_oh_eight()])
        {
            check(&spec, band, 2, "hybrid", Some(26.0));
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
            ..BLACK_METAL
        };
        let [harmonic, classical, metal] = HYBRIDS;
        // Compare the rhythm streams before the intentional kit/chord
        // coupling: a harmony or voicing swap may open a different rest.
        // The drummer's response to those rests has its own direct law.
        let uncoupled = |mut spec: GenreSpec| {
            spec.voices.cymbal_rest = None;
            spec
        };
        let mut changes = [0; 3];
        for seed in 1..=6 {
            let make = |spec: &GenreSpec| compose(spec, seed, None).unwrap();
            let a = make(&BAROQUE);
            let b = make(&form);
            let c = make(&BLACK_METAL);
            assert_eq!(a.plan.bpm, b.plan.bpm);
            assert_eq!(a.plan.sections, b.plan.sections);
            assert_ne!(b.plan.sections, c.plan.sections);
            assert_ne!(b.plan.bpm, c.plan.bpm);
            let swapped = make(&classical);
            assert_eq!(swapped.plan, a.plan);
            // Donor evaluated on the recipient's form: entire stroke
            // streams, including roll rates, must agree, not just density.
            let control = arrange(&BLACK_METAL, &a.plan, seed).unwrap();
            assert_eq!(kit_line(&swapped), kit_line(&control));
            assert_ne!(kit_line(&swapped), kit_line(&a));
            assert_ne!(kit_line(&swapped).count(), kit_line(&a).count());
            assert_eq!(histogram(&swapped), histogram(&a));
            changes[0] += 1;
            let old = make(&BLACK_METAL);
            let h = make(&harmonic);
            assert_eq!(old.plan.sections, h.plan.sections);
            assert_eq!(
                kit_line(&make(&uncoupled(BLACK_METAL))),
                kit_line(&make(&uncoupled(harmonic)))
            );
            assert_eq!(h.plan.scale, make(&DUNGEON_SYNTH).plan.scale);
            let mask = h.plan.scale.pitch_classes(h.plan.key);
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
            assert_eq!(
                kit_line(&make(&uncoupled(metal))),
                kit_line(&make(&uncoupled(BLACK_METAL)))
            );
            assert_ne!(m.tracks, original.tracks);
            changes[2] += 1;
        }
        println!("donor rhythm, harmony, voices: {changes:?}; form follows donor on every seed");
    }
}
