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
//! of their own: some leaned on, two all but never made; how many a bar by
//! the section's heat. Every move is published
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
mod arrange;
mod drums;
mod live;
mod mix;
mod notes;
mod stems;
use arrange::{Breaks, Deck, Pass};
use drums::{Beat, Edits};
mod form;
use crate::pattern::body;
use form::plan;
mod contrast;
mod grooves;
mod world;

pub use world::World;
use world::{Rewrite, Writer};

use crate::pattern::draw::{Draw, Key};
use crate::pattern::form::{Line, Placed, Section, sections};
use crate::pattern::lane::{self, Cue, Gesture};
use crate::pattern::lower;
use crate::pattern::score::Harmonized;
use crate::pattern::score::{
    Bpm, Chain, Chart, Cuts, Desk, Edit, Fit, Glide, Mark, Out, Pads, Pitch, Play, Score,
    Section as Marked, Sounding, Strip, Swelled, Take, Tape, Vel, Voice, Voiced,
};
use crate::pattern::time::{Q, Refused, Span, refuse};
use act::{Act, Again, Bounds, Each};
use contrast::{Harmony, Theme};
use world::WorldSpec;

const EDGE: Q = Q::ratio::<1, 512>();
const TICK: Q = Q::ratio::<1, 256>();
use synth::fx::desk::Track;
use synth::instruments::node::band::Band;
use synth::instruments::node::kit::{self, Drum, Kit, KitPreset, Stroke};
use synth::instruments::node::{Boom, Gabber, Riser, Sweep, Tone, gabber, pad, riser};

crate::pattern::draw::decisions! {
    pub enum D {
        "world" => { World => "world" },
        "breaks" => {
            TakeTempo => "take tempo", Swing => "swing", Kit => "kit", Tune => "tune",
            Ghosts => "ghosts", GhostKept => "ghost kept", GhostAdded => "ghost added",
            ExtraKick => "extra kick", ExtraKickAt => "extra kick at", ExtraKickBar => "extra kick bar",
            Fill => "fill", Crash => "crash", Loud => "loud", Room => "room", Press => "press",
            Drive => "drive", Wear => "wear", Lead => "lead", Other => "other", Third => "third",
            Habit => "habit", Body => "body",
        },
        "contrast" => {
            Key => "key", Scale => "scale", Fours => "fours", Twos => "twos", Cell => "cell",
            Melody => "melody", Plan => "plan", Home => "home", Swell => "swell", Close => "close",
            LeadVoice => "lead voice", Order => "order", Every => "every", Accents => "accents",
            FigureVoice => "figure voice", ChordVoice => "chord voice", PadVoice => "pad voice",
            Comp => "comp", Counter => "counter", Bell => "bell", BassCell => "bass cell",
            BassAway => "bass away",
        },
        "edits" => {
            Origin => "origin", Ops => "ops", Motif => "motif", Op => "op", Swap => "swap",
            Put => "put", PutWhat => "put what", Double => "double", Borrow => "borrow",
            BorrowFrom => "borrow from", Source => "source", OwnFill => "own fill", Shape => "shape",
            Hand => "hand", Struck => "struck", Count => "count", Move => "move", Len => "len",
            Place => "place", Div => "div", Contour => "contour", Rate => "rate", Bend => "bend",
            Mask => "mask", Power => "power", Answer => "answer", Handover => "handover",
            Way => "way", Stab => "stab", Quiet => "quiet",
        },
        "form" => {
            Tempo => "tempo", Opening => "opening", Tease => "tease", KickSound => "kick sound",
            KickMode => "kick mode", KickEnding => "kick ending", KickClose => "kick close",
            Finale => "finale", Form => "form", Ending => "ending", Length => "length",
            More => "more", Odd => "odd", Recast => "recast",
            Bars => "bars",
            Fights => "fights", Builds => "builds", Hooks => "hooks", Treat => "treat",
            BassLine => "bass line",
        },
    }
}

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
    Amen = 1,
    Machine = 2,
    Doom = 3,
    Trap = 4,
    HalfTime = 5,
    Noise = 6,
    Gravity = 7,
    Stomp = 8,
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
    None = 1,
    Toms = 2,
    Rush = 3,
    Open = 4,
}

impl Key for Fill {
    fn key(self) -> u64 {
        self as u64
    }
}

/// One performance of a break: the record's bars as this drummer plays
/// them, or the groove he writes; maybe a crash on its first beat, each
/// stroke a little louder or softer than written.
fn perform(t: &Draw, f: Family) -> Result<Vec<Hit>, Refused> {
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
fn copied(t: &Draw, f: Family, salt: i64) -> Result<Vec<Hit>, Refused> {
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
    t: &Draw,
    f: Family,
    hits: &[Hit],
    (bpm, swing): (u32, i64),
) -> (Vec<(Hit, i64)>, String) {
    if matches!(f, Family::Machine | Family::Trap | Family::Noise) {
        let heard = hits.iter().map(|h| (*h, 32 * h.late)).collect();
        return (
            heard,
            format!("a machine, {} strokes as written", hits.len()),
        );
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
        let ghost = (p.played.iter()).find(|y| y.step == x.step && y.from.is_none() && !y.rebound);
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
        if drummer.gravity {
            ", the gravity roll"
        } else {
            ""
        },
    );
    (heard, said)
}

/// A break as a take: the kit at the break's tempo (drawn inside its
/// drummer's range and what the song's tempo allows the record to be
/// played up), swung, played by its drummer's body, through the recording
/// chain, with what each stroke is; and the strokes heard, and what the
/// body did.
fn take(
    t: &Draw,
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
    let kits = world.spec().kits.unwrap_or_else(|| f.kits());
    let preset: KitPreset = *t.pick(D::Kit, salt, kits)?.preset();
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
    let r = world.spec();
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
        self as u64
    }
}

/// A drummer's kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kits {
    Stage = 1,
    Tight = 2,
    Tr909 = 3,
    Tr808 = 4,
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
        self as u64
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

fn performed(t: &Draw, f: Family, world: World, song_bpm: u32) -> Result<Break, Refused> {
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
}

/// How a bar of a take is reworked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    /// Two beats change places.
    Swap = 1,
    /// A kick, a ghost or a snare of the take put where none was.
    Put = 2,
    /// The last snare pushed an eighth late.
    Push = 3,
    /// A drum struck again on the sixteenth after it.
    Double = 4,
    /// A beat taken from another bar of the take.
    Borrow = 5,
}

impl Key for Op {
    fn key(self) -> u64 {
        self as u64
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
    t: &'a Draw,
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
fn chop(t: &Draw, b: &Break, salt: i64, not: Option<usize>) -> Result<Chop, Refused> {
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
    Ok(Chop {
        origin,
        call,
        answer,
        third,
        half,
        turn,
    })
}

/// A chop come back for the `nth` time (`breakcore-a/src/edits.rs`
/// `again`): the same chop with one thing more done to its call, its
/// answer and its third (two from its second return), what is done
/// turning from return to return, its call never the same as before.
fn again(t: &Draw, b: &Break, chop: &Chop, nth: u32) -> Result<Chop, Refused> {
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
    Ok(back)
}

impl Chop {
    /// Bar `i` of the chop's sentences: call, answer, third, and the
    /// ending, half a phrase's in the first sentence of each two and a
    /// phrase's in the second.
    fn bar(&self, i: i64) -> &Bar {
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
    Stutter = 1,
    Roll = 2,
    Threes = 3,
    Loop = 4,
    Reverse = 5,
    Staircase = 6,
    Repitch = 7,
    Smear = 8,
    Stop = 9,
    Gate = 10,
    Crush = 11,
    Cut = 12,
    Swap = 13,
    Barrage = 14,
}

impl Key for Kind {
    fn key(self) -> u64 {
        self as u64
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
fn hand(t: &Draw, world: World) -> Result<Vec<(Kind, u32)>, Refused> {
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
            let lean = world
                .spec()
                .lean
                .iter()
                .find(|x| x.0 == *k)
                .map_or(1.0, |x| x.1);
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
    Displace = 1,
    /// Its pitched moves two semitones on (a loop's step, a staircase's,
    /// a repitch).
    Sequence = 2,
    /// Its moves mirrored in the bar: what ended it begins it.
    Retrograde = 3,
    /// Cut to its first move.
    Fragment = 4,
}

impl Key for CellOp {
    fn key(self) -> u64 {
        self as u64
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
    fn draw(t: &Draw, editor: &Editor) -> Result<Cells, Refused> {
        let n = *t.pick(D::Motif, 0, &[(1usize, 1), (2, 1)])?;
        let mut cells = Vec::new();
        for c in 0..n as i64 {
            // (Drawn as a hot bar inside a sentence is, cut to its first
            // two moves: a short group.)
            let mut moves = editor.bar(0.95, 2, -1 - c, &[])?;
            moves.sort_by_key(|m| m.from);
            moves.truncate(2);
            if !moves.is_empty() {
                cells.push(moves);
            }
        }
        let order = arrange::deal(
            t,
            D::Motif,
            10,
            [
                CellOp::Displace,
                CellOp::Sequence,
                CellOp::Retrograde,
                CellOp::Fragment,
            ],
        )?;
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

/// What a bar's moves are drawn from.
struct Editor<'a> {
    t: &'a Draw,
    hand: &'a [(Kind, u32)],
    bounds: Bounds,
}

impl Editor<'_> {
    /// The moves of bar `i` of a section of `heat` (bar `bar` of the
    /// song): how many by the heat; each of a
    /// kind the hand draws (none twice), placed by where the bar is in its
    /// sentence; none where the bar before made the same at the same place.
    fn bar(&self, heat: f64, i: i64, bar: i64, before: &[Mv]) -> Result<Vec<Mv>, Refused> {
        let t = self.t;
        let budget = (0.4 + 3.2 * heat) * 0.9;
        let least = usize::from(heat >= 0.85);
        let n = ((budget + t.unit(D::Count, bar) - 0.5).round().max(0.0) as usize).clamp(least, 5);
        let mut weights: Vec<(Kind, u32)> = self.hand.to_vec();
        // (No cut and no barrage in a section's first four bars.)
        if i < 4 {
            weights.retain(|x| !matches!(x.0, Kind::Cut | Kind::Barrage));
        }
        let mut moves: Vec<Mv> = Vec::new();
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
    /// kind and a place that suits the length.
    fn draw(
        &self,
        kind: Kind,
        (lo, hi, fill): (u32, u32, bool),
        taken: &[Mv],
        before: &[Mv],
        at: i64,
    ) -> Result<Option<Mv>, Refused> {
        let t = self.t;
        let lens: &[(u32, f64)] = match kind {
            Kind::Stutter => &[(1, 2.0), (2, 3.0), (3, 2.0), (4, 2.0), (6, 0.5), (8, 0.5)],
            Kind::Roll => &[(2, 1.0), (3, 1.0), (4, 3.0), (6, 1.5), (8, 2.0)],
            Kind::Threes => &[(6, 1.0), (8, 3.0), (12, 1.0), (16, 0.5)],
            Kind::Loop => &[(6, 2.0), (8, 3.0), (10, 1.0)],
            Kind::Reverse => &[(2, 2.0), (3, 1.0), (4, 2.0)],
            Kind::Staircase => &[(6, 1.0), (8, 3.0)],
            Kind::Repitch => &[(2, 2.0), (4, 3.0), (5, 1.0), (8, 1.0)],
            Kind::Smear => &[(2, 2.0), (3, 2.0), (4, 2.0)],
            Kind::Stop => &[(4, 2.0), (6, 1.0), (8, 2.0)],
            Kind::Gate => &[(4, 3.0), (8, 2.0)],
            Kind::Crush => &[(4, 2.0), (8, 2.0), (16, 1.0)],
            Kind::Cut => &[(2, 2.0), (4, 2.0), (6, 1.0)],
            Kind::Swap => &[(2, 2.0), (4, 3.0), (8, 1.0)],
            Kind::Barrage => &[(8, 3.0), (12, 1.5), (16, 1.0)],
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
        // Where: a gate, a crush and a barrage start on a beat; a roll and
        // a reverse end on one; a short cut and a stop end the bar;
        // nothing runs past it, or over another move, or where the bar
        // before made the same.
        let fine = |from: &u32| {
            let to = from + len;
            let on_beat =
                !matches!(kind, Kind::Gate | Kind::Crush | Kind::Barrage) || from.is_multiple_of(4);
            let ends = match kind {
                Kind::Roll | Kind::Reverse => to.is_multiple_of(4),
                Kind::Cut => to == 16 || len >= 4,
                Kind::Stop => to == 16,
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
        let what = self.shape(kind, len, at)?;
        let m = Mv { from, len, what };
        // Where the ear's bounds refuse it, another kind is drawn.
        Ok(m.act().fits(self.bounds).then_some(m))
    }

    fn strikes(&self, kind: Kind, len: u32, at: i64) -> Result<What, Refused> {
        let t = self.t;
        if kind == Kind::Stutter {
            // (Strokes a beat; six only where they come out whole.)
            let divs: &[(u32, f64)] = match len {
                1 => &[(8, 3.0), (16, 1.5), (12, 1.0)],
                2 => &[(8, 3.0), (16, 1.5), (12, 1.0), (6, 1.0)],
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
            return Ok(What::Stutter { strokes, fall });
        }
        // Strokes a beat from and to; how far it falls (the song's
        // rolls all fall).
        let rates: &[((u32, u32), f64)] = match len {
            2 | 3 => &[((16, 16), 2.0), ((12, 12), 1.0), ((8, 16), 1.0)],
            _ => &[
                ((8, 16), 3.0),
                ((8, 32), 1.5),
                ((6, 12), 1.0),
                ((16, 32), 0.5),
            ],
        };
        let (a, b) = self.weighted(D::Rate, at, rates)?;
        let bends = [(0u32, w(3.0)), (12, w(2.0)), (7, w(1.0)), (5, w(1.4))];
        let bend = *t.pick(D::Bend, at, &bends)? as f32;
        Ok(roll(a, b, len, bend))
    }

    fn weighted<T: Copy>(&self, what: D, at: i64, among: &[(T, f64)]) -> Result<T, Refused> {
        let keyed: Vec<_> = among
            .iter()
            .enumerate()
            .map(|(i, (_, weight))| (i, w(*weight)))
            .collect();
        let i = *self.t.pick(what, at, &keyed)?;
        match among.get(i) {
            Some((value, _)) => Ok(*value),
            None => refuse("missing move choice"),
        }
    }
    fn shape(&self, kind: Kind, len: u32, at: i64) -> Result<What, Refused> {
        let t = self.t;
        let pick = |d, choices: &[(f32, f64)]| self.weighted(d, at, choices);
        Ok(match kind {
            Kind::Stutter | Kind::Roll => self.strikes(kind, len, at)?,
            Kind::Threes => What::Threes,
            Kind::Loop => What::Loop {
                len: if len == 10 {
                    5
                } else {
                    *t.pick(D::Div, at, &[(2u32, 1), (3, 2)])?
                },
                step: pick(D::Bend, &[(0.0, 2.0), (1.0, 1.5), (2.0, 1.0), (-1.0, 1.0)])?,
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
                )?,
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
                )?,
            },
            Kind::Smear => What::Smear,
            Kind::Stop => What::Stop {
                power: t.range(D::Power, at, 1.2, 2.2) as f32,
            },
            Kind::Gate => {
                // A beat's eight thirty-seconds: 3-3-2, every other one,
                // x.xx twice, long-short, xx.x twice.
                let masks = [(0x49u32, 1u32), (0x55, 1), (0xDD, 1), (0x37, 1), (0xBB, 1)];
                let one = *t.pick(D::Mask, at, &masks)?;
                let mask = (0..len / 4).fold(0u32, |acc, b| acc | (one << (8 * b)));
                What::Gate {
                    cells: (2 * len) as u8,
                    mask,
                }
            }
            Kind::Crush => What::Crush {
                bits: pick(D::Mask, &[(4.0, 1.5), (5.0, 1.0), (6.0, 1.5), (8.0, 1.0)])?,
                hold: pick(
                    D::Power,
                    &[
                        (2.0, 1.0),
                        (3.0, 1.0),
                        (4.0, 1.5),
                        (6.0, 1.0),
                        (8.0, 1.0),
                        (12.0, 0.5),
                    ],
                )?,
            },
            Kind::Cut => What::Cut,
            Kind::Swap => What::Swap,
            Kind::Barrage => What::Barrage {
                step: *t.pick(D::Bend, at, &[(1i32, 2), (-1, 2), (2, 1)])?,
            },
        })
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
    Roll = 1,
    /// A roll falling out of it.
    FallingRoll = 2,
    /// Threes, then a roll.
    ThreesRoll = 3,
    /// The bar halving: a loop of a beat, of half a beat rising, a rising
    /// stutter, a cut.
    Halving = 4,
    /// A cut, then the snare sucked backwards into the line.
    CutReverse = 5,
    /// The last beat smeared.
    Smear = 6,
    /// The kick alone in a barrage.
    Barrage = 7,
    /// The tape braked to a stop.
    Stop = 8,
    /// A falling stutter, then a cut.
    FallingStutter = 9,
    /// The other break for the last beats.
    Swap = 10,
    /// The other break cut short.
    SwapCut = 11,
    /// Threes into the line.
    Threes = 12,
    /// The bar's end silent.
    Silence = 13,
    /// The snare backwards into the line.
    Reverse = 14,
    /// A staircase falling, then a rising stutter.
    Staircase = 15,
    /// A snare struck in sixteenths, then thirty-seconds, rising.
    Rush = 16,
    /// The drummer's own last bar, his fill.
    Fill = 17,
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
        self as u64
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
    t: &Draw,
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
            stutter(12, 15, -1.0),
            mv(15, 16, What::Cut),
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
        Way::FallingStutter => vec![stutter(from.min(10), 14, 1.0), mv(14, 16, What::Cut)],
        Way::Swap => vec![mv(16 - 2 * back, 16, What::Swap)],
        Way::SwapCut => vec![mv(late - 2, 15, What::Swap), mv(15, 16, What::Cut)],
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
    Mislead = 1,
    /// The break's own fill, and the drop.
    Cold = 2,
    /// A riser over the hook, a bar of nothing, the drop.
    Rise = 3,
    /// The sub, the kick and the pad alone, then the drop.
    BassFirst = 4,
    /// The hook tape alone, opening from behind a low-pass, then the drop.
    HookFirst = 5,
}

impl Key for Opening {
    fn key(self) -> u64 {
        self as u64
    }
}

/// How the tease plays the break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tease {
    /// As it was played, from behind a low-pass opening slowly.
    Filtered = 1,
    /// At half speed, an octave down.
    Half = 2,
}

impl Key for Tease {
    fn key(self) -> u64 {
        self as u64
    }
}

/// The kick's figure in a hard section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KickMode {
    /// On every beat.
    Four = 1,
    /// A gallop of a beat's shape.
    Gallop = 2,
    /// Where the chop plays a kick.
    Layer = 3,
}

impl Key for KickMode {
    fn key(self) -> u64 {
        self as u64
    }
}

/// The synthetic kick's sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KickSound {
    Gabber = 1,
    Hard = 2,
    /// The 808's long boom (witch house's).
    Boom = 3,
    Punch = 4,
    DistortedPunch = 5,
    Speedcore = 6,
    Terror = 7,
}

impl Key for KickSound {
    fn key(self) -> u64 {
        self as u64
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
    /// What it is for, as any genre's sections say it.
    fn role(self) -> crate::pattern::score::Role {
        use crate::pattern::score::Role;
        match self {
            Sec::Mislead | Sec::Pickup | Sec::BassFirst | Sec::HookFirst => Role::Open,
            Sec::Tease | Sec::Breakdown | Sec::Half => Role::Quiet,
            Sec::Rise | Sec::Build | Sec::Slam => Role::Lift,
            Sec::Hole | Sec::FalseEnd => Role::Gap,
            Sec::Drop | Sec::Switch | Sec::Assault | Sec::Finale => Role::Hard,
            Sec::Outro | Sec::End | Sec::Unwind | Sec::Cadence => Role::Close,
        }
    }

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
/// (dB): the song's arc, as deep as the world's (its master arc). The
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
                (to + Sec::Build.level() * quiet - BUILD.0, to - BUILD.1)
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
    Sub = 1,
    Follow = 2,
    Riff = 3,
    Locked = 4,
}

impl Key for BassLine {
    fn key(self) -> u64 {
        self as u64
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
fn bass_riff(t: &Draw) -> Result<Vec<RiffNote>, Refused> {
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
    SnareRoll = 1,
    Halving = 2,
    Kicks = 3,
    Slam = 4,
}

impl Key for Build {
    fn key(self) -> u64 {
        self as u64
    }
}

/// A build's bar `left` bars before its last (`breakcore-a/src/edits.rs`
/// `build`, its rolls in strokes: a rise from 8 to 32 strokes a beat over
/// three and a half beats is 64 strokes, each 0.978 of the last).
fn build_moves(kind: Build, left: i64) -> Vec<Mv> {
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
            mv(0, 14, rise(64, 0.978, -12.0 / 64.0)),
            mv(14, 16, What::Cut),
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
        (Build::Kicks, 0) => vec![barrage(0, 14, 1), mv(14, 16, What::Cut)],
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
    Plain = 1,
    Octaves = 2,
    Thin = 3,
    LoopTwo = 4,
}

impl Key for Recast {
    fn key(self) -> u64 {
        self as u64
    }
}

/// What follows the finale: the last hit (after a short outro, now and
/// then), nothing at all, the break looped down under the theme to the
/// hit, or the theme's cadence alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Hit = 1,
    Cut = 2,
    Loop = 3,
    Cadence = 4,
}

impl Key for Ending {
    fn key(self) -> u64 {
        self as u64
    }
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
    t: &'a Draw,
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
    t: &Draw,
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

/// Keep the prefix of the phrase, cutting any play that crosses the join.
fn truncate(c: &mut Cuts, from: u32) {
    c.plays.retain(|pl| pl.step < from);
    for pl in &mut c.plays {
        pl.steps = pl.steps.min(from - pl.step);
    }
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

/// What a quiet section's bar may be given (`breakcore-a/src/edits.rs`
/// `quiet`): little. The break bursting into a long mislead's sixth bar;
/// a roll into the bar line or a burst over its second half against a
/// breakdown's odd bars; a reverse closing every fourth bar of a tease or
/// an outro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuietMove {
    Burst(u32),
    Roll,
    Reverse,
}

impl Key for QuietMove {
    fn key(self) -> u64 {
        match self {
            QuietMove::Burst(from) => 10 + u64::from(from),
            QuietMove::Roll => 1,
            QuietMove::Reverse => 2,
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

#[derive(Default)]
struct Drums {
    lead: Vec<Cuts>,
    other: Vec<Cuts>,
    third: Vec<Cuts>,
    cues: Vec<Cue>,
    /// Where the break decks are crushed: to so many bits, held so many
    /// samples.
    crush: Vec<(Span, f32, f32)>,
    lead_lp: Line,
}
#[derive(Default)]
struct Stems {
    lead: Vec<Cuts>,
    octave: Vec<Cuts>,
    band: Vec<Cuts>,
    pad: Vec<Cuts>,
    hook: Vec<Cuts>,
    hook_lp: Line,
}

#[derive(Default)]
struct Live {
    kick: Vec<Placed<Sounding<Boom>>>,
    sub: Vec<Placed<Sounding<Tone>>>,
    pad: Vec<Placed<Swelled>>,
    rise: Vec<Placed<Sounding<Sweep>>>,
    /// Where everything is silent.
    quiet: Vec<Span>,
}

/// Where a bar sits in both clocks, the section's and the song's.
#[derive(Clone, Copy)]
struct Position<'a> {
    s: &'a Pass<'a>,
    i: i64,
    n: i64,
    at: Q,
    bar: i64,
}

/// The editor plays the bar first. The recorded theme and the live band
/// answer what actually sounded, never each other's work in progress.
fn play_bars(
    passes: &[Pass],
    breaks: &Breaks,
    theme: &Theme,
    edits: &mut Edits,
    low: &Low,
    spec: &WorldSpec,
) -> Result<(Drums, Stems, Live), Refused> {
    let mut drums = Drums::default();
    let mut stems = Stems::default();
    let mut live = Live::default();
    let mut before = Vec::new();
    let mut previous = None;
    let end = passes.last().map_or(Q::ZERO, |s| s.span.to());
    let accents: Vec<_> = theme
        .lead
        .placed()
        .into_iter()
        .filter(|(_, _, v)| *v >= 0.9)
        .map(|(at, _, _)| at)
        .collect();
    for s in passes {
        live.arrival(s, previous)?;
        previous = Some(s.kind);
        let n = s.span.len()?.floor();
        for i in 0..n {
            let bar = s.span.from().floor() + i;
            let at = Q::bars(bar);
            let pos = Position { s, i, n, at, bar };
            let beat = if s.hard() {
                drums.hard(pos, edits, low, spec, breaks, &before)?
            } else {
                let backing = drums.backing(pos, breaks, &accents, low.p.tease, spec.open)?;
                if let (true, Some(way)) = (i == n - 1, s.way) {
                    drums.pickup(pos, way, &edits.editor, &breaks.other, spec.open)?
                } else {
                    drums.quiet(pos, low.t, spec.open, &mut edits.quiets)?;
                    backing
                }
            };
            for m in &beat.moves {
                drums.cues.push(Cue {
                    span: span_of(at, m)?,
                    what: m.gesture(),
                });
            }
            stems.bar(pos, &beat, low, spec.open)?;
            live.bar(pos, &beat, &before, low, spec, end)?;
            if beat.handed.is_some() {
                before.clear();
            } else if s.hard()
                || matches!(
                    s.kind,
                    Sec::Build
                        | Sec::Unwind
                        | Sec::Slam
                        | Sec::Half
                        | Sec::Outro
                        | Sec::Breakdown
                        | Sec::FalseEnd
                        | Sec::Cadence
                )
            {
                before = beat.moves;
            }
        }
    }
    Ok((drums, stems, live))
}

pub(super) fn world_at(seed: u64) -> Result<World, Refused> {
    Draw(seed)
        .pick(D::World, 0, &World::ALL.map(|w| (w, 1)))
        .copied()
}

/// The song: the contrast's harmony and theme recorded; the breaks
/// performed and taped, the chops cut from them, the moves made on them and
/// published; the form; the hook cut from the theme; and the kick, the sub,
/// the pad and the riser on the harmony and the arrivals, answering the
/// moves.
pub fn breakcore(seed: u64, world: Option<World>) -> Result<Score, Refused> {
    let t = &Draw(seed);
    let world = match world {
        Some(w) => w,
        None => world_at(seed)?,
    };
    let spec = world.spec();
    // Keep harmony before the form and the theme after the breaks. Only
    // thall needs to carry its published riff from one draw to the other.
    let (h, riff) = match spec.writer {
        Writer::Band(band) => (contrast::harmony(t, band)?, None),
        Writer::Wall { harmony, .. } => (harmony(t)?, None),
        Writer::Thall => {
            let riff = crate::pattern::thall::published(seed::mix(seed, 0))?;
            (contrast::drone(riff.key), Some(riff))
        }
    };
    let mut p = plan(t, &h, world)?;
    let pair = arrange::pair(t, world, p.bpm)?;
    let theme = match (spec.writer, &riff) {
        (Writer::Thall, Some(r)) => contrast::riffed(r)?,
        (Writer::Thall, None) => return refuse("thall did not publish its riff"),
        (Writer::Wall { theme, .. }, _) => theme(&h)?,
        (Writer::Band(band), _) => contrast::theme(t, &h, band)?,
    };
    let breaks = arrange::cut(t, world, p.bpm, pair)?;
    let hand = hand(t, world)?;
    let editor = Editor {
        t,
        hand: &hand,
        bounds: Bounds::at(f64::from(p.bpm)),
    };
    let cells = Cells::draw(t, &editor)?;
    let (nest, falls) = arrange::ornaments(t, &p);
    let passes = arrange::arrange(t, &p, spec, &breaks, &theme, &cells.order, falls)?;
    arrange::chords(&mut p, &h, &passes)?;
    let low = Low { t, p: &p, h: &h };
    let mut edits = Edits {
        editor,
        cells,
        nest,
        nests: Vec::new(),
        motifs: Vec::new(),
        quiets: Vec::new(),
    };
    let (mut drums, stems, mut live) = play_bars(&passes, &breaks, &theme, &mut edits, &low, spec)?;
    live.tune(&h, &theme, &stems);
    let harmony = live.harmony(&p, &h, &theme);
    let mut cues = std::mem::take(&mut drums.cues);
    live.finish(&cues)?;
    let mut score = Score::new(mix::chart(&p, spec, &cues)?);
    score.harmonized(harmony);
    score.drew("world", spec.name.to_owned());
    score.drew("form", p.form.to_string());
    notes::sections(&mut score, &passes, &edits)?;
    notes::song(&mut score, &passes, &edits, &h, &p, &breaks, theme.voice);
    let records = (
        breaks.lead.record,
        breaks.other.record,
        breaks.third.map(|d| d.record),
    );
    mix::decks(&mut score, spec, records, drums)?;
    mix::theme(&mut score, spec, theme, stems)?;
    mix::live(&mut score, spec, p.kick, live, &cues)?;
    cues.sort_by_key(|c| c.span.from());
    score.publish_moves(cues);
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        use crate::pattern::score::Part;
        for world in World::ALL {
            for seed in [1u64, 2, 3, 101, 202, 303, 529_442, 75_741, 530_080] {
                let s = breakcore(seed, Some(world)).unwrap();
                let b = Bounds::at(s.chart.bpm.get());
                for (name, part) in s.parts() {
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
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            let mut falls = 0;
            for seed in 1..=40u64 {
                let s = breakcore(seed, Some(world)).unwrap();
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
            let t = Draw(seed);
            let editor = Editor {
                t: &t,
                hand: &hand,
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
