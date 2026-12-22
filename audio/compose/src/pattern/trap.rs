//! Trap, written from the top down ([`beat`]): the chords, a hook that
//! leans on a semitone and leaves rests, the 808 sliding inside those
//! rests, the kit with its rolled hats, the chords' bed, the answers and
//! the hook's half-time shadow; in six moods ([`mood`]), each its own
//! instruments, tempo, mode, progressions and 808.
mod beat;
mod harmony;
mod hats;
mod hook;
mod mood;
mod pocket;

use crate::pattern::draw::{Group, Takes};
use crate::pattern::form::{Line as Curve, Placed};
use crate::pattern::line::{Intent, Line, Note};
use crate::pattern::score::{Bpm, Glide, Out, Part, Pump, Score, Struck, Vel};
use crate::pattern::settings::{
    self, Kind as SettingKind, Length, Settings, Spec, Unit, Value, choice, number, unit,
};
use crate::pattern::time::{Q, Refused, Span};
use crate::pattern::tower::genre::Sound;
use crate::pattern::tower::{
    Arrangement, Band, BarChord, KitPlayer, Plan, PlannedSection, RoleMask, plain_desk,
};
use beat::{Ask, Beat, Hit, Seeds, Strike};
use dsp::MasterSettings;
use synth::fx::desk::Track;
use hook::HookNote;
use synth::instruments::Kind;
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
    /// The seed's own mood.
    Auto,
    Haunted,
    Plugg,
    Rage,
    Noir,
    Sacred,
    Cloud,
}
const STYLES: &[Style] = &[
    Style::Auto,
    Style::Haunted,
    Style::Plugg,
    Style::Rage,
    Style::Noir,
    Style::Sacred,
    Style::Cloud,
];

impl Style {
    /// Its row of the moods, if it is one.
    fn mood(self) -> Option<usize> {
        match self {
            Style::Auto => None,
            Style::Haunted => Some(0),
            Style::Plugg => Some(1),
            Style::Rage => Some(2),
            Style::Noir => Some(3),
            Style::Sacred => Some(4),
            Style::Cloud => Some(5),
        }
    }
}

/// Where a beat's low end comes from: its 808's way with the bar, its
/// kicks, its tempo and its drum machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pocket {
    /// The seed's own.
    Auto,
    Atlanta,
    Drill,
    Memphis,
    Rage,
    Houston,
}
const POCKETS: &[Pocket] = &[
    Pocket::Auto,
    Pocket::Atlanta,
    Pocket::Drill,
    Pocket::Memphis,
    Pocket::Rage,
    Pocket::Houston,
];

#[derive(Clone, Debug, PartialEq)]
pub struct TrapSettings {
    pub style: Style,
    pub pocket: Pocket,
    pub hats: Unit,
    pub slides: Unit,
    pub length: Length,
}
impl Default for TrapSettings {
    fn default() -> Self {
        Self {
            style: Style::Auto,
            pocket: Pocket::Auto,
            hats: Unit::half(),
            slides: Unit::half(),
            length: Length::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapField {
    Style,
    Pocket,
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
                says: "the mood: its instruments, tempo, mode, chords and 808",
                kind: SettingKind::Choice {
                    names: &[
                        "auto", "haunted", "plugg", "rage", "noir", "sacred", "cloud",
                    ],
                },
            },
        ),
        (
            TrapField::Pocket,
            Spec {
                path: "trap.pocket",
                group: "form",
                says: "the region: its 808's way with the bar, its kicks and its tempo",
                kind: SettingKind::Choice {
                    names: &["auto", "atlanta", "drill", "memphis", "rage", "houston"],
                },
            },
        ),
        (
            TrapField::Hats,
            unit("trap.hats", "drums", "how busy the hats are"),
        ),
        (
            TrapField::Slides,
            unit(
                "trap.slides",
                "bass",
                "how many of its pocket's slides the 808 keeps",
            ),
        ),
        (TrapField::Length, settings::length("trap.length")),
    ];
    fn get(&self, f: TrapField) -> Value {
        match f {
            TrapField::Style => Value::Choice(self.style as usize),
            TrapField::Pocket => Value::Choice(self.pocket as usize),
            TrapField::Hats => Value::Number(self.hats.get()),
            TrapField::Slides => Value::Number(self.slides.get()),
            TrapField::Length => Value::Number(self.length.seconds()),
        }
    }
    fn set(&mut self, f: TrapField, v: Value) -> Result<(), Refused> {
        match f {
            TrapField::Style => self.style = choice(v, STYLES)?,
            TrapField::Pocket => self.pocket = choice(v, POCKETS)?,
            TrapField::Hats => self.hats = number(v)?,
            TrapField::Slides => self.slides = number(v)?,
            TrapField::Length => self.length = settings::seconds(v)?,
        }
        Ok(())
    }
}

fn group_seed(takes: &Takes<TrapGroup>, g: TrapGroup) -> u64 {
    seed::mix(
        takes.seed,
        seed::mix(seed::from_text(g.name()), u64::from(takes.take(g))),
    )
}

// (A beat's ticks are 960ths of a bar.)
const _: () = assert!(hook::BAR == 960);

/// `ticks` of a beat as bars.
fn q(ticks: u32) -> Result<Q, Refused> {
    Q::ratio::<1, 960>().times(i64::from(ticks))
}

fn vel(loud: f32) -> Result<Vel, Refused> {
    Vel::new(f64::from(loud.clamp(0.05, 1.0)))
}

/// `notes` as a line for `role`, each played short if `short`.
fn voiced(role: Kind, notes: &[HookNote], short: bool) -> Result<Line, Refused> {
    let mut out = Vec::with_capacity(notes.len());
    for n in notes {
        out.push(Placed {
            at: q(n.at)?,
            len: q(n.len.max(1))?,
            v: Note {
                pitch: n.midi as f32,
                vel: vel(n.loud)?,
                intent: Intent {
                    short,
                    accent: n.loud >= 0.9,
                    ..Intent::default()
                },
            },
        });
    }
    Line::pitched(role, out)
}

/// The 808's strikes as a bass line: one at a time, each cut where the
/// next begins, a strike's slide its note's glide.
fn low(strikes: &[Strike]) -> Result<Line, Refused> {
    let mut strikes = strikes.to_vec();
    strikes.sort_by_key(|s| s.at);
    strikes.dedup_by_key(|s| s.at);
    let starts: Vec<u32> = strikes.iter().map(|s| s.at).collect();
    let mut out = Vec::with_capacity(strikes.len());
    for (i, s) in strikes.iter().enumerate() {
        let next = starts.get(i + 1).copied().unwrap_or(u32::MAX);
        let len = s.len.min(next - s.at).max(1);
        let glide = match s.slide {
            Some((wait, span, by)) if by != 0 && len >= 2 => {
                let from = wait.min(len - 1);
                let to = (wait + span).clamp(from + 1, len);
                Some(Glide::new(
                    0.0,
                    by as f32,
                    q(from)?.over(q(len)?)?,
                    q(to)?.over(q(len)?)?,
                )?)
            }
            _ => None,
        };
        out.push(Placed {
            at: q(s.at)?,
            len: q(len)?,
            v: Note {
                pitch: s.midi as f32,
                vel: vel(s.loud)?,
                intent: Intent {
                    glide,
                    ..Intent::default()
                },
            },
        });
    }
    Line::pitched(Kind::Bass, out)
}

/// The kit's strokes as a drum line, in order.
fn struck(hits: &[Hit]) -> Result<Line, Refused> {
    let mut out = Vec::with_capacity(hits.len());
    for h in hits {
        out.push(Placed {
            at: q(h.at)?,
            len: q(hook::STEP / 4)?,
            v: Struck {
                drum: h.drum,
                vel: vel(h.loud)?,
                tune: h.tune,
                roll: None,
            },
        });
    }
    out.sort_by_key(|n| n.at);
    Ok(Line::Drums(out))
}

/// The plan of `beat`: its tempo, key, form and the chord of every bar.
fn plan(beat: &Beat) -> Result<Plan, Refused> {
    let scale = beat.mode.charted();
    let mut sections = Vec::with_capacity(beat.sections.len());
    let mut bar = 0i64;
    for s in &beat.sections {
        let to = bar + i64::from(s.bars);
        sections.push(PlannedSection {
            name: s.name,
            role: s.role,
            span: Span::new(Q::bars(bar), Q::bars(to))?,
            energy: s.heat.clamp(0.0, 1.0),
            active: RoleMask::ALL,
        });
        bar = to;
    }
    let degree = |root: i32| {
        let over = (root - beat.key).rem_euclid(12);
        scale.steps().iter().position(|s| *s == over).unwrap_or(0) as i32
    };
    let chords = (beat.chords.iter())
        .map(|c| BarChord {
            root_degree: degree(c.root),
            pitch_classes: c.tones.mask(),
            key_shift: 0,
            mode: None,
        })
        .collect();
    Plan::new(
        Bpm::whole(beat.bpm)?,
        beat.key,
        scale,
        Q::bars(bar),
        sections,
        chords,
        Vec::new(),
    )
}

/// A constant corner (Hz) for a strip's filter.
fn corner(hz: f32) -> Result<Curve, Refused> {
    let mut line = Curve::new();
    line.to(Q::ZERO, hz)?;
    Ok(line)
}

/// A melodic strip: nothing under 190 Hz (that is the 808's), its sends
/// to the room and the echo.
fn clear(level: f32, pan: f32, room: f32, echo: Option<f32>) -> Result<crate::pattern::score::Strip, Refused> {
    let mut strip = crate::pattern::score::Strip::plain(Track {
        level,
        pan,
        crossover: 190.0,
        room: Some(room),
        echo,
        ..Track::LOW
    });
    strip.highpass = corner(190.0)?;
    Ok(strip)
}

/// The master a trap record is pressed with: glued, its clip driven, a
/// little more sub.
const MASTER: MasterSettings = MasterSettings {
    shelf_db: 1.5,
    glue_db: -16.0,
    ratio: 3.0,
    makeup_db: 7.0,
    drive: 0.6,
    ..MasterSettings::BAND
};

/// Write a trap beat from independently redrawable takes.
pub fn trap(takes: &Takes<TrapGroup>, s: &TrapSettings) -> Result<Score<TrapGroup>, Refused> {
    use TrapGroup::{Bass, Drums, Form, Harmony, Mix};
    let seeds = Seeds {
        turn: takes.seed.wrapping_add(7 * u64::from(takes.take(Form))),
        form: group_seed(takes, Form),
        harmony: group_seed(takes, Harmony),
        drums: group_seed(takes, Drums),
        bass: group_seed(takes, Bass),
    };
    let mix_seed = group_seed(takes, Mix);
    let beat = beat::compose(
        &seeds,
        &Ask {
            mood: s.style.mood(),
            region: (s.pocket as usize).checked_sub(1),
            seconds: s.length.seconds(),
            rolls: s.hats.get() as f32,
            slides: s.slides.get() as f32,
        },
    )?;
    let plan = plan(&beat)?;
    let mood = beat.mood;

    let mut tracks = vec![
        crate::pattern::tower::Track::new("kit", struck(&beat.kit)?),
        crate::pattern::tower::Track::new("808", low(&beat.sub)?),
        crate::pattern::tower::Track::new("hook", voiced(Kind::Lead, &beat.hook, beat.lead.short)?),
    ];
    for (name, role, notes, short) in [
        ("reply", Kind::Colour, &beat.answers, beat.reply.short),
        ("bed", Kind::Pad, &beat.bed, false),
        ("shadow", Kind::Chords, &beat.under, false),
    ] {
        if !notes.is_empty() {
            tracks.push(crate::pattern::tower::Track::new(name, voiced(role, notes, short)?));
        }
    }
    let arr = Arrangement { plan, tracks };

    // The band: the kit, the mood's 808, and its cast in the room.
    let mut room = Rng::stream(mix_seed, seed::from_text("room"), 0);
    let mut desk = plain_desk();
    desk.master = MASTER;
    desk.space.decay = (mood.room * room.range(1.15, 1.5)).min(6.0);
    // (The echo: a dotted eighth.)
    desk.space.echo = (45.0 / arr.plan.bpm.get()) as f32;
    desk.space.feedback = 0.3;
    desk.room_low_cut = Some(300.0);
    let echo = Some(-22.0 + 40.0 * mood.echo);
    let seat_seed = mix_seed | 1;
    let low_strip = crate::pattern::score::Strip::plain(Track {
        level: beat.region.level(),
        crossover: 150.0,
        ..Track::LOW
    });
    let mut dark = clear(-8.0, 0.12, -10.0, None)?;
    if mood.comp.is_none() {
        // (The shadow alone: dark, under the hook.)
        dark.lowpass = corner(1500.0)?;
    }
    let mut band = Band::with_desk("trap", desk).seat(
        KitPlayer::new(beat.region.kit(), seat_seed),
        crate::pattern::score::Strip::plain(Track {
            level: -3.0,
            ..Track::LOW
        }),
    );
    band = Sound::Tone(beat.region.sub()).seat(band, Kind::Bass, low_strip, seat_seed);
    band = (beat.lead.sound).seat(band, Kind::Lead, clear(-1.0, -0.08, -10.0, echo)?, seat_seed);
    band = (beat.reply.sound).seat(band, Kind::Colour, clear(-6.0, 0.32, -10.0, echo)?, seat_seed);
    band = mood.bed.seat(band, Kind::Pad, clear(-7.0, 0.0, -6.0, None)?, seat_seed);
    band = (mood.comp.unwrap_or(beat.lead.sound)).seat(band, Kind::Chords, dark, seat_seed);
    let (performed, _) = band.perform(&arr)?;

    let mut score = Score::new(performed.chart.clone(), &[Form, Harmony, Mix]);
    score.drew("style", mood.name.to_owned());
    score.drew("world", mood.name.to_owned());
    score.drew("scale", beat.mode.name().to_owned());
    score.drew("kick", beat.region.sub().name.to_owned());
    score.drew("lead break", beat.region.name().to_owned());
    score.drew("other break", beat.hats.name().to_owned());
    score.drew("lead", format!("{:?}", beat.shape).to_lowercase());
    let form: Vec<&str> = beat.sections.iter().map(|s| s.name).collect();
    score.drew("form", form.join(" "));
    let mut kit_id = None;
    for (name, _, part) in performed.parts() {
        match (*name, part) {
            ("kit", Part::Kit(k)) => {
                let mut kit = (**k).clone();
                kit.groups.kick.track = Track {
                    level: 0.5,
                    crossover: 150.0,
                    ..Track::LOW
                };
                for group in [&mut kit.groups.snare, &mut kit.groups.hands] {
                    group.track = Track {
                        level: -1.0,
                        room: Some(-16.0),
                        ..Track::PLAIN
                    };
                }
                kit.groups.hats.track = Track {
                    level: -2.5,
                    pan: 0.1,
                    room: Some(-22.0),
                    ..Track::PLAIN
                };
                kit.groups.toms.track = Track {
                    level: -7.0,
                    pan: -0.2,
                    room: Some(-14.0),
                    ..Track::PLAIN
                };
                kit.groups.cymbals.track = Track {
                    level: -10.0,
                    room: Some(-12.0),
                    ..Track::PLAIN
                };
                kit_id = Some(score.kit("kit", &[Form, Drums, Mix], kit)?);
            }
            ("808", part) => {
                let mut cloned = part.clone();
                if let (
                    Part::Voiced {
                        out: Out::Strip(low),
                        ..
                    },
                    Some(by),
                ) = (&mut cloned, kit_id)
                {
                    // (The kick speaks first: the 808 ducks under it.)
                    low.pump = Some(Pump {
                        by,
                        depth: 0.5,
                        release: 0.06,
                    });
                }
                score.push::<Part>("808", &[Form, Harmony, Drums, Bass, Mix], cloned)?;
            }
            (other, part) => {
                score.push::<Part>(other, &[Form, Harmony, Mix], part.clone())?;
            }
        }
    }
    Ok(score)
}
