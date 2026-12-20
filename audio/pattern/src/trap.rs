//! Five full-length trap sub-styles expressed as `GenreSpec` variations of
//! [`crate::tower::catalog::TRAP`] and composed through the 6-role tower pipeline.
use crate::draw::{Group, Takes};
use crate::score::{Out, Part, Pump, Role, Score};
use crate::settings::{
    self, Kind as SettingKind, Length, Settings, Spec, Unit, Value, choice, number, unit,
};
use crate::time::Refused;
use crate::tower::catalog::TRAP;
use crate::tower::compose;
use crate::tower::genre::{
    BandSpec, Counterpoint, Feel, Figure, FillStyle, FormSpec, GenreSpec, HarmonySpec, Idiom,
    Modulation, Palette, PartSpec, Pulse, RhythmSpec, SectionSpec, Shape, Sound::*, VoiceSpec,
};
use crate::tower::{Arrangement, Plan, RoleMask, Scale};
use fx::desk::Track;
use instruments::Kind;
use instruments::node::{Drum, band, kit, pad, struck, sung};
use seed::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrapGroup {
    Form,
    Harmony,
    Drums,
    Bass,
    Mix,
}
impl Group for TrapGroup {
    const ALL: &'static [Self] = &[
        Self::Form,
        Self::Harmony,
        Self::Drums,
        Self::Bass,
        Self::Mix,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Harmony => "harmony",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Mix => "mix",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Atlanta,
    Rage,
    UkDrill,
    Phonk,
    Pluggnb,
}
const STYLES: &[Style] = &[
    Style::Atlanta,
    Style::Rage,
    Style::UkDrill,
    Style::Phonk,
    Style::Pluggnb,
];

#[derive(Clone, Debug, PartialEq)]
pub struct TrapSettings {
    pub style: Style,
    pub hats: Unit,
    pub slides: Unit,
    pub length: Length,
}
impl Default for TrapSettings {
    fn default() -> Self {
        Self {
            style: Style::Atlanta,
            hats: Unit::half(),
            slides: Unit::half(),
            length: Length::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapField {
    Style,
    Hats,
    Slides,
    Length,
}
impl Settings for TrapSettings {
    type Field = TrapField;
    const FIELDS: &'static [(TrapField, Spec)] = &[
        (
            TrapField::Style,
            Spec {
                path: "trap.style",
                group: "form",
                says: "drum pocket, bass motion and hook ensemble",
                kind: SettingKind::Choice {
                    names: &["atlanta", "rage", "ukdrill", "phonk", "pluggnb"],
                },
            },
        ),
        (
            TrapField::Hats,
            unit("trap.hats", "drums", "hat roll density across the pocket"),
        ),
        (
            TrapField::Slides,
            unit(
                "trap.slides",
                "bass",
                "how often the 808 bends into its answer",
            ),
        ),
        (TrapField::Length, settings::length("trap.length")),
    ];
    fn get(&self, f: TrapField) -> Value {
        match f {
            TrapField::Style => Value::Choice(self.style as usize),
            TrapField::Hats => Value::Number(self.hats.get()),
            TrapField::Slides => Value::Number(self.slides.get()),
            TrapField::Length => Value::Number(self.length.seconds()),
        }
    }
    fn set(&mut self, f: TrapField, v: Value) -> Result<(), Refused> {
        match f {
            TrapField::Style => self.style = choice(v, STYLES)?,
            TrapField::Hats => self.hats = number(v)?,
            TrapField::Slides => self.slides = number(v)?,
            TrapField::Length => self.length = settings::seconds(v)?,
        }
        Ok(())
    }
}

const AIR: RoleMask = RoleMask::NONE
    .with(Kind::Pad)
    .with(Kind::Lead)
    .with(Kind::Colour);
const AIR_KEYS: RoleMask = AIR.with(Kind::Chords);
const POCKET: RoleMask = RoleMask::NONE
    .with(Kind::Drums)
    .with(Kind::Bass)
    .with(Kind::Lead);
const LIFT_MASK: RoleMask = AIR_KEYS.with(Kind::Drums);
const FULL: RoleMask = RoleMask::ALL;

const fn sec(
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

const SECTIONS: &[SectionSpec] = &[
    sec("intro", Role::Open, 4, 0.30, AIR_KEYS),
    sec("verse", Role::Hard, 16, 0.86, POCKET.with(Kind::Pad)),
    sec("hook", Role::Hard, 8, 0.96, FULL),
    sec("breakdown", Role::Quiet, 8, 0.42, AIR_KEYS.with(Kind::Drums)),
    sec("pickup", Role::Lift, 2, 0.78, LIFT_MASK),
    sec("return", Role::Hard, 16, 1.00, FULL),
    sec("outro", Role::Close, 4, 0.35, AIR),
];

const SUB: PartSpec = PartSpec {
    range: (28, 46),
    octave: 0.20,
    ..TRAP.voices.bass
};

// Every palette draws drum-machine kits (no KitAir) and a `node::Band` 808 sub
// while varying chord, lead, pad and colour chairs per seed.
const ATLANTA_PALETTE: Palette = Palette {
    name: "atlanta",
    drums: &[Kit(kit::TR808), Kit(kit::TR909)],
    bass: &[Tone(band::SUB_808)],
    chords: &[Grand, Bars(&struck::EPIANO), Tone(band::CLEAN_KEYS)],
    lead: &[Pluck, Tone(band::SAW_LEAD), SawLead, Violin],
    pad: &[Cloud(&pad::WARM), Cloud(&pad::DARK), SawPad, Choir(&sung::CHOIR_PADS)],
    colour: &[Bars(&struck::BELL), Bars(&struck::MUSIC_BOX), Bars(&struck::VIBES), Tone(band::SAW_PLUCK)],
};
const RAGE_PALETTE: Palette = Palette {
    name: "rage",
    drums: &[Kit(kit::TR909), Kit(kit::TR808)],
    bass: &[Tone(band::SUB_808), Tone(band::REESE)],
    chords: &[Tone(band::CLEAN_KEYS), Grand, Bars(&struck::EPIANO)],
    lead: &[SawLead, Tone(band::SAW_LEAD), Tone(band::SQUARE_LEAD), Pluck],
    pad: &[SawPad, Cloud(&pad::DARK), Choir(&sung::DARK_CHOIR)],
    colour: &[Tone(band::SAW_PLUCK), Bars(&struck::BELL), Bars(&struck::GLOCKENSPIEL)],
};
const DRILL_PALETTE: Palette = Palette {
    name: "ukdrill",
    drums: &[Kit(kit::TR909), Kit(kit::TR808)],
    bass: &[Tone(band::SUB_808)],
    chords: &[Grand, Tone(band::CLEAN_KEYS), Bars(&struck::EPIANO)],
    lead: &[Violin, Viola, Pluck, SawLead],
    pad: &[Cloud(&pad::DARK), Choir(&sung::DARK_CHOIR), SawPad],
    colour: &[Bars(&struck::BELL), Bars(&struck::MUSIC_BOX), Bars(&struck::MARIMBA)],
};
const PHONK_PALETTE: Palette = Palette {
    name: "phonk",
    drums: &[Kit(kit::TR808)],
    bass: &[Tone(band::SUB_808)],
    chords: &[Tone(band::CLEAN_KEYS), Grand, Bars(&struck::EPIANO)],
    lead: &[Tone(band::SQUARE_LEAD), Pluck, Tone(band::SAW_LEAD), SawLead],
    pad: &[Cloud(&pad::DARK), Choir(&sung::DARK_CHOIR), SawPad],
    colour: &[Bars(&struck::BELL), Bars(&struck::MUSIC_BOX), Tone(band::SAW_PLUCK)],
};
const PLUGGNB_PALETTE: Palette = Palette {
    name: "pluggnb",
    drums: &[Kit(kit::TR808), Kit(kit::TR909)],
    bass: &[Tone(band::SUB_808)],
    chords: &[Bars(&struck::EPIANO), Grand, Tone(band::CLEAN_KEYS)],
    lead: &[Pluck, SawLead, Violin, Tone(band::SAW_LEAD)],
    pad: &[Cloud(&pad::WARM), Choir(&sung::CHOIR_PADS), SawPad],
    colour: &[Bars(&struck::MUSIC_BOX), Bars(&struck::VIBES), Bars(&struck::GLOCKENSPIEL)],
};

const ATLANTA_GROOVE_B: &[Pulse] = &[
    lane(Drum::Kick, 0x0409, 0x2041, 0.98),
    lane(Drum::Clap, 0x0100, 0x0100, 0.85),
    lane(Drum::Hat, 0x5555, 0x7555, 0.54),
    lane(Drum::OpenHat, 0x0040, 0x0400, 0.48),
];

const ATLANTA: GenreSpec = GenreSpec {
    name: "atlanta",
    form: FormSpec {
        tempo: (130.0, 148.0),
        key: (3, 8),
        sections: SECTIONS,
        archetypes: &[],
        pass_evolution: true,
        target_secs: Length::USUAL as f32,
    },
    harmony: HarmonySpec {
        scales: &[Scale::Aeolian, Scale::Phrygian, Scale::HarmonicMinor],
        rows: &[[0, 0, 5, 6], [0, 2, 5, 4], [0, 5, 3, 4]],
        progressions: &[
            &[0, 5],
            &[0, 0, 5, 6],
            &[0, 2, 5, 4],
            &[0, 5, 3, 4],
            &[0, 1, 0, 6],
        ],
        shapes: &[Shape::Degrees(&[0, 2, 4]), Shape::Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.2,
        modulation: Modulation::None,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        feel_shift: false,
        groove: &[
            lane(Drum::Kick, 0x0441, 0x2041, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x5d55, 0.56),
            lane(Drum::OpenHat, 0, 0x0400, 0.50),
        ],
        grooves: &[
            &[
                lane(Drum::Kick, 0x0441, 0x2041, 0.98),
                lane(Drum::Clap, 0x0100, 0x0100, 0.85),
                lane(Drum::Hat, 0x5555, 0x5d55, 0.56),
                lane(Drum::OpenHat, 0, 0x0400, 0.50),
            ],
            ATLANTA_GROOVE_B,
        ],
        swing: (0.0, 0.08),
        riff_cycles: &[],
        fills: &[FillStyle::DropOut, FillStyle::SnareRush, FillStyle::GhostBreak],
        roll: 0.48,
        roll_rate: 12,
        fill: 0.35,
        ..TRAP.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0441, 0x2041],
            ..SUB
        },
        chords: PartSpec {
            density: 0.48,
            masks: [0x0001, 0x0001],
            ..TRAP.voices.chords
        },
        lead: PartSpec {
            density: 0.68,
            ..TRAP.voices.lead
        },
        idioms: &[Idiom::Ostinato, Idiom::CallResponse],
        counterpoint: Counterpoint::CallAnswer,
        lock_bass: true,
        riser: false,
        ..TRAP.voices
    },
    band: BandSpec {
        palette: ATLANTA_PALETTE,
        ..TRAP.band
    },
};

const RAGE: GenreSpec = GenreSpec {
    name: "rage",
    form: FormSpec {
        tempo: (148.0, 164.0),
        ..ATLANTA.form
    },
    harmony: HarmonySpec {
        rows: &[[0, 2, 5, 6], [0, 5, 6, 4], [0, 6, 5, 3]],
        progressions: &[],
        shapes: &[Shape::Semitones(&[0, 3, 7]), Shape::Degrees(&[0, 2, 4, 6])],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0809, 0x4009, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x7555, 0.58),
            lane(Drum::OpenHat, 0, 0x0400, 0.52),
        ],
        grooves: &[],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0809, 0x4009],
            ..SUB
        },
        chords: PartSpec {
            figure: Figure::Stack,
            range: (50, 74),
            masks: [0x0105, 0x0241],
            density: 0.82,
            ..TRAP.voices.chords
        },
        lead: PartSpec {
            density: 0.65,
            ..TRAP.voices.lead
        },
        riser: false,
        ..ATLANTA.voices
    },
    band: BandSpec {
        palette: RAGE_PALETTE,
        drive: 0.30,
        ..TRAP.band
    },
};

const UK_DRILL: GenreSpec = GenreSpec {
    name: "ukdrill",
    form: FormSpec {
        tempo: (138.0, 144.0),
        ..ATLANTA.form
    },
    harmony: HarmonySpec {
        scales: &[Scale::Phrygian],
        rows: &[[0, 1, 0, 6], [0, 1, 5, 6], [0, 6, 1, 0]],
        progressions: &[],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0821, 0x0881, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Snare, 0x4000, 0x4000, 0.84),
            lane(Drum::Hat, 0x5555, 0x55d5, 0.56),
            lane(Drum::OpenHat, 0, 0x0400, 0.50),
        ],
        grooves: &[],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0821, 0x0881],
            range: (26, 48),
            glide: 1.0,
            octave: 0.40,
            ..SUB
        },
        chords: PartSpec {
            masks: [0x1048, 0x0148],
            density: 0.65,
            ..TRAP.voices.chords
        },
        riser: false,
        ..ATLANTA.voices
    },
    band: BandSpec {
        palette: DRILL_PALETTE,
        ..TRAP.band
    },
};

const PHONK: GenreSpec = GenreSpec {
    name: "phonk",
    form: FormSpec {
        tempo: (136.0, 156.0),
        ..ATLANTA.form
    },
    harmony: HarmonySpec {
        scales: &[Scale::Phrygian, Scale::Aeolian],
        rows: &[[0, 0, 2, 1], [0, 1, 2, 1], [0, 5, 1, 0]],
        progressions: &[],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0411, 0x1011, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x5d55, 0.56),
            lane(Drum::OpenHat, 0, 0x0400, 0.50),
            lane(Drum::Cowbell, 0x0824, 0x0824, 0.55),
        ],
        grooves: &[],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0411, 0x1011],
            ..SUB
        },
        colour: PartSpec {
            masks: [0x0824, 0x0824],
            density: 0.80,
            ..TRAP.voices.colour
        },
        riser: false,
        ..ATLANTA.voices
    },
    band: BandSpec {
        palette: PHONK_PALETTE,
        drive: 0.28,
        ..TRAP.band
    },
};

const PLUGGNB: GenreSpec = GenreSpec {
    name: "pluggnb",
    form: FormSpec {
        tempo: (124.0, 140.0),
        ..ATLANTA.form
    },
    harmony: HarmonySpec {
        rows: &[[0, 5, 2, 6], [0, 3, 5, 6], [0, 2, 5, 3]],
        progressions: &[],
        shapes: &[Shape::Degrees(&[0, 2, 4, 6])],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x2201, 0x0841, 0.96),
            lane(Drum::Clap, 0x0100, 0x0100, 0.82),
            lane(Drum::Hat, 0x5555, 0x55d5, 0.52),
            lane(Drum::OpenHat, 0, 0x0400, 0.46),
        ],
        grooves: &[],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x2201, 0x0841],
            ..SUB
        },
        chords: PartSpec {
            density: 0.78,
            masks: [0x0101, 0x0141],
            ..TRAP.voices.chords
        },
        pad: PartSpec {
            range: (52, 76),
            ..TRAP.voices.pad
        },
        idioms: &[Idiom::Lyric, Idiom::ArpCascade],
        counterpoint: Counterpoint::ParallelThirds,
        riser: false,
        ..ATLANTA.voices
    },
    band: BandSpec {
        palette: PLUGGNB_PALETTE,
        decay: 2.0,
        ..TRAP.band
    },
};

fn group_seed(takes: &Takes<TrapGroup>, g: TrapGroup) -> u64 {
    seed::mix(
        takes.seed,
        seed::mix(seed::from_text(g.name()), u64::from(takes.take(g))),
    )
}

fn tighten_low(out: &mut Out, level: f32) {
    if let Out::Strip(strip) = out {
        strip.track.low_mono = true;
        strip.track.crossover = strip.track.crossover.max(150.0);
        strip.track.level = strip.track.level.min(level);
    }
}

/// Write a full-length 6-role trap arrangement from independently redrawable takes.
pub fn trap(takes: &Takes<TrapGroup>, s: &TrapSettings) -> Result<Score<TrapGroup>, Refused> {
    use TrapGroup::{Bass, Drums, Form, Harmony, Mix};
    let mut spec = match s.style {
        Style::Atlanta => ATLANTA,
        Style::Rage => RAGE,
        Style::UkDrill => UK_DRILL,
        Style::Phonk => PHONK,
        Style::Pluggnb => PLUGGNB,
    };
    spec.rhythm.roll = s.hats.lerp(0.15, 0.90) as f32;
    spec.voices.bass.glide = if s.style == Style::UkDrill {
        1.0
    } else {
        s.slides.lerp(0.0, 0.35) as f32
    };

    let (form_seed, harm_seed) = (group_seed(takes, Form), group_seed(takes, Harmony));
    let (drums_seed, bass_seed, mix_seed) = (
        group_seed(takes, Drums),
        group_seed(takes, Bass),
        group_seed(takes, Mix),
    );
    let target = Some(s.length.seconds() as f32);

    let form_plan = compose::plan(&spec, form_seed, target)?;
    let bpm_f = form_plan.bpm.get() as f32;
    let exact_secs = form_plan.end.to_f64() as f32 * 240.0 / bpm_f;
    let mut harm_spec = spec;
    harm_spec.form.tempo = (bpm_f, bpm_f);
    let harm_plan = compose::plan(&harm_spec, harm_seed, Some(exact_secs))?;
    let plan = Plan::new(
        form_plan.bpm,
        harm_plan.key,
        harm_plan.scale,
        form_plan.end,
        form_plan.sections,
        harm_plan.chords,
        harm_plan.motif,
    )?;

    let mut tracks = Vec::new();
    if let Some(t) = compose::arrange(&spec, &plan, drums_seed)?
        .tracks
        .into_iter()
        .find(|t| t.role == Kind::Drums)
    {
        tracks.push(t);
    }
    if let Some(t) = compose::arrange(&spec, &plan, bass_seed)?
        .tracks
        .into_iter()
        .find(|t| t.role == Kind::Bass)
    {
        tracks.push(t);
    }
    tracks.extend(
        compose::arrange(&spec, &plan, harm_seed)?
            .tracks
            .into_iter()
            .filter(|t| !matches!(t.role, Kind::Drums | Kind::Bass)),
    );
    let arr = Arrangement { plan, tracks };

    // Always draw from the style's seeded palette (non-zero seed).
    let mut band = spec.band.build_seeded(mix_seed | 1);
    band.desk.space.decay = Rng::stream(mix_seed, seed::from_text("room"), 0).range(1.1, 2.0);
    band.desk.space.echo = (45.0 / arr.plan.bpm.get()) as f32;
    band.desk.space.feedback = 0.22;
    band.desk.room_low_cut = Some(300.0);
    let (performed, _) = band.perform(&arr)?;

    let mut score = Score::new(performed.chart.clone(), &[Form, Harmony, Mix]);
    score.drew("style", spec.name.to_owned());
    let mut kit_id = None;
    for (name, _, part) in performed.parts() {
        match (*name, part) {
            ("kit", Part::Kit(k)) => {
                let mut kit = (**k).clone();
                kit.groups.kick.track = Track {
                    level: -3.0,
                    crossover: 150.0,
                    ..Track::LOW
                };
                kit.groups.hats.track = Track {
                    level: -8.0,
                    room: Some(-18.0),
                    ..Track::PLAIN
                };
                kit_id = Some(score.kit("kit", &[Form, Drums, Mix], kit)?);
            }
            ("bass", part) => {
                let mut cloned = part.clone();
                if let Part::Voiced {
                    out: Out::Strip(low),
                    ..
                } = &mut cloned
                {
                    low.track = Track {
                        level: -1.5,
                        crossover: 150.0,
                        ..Track::LOW
                    };
                    if let Some(by) = kit_id {
                        low.pump = Some(Pump {
                            by,
                            depth: 0.72,
                            release: 0.052,
                        });
                    }
                }
                score.push::<Part>("808", &[Form, Harmony, Bass, Mix], cloned)?;
            }
            (other, part) => {
                let mut cloned = part.clone();
                let cap = match other {
                    "chords" => -7.5,
                    "lead" => -8.0,
                    "pad" => -11.0,
                    _ => -10.0,
                };
                match &mut cloned {
                    Part::Voiced { out, .. } => tighten_low(out, cap),
                    Part::Pads(p) => tighten_low(&mut p.out, cap),
                    Part::Guitars(g) => tighten_low(&mut g.out, cap),
                    Part::Wobble(w) => tighten_low(&mut w.out, cap),
                    Part::Kit(_) | Part::Tape { .. } => {}
                }
                score.push::<Part>(other, &[Form, Harmony, Mix], cloned)?;
            }
        }
    }
    Ok(score)
}
