//! Five trap sub-styles expressed as `GenreSpec` variations of
//! [`crate::tower::catalog::TRAP`] and composed through the tower pipeline.
use crate::draw::{Group, Takes};
use crate::score::{Out, Part, Pump, Role, Score, Strip};
use crate::settings::{Kind as SettingKind, Settings, Spec, Unit, Value, choice, number, unit};
use crate::time::{Q, Refused};
use crate::tower::catalog::TRAP;
use crate::tower::compose;
use crate::tower::genre::{
    BandSpec, Feel, Figure, FormSpec, GenreSpec, HarmonySpec, PartSpec, Pulse, RhythmSpec,
    SectionSpec, Shape, VoiceSpec,
};
use crate::tower::{
    Arrangement, Band, KitPlayer, ListedPlayer, PadPlayer, Plan, RoleMask, Scale, plain_desk,
};
use fx::desk::Track;
use instruments::Kind;
use instruments::node::{
    Band as BandNode, Bars, Drum, Grand, Supersaws, band, kit, pad, struck,
};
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
    const ALL: &'static [Self] = &[Self::Form, Self::Harmony, Self::Drums, Self::Bass, Self::Mix];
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
}
impl Default for TrapSettings {
    fn default() -> Self {
        Self {
            style: Style::Atlanta,
            hats: Unit::half(),
            slides: Unit::half(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapField {
    Style,
    Hats,
    Slides,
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
        (TrapField::Hats, unit("trap.hats", "drums", "hat roll density across the pocket")),
        (TrapField::Slides, unit("trap.slides", "bass", "how often the 808 bends into its answer")),
    ];
    fn get(&self, f: TrapField) -> Value {
        match f {
            TrapField::Style => Value::Choice(self.style as usize),
            TrapField::Hats => Value::Number(self.hats.get()),
            TrapField::Slides => Value::Number(self.slides.get()),
        }
    }
    fn set(&mut self, f: TrapField, v: Value) -> Result<(), Refused> {
        match f {
            TrapField::Style => self.style = choice(v, STYLES)?,
            TrapField::Hats => self.hats = number(v)?,
            TrapField::Slides => self.slides = number(v)?,
        }
        Ok(())
    }
}

const EXPOSED: RoleMask = RoleMask::NONE
    .with(Kind::Chords)
    .with(Kind::Lead)
    .with(Kind::Pad)
    .with(Kind::Colour);

const fn sec(name: &'static str, role: Role, bars: u16, energy: f32, active: RoleMask) -> SectionSpec {
    SectionSpec { name, role, bars, energy, active }
}
const fn lane(drum: Drum, call: u32, answer: u32, velocity: f32) -> Pulse {
    Pulse { drum, masks: [call, answer], velocity }
}

const SECTIONS: &[SectionSpec] = &[
    sec("intro", Role::Open, 2, 0.35, EXPOSED),
    sec("verse", Role::Hard, 8, 0.9, RoleMask::ALL),
    sec("breakdown", Role::Quiet, 2, 0.42, EXPOSED),
    sec("return", Role::Hard, 4, 1.0, RoleMask::ALL),
];
const OFF: PartSpec = PartSpec { density: 0.0, ..TRAP.voices.lead };
const SUB: PartSpec = PartSpec {
    range: (28, 46),
    density: 1.0,
    octave: 0.2,
    short: 0.0,
    accent: 0.42,
    joined: 0.0,
    ..TRAP.voices.bass
};
const HOOK: PartSpec = PartSpec {
    figure: Figure::Arpeggio,
    range: (52, 72),
    density: 1.0,
    short: 1.0,
    octave: 0.0,
    joined: 0.0,
    glide: 0.0,
    ..TRAP.voices.chords
};
const BELLS: PartSpec = PartSpec { range: (64, 84), ..HOOK };

const ATLANTA: GenreSpec = GenreSpec {
    name: "atlanta",
    form: FormSpec { tempo: (130.0, 148.0), key: (3, 8), sections: SECTIONS, target_secs: 28.0 },
    harmony: HarmonySpec {
        scales: &[Scale::Aeolian],
        rows: &[[0, 0, 5, 6], [0, 2, 5, 4]],
        shapes: &[Shape::Degrees(&[0, 2, 4])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        groove: &[
            lane(Drum::Kick, 0x0441, 0x2041, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x5d55, 0.44),
            lane(Drum::OpenHat, 0, 0x0400, 0.4),
        ],
        roll: 0.5,
        roll_rate: 12,
        fill: 0.0,
        density: &[],
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x0441, 0x2041], ..SUB },
        chords: PartSpec { masks: [0x0884, 0x0884], ..HOOK },
        colour: PartSpec { masks: [0x0800, 0x0800], ..BELLS },
        lead: OFF,
        pad: OFF,
        ..TRAP.voices
    },
    band: BandSpec { players: atlanta_band, ..TRAP.band },
};

const RAGE: GenreSpec = GenreSpec {
    name: "rage",
    form: FormSpec { tempo: (148.0, 164.0), ..ATLANTA.form },
    harmony: HarmonySpec {
        rows: &[[0, 2, 5, 6], [0, 5, 6, 4]],
        shapes: &[Shape::Semitones(&[0, 3, 7])],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0809, 0x4009, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x7555, 0.44),
            lane(Drum::OpenHat, 0, 0x0400, 0.4),
        ],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x0809, 0x4009], ..SUB },
        chords: PartSpec { figure: Figure::Stack, range: (52, 76), masks: [0x0004, 0x0200], ..HOOK },
        colour: OFF,
        ..ATLANTA.voices
    },
    band: BandSpec { players: rage_band, ..TRAP.band },
};

const UK_DRILL: GenreSpec = GenreSpec {
    name: "ukdrill",
    form: FormSpec { tempo: (138.0, 144.0), ..ATLANTA.form },
    harmony: HarmonySpec {
        scales: &[Scale::Phrygian],
        rows: &[[0, 1, 0, 6], [0, 1, 5, 6]],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0821, 0x0881, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Snare, 0x4000, 0x4000, 0.84),
            lane(Drum::Hat, 0x5555, 0x55d5, 0.44),
            lane(Drum::OpenHat, 0, 0x0400, 0.4),
        ],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x0821, 0x0881], glide: 1.0, octave: 0.25, ..SUB },
        chords: PartSpec { masks: [0x1048, 0x1048], ..HOOK },
        colour: PartSpec { masks: [0x0008, 0x0008], ..BELLS },
        ..ATLANTA.voices
    },
    band: BandSpec { players: drill_band, ..TRAP.band },
};

const PHONK: GenreSpec = GenreSpec {
    name: "phonk",
    form: FormSpec { tempo: (136.0, 156.0), ..ATLANTA.form },
    harmony: HarmonySpec {
        scales: &[Scale::Phrygian],
        rows: &[[0, 0, 2, 1], [0, 1, 2, 1]],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0411, 0x1011, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x5d55, 0.44),
            lane(Drum::OpenHat, 0, 0x0400, 0.4),
            lane(Drum::Cowbell, 0x0824, 0x0824, 0.42),
        ],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x0411, 0x1011], ..SUB },
        chords: OFF,
        colour: PartSpec { masks: [0x0824, 0x0824], ..BELLS },
        ..ATLANTA.voices
    },
    band: BandSpec { players: phonk_band, ..TRAP.band },
};

const PLUGGNB: GenreSpec = GenreSpec {
    name: "pluggnb",
    form: FormSpec { tempo: (124.0, 140.0), ..ATLANTA.form },
    harmony: HarmonySpec {
        rows: &[[0, 5, 2, 6], [0, 3, 5, 6]],
        shapes: &[Shape::Degrees(&[0, 2, 4, 6])],
        ..ATLANTA.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x1081, 0x2081, 0.98),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x5d55, 0.44),
            lane(Drum::OpenHat, 0, 0x0400, 0.4),
        ],
        ..ATLANTA.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x1081, 0x2081], ..SUB },
        chords: OFF,
        pad: PartSpec { figure: Figure::Stack, range: (52, 76), masks: [0x0004, 0x0004], ..HOOK },
        colour: PartSpec { masks: [0x001C, 0x001C], ..BELLS },
        ..ATLANTA.voices
    },
    band: BandSpec { players: pluggnb_band, ..TRAP.band },
};

fn hook_strip(level: f32, width: f32) -> Strip {
    let mut strip = Strip::plain(Track { level, width, crossover: 185.0, room: Some(-15.0), ..Track::LOW });
    let _ = strip.highpass.to(Q::ZERO, 185.0);
    strip
}

fn base_band(name: &'static str, preset: instruments::node::KitPreset) -> Band {
    let mut desk = plain_desk();
    desk.room_low_cut = Some(300.0);
    let mut sub = Strip::plain(Track { level: -1.0, width: 0.0, crossover: 150.0, ..Track::LOW });
    let _ = sub.lowpass.to(Q::ZERO, 1500.0);
    Band::with_desk(name, desk)
        .seat(KitPlayer::new(preset, 1), Strip::plain(Track { level: -4.0, crossover: 150.0, ..Track::LOW }))
        .seat(ListedPlayer { role: Kind::Bass, name: "808", recipe: BandNode::new(band::SUB_808), pitch: Some(BandNode::PITCH) }, sub)
}

fn piano_band(name: &'static str, preset: instruments::node::KitPreset) -> Band {
    base_band(name, preset)
        .seat(ListedPlayer { role: Kind::Chords, name: "piano", recipe: Grand::new(), pitch: None }, hook_strip(-6.0, 1.1))
        .seat(ListedPlayer { role: Kind::Colour, name: "bells", recipe: Bars::new(struck::MUSIC_BOX), pitch: None }, hook_strip(-10.0, 1.0))
}
fn atlanta_band() -> Band { piano_band("atlanta", kit::TR808) }
fn drill_band() -> Band { piano_band("ukdrill", kit::TR909) }
fn rage_band() -> Band {
    base_band("rage", kit::TR909).seat(
        ListedPlayer { role: Kind::Chords, name: "supersaws", recipe: Supersaws::new(band::SUPERSAW_PAD), pitch: None },
        hook_strip(-7.0, 1.5),
    )
}
fn phonk_band() -> Band {
    base_band("phonk", kit::TR808).seat(
        ListedPlayer { role: Kind::Colour, name: "cowbell", recipe: Bars::new(struck::BELL), pitch: None },
        hook_strip(-5.0, 1.0),
    )
}
fn pluggnb_band() -> Band {
    base_band("pluggnb", kit::TR808)
        .seat(
            PadPlayer {
                role: Kind::Pad,
                name: "sevenths",
                setting: pad::Setting { amp: pad::adsr(0.03, 0.2, 0.65, 0.24), ..pad::WARM.pad },
            },
            hook_strip(-8.0, 1.35),
        )
        .seat(ListedPlayer { role: Kind::Colour, name: "bells", recipe: Bars::new(struck::MUSIC_BOX), pitch: None }, hook_strip(-10.0, 1.0))
}

fn group_seed(takes: &Takes<TrapGroup>, g: TrapGroup) -> u64 {
    seed::mix(takes.seed, seed::mix(seed::from_text(g.name()), u64::from(takes.take(g))))
}

/// Write a trap arrangement from independently redrawable takes via the tower.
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
    spec.voices.bass.glide = if s.style == Style::UkDrill { 1.0 } else { s.slides.lerp(0.0, 0.95) as f32 };

    let (form_seed, harm_seed) = (group_seed(takes, Form), group_seed(takes, Harmony));
    let (drums_seed, bass_seed, mix_seed) = (group_seed(takes, Drums), group_seed(takes, Bass), group_seed(takes, Mix));

    let form_plan = compose::plan(&spec, form_seed, None)?;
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
    if let Some(t) = compose::arrange(&spec, &plan, drums_seed)?.tracks.into_iter().find(|t| t.role == Kind::Drums) {
        tracks.push(t);
    }
    if let Some(t) = compose::arrange(&spec, &plan, bass_seed)?.tracks.into_iter().find(|t| t.role == Kind::Bass) {
        tracks.push(t);
    }
    tracks.extend(
        compose::arrange(&spec, &plan, harm_seed)?
            .tracks
            .into_iter()
            .filter(|t| !matches!(t.role, Kind::Drums | Kind::Bass)),
    );
    let arr = Arrangement { plan, tracks };

    let mut band = spec.band.build();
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
                kit_id = Some(score.kit("kit", &[Form, Drums], (**k).clone())?);
            }
            ("bass", part) => {
                let mut cloned = part.clone();
                if let (Some(by), Part::Voiced { out: Out::Strip(low), .. }) = (kit_id, &mut cloned) {
                    low.pump = Some(Pump { by, depth: 0.77, release: 0.052 });
                }
                score.push::<Part>("808", &[Form, Harmony, Bass], cloned)?;
            }
            (other, part) => {
                score.push::<Part>(other, &[Form, Harmony], part.clone())?;
            }
        }
    }
    Ok(score)
}
