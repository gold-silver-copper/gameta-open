//! Five full-length metal line-ups over the 6-role tower composer. The low pair
//! share a gated bus: the guitar's written rests stop the bass and both amps.
//! The score also supplies the eight-bar riff another writer records.

use crate::pattern::draw::{Group, Takes};
use crate::pattern::form::{Placed, Points};
use crate::pattern::line::Line as Music;
use crate::pattern::score::{Bpm, BusDecl, Fretted, Glide, Out, Part, Rigged, Role, Score, Strip, Vel};
use crate::pattern::settings::{self, Kind, Length, Settings, Spec, Unit, Value, choice, number, unit};
use crate::pattern::time::{Q, Refused, Span, refuse};
use crate::pattern::tower::catalog::{BLACK_METAL, THALL};
use crate::pattern::tower::genre::{
    BandSpec, Feel, Figure, FormSpec, GenreSpec, HarmonySpec, Modulation, Palette, PartSpec, Pulse,
    RhythmSpec, SectionSpec, Shape, Sound::*, VoiceSpec,
};
use crate::pattern::tower::{
    Band, GuitarPlayer, KitPlayer, Plan, RoleMask, Scale, compose, plain_desk,
};
use dsp::Touch;
use synth::fx::desk::{DriveBus, Space, Track};
use synth::instruments::Kind::{Bass, Chords, Colour, Drums as Percussion, Lead, Pad};
use synth::instruments::node::guitar::{self, Guitar};
use synth::instruments::node::kit::{self, Drum};
use synth::instruments::node::{pad, struck, sung};

/// What a user keeps or redraws together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThallGroup {
    /// The tuning, the cell, its frets, chords, accents, the lead.
    Riff,
    /// The tempo and the sections.
    Form,
    /// The kit's own figures: cymbals, ghosts, fills, tuning.
    Drums,
    /// The room, the breakdown's stutter, and the upper chairs' palette.
    Mix,
}

impl Group for ThallGroup {
    const ALL: &'static [ThallGroup] = &[
        ThallGroup::Riff,
        ThallGroup::Form,
        ThallGroup::Drums,
        ThallGroup::Mix,
    ];
    fn name(self) -> &'static str {
        match self {
            ThallGroup::Riff => "riff",
            ThallGroup::Form => "form",
            ThallGroup::Drums => "drums",
            ThallGroup::Mix => "mix",
        }
    }
}

crate::pattern::draw::decisions! {
    pub enum D (ThallGroup) {
        Riff => { Cell => "cell", Tuning => "tuning" },
        Form => { Band => "band", Tempo => "tempo", Order => "order" },
        Drums => { Time => "time", SnareTune => "snare tune" },
        Mix => { Room => "room", Stutter => "stutter" },
    }
}

/// Which tempo a song takes: drawn, or one of two bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TempoBand {
    Drawn,
    /// The old record's half-time weight (84 to 112).
    Slow,
    /// Near the approved etude's 125 (120 to 130).
    Etude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Thall,
    Black,
    Deathcore,
    Melodeath,
    Doom,
}
const STYLES: &[Style] = &[
    Style::Thall,
    Style::Black,
    Style::Deathcore,
    Style::Melodeath,
    Style::Doom,
];

#[derive(Clone, Debug, PartialEq)]
pub struct ThallSettings {
    pub style: Style,
    pub density: Unit,
    pub chaos: Unit,
    pub tempo: TempoBand,
    pub length: Length,
}

impl Default for ThallSettings {
    fn default() -> ThallSettings {
        ThallSettings {
            style: Style::Thall,
            density: Unit::half(),
            chaos: Unit::half(),
            tempo: TempoBand::Drawn,
            length: Length::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThallField {
    Style,
    Density,
    Chaos,
    Tempo,
    Length,
}

const BANDS: [TempoBand; 3] = [TempoBand::Drawn, TempoBand::Slow, TempoBand::Etude];

impl Settings for ThallSettings {
    type Field = ThallField;
    const FIELDS: &'static [(ThallField, Spec)] = &[
        (
            ThallField::Style,
            Spec {
                path: "thall.style",
                group: "form",
                says: "tempo, phrasing and sound of the band",
                kind: Kind::Choice {
                    names: &["thall", "black", "deathcore", "melodeath", "doom"],
                },
            },
        ),
        (
            ThallField::Density,
            unit(
                "thall.density",
                "riff",
                "how many sixteenths of the riff cell are struck",
            ),
        ),
        (
            ThallField::Chaos,
            unit(
                "thall.chaos",
                "drums",
                "drum fills and the breakdown gate stutter",
            ),
        ),
        (
            ThallField::Tempo,
            Spec {
                path: "thall.tempo",
                group: "form",
                says: "the tempo band",
                kind: Kind::Choice {
                    names: &["drawn", "slow", "etude"],
                },
            },
        ),
        (ThallField::Length, settings::length("thall.length")),
    ];
    fn get(&self, f: ThallField) -> Value {
        match f {
            ThallField::Style => Value::Choice(self.style as usize),
            ThallField::Density => Value::Number(self.density.get()),
            ThallField::Chaos => Value::Number(self.chaos.get()),
            ThallField::Tempo => Value::Choice(self.tempo as usize),
            ThallField::Length => Value::Number(self.length.seconds()),
        }
    }
    fn set(&mut self, f: ThallField, v: Value) -> Result<(), Refused> {
        match f {
            ThallField::Style => self.style = choice(v, STYLES)?,
            ThallField::Density => self.density = number(v)?,
            ThallField::Chaos => self.chaos = number(v)?,
            ThallField::Tempo => self.tempo = choice(v, &BANDS)?,
            ThallField::Length => self.length = settings::seconds(v)?,
        }
        Ok(())
    }
}

const LOW: RoleMask = RoleMask::NONE.with(Percussion).with(Bass);
const AIR: RoleMask = RoleMask::NONE.with(Pad).with(Lead).with(Colour);
const INTRO: SectionSpec = SectionSpec {
    name: "intro",
    role: Role::Open,
    bars: 4,
    energy: 0.72,
    active: LOW.with(Chords),
};
const RIFF: SectionSpec = SectionSpec {
    name: "riff",
    role: Role::Hard,
    bars: 12,
    energy: 1.0,
    active: LOW.with(Chords),
};
const VOID: SectionSpec = SectionSpec {
    name: "void",
    role: Role::Quiet,
    bars: 6,
    energy: 0.36,
    active: AIR,
};
const CLIMB: SectionSpec = SectionSpec {
    name: "climb",
    role: Role::Lift,
    bars: 2,
    energy: 0.78,
    active: AIR.with(Chords).with(Bass),
};
const BREAK: SectionSpec = SectionSpec {
    name: "breakdown",
    role: Role::Hard,
    bars: 8,
    energy: 0.95,
    active: LOW.with(Chords).with(Lead).with(Pad),
};
const END: SectionSpec = SectionSpec {
    name: "end",
    role: Role::Close,
    bars: 2,
    energy: 0.75,
    active: RoleMask::NONE.with(Chords).with(Colour),
};

const FULL_ARC: &[SectionSpec] = &[INTRO, RIFF, VOID, CLIMB, BREAK, RIFF, END];
const EXTENDED_ARC: &[SectionSpec] = &[INTRO, RIFF, VOID, BREAK, RIFF, VOID, CLIMB, BREAK, RIFF, END];

const fn lane(drum: Drum, masks: [u32; 2], velocity: f32) -> Pulse {
    Pulse {
        drum,
        masks,
        velocity,
    }
}
const STOMP: &[Pulse] = &[
    lane(Drum::Kick, [0x0411, 0x1101], 1.0),
    lane(Drum::China, [0x1111, 0x1111], 0.79),
    lane(Drum::Ghost, [0x0040, 0x4000], 0.37),
];
const CELL: PartSpec = PartSpec {
    masks: [0x0c33, 0x3313],
    density: 1.0,
    short: 1.0,
    octave: 0.0,
    ..THALL.voices.bass
};
const RING: PartSpec = PartSpec {
    figure: Figure::Stack,
    masks: [0x0101, 0x0101],
    short: 0.0,
    glide: 0.2,
    ..CELL
};

// Seeded upper-band palette: rhythm guitars, bass and acoustic kit stay tied
// to the style's tuning and gated bus, while lead, pad and colour draw per seed.
const METAL_PALETTE: Palette = Palette {
    name: "metal",
    drums: &[Kit(kit::TIGHT)],
    bass: &[Guitar(&guitar::BASSGTR)],
    chords: &[Guitar(&guitar::THALL)],
    lead: &[
        Guitar(&guitar::LEAD),
        Guitar(&guitar::PICKED_LEAD),
        Violin,
        Viola,
    ],
    pad: &[Cloud(&pad::DARK), PipePad, Choir(&sung::DARK_CHOIR)],
    colour: &[
        Bars(&struck::BELL),
        Bars(&struck::MARIMBA),
        Bars(&struck::VIBES),
        Bars(&struck::GLOCKENSPIEL),
    ],
};
const BLACK_PALETTE: Palette = Palette {
    name: "frost",
    lead: &[
        Guitar(&guitar::LEAD),
        Violin,
        Guitar(&guitar::PICKED_LEAD),
        Viola,
    ],
    ..METAL_PALETTE
};
const DOOM_PALETTE: Palette = Palette {
    name: "doom",
    lead: &[
        Guitar(&guitar::LEAD),
        Viola,
        Guitar(&guitar::PICKED_LEAD),
        Violin,
    ],
    pad: &[PipePad, Cloud(&pad::DARK), Choir(&sung::DARK_CHOIR)],
    ..METAL_PALETTE
};

const STANDARD: GenreSpec = GenreSpec {
    form: FormSpec {
        sections: FULL_ARC,
        archetypes: &[],
        pass_evolution: false,
        target_secs: Length::USUAL as f32,
        ..THALL.form
    },
    harmony: HarmonySpec {
        progressions: &[],
        rhythm_bars: &[],
        modulation: Modulation::None,
        ..THALL.harmony
    },
    rhythm: RhythmSpec {
        groove: STOMP,
        grooves: &[],
        riff_cycles: &[],
        fill: 0.0,
        ..THALL.rhythm
    },
    voices: VoiceSpec {
        bass: CELL,
        chords: PartSpec {
            figure: Figure::Stack,
            short: 0.78,
            ..CELL
        },
        lead: PartSpec {
            density: 0.72,
            ..THALL.voices.lead
        },
        pad: THALL.voices.pad,
        colour: PartSpec {
            density: 0.65,
            ..THALL.voices.colour
        },
        riff_cycles: &[],
        lock_bass: false,
        riser: false,
        ..THALL.voices
    },
    band: BandSpec {
        palette: METAL_PALETTE,
        ..THALL.band
    },
    ..THALL
};
const BLACK: GenreSpec = GenreSpec {
    name: "black",
    form: FormSpec {
        tempo: (190.0, 218.0),
        ..STANDARD.form
    },
    harmony: BLACK_METAL.harmony,
    rhythm: RhythmSpec {
        feel: Feel::Double,
        groove: &[
            lane(Drum::Kick, [0x5555; 2], 0.94),
            lane(Drum::Crash, [0x1111; 2], 0.68),
        ],
        ..STANDARD.rhythm
    },
    voices: VoiceSpec {
        chords: PartSpec {
            range: (48, 71),
            short: 0.0,
            ..BLACK_METAL.voices.chords
        },
        bass: PartSpec {
            masks: [0x1111; 2],
            short: 0.0,
            ..CELL
        },
        ..STANDARD.voices
    },
    band: BandSpec {
        palette: BLACK_PALETTE,
        ..STANDARD.band
    },
};
const DEATHCORE: GenreSpec = GenreSpec {
    name: "deathcore",
    form: FormSpec {
        tempo: (132.0, 158.0),
        ..STANDARD.form
    },
    harmony: HarmonySpec {
        scales: &[Scale::Locrian, Scale::Phrygian],
        shapes: &[Shape::Semitones(&[0, 6, 7])],
        ..STANDARD.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, [0x0505, 0x2141], 1.0),
            lane(Drum::China, [0x0101; 2], 0.86),
        ],
        ..STANDARD.rhythm
    },
    voices: VoiceSpec {
        chords: PartSpec {
            masks: [0x0505, 0x2141],
            figure: Figure::Stack,
            ..CELL
        },
        bass: PartSpec {
            masks: [0x0505, 0x2141],
            ..CELL
        },
        ..STANDARD.voices
    },
    ..STANDARD
};
const MELODEATH: GenreSpec = GenreSpec {
    name: "melodeath",
    form: FormSpec {
        tempo: (162.0, 188.0),
        ..STANDARD.form
    },
    harmony: HarmonySpec {
        scales: &[Scale::Aeolian, Scale::HarmonicMinor],
        rows: &[[0, 5, 6, 4], [0, 3, 5, 6]],
        shapes: &[Shape::Degrees(&[0, 2, 4])],
        ..STANDARD.harmony
    },
    rhythm: RhythmSpec {
        feel: Feel::Straight,
        groove: &[
            lane(Drum::Kick, [0x1111; 2], 0.95),
            lane(Drum::Ride, [0x5555; 2], 0.7),
        ],
        ..STANDARD.rhythm
    },
    voices: VoiceSpec {
        chords: PartSpec {
            figure: Figure::Arpeggio,
            masks: [0xdddd, 0x5555],
            range: (40, 63),
            short: 0.32,
            ..CELL
        },
        bass: PartSpec {
            masks: [0x1111; 2],
            ..CELL
        },
        ..STANDARD.voices
    },
    ..STANDARD
};
const DOOM: GenreSpec = GenreSpec {
    name: "doom",
    form: FormSpec {
        tempo: (64.0, 78.0),
        ..STANDARD.form
    },
    harmony: HarmonySpec {
        bars_per_chord: 2,
        shapes: &[Shape::Semitones(&[0, 7])],
        ..STANDARD.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, [1, 0x401], 1.0),
            lane(Drum::China, [0x0101; 2], 0.76),
        ],
        ..STANDARD.rhythm
    },
    voices: VoiceSpec {
        chords: PartSpec {
            masks: [1, 0x0101],
            glide: 0.65,
            ..RING
        },
        bass: PartSpec {
            masks: [1, 0x0101],
            short: 0.0,
            ..CELL
        },
        ..STANDARD.voices
    },
    band: BandSpec {
        palette: DOOM_PALETTE,
        ..STANDARD.band
    },
};

fn group_seed(t: &Takes<ThallGroup>, g: ThallGroup) -> u64 {
    seed::mix(
        t.seed,
        seed::mix(seed::from_text(g.name()), u64::from(t.take(g))),
    )
}

fn spec(t: &Takes<ThallGroup>, set: &ThallSettings) -> GenreSpec {
    let mut spec = match set.style {
        Style::Thall => STANDARD,
        Style::Black => BLACK,
        Style::Deathcore => DEATHCORE,
        Style::Melodeath => MELODEATH,
        Style::Doom => DOOM,
    };
    let (lo, hi) = match set.tempo {
        TempoBand::Slow => (84.0, 112.0),
        TempoBand::Etude => (120.0, 130.0),
        TempoBand::Drawn if set.style == Style::Thall => {
            if t.chance(D::Band, 0, 0.5) {
                (84.0, 112.0)
            } else {
                (120.0, 130.0)
            }
        }
        TempoBand::Drawn => spec.form.tempo,
    };
    let bpm = t.range(D::Tempo, 0, lo.into(), hi.into()).round() as f32;
    spec.form.tempo = (bpm, bpm);
    let tuning = t.range(D::Tuning, 0, 3.0, 8.0) as i32;
    spec.form.key = (tuning, tuning);
    spec.form.target_secs = set.length.seconds() as f32;
    if set.length.seconds() >= 220.0 || (set.length.seconds() >= 150.0 && t.chance(D::Order, 0, 0.45))
    {
        spec.form.sections = EXTENDED_ARC;
    }
    if set.style == Style::Thall {
        let masks = match set.density.get() {
            x if x < 0.3 => [0x0411, 0x1101],
            x if x > 0.7 => [0x1c77, 0x7733],
            _ if t.chance(D::Cell, 0, 0.5) => [0x0c13, 0x3103],
            _ => CELL.masks,
        };
        spec.voices.chords.masks = masks;
        spec.voices.bass.masks = masks;
    } else {
        spec.voices.chords.density = set.density.lerp(0.7, 1.0) as f32;
    }
    // The tom run needs four returning hand strokes inside one beat.
    // Above this tempo the drummer stays on the cymbal instead.
    spec.rhythm.fill = if bpm > 155.0 {
        0.0
    } else {
        set.chaos.lerp(0.0, 0.75) as f32
    };
    spec
}

/// Close the driven bus in the written gaps, including the release of
/// the bass and the amp. Equal onsets are one chord, never separate cuts.
fn rests(notes: &[Placed<Fretted>], end: Q) -> Result<Vec<Span>, Refused> {
    let mut out = Vec::new();
    let mut until = Q::ZERO;
    for note in notes {
        if note.at > until {
            out.push(Span::new(until, note.at)?);
        }
        until = until.max(note.at.plus(note.len)?);
    }
    if until < end {
        out.push(Span::new(until, end)?);
    }
    Ok(out)
}

fn arrangement(
    t: &Takes<ThallGroup>,
    spec: &GenreSpec,
) -> Result<crate::pattern::tower::Arrangement, Refused> {
    let form_seed = group_seed(t, ThallGroup::Form);
    let riff_seed = group_seed(t, ThallGroup::Riff);
    let drums_seed = group_seed(t, ThallGroup::Drums);
    let target = Some(spec.form.target_secs);

    let form_plan = compose::plan(spec, form_seed, target)?;
    let exact_secs = form_plan.end.to_f64() as f32 * 240.0 / form_plan.bpm.get() as f32;
    let riff_plan = compose::plan(spec, riff_seed, Some(exact_secs))?;
    let plan = Plan::new(
        form_plan.bpm,
        riff_plan.key,
        riff_plan.scale,
        form_plan.end,
        form_plan.sections,
        riff_plan.chords,
        riff_plan.motif,
    )?;

    let riff_arr = compose::arrange(spec, &plan, riff_seed)?;
    let drums_arr = compose::arrange(spec, &plan, drums_seed)?;
    let mut tracks = Vec::new();
    for track in riff_arr.tracks {
        match (track.role, track.music) {
            (Percussion, _) => {}
            (Chords, Music::Notes(_, voices)) => {
                // Palm-muted chugs stay single-string on the low root; ringing
                // accents and chords keep their full polyphonic stack.
                let mut rhythm: Vec<_> = voices.into_iter().flatten().collect();
                rhythm.sort_by(|a, b| a.at.cmp(&b.at).then(a.v.pitch.total_cmp(&b.v.pitch)));
                let mut kept: Vec<_> = Vec::with_capacity(rhythm.len());
                for n in rhythm {
                    let dup_chug = n.len < Q::sixteenths(1)
                        && kept.last().is_some_and(|p: &Placed<crate::pattern::line::Note>| {
                            p.at == n.at && p.len < Q::sixteenths(1)
                        });
                    if !dup_chug {
                        kept.push(n);
                    }
                }
                if let Some(last) = kept.iter().map(|n| n.at).max() {
                    let dive = Glide::new(0.0, -5.0, Q::ratio::<1, 2>(), Q::BAR)?;
                    for n in kept.iter_mut().filter(|n| n.at == last) {
                        n.v.intent.glide = Some(dive);
                    }
                }
                tracks.push(crate::pattern::tower::Track::new(
                    "guitars",
                    Music::pitched(Chords, kept)?,
                ));
            }
            (_, music) => tracks.push(crate::pattern::tower::Track::new(track.name, music)),
        }
    }
    if let Some(Music::Drums(mut notes)) = drums_arr
        .tracks
        .into_iter()
        .find(|tr| tr.role == Percussion)
        .map(|tr| tr.music)
    {
        // Respect sustained acoustic body limits (`Drummer::plain()`):
        // thin single-pedal kicks under 130 ms and fast-tempo 16th fill bursts.
        let bpm = plan.bpm.get();
        let bar_secs = 240.0 / bpm;
        let mut last_kick: Option<f64> = None;
        let mut last_hand: std::collections::BTreeMap<u8, f64> = std::collections::BTreeMap::new();
        notes.retain(|n| {
            let t_sec = n.at.to_f64() * bar_secs;
            if n.v.drum == Drum::Kick {
                if last_kick.is_some_and(|prev| t_sec - prev < 0.13) {
                    return false;
                }
                last_kick = Some(t_sec);
                true
            } else {
                if bpm > 155.0 && !n.at.times(8).is_ok_and(|q| q.den() == 1) {
                    return false;
                }
                let key = n.v.drum as u8;
                if bpm > 140.0 && last_hand.get(&key).is_some_and(|prev| t_sec - prev < 0.175) {
                    return false;
                }
                last_hand.insert(key, t_sec);
                true
            }
        });
        let tune = t.range(D::SnareTune, 0, -2.5, 0.5) as f32;
        for (i, n) in notes.iter_mut().enumerate() {
            let late = t.range(D::Time, i as i64, 1.0, 7.0) as i64;
            n.at = n.at.plus(Q::ratio::<1, 2048>().times(late)?)?;
            if matches!(n.v.drum, Drum::Snare | Drum::Ghost) {
                n.v.tune = tune;
            }
        }
        notes.sort_by_key(|n| n.at);
        tracks.push(crate::pattern::tower::Track::new("kit", Music::Drums(notes)));
    }
    Ok(crate::pattern::tower::Arrangement { plan, tracks })
}

fn core_band(t: &Takes<ThallGroup>, style: Style, key: i32, bpm: f64) -> Band {
    let mut desk = plain_desk();
    desk.room_low_cut = Some(300.0);
    desk.space = Space {
        decay: t.range(D::Room, 0, 4.0, 6.0) as f32,
        size: t.range(D::Room, 1, 1.4, 1.8) as f32,
        damp: 0.5,
        predelay: 0.03,
        echo: (45.0 / bpm) as f32,
        feedback: 0.35,
        echo_low: 400.0,
    };
    let mut patch = match style {
        Style::Thall => guitar::THALL,
        Style::Black => guitar::SCOOPED,
        Style::Deathcore => guitar::DJENT,
        Style::Melodeath => guitar::GUITAR,
        Style::Doom => guitar::SLUDGE,
    }
    .patch;
    patch.double = 0.0;
    let preset = if matches!(style, Style::Black | Style::Doom) {
        kit::STAGE
    } else {
        kit::TIGHT
    };
    let guitar = |patch, role, name, takes, seed| GuitarPlayer {
        role,
        name,
        takes,
        guitar: Guitar::with(patch).tuned(key as f32).seed(seed),
    };
    Band::with_desk("metal", desk)
        .seat(
            guitar(patch, Chords, "guitars", 2, 11),
            Strip::plain(Track::LOW),
        )
        .seat(
            guitar(guitar::BASSGTR.patch, Bass, "bass", 1, 17),
            Strip::plain(Track::LOW),
        )
        .seat(
            KitPlayer::new(preset, group_seed(t, ThallGroup::Drums)),
            Strip::plain(Track {
                level: -4.0,
                ..Track::PLAIN
            }),
        )
}

fn stutter(t: &Takes<ThallGroup>, spans: &[Span], chaos: Unit) -> Result<Points, Refused> {
    let mut gate = vec![(Q::ZERO, -96.0)];
    let mut step = 0i64;
    for &span in spans {
        for i in 0..span.len()?.times(16)?.floor() {
            if i % 4 == 3 || (i % 4 != 0 && t.chance(D::Stutter, step, chaos.lerp(0.15, 0.65))) {
                let at = span.from().plus(Q::sixteenths(i))?;
                gate.push((at, 6.0));
                let len = if i % 4 == 3 || i % 4 == 2 {
                    Q::sixteenths(1)
                } else {
                    Q::ratio::<1, 32>()
                };
                gate.push((at.plus(len)?, -96.0));
            }
            step += 1;
        }
    }
    Ok(gate)
}

/// Alternate the hand only inside a run. The first stroke after each
/// breath carries the weight of the arm again.
fn picking(notes: &mut [Placed<Fretted>], style: Style) -> Result<(), Refused> {
    let mut next = None;
    for n in notes {
        if n.len < Q::sixteenths(1) {
            let follow = next == Some(n.at);
            n.v.touch = if follow { Touch::Up } else { Touch::Picked };
            n.v.vel = if follow {
                Vel::pct::<70>()
            } else {
                Vel::pct::<97>()
            };
            next = Some(n.at.plus(Q::sixteenths(1))?);
        } else if style == Style::Black && n.len <= Q::sixteenths(2) {
            n.v.touch = Touch::Tremolo;
        }
    }
    Ok(())
}

fn mute_breakdowns(out: &mut Out, breakdowns: &[Span], level: f32) {
    if let Out::Strip(strip) = out {
        strip.track.level = strip.track.level.min(level);
        strip.silent.extend_from_slice(breakdowns);
    }
}

pub fn thall(t: &Takes<ThallGroup>, set: &ThallSettings) -> Result<Score<ThallGroup>, Refused> {
    use ThallGroup::{Drums, Form, Mix, Riff};
    let spec = spec(t, set);
    let arr = arrangement(t, &spec)?;
    let key = arr.plan.key + 24;

    // Core rhythm section (style-specific guitars + bass + acoustic kit)
    // and seeded upper ensemble (lead + pad + colour from `build_seeded`).
    let core_arr = crate::pattern::tower::Arrangement {
        plan: arr.plan.clone(),
        tracks: arr
            .tracks
            .iter()
            .filter(|tr| matches!(tr.role, Chords | Bass | Percussion))
            .cloned()
            .collect(),
    };
    let upper_arr = crate::pattern::tower::Arrangement {
        plan: arr.plan.clone(),
        tracks: arr
            .tracks
            .iter()
            .filter(|tr| matches!(tr.role, Lead | Pad | Colour))
            .cloned()
            .collect(),
    };
    let (played_core, core_reports) =
        core_band(t, set.style, key, arr.plan.bpm.get()).perform(&core_arr)?;
    let mix_seed = group_seed(t, Mix) | 1;
    let (played_upper, upper_reports) = spec.band.build_seeded(mix_seed).perform(&upper_arr)?;

    for report in core_reports.into_iter().chain(upper_reports) {
        if let Some((index, reason)) = report.missed.first() {
            return refuse(format!(
                "{} cannot play event {index}: {reason:?}",
                report.name
            ));
        }
    }

    let mut chart = played_core.chart.clone();
    chart.key = key;
    let end = chart.end;
    let breakdowns: Vec<Span> = chart
        .sections
        .iter()
        .filter(|s| s.name == "breakdown")
        .map(|s| s.span)
        .collect();
    if breakdowns.is_empty() {
        return refuse("missing breakdown");
    }

    let mut score = Score::new(chart, &[Riff, Form, Mix]);
    score.drew("style", spec.name.into());
    score.drew("tuning", key.to_string());

    let Some((_, _, Part::Guitars(chords))) = played_core.parts().iter().find(|p| p.0 == "guitars")
    else {
        return refuse("missing rhythm guitar");
    };
    let bus = score.bus(
        "band",
        &[Riff, Form, Mix],
        BusDecl {
            drive: Some(DriveBus {
                drive: 0.7,
                crossover: 600.0,
            }),
            gate: stutter(t, &breakdowns, set.chaos)?,
            strip: Strip {
                silent: rests(&chords.notes, end)?,
                ..Strip::plain(Track {
                    level: -4.0,
                    bell: Some(synth::fx::desk::Bell {
                        hz: 360.0,
                        q: 1.0,
                        db: -1.5,
                    }),
                    room: Some(match set.style {
                        Style::Black => -11.0,
                        Style::Doom => -14.0,
                        Style::Deathcore => -28.0,
                        Style::Thall => -15.5,
                        Style::Melodeath => -18.0,
                    }),
                    ..Track::LOW
                })
            },
        },
    )?;

    for &(name, _, ref part) in played_core.parts() {
        let mut part = part.clone();
        let reads: &[_] = match &mut part {
            Part::Guitars(g) => {
                let rhythm = name == "guitars";
                picking(&mut g.notes, set.style)?;
                g.out = Out::Bus {
                    bus,
                    gain: if rhythm { 0.0 } else { 1.9 },
                    driven: rhythm,
                };
                &[Riff, Form]
            }
            Part::Kit(k) => {
                k.groups.kick.track = Track::LOW;
                k.groups.snare.track = Track {
                    level: -2.0,
                    room: Some(-18.0),
                    ..Track::PLAIN
                };
                k.groups.cymbals.track = Track {
                    level: -6.0,
                    room: Some(-20.0),
                    ..Track::PLAIN
                };
                &[Form, Drums]
            }
            _ => &[Riff, Form],
        };
        score.push::<Part>(name, reads, part)?;
    }

    for &(name, _, ref part) in played_upper.parts() {
        let mut part = part.clone();
        let cap = match name {
            "lead" => -14.0,
            "pad" => -18.0,
            _ => -13.0,
        };
        match &mut part {
            Part::Guitars(g) => mute_breakdowns(&mut g.out, &breakdowns, cap),
            Part::Pads(p) => mute_breakdowns(&mut p.out, &breakdowns, cap),
            Part::Voiced { out, .. } => mute_breakdowns(out, &breakdowns, cap),
            Part::Wobble(w) => mute_breakdowns(&mut w.out, &breakdowns, cap),
            Part::Kit(_) | Part::Tape { .. } => {}
        }
        score.push::<Part>(name, &[Riff, Form, Mix], part)?;
    }
    Ok(score)
}

/// The thall riff as another writer takes it: what this writer publishes
/// of a song (its guitars and its bass over the first eight bars of its
/// riffs, looped where they are shorter, from bar 0), its tempo and its key
/// (MIDI).
#[derive(Clone, Debug, PartialEq)]
pub struct Published {
    pub guitars: Rigged,
    pub bass: Rigged,
    pub bpm: Bpm,
    pub key: i32,
}

/// The riff of the song `t` and `set` write.
pub fn published(t: &Takes<ThallGroup>, set: &ThallSettings) -> Result<Published, Refused> {
    let score = thall(t, set)?;
    let riffs: Vec<Span> = (score.chart.sections.iter())
        .filter(|x| x.name == "riff")
        .map(|x| x.span)
        .collect();
    let span = riffs
        .iter()
        .find(|x| x.len().is_ok_and(|l| l >= Q::bars(4)))
        .or_else(|| riffs.iter().max_by_key(|x| x.len().unwrap_or(Q::ZERO)))
        .copied()
        .ok_or_else(|| Refused("a thall song with no riff".into()))?;
    let len = span.len()?;
    let eight = Q::bars(8);
    let part = |name: &str| -> Result<Rigged, Refused> {
        let Some((_, _, Part::Guitars(g))) = score.parts().iter().find(|p| p.0 == name) else {
            return refuse(format!("a thall song with no {name}"));
        };
        let mut notes = Vec::new();
        let mut from = Q::ZERO;
        while from < eight {
            for n in g.notes.iter().filter(|n| span.holds(n.at)) {
                let at = n.at.minus(span.from())?.plus(from)?;
                if at < eight {
                    let len = n.len.min(eight.minus(at)?);
                    notes.push(Placed {
                        at,
                        len,
                        v: n.v.clone(),
                    });
                }
            }
            from = from.plus(len)?;
        }
        Ok(Rigged {
            guitar: g.guitar,
            takes: g.takes,
            spread: 1.0,
            notes,
        })
    };
    Ok(Published {
        guitars: part("guitars")?,
        bass: part("bass")?,
        bpm: score.chart.bpm,
        key: score.chart.key,
    })
}

/// A recording for another writer covers the requested eight bars, even
/// when the chosen riff has to repeat or its last attack must be cut.
#[test]
fn the_published_players_keep_the_tuning_and_fit_the_reel() {
    for &style in STYLES {
        let set = ThallSettings {
            style,
            ..ThallSettings::default()
        };
        for seed in 1..=4 {
            let t = Takes::of(seed);
            let song = thall(&t, &set).unwrap();
            let riff = published(&t, &set).unwrap();
            assert_eq!(riff.bpm, song.chart.bpm);
            assert_eq!(riff.key, song.chart.key);
            for rig in [&riff.guitars, &riff.bass] {
                assert!(!rig.notes.is_empty());
                assert!(rig.notes.windows(2).all(|pair| pair[0].at <= pair[1].at));
                assert!(rig.notes.iter().all(|n| n.at >= Q::ZERO
                    && n.len > Q::ZERO
                    && n.at.plus(n.len).unwrap() <= Q::bars(8)));
            }
        }
    }
}
