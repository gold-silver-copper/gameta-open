//! Breakcore, B1: it fights. Two drummers each play a break at the break's
//! own tempo, on their own kit and tuning, through a room, a compressor, a
//! drive and a cassette: four bars in the manner of the amen (130 to 140,
//! swung, ghosts, a fill) and two of a tight machine (140 to 160, straight).
//! Each take is captured, cut on its own sixteenths (each slice named by
//! what was struck on it), and played at the world's tempo as a record
//! is played faster.
//!
//! What is cut is the four-bar chop sentence: a bar of the take reworked
//! (the call), the same bar reworked further (the answer), the call with a
//! beat borrowed from elsewhere on the take, and an ending: half a phrase
//! ends a beat early, a phrase two beats early. Over it the song's editor
//! makes moves (stutter, roll, reverse, tape stop, gate, cut) with a hand
//! of their own: some leaned on, two all but never made; how many by the
//! section's heat, the density and the mayhem, and in phrases: bars left
//! alone and a bar torn apart, a move answering the one a bar before at
//! its place, changed. Every move is published
//! on a lane, and the band answers it: the gabber kick, on the bar's bass
//! note, stops with a stop or a cut, runs a barrage climbing the mode under
//! a roll and hits the downbeat after; the sub stops with a cut, dives an
//! octave with the tape, strikes the gate's open cells; the pad is cut and
//! struck again. A noise riser rises into every arrival.
//!
//! The form: a tease (one of three, never the same empty one), its last bar
//! setting up the drop; the drop; the switch, where the machine takes over;
//! a breakdown set up the same way by another means; the drop again, the
//! sentence started from elsewhere on the take; one hit to end.

mod act;
pub mod body;
mod contrast;
mod grooves;
pub mod rehearse;
mod world;

pub use world::World;

use crate::draw::{Group, Key, Takes};
use crate::form::{Line, Placed, Section, sections};
use crate::lane::{self, Cue, Gesture};
use crate::lower;
use crate::score::{
    Bpm, Chain, Chart, Cuts, Desk, Edit, Fit, Glide, Mark, Out, Pads, Pitch, Play, Score,
    Section as Marked, Sounding, Strip, Swelled, Take, Tape, Vel, Voice, Voiced,
};
use crate::settings::{
    self, Kind as Field, Length, Settings, Spec, Unit, Value, choice, number, unit,
};
use crate::time::{Q, Refused, Span, refuse};
use act::{Act, Again, Bounds, Each};
use contrast::Harmony;
use fx::desk::Track;
use instruments::node::band::{self, Band};
use instruments::node::kit::{self, Drum, Kit, KitPreset, Stroke};
use dsp::lowend::Cure;
use instruments::node::{Boom, Gabber, Riser, Sweep, Tone, gabber, pad, riser};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BcGroup {
    /// The drummers' performances and how they went to tape, and which
    /// leads.
    Breaks,
    /// What the song is a song of: its tempo band, band, breaks, form
    /// and sound together.
    World,
    /// The key, the mode and the theme the breaks attack.
    Contrast,
    /// The chops cut from the takes, the editor's hand and moves.
    Edits,
    /// The tempo, the opening and the sections, the set-ups, the low end's
    /// shape.
    Form,
}

impl Group for BcGroup {
    const ALL: &'static [BcGroup] = &[
        BcGroup::World,
        BcGroup::Breaks,
        BcGroup::Contrast,
        BcGroup::Form,
        BcGroup::Edits,
    ];
    fn name(self) -> &'static str {
        match self {
            BcGroup::Breaks => "breaks",
            BcGroup::World => "world",
            BcGroup::Contrast => "contrast",
            BcGroup::Edits => "edits",
            BcGroup::Form => "form",
        }
    }
}

crate::draw::decisions! {
    pub enum D (BcGroup) {
        World => { World => "world" },
        Breaks => {
            TakeTempo => "take tempo", Swing => "swing", Kit => "kit", Tune => "tune",
            Ghosts => "ghosts", GhostKept => "ghost kept", GhostAdded => "ghost added",
            ExtraKick => "extra kick", ExtraKickAt => "extra kick at", ExtraKickBar => "extra kick bar",
            Fill => "fill", Crash => "crash", Loud => "loud", Room => "room", Press => "press",
            Drive => "drive", Wear => "wear", Lead => "lead", Other => "other", Third => "third",
            Habit => "habit", Body => "body",
        },
        Contrast => {
            Key => "key", Scale => "scale", Fours => "fours", Twos => "twos", Cell => "cell",
            Melody => "melody", Plan => "plan", Home => "home", Swell => "swell", Close => "close",
            LeadVoice => "lead voice", Order => "order", Every => "every", Accents => "accents",
            FigureVoice => "figure voice", ChordVoice => "chord voice", PadVoice => "pad voice",
            Comp => "comp", Counter => "counter", Bell => "bell", BassCell => "bass cell",
            BassAway => "bass away",
        },
        Edits => {
            Origin => "origin", Ops => "ops", Motif => "motif", Op => "op", Swap => "swap",
            Put => "put", PutWhat => "put what", Double => "double", Borrow => "borrow",
            BorrowFrom => "borrow from", Source => "source", OwnFill => "own fill", Shape => "shape",
            Hand => "hand", Struck => "struck", Count => "count", Move => "move", Len => "len",
            Place => "place", Div => "div", Contour => "contour", Rate => "rate", Bend => "bend",
            Mask => "mask", Power => "power", Answer => "answer", Handover => "handover",
            Way => "way", Stab => "stab", Quiet => "quiet", Breath => "breath", Echo => "echo",
        },
        Form => {
            Tempo => "tempo", Opening => "opening", Tease => "tease", KickSound => "kick sound",
            KickMode => "kick mode", KickEnding => "kick ending", KickClose => "kick close",
            Finale => "finale", Form => "form", Ending => "ending", Length => "length",
            More => "more", Odd => "odd", FalseEnds => "false ends", Recast => "recast",
            Bars => "bars",
            Fights => "fights", Builds => "builds", Hooks => "hooks", Treat => "treat",
            BassLine => "bass line",
        },
    }
}

/// Which break leads the song (the other has the switch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    /// As the song's world draws its breaks.
    Drawn,
    Amen,
    Machine,
    Doom,
    Trap,
    HalfTime,
    Noise,
    Gravity,
    Stomp,
}

const LEADS: [Lead; 9] = [
    Lead::Drawn,
    Lead::Amen,
    Lead::Machine,
    Lead::Doom,
    Lead::Trap,
    Lead::HalfTime,
    Lead::Noise,
    Lead::Gravity,
    Lead::Stomp,
];

impl Lead {
    fn family(self) -> Option<Family> {
        match self {
            Lead::Drawn => None,
            Lead::Amen => Some(Family::Amen),
            Lead::Machine => Some(Family::Machine),
            Lead::Doom => Some(Family::Doom),
            Lead::Trap => Some(Family::Trap),
            Lead::HalfTime => Some(Family::HalfTime),
            Lead::Noise => Some(Family::Noise),
            Lead::Gravity => Some(Family::Gravity),
            Lead::Stomp => Some(Family::Stomp),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BcSettings {
    /// How far the editor goes: more moves, longer stutters, faster rolls.
    pub mayhem: Unit,
    /// How many moves a bar.
    pub density: Unit,
    /// Which break leads.
    pub lead: Lead,
    /// Which world the song is of (none: as drawn).
    pub world: Option<World>,
    /// The song with the newest mechanism (true), or before it: the
    /// owner's A/B of one change at a time, as many gestures either way.
    /// (Now: the edit cells; before them, their bars drawn fresh.)
    pub newest: bool,
    /// How long the song is asked to be.
    pub length: Length,
}

impl Default for BcSettings {
    fn default() -> BcSettings {
        BcSettings {
            mayhem: Unit::half(),
            density: Unit::half(),
            lead: Lead::Drawn,
            world: None,
            newest: true,
            length: Length::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BcField {
    Mayhem,
    Density,
    Lead,
    World,
    Relate,
    Length,
}

impl Settings for BcSettings {
    type Field = BcField;
    const FIELDS: &'static [(BcField, Spec)] = &[
        (
            BcField::Mayhem,
            unit(
                "breakcore.mayhem",
                "edits",
                "how far the editor goes: more moves, longer stutters, faster rolls",
            ),
        ),
        (
            BcField::Density,
            unit("breakcore.density", "edits", "how many moves a bar"),
        ),
        (
            BcField::Lead,
            Spec {
                path: "breakcore.lead",
                group: "breaks",
                says: "which break leads the song (the other has the switch)",
                kind: Field::Choice {
                    names: &[
                        "drawn",
                        "amen",
                        "machine",
                        "doom",
                        "trap",
                        "half time",
                        "noise",
                        "gravity",
                        "stomp",
                    ],
                },
            },
        ),
        (
            BcField::World,
            Spec {
                path: "breakcore.world",
                group: "contrast",
                says: "the world the song is of: its tempo, band, breaks, form and sound together",
                kind: Field::Choice {
                    names: &[
                        "drawn",
                        "dark",
                        "witch house",
                        "metal",
                        "melodic",
                        "blackgaze",
                        "war metal",
                        "mashcore",
                        "lolicore",
                        "neurofunk",
                        "raggacore",
                    ],
                },
            },
        ),
        (
            BcField::Relate,
            Spec {
                path: "breakcore.relate",
                group: "edits",
                says: "the song as it is, or before the newest mechanism (now: the edit cells with their bars beside thinned, the nest and falling fragments)",
                kind: Field::Choice {
                    names: &["after", "before"],
                },
            },
        ),
        (BcField::Length, settings::length("breakcore.length")),
    ];
    fn get(&self, f: BcField) -> Value {
        match f {
            BcField::Mayhem => Value::Number(self.mayhem.get()),
            BcField::Density => Value::Number(self.density.get()),
            BcField::Lead => Value::Choice(LEADS.iter().position(|l| *l == self.lead).unwrap_or(0)),
            BcField::World => Value::Choice(self.world.map_or(0, |w| w as usize + 1)),
            BcField::Relate => Value::Choice(usize::from(!self.newest)),
            BcField::Length => Value::Number(self.length.seconds()),
        }
    }
    fn set(&mut self, f: BcField, v: Value) -> Result<(), Refused> {
        match f {
            BcField::Mayhem => self.mayhem = number(v)?,
            BcField::Density => self.density = number(v)?,
            BcField::Lead => self.lead = choice(v, &LEADS)?,
            BcField::World => {
                self.world = match v {
                    Value::Choice(0) => None,
                    Value::Choice(i) => {
                        Some(choice(Value::Choice(i.saturating_sub(1)), &World::ALL)?)
                    }
                    Value::Number(_) => return refuse("expected a world"),
                }
            }
            BcField::Relate => self.newest = choice(v, &[true, false])?,
            BcField::Length => self.length = settings::seconds(v)?,
        }
        Ok(())
    }
}

// ---- The breaks, as the drummers play them --------------------------------

/// A bar of a break as the record has it, by sixteenth: kicks and snares
/// accented, snares struck lightly, ghosts, claps, hats, open hats, the
/// ride, a crash.
struct BreakBar {
    kicks: &'static [i64],
    snares: &'static [i64],
    soft: &'static [i64],
    ghosts: &'static [i64],
    claps: &'static [i64],
    hats: &'static [i64],
    opens: &'static [i64],
    rides: &'static [i64],
    crash: &'static [i64],
}

const NONE: &[i64] = &[];
const EIGHTHS: &[i64] = &[0, 2, 4, 6, 8, 10, 12, 14];
const MACHINE_HATS: &[i64] = &[0, 2, 3, 4, 6, 7, 8, 10, 11, 12, 14, 15];
const MACHINE_OPENS: &[i64] = &[2, 6, 10, 14];

/// The amen: the bar played twice, the bar whose last snare comes early,
/// the bar with the crash.
const AMEN: [BreakBar; 4] = [
    BreakBar {
        kicks: &[0, 2, 10, 11],
        snares: &[4, 12],
        soft: NONE,
        ghosts: &[7, 9, 15],
        claps: NONE,
        hats: NONE,
        opens: NONE,
        rides: EIGHTHS,
        crash: NONE,
    },
    BreakBar {
        kicks: &[0, 2, 10, 11],
        snares: &[4, 12],
        soft: NONE,
        ghosts: &[7, 9, 15],
        claps: NONE,
        hats: NONE,
        opens: NONE,
        rides: EIGHTHS,
        crash: NONE,
    },
    BreakBar {
        kicks: &[0, 2, 10],
        snares: &[4, 14],
        soft: NONE,
        ghosts: &[7, 9],
        claps: NONE,
        hats: NONE,
        opens: NONE,
        rides: EIGHTHS,
        crash: NONE,
    },
    BreakBar {
        kicks: &[2, 10],
        snares: &[4, 14],
        soft: NONE,
        ghosts: &[1, 7, 9],
        claps: NONE,
        hats: NONE,
        opens: NONE,
        rides: &[0, 2, 4, 6, 8, 12, 14],
        crash: &[10],
    },
];

/// The machine: kicks pushed across the bar, a clap with the snare, the
/// hats in threes against the open hat's offbeats; its second bar rolls
/// the snare into the turn.
const MACHINE: [BreakBar; 2] = [
    BreakBar {
        kicks: &[0, 3, 6, 10, 12],
        snares: &[4, 12],
        soft: NONE,
        ghosts: NONE,
        claps: &[4, 12, 15],
        hats: MACHINE_HATS,
        opens: MACHINE_OPENS,
        rides: NONE,
        crash: NONE,
    },
    BreakBar {
        kicks: &[0, 3, 6, 8, 11],
        snares: &[4, 12, 14, 15],
        soft: &[7, 9],
        ghosts: NONE,
        claps: &[4, 12],
        hats: MACHINE_HATS,
        opens: MACHINE_OPENS,
        rides: NONE,
        crash: NONE,
    },
];

/// A break family: the records it is in the manner of, or the groove a
/// drummer writes in its manner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Amen,
    Machine,
    Doom,
    Trap,
    HalfTime,
    Noise,
    Gravity,
    Stomp,
}

/// What a family is recorded through: ranges of the room's decay (s), the
/// cassette's wear, how hard it is pressed, the tone's corner (Hz), and
/// how far its kit is tuned (semitones).
struct Sheet {
    decay: (f64, f64),
    wear: (f64, f64),
    press: (f64, f64),
    tone: (f64, f64),
    tune: (f64, f64),
}

impl Family {
    /// The record's bars, for a family copied off one.
    fn table(self) -> &'static [BreakBar] {
        match self {
            Family::Amen => &AMEN,
            Family::Machine => &MACHINE,
            _ => &[],
        }
    }

    /// The groove, for a family a drummer writes.
    fn written(self) -> Option<grooves::Written> {
        match self {
            Family::Amen | Family::Machine => None,
            Family::Doom => Some(grooves::Written::Doom),
            Family::Trap => Some(grooves::Written::Trap),
            Family::HalfTime => Some(grooves::Written::HalfTime),
            Family::Noise => Some(grooves::Written::Noise),
            Family::Gravity => Some(grooves::Written::Gravity),
            Family::Stomp => Some(grooves::Written::Stomp),
        }
    }

    /// Bars of its take.
    fn length(self) -> usize {
        match self.written() {
            Some(_) => 2,
            None => self.table().len(),
        }
    }

    /// Sixteenths of its take.
    fn steps(self) -> i64 {
        16 * self.length() as i64
    }

    /// The tempo its drummer plays it at, and how far the record may be
    /// played up into the song (semitones): past that it is stretched in
    /// grains (a doom crawl a few semitones up as a record, the rest of the
    /// way to the song's tempo in grains; a gravity blast hardly at all).
    fn tempo(self) -> ((f64, f64), (f64, f64)) {
        match self {
            Family::Amen => ((130.0, 140.0), (4.0, 7.0)),
            Family::Machine => ((140.0, 160.0), (3.0, 7.0)),
            Family::Doom => ((60.0, 80.0), (2.0, 4.0)),
            Family::Trap => ((130.0, 150.0), (3.0, 6.0)),
            Family::HalfTime => ((160.0, 176.0), (-2.0, 3.0)),
            Family::Noise => ((125.0, 145.0), (3.0, 7.0)),
            Family::Gravity => ((170.0, 210.0), (-2.0, 2.0)),
            Family::Stomp => ((130.0, 150.0), (-2.0, 3.0)),
        }
    }

    /// Its swing: percent of a pair of sixteenths the first takes.
    fn swing(self) -> (i64, i64) {
        match self {
            Family::Amen => (52, 57),
            Family::Doom => (50, 56),
            Family::HalfTime => (50, 53),
            Family::Machine | Family::Trap | Family::Noise | Family::Gravity | Family::Stomp => {
                (50, 50)
            }
        }
    }

    fn kits(self) -> &'static [(Kits, u32)] {
        match self {
            Family::Amen | Family::Doom | Family::HalfTime => &[(Kits::Stage, 2), (Kits::Tight, 1)],
            Family::Machine => &[(Kits::Tr909, 2), (Kits::Tr808, 1), (Kits::Tight, 1)],
            Family::Trap => &[(Kits::Tr808, 2), (Kits::Tight, 1)],
            Family::Noise => &[(Kits::Tr909, 2), (Kits::Tight, 1)],
            Family::Gravity => &[(Kits::Tight, 2), (Kits::Stage, 1)],
            Family::Stomp => &[(Kits::Stage, 2), (Kits::Tight, 1)],
        }
    }

    /// How it goes to tape (its sheet in the old app's books).
    fn sheet(self) -> Sheet {
        let sheet = |decay, wear, press, tone, tune| Sheet {
            decay,
            wear,
            press,
            tone,
            tune,
        };
        match self {
            Family::Amen => sheet(
                (0.5, 1.2),
                (0.05, 0.55),
                (0.3, 0.95),
                (9_000.0, 13_000.0),
                (-3.0, 3.99),
            ),
            Family::Machine => sheet(
                (0.4, 1.0),
                (0.05, 0.4),
                (0.5, 0.95),
                (9_000.0, 13_000.0),
                (-3.0, 2.99),
            ),
            Family::Doom => sheet(
                (2.5, 4.0),
                (0.1, 0.5),
                (0.6, 0.95),
                (3_500.0, 6_500.0),
                (-8.0, -2.01),
            ),
            Family::Trap => sheet(
                (0.2, 0.5),
                (0.0, 0.3),
                (0.6, 1.0),
                (5_000.0, 9_000.0),
                (-6.0, 1.99),
            ),
            Family::HalfTime => sheet(
                (1.2, 2.6),
                (0.0, 0.3),
                (0.7, 1.0),
                (3_500.0, 6_500.0),
                (-5.0, -0.01),
            ),
            Family::Noise => sheet(
                (0.4, 1.6),
                (0.5, 0.9),
                (0.9, 1.0),
                (7_000.0, 12_000.0),
                (-4.0, 1.99),
            ),
            Family::Gravity => sheet(
                (0.8, 2.2),
                (0.2, 0.6),
                (0.8, 1.0),
                (7_000.0, 11_000.0),
                (-1.0, 4.99),
            ),
            Family::Stomp => sheet(
                (0.4, 1.2),
                (0.0, 0.35),
                (0.8, 1.0),
                (5_500.0, 8_500.0),
                (-8.0, -2.01),
            ),
        }
    }

    /// Its deck's level (dB): the machine's snare and clap brought
    /// forward, so the switch to it is no fall in the mids.
    fn level(self) -> f32 {
        match self {
            Family::Amen => 2.5,
            Family::Machine => 1.0,
            Family::Doom | Family::HalfTime | Family::Stomp => 0.0,
            // (The noise break 2.5 dB up: leading, it sat 4 to 5 dB under
            // the sub.)
            Family::Noise => 1.5,
            Family::Trap | Family::Gravity => -1.0,
        }
    }

    /// What keeps its draws apart from another's.
    fn salt(self) -> i64 {
        1_000_000 * self.key() as i64 - 1_000_000
    }
}

/// What a slice a drum starts is heard as.
fn mark(d: Drum) -> Mark {
    match d {
        Drum::Kick => Mark::Kick,
        Drum::Snare | Drum::Clap => Mark::Snare,
        Drum::Ghost => Mark::Ghost,
        Drum::HighTom | Drum::MidTom | Drum::FloorTom => Mark::Tom,
        _ => Mark::Hat,
    }
}

/// Whether a drum is a cymbal (what a drum may share a sixteenth with).
fn metal(d: Drum) -> bool {
    matches!(d, Drum::Hat | Drum::OpenHat | Drum::Ride | Drum::Crash)
}

/// A drum's place among those struck on one sixteenth (what orders them).
fn order(d: Drum) -> i64 {
    match d {
        Drum::Kick => 0,
        Drum::Snare => 1,
        Drum::Ghost => 2,
        Drum::Clap => 3,
        Drum::Hat => 4,
        Drum::OpenHat => 5,
        Drum::Ride => 6,
        Drum::Crash => 7,
        Drum::HighTom => 8,
        Drum::MidTom => 9,
        Drum::FloorTom => 10,
        _ => 11,
    }
}

/// A stroke of a break: its sixteenth of the take, what, how hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hit {
    step: i64,
    piece: Drum,
    loud: f64,
    /// Eighths of a sixteenth off its sixteenth (a flam's grace before, a
    /// laid-back snare, a roll's strokes inside it).
    late: i64,
}

/// The drummer's fill at the end of the take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    None,
    Toms,
    Rush,
    Open,
}

impl Key for Fill {
    fn key(self) -> u64 {
        match self {
            Fill::None => 1,
            Fill::Toms => 2,
            Fill::Rush => 3,
            Fill::Open => 4,
        }
    }
}

/// One performance of a break: the record's bars as this drummer plays
/// them, or the groove he writes; maybe a crash on its first beat, each
/// stroke a little louder or softer than written.
fn perform(t: &Takes<BcGroup>, f: Family) -> Result<Vec<Hit>, Refused> {
    let salt = f.salt();
    let mut hits = match f.written() {
        Some(w) => grooves::write(t, w, salt)?,
        None => copied(t, f, salt)?,
    };
    if t.chance(D::Crash, salt, 0.5) {
        hits.push(Hit {
            step: 0,
            piece: Drum::Crash,
            loud: 0.85,
            late: 0,
        });
    }
    for h in &mut hits {
        let k = salt + h.step * 16 + order(h.piece);
        h.loud = (h.loud * t.range(D::Loud, k, 0.9, 1.06)).clamp(0.12, 1.0);
    }
    hits.sort_by_key(|h| (h.step, h.late, order(h.piece)));
    Ok(hits)
}

/// A record's bars as this drummer plays them: his ghosts (kept or left
/// out, a few of his own), maybe a kick pushed, the fill that ends the
/// take.
fn copied(t: &Takes<BcGroup>, f: Family, salt: i64) -> Result<Vec<Hit>, Refused> {
    let mut hits: Vec<Hit> = Vec::new();
    for (b, bar) in (0i64..).zip(f.table().iter()) {
        let mut put = |steps: &[i64], piece: Drum, loud: f64| {
            hits.extend(steps.iter().map(|s| Hit {
                step: b * 16 + s,
                piece,
                loud,
                late: 0,
            }));
        };
        put(bar.kicks, Drum::Kick, 1.0);
        put(bar.snares, Drum::Snare, 1.0);
        put(bar.soft, Drum::Snare, 0.72);
        put(bar.ghosts, Drum::Ghost, 0.3);
        put(bar.claps, Drum::Clap, 0.72);
        put(bar.hats, Drum::Hat, 0.5);
        put(bar.opens, Drum::OpenHat, 0.72);
        // (The ride kept down: pitched up and pressed, it is the loudest
        // thing in the 4 to 8 kHz band.)
        put(bar.rides, Drum::Ride, 0.4);
        put(bar.crash, Drum::Crash, 1.0);
    }
    let bars = f.length() as i64;
    let ghosts = t.unit(D::Ghosts, salt);
    hits.retain(|h| {
        h.piece != Drum::Ghost || t.chance(D::GhostKept, salt + h.step, 0.55 + 0.45 * ghosts)
    });
    for bar in 0..bars {
        for s in [1, 3, 6, 11, 13, 14] {
            let at = bar * 16 + s;
            let free = !hits
                .iter()
                .any(|h| h.step == at && matches!(h.piece, Drum::Snare | Drum::Kick | Drum::Ghost));
            if free && t.chance(D::GhostAdded, salt + at, 0.16 * ghosts) {
                hits.push(Hit {
                    step: at,
                    piece: Drum::Ghost,
                    loud: 0.26,
                    late: 0,
                });
            }
        }
    }
    if t.chance(D::ExtraKick, salt, 0.4) {
        let s = *t.pick(D::ExtraKickAt, salt, &[(6i64, 1), (7, 1), (9, 1), (14, 1)])?;
        let among: Vec<(i64, u32)> = (0..bars).map(|b| (b, 1)).collect();
        let at = *t.pick(D::ExtraKickBar, salt, &among)? * 16 + s;
        if !hits.iter().any(|h| h.step == at && !metal(h.piece)) {
            hits.push(Hit {
                step: at,
                piece: Drum::Kick,
                loud: 0.7,
                late: 0,
            });
        }
    }
    let last = f.steps() - 16;
    let fill = *t.pick(
        D::Fill,
        salt,
        &[
            (Fill::None, 1),
            (Fill::Toms, 1),
            (Fill::Rush, 1),
            (Fill::Open, 1),
        ],
    )?;
    let toms = [Drum::HighTom, Drum::MidTom, Drum::FloorTom, Drum::FloorTom];
    for (k, tom) in (0i64..4).zip(toms) {
        let at = last + 12 + k;
        let (piece, loud) = match fill {
            Fill::Toms => (tom, 0.8 + 0.05 * k as f64),
            Fill::Rush => (Drum::Snare, 0.55 + 0.15 * k as f64),
            Fill::None | Fill::Open => continue,
        };
        hits.retain(|h| h.step != at || h.piece == Drum::Kick);
        hits.push(Hit {
            step: at,
            piece,
            loud,
            late: 0,
        });
    }
    if fill == Fill::Open {
        hits.push(Hit {
            step: last + 14,
            piece: Drum::OpenHat,
            loud: 0.8,
            late: 0,
        });
    }
    Ok(hits)
}

/// What each sixteenth of a take is heard as: the strongest stroke on it.
fn labels(hits: &[Hit], steps: i64) -> Vec<Option<Mark>> {
    (0..steps)
        .map(|s| {
            (hits.iter())
                .filter(|h| h.step == s)
                .map(|h| mark(h.piece))
                .max()
        })
        .collect()
}

/// A written break as a drummer's body plays it at the take's own tempo
/// and swing: the strokes heard (each with how late it is in 256ths of a
/// sixteenth), and what the body did, in words. What he cannot play at
/// that tempo is left out, the rest is as loud as his sticks had time to
/// rise and lands where his limbs put it. A machine's kit has no body:
/// its strokes pass through as written.
///
/// A slice of the take starts on its sixteenth's first stroke, wherever
/// in the sixteenth the drummer put it, and a chop strikes a slice from
/// its head. So every stroke lands where it was written, the strokes
/// written on one place together; only the rebound of a ghost the drummer
/// added keeps its distance after it (a drag). What the body gives a
/// chopped tape is what is played and what is left out, how loud each
/// stroke is, and the ghosts and drags it adds; when a stroke lands is the
/// page's. (Left as the body played them, every slice was of its own
/// length and its play shut early or ran on. With only the spread between
/// limbs kept, a soft stroke was at a slice's head and the loud one after
/// it: the chop's strokes rose late, and a short restart cut through the
/// loud one. With the loudest put at the head and the softer after it,
/// the strokes still landed worse than the page's.)
fn embodied(
    t: &Takes<BcGroup>,
    f: Family,
    hits: &[Hit],
    (bpm, swing): (u32, i64),
) -> (Vec<(Hit, i64)>, String) {
    if matches!(f, Family::Machine | Family::Trap | Family::Noise) {
        let heard = hits.iter().map(|h| (*h, 32 * h.late)).collect();
        return (heard, format!("a machine, {} strokes as written", hits.len()));
    }
    let drawn = (t.unit(D::Body, f.salt()) * 9_007_199_254_740_992.0) as u64;
    let drummer = body::Drummer {
        double: matches!(f, Family::Gravity | Family::Stomp),
        gravity: f == Family::Gravity,
        ..body::Drummer::new(drawn)
    };
    // (His own ghosts where the style has them: a doom crawl and a stomp
    // are bare on purpose.)
    let drummer = match f {
        Family::Amen | Family::HalfTime => drummer,
        _ => drummer.plain(),
    };
    let clock = body::Clock {
        bpm: f64::from(bpm),
        swing: swing as f64,
    };
    let written: Vec<body::Stroke> = (hits.iter())
        .map(|h| body::Stroke {
            step: h.step,
            piece: h.piece,
            loud: h.loud,
            late: h.late,
        })
        .collect();
    let p = drummer.perform(&written, clock);
    // (Where a stroke was written, in eighths of a sixteenth; and how far
    // after its ghost an added rebound is, in sixteenths.)
    let wrote = |x: &body::Played| x.from.and_then(|i| hits.get(i)).map_or(0, |h| h.late);
    let after = |x: &body::Played| {
        let ghost = (p.played.iter())
            .find(|y| y.step == x.step && y.from.is_none() && !y.rebound);
        match ghost {
            Some(g) if x.from.is_none() && x.rebound => (x.late - g.late).max(0.0),
            _ => 0.0,
        }
    };
    let heard = (p.played.iter())
        .map(|x| {
            let late = (wrote(x) as f64 / 8.0 + after(x)).clamp(0.0, 0.8);
            let hit = Hit {
                step: x.step,
                piece: x.piece,
                loud: x.loud,
                late: x.parts(8),
            };
            (hit, (256.0 * late).round() as i64)
        })
        .collect();
    let why = |w: body::Why| p.dropped.iter().filter(|d| d.why == w).count();
    let said = format!(
        "{bpm} bpm, {} written, {} played, {} left out ({} no limb left, {} too fast, {} out of \
         reach), {} added, {} rebounds; leads {:?}, pedals {}{}",
        hits.len(),
        p.played.iter().filter(|x| x.from.is_some()).count(),
        p.dropped.len(),
        why(body::Why::Crowded),
        why(body::Why::Fast),
        why(body::Why::Reach),
        p.played.iter().filter(|x| x.from.is_none()).count(),
        p.played.iter().filter(|x| x.rebound).count(),
        drummer.lead,
        if drummer.double { 2 } else { 1 },
        if drummer.gravity { ", the gravity roll" } else { "" },
    );
    (heard, said)
}

/// A break as a take: the kit at the break's tempo (drawn inside its
/// drummer's range and what the song's tempo allows the record to be
/// played up), swung, played by its drummer's body, through the recording
/// chain, with what each stroke is; and the strokes heard, and what the
/// body did.
fn take(
    t: &Takes<BcGroup>,
    (f, world): (Family, World),
    hits: &[Hit],
    song_bpm: u32,
) -> Result<(Take, Fit, Vec<Hit>, String), Refused> {
    let salt = f.salt();
    // The drummer plays at his own tempo; the record is played up to the
    // song's as far as the family's range lets it, the rest of the way in
    // grains (the pitch kept where the range ends).
    let ((slow, fast), (least, most)) = f.tempo();
    let bpm = slow + t.unit(D::TakeTempo, salt) * (fast - slow);
    let bpm = bpm.round().clamp(slow, fast) as u32;
    // (Never stretched in grains past 1.8 times: a 64 bpm crawl fitted to a
    // song at 194 buzzed at its grains' rate. Past that the drummer plays it
    // faster.)
    let reach = f64::from(song_bpm) / (1.8 * 2f64.powf(most / 12.0));
    let bpm = bpm.max(reach.ceil() as u32);
    let up = 12.0 * (f64::from(song_bpm) / f64::from(bpm)).log2();
    let fit = if (least..=most).contains(&up) {
        Fit::Record
    } else {
        Fit::Hybrid {
            semis: up.clamp(least, most) as f32,
        }
    };
    // An odd sixteenth late by the swing (percent of a pair).
    let (s0, s1) = f.swing();
    let swing = s0 + (t.unit(D::Swing, salt) * (s1 - s0 + 1) as f64).floor() as i64;
    let late = Q::sixteenths(2 * (swing.min(s1) - 50)).over(Q::bars(100))?;
    let preset: KitPreset = *t.pick(D::Kit, salt, world.kits(f))?.preset();
    let sheet = f.sheet();
    let (low, high) = sheet.tune;
    let tune = t.range(D::Tune, salt, low, high).floor() as f32;
    let (heard, said) = embodied(t, f, hits, (bpm, swing.min(s1)));
    let mut notes = Vec::new();
    let mut marks = Vec::new();
    for (h, fine) in &heard {
        let at = Q::sixteenths(h.step);
        let at = if h.step % 2 == 1 { at.plus(late)? } else { at };
        let at = at
            .plus(Q::sixteenths(*fine).over(Q::bars(256))?)?
            .max(Q::ZERO);
        notes.push(Placed {
            at,
            len: Q::sixteenths(1),
            v: Sounding {
                hit: Stroke::of(h.piece).tuned(tune),
                vel: Vel::new(h.loud)?,
                glide: None,
            },
        });
        marks.push((at, mark(h.piece)));
    }
    let kit: Box<dyn Voice> = Box::new(Voiced {
        recipe: Kit::new(preset),
        notes,
        pitch: None,
        levels: Vec::new(),
    });
    let press = t.range(D::Press, salt, sheet.press.0, sheet.press.1) as f32;
    let r = world.recording();
    // (A world's own darkness caps the family's tone.)
    let tone = (sheet.tone.0.min(r.tone), sheet.tone.1.min(r.tone));
    let chain = Chain {
        room: t.range(D::Room, salt, r.room.0, r.room.1) as f32,
        decay: t.range(D::Room, salt + 1, sheet.decay.0, sheet.decay.1) as f32,
        size: t.range(D::Room, salt + 2, 0.3, 0.6) as f32,
        threshold: -12.0 - 16.0 * press,
        ratio: 3.0 + 5.0 * press,
        makeup: 4.0 + 8.0 * press,
        drive: t.range(D::Drive, salt, 0.1, 0.4) as f32,
        wear: t.range(D::Wear, salt, sheet.wear.0, sheet.wear.1) as f32,
        tone: t.range(D::Wear, salt + 1, tone.0, tone.1) as f32,
    };
    let take = Take {
        bpm: Bpm::whole(bpm)?,
        players: vec![kit],
        chain,
        length: Q::bars(f.length() as i64),
        tail: Q::ratio::<1, 4>(),
        marks,
    };
    let heard = heard.into_iter().map(|(h, _)| h).collect();
    Ok((take, fit, heard, said))
}

impl Key for Family {
    fn key(self) -> u64 {
        match self {
            Family::Amen => 1,
            Family::Machine => 2,
            Family::Doom => 3,
            Family::Trap => 4,
            Family::HalfTime => 5,
            Family::Noise => 6,
            Family::Gravity => 7,
            Family::Stomp => 8,
        }
    }
}

/// A drummer's kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kits {
    Stage,
    Tight,
    Tr909,
    Tr808,
}

impl Kits {
    fn preset(&self) -> &'static KitPreset {
        match self {
            Kits::Stage => &kit::STAGE,
            Kits::Tight => &kit::TIGHT,
            Kits::Tr909 => &kit::TR909,
            Kits::Tr808 => &kit::TR808,
        }
    }
}

impl Key for Kits {
    fn key(self) -> u64 {
        match self {
            Kits::Stage => 1,
            Kits::Tight => 2,
            Kits::Tr909 => 3,
            Kits::Tr808 => 4,
        }
    }
}

/// A break performed and taped, with what its slices are and how it fits
/// the song.
struct Break {
    family: Family,
    take: Take,
    fit: Fit,
    labels: Vec<Option<Mark>>,
    /// What its drummer's body did to the page, in words.
    body: String,
}

fn performed(t: &Takes<BcGroup>, f: Family, world: World, song_bpm: u32) -> Result<Break, Refused> {
    let hits = perform(t, f)?;
    let (take, fit, heard, body) = take(t, (f, world), &hits, song_bpm)?;
    // (A slice is what was played on it, not what was written and left
    // out.)
    Ok(Break {
        family: f,
        take,
        fit,
        labels: labels(&heard, f.steps()),
        body,
    })
}

// ---- The chop sentence -----------------------------------------------------

/// A bar of a chop: the slice of the take each sixteenth plays.
type Bar = Vec<usize>;

/// The four bars of a chop sentence and the bar that ends a phrase: the
/// call, its answer, the third (the call with a beat from elsewhere), the
/// call ending half a phrase a beat early, the answer ending a phrase two
/// beats early.
#[derive(Clone, Debug, PartialEq)]
struct Chop {
    /// The bar of the take it was cut from.
    origin: usize,
    call: Bar,
    answer: Bar,
    third: Bar,
    half: Bar,
    turn: Bar,
    /// The sentence as it comes round inside a section after its first
    /// statement: call, answer, third and ending, each time changed
    /// ([`Cutter::rounds`]).
    rounds: Vec<[Bar; 4]>,
}

/// How a bar of a take is reworked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    /// Two beats change places.
    Swap,
    /// A kick, a ghost or a snare of the take put where none was.
    Put,
    /// The last snare pushed an eighth late.
    Push,
    /// A drum struck again on the sixteenth after it.
    Double,
    /// A beat taken from another bar of the take.
    Borrow,
}

impl Key for Op {
    fn key(self) -> u64 {
        match self {
            Op::Swap => 1,
            Op::Put => 2,
            Op::Push => 3,
            Op::Double => 4,
            Op::Borrow => 5,
        }
    }
}

impl Key for Mark {
    fn key(self) -> u64 {
        match self {
            Mark::Hat => 1,
            Mark::Ghost => 2,
            Mark::Tom => 3,
            Mark::Snare => 4,
            Mark::Kick => 5,
            Mark::Tone => 6,
        }
    }
}

/// What a chop is cut from: the take's labels and bars, the bar it starts
/// on.
struct Cutter<'a> {
    t: &'a Takes<BcGroup>,
    labels: &'a [Option<Mark>],
    bars: usize,
    origin: usize,
    /// Salts this chop's draws.
    salt: i64,
}

impl Cutter<'_> {
    fn label(&self, slice: usize) -> Option<Mark> {
        self.labels.get(slice).copied().flatten()
    }

    /// Whether a slice is heard as a drum: a kick, a snare, a tom.
    fn strong(&self, slice: usize) -> bool {
        matches!(
            self.label(slice),
            Some(Mark::Kick | Mark::Snare | Mark::Tom)
        )
    }

    /// Bar `bar` of the take as it was played.
    fn tape(&self, bar: usize) -> Bar {
        let all = (16 * self.bars).max(1);
        (0..16).map(|k| (bar * 16 + k) % all).collect()
    }

    /// A slice of the take heard as `mark` (any drum where none is).
    fn source(&self, mark: Mark, at: i64) -> Result<usize, Refused> {
        let all = 16 * self.bars;
        let of: Vec<(usize, u32)> = (0..all)
            .filter(|s| self.label(*s) == Some(mark))
            .map(|s| (s, 1))
            .collect();
        if of.is_empty() {
            return Ok((0..all).find(|s| self.strong(*s)).unwrap_or(0));
        }
        Ok(*self.t.pick(D::Source, self.salt + at, &of)?)
    }

    /// `ops` things done to a bar, each one of `kinds` (`at` salting them).
    fn rework(
        &self,
        bar: &mut Bar,
        kinds: &[(Op, u32)],
        ops: usize,
        at: i64,
    ) -> Result<(), Refused> {
        for j in 0..ops as i64 {
            let k = self.salt + at + 10 * j;
            let old = bar.clone();
            let cell = |i: usize| old.get(i).copied().unwrap_or(0);
            match *self.t.pick(D::Op, k, kinds)? {
                Op::Swap => {
                    let pairs = [(2usize, 3usize), (0, 2), (1, 3), (0, 3)];
                    let keyed: Vec<(usize, u32)> = (0..pairs.len()).map(|i| (i, 1)).collect();
                    let i = *self.t.pick(D::Swap, k, &keyed)?;
                    let (x, y) = pairs.get(i).copied().unwrap_or((2, 3));
                    for c in 0..4 {
                        bar.swap(x * 4 + c, y * 4 + c);
                    }
                }
                Op::Put => {
                    let weak: Vec<(usize, u32)> = (1..16)
                        .filter(|i| !self.strong(cell(*i)))
                        .map(|i| (i, 1))
                        .collect();
                    if weak.is_empty() {
                        continue;
                    }
                    let what = *self.t.pick(
                        D::PutWhat,
                        k,
                        &[(Mark::Kick, 2), (Mark::Ghost, 1), (Mark::Snare, 1)],
                    )?;
                    let slice = self.source(what, k)?;
                    let spot = *self.t.pick(D::Put, k, &weak)?;
                    if let Some(slot) = bar.get_mut(spot) {
                        *slot = slice;
                    }
                }
                Op::Push => {
                    let snare = (4..14)
                        .rev()
                        .find(|i| self.label(cell(*i)) == Some(Mark::Snare));
                    if let Some(p) = snare {
                        bar.swap(p, p + 2);
                    }
                }
                Op::Double => {
                    let drums: Vec<(usize, u32)> = (0..15)
                        .filter(|i| self.strong(cell(*i)))
                        .map(|i| (i, 1))
                        .collect();
                    if drums.is_empty() {
                        continue;
                    }
                    let i = *self.t.pick(D::Double, k, &drums)?;
                    if let Some(slot) = bar.get_mut(i + 1) {
                        *slot = cell(i);
                    }
                }
                Op::Borrow => {
                    let beat = *self.t.pick(D::Borrow, k, &[(1usize, 1), (2, 1), (3, 1)])?;
                    let others: Vec<(usize, u32)> = (1..self.bars.max(2)).map(|b| (b, 1)).collect();
                    let by = *self.t.pick(D::BorrowFrom, k, &others)?;
                    let from = self.tape((self.origin + by) % self.bars.max(1));
                    for c in beat * 4..beat * 4 + 4 {
                        if let (Some(slot), Some(s)) = (bar.get_mut(c), from.get(c)) {
                            *slot = *s;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The last `beats` beats of a bar made an ending: now and then the
    /// drummer's own (the take's last beats), else drums of the take in
    /// one of a few shapes.
    fn ending(&self, bar: &mut Bar, beats: usize, at: i64) -> Result<(), Refused> {
        use Mark::{Ghost as G, Hat as H, Kick as K, Snare as S, Tom as T};
        let from = 16 - 4 * beats;
        let k = self.salt + at;
        if self.t.chance(D::OwnFill, k, 0.3) {
            let own = self.tape(self.bars.saturating_sub(1));
            for c in from..16 {
                if let (Some(slot), Some(s)) = (bar.get_mut(c), own.get(c)) {
                    *slot = *s;
                }
            }
            return Ok(());
        }
        let shapes: &[&[Mark]] = if beats == 1 {
            &[
                &[S, G, S, S],
                &[S, H, S, S],
                &[G, S, G, S],
                &[K, K, S, H],
                &[S, T, T, T],
            ]
        } else {
            &[
                &[S, G, S, G, K, G, S, S],
                &[K, H, S, H, S, H, S, S],
                &[S, H, H, S, H, H, S, H],
                &[K, G, S, G, K, G, S, S],
                &[K, K, S, G, T, T, T, T],
            ]
        };
        let keyed: Vec<(usize, u32)> = (0..shapes.len()).map(|i| (i, 1)).collect();
        let shape = shapes
            .get(*self.t.pick(D::Shape, k, &keyed)?)
            .copied()
            .unwrap_or(&[]);
        let mut kept = Vec::new();
        for (i, m) in (0i64..).zip([K, S, G, H, T]) {
            kept.push((m, self.source(m, k + 100 + i)?));
        }
        for (c, m) in (from..16).zip(shape.iter()) {
            let slice = kept.iter().find(|x| x.0 == *m).map_or(0, |x| x.1);
            if let Some(slot) = bar.get_mut(c) {
                *slot = slice;
            }
        }
        Ok(())
    }

    /// Anticipate or delay a figure by a sixteenth or an eighth, keeping
    /// the downbeat and the run into the next bar. Turn the figure as a
    /// whole, so it keeps the order of the drummer's strokes.
    fn played(&self, bar: &mut Bar, at: i64) -> Result<(), Refused> {
        let ways = [(1usize, 2), (2, 1), (10, 1), (11, 2)];
        let shift = *self.t.pick(D::Ops, self.salt + at, &ways)?;
        if let Some(figure) = bar.get_mut(2..14) {
            let by = shift % figure.len();
            figure.rotate_left(by);
        }
        Ok(())
    }

    /// The sentence of `call` and `answer` as it comes round inside a
    /// section, its second to its eighth time: the call with a drum put or
    /// doubled somewhere else each time; the answer answering with one
    /// thing more, another each time; the third the call with a beat
    /// borrowed from another place and a swap or a doubling; each of the
    /// three played another way ([`Cutter::played`]); the
    /// ending drawn again, half a phrase's and a phrase's in turn. So a
    /// bar the editor leaves alone is not the bar it was four or eight
    /// bars ago.
    fn rounds(&self, call: &Bar, answer: &Bar, turn: &Bar) -> Result<Vec<[Bar; 4]>, Refused> {
        let further = [
            (Op::Swap, 1),
            (Op::Push, 1),
            (Op::Double, 1),
            (Op::Borrow, 1),
        ];
        let mut out = Vec::new();
        for s in 0..7i64 {
            // (Under 10,000: a chop's salts are that far apart.)
            let at = 6_000 + 400 * s;
            let mut c = call.clone();
            self.rework(&mut c, &[(Op::Put, 2), (Op::Double, 1)], 1, at)?;
            let mut a = answer.clone();
            self.rework(&mut a, &further, 1, at + 50)?;
            let mut third = c.clone();
            self.rework(&mut third, &[(Op::Borrow, 1)], 1, at + 100)?;
            self.rework(&mut third, &[(Op::Swap, 1), (Op::Double, 1)], 1, at + 150)?;
            // (The third from the call as written; then each its own way.)
            self.played(&mut c, at + 20)?;
            self.played(&mut a, at + 70)?;
            self.played(&mut third, at + 170)?;
            self.differ(&mut a, &c, at + 90)?;
            self.differ(&mut third, &c, at + 190)?;
            // The first full cadence gives the answer as written.
            if s == 0 {
                out.push([c, a, third, turn.clone()]);
                continue;
            }
            let half = s.rem_euclid(2) == 1;
            let mut end = if half { c.clone() } else { a.clone() };
            self.ending(&mut end, if half { 1 } else { 2 }, at + 200)?;
            self.differ(&mut end, &c, at + 390)?;
            out.push([c, a, third, end]);
        }
        Ok(out)
    }

    /// A bar that came out as the call itself given another drum to end on.
    fn differ(&self, bar: &mut Bar, call: &Bar, at: i64) -> Result<(), Refused> {
        if bar != call {
            return Ok(());
        }
        let mut other = None;
        for (i, m) in (0i64..).zip([Mark::Snare, Mark::Kick, Mark::Ghost, Mark::Hat]) {
            let s = self.source(m, self.salt + at + i)?;
            if bar.last() != Some(&s) {
                other = Some(s);
                break;
            }
        }
        if let (Some(last), Some(s)) = (bar.last_mut(), other) {
            *last = s;
        }
        Ok(())
    }
}

/// A chop of a break from one of its bars (never `not`): the call with
/// two or three things done to it, the answer with two more, the third
/// with one, the endings.
fn chop(t: &Takes<BcGroup>, b: &Break, salt: i64, not: Option<usize>) -> Result<Chop, Refused> {
    let n = b.family.length();
    let bars: Vec<(usize, u32)> = (0..n)
        .filter(|x| Some(*x) != not || n == 1)
        .map(|x| (x, 1))
        .collect();
    let origin = *t.pick(D::Origin, salt, &bars)?;
    let c = Cutter {
        t,
        labels: &b.labels,
        bars: n,
        origin,
        salt: salt * 10_000,
    };
    let mut call = c.tape(origin);
    let ops = *t.pick(D::Ops, salt, &[(2usize, 1), (3, 1)])?;
    let all = [
        (Op::Swap, 1),
        (Op::Put, 2),
        (Op::Push, 1),
        (Op::Double, 1),
        (Op::Borrow, 1),
    ];
    c.rework(&mut call, &all, ops, 0)?;
    let (mut answer, mut third, mut half) = (call.clone(), call.clone(), call.clone());
    let further = [
        (Op::Swap, 1),
        (Op::Push, 1),
        (Op::Double, 1),
        (Op::Borrow, 1),
    ];
    c.rework(&mut answer, &further, 2, 1_000)?;
    c.rework(&mut third, &[(Op::Borrow, 1), (Op::Double, 1)], 1, 2_000)?;
    c.differ(&mut answer, &call, 3_000)?;
    c.differ(&mut third, &call, 3_100)?;
    c.ending(&mut half, 1, 4_000)?;
    c.differ(&mut half, &call, 3_200)?;
    let mut turn = answer.clone();
    c.ending(&mut turn, 2, 5_000)?;
    c.differ(&mut turn, &call, 3_300)?;
    let rounds = c.rounds(&call, &answer, &turn)?;
    Ok(Chop {
        origin,
        call,
        answer,
        third,
        half,
        turn,
        rounds,
    })
}

/// A chop come back for the `nth` time (`breakcore-a/src/edits.rs`
/// `again`): the same chop with one thing more done to its call, its
/// answer and its third (two from its second return), what is done
/// turning from return to return, its call never the same as before.
fn again(t: &Takes<BcGroup>, b: &Break, chop: &Chop, nth: u32) -> Result<Chop, Refused> {
    use Op::*;
    let ways = [
        [Swap, Swap, Push],
        [Put, Double, Double],
        [Push, Borrow, Swap],
        [Borrow, Put, Double],
    ];
    let way = ways
        .get(nth as usize % ways.len())
        .copied()
        .unwrap_or([Swap, Put, Push]);
    let mut kinds: Vec<(Op, u32)> = Vec::new();
    for op in way {
        match kinds.iter_mut().find(|k| k.0 == op) {
            Some(k) => k.1 += 1,
            None => kinds.push((op, 1)),
        }
    }
    let c = Cutter {
        t,
        labels: &b.labels,
        bars: b.family.length(),
        origin: chop.origin,
        salt: 7_000_000 + 100_000 * i64::from(nth),
    };
    let ops = 1 + usize::from(nth > 1);
    let mut back = chop.clone();
    c.rework(&mut back.call, &kinds, ops, 0)?;
    c.rework(&mut back.answer, &kinds, ops, 1_000)?;
    c.rework(&mut back.third, &kinds, ops, 2_000)?;
    c.differ(&mut back.call, &chop.call, 3_000)?;
    back.rounds = c.rounds(&back.call, &back.answer, &back.turn)?;
    Ok(back)
}

impl Chop {
    /// Bar `i` of the chop's sentences: call, answer, third, and the
    /// ending, half a phrase's in the first sentence of each two and a
    /// phrase's in the second; after the statement, each as it
    /// comes round changed ([`Cutter::rounds`]), eight sentences before
    /// the first comes back.
    fn bar(&self, i: i64) -> &Bar {
        let sentence = (i.rem_euclid(32) / 4) as usize;
        let round = (sentence.checked_sub(1))
            .and_then(|s| self.rounds.get(s))
            .and_then(|r| r.get(i.rem_euclid(4) as usize));
        if let Some(bar) = round {
            return bar;
        }
        match i.rem_euclid(8) {
            0 | 4 => &self.call,
            1 | 5 => &self.answer,
            2 | 6 => &self.third,
            3 => &self.half,
            _ => &self.turn,
        }
    }
}

// ---- The moves ---------------------------------------------------------------

/// The kinds of move the editor makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Stutter,
    Roll,
    Threes,
    Loop,
    Reverse,
    Staircase,
    Repitch,
    Smear,
    Stop,
    Gate,
    Crush,
    Cut,
    Swap,
    Barrage,
}

impl Key for Kind {
    fn key(self) -> u64 {
        match self {
            Kind::Stutter => 1,
            Kind::Roll => 2,
            Kind::Threes => 3,
            Kind::Loop => 4,
            Kind::Reverse => 5,
            Kind::Staircase => 6,
            Kind::Repitch => 7,
            Kind::Smear => 8,
            Kind::Stop => 9,
            Kind::Gate => 10,
            Kind::Crush => 11,
            Kind::Cut => 12,
            Kind::Swap => 13,
            Kind::Barrage => 14,
        }
    }
}

const KINDS: [Kind; 14] = [
    Kind::Stutter,
    Kind::Roll,
    Kind::Threes,
    Kind::Loop,
    Kind::Reverse,
    Kind::Staircase,
    Kind::Repitch,
    Kind::Smear,
    Kind::Stop,
    Kind::Gate,
    Kind::Crush,
    Kind::Cut,
    Kind::Swap,
    Kind::Barrage,
];

/// A move as made: what it does to the plays it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    /// Struck again evenly, each stroke `fall` semitones under the last.
    Stutter {
        strokes: u16,
        fall: f32,
    },
    /// Struck faster and faster (each stroke `ratio` of the last), falling.
    Roll {
        strokes: u16,
        ratio: f32,
        fall: f32,
    },
    /// A piece of three sixteenths struck every three.
    Threes,
    /// The span's first `len` sixteenths round and round, each time round
    /// `step` semitones on.
    Loop {
        len: u32,
        step: f32,
    },
    Reverse,
    /// A piece of two sixteenths on every eighth, a sixteenth further on
    /// the tape each time, `by` semitones on.
    Staircase {
        by: f32,
    },
    /// Played `by` semitones off.
    Repitch {
        by: f32,
    },
    /// Stretched in grains.
    Smear,
    Stop {
        power: f32,
    },
    Gate {
        cells: u8,
        mask: u32,
    },
    /// Bit-crushed to `bits`, held `hold` samples.
    Crush {
        bits: f32,
        hold: f32,
    },
    Cut,
    /// The other break's chop over the span.
    Swap,
    /// The tape out; the kick in sixteenths, doubling over the last beat,
    /// a step of the mode each stroke (up or down).
    Barrage {
        step: i32,
    },
}

/// A move on sixteenths `from..from + len` of a bar.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mv {
    from: u32,
    len: u32,
    what: What,
}

impl Mv {
    fn kind(&self) -> Kind {
        match self.what {
            What::Stutter { .. } => Kind::Stutter,
            What::Roll { .. } => Kind::Roll,
            What::Threes => Kind::Threes,
            What::Loop { .. } => Kind::Loop,
            What::Reverse => Kind::Reverse,
            What::Staircase { .. } => Kind::Staircase,
            What::Repitch { .. } => Kind::Repitch,
            What::Smear => Kind::Smear,
            What::Stop { .. } => Kind::Stop,
            What::Gate { .. } => Kind::Gate,
            What::Crush { .. } => Kind::Crush,
            What::Cut => Kind::Cut,
            What::Swap => Kind::Swap,
            What::Barrage { .. } => Kind::Barrage,
        }
    }

    fn to(&self) -> u32 {
        self.from + self.len
    }

    /// The move as an act: what the editor drew said as an operation on
    /// its span. The threes, the loop and the staircase are its first step
    /// repeated a lap long, each lap read so many steps on and pitched so
    /// far; the stutter and the roll a strike; the rest one operation each
    /// (a cut, a swap and a barrage mask this tape: what plays there is the
    /// other deck's or the kick's).
    fn act(&self) -> Act {
        use act::Op;
        let (op, each) = match self.what {
            What::Stutter { strokes, fall } => (
                Op::Strike {
                    n: strokes,
                    ratio: None,
                    fall,
                },
                None,
            ),
            What::Roll {
                strokes,
                ratio,
                fall,
            } => (
                Op::Strike {
                    n: strokes,
                    ratio: Some(ratio),
                    fall,
                },
                None,
            ),
            What::Threes => (Op::Repeat, Some(Each::laps(3, 0, 0.0))),
            What::Loop { len, step } => (Op::Repeat, Some(Each::laps(len, 0, step))),
            What::Staircase { by } => (Op::Repeat, Some(Each::laps(2, 1, by))),
            What::Reverse => (Op::Reverse, None),
            What::Repitch { by } => (Op::Pitch(by), None),
            What::Smear => (Op::Smear, None),
            What::Stop { power } => (Op::Stop { power }, None),
            What::Gate { cells, mask } => (Op::Gate { cells, mask }, None),
            What::Crush { bits, hold } => (Op::Crush { bits, hold }, None),
            What::Cut | What::Swap | What::Barrage { .. } => (Op::Rest, None),
        };
        Act {
            from: self.from,
            len: self.len,
            op,
            each,
            inside: None,
        }
    }

    fn apply(&self, ground: &mut Bar, slices: usize) -> Vec<Play> {
        self.applied(ground, slices, None)
    }

    /// What it does to its bar, the `r`th time its section comes round
    /// again (`again`: none, its first time): its loop's laps shorter, its
    /// staircase's steps higher, inside the ear's bounds.
    fn applied(&self, ground: &mut Bar, slices: usize, again: Option<(u32, Bounds)>) -> Vec<Play> {
        let a = match again {
            Some((r, b)) => self.act().again(r, AGAIN, b),
            None => self.act(),
        };
        a.on_bar(ground, slices)
    }

    /// The move as an answer to itself a bar later: the same kind at the
    /// same place, changed one way (`other`: the other way, where it has
    /// two). A stutter struck twice as often, or its pitch turned (a level
    /// one rising); a roll's fall turned; a loop a step further on or
    /// back; a staircase the other way; a repitch turned over, or an
    /// octave made a fifth; a gate's rhythm a cell later; a crush a bit
    /// deeper; threes longer or shorter; a reverse and a smear a sixteenth
    /// longer (a reverse from a sixteenth earlier: it ends where it did).
    /// None for what is not answered (a stop, a cut, a barrage, a swap),
    /// or where the change changes nothing or does not fit the bar.
    fn answered(&self, other: bool) -> Option<Mv> {
        let (mut from, mut len) = (self.from, self.len);
        let what = match self.what {
            What::Stutter { strokes, fall } if other && strokes <= 16 => What::Stutter {
                strokes: 2 * strokes,
                fall: 0.5 * fall,
            },
            What::Stutter { strokes, fall } => What::Stutter {
                strokes,
                fall: if fall == 0.0 {
                    -(12.0 / f32::from(strokes.max(2) - 1)).min(1.0)
                } else {
                    -fall
                },
            },
            What::Roll {
                strokes,
                ratio,
                fall,
            } => What::Roll {
                strokes,
                ratio,
                fall: if fall == 0.0 {
                    12.0 / f32::from(strokes.max(1))
                } else {
                    -fall
                },
            },
            What::Loop { len, step } => What::Loop {
                len,
                step: step + if other { -1.0 } else { 1.0 },
            },
            What::Staircase { by } => What::Staircase { by: -by },
            What::Repitch { by } if other && by.abs() == 12.0 => What::Repitch {
                by: 7.0 * by.signum(),
            },
            What::Repitch { by } => What::Repitch { by: -by },
            What::Gate { cells, mask } => {
                let all = u32::MAX >> (32 - u32::from(cells.clamp(1, 32)));
                let turned = ((mask << 1) | (mask >> u32::from(cells.max(1) - 1))) & all;
                What::Gate {
                    cells,
                    mask: turned,
                }
            }
            What::Crush { bits, hold } => What::Crush {
                bits: (bits - 1.0).max(3.0),
                hold,
            },
            What::Threes => {
                len = match (len, other) {
                    (6, _) | (8, true) => 12,
                    (8, false) | (16, _) => 6,
                    _ => 8,
                };
                What::Threes
            }
            What::Reverse => {
                from = from.checked_sub(1)?;
                len += 1;
                What::Reverse
            }
            What::Smear => {
                len += 1;
                What::Smear
            }
            What::Stop { .. } | What::Cut | What::Swap | What::Barrage { .. } => return None,
        };
        let m = Mv { from, len, what };
        (m != *self && m.to() <= 16).then_some(m)
    }

    /// What the band hears of it.
    fn gesture(&self) -> Gesture {
        match self.what {
            What::Stutter { strokes, .. } => Gesture::Stutter { strokes },
            What::Roll { strokes, .. } => Gesture::Roll { strokes },
            What::Threes => Gesture::Threes,
            What::Loop { .. } => Gesture::Loop,
            What::Reverse => Gesture::Reverse,
            What::Staircase { .. } => Gesture::Staircase,
            What::Repitch { by } => Gesture::Repitch { by },
            What::Smear => Gesture::Smear,
            What::Stop { .. } => Gesture::Stop,
            What::Gate { cells, mask } => Gesture::Gate { cells, mask },
            What::Crush { .. } => Gesture::Crush,
            What::Cut => Gesture::Cut,
            What::Swap => Gesture::Swap,
            What::Barrage { .. } => Gesture::Barrage,
        }
    }
}

/// Weights in hundredths (what a pick draws by).
fn w(x: f64) -> u32 {
    (x * 100.0).round().max(0.0) as u32
}

/// The song's hand: how much its editor likes each kind of move, as its
/// world leans, every kind leaned on or away from, and three all but never
/// made.
fn hand(t: &Takes<BcGroup>, world: World) -> Result<Vec<(Kind, u32)>, Refused> {
    let base = [
        3.0, 3.0, 1.5, 1.2, 1.2, 0.8, 1.0, 0.7, 0.9, 0.8, 0.8, 0.9, 0.9, 1.0,
    ];
    let even: Vec<(Kind, u32)> = KINDS.iter().map(|k| (*k, 1)).collect();
    let struck = [
        *t.pick(D::Struck, 0, &even)?,
        *t.pick(D::Struck, 1, &even)?,
        *t.pick(D::Struck, 2, &even)?,
    ];
    Ok((0i64..)
        .zip(KINDS.iter().zip(base))
        .map(|(i, (k, b))| {
            let lean = world.lean().iter().find(|x| x.0 == *k).map_or(1.0, |x| x.1);
            let mut x = b * lean * t.range(D::Hand, i, 0.35, 1.9);
            if struck.contains(k) {
                x *= 0.08;
            }
            (*k, w(x).max(1))
        })
        .collect())
}

/// Where in its sentence a bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// A sentence's first bar: it keeps its first half.
    First,
    /// The bar that ends half a phrase: a fill to the bar line first.
    Ending,
    /// The bar that ends a phrase: a fill to the bar line first.
    Close,
    Inside,
}

fn place(i: i64) -> Place {
    match i.rem_euclid(8) {
        0 | 4 => Place::First,
        3 => Place::Ending,
        7 => Place::Close,
        _ => Place::Inside,
    }
}

// ---- The cells ---------------------------------------------------------------

/// What is done to a cell when it is developed (the old app's developments
/// as operations on a group of moves).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CellOp {
    /// Moved two sixteenths later (earlier where it would run off the bar).
    Displace,
    /// Its pitched moves two semitones on (a loop's step, a staircase's,
    /// a repitch).
    Sequence,
    /// Its moves mirrored in the bar: what ended it begins it.
    Retrograde,
    /// Cut to its first move.
    Fragment,
}

impl Key for CellOp {
    fn key(self) -> u64 {
        match self {
            CellOp::Displace => 1,
            CellOp::Sequence => 2,
            CellOp::Retrograde => 3,
            CellOp::Fragment => 4,
        }
    }
}

impl CellOp {
    fn on(self, moves: &[Mv]) -> Vec<Mv> {
        match self {
            CellOp::Displace => {
                // (Later where all of it fits, else earlier where all of it
                // can go; else where it was: a move left behind overlapped
                // the next.)
                let by: i64 = match (
                    moves.iter().all(|m| m.to() + 2 <= 16),
                    moves.iter().all(|m| m.from >= 2),
                ) {
                    (true, _) => 2,
                    (false, true) => -2,
                    (false, false) => 0,
                };
                (moves.iter())
                    .map(|m| Mv {
                        from: (i64::from(m.from) + by).clamp(0, 15) as u32,
                        ..*m
                    })
                    .collect()
            }
            CellOp::Sequence => (moves.iter())
                .map(|m| Mv {
                    what: match m.what {
                        What::Loop { len, step } => What::Loop {
                            len,
                            step: step + 2.0,
                        },
                        What::Staircase { by } => What::Staircase {
                            by: by.signum() * (by.abs() + 1.0).min(3.0),
                        },
                        What::Repitch { by } => What::Repitch { by: by + 2.0 },
                        w => w,
                    },
                    ..*m
                })
                .collect(),
            CellOp::Retrograde => (moves.iter())
                .map(|m| Mv {
                    from: 16u32.saturating_sub(m.to()),
                    ..*m
                })
                .collect(),
            CellOp::Fragment => {
                let mut first: Vec<Mv> = moves.to_vec();
                first.sort_by_key(|m| m.from);
                first.truncate(1);
                first
            }
        }
    }
}

impl CellOp {
    /// The same operation on the bass riff's two bars (32 steps): moved two
    /// steps on, a scale step up, mirrored, or its first bar twice.
    fn on_riff(self, riff: &[RiffNote]) -> Vec<RiffNote> {
        let mut out: Vec<RiffNote> = match self {
            CellOp::Displace => (riff.iter())
                .map(|n| {
                    let at = (n.0 + 2) % 32;
                    (at, n.1.min(32 - at), n.2, n.3, n.4)
                })
                .collect(),
            CellOp::Sequence => riff.iter().map(|n| (n.0, n.1, n.2 + 1, n.3, n.4)).collect(),
            CellOp::Retrograde => (riff.iter())
                .map(|n| (32u32.saturating_sub(n.0 + n.1), n.1, n.2, n.3, n.4))
                .collect(),
            CellOp::Fragment => (riff.iter())
                .filter(|n| n.0 < 16)
                .flat_map(|n| {
                    [
                        (n.0, n.1.min(16 - n.0), n.2, n.3, n.4),
                        (n.0 + 16, n.1.min(16 - n.0), n.2, n.3, n.4),
                    ]
                })
                .collect(),
        };
        out.sort_by_key(|n| n.0);
        out.dedup_by_key(|n| n.0);
        out
    }
}

/// How a statement of the theme is turned by the cells' operations: its
/// first two bars round (fragment), its bars in reverse order
/// (retrograde), its answer first for so many bars (displace); none of them:
/// as it was written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turn {
    fragment: bool,
    retrograde: bool,
    ahead: i64,
}

impl Turn {
    /// The theme's bar that a section's bar `i` plays.
    fn bar(self, i: i64) -> i64 {
        let mut b = if self.fragment { i.rem_euclid(2) } else { i };
        if self.retrograde {
            b = 7 - b.rem_euclid(8);
        }
        if i < self.ahead {
            b += 4;
        }
        b.rem_euclid(8)
    }

    fn turned(self) -> bool {
        self != Turn::default()
    }
}

/// Where a crush starts, its bits and its hold.
type Crushed = (Q, f32, f32);

// ---- The nests --------------------------------------------------------------

/// A nest: an act inside each lap of another, one gesture, drawn once for
/// a song (or not), and drawable only where the ear's bounds at the song's
/// tempo hold it (the panel's: inner laps 100 ms or more, an octave at most,
/// three to six laps, one direction, landing on the next bar's beat 1).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Nest {
    /// A staircase of staircases: from the bar's second beat, three laps
    /// of a beat, each `outer` semitones on, inside each two laps of two
    /// sixteenths reading on, `inner` semitones on; it ends on a fifth or
    /// an octave of where it began.
    Staircases { outer: f32, inner: f32 },
    /// A stutter of stutters: four laps of a beat, the first struck `n`
    /// times, each lap `slower` times fewer: it slows to a single hit.
    Stutters { n: u16, slower: f32 },
    /// A crush of crushes: the bar's first beat four times, crushed to
    /// `bits` and each lap `deeper` bits deeper.
    Crushes { bits: f32, deeper: f32 },
}

/// Every nest a song may draw (about one in twenty songs each, under the
/// panel's cap of one in ten for any combination).
const NESTS: [Nest; 11] = [
    Nest::Staircases {
        outer: 5.0,
        inner: 2.0,
    },
    Nest::Staircases {
        outer: -5.0,
        inner: -2.0,
    },
    Nest::Staircases {
        outer: 3.0,
        inner: 1.0,
    },
    Nest::Staircases {
        outer: -3.0,
        inner: -1.0,
    },
    Nest::Stutters { n: 4, slower: 1.5 },
    Nest::Stutters { n: 4, slower: 2.0 },
    Nest::Stutters { n: 3, slower: 1.5 },
    Nest::Stutters { n: 3, slower: 2.0 },
    Nest::Crushes {
        bits: 12.0,
        deeper: 2.0,
    },
    Nest::Crushes {
        bits: 12.0,
        deeper: 3.0,
    },
    Nest::Crushes {
        bits: 10.0,
        deeper: 2.0,
    },
];

impl Nest {
    /// The nest as an act on a bar at `bpm`, where the bounds hold it.
    fn act(self, bpm: f64) -> Option<Act> {
        let b = Bounds::at(bpm);
        let beat_ms = 60_000.0 / bpm.max(1.0);
        match self {
            Nest::Staircases { outer, inner } => {
                let ends = 2.0 * outer + inner;
                let fits = b.least_lap <= 2
                    && outer.abs() > inner.abs()
                    && ends.abs() <= b.ladder
                    && matches!(ends.abs() as i32, 7 | 12)
                    && outer * inner > 0.0;
                fits.then_some(Act {
                    from: 4,
                    len: 12,
                    op: act::Op::Repeat,
                    each: Some(Each::laps(4, 0, outer)),
                    inside: Some(Each::laps(2, 1, inner)),
                })
            }
            Nest::Stutters { n, slower } => {
                // (Each lap a beat: its strokes' gaps 100 ms or more, but
                // the first lap's, which may sit between 40 and 100 ms for
                // that one beat; none under 40, which would be a pitch it
                // cannot tune.)
                let gaps: Vec<f64> = (0..4)
                    .map(|j| {
                        let strokes = (f32::from(n) / slower.powi(j)).round().max(1.0);
                        beat_ms / f64::from(strokes)
                    })
                    .collect();
                let fits = slower > 1.0
                    && gaps.iter().all(|g| *g > 40.0)
                    && gaps.iter().skip(1).all(|g| *g >= 100.0);
                fits.then_some(Act {
                    from: 0,
                    len: 16,
                    op: act::Op::Strike {
                        n,
                        ratio: None,
                        fall: 0.0,
                    },
                    each: Some(Each {
                        slower,
                        ..Each::laps(4, 0, 0.0)
                    }),
                    inside: None,
                })
            }
            Nest::Crushes { bits, deeper } => {
                let fits = bits - 3.0 * deeper >= b.bits && deeper > 0.0;
                fits.then_some(Act {
                    from: 0,
                    len: 16,
                    op: act::Op::Crush { bits, hold: 4.0 },
                    each: Some(Each {
                        deeper,
                        ..Each::laps(4, 0, 0.0)
                    }),
                    inside: None,
                })
            }
        }
    }

    /// The nest its `r`th time round again, moved one way, inside the
    /// bounds at `bpm` (where its next move would break them, as far as they
    /// let it go): a stutter of stutters a stroke more, a crush of crushes
    /// a bit and a half deeper from its first lap. (A staircase of
    /// staircases reads its material further on instead: its pitches
    /// already end on an octave or a fifth.)
    fn again(self, r: u32, bpm: f64) -> (Nest, u32) {
        let moved = |k: u32| match self {
            Nest::Stutters { n, slower } => Nest::Stutters {
                n: n + k as u16,
                slower,
            },
            Nest::Crushes { bits, deeper } => Nest::Crushes {
                bits: bits - 1.5 * k as f32,
                deeper,
            },
            x => x,
        };
        (0..=r)
            .rev()
            .map(|k| (moved(k), k))
            .find(|(x, _)| x.act(bpm).is_some())
            .unwrap_or((self, 0))
    }

    /// What the lane says it is: its outer act.
    fn gesture(self) -> Gesture {
        match self {
            Nest::Staircases { .. } => Gesture::Staircase,
            Nest::Stutters { n, .. } => Gesture::Stutter { strokes: n },
            Nest::Crushes { .. } => Gesture::Crush,
        }
    }
}

/// A song's edit cells: short groups of moves drawn from its own hand and
/// struck on its own chop, each heard intact twice, then developed one
/// operation more each time it comes (the song's own order of them).
struct Cells {
    cells: Vec<Vec<Mv>>,
    order: Vec<CellOp>,
    heard: Vec<u32>,
    /// Which bar of each eight its cells take (drawn: one slot in every
    /// song would be the next stamp).
    slot: i64,
}

impl Cells {
    /// Its cells and its order of developments.
    fn draw(t: &Takes<BcGroup>, editor: &Editor) -> Result<Cells, Refused> {
        let n = *t.pick(D::Motif, 0, &[(1usize, 1), (2, 1)])?;
        let mut cells = Vec::new();
        for c in 0..n as i64 {
            // (Drawn as a hot bar inside a sentence is, cut to its first
            // two moves: a short group.)
            let mut moves = editor.busy(0.95, 1.0, (2, -1 - c), &[])?;
            moves.sort_by_key(|m| m.from);
            moves.truncate(2);
            if !moves.is_empty() {
                cells.push(moves);
            }
        }
        let mut left = vec![
            (CellOp::Displace, 1),
            (CellOp::Sequence, 1),
            (CellOp::Retrograde, 1),
            (CellOp::Fragment, 1),
        ];
        let mut order = Vec::new();
        for j in 0..4 {
            let op = *t.pick(D::Motif, 10 + j, &left)?;
            left.retain(|x| x.0 != op);
            order.push(op);
        }
        let heard = vec![0; cells.len()];
        let slot = *t.pick(D::Motif, 20, &[(2i64, 1), (3, 1), (5, 1), (6, 1)])?;
        Ok(Cells {
            cells,
            order,
            heard,
            slot,
        })
    }

    /// Whether bar `i` of a hard section is next to its cells' bar.
    fn beside(&self, i: i64) -> bool {
        !self.cells.is_empty() && matches!((i - self.slot).rem_euclid(8), 1 | 7)
    }

    /// The cell a hard section's bar `i` plays, as developed by now, and
    /// how many operations: on the song's own bar of each eight, the cells
    /// taking turns, each heard intact twice and then developed once more
    /// each time, and no more once all its developments are heard (3 to 4
    /// developed appearances make a motif; more than six is a tic: the
    /// panel's numbers).
    fn at(&mut self, i: i64) -> Option<(Vec<Mv>, usize)> {
        if i.rem_euclid(8) != self.slot {
            return None;
        }
        let most = 2 + self.order.len() as u32;
        let c = (0..self.cells.len())
            .filter(|c| self.heard.get(*c).is_some_and(|h| *h < most))
            .min_by_key(|c| self.heard.get(*c).copied().unwrap_or(0))?;
        let heard = self.heard.get_mut(c)?;
        let devs = (*heard as usize).saturating_sub(1);
        *heard += 1;
        let mut moves = self.cells.get(c)?.clone();
        for op in self.order.iter().take(devs.min(self.order.len())) {
            moves = op.on(&moves);
        }
        Some((moves, devs.min(self.order.len())))
    }
}

/// How a phrase of four bars is edited: the share of the section's measure
/// of moves each of its bars takes, and how often a phrase is edited so
/// (the busy one by the section's heat: [`Editor::breath`]). A
/// person cutting breaks leaves bars alone and then tears one apart: most
/// phrases keep their first bars and spend themselves on their last (the
/// bar that ends half a phrase, or a phrase, where a fill goes); some are
/// torn in the middle; some are busy throughout, as every phrase once
/// was. (None is left alone altogether: two such phrases side by side
/// and a section had nothing in it for fifteen bars.)
const BREATHS: [([f64; 4], u32); 6] = [
    ([0.0, 0.0, 0.0, 3.0], 2),
    ([0.0, 0.0, 1.0, 2.4], 3),
    ([0.0, 1.2, 0.0, 2.0], 3),
    ([0.6, 0.0, 1.6, 1.4], 2),
    ([1.0, 1.0, 1.0, 1.0], 3),
    ([0.0, 2.2, 1.4, 0.0], 1),
];

/// Start afresh with the section, in step with the chop. An incomplete
/// last phrase plays its prefix; the handover still owns its final bar.
fn breath_position(i: i64, bar: i64) -> (i64, usize) {
    let at = i.rem_euclid(4);
    (bar - at, at as usize)
}

/// What a section's measure of moves is scaled by, so that a section that
/// breathes makes about as many moves as one evenly busy did (the mean
/// share of [`BREATHS`] is 0.87, and a torn bar holds five at most).
const BUSY: f64 = 1.5;

/// How often a bar's first move answers the bar before, where that made
/// something to answer.
const ECHO: f64 = 0.5;

/// What a bar's moves are drawn from.
struct Editor<'a> {
    t: &'a Takes<BcGroup>,
    hand: &'a [(Kind, u32)],
    mayhem: f64,
    density: f64,
    bounds: Bounds,
}

impl Editor<'_> {
    /// How much of the section's measure of moves bar `i` of it takes (bar
    /// `bar` of the song), in a section of `heat`: its phrase of four
    /// draws one of [`BREATHS`], the busy one the likelier the hotter the
    /// section (a hot world's assault is busy through two phrases in
    /// five; a cool world's drop through one in twelve).
    fn breath(&self, heat: f64, i: i64, bar: i64) -> Result<f64, Refused> {
        let even = |b: &([f64; 4], u32)| b.0.iter().all(|x| *x == 1.0);
        let keyed: Vec<(usize, u32)> = (0..)
            .zip(BREATHS)
            .map(|(k, b)| match even(&b) {
                true => (k, (8.0 * heat * heat).round().clamp(1.0, 12.0) as u32),
                false => (k, b.1),
            })
            .collect();
        let (start, at) = breath_position(i, bar);
        let k = *self.t.pick(D::Breath, start, &keyed)?;
        let share = BREATHS.get(k).and_then(|b| b.0.get(at));
        Ok(share.copied().unwrap_or(1.0))
    }

    /// The moves of bar `i` of a section of `heat` (bar `bar` of the
    /// song), as its phrase breathes: a bar left alone, a bar torn apart
    /// ([`Editor::breath`]), and what [`Editor::busy`] makes of that.
    fn bar(&self, heat: f64, i: i64, bar: i64, before: &[Mv]) -> Result<Vec<Mv>, Refused> {
        let share = BUSY * self.breath(heat, i, bar)?;
        self.busy(heat, share, (i, bar), before)
    }

    /// An answer to a move of the bar before: the same kind at the same
    /// place a bar later, changed ([`Mv::answered`]); none where the bar
    /// before made nothing that is answered, where the bar keeps its first
    /// half and the move was in it, or where the ear's bounds refuse it.
    fn answer(&self, i: i64, bar: i64, before: &[Mv]) -> Result<Option<Mv>, Refused> {
        let lo = if place(i) == Place::First { 8 } else { 0 };
        let able: Vec<(usize, u32)> = (0..)
            .zip(before)
            .filter(|(_, m)| m.from >= lo && m.answered(false).is_some())
            .map(|(k, _)| (k, 1))
            .collect();
        if able.is_empty() {
            return Ok(None);
        }
        let k = *self.t.pick(D::Echo, bar * 8 + 1, &able)?;
        let other = self.t.chance(D::Echo, bar * 8 + 2, 0.5);
        Ok(before
            .get(k)
            .and_then(|m| m.answered(other))
            .filter(|m| m.to() <= 16 && m.act().fits(self.bounds)))
    }

    /// The moves of bar `i` of a section of `heat` (bar `bar` of the
    /// song), `share` of the section's measure: how many by the heat, the
    /// density and the mayhem (a bar with no share has none; one with
    /// twice a busy bar's share or more is torn apart, two at least); the
    /// first,
    /// one time in two, an answer to the bar before ([`Editor::answer`]);
    /// each other of a kind the hand draws (none twice), placed by where
    /// the bar is in its sentence, none where the bar before made the
    /// same at the same place.
    fn busy(
        &self,
        heat: f64,
        share: f64,
        (i, bar): (i64, i64),
        before: &[Mv],
    ) -> Result<Vec<Mv>, Refused> {
        let t = self.t;
        let budget = (0.4 + 3.2 * heat) * (0.35 + 1.1 * self.density) * (0.6 + 0.8 * self.mayhem);
        let least = if share >= 2.0 * BUSY { 2 } else { 0 };
        let drawn = (share * budget + t.unit(D::Count, bar) - 0.5).round().max(0.0) as usize;
        let n = if share > 0.0 { drawn.clamp(least, 5) } else { 0 };
        let mut weights: Vec<(Kind, u32)> = self.hand.to_vec();
        // (No cut and no barrage in a section's first four bars.)
        if i < 4 {
            weights.retain(|x| !matches!(x.0, Kind::Cut | Kind::Barrage));
        }
        let mut moves: Vec<Mv> = Vec::new();
        if n > 0
            && t.chance(D::Echo, bar * 8, ECHO)
            && let Some(m) = self.answer(i, bar, before)?
        {
            weights.retain(|x| x.0 != m.kind());
            moves.push(m);
        }
        for k in 0..(n * 3) as i64 {
            if moves.len() >= n || weights.is_empty() {
                break;
            }
            let at = bar * 64 + k;
            let window = match (place(i), moves.is_empty()) {
                (Place::First, _) => (8, 16, false),
                (Place::Ending, true) => (12, 16, true),
                (Place::Close, true) => (8, 16, true),
                _ => (0, 16, false),
            };
            let kind = *t.pick(D::Move, at, &weights)?;
            if let Some(m) = self.draw(kind, window, &moves, before, at)? {
                moves.push(m);
                weights.retain(|x| x.0 != kind);
            }
        }
        moves.sort_by_key(|m| m.from);
        Ok(moves)
    }

    /// One move of `kind` in steps `lo..hi` of a bar (at the latest place
    /// that ends by the bar line, for a fill): a length that suits the
    /// kind, a place that suits the length, its numbers by the mayhem.
    fn draw(
        &self,
        kind: Kind,
        (lo, hi, fill): (u32, u32, bool),
        taken: &[Mv],
        before: &[Mv],
        at: i64,
    ) -> Result<Option<Mv>, Refused> {
        let (t, m) = (self.t, self.mayhem);
        let lens: &[(u32, f64)] = match kind {
            Kind::Stutter => &[(1, 2.0), (2, 3.0), (3, 2.0), (4, 2.0), (6, m), (8, m)],
            Kind::Roll => &[(2, 1.0), (3, 1.0), (4, 3.0), (6, 1.5), (8, 2.0)],
            Kind::Threes => &[(6, 1.0), (8, 3.0), (12, 1.0), (16, m)],
            Kind::Loop => &[(4, 1.0), (6, 2.0), (8, 3.0), (10, 1.0), (12, 0.6)],
            Kind::Reverse => &[(2, 2.0), (3, 1.0), (4, 2.0), (6, 0.7), (8, 0.4)],
            Kind::Staircase => &[(4, 1.0), (6, 1.0), (8, 3.0)],
            Kind::Repitch => &[(2, 2.0), (4, 3.0), (5, 1.0), (8, 1.0)],
            Kind::Smear => &[(2, 2.0), (3, 2.0), (4, 2.0), (6, 0.6)],
            // (A stop is a beat, three sixteenths, half a bar, now and
            // then all of it: what a hand on a platter does.)
            Kind::Stop => &[
                (3, 0.8),
                (4, 2.0),
                (6, 1.0),
                (8, 1.5),
                (12, 0.6),
                (16, 0.4 * m),
            ],
            // (A gate is a dotted eighth as often as a quarter, or an
            // eighth: past a beat its 32nd cells are flutter.)
            Kind::Gate => &[(2, 1.0), (3, 2.0), (4, 2.0)],
            Kind::Crush => &[(2, 1.0), (4, 2.0), (6, 1.0), (8, 2.0), (16, 1.0)],
            Kind::Cut => &[(1, 1.0), (2, 2.0), (3, 1.5), (4, 2.0), (6, 1.0), (8, 0.5)],
            Kind::Swap => &[(2, 2.0), (4, 3.0), (6, 1.0), (8, 1.0)],
            Kind::Barrage => &[(4, 1.5), (6, 1.0), (8, 3.0), (12, 1.5), (16, 1.0)],
        };
        let room = hi.saturating_sub(lo);
        let fits: Vec<(u32, u32)> = (lens.iter())
            .filter(|(l, x)| *l <= room && w(*x) > 0)
            .map(|(l, x)| (*l, w(*x)))
            .collect();
        if fits.is_empty() {
            return Ok(None);
        }
        let len = *t.pick(D::Len, at, &fits)?;
        // Where: a barrage starts on a beat, a gate and a crush on an
        // eighth; a roll, a reverse and a stop end on a beat (the tape
        // comes back on one); a cut starts on a beat or ends on one;
        // nothing runs past the bar, or over another move, or where the
        // bar before made the same.
        let fine = |from: &u32| {
            let to = from + len;
            let on_beat = match kind {
                Kind::Barrage => from.is_multiple_of(4),
                Kind::Gate | Kind::Crush => from.is_multiple_of(2),
                _ => true,
            };
            let ends = match kind {
                Kind::Roll | Kind::Reverse | Kind::Stop => to.is_multiple_of(4),
                Kind::Cut => to.is_multiple_of(4) || from.is_multiple_of(4),
                _ => true,
            };
            let free = !taken.iter().any(|x| *from < x.to() && to > x.from);
            let fresh = !before.iter().any(|b| b.from == *from && b.kind() == kind);
            on_beat && ends && to <= 16 && free && fresh
        };
        let places: Vec<(u32, u32)> = (lo..=hi.saturating_sub(len))
            .filter(fine)
            .map(|p| (p, 1))
            .collect();
        let Some(last) = places.last().map(|p| p.0) else {
            return Ok(None);
        };
        let from = if fill {
            last
        } else {
            *t.pick(D::Place, at, &places)?
        };
        let pick = |what: D, among: &[(f64, f64)]| -> Result<f64, Refused> {
            let keyed: Vec<(usize, u32)> = (0..among.len())
                .filter_map(|i| among.get(i).map(|x| (i, w(x.1))))
                .filter(|x| x.1 > 0)
                .collect();
            Ok(among.get(*t.pick(what, at, &keyed)?).map_or(0.0, |x| x.0))
        };
        let what = match kind {
            Kind::Stutter => {
                // (Strokes a beat; six only where they come out whole.)
                let divs: &[(u32, f64)] = match len {
                    1 => &[(8, 3.0), (16, 1.0 + m), (12, 1.0)],
                    2 => &[(8, 3.0), (16, 1.0 + m), (12, 1.0), (6, 1.0)],
                    4 | 6 | 8 => &[(8, 3.0), (6, 1.0), (12, 1.0)],
                    _ => &[(8, 3.0), (12, 1.0)],
                };
                let divs: Vec<(u32, u32)> = divs.iter().map(|(d, x)| (*d, w(*x))).collect();
                let div = *t.pick(D::Div, at, &divs)?;
                let strokes = (div * len / 4).clamp(2, 64) as u16;
                // A long stutter has a shape: it falls, it rises.
                let contour = if len > 4 {
                    *t.pick(D::Contour, at, &[(1i64, 1), (-1, 1), (0, 1)])? as f32
                } else {
                    0.0
                };
                let fall = contour * (12.0 / f32::from(strokes - 1)).min(1.0);
                What::Stutter { strokes, fall }
            }
            Kind::Roll => {
                // Strokes a beat from and to; how far it falls (the song's
                // rolls all fall).
                let rates: &[((u32, u32), f64)] = match len {
                    2 | 3 => &[((16, 16), 2.0), ((12, 12), 1.0), ((8, 16), 1.0)],
                    _ => &[
                        ((8, 16), 3.0),
                        ((8, 32), 1.0 + m),
                        ((6, 12), 1.0),
                        ((16, 32), m),
                    ],
                };
                let keyed: Vec<(usize, u32)> = (0..rates.len())
                    .filter_map(|i| rates.get(i).map(|r| (i, w(r.1))))
                    .filter(|x| x.1 > 0)
                    .collect();
                let ((a, b), _) = rates
                    .get(*t.pick(D::Rate, at, &keyed)?)
                    .copied()
                    .unwrap_or(((8, 16), 1.0));
                let bends = [(0u32, w(3.0)), (12, w(2.0)), (7, w(1.0)), (5, w(1.4))];
                let bend = *t.pick(D::Bend, at, &bends)? as f32;
                roll(a, b, len, bend)
            }
            Kind::Threes => What::Threes,
            Kind::Loop => What::Loop {
                len: if len == 10 {
                    5
                } else {
                    *t.pick(D::Div, at, &[(2u32, 1), (3, 2)])?
                },
                step: pick(D::Bend, &[(0.0, 2.0), (1.0, 1.5), (2.0, 1.0), (-1.0, 1.0)])? as f32,
            },
            Kind::Reverse => What::Reverse,
            Kind::Staircase => What::Staircase {
                by: pick(
                    D::Bend,
                    &[
                        (1.0, 1.0),
                        (-1.0, 1.0),
                        (2.0, 1.5),
                        (-2.0, 1.5),
                        (3.0, 1.0),
                        (-3.0, 1.0),
                    ],
                )? as f32,
            },
            Kind::Repitch => What::Repitch {
                by: pick(
                    D::Bend,
                    &[
                        (-12.0, 2.0),
                        (-7.0, 1.0),
                        (-5.0, 1.0),
                        (5.0, 1.0),
                        (7.0, 1.5),
                        (12.0, 2.0),
                        (3.0, 0.7),
                    ],
                )? as f32,
            },
            Kind::Smear => What::Smear,
            Kind::Stop => What::Stop {
                power: t.range(D::Power, at, 1.2, 2.2) as f32,
            },
            Kind::Gate => {
                // A beat's eight thirty-seconds: 3-3-2, every other one,
                // x.xx twice, long-short, xx.x twice; as many of them as
                // the gate is long (each opens on its first and shuts
                // somewhere in its first four).
                let masks = [(0x49u32, 1u32), (0x55, 1), (0xDD, 1), (0x37, 1), (0xBB, 1)];
                let one = *t.pick(D::Mask, at, &masks)?;
                let cells = (2 * len).min(32);
                let mask = (0..len.div_ceil(4)).fold(0u32, |acc, b| acc | (one << (8 * b)));
                What::Gate {
                    cells: cells as u8,
                    mask: mask & (u32::MAX >> (32 - cells)),
                }
            }
            Kind::Crush => What::Crush {
                bits: pick(
                    D::Mask,
                    &[(4.0, 1.0 + m), (5.0, 1.0), (6.0, 1.5), (8.0, 1.0)],
                )? as f32,
                hold: pick(
                    D::Power,
                    &[
                        (2.0, 1.0),
                        (3.0, 1.0),
                        (4.0, 1.5),
                        (6.0, 1.0),
                        (8.0, 1.0),
                        (12.0, m),
                    ],
                )? as f32,
            },
            Kind::Cut => What::Cut,
            Kind::Swap => What::Swap,
            Kind::Barrage => What::Barrage {
                step: *t.pick(D::Bend, at, &[(1i32, 2), (-1, 2), (2, 1)])?,
            },
        };
        // (Where the ear's bounds refuse it, another kind is drawn.)
        let m = Mv { from, len, what };
        match !m.act().fits(self.bounds) {
            true => Ok(None),
            false => Ok(Some(m)),
        }
    }
}

/// A roll whose last strokes run under 40 ms (a pitch, not a rhythm)
/// retuned so its last stroke's rate is the bar's bass note `bass` (MIDI)
/// in the octave nearest where it was, within 50 cents, where the tape's
/// stroke law can reach it and the ear's bounds still hold it (the
/// panel's "roll into the 808"); else as it was.
fn tuned(m: Mv, bass: i32, b: Bounds) -> Mv {
    let What::Roll {
        strokes,
        ratio,
        fall,
    } = m.what
    else {
        return m;
    };
    let span = f64::from(m.len) * b.sixteenth;
    let n = i32::from(strokes.max(2));
    let last = |r: f64| span * r.powi(n - 1) * (1.0 - r) / (1.0 - r.powi(n));
    let was = if ratio == 1.0 {
        span / f64::from(n)
    } else {
        last(f64::from(ratio))
    };
    if was >= 40.0 {
        return m;
    }
    let hz = 440.0 * 2f64.powf(f64::from(bass - 69) / 12.0);
    let octaves = ((1000.0 / was) / hz).log2().round();
    let want = 1000.0 / (hz * 2f64.powf(octaves));
    // (The last gap grows with the ratio: halve the interval.)
    let (mut lo, mut hi) = (0.3f64, 0.9999f64);
    if !(last(lo)..=last(hi)).contains(&want) {
        return m;
    }
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if last(mid) < want {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let tuned = Mv {
        what: What::Roll {
            strokes,
            ratio: ((lo + hi) / 2.0) as f32,
            fall,
        },
        ..m
    };
    match tuned.act().fits(b) {
        true => tuned,
        false => m,
    }
}

/// A roll from `a` strokes a beat to `b` over `len` sixteenths, falling
/// `bend` semitones over it.
fn roll(a: u32, b: u32, len: u32, bend: f32) -> What {
    let strokes = ((f64::from(a + b) / 2.0 * f64::from(len) / 4.0).round() as u16).clamp(3, 64);
    let ratio = (f64::from(a) / f64::from(b)).powf(1.0 / f64::from(strokes - 1));
    What::Roll {
        strokes,
        ratio: ratio.clamp(0.3, 1.0) as f32,
        fall: bend / f32::from(strokes - 1),
    }
}

// ---- The handovers -----------------------------------------------------------

/// What the last bar of a section does to hand over to what follows: some
/// fifteen ways, translated from the old app's, none used twice in a song
/// while another of the bar's ways is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// A pickup roll into the bar line.
    Roll,
    /// A roll falling out of it.
    FallingRoll,
    /// Threes, then a roll.
    ThreesRoll,
    /// The bar halving: a loop of a beat, of half a beat rising, a rising
    /// stutter, a cut.
    Halving,
    /// A cut, then the snare sucked backwards into the line.
    CutReverse,
    /// The last beat smeared.
    Smear,
    /// The kick alone in a barrage.
    Barrage,
    /// The tape braked to a stop.
    Stop,
    /// A falling stutter, then a cut.
    FallingStutter,
    /// The other break for the last beats.
    Swap,
    /// The other break cut short.
    SwapCut,
    /// Threes into the line.
    Threes,
    /// The bar's end silent.
    Silence,
    /// The snare backwards into the line.
    Reverse,
    /// A staircase falling, then a rising stutter.
    Staircase,
    /// A snare struck in sixteenths, then thirty-seconds, rising.
    Rush,
    /// The drummer's own last bar, his fill.
    Fill,
}

impl Way {
    /// The handover in words.
    fn said(self) -> &'static str {
        match self {
            Way::Roll => "handover: roll",
            Way::FallingRoll => "handover: falling roll",
            Way::ThreesRoll => "handover: threes into a roll",
            Way::Halving => "handover: the halving bar",
            Way::CutReverse => "handover: cut, then reverse",
            Way::Smear => "handover: smear",
            Way::Barrage => "handover: kick barrage",
            Way::Stop => "handover: tape stop",
            Way::FallingStutter => "handover: falling stutter, then cut",
            Way::Swap => "handover: swap to the other break",
            Way::SwapCut => "handover: swap, cut short",
            Way::Threes => "handover: threes",
            Way::Silence => "handover: silence",
            Way::Reverse => "handover: reverse",
            Way::Staircase => "handover: staircase",
            Way::Rush => "handover: snare rush",
            Way::Fill => "handover: the drummer's fill",
        }
    }
}

impl Key for Way {
    fn key(self) -> u64 {
        self as u64 + 1
    }
}

/// The ways a section's last bar may hand over, by what it is and what
/// follows: into a quiet section a fall or a stop; from a bar with no
/// break in it only what makes a sound of its own; into a hard section
/// from a quiet one a pickup, the gap, a snare sucked in; from one hard
/// section into another anything that fills a bar.
fn ways(here: Sec, next: Sec) -> &'static [Way] {
    use Way::*;
    let silent = matches!(here, Sec::Mislead | Sec::HookFirst | Sec::BassFirst);
    match (
        here.heat().is_some(),
        next.heat().is_some() || next == Sec::End,
    ) {
        _ if silent => &[Roll, Barrage, Reverse],
        (_, false) => &[
            FallingRoll,
            CutReverse,
            Stop,
            FallingStutter,
            Smear,
            SwapCut,
        ],
        (false, true) => &[Roll, CutReverse, Barrage, Silence, Reverse, Rush, Fill],
        (true, true) => &[
            Roll,
            ThreesRoll,
            Halving,
            CutReverse,
            Barrage,
            FallingStutter,
            Swap,
            Threes,
            Staircase,
            Rush,
        ],
    }
}

/// The moves of a handover's bar (none for the rush and the fill, which
/// are bars of their own); its numbers drawn at `at`.
fn handover(
    t: &Takes<BcGroup>,
    way: Way,
    hard: bool,
    (at, r): (i64, u32),
    b: Bounds,
) -> Result<Vec<Mv>, Refused> {
    let from = if hard {
        *t.pick(
            D::Handover,
            at,
            &[(4u32, 1), (6, 1), (7, 1), (8, 1), (10, 1), (11, 1)],
        )?
    } else {
        *t.pick(D::Handover, at, &[(11u32, 1), (12, 1), (13, 1)])?
    };
    let late = *t.pick(D::Handover, at + 1, &[(10u32, 1), (12, 1), (13, 1)])?;
    let back = *t.pick(D::Handover, at + 2, &[(2u32, 1), (3, 1), (4, 1)])?;
    // (Where the cut that ends a handover starts: a sixteenth of silence
    // before the line, an eighth, a dotted eighth.)
    let gap = *t.pick(D::Handover, at + 4, &[(13u32, 1), (14, 2), (15, 2)])?;
    // (Come round again into a section of the same kind, it starts two
    // sixteenths earlier each time, its reverse a sixteenth longer: longer
    // each time it comes back.)
    let (from, late, back) = (
        from.saturating_sub(2 * r),
        late.saturating_sub(2 * r).max(4),
        (back + r).min(8),
    );
    let mv = |from: u32, to: u32, what: What| Mv {
        from,
        len: to.saturating_sub(from).max(1),
        what,
    };
    // (A stutter or a roll starts a beat later until the ear's bounds hold
    // it: no more than a beat of its strokes 40 to 100 ms apart.)
    let fit = |from: u32, to: u32, make: &dyn Fn(u32) -> Mv| {
        let mut f = from;
        loop {
            let m = make(f);
            if f + 4 >= to || m.act().fits(b) {
                return m;
            }
            f += 4;
        }
    };
    let stutter = |from: u32, to: u32, fall: f32| {
        fit(from, to, &|f| {
            let strokes = (2 * to.saturating_sub(f)).clamp(2, 64) as u16;
            mv(f, to, What::Stutter { strokes, fall })
        })
    };
    let pickup = |from: u32| fit(from, 16, &|f| mv(f, 16, roll(8, 16, 16 - f, 0.0)));
    Ok(match way {
        Way::Roll => vec![pickup(from & !3)],
        Way::FallingRoll => vec![fit(late & !3, 16, &|f| {
            mv(f, 16, roll(16, 8, 16 - f, 12.0))
        })],
        Way::ThreesRoll => {
            let to = from.max(6);
            vec![mv(0, to, What::Threes), pickup((to + 3) & !3)]
        }
        Way::Halving => vec![
            mv(0, 8, What::Loop { len: 4, step: 0.0 }),
            mv(8, 12, What::Loop { len: 2, step: 1.0 }),
            stutter(12, gap.max(14), -1.0),
            mv(gap.max(14), 16, What::Cut),
        ],
        Way::CutReverse => vec![
            mv(late.min(11), 16 - back, What::Cut),
            mv(16 - back, 16, What::Reverse),
        ],
        Way::Smear => vec![mv(late, 16, What::Smear)],
        Way::Barrage => vec![mv(from.min(12) & !3, 16, What::Barrage { step: 1 })],
        Way::Stop => {
            let at = *t.pick(D::Handover, at + 3, &[(8u32, 1), (10, 1), (12, 1)])?;
            vec![mv(at, 16, What::Stop { power: 1.6 })]
        }
        Way::FallingStutter => vec![stutter(from.min(10), gap, 1.0), mv(gap, 16, What::Cut)],
        Way::Swap => vec![mv(16 - 2 * back, 16, What::Swap)],
        Way::SwapCut => vec![mv(late - 2, gap, What::Swap), mv(gap, 16, What::Cut)],
        Way::Threes => vec![mv(late - 2, 16, What::Threes)],
        Way::Silence => vec![mv(late, 16, What::Cut)],
        Way::Reverse => vec![mv(16 - back, 16, What::Reverse)],
        Way::Staircase => vec![
            mv(from.min(8), 12, What::Staircase { by: -2.0 }),
            stutter(12, 16, -1.0),
        ],
        Way::Rush | Way::Fill => Vec::new(),
    })
}

// ---- The form -----------------------------------------------------------------

/// How the song opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opening {
    /// The contrast alone, the whole band, then a tease of the break.
    Mislead,
    /// The break's own fill, and the drop.
    Cold,
    /// A riser over the hook, a bar of nothing, the drop.
    Rise,
    /// The sub, the kick and the pad alone, then the drop.
    BassFirst,
    /// The hook tape alone, opening from behind a low-pass, then the drop.
    HookFirst,
}

impl Key for Opening {
    fn key(self) -> u64 {
        match self {
            Opening::Mislead => 1,
            Opening::Cold => 2,
            Opening::Rise => 3,
            Opening::BassFirst => 4,
            Opening::HookFirst => 5,
        }
    }
}

/// How the tease plays the break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tease {
    /// As it was played, from behind a low-pass opening slowly.
    Filtered,
    /// At half speed, an octave down.
    Half,
}

impl Key for Tease {
    fn key(self) -> u64 {
        match self {
            Tease::Filtered => 1,
            Tease::Half => 2,
        }
    }
}

/// The kick's figure in a hard section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KickMode {
    /// On every beat.
    Four,
    /// A gallop of a beat's shape.
    Gallop,
    /// Where the chop plays a kick.
    Layer,
}

impl Key for KickMode {
    fn key(self) -> u64 {
        match self {
            KickMode::Four => 1,
            KickMode::Gallop => 2,
            KickMode::Layer => 3,
        }
    }
}

/// The synthetic kick's sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KickSound {
    Gabber,
    Hard,
    /// The 808's long boom (witch house's).
    Boom,
    Punch,
    DistortedPunch,
    Speedcore,
    Terror,
}

impl Key for KickSound {
    fn key(self) -> u64 {
        match self {
            KickSound::Gabber => 1,
            KickSound::Hard => 2,
            KickSound::Boom => 3,
            KickSound::Punch => 4,
            KickSound::DistortedPunch => 5,
            KickSound::Speedcore => 6,
            KickSound::Terror => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sec {
    Mislead,
    Tease,
    Pickup,
    Rise,
    Hole,
    Drop,
    Switch,
    Assault,
    Breakdown,
    Build,
    FalseEnd,
    Finale,
    /// The sub, the kick and the pad alone (an opening).
    BassFirst,
    /// The hook tape alone (an opening).
    HookFirst,
    /// The band and the breaks hit together on the riff's accents.
    Slam,
    /// The lead break at half time, the kick on one and three.
    Half,
    /// The theme over the break at half speed, fading.
    Outro,
    End,
    /// The break alone, looped shorter and shorter, to a dead stop (an
    /// ending).
    Unwind,
    /// The theme's last two bars by its lead and its pad alone (an ending).
    Cadence,
}

impl Sec {
    fn name(self) -> &'static str {
        match self {
            Sec::Mislead => "mislead",
            Sec::Tease => "tease",
            Sec::Pickup => "pickup",
            Sec::Rise => "rise",
            Sec::Hole => "hole",
            Sec::Drop => "drop",
            Sec::Switch => "switch",
            Sec::Assault => "assault",
            Sec::Breakdown => "breakdown",
            Sec::Build => "build",
            Sec::FalseEnd => "false end",
            Sec::Finale => "finale",
            Sec::BassFirst => "bass first",
            Sec::HookFirst => "hook first",
            Sec::Slam => "slam",
            Sec::Half => "half time",
            Sec::Outro => "outro",
            Sec::End => "end",
            Sec::Unwind => "unwind",
            Sec::Cadence => "cadence",
        }
    }

    /// How hard it goes, where it is a section the breaks fight in.
    /// Its own level into the master (dB).
    fn level(self) -> f32 {
        match self {
            Sec::Drop
            | Sec::Switch
            | Sec::Assault
            | Sec::Finale
            | Sec::Slam
            | Sec::Pickup
            | Sec::Hole => 0.0,
            Sec::Tease => -5.0,
            Sec::Mislead | Sec::HookFirst | Sec::BassFirst => -6.0,
            Sec::Rise => -5.0,
            Sec::Outro => -3.0,
            Sec::Breakdown => -2.0,
            // (A build from 2.5 dB under, rising to the drop's level; a half
            // time as hard as what it follows. At -5 and -2 the morning
            // check read builds 3.1 to 3.5 dB under the assault before them
            // and witch's half time 4 to 5 under its switch.)
            Sec::Build => -2.5,
            Sec::Half => 0.0,
            Sec::FalseEnd | Sec::End => -2.0,
            Sec::Unwind => -3.0,
            Sec::Cadence => -5.0,
        }
    }

    fn heat(self) -> Option<f64> {
        match self {
            Sec::Drop => Some(0.7),
            Sec::Switch => Some(0.8),
            Sec::Assault => Some(1.0),
            Sec::Finale => Some(0.9),
            _ => None,
        }
    }
}

/// How far under the hard section before it a half time breathes, and how
/// far under the section it leads to a build starts (with its own level)
/// and ends (dB into the master).
const BREATH: f32 = 2.5;
const BUILD: (f32, f32) = (2.5, 2.0);

/// Each section's level into the master where it starts and where it ends
/// (dB): the song's arc, as deep as the world's ([`World::arc`]). The
/// finale (the last hard section, where a form has none) goes in at 0 and
/// every hard section before it under that, the first by the most and the
/// rest climbing to it by where they start, so the first drop is not the
/// loudest thing and the last is. The quiet sections keep their own level
/// (the world's share `quiet` of it) under the hard ones of their time; a
/// breakdown goes further down; a half time breathes under what it
/// follows; a build falls away under the section it leads to and rises to
/// short of it, so that section still arrives.
fn arc(secs: &[Section<Sec>], quiet: f32, deep: world::Arc) -> Vec<(f32, f32)> {
    let fights = |s: &Section<Sec>| s.kind.heat().is_some();
    let bar = |s: &Section<Sec>| s.span.from().to_f64() as f32;
    // The top: the finale, or the last section the breaks fight in.
    let top = (secs.iter().find(|s| s.kind == Sec::Finale))
        .or_else(|| secs.iter().rfind(|s| fights(s)))
        .map(bar);
    let first = secs.iter().find(|s| fights(s)).map(bar);
    let under = |at: f32| match (first, top) {
        (Some(first), Some(top)) if at < top => {
            let along = ((at - first) / (top - first).max(1.0)).clamp(0.0, 1.0);
            -(deep.first + (deep.last - deep.first) * along)
        }
        _ => 0.0,
    };
    let own = |s: &Section<Sec>| {
        let at = under(bar(s));
        match s.kind {
            Sec::Half => at - BREATH,
            Sec::Breakdown => s.kind.level() * quiet + at - deep.down,
            _ => s.kind.level() * quiet + at,
        }
    };
    (secs.iter().enumerate())
        .map(|(k, s)| match (s.kind, secs.get(k + 1)) {
            (Sec::Build, Some(next)) => {
                let to = own(next);
                (
                    to + Sec::Build.level() * quiet - BUILD.0,
                    to - BUILD.1,
                )
            }
            (Sec::Build, None) => (own(s), under(bar(s))),
            _ => (own(s), own(s)),
        })
        .collect()
}

/// The song as the form owns it, on the contrast's harmony.
struct Plan {
    bpm: u32,
    /// The form's name.
    form: &'static str,
    /// Where the finale's last bar stops dead, where the song ends so.
    cut: Option<u32>,
    /// The tonic (a pitch class).
    key: i32,
    tease: Tease,
    secs: Vec<Section<Sec>>,
    /// The chord (a degree of the mode) of each bar of the song: the
    /// theme's eight, again from each section's start.
    chords: Vec<i32>,
    kick: KickSound,
    /// The kick in the drop, the switch, the assault, the finale.
    kicks: [KickMode; 4],
}

impl Plan {
    /// The degree of the chord bar `bar` of the song is in.
    fn chord(&self, bar: i64) -> i32 {
        usize::try_from(bar)
            .ok()
            .and_then(|b| self.chords.get(b))
            .copied()
            .unwrap_or(0)
    }

    /// The bar's bass note in the sub's octave (MIDI 28 to 39: 41 to 78 Hz,
    /// the weight his heaviest exports carry under 60 Hz).
    fn root(&self, h: &Harmony, bar: i64) -> i32 {
        fold(24 + self.key + h.degree(self.chord(bar)), 28)
    }

    /// The note the kick lands on in bar `bar`, `steps` steps of the mode
    /// over the bar's bass note: the tonic between MIDI 30 and 41 (its body
    /// 46 to 87 Hz), moved to the bass note nearest it.
    fn kick(&self, h: &Harmony, bar: i64, steps: i32) -> f32 {
        let d = self.chord(bar);
        let off = (h.degree(d) + 6).rem_euclid(12) - 6;
        let climb = h.degree(d + steps) - h.degree(d);
        // (Kept where the kick plays, C1 to C4, by octaves: clamped, a note
        // under C1 became a C, out of the key.)
        let mut x = fold(24 + self.key, 30) + off + climb.min(12);
        while x < 24 {
            x += 12;
        }
        while x > 60 {
            x -= 12;
        }
        x as f32
    }
}

/// `p` moved by octaves into the octave from `lo`.
/// Under this MIDI pitch two parts stand only a unison, octave, fourth or
/// fifth apart: closer, or a third or a tritone, and they beat.
pub(crate) const LOW_REGISTER: i32 = 45;

/// Whether two low notes agree: a unison, octave, fourth or fifth apart.
pub(crate) fn bass_agrees(a: i32, b: i32) -> bool {
    matches!((a - b).rem_euclid(12), 0 | 5 | 7)
}

fn fold(p: i32, lo: i32) -> i32 {
    lo + (p - lo).rem_euclid(12)
}

/// The form: the tempo in the world's band, one of the world's openings,
/// then its norm, the finale longer where the song would be under two and
/// a half minutes; the kick's figures and sound.
/// The archetypes, as the liked build lays a song out
/// (`breakcore-a/src/form.rs`): a name and its sections with their
/// nominal bars.
const ARCHETYPES: [(&str, &[(Sec, i64)]); 7] = {
    use Sec::*;
    [
        (
            "bait and switch",
            &[
                (Mislead, 16),
                (Drop, 16),
                (Switch, 16),
                (Breakdown, 8),
                (Build, 4),
                (Drop, 16),
                (Assault, 16),
                (FalseEnd, 2),
                (Finale, 16),
                (Outro, 4),
            ],
        ),
        (
            "cold open",
            &[
                (Drop, 16),
                (Switch, 16),
                (Breakdown, 16),
                (Build, 4),
                (Assault, 16),
                (Drop, 16),
                (FalseEnd, 2),
                (Finale, 16),
                (Outro, 8),
            ],
        ),
        (
            "escalator",
            &[
                (Tease, 8),
                (Drop, 16),
                (Switch, 16),
                (Assault, 16),
                (Tease, 8),
                (Build, 4),
                (Drop, 16),
                (Assault, 16),
                (Finale, 16),
                (Outro, 1),
            ],
        ),
        (
            "suite",
            &[
                (Mislead, 8),
                (Tease, 8),
                (Drop, 16),
                (Breakdown, 8),
                (Switch, 16),
                (Assault, 8),
                (Breakdown, 8),
                (Build, 8),
                (Finale, 16),
                (Outro, 8),
            ],
        ),
        (
            "rondo",
            &[
                (Drop, 16),
                (Breakdown, 8),
                (Drop, 16),
                (Switch, 16),
                (Drop, 8),
                (Assault, 16),
                (FalseEnd, 2),
                (Finale, 16),
                (Outro, 4),
            ],
        ),
        (
            "collapse",
            &[
                (Assault, 16),
                (Drop, 16),
                (Switch, 16),
                (Breakdown, 8),
                (Drop, 16),
                (Tease, 8),
                (FalseEnd, 2),
                (Finale, 8),
                (Outro, 16),
            ],
        ),
        (
            "long con",
            &[
                (Mislead, 16),
                (Mislead, 8),
                (Tease, 8),
                (Build, 4),
                (Assault, 16),
                (Drop, 16),
                (Breakdown, 8),
                (Build, 4),
                (Finale, 16),
                (Outro, 4),
            ],
        ),
    ]
};

/// What is put in before the finale of a song that is too short (their
/// bars nominal: each is drawn its own): a cycle of the song's sections, a
/// breath and an assault, a rise into a hole and what lands after it, a
/// false end that is not the end, a long wind-up. A finale is never made
/// longer to fill a song: what it is short of is one or more of these, so
/// the way to the end is things that differ.
const MORE: [&[(Sec, i64)]; 7] = [
    &[
        (Sec::Switch, 16),
        (Sec::Breakdown, 8),
        (Sec::Build, 4),
        (Sec::Drop, 16),
    ],
    &[(Sec::Tease, 8), (Sec::Assault, 16)],
    &[(Sec::Breakdown, 8), (Sec::Switch, 16), (Sec::Drop, 8)],
    &[(Sec::Rise, 4), (Sec::Hole, 1), (Sec::Assault, 16)],
    &[(Sec::FalseEnd, 2), (Sec::Switch, 16)],
    &[
        (Sec::Breakdown, 8),
        (Sec::Build, 8),
        (Sec::Assault, 8),
        (Sec::Drop, 16),
    ],
    &[
        (Sec::Drop, 16),
        (Sec::Tease, 8),
        (Sec::Build, 4),
        (Sec::Switch, 16),
    ],
];

/// What the bass plays in a section (the liked build's modes): long
/// roots; a note under each kick slice the lead deck plays, answering its
/// snares; the song's own two-bar riff; or the riff's notes where the
/// synthetic kick strikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BassLine {
    Sub,
    Follow,
    Riff,
    Locked,
}

impl Key for BassLine {
    fn key(self) -> u64 {
        match self {
            BassLine::Sub => 1,
            BassLine::Follow => 2,
            BassLine::Riff => 3,
            BassLine::Locked => 4,
        }
    }
}

/// A note of the bass riff: its step of the two bars (of 32), its length
/// (steps), its scale steps from the bar's root, whether it is accented,
/// whether it slides into the next.
type RiffNote = (u32, u32, i32, bool, bool);

/// The song's own bass riff (`breakcore-a/src/low.rs` `bass_patch`): one of
/// six two-bar cells (beats 2 and 4 left to the snare), leaving the root
/// by two drawn ways (the seventh below, the step above, the third, the
/// fourth, the fifth below), walking back to it in its turnaround, its
/// strong notes on the half bars, sliding where it leaves.
fn bass_riff(t: &Takes<BcGroup>) -> Result<Vec<RiffNote>, Refused> {
    const CELLS: [&str; 6] = [
        "x..x----x.x.--x.x..x----x.--x.x.",
        "x.x.----x..x--x.x.x.--x.x.--x.x.",
        "x..x--x.x...----x..x--x.x.x.x.x.",
        "x...--x.x.x.--x.x...--x.--x.x.x.",
        "x.x.--x.--x.x...x.x.--x.x..x..x.",
        "x.....x.x.--x.--x.....x.x.x.x.x.",
    ];
    let keyed: Vec<(usize, u32)> = (0..CELLS.len()).map(|k| (k, 1)).collect();
    let cell = CELLS
        .get(*t.pick(D::BassCell, 0, &keyed)?)
        .copied()
        .unwrap_or("");
    let marks = cell.as_bytes();
    let starts: Vec<usize> = (0..marks.len())
        .filter(|k| marks.get(*k) == Some(&b'x'))
        .collect();
    let away = [(-1i32, 1u32), (1, 1), (2, 1), (3, 1), (-3, 1)];
    let one = *t.pick(D::BassAway, 0, &away)?;
    let other = *t.pick(D::BassAway, 1, &away)?;
    let mut riff = Vec::new();
    for (n, k) in starts.iter().enumerate() {
        let held = marks.iter().skip(k + 1).take_while(|m| **m == b'.').count() as u32;
        let last = n + 1 == starts.len();
        let off = match (k, n % 3) {
            (0 | 16, _) => 0,
            (26.., _) if last => -1,
            (26.., _) => other,
            (_, 1) => one,
            (_, 2) if *k > 16 => other,
            _ => 0,
        };
        let slide = (off != 0 && n % 4 == 1) || last;
        riff.push((*k as u32, held + 1, off, k % 8 == 0, slide));
    }
    Ok(riff)
}

/// How a build winds up into what it sets up (the liked build's four):
/// a snare roll tightening bar by bar; the chop looped in halves; the
/// kick's barrages growing over the break; less and less of it, then
/// silence, then the arrival.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Build {
    SnareRoll,
    Halving,
    Kicks,
    Slam,
}

impl Key for Build {
    fn key(self) -> u64 {
        match self {
            Build::SnareRoll => 1,
            Build::Halving => 2,
            Build::Kicks => 3,
            Build::Slam => 4,
        }
    }
}

/// A build's bar `left` bars before its last (`breakcore-a/src/edits.rs`
/// `build`, its rolls in strokes: a rise from 8 to 32 strokes a beat over
/// three and a half beats is 64 strokes, each 0.978 of the last); the cut
/// that ends a roll's or the kicks' last bar starts on sixteenth `gap`.
fn build_moves(kind: Build, left: i64, gap: u32) -> Vec<Mv> {
    let mv = |from: u32, to: u32, what: What| Mv {
        from,
        len: to.saturating_sub(from).max(1),
        what,
    };
    let rise = |strokes: u16, ratio: f32, fall: f32| What::Roll {
        strokes,
        ratio,
        fall,
    };
    let barrage = |from: u32, to: u32, step: i32| mv(from, to, What::Barrage { step });
    match (kind, left) {
        (Build::SnareRoll, 0) => vec![
            mv(0, gap, rise(64, 0.978, -12.0 / 64.0)),
            mv(gap, 16, What::Cut),
        ],
        (Build::SnareRoll, 1) => vec![mv(8, 16, rise(24, 0.970, 0.0))],
        (Build::SnareRoll, 2) => vec![mv(12, 16, rise(12, 0.940, 0.0))],
        (Build::SnareRoll, _) => vec![mv(
            14,
            16,
            What::Stutter {
                strokes: 4,
                fall: 0.0,
            },
        )],
        (Build::Halving, 0) => vec![
            mv(0, 8, What::Loop { len: 4, step: 1.0 }),
            mv(8, 12, What::Loop { len: 2, step: 1.0 }),
            mv(
                12,
                15,
                What::Stutter {
                    strokes: 12,
                    fall: -1.0,
                },
            ),
            mv(15, 16, What::Cut),
        ],
        (Build::Halving, 1) => vec![mv(0, 16, What::Loop { len: 8, step: 0.0 })],
        (Build::Halving, 2) => vec![mv(8, 16, What::Loop { len: 4, step: 0.0 })],
        (Build::Halving, _) => vec![mv(12, 16, What::Loop { len: 2, step: 0.0 })],
        (Build::Kicks, 0) => vec![barrage(0, gap, 1), mv(gap, 16, What::Cut)],
        (Build::Kicks, 1) => vec![barrage(4, 16, 1)],
        (Build::Kicks, 2) => vec![barrage(8, 16, -1)],
        (Build::Kicks, _) => vec![barrage(12, 16, 1)],
        // (Its silence a quarter of a bar, a published cut: cut from the
        // bar's start, three quarters with the room's fall read as a
        // dropout, 1.2 to 1.6 s, the morning check.)
        (Build::Slam, 0) => vec![mv(8, 12, What::Cut), mv(12, 16, What::Reverse)],
        (Build::Slam, 1) => vec![mv(8, 16, What::Cut)],
        (Build::Slam, 2) => vec![mv(12, 16, What::Cut)],
        (Build::Slam, _) => vec![mv(14, 16, What::Cut)],
    }
}

/// What moves on each return of a section (the owner's "each time"): a
/// loop a sixteenth shorter, a staircase a semitone higher, a crush a bit
/// deeper.
const AGAIN: Again = Again {
    shorter: 1,
    further: 1.0,
    deeper: 1.0,
};

/// Which break deck leads a hard section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeckOf {
    Lead,
    Other,
    Third,
}

/// How a hard section uses the hook tape (the liked build's): stabbed on
/// the chop's accents, its eighths chopped in the section's own order (of
/// the hook's bar, eight eighths named), or out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hook {
    Stabs,
    Chopped([u8; 8]),
    Out,
}

impl Key for Hook {
    fn key(self) -> u64 {
        match self {
            Hook::Stabs => 1,
            Hook::Chopped(o) => 2 + o.iter().fold(0u64, |h, x| h * 8 + u64::from(*x)),
            Hook::Out => 3,
        }
    }
}

/// The orders a chopped hook plays its bar's eighths in (the old app's
/// sheets: "eighths in the order [5, 6, 1, 2, 5, 6, 3, 3]").
const HOOK_ORDERS: [[u8; 8]; 4] = [
    [5, 6, 1, 2, 5, 6, 3, 3],
    [0, 1, 0, 1, 4, 5, 6, 7],
    [2, 3, 0, 1, 6, 7, 4, 5],
    [0, 0, 2, 2, 4, 4, 6, 7],
];

/// A build's moves wound down instead: loops falling a step each time
/// round, stutters falling.
fn unwound(moves: Vec<Mv>) -> Vec<Mv> {
    (moves.into_iter())
        .map(|m| Mv {
            what: match m.what {
                What::Loop { len, step } => What::Loop {
                    len,
                    step: -step.abs(),
                },
                What::Stutter { strokes, fall } => What::Stutter {
                    strokes,
                    fall: fall.abs().max(0.5),
                },
                w => w,
            },
            ..m
        })
        .collect()
}

/// How a return of the theme is played (the liked build's recasts):
/// plainly, the lead doubled at the octave, thinned to the lead and the
/// pad, or its first two bars round and round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recast {
    Plain,
    Octaves,
    Thin,
    LoopTwo,
}

impl Key for Recast {
    fn key(self) -> u64 {
        match self {
            Recast::Plain => 1,
            Recast::Octaves => 2,
            Recast::Thin => 3,
            Recast::LoopTwo => 4,
        }
    }
}

/// What follows the finale: the last hit (after a short outro, now and
/// then), nothing at all, the break looped down under the theme to the
/// hit, or the theme's cadence alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Hit,
    Cut,
    Loop,
    Cadence,
}

impl Key for Ending {
    fn key(self) -> u64 {
        match self {
            Ending::Hit => 1,
            Ending::Cut => 2,
            Ending::Loop => 3,
            Ending::Cadence => 4,
        }
    }
}

/// A form's rows: each section and its bars.
type Rows = Vec<(Sec, i64)>;

/// Where a section goes in before the finale (before a false end that
/// leads into it).
fn before_finale(rows: &[(Sec, i64)]) -> usize {
    let at = (rows.iter())
        .rposition(|r| r.0 == Sec::Finale)
        .unwrap_or(rows.len());
    match at.checked_sub(1).and_then(|k| rows.get(k)) {
        Some((Sec::FalseEnd, _)) => at - 1,
        _ => at,
    }
}

/// Where a section goes in before the finale and all that sets it up: a
/// false end, a build, a slam, a tease, a rise and its hole stay next to
/// what they lead into.
fn before_the_way_in(rows: &[(Sec, i64)]) -> usize {
    let mut at = before_finale(rows);
    let leads = |s: Sec| {
        matches!(
            s,
            Sec::Build | Sec::Slam | Sec::Tease | Sec::Rise | Sec::Hole | Sec::FalseEnd
        )
    };
    while at > 0 && at.checked_sub(1).and_then(|k| rows.get(k)).is_some_and(|r| leads(r.0)) {
        at -= 1;
    }
    at
}

/// A draw of the form's at `k`, in `world`: the world is in every draw of
/// the form, so one seed is not one form in every world.
fn here(world: World, k: i64) -> i64 {
    world.key() as i64 * 4096 + k
}

/// Each section's bars drawn, as records' are: a tease of 4, 8 or 12, a
/// build of 2, 4 or 8, a hard section of 8, 12, 16 or 24 (a third time
/// round, of 8 or 12), a breakdown of 4 to 16, a finale of 12 to 24; and
/// where the world is the kind to (its odd bars), a hard section a bar or
/// a few short or over, so what follows comes early or late. A section's
/// nominal length says which of its ranges it draws from.
///
/// The rows draw at `from` on: a cycle put in later draws at places of its
/// own, whatever the song already holds.
fn vary(
    t: &Takes<BcGroup>,
    world: World,
    rows: &mut [(Sec, i64)],
    from: i64,
) -> Result<(), Refused> {
    let hard = |s: Sec| s.heat().is_some();
    let mut seen: Vec<Sec> = Vec::new();
    for (k, row) in (from..).zip(rows.iter_mut()) {
        seen.push(row.0);
        let nth = seen.iter().filter(|s| **s == row.0).count();
        let odd = *t.pick(D::Odd, here(world, k), world.odd())?;
        let among: &[(i64, u32)] = match (row.0, row.1) {
            (Sec::Finale, 16..) => &[(12, 1), (16, 3), (20, 1), (24, 2)],
            (Sec::Finale, _) => &[(8, 2), (12, 1)],
            (s, 24..) if hard(s) => &[(12, 1), (16, 2), (24, 2)],
            (s, 16..) if hard(s) && nth >= 3 => &[(8, 2), (12, 1)],
            (s, 16..) if hard(s) => &[(8, 1), (12, 2), (16, 3), (24, 1)],
            (s, _) if hard(s) => &[(4, 1), (8, 3), (12, 1)],
            (Sec::Tease, _) => &[(4, 1), (8, 2), (12, 1)],
            (Sec::Build, _) => &[(2, 1), (4, 2), (8, 1)],
            (Sec::Breakdown, 16..) => &[(8, 1), (12, 1), (16, 2)],
            (Sec::Breakdown, _) => &[(4, 1), (8, 3), (12, 1)],
            (Sec::Mislead, 16..) => &[(8, 1), (12, 1), (16, 2)],
            (Sec::Mislead, _) => &[(8, 2), (12, 1)],
            (Sec::BassFirst | Sec::HookFirst, _) => &[(4, 1), (8, 2)],
            (Sec::Rise, _) => &[(2, 1), (4, 2)],
            (Sec::Outro, 16..) => &[(8, 1), (16, 1)],
            (Sec::FalseEnd, _) => &[(1, 1), (2, 1)],
            _ => continue,
        };
        let bars = *t.pick(D::Bars, here(world, k), among)?;
        row.1 = match row.0 {
            s if hard(s) && bars >= 12 => bars - odd,
            s if hard(s) => bars + odd,
            _ => bars,
        };
    }
    Ok(())
}

/// The song's form: its name and its rows. One of the archetypes fitted
/// to a length (`breakcore-a/src/form.rs` `rows`, with its numbers) and
/// played as the world plays its sections; or the world's own norm. Every
/// draw is the world's own ([`here`]); every section's bars are drawn
/// ([`vary`]); a song too short is given more before its finale
/// ([`MORE`]), never a longer finale.
fn form(
    t: &Takes<BcGroup>,
    world: World,
    bpm: u32,
    mayhem: f64,
    length: Length,
) -> Result<(&'static str, Rows, Option<u32>), Refused> {
    let total = |rows: &[(Sec, i64)]| rows.iter().map(|r| r.1).sum::<i64>();
    // (Every length the form is held to is written for the usual song, and
    // is as many times it as the song asked for is. They are written as
    // of a 200 s song whose forms come out round 170: the usual length.)
    let times = length.of_usual();
    let bars_of = |seconds: f64| (seconds * times * f64::from(bpm) / 240.0) as i64;
    // (A short song's sections may be halved down to four bars to fit it;
    // a long one may have as many more builds, teases and breakdowns.)
    let short = times < 1.0;
    let least = if short { 8 } else { 16 };
    let more_of = (times.ceil() as i32).max(1);
    let hard = |s: Sec| s.heat().is_some();
    let opening = *t.pick(D::Opening, 0, world.openings())?;
    // (The `j`th thing put in: one the song has not had, while there is
    // one.)
    let keyed: Vec<(usize, u32)> = (0..MORE.len()).map(|k| (k, 1)).collect();
    let more = |j: i64, had: &mut Vec<usize>| -> Result<&'static [(Sec, i64)], Refused> {
        let drawn = *t.pick(D::More, here(world, j), &keyed)?;
        let k = (0..MORE.len())
            .map(|step| (drawn + step) % MORE.len())
            .find(|k| !had.contains(k))
            .unwrap_or(drawn);
        had.push(k);
        Ok(MORE.get(k).copied().unwrap_or(&[]))
    };
    let mut had = Vec::new();
    // Each section as the world plays it: metal's build is a slam, witch
    // house's assault its half time.
    let as_played = |rows: &mut Rows| {
        for row in rows {
            *row = match (world, row.0) {
                (World::Metal, Sec::Build) => (Sec::Slam, row.1.min(4)),
                (World::Witch, Sec::Assault) => (Sec::Half, 8),
                _ => *row,
            };
        }
    };
    let mut forms: Vec<(usize, u32)> = (0..ARCHETYPES.len()).map(|k| (k, 1)).collect();
    forms.push((ARCHETYPES.len(), 2));
    let drawn = *t.pick(D::Form, here(world, 0), &forms)?;
    let Some((name, table)) = ARCHETYPES.get(drawn).copied() else {
        // The world's own norm, after its opening. What the song is short
        // of goes in before its finale and what leads into it, as other
        // things (now and then one more than it needs); a section that
        // would follow one of its own kind is left out.
        let mut rows: Vec<(Sec, i64)> = match opening {
            Opening::Mislead => vec![(Sec::Mislead, 8), (Sec::Tease, 8)],
            Opening::Cold => vec![(Sec::Pickup, 1)],
            Opening::Rise => vec![(Sec::Rise, 4), (Sec::Hole, 1)],
            Opening::BassFirst => vec![(Sec::BassFirst, 8)],
            Opening::HookFirst => vec![(Sec::HookFirst, 8)],
        };
        rows.extend(world.norm().iter().copied());
        vary(t, world, &mut rows, 0)?;
        as_played(&mut rows);
        let extra = i64::from(t.chance(D::Finale, here(world, 0), 0.3));
        let mut put = 0;
        for j in 0..8 * i64::from(more_of) {
            let enough = total(&rows) > bars_of(156.0);
            if enough && put >= extra {
                break;
            }
            let at = before_the_way_in(&rows);
            let before = at.checked_sub(1).and_then(|k| rows.get(k)).map(|r| r.0);
            let after = rows.get(at).map(|r| r.0);
            let mut cycle: Vec<(Sec, i64)> = more(j, &mut had)?.to_vec();
            if cycle.first().map(|r| r.0) == before {
                cycle.remove(0);
            }
            if cycle.last().map(|r| r.0) == after {
                cycle.pop();
            }
            // (A build left last would lead nowhere hard.)
            while cycle.last().is_some_and(|r| r.0 == Sec::Build) && !after.is_some_and(hard) {
                cycle.pop();
            }
            vary(t, world, &mut cycle, 64 * (j + 1))?;
            as_played(&mut cycle);
            // (One that would take the song past three and three quarter
            // minutes is passed over: the next may be shorter.)
            if total(&rows) + total(&cycle) + 10 > bars_of(225.0) {
                continue;
            }
            put += i64::from(enough);
            rows.splice(at..at, cycle);
        }
        while total(&rows) + 1 < bars_of(152.0) {
            let at = before_the_way_in(&rows);
            let before = at.checked_sub(1).and_then(|k| rows.get(k)).map(|r| r.0);
            let s = if before == Some(Sec::Switch) {
                Sec::Drop
            } else {
                Sec::Switch
            };
            rows.insert(at, (s, 8));
        }
        // (Too long for the song law, a long section before the finale
        // is halved.)
        while total(&rows) + 4 > bars_of(238.0) {
            let long = (rows.iter_mut().skip(1))
                .filter(|r| r.1 >= least.min(12) && r.0 != Sec::Finale)
                .last();
            let Some(long) = long else {
                break;
            };
            long.1 /= 2;
        }
        return Ok((world.norm_name(), rows, None));
    };
    let mut rows: Vec<(Sec, i64)> = table.to_vec();
    // A song that distrusts endings gets one more of them; a tame one
    // loses its false end, more often than not.
    if mayhem > 0.6
        && t.chance(D::FalseEnds, 0, mayhem - 0.3)
        && !rows.iter().any(|r| r.0 == Sec::FalseEnd)
    {
        let at = (rows.iter())
            .rposition(|r| r.0 == Sec::Finale)
            .unwrap_or(rows.len());
        rows.insert(at, (Sec::FalseEnd, 2));
    }
    if mayhem < 0.4 && t.chance(D::FalseEnds, 1, 0.6) {
        rows.retain(|r| r.0 != Sec::FalseEnd);
    }
    // (Its length drawn from 165 to 235 s: the old app's reached 285, the
    // song law's ceiling is 245.)
    let want = bars_of(t.range(D::Length, here(world, 0), 165.0, 235.0));
    for j in 0..6 * i64::from(more_of) {
        if total(&rows) + 20 >= want {
            break;
        }
        let at = before_finale(&rows);
        for (k, row) in more(j, &mut had)?.iter().enumerate() {
            rows.insert(at + k, *row);
        }
    }
    while total(&rows) > want + 24 {
        let long = (rows.iter_mut().skip(1))
            .filter(|r| r.1 >= 16 && r.0 != Sec::Finale)
            .last();
        let Some(long) = long else {
            break;
        };
        long.1 /= 2;
    }
    // (A song asked shorter than its archetype is loses what stands last
    // before its finale and what leads into it, a section at a time: it
    // keeps how it opens, its first hard section and its ending.)
    while short && total(&rows) > want + 8 {
        let at = before_finale(&rows);
        if at <= 3 {
            break;
        }
        rows.remove(at - 1);
    }
    // What is left out: a build that leads nowhere hard, more than two
    // builds, more than two teases or three breakdowns, a rise with no
    // hole after it or a hole with no rise before, a section after one of
    // its own kind (but a mislead), and the archetype's outro (the ending
    // decides what follows the finale).
    let mut kept: Vec<(Sec, i64)> = Vec::new();
    let (mut builds, mut teases, mut breakdowns) = (0, 0, 0);
    let after: Vec<Option<Sec>> = (1..=rows.len()).map(|k| rows.get(k).map(|r| r.0)).collect();
    for (row, next) in rows.into_iter().zip(after) {
        let over = match row.0 {
            Sec::Build => {
                builds += 1;
                builds > 2 * more_of || !next.is_some_and(hard)
            }
            Sec::Tease => {
                teases += 1;
                teases > 2 * more_of
            }
            Sec::Breakdown => {
                breakdowns += 1;
                breakdowns > 3 * more_of
            }
            Sec::Rise => next != Some(Sec::Hole),
            Sec::Hole => kept.last().map(|r| r.0) != Some(Sec::Rise),
            Sec::Outro => true,
            _ => false,
        };
        let twice = kept.last().map(|r| r.0) == Some(row.0) && row.0 != Sec::Mislead;
        if !(over || twice) {
            kept.push(row);
        }
    }
    // A song with no build is given one before the first hard section
    // after a breakdown.
    let quiet_then_hard = |w: &[(Sec, i64)]| matches!(w, [(Sec::Breakdown, _), (s, _)] if hard(*s));
    if builds == 0
        && let Some(k) = kept.windows(2).position(quiet_then_hard)
    {
        kept.insert(k + 1, (Sec::Build, 4));
    }
    // Lengths: each section's bars drawn; then each section as the world
    // plays it, so what follows fits the song it is.
    vary(t, world, &mut kept, 0)?;
    as_played(&mut kept);
    // Cut too short, it is given more before its finale (a hard section
    // where a cycle would leave it over); too long for the song law (245
    // s), its long sections are halved.
    while total(&kept) + 1 < bars_of(152.0) {
        let at = before_finale(&kept);
        let before = at.checked_sub(1).and_then(|k| kept.get(k)).map(|r| r.0);
        let s = if before == Some(Sec::Switch) {
            Sec::Drop
        } else {
            Sec::Switch
        };
        let bars = *t.pick(
            D::Bars,
            here(world, 1000 + kept.len() as i64),
            &[(8i64, 1), (12, 2), (16, 1)],
        )?;
        kept.insert(at, (s, bars));
    }
    while total(&kept) + 4 > bars_of(238.0) {
        let long = (kept.iter_mut().skip(1))
            .filter(|r| r.1 >= least && r.0 != Sec::Finale)
            .last();
        let Some(long) = long else {
            break;
        };
        long.1 /= 2;
    }
    // How it opens: an archetype that opens quietly opens as the world
    // does; one that opens hard is counted in by a pickup.
    match kept.first().map(|r| r.0) {
        Some(Sec::Mislead) => {
            let head: Vec<(Sec, i64)> = match opening {
                Opening::Mislead => vec![],
                Opening::Cold => vec![(Sec::Pickup, 1)],
                Opening::Rise => vec![(Sec::Rise, 4), (Sec::Hole, 1)],
                Opening::BassFirst => vec![(Sec::BassFirst, 8)],
                Opening::HookFirst => vec![(Sec::HookFirst, 8)],
            };
            if !head.is_empty() {
                kept.splice(0..1, head);
            }
        }
        Some(s) if hard(s) => kept.insert(0, (Sec::Pickup, 1)),
        _ => {}
    }
    // After the finale.
    let mut cut = None;
    let endings = [
        (Ending::Hit, 2),
        (Ending::Cut, 1),
        (Ending::Loop, 1),
        (Ending::Cadence, 1),
    ];
    match *t.pick(D::Ending, 0, &endings)? {
        Ending::Hit if t.chance(D::Ending, 1, 0.4) => {
            let outro = *t.pick(D::Ending, 2, &[(2i64, 1), (4, 1)])?;
            kept.extend([(Sec::Outro, outro), (Sec::End, 2)]);
        }
        Ending::Hit => kept.push((Sec::End, 2)),
        // (A dead stop on an off sixteenth of the finale's last bar.)
        Ending::Cut => cut = Some(*t.pick(D::Ending, 3, &[(11u32, 1), (14, 1)])?),
        Ending::Loop => kept.push((Sec::Unwind, 4)),
        Ending::Cadence => kept.push((Sec::Cadence, 2)),
    }
    Ok((name, kept, cut))
}

fn plan(
    t: &Takes<BcGroup>,
    h: &Harmony,
    world: World,
    mayhem: f64,
    length: Length,
) -> Result<Plan, Refused> {
    let (lo, hi) = world.tempo();
    let bpm = (lo + (t.unit(D::Tempo, 0) * f64::from(hi - lo + 1)).floor() as u32).min(hi);
    let tease = *t.pick(D::Tease, 0, &[(Tease::Filtered, 1), (Tease::Half, 1)])?;
    let (form_name, rows, cut) = form(t, world, bpm, mayhem, length)?;
    // (No hard section runs past 24 bars as one: a longer one is two, the
    // second a return of the first, which comes back changed.)
    let mut rows: Rows = (rows.into_iter())
        .flat_map(|(s, b)| match s.heat().is_some() && b > 24 {
            true => vec![(s, 16), (s, b - 16)],
            false => vec![(s, b)],
        })
        .collect();
    // A breath before 80 seconds: where no quiet section starts between bar
    // 16 and then, an eight-bar breakdown follows the first hard section
    // that runs past bar 16 (his songs breathe by a minute and a half; one
    // of ours ran 82 s hard).
    let by = (80.0 * f64::from(bpm) / 240.0) as i64;
    let mut at = 0;
    let mut breathes = false;
    let mut after = None;
    for (k, (s, b)) in rows.iter().enumerate() {
        if (16..by).contains(&at) && s.heat().is_none() && *s != Sec::Pickup {
            breathes = true;
        }
        if after.is_none() && s.heat().is_some() && at + b > 16 && at < by {
            after = Some(k + 1);
        }
        at += b;
    }
    if let (false, Some(k)) = (breathes, after) {
        rows.insert(k.min(rows.len()), (Sec::Breakdown, 8));
    }
    let plan: Vec<(Sec, Q)> = rows.iter().map(|(s, b)| (*s, Q::bars(*b))).collect();
    let secs = sections(&plan)?;
    let mut chords = Vec::new();
    for s in &secs {
        for i in 0..s.len()?.floor() {
            chords.push(h.chord(i));
        }
    }
    let modes = [
        (KickMode::Four, 1),
        (KickMode::Gallop, 1),
        (KickMode::Layer, 1),
    ];
    let machine = [
        (KickMode::Four, 2),
        (KickMode::Gallop, 1),
        (KickMode::Layer, 1),
    ];
    let kicks = [
        *t.pick(D::KickMode, 0, &modes)?,
        *t.pick(D::KickMode, 1, &machine)?,
        *t.pick(D::KickMode, 2, &modes)?,
        // (The finale hits hardest: never the sparse layered kick.)
        *t.pick(
            D::KickMode,
            3,
            &[(KickMode::Four, 2), (KickMode::Gallop, 1)],
        )?,
    ];
    let kick = *t.pick(D::KickSound, 0, world.kicks())?;
    Ok(Plan {
        bpm,
        form: form_name,
        cut,
        key: h.key,
        tease,
        secs,
        chords,
        kick,
        kicks,
    })
}

// ---- The parts --------------------------------------------------------------

/// A bar of a tape: from bar `at`, its ground, its plays.
fn phrase(at: Q, ground: Bar, plays: Vec<Play>) -> Cuts {
    Cuts {
        at,
        step: Q::sixteenths(1),
        ground,
        plays,
    }
}

fn play(step: u32, steps: u32, edits: Vec<Edit>) -> Play {
    Play { step, steps, edits }
}

/// The take straight, its bar `bar` (round its bars).
fn straight(bar: i64, bars: i64) -> Bar {
    let b = bar.rem_euclid(bars.max(1)) as usize;
    (b * 16..b * 16 + 16).collect()
}

/// Every step of a bar played at `v`.
fn at_velocity(v: f32) -> Vec<Play> {
    (0..16)
        .map(|s| play(s, 1, vec![Edit::Velocity(v)]))
        .collect()
}

/// Half a bar of the take (its `half`th, round its bars) at half speed, an
/// octave down: each slice held two steps.
fn halved(half: i64, bars: i64) -> (Bar, Vec<Play>) {
    let from = (half.rem_euclid(2 * bars.max(1)) * 8) as usize;
    let ground: Bar = (0..16).map(|i| from + i / 2).collect();
    let plays = (0..8)
        .map(|i| play(2 * i, 2, vec![Edit::Pitch(-12.0)]))
        .collect();
    (ground, plays)
}

/// A handover's bar of its own: the snare struck in sixteenths, then
/// thirty-seconds, rising (the rush), or the drummer's own last bar (the
/// fill).
fn own_bar(way: Way, snare: usize, bars: i64) -> (Bar, Vec<Play>) {
    let strike = |n| Edit::Strike {
        n,
        ratio: None,
        fall: -0.25,
    };
    match way {
        // (Doubling: eighths for half the bar, sixteenths for a beat, 32nds
        // into the line. Sixteenths for half a bar sat two beats between
        // 40 and 100 ms a stroke above 150 bpm: flutter.)
        Way::Rush => (
            vec![snare; 16],
            vec![
                play(0, 8, vec![strike(4)]),
                play(8, 4, vec![strike(4)]),
                play(12, 4, vec![strike(8)]),
            ],
        ),
        _ => (straight(bars - 1, bars), Vec::new()),
    }
}

/// A bar's plays silent but over `from..to` (where a move tears the break
/// into a bar that has none, or the other break plays a swap).
fn only(from: u32, to: u32) -> Vec<Play> {
    let mut plays = Vec::new();
    if from > 0 {
        plays.push(play(0, from, vec![Edit::Rest]));
    }
    if to < 16 {
        plays.push(play(to, 16 - to, vec![Edit::Rest]));
    }
    plays
}

fn boom(at: Q, len: Q, pitch: f32, vel: f64) -> Result<Placed<Sounding<Boom>>, Refused> {
    Ok(Placed {
        at,
        len,
        v: Sounding {
            hit: Boom { pitch },
            vel: Vel::new(vel)?,
            glide: None,
        },
    })
}

fn tone(
    at: Q,
    len: Q,
    pitch: i32,
    vel: f64,
    glide: Option<Glide>,
) -> Result<Placed<Sounding<Tone>>, Refused> {
    Pitch::new(pitch)?;
    Ok(Placed {
        at,
        len,
        v: Sounding {
            hit: Tone::at(pitch as f32),
            vel: Vel::new(vel)?,
            glide,
        },
    })
}

/// Sixteenth `s` of the bar from `at`.
fn sx(at: Q, s: u32) -> Result<Q, Refused> {
    at.plus(Q::sixteenths(i64::from(s)))
}

/// A move's span in the song.
fn span_of(at: Q, m: &Mv) -> Result<Span, Refused> {
    Span::new(sx(at, m.from)?, sx(at, m.to())?)
}

/// What the low end is written from.
struct Low<'a> {
    t: &'a Takes<BcGroup>,
    p: &'a Plan,
    h: &'a Harmony,
}

impl Low<'_> {
    /// The kick's bar `i` of a hard section (bar `bar` of the song) in
    /// mode `mode`: its figure, the two hits that end half a phrase, the
    /// ending of a phrase, all on the bar's bass note; then its answers to
    /// the bar's moves: silent under a stop or a cut, a barrage climbing
    /// the mode under a roll, the downbeat hit where the bar before
    /// stopped, cut or rolled into the bar line.
    fn kick_bar(
        &self,
        (mode, labels): (KickMode, &[Option<Mark>]),
        ground: &Bar,
        (at, bar, i): (Q, i64, i64),
        (moves, before): (&[Mv], &[Mv]),
        out: &mut Vec<Placed<Sounding<Boom>>>,
    ) -> Result<(), Refused> {
        let (t, p, h) = (self.t, self.p, self.h);
        let on = p.kick(h, bar, 0);
        // (Shapes of a beat the gallop takes, one a phrase.)
        let gallop: [&[u32]; 3] = [&[0, 3], &[0, 2, 3], &[0, 1, 3]];
        let mut hits: Vec<(u32, f64, f32)> = match mode {
            KickMode::Four => (0..4).map(|b| (b * 4, 0.95, on)).collect(),
            KickMode::Gallop => {
                let shape = gallop
                    .get((i / 4).rem_euclid(3) as usize)
                    .copied()
                    .unwrap_or(&[0]);
                (0..4u32)
                    .flat_map(|b| {
                        shape
                            .iter()
                            .map(move |s| (b * 4 + s, if *s == 0 { 0.95 } else { 0.7 }, on))
                    })
                    .collect()
            }
            KickMode::Layer => (0u32..)
                .zip(ground.iter())
                .filter(|(_, s)| labels.get(**s).copied().flatten() == Some(Mark::Kick))
                .map(|(k, _)| (k, if k % 4 == 0 { 0.9 } else { 0.72 }, on))
                .collect(),
        };
        match place(i) {
            Place::Ending => {
                let pairs = [(10u32, 14u32), (11, 14), (14, 15), (6, 14)];
                let keyed: Vec<(usize, u32)> = (0..pairs.len()).map(|x| (x, 1)).collect();
                let (a, b) = pairs
                    .get(*t.pick(D::KickEnding, bar, &keyed)?)
                    .copied()
                    .unwrap_or((10, 14));
                hits.extend([(a, 0.8, on), (b, 0.8, on)]);
            }
            // The end of a phrase: a run up the mode, a run down, an
            // octave leap, two late hits, or beat four left empty.
            Place::Close => match *t.pick(
                D::KickClose,
                bar,
                &[(0u8, 1), (1, 1), (2, 1), (3, 1), (4, 1)],
            )? {
                0 => hits.extend([
                    (13, 0.8, p.kick(h, bar, 1)),
                    (14, 0.8, p.kick(h, bar, 2)),
                    (15, 0.8, p.kick(h, bar, 4)),
                ]),
                1 => hits.extend([
                    (13, 0.8, p.kick(h, bar, 4)),
                    (14, 0.8, p.kick(h, bar, 2)),
                    (15, 0.8, p.kick(h, bar, 1)),
                ]),
                2 => hits.extend([(10, 0.8, on), (14, 0.8, p.kick(h, bar, 7))]),
                3 => hits.extend([(14, 0.8, on), (15, 0.8, on)]),
                _ => hits.retain(|x| x.0 < 12),
            },
            Place::First | Place::Inside => {}
        }
        let slammed = before
            .iter()
            .any(|m| m.to() == 16 && matches!(m.kind(), Kind::Stop | Kind::Cut | Kind::Roll));
        if i == 0 || slammed {
            hits.push((0, 1.0, on));
        }
        self.answer(at, bar, moves, hits, out)
    }

    /// The kick's answers to a bar's moves over `hits` (sixteenth,
    /// loudness, note): silent under a stop, a cut or a swap's cut, a run
    /// climbing the mode under a long roll; a barrage of sixteenths doubling
    /// over its last beat, a step of the mode each stroke.
    fn answer(
        &self,
        at: Q,
        bar: i64,
        moves: &[Mv],
        mut hits: Vec<(u32, f64, f32)>,
        out: &mut Vec<Placed<Sounding<Boom>>>,
    ) -> Result<(), Refused> {
        let (p, h) = (self.p, self.h);
        let mut barrage = Vec::new();
        for m in moves {
            match m.what {
                What::Stop { .. } | What::Cut => hits.retain(|x| x.0 < m.from || x.0 >= m.to()),
                What::Roll { .. } if m.len >= 4 => {
                    hits.retain(|x| x.0 < m.from || x.0 >= m.to());
                    for k in 0..m.len {
                        let climb = p.kick(h, bar, k as i32);
                        hits.push((m.from + k, (0.7 + 0.03 * f64::from(k)).min(1.0), climb));
                    }
                }
                What::Barrage { step } => {
                    hits.retain(|x| x.0 < m.from || x.0 >= m.to());
                    // (Doubled to 32nds no faster than 170 bpm: above it the
                    // hits' bodies ran into each other, a buzz.)
                    let double = m.len >= 8 && self.p.bpm <= 170;
                    let mut k = 0i32;
                    for s16 in m.from..m.to() {
                        let parts: &[i64] = if double && s16 + 4 >= m.to() {
                            &[0, 4]
                        } else {
                            &[0]
                        };
                        for late in parts {
                            let pitch = p.kick(h, bar, (step * k).clamp(-7, 7));
                            let loud = (0.7 + 0.03 * f64::from(k)).min(1.0);
                            let when = sx(at, s16)?.plus(Q::sixteenths(*late).over(Q::bars(8))?)?;
                            // (Each hit half its step: the barrage's kick is
                            // cut at its note's end.)
                            let len = if parts.len() > 1 {
                                Q::ratio::<1, 64>()
                            } else {
                                Q::ratio::<1, 32>()
                            };
                            barrage.push(boom(when, len, pitch, loud)?);
                            k += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        hits.sort_by_key(|x| x.0);
        hits.dedup_by_key(|x| x.0);
        for (s, v, pitch) in hits {
            let len = if s % 4 == 0 { 2 } else { 1 };
            out.push(boom(sx(at, s)?, Q::sixteenths(len), pitch, v)?);
        }
        out.extend(barrage);
        Ok(())
    }

    /// The sub's answers to the bar's moves: it stops with a cut; dives an
    /// octave with the tape; strikes the root on a gate's open sixteenths;
    /// under a stutter or a roll of three sixteenths or more it carries on,
    /// most often, or dives, drops out or goes up an octave.
    fn sub_answers(
        &self,
        at: Q,
        bar: i64,
        moves: &[Mv],
        sub: &mut Vec<Placed<Sounding<Tone>>>,
    ) -> Result<(), Refused> {
        let root = self.p.root(self.h, bar);
        for (k, m) in (0i64..).zip(moves) {
            let span = span_of(at, m)?;
            let dive = || -> Result<Placed<Sounding<Tone>>, Refused> {
                let g = Glide::new(0.0, -12.0, Q::ZERO, Q::BAR)?;
                tone(span.from(), span.len()?, root, 0.85, Some(g))
            };
            match m.kind() {
                Kind::Cut | Kind::Barrage => lane::punch(sub, span, false)?,
                Kind::Repitch => {
                    if let What::Repitch { by } = m.what
                        && by.abs() == 12.0
                    {
                        lane::punch(sub, span, false)?;
                        let to = fold(root + by as i32, 28) + if by > 0.0 { 12 } else { 0 };
                        sub.push(tone(span.from(), span.len()?, to, 0.8, None)?);
                    }
                }
                Kind::Stop => {
                    lane::punch(sub, span, false)?;
                    sub.push(dive()?);
                }
                Kind::Gate => {
                    if let What::Gate { mask, .. } = m.what {
                        lane::punch(sub, span, false)?;
                        for s in 0..m.len {
                            if (mask >> (2 * s)) & 1 == 1 {
                                let at = sx(at, m.from + s)?;
                                sub.push(tone(at, Q::sixteenths(1), root, 0.85, None)?);
                            }
                        }
                    }
                }
                Kind::Stutter | Kind::Roll if m.len >= 3 => {
                    let ways = [(0u8, 45u32), (1, 20), (2, 20), (3, 15)];
                    match *self.t.pick(D::Answer, bar * 8 + k, &ways)? {
                        1 => {
                            lane::punch(sub, span, false)?;
                            sub.push(dive()?);
                        }
                        2 => lane::punch(sub, span, false)?,
                        3 => {
                            lane::punch(sub, span, false)?;
                            let up = fold(root + 12, 28) + 12;
                            sub.push(tone(span.from(), span.len()?, up, 0.8, None)?);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        sub.sort_by_key(|n| n.at);
        Ok(())
    }
}

/// The hook's bar: the theme's first four bars cut as stabs on the chop's
/// drums of `on` (each a sixteenth of the theme where the chop strikes,
/// some an octave up), nothing between, and nothing where a move stops the
/// band.
fn stabs(
    t: &Takes<BcGroup>,
    (ground, labels, on): (&Bar, &[Option<Mark>], &[Mark]),
    (i, bar): (i64, i64),
    moves: &[Mv],
) -> Result<(Bar, Vec<Play>), Refused> {
    let hook = straight(i, 8);
    let mut plays = Vec::new();
    for (s, slice) in (0u32..).zip(ground.iter()) {
        let struck = labels
            .get(*slice)
            .copied()
            .flatten()
            .is_some_and(|m| on.contains(&m));
        let stopped = moves
            .iter()
            .any(|m| m.kind().stops() && s >= m.from && s < m.to());
        let edits = if struck && !stopped {
            let up = t.chance(D::Stab, bar * 16 + i64::from(s), 0.25);
            if up {
                vec![Edit::Pitch(12.0)]
            } else {
                Vec::new()
            }
        } else {
            vec![Edit::Rest]
        };
        plays.push(play(s, 1, edits));
    }
    Ok((hook, plays))
}

impl Kind {
    /// Whether the band stops with it.
    fn stops(self) -> bool {
        matches!(self, Kind::Stop | Kind::Cut)
    }

    /// Whether it strikes the drums again and again.
    fn retriggers(self) -> bool {
        matches!(
            self,
            Kind::Stutter | Kind::Roll | Kind::Threes | Kind::Loop | Kind::Smear
        )
    }
}

/// A bar's rests where none of `moves` plays.
fn gaps(moves: &[Mv]) -> Vec<Play> {
    let mut sorted = moves.to_vec();
    sorted.sort_by_key(|m| m.from);
    let mut out = Vec::new();
    let mut s = 0;
    for m in &sorted {
        if m.from > s {
            out.push(play(s, m.from - s, vec![Edit::Rest]));
        }
        s = s.max(m.to());
    }
    if s < 16 {
        out.push(play(s, 16 - s, vec![Edit::Rest]));
    }
    out
}

/// The steps of the moves `which` picks: (from, steps).
fn held(moves: &[Mv], which: impl Fn(Kind) -> bool) -> Vec<(u32, u32)> {
    (moves.iter())
        .filter(|m| which(m.kind()))
        .map(|m| (m.from, m.len))
        .collect()
}

/// Each section's first bar.
fn starts(secs: &[Section<Sec>]) -> Vec<i64> {
    secs.iter().map(|s| s.span.from().floor()).collect()
}

/// A phrase silent from step `from` to its bar's end (its plays before
/// there kept, cut off at it).
fn rest_from(c: &mut Cuts, from: u32) {
    c.plays.retain(|pl| pl.step < from);
    for pl in &mut c.plays {
        pl.steps = pl.steps.min(from - pl.step);
    }
    if from < 16 {
        c.plays.push(play(from, 16 - from, vec![Edit::Rest]));
    }
}

/// A phrase that plays as it was up to step `from`, and from there
/// `ground` and its `plays` (those that start there or after).
fn spliced(c: &mut Cuts, from: u32, ground: Bar, plays: Vec<Play>) {
    c.plays.retain(|pl| pl.step < from);
    for pl in &mut c.plays {
        pl.steps = pl.steps.min(from - pl.step);
    }
    for (k, slice) in ground.into_iter().enumerate().skip(from as usize) {
        if let Some(own) = c.ground.get_mut(k) {
            *own = slice;
        }
    }
    c.plays
        .extend(plays.into_iter().filter(|pl| pl.step >= from));
}

/// A reverse's span read from the deck's snare on (`breakcore-a`'s
/// reverse: a snare or a crash backwards, so its attack lands on the next
/// beat; a sparse groove's own slices there may hold nothing).
fn snared(ground: &mut Bar, m: &Mv, snare: usize, slices: usize) {
    if m.what != What::Reverse {
        return;
    }
    for (j, step) in (m.from..m.to()).enumerate() {
        if let Some(slot) = ground.get_mut(step as usize) {
            *slot = (snare + j) % slices.max(1);
        }
    }
}

/// A phrase playing `ground`'s slices and `plays` over its steps
/// `from..to`, and as it was elsewhere (a play across either edge cut at
/// it).
fn overlay(c: &mut Cuts, (from, to): (u32, u32), ground: &Bar, plays: Vec<Play>) {
    let mut kept = Vec::new();
    for pl in c.plays.drain(..) {
        let end = pl.step + pl.steps;
        if end <= from || pl.step >= to {
            kept.push(pl);
            continue;
        }
        if pl.step < from {
            kept.push(Play {
                steps: from - pl.step,
                ..pl.clone()
            });
        }
        if end > to {
            kept.push(Play {
                step: to,
                steps: end - to,
                ..pl
            });
        }
    }
    c.plays = kept;
    for k in from..to {
        if let (Some(slot), Some(slice)) = (c.ground.get_mut(k as usize), ground.get(k as usize)) {
            *slot = *slice;
        }
    }
    c.plays.extend(plays);
}

/// What a quiet section's bar may be given (`breakcore-a/src/edits.rs`
/// `quiet`): little. The break bursting into a long mislead's sixth bar;
/// a roll into the bar line or a burst over its second half against a
/// breakdown's odd bars; a reverse closing a fourth bar of a tease or an
/// outro, most of them, an eighth to a dotted quarter long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuietMove {
    Burst(u32),
    Roll,
    /// So many sixteenths, into the bar line.
    Reverse(u32),
}

impl Key for QuietMove {
    fn key(self) -> u64 {
        match self {
            QuietMove::Burst(from) => 10 + u64::from(from),
            QuietMove::Roll => 1,
            QuietMove::Reverse(len) => 100 + u64::from(len),
        }
    }
}

/// A bar's plays at `v`, silent over `rests` (spans that do not overlap).
fn muted(rests: &[(u32, u32)], v: f32) -> Vec<Play> {
    let mut plays = Vec::new();
    let mut s = 0;
    while s < 16 {
        match rests.iter().find(|r| r.0 == s) {
            Some((from, len)) => {
                plays.push(play(*from, *len, vec![Edit::Rest]));
                s += (*len).max(1);
            }
            None => {
                plays.push(play(s, 1, vec![Edit::Velocity(v)]));
                s += 1;
            }
        }
    }
    plays
}

/// `line` at `v` from `at`, stepping there over `edge` from what it held.
fn step(line: &mut Line, at: Q, v: f32, edge: Q) -> Result<(), Refused> {
    match line.points().last().copied() {
        None => line.to(at, v),
        Some((t, _)) if t == at => line.reach(at, v, edge),
        Some((_, was)) if was.to_bits() == v.to_bits() => Ok(()),
        Some((_, was)) => {
            line.to(at, was)?;
            line.to(at.plus(edge)?, v)
        }
    }
}

/// Every bar of a section, its number in the song and its start.
fn bars_of(s: &Section<Sec>) -> Result<Vec<(i64, Q)>, Refused> {
    let from = s.span.from().floor();
    let n = s.len()?.floor();
    (0..n).map(|i| Ok((from + i, Q::bars(from + i)))).collect()
}

/// Spans joined where they overlap or come within `gap` of each other.
fn joined(mut spans: Vec<Span>, gap: Q) -> Result<Vec<Span>, Refused> {
    spans.sort_by_key(|s| s.from());
    let mut out: Vec<Span> = Vec::new();
    for s in spans {
        match out.last_mut() {
            Some(last) if s.from() <= last.to().plus(gap)? => {
                *last = Span::new(last.from(), last.to().max(s.to()))?;
            }
            _ => out.push(s),
        }
    }
    Ok(out)
}

/// What every part of the song is written into.
#[derive(Default)]
struct Parts {
    lead: Vec<Cuts>,
    other: Vec<Cuts>,
    third: Vec<Cuts>,
    theme_lead: Vec<Cuts>,
    theme_octave: Vec<Cuts>,
    theme_band: Vec<Cuts>,
    theme_pad: Vec<Cuts>,
    hook: Vec<Cuts>,
    kick: Vec<Placed<Sounding<Boom>>>,
    sub: Vec<Placed<Sounding<Tone>>>,
    pad: Vec<Placed<Swelled>>,
    rise: Vec<Placed<Sounding<Sweep>>>,
    cues: Vec<Cue>,
    /// Where everything is silent.
    quiet: Vec<Span>,
    /// Where the break decks are crushed: to so many bits, held so many
    /// samples.
    crush: Vec<(Span, f32, f32)>,
    lead_lp: Line,
    hook_lp: Line,
}

impl Parts {
    /// Bar `i` of the theme from `at` as `recast` plays it, the lead's
    /// plays `lead` (the octave's too), the band's and the pad's `band`.
    fn theme(&mut self, recast: Recast, (at, i): (Q, i64), lead: Vec<Play>, band: Vec<Play>) {
        let bar = match recast {
            Recast::LoopTwo => i.rem_euclid(2),
            _ => i,
        };
        let g = straight(bar, 8);
        if recast == Recast::Octaves {
            self.theme_octave.push(phrase(at, g.clone(), lead.clone()));
        }
        if recast != Recast::Thin {
            self.theme_band.push(phrase(at, g.clone(), band.clone()));
        }
        self.theme_pad.push(phrase(at, g.clone(), band));
        self.theme_lead.push(phrase(at, g, lead));
    }

    fn rise(&mut self, at: Q, len: Q, sweep: Sweep, v: f64) -> Result<(), Refused> {
        self.rise.push(Placed {
            at,
            len,
            v: Sounding {
                hit: sweep,
                vel: Vel::new(v)?,
                glide: None,
            },
        });
        Ok(())
    }
}

/// The song: the contrast's harmony and theme recorded; the breaks
/// performed and taped, the chops cut from them, the moves made on them and
/// published; the form; the hook cut from the theme; and the kick, the sub,
/// the pad and the riser on the harmony and the arrivals, answering the
/// moves.
pub fn breakcore(t: &Takes<BcGroup>, set: &BcSettings) -> Result<Score<BcGroup>, Refused> {
    use BcGroup::{Breaks, Contrast, Edits, Form};
    let whole = BcGroup::World;
    let world = match set.world {
        Some(w) => w,
        None => *t.pick(D::World, 0, &World::ALL.map(|w| (w, 1)))?,
    };
    let band = world.band();
    // (Metal's contrast is another writer's: the thall writer's riff, of
    // its own takes drawn from this song's contrast take.)
    let riff = if world == World::Metal {
        let takes = Takes::of(seed::mix(t.seed, u64::from(t.take(Contrast))));
        Some(crate::thall::published(
            &takes,
            &crate::thall::ThallSettings::default(),
        )?)
    } else {
        None
    };
    let h = match &riff {
        Some(r) => contrast::drone(r.key),
        None if world == World::Gaze => contrast::gaze_harmony(t)?,
        None if world == World::War => contrast::war_harmony(t)?,
        None => contrast::harmony(t, band)?,
    };
    let mut p = plan(t, &h, world, set.mayhem.get(), set.length)?;
    let lf = match set.lead.family() {
        Some(f) => f,
        None => *t.pick(D::Lead, 0, world.leads())?,
    };
    let others: Vec<(Family, u32)> = (world.others().iter())
        .copied()
        .filter(|x| x.0 != lf)
        .collect();
    let of = *t.pick(D::Other, 0, &others)?;
    let lead = performed(t, lf, world, p.bpm)?;
    let other = performed(t, of, world, p.bpm)?;
    let theme = match &riff {
        Some(r) => contrast::riffed(r)?,
        None if world == World::Gaze => contrast::gaze(&h)?,
        None if world == World::War => contrast::war(&h)?,
        None => contrast::theme(t, &h, band)?,
    };
    // (Where the riff falls in each of its bars: what a slam hits on.)
    let accents: Vec<(Q, f32)> = (theme.lead.placed().into_iter())
        .filter(|(_, _, v)| *v >= 0.9)
        .map(|(at, _, v)| (at, v))
        .collect();
    let first = chop(t, &lead, 1, None)?;
    let second = chop(t, &lead, 2, Some(first.origin))?;
    let switch = chop(t, &other, 3, None)?;
    // A third break in nearly half the songs (the liked build's 45 in a
    // hundred), of the world's other families: it leads the assault and
    // every second switch.
    let rest: Vec<(Family, u32)> = (world.others().iter())
        .copied()
        .filter(|x| x.0 != lf && x.0 != of)
        .collect();
    let third_family = match t.chance(D::Third, 0, 0.45) && !rest.is_empty() {
        true => Some(*t.pick(D::Third, 1, &rest)?),
        false => None,
    };
    let third = match third_family {
        Some(f) => Some(performed(t, f, world, p.bpm)?),
        None => None,
    };
    let third_chop = match &third {
        Some(b) => Some(chop(t, b, 5, None)?),
        None => None,
    };
    // (What each drummer's body did, to be said with what was drawn.)
    let bodies = [
        lead.body.clone(),
        other.body.clone(),
        third.as_ref().map_or("none".to_string(), |b| b.body.clone()),
    ];
    let (lead_bars, other_bars) = (lead.family.length() as i64, other.family.length() as i64);
    let struck = |b: &Break, mark: Mark| {
        Cutter {
            t,
            labels: &b.labels,
            bars: b.family.length(),
            origin: 0,
            salt: 0,
        }
        .source(mark, 7)
    };
    let (lead_snare, other_snare) = (struck(&lead, Mark::Snare)?, struck(&other, Mark::Snare)?);
    let third_snare = match &third {
        Some(b) => struck(b, Mark::Snare)?,
        None => 0,
    };
    let lead_kick = struck(&lead, Mark::Kick)?;
    let hand = hand(t, world)?;
    // What each section's last bar does to hand over to what follows,
    // none twice in a song while another of its ways is left (the one
    // used longest ago when all are spent).
    // (Into a kind of section it has handed into before, the same way
    // again, come round once more: a handover remembered.)
    let mut used: Vec<Way> = Vec::new();
    let mut handovers: Vec<Option<Way>> = Vec::new();
    let mut into: Vec<(Sec, Way)> = Vec::new();
    let mut agains: Vec<u32> = Vec::new();
    for (k, s) in (0i64..).zip(p.secs.iter()) {
        let next = p.secs.get(k as usize + 1).map(|x| x.kind);
        let before = next.and_then(|nx| into.iter().rev().find(|x| x.0 == nx).map(|x| x.1));
        let own = matches!(
            s.kind,
            Sec::Pickup
                | Sec::Hole
                | Sec::Build
                | Sec::FalseEnd
                | Sec::Rise
                | Sec::End
                | Sec::Slam
                | Sec::Unwind
                | Sec::Cadence
        );
        let way = match next {
            Some(nx) if !own && !(s.kind == Sec::Outro && nx == Sec::End) => {
                let ways = ways(s.kind, nx);
                let fresh: Vec<(Way, u32)> = (ways.iter())
                    .filter(|w| !used.contains(w))
                    .map(|w| (*w, 1))
                    .collect();
                let way = match before.filter(|w| ways.contains(w)) {
                    Some(w) => Some(w),
                    None if fresh.is_empty() => used.iter().find(|w| ways.contains(w)).copied(),
                    None => Some(*t.pick(D::Way, k, &fresh)?),
                };
                if let Some(w) = way {
                    used.retain(|x| *x != w);
                    used.push(w);
                }
                way
            }
            _ => None,
        };
        let n = match (next, way) {
            (Some(nx), Some(w)) => {
                let n = into.iter().filter(|x| x.0 == nx && x.1 == w).count() as u32;
                into.push((nx, w));
                n
            }
            _ => 0,
        };
        agains.push(n);
        handovers.push(way);
    }
    let handed_again = |k: usize| agains.get(k).copied().unwrap_or(0);
    let editor = Editor {
        t,
        hand: &hand,
        mayhem: set.mayhem.get(),
        density: set.density.get(),
        bounds: Bounds::at(f64::from(p.bpm)),
    };

    let mut cells = Cells::draw(t, &editor)?;
    // The song's nest, or none, dealt by a Weyl walk over the seeds (the
    // panel's deal: drawn at random, one nest clumped into five songs of
    // forty): each drawable form in about seven songs of a hundred, four
    // in ten or more with none. A redraw of the edits deals again.
    let nest: Option<Nest> = {
        let bpm = f64::from(p.bpm);
        let able: Vec<Nest> = NESTS.into_iter().filter(|n| n.act(bpm).is_some()).collect();
        let phi = 0.618_033_988_749_894_9;
        let walk = t.seed as f64 * phi + f64::from(t.take(BcGroup::Edits)) * phi * phi;
        let x = walk.fract();
        let each = 0.07;
        match x < (each * able.len() as f64).min(0.6) {
            true => able.get((x / each) as usize).copied(),
            false => None,
        }
    };
    let mut hard_seen = 0usize;
    let mut nest_said: Vec<String> = Vec::new();
    // The same act at section scale, and no further (8 of the panel's 9
    // found song scale unheard): the falling fragments. One hard section of
    // sixteen bars (the second such, not the finale, not the last) plays
    // its chop in laps of four bars, each keeping half the one before: four
    // bars, two twice, one four times, half bars. Dealt by the nest's Weyl
    // walk shifted, to about one song in five and only songs with no nest
    // (a walk of the plastic ratio dealt it to every fourth seed).
    let falls: Option<usize> = {
        let phi = 0.618_033_988_749_894_9;
        let walk =
            (t.seed as f64 * phi + f64::from(t.take(BcGroup::Edits)) * phi * phi + 0.63).fract();
        let sixteen: Vec<usize> = (p.secs.iter().enumerate())
            .filter(|(k, s)| {
                matches!(s.kind, Sec::Drop | Sec::Switch | Sec::Assault)
                    && k + 1 < p.secs.len()
                    && s.span.len().is_ok_and(|l| l.floor() == 16)
            })
            .map(|(k, _)| k)
            .collect();
        match walk < 0.2 && set.newest {
            true => sixteen.get(1).or(sixteen.first()).copied(),
            false => None,
        }
    };
    let fall = Act {
        from: 0,
        len: 16,
        op: act::Op::Repeat,
        each: Some(Each {
            keep: 0.5,
            ..Each::laps(4, 0, 0.0)
        }),
        inside: None,
    };
    let mut cell_said: Vec<String> = Vec::new();
    let mut w = Parts::default();
    let mut marked = Vec::new();
    // (The breaks' top rolled off from 7.5 kHz: played up a record's
    // speed, their air is brittle, and his exports fall away above it.)
    let open = world.open();
    let edge = Q::ratio::<1, 512>();
    let end = p.secs.last().map_or(Q::ZERO, |s| s.span.to());
    let [drop_kick, switch_kick, assault_kick, finale_kick] = p.kicks;
    let mut before: Vec<Mv> = Vec::new();
    let mut quiets: Vec<String> = Vec::new();
    // Where the theme fights the break (the liked build's rule): in a
    // melodic song every drop and the finale; else one hard section drawn
    // from the song's own (never its first or its last), and the finale
    // seven times in ten; metal's riff under every one.
    let hard: Vec<usize> = (p.secs.iter().enumerate())
        .filter(|(_, s)| s.kind.heat().is_some())
        .map(|(k, _)| k)
        .collect();
    let later: Vec<(usize, u32)> = (hard.get(1..hard.len().saturating_sub(1)))
        .unwrap_or(&[])
        .iter()
        .map(|k| (*k, 1))
        .collect();
    let drawn = match later.is_empty() {
        true => None,
        false => Some(*t.pick(D::Fights, 0, &later)?),
    };
    let melodic = matches!(world, World::Melodic | World::Lolicore | World::Raggacore);
    // (The finale always: a climax with no theme was the second ears
    // review's "finale with no theme".)
    let finale_fights = true;
    let fights: Vec<bool> = (p.secs.iter().enumerate())
        .map(|(k, s)| {
            s.kind.heat().is_some()
                && (world.under()
                    || Some(k) == drawn
                    || (melodic && s.kind == Sec::Drop)
                    || (s.kind == Sec::Finale && finale_fights))
        })
        .collect();
    // Which deck leads each hard section: the third, where the song has
    // one, the assault and every second switch.
    let mut switches = 0;
    let decks: Vec<DeckOf> = (p.secs.iter())
        .map(|s| {
            let even = s.kind == Sec::Switch && {
                switches += 1;
                switches % 2 == 0
            };
            match (s.kind, third.is_some()) {
                (Sec::Assault, true) => DeckOf::Third,
                (Sec::Switch, true) if even => DeckOf::Third,
                (Sec::Switch, _) => DeckOf::Other,
                _ => DeckOf::Lead,
            }
        })
        .collect();
    // Each hard section that plays a chop heard before plays it come back
    // (the finale is the first chop's return): one thing more each time.
    let mut heard = [0u32; 4];
    let mut returns: Vec<(Option<Chop>, u32)> = Vec::new();
    for (s, deck) in p.secs.iter().zip(&decks) {
        let which = match (s.kind, deck, &third, &third_chop) {
            (Sec::Assault | Sec::Switch, DeckOf::Third, Some(b), Some(c)) => Some((3usize, c, b)),
            (Sec::Drop | Sec::Finale, _, _, _) => Some((0usize, &first, &lead)),
            (Sec::Assault, _, _, _) => Some((1, &second, &lead)),
            (Sec::Switch, _, _, _) => Some((2, &switch, &other)),
            _ => None,
        };
        returns.push(match which {
            Some((slot, chop, b)) => {
                let nth = heard.get(slot).copied().unwrap_or(0);
                if let Some(h) = heard.get_mut(slot) {
                    *h += 1;
                }
                match nth {
                    0 => (None, 0),
                    n => (Some(again(t, b, chop, n)?), n),
                }
            }
            None => (None, 0),
        });
    }
    // How each hard section uses the hook: the drop chopped or stabbed, the
    // switch stabbed, chopped or out, the assault chopped or stabbed, the
    // finale stabbed or chopped; a chopped section's order drawn.
    let mut hooks = Vec::new();
    for (k, s) in (0i64..).zip(p.secs.iter()) {
        let keyed: Vec<(usize, u32)> = (0..HOOK_ORDERS.len()).map(|x| (x, 1)).collect();
        let order = HOOK_ORDERS
            .get(*t.pick(D::Hooks, 100 + k, &keyed)?)
            .copied()
            .unwrap_or([0, 1, 2, 3, 4, 5, 6, 7]);
        let chopped = Hook::Chopped(order);
        let ways: &[(Hook, u32)] = match s.kind {
            Sec::Drop => &[(chopped, 2), (Hook::Stabs, 1)],
            Sec::Switch => &[(Hook::Stabs, 2), (chopped, 1), (Hook::Out, 1)],
            Sec::Assault => &[(chopped, 1), (Hook::Stabs, 1)],
            Sec::Finale => &[(Hook::Stabs, 2), (chopped, 1)],
            _ => &[],
        };
        hooks.push(match ways.is_empty() {
            true => Hook::Out,
            false => *t.pick(D::Hooks, k, ways)?,
        });
    }
    // Each build made another way: the song's own order of the four, each
    // build the next.
    let mut left = vec![
        (Build::SnareRoll, 1),
        (Build::Halving, 1),
        (Build::Kicks, 1),
        (Build::Slam, 1),
    ];
    let mut build_order = Vec::new();
    for j in 0..4 {
        let b = *t.pick(D::Builds, j, &left)?;
        left.retain(|x| x.0 != b);
        build_order.push(b);
    }
    let mut nth_build = 0usize;
    let builds: Vec<Option<Build>> = (p.secs.iter())
        .map(|s| {
            (s.kind == Sec::Build).then(|| {
                let b = build_order
                    .get(nth_build % 4)
                    .copied()
                    .unwrap_or(Build::SnareRoll);
                nth_build += 1;
                b
            })
        })
        .collect();
    // What the liked build does to whole hard sections: in a dark song (and
    // war metal's) one later hard section has its break crushed throughout
    // (5 bits, held 6 samples); a drop's bass holds the tonic under the
    // moving chords three times in ten, a switch's four, an assault's six;
    // an assault under 190 bpm plays its chop doubled half the time (its
    // bar's figure twice in each bar), and half the time has the other
    // deck's hats laid under it.
    let later: Vec<(usize, u32)> = (hard.get(1..).unwrap_or(&[]).iter())
        .map(|k| (*k, 1))
        .collect();
    let crushed_at =
        match matches!(world, World::Dark | World::War | World::Metal) && !later.is_empty() {
            true => Some(*t.pick(D::Treat, 0, &later)?),
            false => None,
        };
    // How many times each section's kind came before it: its return.
    let round: Vec<u32> = (p.secs.iter().enumerate())
        .map(|(k, s)| p.secs.iter().take(k).filter(|x| x.kind == s.kind).count() as u32)
        .collect();
    let bounds = Bounds::at(f64::from(p.bpm));
    // (A section crushed throughout comes round again crushed deeper: each
    // later section of its kind, a bit more each time.)
    let crushed_again = |k: usize| -> Option<u32> {
        let c = crushed_at?;
        let kind = p.secs.get(c)?.kind;
        let s = p.secs.get(k)?;
        if k < c || s.kind != kind {
            return None;
        }
        Some(round.get(k)?.saturating_sub(*round.get(c)?))
    };
    // How many slams came before each section.
    let mut slams = 0;
    let slams_before: Vec<usize> = (p.secs.iter())
        .map(|s| {
            let n = slams;
            slams += usize::from(s.kind == Sec::Slam);
            n
        })
        .collect();
    let mut pedals = Vec::new();
    let mut doubled = Vec::new();
    let mut layered = Vec::new();
    for (k, s) in (0i64..).zip(p.secs.iter()) {
        let pedal = match s.kind {
            Sec::Drop => 0.3,
            Sec::Switch => 0.4,
            Sec::Assault => 0.6,
            _ => 0.0,
        };
        pedals.push(t.chance(D::Treat, 10 + k, pedal));
        let assault = s.kind == Sec::Assault;
        doubled.push(assault && p.bpm < 190 && t.chance(D::Treat, 1000 + k, 0.5));
        layered.push(assault && t.chance(D::Treat, 2000 + k, 0.5));
    }
    // The bass: the song's own riff, and in each hard section what it
    // plays (a drop or a switch its riff or under the kicks, the assault
    // locked to the kick or its riff, the finale its riff or locked);
    // metal's low end is the riff's own bass, the 808 only answering.
    let riff = bass_riff(t)?;
    let mut lines = Vec::new();
    for (k, s) in (0i64..).zip(p.secs.iter()) {
        let pair = match s.kind {
            Sec::Drop | Sec::Switch => Some((BassLine::Riff, BassLine::Follow)),
            Sec::Assault => Some((BassLine::Locked, BassLine::Riff)),
            Sec::Finale => Some((BassLine::Riff, BassLine::Locked)),
            _ => None,
        };
        // (Witch house's 808 holds and glides: never under the break's
        // kicks, where a trap break's few left it coming and going.)
        let line = match (world, pair) {
            (World::Metal | World::Gaze | World::War, _) | (_, None) => BassLine::Sub,
            (World::Witch, Some((a, BassLine::Follow))) => {
                *t.pick(D::BassLine, k, &[(a, 1), (BassLine::Sub, 1)])?
            }
            (_, Some((a, b))) => *t.pick(D::BassLine, k, &[(a, 1), (b, 1)])?,
        };
        lines.push(line);
    }
    // Each return of the theme recast another way: its first statement
    // plain, then the song's own order of the recasts, round.
    let mut left = vec![
        (Recast::Octaves, 1),
        (Recast::Thin, 1),
        (Recast::LoopTwo, 1),
        (Recast::Plain, 1),
    ];
    let mut order = Vec::new();
    for j in 0..4 {
        let r = *t.pick(D::Recast, j, &left)?;
        left.retain(|x| x.0 != r);
        order.push(r);
    }
    // (With the newest mechanism, a statement of the theme is heard as it
    // was written twice, then turned by one of the cells' operations more
    // each time, in their order: fragment, retrograde, displace, and the
    // octave stem for a sequence. Before it, each return recast another
    // way, round.)
    let mut nth = 0usize;
    let mut turns: Vec<(Turn, usize)> = Vec::new();
    // (How each kind of section has stated the theme so far: a return is
    // not its first again.)
    let mut stated: Vec<(Sec, Recast, Turn)> = Vec::new();
    let recasts: Vec<Recast> = (p.secs.iter().zip(&fights))
        .map(|(s, fight)| {
            let plays = *fight
                || matches!(
                    s.kind,
                    Sec::Mislead | Sec::Breakdown | Sec::Outro | Sec::Slam
                );
            if !plays {
                turns.push((Turn::default(), 0));
                return Recast::Plain;
            }
            nth += 1;
            // (Past its sixth statement a new round begins at one
            // operation: held at all four it was a tic, war 1 playing the
            // same turned theme seven times.)
            let devs = match nth {
                0..=2 => 0,
                n => (n - 3) % cells.order.len().max(1) + 1,
            };
            let ops = cells.order.get(..devs).unwrap_or(&[]);
            let turn = Turn {
                fragment: ops.contains(&CellOp::Fragment),
                retrograde: ops.contains(&CellOp::Retrograde),
                ahead: if ops.contains(&CellOp::Displace) {
                    4
                } else {
                    0
                },
            };
            let r = match (set.newest, nth) {
                // (The finale states it as it was written, the octave
                // over it where it has one: the return home, after its
                // developments.)
                (true, _) if s.kind == Sec::Finale => {
                    turns.push((Turn::default(), 0));
                    Recast::Octaves
                }
                (true, _) => {
                    turns.push((turn, devs));
                    match ops.contains(&CellOp::Sequence) {
                        true => Recast::Octaves,
                        false => Recast::Plain,
                    }
                }
                (false, 1) => {
                    turns.push((Turn::default(), 0));
                    Recast::Plain
                }
                (false, n) => {
                    turns.push((Turn::default(), 0));
                    order.get((n - 2) % 4).copied().unwrap_or(Recast::Plain)
                }
            };
            // (Thinned to the lead and a pad it has not, the band would go,
            // and with it the bass guitar and the line: plain instead; so
            // an octave it has not.)
            let can = |r: Recast| match r {
                Recast::Thin => theme.pad.is_some(),
                Recast::Octaves => theme.octave.is_some(),
                _ => true,
            };
            let r = if can(r) { r } else { Recast::Plain };
            // A return of a kind of section that would state the theme as
            // an earlier one of its kind did is recast: the next of the
            // song's own order of the recasts that none of its kind has
            // had (all had: as it came).
            // (Not its first two bars round and round where it is turned
            // too: a turned theme is read by its own bars.)
            let turn = turns.last().map_or(Turn::default(), |x| x.0);
            let had = |r: Recast| stated.contains(&(s.kind, r, turn));
            let fits = |r: Recast| can(r) && !(r == Recast::LoopTwo && turn.turned());
            let r = match had(r) {
                true => (order.iter().copied())
                    .find(|c| fits(*c) && !had(*c))
                    .unwrap_or(r),
                false => r,
            };
            stated.push((s.kind, r, turn));
            r
        })
        .collect();
    // A section that loops the theme's first two bars, or plays its
    // cadence, carries their chords with it: the sub, the pad, the hook and
    // the kick read the song's chord of each bar, which is now theirs. The
    // end is on the tonic.
    for (k, ((s, r), from)) in (p.secs.iter().zip(&recasts).zip(starts(&p.secs))).enumerate() {
        let bars = s.span.len()?.floor();
        let turn = turns.get(k).map_or(Turn::default(), |x| x.0);
        for i in 0..bars {
            let chord = match (s.kind, r) {
                (_, Recast::LoopTwo) => Some(h.chord(i.rem_euclid(2))),
                _ if turn.turned() => Some(h.chord(turn.bar(i))),
                (Sec::Cadence, _) => Some(h.chord(6 + i.min(1))),
                (Sec::End, _) => Some(0),
                _ => None,
            };
            if let (Some(c), Some(slot)) = (chord, p.chords.get_mut((from + i) as usize)) {
                *slot = c;
            }
        }
    }
    let low = Low { t, p: &p, h: &h };

    // The bass riff as each section that plays it plays it: heard intact
    // twice, then one of the cells' operations more each time, in the same
    // order (the same value on another material).
    let riffs: Vec<(Vec<RiffNote>, usize)> = (lines.iter().enumerate())
        .map(|(k, l)| {
            let heard = lines
                .iter()
                .take(k)
                .filter(|x| **x == BassLine::Riff)
                .count();
            let devs = match (*l, set.newest) {
                (BassLine::Riff, true) => heard.saturating_sub(1).min(cells.order.len()),
                _ => 0,
            };
            let developed =
                (cells.order.iter().take(devs)).fold(riff.clone(), |r, op| op.on_riff(&r));
            (developed, devs)
        })
        .collect();
    for (k, s) in p.secs.iter().enumerate() {
        let recast = recasts.get(k).copied().unwrap_or(Recast::Plain);
        let riff = riffs.get(k).map_or(&riff, |x| &x.0);
        // (The theme's bar each of its bars plays, as its statement is
        // turned.)
        let turn = turns.get(k).map_or(Turn::default(), |x| x.0);
        let tbar = |i: i64| if turn.turned() { turn.bar(i) } else { i };
        // (The nest, where the song has one: the eighth bar of every second
        // hard section, never its last; at most one in eight hard bars.)
        if s.kind.heat().is_some() {
            hard_seen += 1;
        }
        // (Each time it comes round, moved one way.)
        let nest_at = (s.kind.heat().is_some() && hard_seen.is_multiple_of(2))
            .then(|| {
                nest.and_then(|x| {
                    let (x, r) = x.again(nest_said.len() as u32, f64::from(p.bpm));
                    x.act(f64::from(p.bpm)).map(|a| (x, a, r))
                })
            })
            .flatten();
        let prev = k.checked_sub(1).and_then(|j| p.secs.get(j)).map(|x| x.kind);
        marked.push(Marked {
            name: s.kind.name(),
            span: s.span,
        });
        let bars = bars_of(s)?;
        let n = bars.len() as i64;
        // Every arrival is risen into: two bars into a drop after a tease,
        // one into the switch and the assault, the whole build into the
        // finale (the rise opening has its own); a drop's noise falls away
        // as it lands.
        // Every arrival is risen into: two bars into a drop or the
        // finale, one into the switch and the assault and after a pickup;
        // nothing where the section before is itself a rise (the rise and
        // the build have their own; a tease rises through its second
        // half). A drop's and the finale's noise falls away as it lands.
        // (A false end straight after a hard section is risen into itself:
        // its brake is the last thing before the finale lands.)
        let into = match (s.kind.heat(), prev) {
            (None, Some(p)) if s.kind == Sec::FalseEnd && p != Sec::Build => Some(Q::BAR),
            (None, _) | (_, Some(Sec::Hole | Sec::Build | Sec::FalseEnd | Sec::Tease)) => None,
            (_, Some(Sec::Pickup)) => Some(Q::BAR),
            _ if matches!(s.kind, Sec::Drop | Sec::Finale) => Some(Q::bars(2)),
            _ => Some(Q::BAR),
        };
        if let Some(len) = into {
            let from = s.span.from().minus(len)?.max(Q::ZERO);
            w.rise(from, s.span.from().minus(from)?, Sweep::RISE, 0.8)?;
        }
        if matches!(s.kind, Sec::Drop | Sec::Finale) {
            w.rise(s.span.from(), Q::bars(2), Sweep::FALL, 0.7)?;
        }
        // The bar before an arrival sets it up, on the section's own deck.
        let handing = handovers.get(k).copied().flatten();
        for (i, (bar, at)) in (0i64..).zip(bars) {
            let last = i == n - 1;
            let half = at.plus(Q::ratio::<1, 2>())?;
            let pedal = pedals.get(k).copied().unwrap_or(false);
            let root = match pedal {
                true => fold(24 + p.key, 28),
                false => p.root(&h, bar),
            };
            // The live pad: a chord two bars, where the theme's own is not
            // playing.
            // (None under metal's riff: the thall book's own rule.)
            let padded = !matches!(world, World::Metal | World::Gaze | World::War)
                && !fights.get(k).copied().unwrap_or(false)
                && !matches!(s.kind, Sec::Unwind | Sec::Cadence)
                && !matches!(
                    s.kind,
                    Sec::Mislead
                        | Sec::Breakdown
                        | Sec::Finale
                        | Sec::Outro
                        | Sec::HookFirst
                        | Sec::Hole
                        | Sec::End
                );
            if padded && i % 2 == 0 {
                let d = p.chord(bar);
                for k in [0, 2, 4, 6] {
                    w.pad.push(Placed {
                        at,
                        len: Q::bars(2).min(end.minus(at)?),
                        v: Swelled {
                            pitch: Pitch::new(48 + p.key + h.degree(d + k))?,
                            vel: Vel::new(0.5)?,
                        },
                    });
                }
            }
            // A quiet section's last bar hands over on the lead break from
            // the handover's first move (half the bar where the handover is a
            // bar of its own); up to there the section plays on as itself
            // (only the moves sound where it has no break in it).
            let mut handed = None;
            if let (true, Some(way), None) = (last, handing, s.kind.heat()) {
                let silent = matches!(s.kind, Sec::Mislead | Sec::HookFirst | Sec::BassFirst);
                let (ground, plays, moves) = match way {
                    Way::Rush | Way::Fill => {
                        let (g, plays) = own_bar(way, lead_snare, lead_bars);
                        (g, plays, Vec::new())
                    }
                    _ => {
                        let moves = handover(t, way, false, (bar, handed_again(k)), bounds)?;
                        let mut g = straight(i, lead_bars);
                        let mut plays = Vec::new();
                        for m in &moves {
                            snared(&mut g, m, lead_snare, lead.family.steps() as usize);
                            plays.extend(m.apply(&mut g, lead.family.steps() as usize));
                            if m.kind() == Kind::Swap {
                                w.other.push(phrase(
                                    at,
                                    straight(i, other_bars),
                                    only(m.from, m.to()),
                                ));
                            }
                        }
                        if silent {
                            plays.extend(gaps(&moves));
                        }
                        (g, plays, moves)
                    }
                };
                let from = moves.iter().map(|m| m.from).min().unwrap_or(8);
                let mut notes = Vec::new();
                low.sub_answers(at, bar, &moves, &mut notes)?;
                w.sub.extend(notes);
                low.answer(at, bar, &moves, Vec::new(), &mut w.kick)?;
                for m in &moves {
                    w.cues.push(Cue {
                        span: span_of(at, m)?,
                        what: m.gesture(),
                    });
                }
                handed = Some((ground, plays, from));
            }
            let quiet = match (s.kind, last) {
                (_, true) => None,
                (Sec::Mislead, _)
                    if n >= 12 && i == 5 && t.chance(D::Quiet, bar, 0.6 * set.mayhem.get()) =>
                {
                    Some(QuietMove::Burst(0))
                }
                (Sec::Breakdown, _)
                    if i % 2 == 1 && t.chance(D::Quiet, bar, 0.1 + 0.4 * set.mayhem.get()) =>
                {
                    Some(*t.pick(
                        D::Quiet,
                        bar + 1,
                        &[(QuietMove::Roll, 1), (QuietMove::Burst(8), 1)],
                    )?)
                }
                // (Three times in four, and as long as a hand pulls it
                // back: an eighth, a beat, now and then more.)
                (Sec::Tease | Sec::Outro, _)
                    if i % 4 == 3 && t.chance(D::Quiet, bar, 0.75) =>
                {
                    let lens = [(2u32, 2), (3, 1), (4, 3), (6, 1)];
                    Some(QuietMove::Reverse(*t.pick(D::Quiet, bar + 1, &lens)?))
                }
                _ => None,
            };
            match s.kind {
                Sec::Mislead => {
                    w.theme(recast, (at, tbar(i)), Vec::new(), Vec::new());
                }
                Sec::Tease => {
                    // (A tease come back is the other one: a return is not
                    // its first again.)
                    let teased = (p.secs.iter().take(k))
                        .filter(|x| x.kind == Sec::Tease)
                        .count();
                    let tease = match (p.tease, teased % 2) {
                        (first, 0) => first,
                        (Tease::Filtered, _) => Tease::Half,
                        (Tease::Half, _) => Tease::Filtered,
                    };
                    match tease {
                        Tease::Filtered => {
                            w.lead.push(phrase(at, straight(i, lead_bars), Vec::new()));
                            if i == 0 {
                                step(&mut w.lead_lp, at, 350.0, edge)?;
                            }
                            if i == n - 2 {
                                w.lead_lp.to(at.plus(Q::BAR)?, 3_000.0)?;
                            }
                        }
                        Tease::Half => {
                            let (g, plays) = halved(i, lead_bars);
                            w.lead.push(phrase(at, g, plays));
                            if i == 0 {
                                step(&mut w.lead_lp, at, 1_200.0, edge)?;
                            }
                            if i == n - 2 {
                                w.lead_lp.to(at.plus(Q::BAR)?, 6_000.0)?;
                            }
                        }
                    }
                    // Its second half rises into the drop.
                    if i == n / 2 {
                        w.rise(at, Q::bars(n - i), Sweep::RISE, 0.8)?;
                    }
                    // (The hook under it at 0.45: at 0.7, all the way through,
                    // the tease read as loud as the drop it sets up.)
                    w.hook.push(phrase(at, straight(i, 8), at_velocity(0.45)));
                    if i >= n / 2 {
                        w.sub.push(tone(at, Q::BAR, root, 0.6, None)?);
                    }
                }
                Sec::Pickup => {
                    let (g, plays) = own_bar(Way::Fill, lead_snare, lead_bars);
                    w.lead.push(phrase(at, g, plays));
                    step(&mut w.lead_lp, at, open, edge)?;
                }
                Sec::Rise => {
                    if i == 0 {
                        w.rise(at, Q::bars(n), Sweep::RISE, 0.85)?;
                        step(&mut w.hook_lp, at, 400.0, edge)?;
                    }
                    if i == n - 1 {
                        w.hook_lp.to(at.plus(Q::BAR)?, 6_000.0)?;
                    }
                    w.hook.push(phrase(at, straight(i, 8), at_velocity(0.75)));
                    w.sub.push(tone(at, Q::BAR, root, 0.6, None)?);
                }
                Sec::Hole => {
                    w.quiet.push(Span::new(at, at.plus(Q::BAR)?)?);
                    step(&mut w.hook_lp, at, open, edge)?;
                }
                Sec::Drop | Sec::Switch | Sec::Assault | Sec::Finale => {
                    let deck = decks.get(k).copied().unwrap_or(DeckOf::Lead);
                    let (base, mode, labels) = match (s.kind, deck, &third, &third_chop) {
                        (Sec::Assault, DeckOf::Third, Some(b), Some(c)) => {
                            (c, assault_kick, &b.labels)
                        }
                        (_, DeckOf::Third, Some(b), Some(c)) => (c, switch_kick, &b.labels),
                        (Sec::Drop, _, _, _) => (&first, drop_kick, &lead.labels),
                        (Sec::Switch, _, _, _) => (&switch, switch_kick, &other.labels),
                        (Sec::Assault, _, _, _) => (&second, assault_kick, &lead.labels),
                        _ => (&first, finale_kick, &lead.labels),
                    };
                    let chop = match returns.get(k) {
                        Some((Some(c), _)) => c,
                        _ => base,
                    };
                    // (A kind of section come back is stated clean for one
                    // bar, its first time for two: by the form alone, not
                    // by which deck's chop it is, so the theme that rests
                    // under its moves does not read the breaks.)
                    let came_before = p.secs.iter().take(k).any(|x| x.kind == s.kind);
                    let clean = if came_before { 1 } else { 2 };
                    // (In the falling section, the bar its lap keeps, cut
                    // into as many parts as the lap is shorter than a bar.)
                    let (src, parts) = match falls == Some(k) {
                        true => fall.reads(i as u32),
                        false => (i as u32, 1),
                    };
                    let whole = chop.bar(i64::from(src));
                    let part = (16 / parts.max(1)).max(1) as usize;
                    let mut ground: Bar = (0..16usize)
                        .map(|x| whole.get(x % part).copied().unwrap_or(0))
                        .collect();
                    if falls == Some(k) && i >= 4 && i.rem_euclid(4) == 0 {
                        // (Each lap of the fall crushed deeper: 12 bits, 9,
                        // 6, as it keeps less.)
                        let lap = (i / 4) as u32;
                        let crushed = Act {
                            from: 0,
                            len: 4,
                            op: act::Op::Crush {
                                bits: 15.0 - 3.0 * lap as f32,
                                hold: 2.0,
                            },
                            each: None,
                            inside: None,
                        };
                        w.crush.extend(crushed.degrades(at, Q::BAR)?);
                        w.cues.push(Cue {
                            span: Span::new(at, at.plus(Q::bars(4))?.min(s.span.to()))?,
                            what: Gesture::Loop,
                        });
                    }
                    if doubled.get(k).copied().unwrap_or(false) {
                        let bar16 = ground.clone();
                        ground = (0..16)
                            .map(|x| bar16.get((2 * x) % 16).copied().unwrap_or(0))
                            .collect();
                    }
                    if let (Some(r), 0) = (crushed_again(k), i) {
                        // (The whole section degraded: an act on its bars.)
                        let whole = Act {
                            from: 0,
                            len: s.span.len()?.floor() as u32,
                            op: act::Op::Crush {
                                bits: 5.0,
                                hold: 6.0,
                            },
                            each: None,
                            inside: None,
                        }
                        .again(r, AGAIN, bounds);
                        w.crush.extend(whole.degrades(s.span.from(), Q::BAR)?);
                    }
                    let heat = s.kind.heat().unwrap_or(0.0) * world.heat();
                    let (snare, bars, slices) = match (deck, &third) {
                        (DeckOf::Third, Some(b)) => (
                            third_snare,
                            b.family.length() as i64,
                            b.family.steps() as usize,
                        ),
                        (DeckOf::Other, _) => {
                            (other_snare, other_bars, other.family.steps() as usize)
                        }
                        _ => (lead_snare, lead_bars, lead.family.steps() as usize),
                    };
                    // (A chop is stated clean for its first two bars; the
                    // cadence of the finale's theme, its last two bars of
                    // eight, is left alone; the last bar hands over.)
                    let cadence = s.kind == Sec::Finale && i.rem_euclid(8) >= 6;
                    let mut own = None;
                    let moves = match (last, handing) {
                        (true, Some(way @ (Way::Rush | Way::Fill))) => {
                            own = Some(own_bar(way, snare, bars));
                            Vec::new()
                        }
                        (true, Some(way)) => {
                            handover(t, way, true, (bar, handed_again(k)), bounds)?
                        }
                        // (The song's last bar stops dead on its off
                        // sixteenth.)
                        (true, None) if k + 1 == p.secs.len() && p.cut.is_some() => {
                            let from = p.cut.unwrap_or(14);
                            vec![Mv {
                                from,
                                len: 16 - from,
                                what: What::Cut,
                            }]
                        }
                        _ if i < clean || cadence => Vec::new(),
                        // (A nest is one gesture and its bar is its own;
                        // before it, the bar holds one move drawn fresh.)
                        _ if i == 7 && n > 8 && nest_at.is_some() => match (nest_at, set.newest) {
                            (Some((x, a, r)), true) => {
                                // (A staircase come round again reads its
                                // material two slices further on each time.)
                                let on = match x {
                                    Nest::Staircases { .. } => 2 * nest_said.len(),
                                    _ => 0,
                                };
                                let mut g: Bar =
                                    (ground.iter()).map(|x| (x + on) % slices.max(1)).collect();
                                let nested = a.on_bar(&mut g, slices);
                                w.crush.extend(a.degrades(at, Q::sixteenths(1))?);
                                w.cues.push(Cue {
                                    span: Span::new(sx(at, a.from)?, sx(at, a.from + a.len)?)?,
                                    what: x.gesture(),
                                });
                                nest_said.push(format!(
                                    "{} bar {}{}",
                                    s.kind.name(),
                                    bar + 1,
                                    match (r, on) {
                                        (0, 0) => String::new(),
                                        (_, 0) => format!(" ({x:?})"),
                                        (_, on) => format!(" (read {on} on)"),
                                    }
                                ));
                                own = Some((g, nested));
                                Vec::new()
                            }
                            _ => {
                                let mut one = editor.bar(heat, i, bar, &before)?;
                                one.truncate(1);
                                one
                            }
                        },
                        // (A cell's bar is the cell alone. The bars round it
                        // are as busy as they were, 1.4 to 2 moves a bar,
                        // already the panel's 1.5 to 2: thinned to 0.8,
                        // metal's returns, carried by its edits, read 0.73
                        // where they read 0.45.)
                        // (Before them, as many moves drawn fresh: the same
                        // number of gestures, unrelated.)
                        _ => match cells.at(i) {
                            Some((moves, _)) if !set.newest => {
                                let mut fresh = editor.busy(0.8, 1.0, (2, bar), &before)?;
                                fresh.truncate(moves.len());
                                fresh
                            }
                            Some((moves, devs)) => {
                                cell_said.push(format!(
                                    "{} bar {}: {}",
                                    s.kind.name(),
                                    bar + 1,
                                    match devs {
                                        0 => "intact".to_string(),
                                        n => (cells.order.iter().take(n))
                                            .map(|o| format!("{o:?}"))
                                            .collect::<Vec<_>>()
                                            .join("+"),
                                    }
                                ));
                                moves
                            }
                            // (The bars either side of a cell's carry one
                            // move at most, so the cell stands out from them:
                            // relation reads where it replaces busyness.)
                            None if cells.beside(i) && set.newest => {
                                let mut one = editor.bar(heat, i, bar, &before)?;
                                one.truncate(1);
                                one
                            }
                            None => editor.bar(heat, i, bar, &before)?,
                        },
                    };
                    // (A roll into a pitch lands on the bar's bass note.)
                    let moves: Vec<Mv> = match set.newest {
                        true => (moves.into_iter())
                            .map(|m| tuned(m, p.root(&h, bar), bounds))
                            .collect(),
                        false => moves,
                    };
                    let mut plays = Vec::new();
                    // (Its moves come round again with the section.)
                    let again = round
                        .get(k)
                        .copied()
                        .filter(|r| *r > 0)
                        .map(|r| (r, bounds));
                    for m in &moves {
                        snared(&mut ground, m, snare, slices);
                        plays.extend(m.applied(&mut ground, slices, again));
                    }
                    if let Some((g, own)) = own {
                        ground = g;
                        plays = own;
                    }
                    low.kick_bar(
                        (mode, labels),
                        &ground,
                        (at, bar, i),
                        (&moves, &before),
                        &mut w.kick,
                    )?;
                    // The hook as the section uses it: stabbed on the chop's
                    // snares (and kicks in the finale), its eighths chopped
                    // in the section's own order, or out.
                    // (The hook plays the theme bar the section's theme does:
                    // a section that loops two bars loops them here too.)
                    let tb = if recast == Recast::LoopTwo {
                        i.rem_euclid(2)
                    } else {
                        tbar(i)
                    };
                    match hooks.get(k).copied().unwrap_or(Hook::Out) {
                        Hook::Stabs => {
                            let on: &[Mark] = match s.kind {
                                Sec::Finale => &[Mark::Kick, Mark::Snare],
                                _ => &[Mark::Snare],
                            };
                            let (g, plays) = stabs(t, (&ground, labels, on), (tb, bar), &moves)?;
                            w.hook.push(phrase(at, g, plays));
                        }
                        Hook::Chopped(order) => {
                            let from = tb.rem_euclid(8) as usize * 16;
                            let g: Bar = (0..16)
                                .map(|x| {
                                    let eighth = order.get(x / 2).copied().unwrap_or(0) as usize;
                                    from + 2 * eighth + x % 2
                                })
                                .collect();
                            let rests = held(&moves, |k| {
                                k.stops() || k.retriggers() || k == Kind::Barrage
                            });
                            w.hook.push(phrase(at, g, muted(&rests, 0.55)));
                        }
                        Hook::Out => {}
                    }
                    // Under the finale the theme plays on in its stems: the
                    // lead holds through a retrigger while the band rests;
                    // both stop with a stop or a cut.
                    if fights.get(k).copied().unwrap_or(false) {
                        let lead_rests = held(&moves, |k| k.stops() || k == Kind::Barrage);
                        let band_rests = held(&moves, |k| {
                            k.stops() || k.retriggers() || k == Kind::Barrage
                        });
                        w.theme(
                            recast,
                            (at, tbar(i)),
                            muted(&lead_rests, 0.8),
                            muted(&band_rests, 0.7),
                        );
                    }
                    // (A swap gives its span to the other deck's chop; a
                    // crush is ridden on the decks' strips.)
                    for m in &moves {
                        match m.what {
                            What::Swap => {
                                let (tape, g) = match deck {
                                    DeckOf::Lead => (&mut w.other, switch.bar(i).clone()),
                                    _ => (&mut w.lead, first.bar(i).clone()),
                                };
                                tape.push(phrase(at, g, only(m.from, m.to())));
                            }
                            What::Crush { bits, hold } => {
                                w.crush.push((span_of(at, m)?, bits, hold))
                            }
                            _ => {}
                        }
                    }
                    let swapped = moves.iter().any(|m| m.what == What::Swap);
                    if layered.get(k).copied().unwrap_or(false) && deck != DeckOf::Other && !swapped
                    {
                        let hats = switch.bar(i).clone();
                        // (The hats stop with the band: silent through the
                        // bar's cuts, stops and barrages. A barrage is the
                        // tape out and the kick alone.)
                        let out = held(&moves, |k| k.stops() || k == Kind::Barrage);
                        let plays: Vec<Play> = (0u32..16)
                            .filter(|x| {
                                let slice = hats.get(*x as usize).copied();
                                out.iter().any(|(from, len)| (*from..from + len).contains(x))
                                    || slice.and_then(|v| other.labels.get(v).copied().flatten())
                                        != Some(Mark::Hat)
                            })
                            .map(|x| play(x, 1, vec![Edit::Rest]))
                            .collect();
                        w.other.push(phrase(at, hats, plays));
                    }
                    match deck {
                        DeckOf::Lead => w.lead.push(phrase(at, ground.clone(), plays)),
                        DeckOf::Other => w.other.push(phrase(at, ground.clone(), plays)),
                        DeckOf::Third => w.third.push(phrase(at, ground.clone(), plays)),
                    }
                    if i == 0 {
                        step(&mut w.lead_lp, at, open, edge)?;
                    }
                    // The bass as the section's line plays it; the sub holds
                    // the bar and turns at a phrase's end.
                    let line = lines.get(k).copied().unwrap_or(BassLine::Sub);
                    let close = place(i) == Place::Close;
                    let d = if pedal { 0 } else { p.chord(bar) };
                    let near = |off: i32| {
                        let mut x = root + h.degree(d + off) - h.degree(d);
                        while x < 26 {
                            x += 12;
                        }
                        while x > 55 {
                            x -= 12;
                        }
                        x
                    };
                    let mut notes = Vec::new();
                    match line {
                        BassLine::Riff => {
                            // (The bar that ends a phrase keeps only the
                            // riff's first half.)
                            let half = (i.rem_euclid(2) * 16) as u32;
                            let mine: Vec<&RiffNote> = (riff.iter())
                                .filter(|r| r.0 >= half && r.0 < half + 16)
                                .filter(|r| !close || r.0 - half < 8)
                                .collect();
                            for (j, r) in mine.iter().enumerate() {
                                let pitch = near(r.2);
                                let len = Q::sixteenths(i64::from(r.1));
                                let next = mine.get(j + 1).map_or(pitch, |n| near(n.2));
                                let glide = match r.4 && next != pitch {
                                    true => Some(Glide::new(
                                        0.0,
                                        (next - pitch) as f32,
                                        len.over(Q::bars(2))?,
                                        len,
                                    )?),
                                    false => None,
                                };
                                let v = if r.3 { 0.93 } else { 0.8 };
                                notes.push(tone(sx(at, r.0 - half)?, len, pitch, v, glide)?);
                            }
                        }
                        BassLine::Follow => {
                            let struck = |mark: Mark| -> Vec<u32> {
                                (0..16u32)
                                    .filter(|s| {
                                        let slice = ground.get(*s as usize).copied();
                                        slice.and_then(|x| labels.get(x).copied().flatten())
                                            == Some(mark)
                                    })
                                    .collect()
                            };
                            let kicks = struck(Mark::Kick);
                            for (j, s16) in kicks.iter().enumerate() {
                                let pitch = if j % 3 == 2 && root + 12 <= 55 {
                                    root + 12
                                } else {
                                    root
                                };
                                let v = if *s16 == 0 { 0.93 } else { 0.8 };
                                notes.push(tone(sx(at, *s16)?, Q::sixteenths(2), pitch, v, None)?);
                            }
                            // (An answer to each snare: the fifth below, short,
                            // on the eighth after it, where no kick is.)
                            for a in struck(Mark::Snare)
                                .iter()
                                .map(|s| s + 2)
                                .filter(|a| *a < 16)
                            {
                                if !kicks.iter().any(|k| *k <= a + 1 && k + 2 > a) {
                                    notes.push(tone(
                                        sx(at, a)?,
                                        Q::sixteenths(1),
                                        near(-3),
                                        0.72,
                                        None,
                                    )?);
                                }
                            }
                        }
                        BassLine::Locked => {
                            // The riff's notes where the kick strikes; its
                            // passing notes on the eighths the kick leaves.
                            let half = (i.rem_euclid(2) * 16) as u32;
                            let off_at = |s16: u32| {
                                (riff.iter())
                                    .rfind(|r| r.0 >= half && r.0 - half <= s16 && r.0 < half + 16)
                                    .map_or(0, |r| r.2)
                            };
                            let end = at.plus(Q::BAR)?;
                            let mut steps: Vec<u32> = (w.kick.iter())
                                .filter(|k| k.at >= at && k.at < end)
                                .filter_map(|k| {
                                    let off = k.at.minus(at).ok()?;
                                    let n = off.times(16).ok()?.floor();
                                    (Q::sixteenths(n) == off).then_some(n as u32)
                                })
                                .collect();
                            steps.sort_unstable();
                            steps.dedup();
                            for (j, s16) in steps.iter().enumerate() {
                                let until = steps.get(j + 1).copied().unwrap_or(16);
                                let len = Q::sixteenths(i64::from((until - s16).clamp(1, 2)));
                                notes.push(tone(
                                    sx(at, *s16)?,
                                    len,
                                    near(off_at(*s16)),
                                    0.93,
                                    None,
                                )?);
                            }
                            for s16 in [2u32, 6, 10, 14] {
                                if !steps.contains(&s16) && !steps.contains(&(s16 - 1)) {
                                    let off = if s16 == 14 { -1 } else { 3 };
                                    notes.push(tone(
                                        sx(at, s16)?,
                                        Q::sixteenths(1),
                                        near(off),
                                        0.72,
                                        None,
                                    )?);
                                }
                            }
                        }
                        BassLine::Sub if close => {
                            notes.push(tone(at, Q::ratio::<3, 4>(), root, 0.85, None)?);
                            let turn = fold(24 + p.key + h.degree(p.chord(bar) - 3), 26);
                            notes.push(tone(sx(at, 12)?, Q::ratio::<1, 4>(), turn, 0.85, None)?);
                        }
                        BassLine::Sub => {
                            // (The witch 808 glides into the next bar's note.)
                            let next = p.root(&h, bar + 1);
                            let glide = if world.glides() && next != root {
                                Some(Glide::new(
                                    0.0,
                                    (next - root) as f32,
                                    Q::ratio::<3, 4>(),
                                    Q::BAR,
                                )?)
                            } else {
                                None
                            };
                            notes.push(tone(at, Q::BAR, root, 0.85, glide)?);
                        }
                    }
                    notes.sort_by_key(|n| n.at);
                    low.sub_answers(at, bar, &moves, &mut notes)?;
                    w.sub.extend(notes);
                    for m in &moves {
                        w.cues.push(Cue {
                            span: span_of(at, m)?,
                            what: m.gesture(),
                        });
                    }
                    before = moves;
                }
                Sec::Slam => {
                    let nth_slam = slams_before.get(k).copied().unwrap_or(0);
                    // The riff through the whole band, and on its accents
                    // everything at once: the break struck, the kick, the
                    // sub to the next.
                    w.theme(recast, (at, tbar(i)), at_velocity(0.9), at_velocity(0.9));
                    let from = Q::bars(i.rem_euclid(8));
                    let mut hits: Vec<u32> = (accents.iter())
                        .filter(|(a, _)| *a >= from && *a < from.plus(Q::BAR).unwrap_or(from))
                        .filter_map(|(a, _)| {
                            a.minus(from).ok()?.times(16).ok().map(|x| x.floor() as u32)
                        })
                        .filter(|x| *x < 16)
                        .collect();
                    // (The slam lands on its first downbeat whatever the
                    // riff's first bar does.)
                    if i == 0 || hits.is_empty() {
                        hits.push(0);
                    }
                    hits.sort_unstable();
                    hits.dedup();
                    // Each accent strikes a drum of the break: a kick, the
                    // next a snare, and so on.
                    let mut ground = straight(i, lead_bars);
                    let mut plays = Vec::new();
                    let mut s16 = 0;
                    for (k, h16) in hits.iter().enumerate() {
                        if *h16 > s16 {
                            plays.push(play(s16, h16 - s16, vec![Edit::Rest]));
                        }
                        if let Some(slot) = ground.get_mut(*h16 as usize) {
                            // (A slam come back strikes its accents the other
                            // way round, snare first: the same slam twice read
                            // as one bar copied.)
                            let first_kick = nth_slam % 2 == 0;
                            *slot = if (k % 2 == 0) == first_kick {
                                lead_kick
                            } else {
                                lead_snare
                            };
                        }
                        plays.push(play(*h16, 1, Vec::new()));
                        let next = hits.get(k + 1).copied().unwrap_or(16);
                        w.kick.push(boom(
                            sx(at, *h16)?,
                            Q::sixteenths(1),
                            p.kick(&h, bar, 0),
                            0.95,
                        )?);
                        let len = Q::sixteenths(i64::from(next - h16));
                        w.sub.push(tone(sx(at, *h16)?, len, root, 0.85, None)?);
                        s16 = h16 + 1;
                    }
                    if s16 < 16 {
                        plays.push(play(s16, 16 - s16, vec![Edit::Rest]));
                    }
                    w.lead.push(phrase(at, ground, plays));
                    step(&mut w.lead_lp, at, open, edge)?;
                    before.clear();
                }
                Sec::BassFirst => {
                    // The sub and the kick on one and three under the pad.
                    for s16 in [0u32, 8] {
                        w.kick.push(boom(
                            sx(at, s16)?,
                            Q::sixteenths(2),
                            p.kick(&h, bar, 0),
                            0.85,
                        )?);
                    }
                    w.sub.push(tone(at, Q::BAR, root, 0.75, None)?);
                }
                Sec::HookFirst => {
                    // The hook alone from behind a low-pass opening.
                    if i == 0 {
                        step(&mut w.hook_lp, at, 500.0, edge)?;
                    }
                    if i == n - 2 {
                        w.hook_lp.to(at.plus(Q::BAR)?, 6_000.0)?;
                    }
                    w.hook.push(phrase(at, straight(i, 8), at_velocity(0.85)));
                    if i >= n / 2 {
                        w.sub.push(tone(at, Q::BAR, root, 0.6, None)?);
                    }
                }
                Sec::Half => {
                    // The lead break at half speed, the kick on one and
                    // three, the sub held.
                    let (g, plays) = halved(i, lead_bars);
                    w.lead.push(phrase(at, g, plays));
                    if i == 0 {
                        step(&mut w.lead_lp, at, open, edge)?;
                    }
                    for s16 in [0u32, 8] {
                        w.kick.push(boom(
                            sx(at, s16)?,
                            Q::sixteenths(2),
                            p.kick(&h, bar, 0),
                            0.9,
                        )?);
                    }
                    w.sub.push(tone(at, Q::BAR, root, 0.8, None)?);
                    before.clear();
                }
                Sec::Outro => {
                    // The theme over the break at half speed, fading.
                    w.theme(recast, (at, tbar(i)), at_velocity(0.8), at_velocity(0.8));
                    let fade = (0.8 - 0.6 * i as f32 / n.max(1) as f32).max(0.1);
                    let (g, mut plays) = halved(i, lead_bars);
                    for pl in &mut plays {
                        pl.edits.push(Edit::Velocity(fade));
                    }
                    w.lead.push(phrase(at, g, plays));
                    if i % 4 == 0 {
                        let len = Q::bars(4.min(n - i));
                        w.sub.push(tone(at, len, root, 0.5, None)?);
                    }
                    before.clear();
                }
                Sec::Breakdown => {
                    // The theme alone, the whole band, twice; the break
                    // coming back under it at half speed behind a low-pass.
                    w.theme(recast, (at, tbar(i)), at_velocity(0.75), at_velocity(0.75));
                    if i >= n / 2 {
                        let (g, mut plays) = halved(i, lead_bars);
                        for pl in &mut plays {
                            pl.edits.push(Edit::Velocity(0.7));
                        }
                        w.lead.push(phrase(at, g, plays));
                        if i == n / 2 {
                            step(&mut w.lead_lp, at, 900.0, edge)?;
                        }
                    }
                    if i % 4 == 0 {
                        let len = Q::bars(4.min(n - i));
                        w.sub.push(tone(at, len, root, 0.55, None)?);
                    }
                    before.clear();
                }
                Sec::Build => {
                    // The lead chop wound up as the song's next build is
                    // (each of its builds another way): its last bar
                    // always, and of the bars before it as many as the
                    // song is hot and busy (a bar more or fewer by its own
                    // draw), the rest left to the break; the riser over
                    // all of it.
                    if i == 0 {
                        w.rise(at, Q::bars(n), Sweep::RISE, 0.9)?;
                        step(&mut w.lead_lp, at, open, edge)?;
                    }
                    let kind = builds.get(k).copied().flatten().unwrap_or(Build::SnareRoll);
                    let push = world.heat() * (0.5 + 0.5 * set.mayhem.get());
                    let push = (push * (0.5 + set.density.get())).min(1.0);
                    let wound = 1.0 + (n - 1) as f64 * push + t.unit(D::Count, bar - i) - 0.5;
                    let wound = wound.round().clamp(1.0, n as f64) as i64;
                    let gap = *t.pick(D::Breath, -1 - (bar - i), &[(13u32, 1), (14, 2), (15, 1)])?;
                    let moves = match n - 1 - i < wound {
                        true => build_moves(kind, n - 1 - i, gap),
                        false => Vec::new(),
                    };
                    let mut ground = first.bar(i).clone();
                    let mut plays = Vec::new();
                    for m in &moves {
                        snared(&mut ground, m, lead_snare, lead.family.steps() as usize);
                        plays.extend(m.apply(&mut ground, lead.family.steps() as usize));
                    }
                    low.kick_bar(
                        (drop_kick, &lead.labels),
                        &ground,
                        (at, bar, i),
                        (&moves, &before),
                        &mut w.kick,
                    )?;
                    w.lead.push(phrase(at, ground, plays));
                    let mut notes = vec![tone(at, Q::BAR, root, 0.7, None)?];
                    low.sub_answers(at, bar, &moves, &mut notes)?;
                    w.sub.extend(notes);
                    for m in &moves {
                        w.cues.push(Cue {
                            span: span_of(at, m)?,
                            what: m.gesture(),
                        });
                    }
                    before = moves;
                }
                Sec::FalseEnd => {
                    // The tape braked to a stop, the sub diving with it;
                    // then a bar of nothing.
                    if i == 0 {
                        let plays = vec![play(8, 8, vec![Edit::Brake(1.4)])];
                        w.lead.push(phrase(at, straight(0, lead_bars), plays));
                        w.sub.push(tone(at, Q::ratio::<1, 2>(), root, 0.8, None)?);
                        let dive = Glide::new(0.0, -12.0, Q::ZERO, Q::BAR)?;
                        w.sub
                            .push(tone(half, Q::ratio::<1, 2>(), root, 0.8, Some(dive))?);
                        w.kick
                            .push(boom(at, Q::sixteenths(2), p.kick(&h, bar, 0), 1.0)?);
                    } else {
                        w.quiet.push(Span::new(at, at.plus(Q::BAR)?)?);
                    }
                    before.clear();
                }
                Sec::Unwind => {
                    // The break alone looped in halves, shorter and
                    // shorter, to a dead stop.
                    if i == 0 {
                        step(&mut w.lead_lp, at, open, edge)?;
                    }
                    let moves = unwound(build_moves(Build::Halving, n - 1 - i, 14));
                    let mut ground = first.bar(i).clone();
                    let mut plays = Vec::new();
                    for m in &moves {
                        plays.extend(m.apply(&mut ground, lead.family.steps() as usize));
                        w.cues.push(Cue {
                            span: span_of(at, m)?,
                            what: m.gesture(),
                        });
                    }
                    w.lead.push(phrase(at, ground, plays));
                    before = moves;
                }
                Sec::Cadence => {
                    // The theme's last two bars, its lead and its pad alone.
                    w.theme(Recast::Thin, (at, 6 + i.min(1)), Vec::new(), Vec::new());
                    before.clear();
                }
                Sec::End => {
                    // One hit on the tonic: the break's first beat, the
                    // kick, the sub, a chord; under it the theme's last bar.
                    if i == 0 {
                        let plays = vec![play(0, 4, Vec::new()), play(4, 12, vec![Edit::Rest])];
                        w.lead.push(phrase(at, straight(0, lead_bars), plays));
                        let tonic = (0..8i64).rev().find(|t| h.chord(*t) == 0).unwrap_or(0);
                        w.theme(Recast::Plain, (at, tonic), Vec::new(), Vec::new());
                        w.kick
                            .push(boom(at, Q::ratio::<1, 4>(), p.kick(&h, 0, 0), 1.0)?);
                        w.sub
                            .push(tone(at, Q::bars(2), fold(24 + p.key, 28), 0.9, None)?);
                        for k in [0, 2, 4, 7] {
                            w.pad.push(Placed {
                                at,
                                len: Q::bars(2),
                                v: Swelled {
                                    pitch: Pitch::new(48 + p.key + h.degree(k))?,
                                    vel: Vel::new(0.7)?,
                                },
                            });
                        }
                    }
                }
            }
            if let Some(q) = quiet {
                quiets.push(format!("{} bar {bar} {q:?}", s.kind.name()));
                let slices = lead.family.steps() as usize;
                let (from, to, what) = match q {
                    QuietMove::Burst(from) => (from, 16, None),
                    QuietMove::Roll => (
                        12,
                        16,
                        Some(What::Roll {
                            strokes: 12,
                            ratio: 0.94,
                            fall: -1.0,
                        }),
                    ),
                    QuietMove::Reverse(len) => (16 - len.min(16), 16, Some(What::Reverse)),
                };
                let mut ground = match q {
                    QuietMove::Burst(_) => first.bar(i).clone(),
                    _ => vec![lead_snare; 16],
                };
                // (A burst tears in at 0.55: at full it stood 10.5 dB out of
                // a quiet breakdown.)
                let mut plays: Vec<Play> = match q {
                    QuietMove::Burst(_) => (from..to)
                        .map(|k| play(k, 1, vec![Edit::Velocity(0.55)]))
                        .collect(),
                    _ => Vec::new(),
                };
                if let Some(what) = what {
                    let m = Mv {
                        from,
                        len: to - from,
                        what,
                    };
                    snared(&mut ground, &m, lead_snare, slices);
                    plays.extend(m.apply(&mut ground, slices));
                    w.cues.push(Cue {
                        span: span_of(at, &m)?,
                        what: m.gesture(),
                    });
                }
                // (A reverse behind the tease's 350 Hz low-pass was a hole:
                // the deck opens over it.)
                if matches!(q, QuietMove::Reverse(_)) {
                    step(&mut w.lead_lp, sx(at, from)?, open, edge)?;
                }
                match w.lead.iter_mut().rev().find(|c| c.at == at) {
                    Some(c) => overlay(c, (from, to), &ground, plays),
                    None => {
                        let mut c = phrase(at, ground.clone(), only(from, to));
                        overlay(&mut c, (from, to), &ground, plays);
                        w.lead.push(c);
                    }
                }
            }
            if let Some((ground, plays, from)) = handed {
                // (What the section played in its last bar stops where the
                // handover starts; the deck opens there.)
                for tape in [
                    &mut w.theme_lead,
                    &mut w.theme_octave,
                    &mut w.theme_band,
                    &mut w.theme_pad,
                    &mut w.hook,
                ] {
                    if let Some(c) = tape.iter_mut().rev().find(|c| c.at == at) {
                        rest_from(c, from);
                    }
                }
                match w.lead.iter_mut().rev().find(|c| c.at == at) {
                    Some(c) => spliced(c, from, ground, plays),
                    None => {
                        let mut c =
                            phrase(at, ground.clone(), vec![play(0, from, vec![Edit::Rest])]);
                        spliced(&mut c, from, ground, plays);
                        w.lead.push(c);
                    }
                }
                step(&mut w.lead_lp, sx(at, from)?, open, edge)?;
                before.clear();
            }
        }
    }
    // The sub under the theme's low notes (the morning check): where the
    // theme plays under MIDI 45 in a bar, the sub stands a unison, fourth or
    // fifth from every one of them, on its most-played low note if it must
    // move, or rests; and it never sits on the pitch a tritone from the key
    // (lydian's raised fourth, locrian's fifth) but on the key.
    // (A riff's flat second at MIDI 30 to 42 over the sub's root beat about
    // three times a second: mud.)
    {
        let pitched = &theme.pitched;
        let mut over: Vec<(i64, usize)> = Vec::new();
        for c in w.theme_lead.iter().chain(&w.theme_band).chain(&w.hook) {
            over.extend(c.ground.iter().map(|s| (c.at.floor(), s / 16 % 8)));
        }
        over.sort_unstable();
        over.dedup();
        let low = |bar: i64| -> Vec<i32> {
            (over.iter())
                .filter(|x| x.0 == bar)
                .flat_map(|x| pitched.iter().filter(move |n| n.0 as usize == x.1))
                .map(|n| n.1)
                .filter(|p| *p < LOW_REGISTER)
                .collect()
        };
        w.sub.retain_mut(|n| {
            let was = n.v.hit.pitch.round() as i32;
            let mut to = if (was - h.key).rem_euclid(12) == 6 {
                was - 6
            } else {
                was
            };
            let lows = low(n.at.floor());
            if !lows.iter().all(|l| bass_agrees(*l, to)) {
                let most = (lows.iter()).max_by_key(|l| {
                    lows.iter()
                        .filter(|m| (**m - **l).rem_euclid(12) == 0)
                        .count()
                });
                match most {
                    Some(m) if lows.iter().all(|l| bass_agrees(*l, *m)) => {
                        to = fold(*m, to - 6);
                    }
                    // (A dive answers a stop: it never rests, but falls
                    // from the most-played low note.)
                    Some(m) if n.v.glide.is_some() => to = fold(*m, to - 6),
                    _ => return false,
                }
            }
            n.v.hit = Tone::at(to as f32);
            true
        });
    }
    // What the harmony is, for the laws: the scale, each bar's chord, each
    // theme bar's, the theme's pitches, and the sub's, the pad's and the
    // kick's notes (the kick's pitch on the bar's bass note or climbing the
    // mode).
    let pcs = |pitches: &[i32]| -> u16 {
        pitches
            .iter()
            .fold(0u16, |m, p| m | (1 << p.rem_euclid(12)))
    };
    let triad = |d: i32| pcs(&[0, 2, 4].map(|k| h.key + h.degree(d + k)));
    let bar_of = |at: Q| at.floor();
    let mut notes: Vec<(&'static str, i64, i32, bool)> = Vec::new();
    notes.extend(
        w.sub
            .iter()
            // (A dive, an octave's fall, is a passing note.)
            .map(|n| {
                let pitch = n.v.hit.pitch.round() as i32;
                ("sub", bar_of(n.at), pitch, n.v.glide.is_some())
            }),
    );
    notes.extend(
        w.pad
            .iter()
            .map(|n| ("pad", bar_of(n.at), n.v.pitch.get(), false)),
    );
    notes.extend(
        w.kick
            .iter()
            .map(|n| ("kick", bar_of(n.at), n.v.hit.pitch.round() as i32, false)),
    );
    let score_harmony = Some(crate::score::Harmonized {
        scale: pcs(&(0..7).map(|d| h.key + h.degree(d)).collect::<Vec<_>>()),
        bars: p.chords.iter().map(|d| triad(*d)).collect(),
        theme: (0..8i64).map(|b| triad(h.chord(b))).collect(),
        theme_notes: (0..8u32)
            .map(|b| {
                (theme.pitched.iter())
                    .filter(|x| x.0 == b)
                    .map(|x| x.1)
                    .collect()
            })
            .collect(),
        keyed: theme.keyed,
        notes,
    });
    // The pad answers the lane: cut with a cut or a stop, struck again
    // after it.
    // (The pad's notes are not punched by the lane: struck again after
    // each cut, they changed how many voices the pad needs across the song,
    // and a host swapping two songs whose edits differ could not keep the
    // pad, so a held chord restarted. Its fader closes through the moves
    // that clear the band instead, and the chord rings on under it.)
    w.kick.sort_by_key(|k| k.at);
    w.sub.sort_by_key(|k| k.at);
    // (The 808 is one voice: each note ends where the next begins, so how
    // many voices it needs is one in every song, whatever its answers to
    // the moves; a host keeps it through a redraw of the edits.)
    for i in 0..w.sub.len().saturating_sub(1) {
        if let Some(next_at) = w.sub.get(i + 1).map(|n| n.at)
            && let Some(n) = w.sub.get_mut(i)
        {
            let room = next_at.minus(n.at)?;
            if room < n.len && room > Q::ZERO {
                n.len = room;
            }
        }
    }
    w.pad.sort_by_key(|k| k.at);
    let tick = Q::ratio::<1, 256>();
    // (A kick struck before a stop or a cut is cut at its start: its tail
    // does not come back where the strip opens again.)
    for c in w.cues.iter().filter(|c| c.what.stops()) {
        lane::punch(&mut w.kick, c.span, false)?;
    }
    let cut = lane::spans(&w.cues, |g| g == Gesture::Cut);
    let stopped = lane::spans(&w.cues, Gesture::stops);
    let sub_quiet = joined([w.quiet.clone(), cut].concat(), tick)?;
    let cleared = lane::spans(&w.cues, Gesture::clears);
    let pad_quiet = joined([w.quiet.clone(), cleared].concat(), tick)?;
    // (The kick and the riser fall silent through every stop and cut: a
    // riser over a handover's cut is not dead air.)
    let kick_quiet = joined([w.quiet.clone(), stopped.clone()].concat(), tick)?;

    // Each section's own level into the master: the hard sections at 0 dB,
    // the quiet ones under them by their own (the world's share of it), so
    // the master's glue meets them quiet and leaves them so. (Set against
    // his exports by `examples/ears.rs`: his quiet sections sit 5 to 7 LU
    // under his drops.)
    let mut level = Line::new();
    let arc = arc(&p.secs, world.levels().quiet, world.arc());
    for (s, (from, to)) in p.secs.iter().zip(arc) {
        step(
            &mut level,
            s.span.from(),
            from + world.trim(),
            Q::ratio::<1, 64>(),
        )?;
        // (A build rises through its bars: held at its own level it lost 3
        // to 4 dB bar by bar as its barrages took the break away.)
        if to.to_bits() != from.to_bits() {
            level.to(s.span.to().minus(Q::ratio::<1, 64>())?, to + world.trim())?;
        }
    }
    // (A cut is dead silence: the room's return is shut through it too, so
    // nothing played before rings on in the hole.)
    let mut ducked = Line::new();
    ducked.to(Q::ZERO, 0.0)?;
    for c in &joined(lane::spans(&w.cues, |g| g == Gesture::Cut), tick)? {
        step(&mut ducked, c.from().minus(edge)?.max(Q::ZERO), -96.0, edge)?;
        // (A cut that ends the song never lets the room back.)
        if c.to() < end {
            step(&mut ducked, c.to(), 0.0, edge)?;
        } else {
            // Keep the entire mix closed, including any dry release
            // still in a strip when its last silent span expires.
            step(&mut level, c.from().minus(edge)?, -96.0, edge)?;
        }
    }
    let chart = Chart {
        bpm: Bpm::whole(p.bpm)?,
        end,
        key: 24 + p.key,
        sections: marked,
        desk: Desk {
            // (The dark profile five decibels less into its clip: at its own
            // make-up a song's crest fell under 7 dB and its drops did not
            // arrive; three more decibels of low shelf, for the weight under
            // 60 Hz his heaviest exports carry.)
            master: world.master(),
            space: world.space().0,
            stage: world.stage(),
            room_low_cut: Some(world.space().1),
            echo_return: Line::new(),
            room_return: ducked,
            room_decay: Line::new(),
            level,
        },
    };
    let mut score = Score::new(chart, &[whole, Form, Contrast, Edits]);
    let crushed = if w.crush.is_empty() {
        None
    } else {
        let (mut bits, mut rate) = (Line::new(), Line::new());
        bits.to(Q::ZERO, 16.0)?;
        rate.to(Q::ZERO, lower::RATE as f32)?;
        // (Crushes that meet are one run: the later's numbers from where it
        // starts, as a crush of crushes steps deeper lap by lap.)
        let mut runs: Vec<(Span, Vec<Crushed>)> = Vec::new();
        for (span, b, hold) in &w.crush {
            match runs.last_mut() {
                Some(last) if span.from() <= last.0.to().plus(edge)?.plus(edge)? => {
                    last.0 = Span::new(last.0.from(), last.0.to().max(span.to()))?;
                    let differs = (last.1.last()).is_none_or(|x| x.1 != *b || x.2 != *hold);
                    if differs && span.from() > last.0.from() {
                        last.1.push((span.from(), *b, *hold));
                    }
                }
                _ => runs.push((*span, vec![(span.from(), *b, *hold)])),
            }
        }
        for (span, steps) in &runs {
            for (at, b, hold) in steps {
                step(&mut bits, *at, *b, edge)?;
                step(&mut rate, *at, lower::RATE as f32 / hold, edge)?;
            }
            step(&mut bits, span.to(), 16.0, edge)?;
            step(&mut rate, span.to(), lower::RATE as f32, edge)?;
        }
        Some(Box::new((bits, rate)))
    };
    let floor = {
        let mut l = Line::new();
        if let Some(hz) = world.break_floor() {
            l.to(Q::ZERO, hz)?;
        }
        l
    };
    // (The other break's top rolled off as the lead's is, where it is
    // played up three semitones or more: a record sped up is brittle; one
    // near its own speed keeps its air.)
    let mut other_lp = Line::new();
    let up = match other.fit {
        Fit::Record => 12.0 * (f64::from(p.bpm) / other.take.bpm.get()).log2(),
        Fit::Hybrid { semis } => f64::from(semis),
    };
    if up >= 3.0 {
        other_lp.to(Q::ZERO, open)?;
    }
    let levels = world.levels();
    // (A noise break's own floor at 150 Hz: its distorted kick doubled the
    // sub, and at half speed it thudded at 34 Hz.)
    let noise_floor = {
        let mut l = Line::new();
        l.to(Q::ZERO, world.break_floor().unwrap_or(0.0).max(150.0))?;
        l
    };
    let floor_of = |f: Family| match f {
        Family::Noise => noise_floor.clone(),
        _ => floor.clone(),
    };
    // Where each part stands in the world's room (m across, away from the
    // wall behind the pair, and up; the pair is at 3, 1, 1.6): the two
    // drummers either side with the third break behind them, the lead in
    // front, the band and the pads at the back. None where the world has
    // no such room. The kick, the barrage and the sub stand nowhere: dry.
    let stand = |name: &str| -> Option<[f32; 3]> {
        world.stage()?;
        match name {
            "lead break" => Some([2.2, 3.2, 1.0]),
            "other break" => Some([3.8, 3.2, 1.0]),
            "third break" => Some([3.0, 3.8, 1.0]),
            "theme lead" | "theme octave" => Some([3.0, 2.2, 1.4]),
            "hook" => Some([3.6, 2.4, 1.4]),
            "theme band" => Some([1.4, 3.6, 1.2]),
            "theme pad" => Some([4.8, 4.2, 1.2]),
            "pad" => Some([1.0, 4.4, 1.5]),
            "riser" => Some([3.0, 4.6, 2.0]),
            _ => None,
        }
    };
    let deck = |name: &str, level: f32, lowpass: Line, highpass: Line| {
        Out::Strip(Strip {
            lowpass,
            highpass,
            crush: crushed.clone(),
            ..Strip::plain(Track {
                level,
                place: stand(name),
                room: Some(-20.0),
                bell: Some(fx::desk::Bell {
                    hz: 205.0,
                    q: 1.2,
                    db: 1.6,
                }),
                ..Track::LOW
            })
        })
    };
    let mut publish_deck = |name, take, phrases, fit, level, lp, hp| -> Result<(), Refused> {
        score.tape(
            name,
            &[whole, Breaks, Contrast, Edits, Form],
            // (A break's plays are kept inside their slices: chopped, a
            // play read on into the next drum on the reel, a click after
            // the sixteenth, and a swung slice struck the next drum early.)
            Tape { take, grid: Q::sixteenths(1), phrases, fit, inside: true },
            deck(name, level + levels.decks, lp, hp),
        )?;
        Ok(())
    };
    publish_deck("lead break", lead.take, w.lead, lead.fit, lead.family.level(), w.lead_lp, floor_of(lead.family))?;
    publish_deck("other break", other.take, w.other, other.fit, other.family.level(), other_lp, floor_of(other.family))?;
    // (Every song has the part: where it has no third break, its take is
    // silent and it plays nothing.)
    let third_part = match third {
        Some(b) => (b.take, b.fit, b.family.level(), floor_of(b.family)),
        None => {
            w.third.clear();
            (
                Take {
                    bpm: Bpm::whole(p.bpm)?,
                    players: Vec::new(),
                    chain: world.theme_chain(),
                    length: Q::BAR,
                    tail: Q::ZERO,
                    marks: Vec::new(),
                },
                Fit::Record,
                0.0,
                floor.clone(),
            )
        }
    };
    let mut third_lp = Line::new();
    third_lp.to(Q::ZERO, open)?;
    publish_deck("third break", third_part.0, w.third, third_part.1, third_part.2, third_lp, third_part.3)?;
    let take = |players: Vec<Box<dyn Voice>>, marks: Vec<(Q, Mark)>| -> Result<Take, Refused> {
        Ok(Take {
            bpm: Bpm::whole(p.bpm)?,
            players,
            chain: world.theme_chain(),
            length: Q::bars(8),
            tail: Q::BAR,
            marks,
        })
    };
    let mut all = vec![theme.lead.clone()];
    all.extend(theme.band.iter().cloned());
    all.extend(theme.pad.iter().cloned());
    let mut all_marks = [
        theme.lead_marks.clone(),
        theme.band_marks.clone(),
        theme.pad_marks.clone(),
    ]
    .concat();
    all_marks.sort_by_key(|m| m.0);
    let hook_take = take(all, all_marks)?;
    // (Every song has both parts: where the world has no octave or no pad,
    // the part's take is silent and it plays nothing.)
    let octave_take = match theme.octave {
        Some(o) => take(vec![o], theme.lead_marks.clone())?,
        None => {
            w.theme_octave.clear();
            take(Vec::new(), Vec::new())?
        }
    };
    let pad_take = match theme.pad {
        Some(o) => take(vec![o], theme.pad_marks)?,
        None => {
            w.theme_pad.clear();
            take(Vec::new(), Vec::new())?
        }
    };
    let lead_take = take(vec![theme.lead], theme.lead_marks)?;
    let band_take = take(theme.band, theme.band_marks)?;
    let played = |name: &str, level: f32, lowpass: Line| {
        Out::Strip(Strip {
            lowpass,
            ..Strip::plain(Track {
                level,
                place: stand(name),
                room: Some(levels.room),
                width: 1.2,
                ..Track::PLAIN
            })
        })
    };
    let theme_groups = &[whole, Contrast, Edits, Form];
    let all_groups = &[whole, Breaks, Contrast, Edits, Form];
    // (The lead's octave 4 dB under it; the pad at the band's level.)
    for (name, groups, take, phrases, level, lp) in [
        ("theme lead", &theme_groups[..], lead_take, w.theme_lead, levels.lead + theme.lift, Line::new()),
        ("theme band", &theme_groups[..], band_take, w.theme_band, levels.band, Line::new()),
        ("theme octave", &theme_groups[..], octave_take, w.theme_octave, levels.lead - 4.0 + theme.lift, Line::new()),
        ("theme pad", &theme_groups[..], pad_take, w.theme_pad, levels.band, Line::new()),
        ("hook", &all_groups[..], hook_take, w.hook, levels.hook, w.hook_lp),
    ] {
        score.tape(
            name,
            groups,
            Tape { take, fit: Fit::Record, grid: Q::sixteenths(1), phrases, inside: false },
            played(name, level, lp),
        )?;
    }
    let silent = |level: f32, plain: Track, spans: &[Span]| {
        Out::Strip(Strip {
            silent: spans.to_vec(),
            ..Strip::plain(Track { level, ..plain })
        })
    };
    let sound = match p.kick {
        KickSound::Gabber => gabber::GABBER,
        KickSound::Hard => gabber::HARDKICK,
        KickSound::Boom => gabber::BOOM,
        KickSound::Punch => gabber::PUNCH,
        KickSound::DistortedPunch => gabber::DISTORTED_PUNCH,
        KickSound::Speedcore => gabber::SPEEDCORE,
        KickSound::Terror => gabber::TERROR,
    };
    // (A barrage's hits, each shorter than a sixteenth, on a kick of their
    // own cut at each note's end; the kick's other hits ring as they did.)
    let (barrage, kicks): (Vec<_>, Vec<_>) =
        (w.kick.into_iter()).partition(|n| n.len < Q::sixteenths(1));
    score.cut_kick(
        "barrage",
        &[whole, Breaks, Contrast, Edits, Form],
        Voiced {
            recipe: Gabber::new(sound),
            notes: barrage,
            pitch: Some(Gabber::PITCH),
            levels: vec![(Gabber::SUB, -30.0)],
        },
        silent(-9.0, Track::LOW, &kick_quiet),
    )?;
    let kick = score.voiced(
        "kick",
        &[whole, Breaks, Contrast, Edits, Form],
        Voiced {
            recipe: Gabber::new(sound),
            notes: kicks,
            pitch: Some(Gabber::PITCH),
            // (Its own clean sub out: the 808 is the sub, and the two on one
            // pitch cancel or boom beat to beat.)
            levels: vec![(Gabber::SUB, -30.0)],
        },
        silent(-9.0, Track::LOW, &kick_quiet),
    )?;
    let sub = score.voiced(
        "sub",
        // (It follows the break's kick slices where its line does.)
        &[whole, Breaks, Contrast, Edits, Form],
        Voiced {
            recipe: Band::new(if world == World::Neurofunk {
                band::REESE
            } else {
                band::SUB_808
            }),
            notes: w.sub,
            pitch: Some(Band::PITCH),
            levels: Vec::new(),
        },
        silent(world.sub(), Track::LOW, &sub_quiet),
    )?;
    // (The two are on one note and know nothing of each other's phase.
    // Where the kick is the louder of them in the bottom (a gabber or a
    // hard kick over the 808, the witch's boom) the sub ducks under its
    // body, and both get back the bottom that costs: by the `lowpair`
    // example, the pair's level from stroke to stroke spreads 0.8 to 1.5
    // dB for 2.0 to 2.2 untreated, at the same bottom. Where the sub is
    // the louder (the other worlds' punches and booms) a duck takes the
    // louder away, and where they hardly coincide (metal) there is
    // nothing to cure: there they pass as they come.)
    let (cure, lift) = match world {
        World::Dark => (Cure::Duck, 2.0),
        World::Neurofunk => (Cure::Duck, 1.5),
        World::Mashcore | World::Witch => (Cure::Duck, 2.5),
        _ => (Cure::Off, 0.0),
    };
    score.meet(kick, sub, cure, lift)?;
    score.pads(
        "pad",
        &[whole, Contrast, Edits, Form],
        Pads {
            setting: pad::DARK.pad,
            notes: w.pad,
            out: silent(
                levels.pad,
                Track {
                    place: stand("pad"),
                    room: Some(-8.0),
                    width: 1.4,
                    ..Track::PLAIN
                },
                &pad_quiet,
            ),
        },
    )?;
    score.voiced(
        "riser",
        // (It falls silent through the lane's stops and cuts: it reads what
        // makes them.)
        &[whole, Breaks, Edits, Form],
        Voiced {
            recipe: Riser::new(riser::NOISE),
            notes: w.rise,
            pitch: Some(Riser::PITCH),
            levels: Vec::new(),
        },
        silent(
            -14.0,
            Track {
                place: stand("riser"),
                room: Some(-10.0),
                ..Track::PLAIN
            },
            &kick_quiet,
        ),
    )?;
    let mut cues = w.cues;
    cues.sort_by_key(|c| c.span.from());
    score.publish_moves(cues);
    // Each handover, named on its section's last bar.
    let mut said = Vec::new();
    for (s, way) in p.secs.iter().zip(&handovers) {
        if let Some(w) = way {
            said.push((s.span.to().minus(Q::BAR)?, w.said()));
        }
    }
    score.publish_said(said);
    if let Some(hz) = score_harmony {
        score.harmonized(hz);
    }
    score.drew("world", format!("{world:?}"));
    score.drew("form", p.form.to_string());
    let theme_played: Vec<String> = (p.secs.iter().zip(&recasts).zip(&fights))
        .filter(|((s, _), fight)| {
            **fight
                || matches!(
                    s.kind,
                    Sec::Mislead | Sec::Breakdown | Sec::Outro | Sec::Slam
                )
        })
        .map(|((s, r), _)| format!("{} {r:?}", s.kind.name()))
        .collect();
    let theme_played: Vec<String> = match set.newest {
        false => theme_played,
        true => (p.secs.iter().zip(&turns).zip(&recasts))
            .zip(&fights)
            .filter(|(((s, _), _), fight)| {
                **fight
                    || matches!(
                        s.kind,
                        Sec::Mislead | Sec::Breakdown | Sec::Outro | Sec::Slam
                    )
            })
            .map(|(((s, (_, devs)), r), _)| match devs {
                0 => format!("{} {r:?}", s.kind.name()),
                n => format!(
                    "{} {}",
                    s.kind.name(),
                    (cells.order.iter().take(*n))
                        .map(|o| format!("{o:?}"))
                        .collect::<Vec<_>>()
                        .join("+")
                ),
            })
            .collect(),
    };
    score.drew("theme", theme_played.join(", "));
    let bass: Vec<String> = (p.secs.iter().zip(&lines).zip(&riffs))
        .filter(|((s, _), _)| s.kind.heat().is_some())
        .map(|((s, l), (_, devs))| match devs {
            0 => format!("{} {l:?}", s.kind.name()),
            n => format!(
                "{} {l:?} {}",
                s.kind.name(),
                (cells.order.iter().take(*n))
                    .map(|o| format!("{o:?}"))
                    .collect::<Vec<_>>()
                    .join("+")
            ),
        })
        .collect();
    score.drew("bass", bass.join(", "));
    let hooked: Vec<String> = (p.secs.iter().zip(&hooks))
        .filter(|(s, _)| s.kind.heat().is_some())
        .map(|(s, h)| format!("{} {h:?}", s.kind.name()))
        .collect();
    score.drew("hook", hooked.join(", "));
    let built: Vec<String> = builds.iter().flatten().map(|b| format!("{b:?}")).collect();
    score.drew("builds", built.join(", "));
    score.drew("quiet moves", quiets.join(", "));
    let mut treats = Vec::new();
    let treated: Vec<String> = (p.secs.iter().enumerate())
        .filter_map(|(k, s)| {
            let mut t = Vec::new();
            if let Some(r) = crushed_again(k) {
                t.push(if r == 0 { "crushed" } else { "crushed deeper" });
            }
            if pedals.get(k) == Some(&true) {
                t.push("pedal");
            }
            if doubled.get(k) == Some(&true) {
                t.push("doubled");
            }
            if layered.get(k) == Some(&true) {
                t.push("hats layered");
            }
            // (A slam come back strikes snare first.)
            if s.kind == Sec::Slam && slams_before.get(k).is_some_and(|n| n % 2 == 1) {
                t.push("turned round");
            }
            treats.extend(t.iter().map(|w| (s.span.from(), *w)));
            if falls == Some(k) {
                treats.push((s.span.from(), "falling fragments"));
            }
            // (The theme as the cells' operations turned it here, for a
            // view: each operation in words.)
            if set.newest
                && let Some((_, n)) = turns.get(k)
            {
                let turned = (cells.order.iter().take(*n)).map(|o| match o {
                    CellOp::Fragment => "theme: its first two bars",
                    CellOp::Retrograde => "theme: bars reversed",
                    CellOp::Displace => "theme: answer first",
                    CellOp::Sequence => "theme: up an octave",
                });
                treats.extend(turned.map(|w| (s.span.from(), w)));
            }
            (!t.is_empty()).then(|| format!("{} {}", s.kind.name(), t.join("+")))
        })
        .collect();
    score.drew("treated", treated.join(", "));
    score.publish_treated(treats);
    // What came round again and moved: each hard section's return, and
    // each handover into a kind handed into before.
    let mut again: Vec<String> = (p.secs.iter().zip(&round))
        .filter(|(s, r)| s.kind.heat().is_some() && **r > 0)
        .map(|(s, r)| format!("{} {}", s.kind.name(), r + 1))
        .collect();
    again.extend(
        (p.secs.iter().enumerate())
            .filter(|(k, _)| handed_again(*k) > 0)
            .filter_map(|(k, s)| {
                let way = handovers.get(k).copied().flatten()?;
                let next = p.secs.get(k + 1)?.kind.name();
                Some(format!(
                    "{way:?} from the {} into the {next}, {} times",
                    s.kind.name(),
                    handed_again(k) + 1
                ))
            }),
    );
    score.drew("each time", again.join(", "));
    let drawn_cells: Vec<String> = (cells.cells.iter())
        .map(|c| {
            (c.iter())
                .map(|m| format!("{:?} {}-{}", m.kind(), m.from, m.to()))
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .collect();
    score.drew(
        "falls",
        match falls.and_then(|k| p.secs.get(k)) {
            Some(s) => format!("{} from bar {}", s.kind.name(), s.span.from().floor() + 1),
            None => "none".to_string(),
        },
    );
    score.drew(
        "nest",
        match nest {
            Some(x) => format!("{x:?} | {}", nest_said.join(", ")),
            None => "none".to_string(),
        },
    );
    score.drew(
        "cells",
        format!("{} | {}", drawn_cells.join("; "), cell_said.join(", ")),
    );
    score.drew(
        "mode",
        format!(
            "{} {}",
            h.mode(),
            [
                "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"
            ]
            .get(h.key as usize)
            .copied()
            .unwrap_or("?")
        ),
    );
    score.drew("lead break", format!("{lf:?}"));
    score.drew("other break", format!("{of:?}"));
    let [lead_body, other_body, third_body] = bodies;
    score.drew("lead body", lead_body);
    score.drew("other body", other_body);
    score.drew("third body", third_body);
    score.drew(
        "third break",
        third_family.map_or("none".to_string(), |f| format!("{f:?}")),
    );
    score.drew("kick", format!("{:?}", p.kick));
    score.drew("lead", theme.voice.to_string());
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaths_never_straddle_sections() {
        let mut start = 0;
        for len in 1..=24 {
            for i in 0..len {
                let (first, offset) = breath_position(i, start + i);
                assert!((start..start + len).contains(&first));
                assert_eq!((first - start) % 4, 0);
                assert!(offset < 4);
                assert_eq!(first + offset as i64, start + i);
            }
            start += len;
        }
    }

    /// The ear's bounds on a nest, from what it plays at every tempo where
    /// it may be drawn: three to six outer laps, ending on the bar line (the
    /// next bar's beat 1), its pitch moving one way, no lap of its repeats
    /// under 100 ms but a stutter's first beat, its crush only deeper and
    /// never under 3 bits.
    #[test]
    fn a_nest_keeps_the_ears_bounds() {
        for bpm in (60..=260).step_by(5) {
            let bpm = f64::from(bpm);
            let sixteenth = 15_000.0 / bpm;
            for nest in NESTS {
                let Some(a) = nest.act(bpm) else {
                    continue;
                };
                let mut ground: Bar = (0..16).collect();
                let plays = a.on_bar(&mut ground, 64);
                let laps = a.len / a.each.map_or(a.len, |e| e.lap);
                assert!((3..=6).contains(&laps), "{bpm} bpm {nest:?}: {laps} laps");
                assert_eq!(
                    a.from + a.len,
                    16,
                    "{bpm} bpm {nest:?}: not landing on the bar line"
                );
                assert_eq!(
                    plays.last().map(|p| p.step + p.steps),
                    Some(16),
                    "{bpm} bpm {nest:?}"
                );
                let pitches: Vec<f32> = (plays.iter())
                    .map(|p| {
                        (p.edits.iter())
                            .find_map(|e| match e {
                                Edit::Pitch(x) => Some(*x),
                                _ => None,
                            })
                            .unwrap_or(0.0)
                    })
                    .collect();
                let up = pitches.windows(2).all(|w| w[1] >= w[0]);
                let down = pitches.windows(2).all(|w| w[1] <= w[0]);
                assert!(
                    up || down,
                    "{bpm} bpm {nest:?}: pitch turns round {pitches:?}"
                );
                assert!(
                    pitches.iter().all(|x| x.abs() <= 12.0),
                    "{bpm} bpm {nest:?}: past an octave"
                );
                for (j, p) in plays.iter().enumerate() {
                    let strokes = (p.edits.iter())
                        .find_map(|e| match e {
                            Edit::Strike { n, .. } => Some(f64::from(*n)),
                            _ => None,
                        })
                        .unwrap_or(1.0);
                    let gap = f64::from(p.steps) * sixteenth / strokes;
                    assert!(
                        gap >= 100.0
                            || (j == 0
                                && gap > 40.0
                                && f64::from(p.steps) * sixteenth <= 4.0 * sixteenth + 1e-9),
                        "{bpm} bpm {nest:?}: a lap's gap of {gap:.0} ms"
                    );
                }
                let crush: Vec<f32> = (a.degrades(Q::ZERO, Q::sixteenths(1)).unwrap().iter())
                    .map(|c| c.1)
                    .collect();
                assert!(
                    crush.windows(2).all(|w| w[1] <= w[0]),
                    "{bpm} bpm {nest:?}: a crush eased"
                );
                assert!(
                    crush.iter().all(|b| *b >= 3.0),
                    "{bpm} bpm {nest:?}: under 3 bits"
                );
            }
        }
    }

    /// Flutter: no stroke run written into any tape of a song (a stutter, a
    /// roll, a build's roll, a nest's), and no gate's cells, sits between 40
    /// and 100 ms for more than a beat (the standing check: a roll held at 42 to 46 ms
    /// for a beat and a half, at m3a, m3b and m4). All worlds, seeds 1 to 3,
    /// 101, 202, 303 and the check's 529442 and 75741.
    #[test]
    fn no_strike_flutters_more_than_a_beat() {
        use crate::score::Part;
        for world in World::ALL {
            for seed in [1u64, 2, 3, 101, 202, 303, 529_442, 75_741, 530_080] {
                let set = BcSettings {
                    world: Some(world),
                    ..BcSettings::default()
                };
                let s = breakcore(&Takes::of(seed), &set).unwrap();
                let b = Bounds::at(s.chart.bpm.get());
                for (name, _, part) in s.parts() {
                    let Part::Tape { tape, .. } = part else {
                        continue;
                    };
                    for c in &tape.phrases {
                        for pl in &c.plays {
                            for e in &pl.edits {
                                if let Edit::Gate { cells, .. } = e {
                                    assert!(
                                        b.gates(*cells, pl.steps),
                                        "{world:?} {seed}: {name} at bar {:.2}: a gate of {cells} cells over {} steps",
                                        c.at.to_f64(),
                                        pl.steps
                                    );
                                }
                                if let Edit::Strike { n, ratio, .. } = e {
                                    let ms = b.flutter(*n, *ratio, pl.steps);
                                    let sec = (s.chart.sections.iter())
                                        .find(|x| x.span.from() <= c.at && c.at < x.span.to())
                                        .map_or("", |x| x.name);
                                    assert!(
                                        b.strikes(*n, *ratio, pl.steps),
                                        "{world:?} {seed}: {name} in the {sec} at bar {:.2} step {} for {}: {n} strokes, ratio {ratio:?}, flutter {ms:.0} ms",
                                        c.at.to_f64(),
                                        pl.step,
                                        pl.steps
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// A roll into a pitch lands on the bar's bass note: where its last
    /// stroke runs under 40 ms and it is retuned, the last stroke's rate is
    /// within 50 cents of the bass note in some octave; and most such rolls
    /// over 140 to 220 bpm, the bass notes MIDI 26 to 40 and lengths of one
    /// to three beats are retuned (the law cannot pass by tuning none).
    #[test]
    fn a_roll_into_a_pitch_lands_on_the_bass_note() {
        let (mut pitched, mut landed) = (0, 0);
        for bpm in (140..=220).step_by(10) {
            let b = Bounds::at(f64::from(bpm));
            for bass in 26..=40 {
                for len in [4u32, 6, 8, 12] {
                    for (a, z) in [(8, 32), (16, 32), (12, 24)] {
                        let m = Mv {
                            from: 16 - len,
                            len,
                            what: roll(a, z, len, 0.0),
                        };
                        let gap = |m: &Mv| match m.what {
                            What::Roll { strokes, ratio, .. } => {
                                let (n, r) = (i32::from(strokes), f64::from(ratio));
                                f64::from(m.len) * b.sixteenth * r.powi(n - 1) * (1.0 - r)
                                    / (1.0 - r.powi(n))
                            }
                            _ => f64::MAX,
                        };
                        if gap(&m) >= 40.0 {
                            continue;
                        }
                        pitched += 1;
                        let t = tuned(m, bass, b);
                        if t == m {
                            continue;
                        }
                        landed += 1;
                        let hz = 1000.0 / gap(&t);
                        let note = 69.0 + 12.0 * (hz / 440.0).log2();
                        let cents = 100.0 * ((note - f64::from(bass)).rem_euclid(12.0));
                        let off = cents.min(1200.0 - cents);
                        assert!(
                            off <= 50.0,
                            "{bpm} bpm, bass {bass}, {len} steps: {off:.0} cents off"
                        );
                    }
                }
            }
        }
        assert!(
            landed * 2 > pitched,
            "only {landed} of {pitched} rolls into a pitch were tuned"
        );
    }

    /// The next stamp guarded: in every world over forty songs, at least
    /// three in ten have no nest, no one nest is in more than one in ten,
    /// and the falling fragments are in a quarter at most (the panel's cap
    /// on one kind).
    #[test]
    fn no_nest_is_a_stamp() {
        use std::collections::BTreeMap;
        for world in World::ALL {
            let set = BcSettings {
                world: Some(world),
                ..BcSettings::default()
            };
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            let mut falls = 0;
            for seed in 1..=40u64 {
                let s = breakcore(&Takes::of(seed), &set).unwrap();
                falls += usize::from(s.drawn().iter().any(|d| d.0 == "falls" && d.1 != "none"));
                let nest = (s.drawn().iter())
                    .find(|d| d.0 == "nest")
                    .map_or("none".to_string(), |d| {
                        d.1.split(" | ").next().unwrap_or("none").to_string()
                    });
                *seen.entry(nest).or_default() += 1;
            }
            assert!(
                falls <= 10,
                "{world:?}: falling fragments in {falls} of 40 songs"
            );
            let none = seen.get("none").copied().unwrap_or(0);
            assert!(
                none >= 12,
                "{world:?}: only {none} of 40 songs have no nest ({seen:?})"
            );
            for (nest, n) in seen.iter().filter(|x| x.0 != "none") {
                assert!(*n <= 4, "{world:?}: {nest} in {n} of 40 songs");
            }
        }
    }

    /// Memory: a song's cells are each heard intact twice before anything
    /// is done to them, then each time with one operation more, and none
    /// more than six times (two intact, four developed).
    #[test]
    fn a_cell_is_heard_intact_twice_then_developed_one_operation_at_a_time() {
        let hand: Vec<(Kind, u32)> = KINDS.iter().map(|k| (*k, 1)).collect();
        for seed in 1..=20u64 {
            let t = Takes::<BcGroup>::of(seed);
            let editor = Editor {
                t: &t,
                hand: &hand,
                mayhem: 0.5,
                density: 0.5,
                bounds: Bounds::at(180.0),
            };
            let mut cells = Cells::draw(&t, &editor).unwrap();
            let drawn = cells.cells.clone();
            let mut heard: Vec<Vec<usize>> = vec![Vec::new(); drawn.len()];
            for i in 0..2000 {
                let Some((moves, devs)) = cells.at(i) else {
                    continue;
                };
                let c = (0..drawn.len())
                    .find(|c| {
                        heard[*c].len() < 6 && (cells.heard[*c] as usize) == heard[*c].len() + 1
                    })
                    .unwrap();
                let n = heard[c].len();
                if n < 2 {
                    assert_eq!(devs, 0, "seed {seed}: cell {c} developed on hearing {n}");
                    assert_eq!(
                        moves, drawn[c],
                        "seed {seed}: cell {c} not intact on hearing {n}"
                    );
                } else {
                    assert_eq!(devs, n - 1, "seed {seed}: cell {c} not one operation on");
                }
                heard[c].push(devs);
            }
            for (c, h) in heard.iter().enumerate() {
                assert!(
                    h.len() <= 6,
                    "seed {seed}: cell {c} heard {} times",
                    h.len()
                );
            }
            // (The same operations on the bass riff keep it a riff: inside
            // its two bars, no note over the next.)
            let mut riff = bass_riff(&t).unwrap();
            for op in &cells.order {
                riff = op.on_riff(&riff);
                assert!(!riff.is_empty(), "seed {seed}: {op:?} emptied the riff");
                for (a, b) in riff.iter().zip(riff.iter().skip(1)) {
                    assert!(
                        a.0 + a.1 <= b.0,
                        "seed {seed}: {op:?} laid {a:?} over {b:?}"
                    );
                }
                assert!(
                    riff.iter().all(|n| n.0 + n.1 <= 32),
                    "seed {seed}: {op:?} ran off the riff"
                );
            }
        }
    }
}
