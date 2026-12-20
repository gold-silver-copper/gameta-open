//! Five metal line-ups over the shared composer. The low pair share a
//! gated bus: the guitar's written rests stop the bass and both amps.
//! The score also supplies the eight-bar riff another writer records.

use crate::draw::{Group, Takes};
use crate::form::{Placed, Points};
use crate::line::Line as Music;
use crate::score::{Bpm, BusDecl, Fretted, Glide, Out, Part, Rigged, Role, Score, Strip, Vel};
use crate::settings::{Kind, Settings, Spec, Unit, Value, choice, number, unit};
use crate::time::{Q, Refused, Span, refuse};
use crate::tower::catalog::{BLACK_METAL, THALL};
use crate::tower::genre::{
    Feel, Figure, FormSpec, GenreSpec, HarmonySpec, PartSpec, Pulse, RhythmSpec, SectionSpec,
    Shape, VoiceSpec,
};
use crate::tower::{
    Band, GuitarPlayer, KitPlayer, PadPlayer, RoleMask, Scale, compose, plain_desk,
};
use dsp::Touch;
use fx::desk::{DriveBus, Space, Track};
use instruments::Kind::{Bass, Chords, Colour, Drums as Percussion, Lead, Pad};
use instruments::node::guitar::{self, Guitar};
use instruments::node::kit::{self, Drum};
use instruments::node::pad;

/// What a user keeps or redraws together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThallGroup {
    /// The tuning, the cell, its frets, chords, accents, the lead.
    Riff,
    /// The tempo and the sections.
    Form,
    /// The kit's own figures: cymbals, ghosts, fills, tuning.
    Drums,
    /// The room and the breakdown's stutter.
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

crate::draw::decisions! {
    pub enum D (ThallGroup) {
        Riff => { Cell => "cell", Tuning => "tuning" },
        Form => { Band => "band", Tempo => "tempo", Order => "order", Length => "length" },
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
}

impl Default for ThallSettings {
    fn default() -> ThallSettings {
        ThallSettings {
            style: Style::Thall,
            density: Unit::half(),
            chaos: Unit::half(),
            tempo: TempoBand::Drawn,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThallField {
    Style,
    Density,
    Chaos,
    Tempo,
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
                "how many of the cell's steps are struck",
            ),
        ),
        (
            ThallField::Chaos,
            unit(
                "thall.chaos",
                "drums",
                "how many fills and ghost notes, how hard the breakdown stutters",
            ),
        ),
        (
            ThallField::Tempo,
            Spec {
                path: "thall.tempo",
                group: "form",
                says: "the tempo band: drawn, slow (84-112) or near the etude (120-130)",
                kind: Kind::Choice {
                    names: &["drawn", "slow", "etude"],
                },
            },
        ),
    ];
    fn get(&self, f: ThallField) -> Value {
        match f {
            ThallField::Style => Value::Choice(self.style as usize),
            ThallField::Density => Value::Number(self.density.get()),
            ThallField::Chaos => Value::Number(self.chaos.get()),
            ThallField::Tempo => {
                Value::Choice(BANDS.iter().position(|b| *b == self.tempo).unwrap_or(0))
            }
        }
    }
    fn set(&mut self, f: ThallField, v: Value) -> Result<(), Refused> {
        match f {
            ThallField::Style => self.style = choice(v, STYLES)?,
            ThallField::Density => self.density = number(v)?,
            ThallField::Chaos => self.chaos = number(v)?,
            ThallField::Tempo => self.tempo = choice(v, &BANDS)?,
        }
        Ok(())
    }
}

// A picked figure and a ringing chord are two jobs for the same hands.
// They take turns: Chords carries the riff, Colour the slow answers.
const LOW: RoleMask = RoleMask::NONE.with(Percussion).with(Bass);
const RIFF: SectionSpec = SectionSpec {
    name: "riff",
    role: Role::Hard,
    bars: 5,
    energy: 1.0,
    active: LOW.with(Chords),
};
const BREAK: SectionSpec = SectionSpec {
    name: "breakdown",
    role: Role::Hard,
    bars: 3,
    energy: 0.95,
    active: LOW.with(Colour).with(Lead).with(Pad),
};
const INTRO: SectionSpec = SectionSpec {
    name: "intro",
    role: Role::Open,
    bars: 1,
    energy: 0.72,
    active: LOW.with(Chords),
};
const END: SectionSpec = SectionSpec {
    name: "end",
    role: Role::Close,
    bars: 1,
    energy: 0.8,
    active: RoleMask::NONE.with(Colour),
};
const REPRISE: &[SectionSpec] = &[
    INTRO,
    SectionSpec { bars: 2, ..RIFF },
    SectionSpec { bars: 2, ..BREAK },
    SectionSpec { bars: 2, ..RIFF },
    END,
];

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
const STANDARD: GenreSpec = GenreSpec {
    form: FormSpec {
        sections: &[INTRO, RIFF, BREAK, END],
        target_secs: 22.0,
        ..THALL.form
    },
    rhythm: RhythmSpec {
        groove: STOMP,
        fill: 0.0,
        ..THALL.rhythm
    },
    voices: VoiceSpec {
        bass: CELL,
        chords: PartSpec {
            figure: Figure::Arpeggio,
            ..CELL
        },
        lead: PartSpec {
            density: 1.0,
            ..THALL.voices.lead
        },
        colour: RING,
        ..THALL.voices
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
    ..STANDARD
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
    ..STANDARD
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
    spec.form.target_secs = t.range(D::Length, 0, 20.0, 27.0) as f32;
    // Leave room for a complete two-bar answer after the breakdown.
    if spec.form.target_secs * bpm / 240.0 >= 9.5 && t.chance(D::Order, 0, 0.45) {
        spec.form.sections = REPRISE;
    }
    // Leave the pedal accents in place. Density puts extra strokes in
    // the holes; the cell is never silent at its low corner.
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

/// Two textures of the same rhythm chair. Merge the composer's chord
/// and colour lines before seating them, so one pair of hands plays both.
fn arrangement(
    t: &Takes<ThallGroup>,
    spec: &GenreSpec,
) -> Result<crate::tower::Arrangement, Refused> {
    let riff = group_seed(t, ThallGroup::Riff);
    let plan = compose::plan(spec, riff, None)?;
    let mut arr = compose::arrange(spec, &plan, riff)?;
    let mut rhythm = Vec::new();
    let mut tracks = Vec::new();
    for track in arr.tracks {
        match (track.role, track.music) {
            (Chords | Colour, Music::Notes(_, voices)) => {
                rhythm.extend(voices.into_iter().flatten())
            }
            (Percussion, Music::Drums(mut notes)) => {
                // The acoustic player preserves written timing. Lean back
                // a few milliseconds, independently for each attack, but
                // never across a sixteenth or back into a written rest.
                let tune = t.range(D::SnareTune, 0, -2.5, 0.5) as f32;
                for (i, n) in notes.iter_mut().enumerate() {
                    let late = t.range(D::Time, i as i64, 1.0, 7.0) as i64;
                    n.at = n.at.plus(Q::ratio::<1, 2048>().times(late)?)?;
                    if matches!(n.v.drum, Drum::Snare | Drum::Ghost) {
                        n.v.tune = tune;
                    }
                }
                notes.sort_by_key(|n| n.at);
                tracks.push(crate::tower::Track::new(track.name, Music::Drums(notes)));
            }
            (_, music) => tracks.push(crate::tower::Track::new(track.name, music)),
        }
    }
    // Let the last chord fall away on the low strings.
    if let Some(last) = rhythm.iter().map(|n| n.at).max() {
        let dive = Glide::new(0.0, -5.0, Q::ratio::<1, 2>(), Q::BAR)?;
        for n in rhythm.iter_mut().filter(|n| n.at == last) {
            n.v.intent.glide = Some(dive);
        }
    }
    tracks.insert(
        0,
        crate::tower::Track::new("guitars", Music::pitched(Chords, rhythm)?),
    );
    arr.tracks = tracks;
    Ok(arr)
}

fn players(t: &Takes<ThallGroup>, style: Style, key: i32, bpm: f64) -> Band {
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
            guitar(guitar::LEAD.patch, Lead, "lead", 1, 7),
            Strip::plain(Track {
                level: -15.0,
                room: Some(-16.0),
                echo: Some(-22.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            PadPlayer {
                name: "pad",
                role: Pad,
                setting: pad::DARK.pad,
            },
            Strip::plain(Track {
                level: -20.0,
                room: Some(-8.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            KitPlayer::new(preset, group_seed(t, ThallGroup::Drums)),
            Strip::plain(Track {
                level: -4.0,
                ..Track::PLAIN
            }),
        )
}

fn stutter(t: &Takes<ThallGroup>, span: Span, chaos: Unit) -> Result<Points, Refused> {
    let mut gate = vec![(Q::ZERO, -96.0)];
    for i in 0..span.len()?.times(16)?.floor() {
        if i % 4 == 3 || (i % 4 != 0 && t.chance(D::Stutter, i, chaos.lerp(0.15, 0.65))) {
            let at = span.from().plus(Q::sixteenths(i))?;
            gate.push((at, 6.0));
            let len = if i % 4 == 3 || i % 4 == 2 {
                Q::sixteenths(1)
            } else {
                Q::ratio::<1, 32>()
            };
            gate.push((at.plus(len)?, -96.0));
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

pub fn thall(t: &Takes<ThallGroup>, set: &ThallSettings) -> Result<Score<ThallGroup>, Refused> {
    use ThallGroup::{Drums, Form, Mix, Riff};
    let spec = spec(t, set);
    let arr = arrangement(t, &spec)?;
    let key = arr.plan.key + 24;
    let (played, reports) = players(t, set.style, key, arr.plan.bpm.get()).perform(&arr)?;
    // The chart and the exported riff name the actual open string, not
    // just its pitch class as the plan does.
    let mut chart = played.chart.clone();
    chart.key = key;
    let end = chart.end;
    let breakdown = chart
        .sections
        .iter()
        .find(|s| s.name == "breakdown")
        .ok_or_else(|| Refused("missing breakdown".into()))?
        .span;
    let mut score = Score::new(chart, &[Riff, Form, Mix]);
    score.drew("style", spec.name.into());
    score.drew("tuning", key.to_string());
    for report in reports {
        if let Some((index, reason)) = report.missed.first() {
            return refuse(format!(
                "{} cannot play event {index}: {reason:?}",
                report.name
            ));
        }
    }
    let Some((_, _, Part::Guitars(chords))) = played.parts().iter().find(|p| p.0 == "guitars")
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
            gate: stutter(t, breakdown, set.chaos)?,
            strip: Strip {
                silent: rests(&chords.notes, end)?,
                ..Strip::plain(Track {
                    level: -4.0,
                    bell: Some(fx::desk::Bell {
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
    for &(name, _, ref part) in played.parts() {
        let mut part = part.clone();
        let reads: &[_] = match &mut part {
            Part::Guitars(g) if name != "lead" => {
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
                &[Riff, Form, Drums]
            }
            Part::Pads(p) => {
                if let Out::Strip(strip) = &mut p.out
                    && breakdown.to() < end
                {
                    strip.silent.push(Span::new(breakdown.to(), end)?);
                }
                &[Riff, Form]
            }
            _ => &[Riff, Form],
        };
        score.push::<Part>(name, reads, part)?;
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
    // (The first riff of four bars or more, else the longest.)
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
