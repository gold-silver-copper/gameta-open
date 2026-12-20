//! Metal. In black metal, parallel thirds over a blast give way to a
//! half-time breakdown. Melodeath alternates the harmony with a pedal
//! gallop, deathcore punches through the rests, doom lets chords sag.
//!
//! Thall: an eight-string tuned low playing one CELL of chugs round a hole
//! nobody strikes, repeated against the bar for seven eighths of a two-bar
//! phrase and cut by a dissonant chord; the kick on every stroke; a
//! half-time snare; a breakdown of held chords chopped by a gate into a
//! stutter, a high lead bent into its notes over it swelling into a long
//! room; a last stab.
//!
//! The riff's rests are the riff: nothing sounds low in the cell's hole
//! (no pad under the riff, the room's tail kept out of the lows, a tight
//! dry kit, the lead only in the holes and high). Accents fall on each
//! group's first stroke.

use crate::body;
use crate::draw::{Group, Key, Takes};
use crate::form::{Handoff, Line, Placed, Points, Section, sections};
use crate::pat::{Pat, euclid, every, seq, shift};
use crate::score::{
    Bpm, BusDecl, Chart, Desk, Fretted, Glide, GroupStrip, Guitars, Kit, KitStrips, Out, Pads,
    Part, Pitch, Rigged, Score, Section as Marked, Strip, Struck, Swelled, Vel,
};
use crate::settings::{Kind, Settings, Spec, Unit, Value, choice, number, unit};
use crate::time::{Q, Refused, Span, refuse};
use dsp::{MasterSettings, Touch};
use fx::desk::{Bus as Send, DriveBus, Space, Track};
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
    /// Every decision thall makes.
    pub enum D (ThallGroup) {
        Riff => {
            Tuning => "tuning", CellLength => "cell length", Hole => "hole", Turn => "turn",
            Fret => "fret", OtherFret => "other fret", Late => "late", Shape => "shape",
            Accent => "accent", Scream => "scream", ScreamNote => "scream note", Line => "line",
        },
        Form => {
            Band => "band", Tempo => "tempo", Intro => "intro", Order => "order",
            BreakBars => "break bars", Ending => "ending",
        },
        Drums => {
            Cymbals => "cymbals", Ghosts => "ghosts", GhostRank => "ghost rank",
            Fill => "fill", SnareTune => "snare tune", Body => "body",
        },
        Mix => { Room => "room", Stutter => "stutter", StutterWhole => "stutter whole" },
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

/// The open string a song is tuned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tuning {
    DSharp,
    E,
    F,
    FSharp,
    G,
}

impl Tuning {
    pub fn lowest(self) -> i32 {
        match self {
            Tuning::DSharp => 27,
            Tuning::E => 28,
            Tuning::F => 29,
            Tuning::FSharp => 30,
            Tuning::G => 31,
        }
    }
}

/// The chord that closes a phrase, as intervals over the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// Root, fifth, octave and the minor ninth grinding on it.
    Ninth,
    /// Root, the semitone over it, fifth, octave: a cluster.
    Grind,
    /// Root, tritone, octave.
    Tritone,
}

impl Shape {
    fn intervals(self) -> &'static [i32] {
        match self {
            Shape::Ninth => &[0, 7, 12, 13],
            Shape::Grind => &[0, 1, 7, 12],
            Shape::Tritone => &[0, 6, 12],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Sec {
    Intro(Opening),
    Riff,
    Break,
    Outro(Ending),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Opening {
    /// The chord dived over a bar, a tom pickup.
    Dive,
    /// A bar of rests and the open string's pickup.
    Pickup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ending {
    /// One short stab and the room.
    Stab,
    /// The chord left to ring.
    Ring,
}

/// The riff's material, drawn once a song.
struct Riff {
    key: i32,
    /// Each step of the cell: struck (with its fret) or not.
    cell: Vec<Option<i32>>,
    late: i32,
    shape: Shape,
}

/// The chug's length: palm-muted, under the guitar's palm threshold.
const CHUG: Q = Q::ratio::<3, 64>();

fn riff(t: &Takes<ThallGroup>, set: &ThallSettings) -> Result<Riff, Refused> {
    let tunings = [
        (Tuning::DSharp, 1),
        (Tuning::E, 1),
        (Tuning::F, 1),
        (Tuning::FSharp, 1),
        (Tuning::G, 1),
    ];
    let key = t.pick(D::Tuning, 0, &tunings)?.lowest();
    let n = *t.pick(D::CellLength, 0, &[(7usize, 3), (9, 3), (11, 2), (13, 1)])?;
    // (The hole about a third of the cell, as the etude's two-and-a-bit
    // of seven: a rest long enough to fall quiet at any tempo; the strokes
    // a share of the rest of it, groups of one to three round it.)
    let hole = ((n as f64 * t.range(D::Hole, 0, 0.3, 0.42)).round() as usize).clamp(2, n - 4);
    let span = n - hole;
    let hits = (set.density.lerp(0.5, 0.85) * span as f64)
        .round()
        .clamp(2.0, span as f64) as usize;
    let turn = t.range(D::Turn, 0, 0.0, span as f64) as usize % span.max(1);
    let other = *t.pick(D::OtherFret, 0, &[(2i32, 1), (3, 1), (5, 1)])?;
    let bits = euclid(hits, span);
    let mut cell = Vec::new();
    for j in 0..n {
        let struck = j < span && bits.get((j + span - turn) % span).copied().unwrap_or(false);
        cell.push(if struck {
            Some(*t.pick(D::Fret, j as i64, &[(0i32, 6), (1, 2), (other, 1)])?)
        } else {
            None
        });
    }
    Ok(Riff {
        key,
        cell,
        late: *t.pick(D::Late, 0, &[(1i32, 2), (0, 1), (2, 1)])?,
        shape: *t.pick(
            D::Shape,
            0,
            &[(Shape::Ninth, 3), (Shape::Grind, 1), (Shape::Tritone, 1)],
        )?,
    })
}

/// A note of the guitars, picked down.
fn fretted(pitch: i32, vel: f64, glide: Option<Glide>) -> Result<Fretted, Refused> {
    Ok(Fretted {
        pitch: Pitch::new(pitch)?,
        vel: Vel::new(vel)?,
        touch: Touch::Picked,
        glide,
    })
}

/// A chug of the riff: a group's first stroke a full downstroke, the
/// strokes that follow it upstrokes, softer (alternate picking: the accent
/// is in the hand, where the amp's saturation cannot even it out).
fn chug(pitch: i32, head: bool, jitter: f64) -> Result<Fretted, Refused> {
    if head {
        fretted(pitch, (HEAD + jitter).min(1.0), None)
    } else {
        Ok(Fretted {
            pitch: Pitch::new(pitch)?,
            vel: Vel::new(FOLLOW + jitter)?,
            touch: Touch::Up,
            glide: None,
        })
    }
}

/// How hard a group's first stroke is struck, and the strokes after it.
const HEAD: f64 = 0.97;
const FOLLOW: f64 = 0.7;

/// What the guitars write in a section: their notes, and the lead's.
struct Written {
    guitars: Vec<Placed<Fretted>>,
    lead: Vec<Placed<Fretted>>,
}

/// A two-bar phrase of the riff from sixteenth `at` of section `s`:
/// the cell round and round for 28 sixteenths, then the chord. The
/// `answer` phrase moves its second half by the late fret.
fn phrase(
    t: &Takes<ThallGroup>,
    r: &Riff,
    s: &Section<Sec>,
    at: i64,
    answer: bool,
    w: &mut Written,
) -> Result<(), Refused> {
    let n = r.cell.len();
    let mut last_rest = true;
    for i in 0..28usize {
        let here = s.sixteenth(at + i as i64)?;
        let fret = r.cell.get(i % n).copied().flatten();
        match fret {
            Some(f) => {
                let f = if answer && i >= 16 { f + r.late } else { f };
                // (A group's first stroke is accented; each stroke a hair
                // apart from the others, drawn where it falls.)
                let head = last_rest || i % n == 0;
                let jitter = t.range(D::Accent, at + i as i64, -0.03, 0.03);
                w.guitars.push(Placed {
                    at: here,
                    len: CHUG,
                    v: chug(r.key + f, head, jitter)?,
                });
                last_rest = false;
            }
            None => last_rest = true,
        }
    }
    // The high note in a hole, a semitone clash, bent up into it.
    if t.chance(D::Scream, at, 0.55) {
        let first_hole = r.cell.iter().position(Option::is_none).unwrap_or(n);
        let start = n + first_hole;
        if start + 2 < 28 {
            // End the high answer before the low hand picks again.
            let len = r
                .cell
                .iter()
                .skip(first_hole)
                .take_while(|f| f.is_none())
                .count()
                .min(4) as i64;
            let up = *t.pick(D::ScreamNote, at, &[(37i32, 2), (36, 1), (39, 1)])?;
            w.lead.push(Placed {
                at: s.sixteenth(at + start as i64)?,
                len: Q::sixteenths(len),
                v: fretted(
                    r.key + up,
                    0.65,
                    Some(Glide::new(-1.0, 0.0, Q::ZERO, Q::ratio::<2, 5>())?),
                )?,
            });
        }
    }
    let chord = s.sixteenth(at + 28)?;
    for i in r.shape.intervals() {
        w.guitars.push(Placed {
            at: chord,
            len: Q::sixteenths(4),
            v: fretted(r.key + i, 1.0, None)?,
        });
    }
    Ok(())
}

/// The other bands share the low tuning and the closing dissonance.
/// Their two-bar answers move the line, double the picking or let it hang.
fn metal_phrase(
    t: &Takes<ThallGroup>,
    r: &Riff,
    s: &Section<Sec>,
    at: i64,
    set: &ThallSettings,
    w: &mut Written,
) -> Result<(), Refused> {
    let answer = at % 64 != 0;
    let turn = if answer { r.late } else { 0 };
    match set.style {
        Style::Black | Style::Melodeath => {
            // Harmonic minor in parallel diatonic thirds. The gallop
            // alternates low pedal strokes with a harmonized response.
            let black = set.style == Style::Black;
            let line = if answer {
                [(7, 11), (8, 12), (7, 11), (5, 8), (3, 7), (2, 5), (11, 14)]
            } else {
                [(0, 3), (5, 8), (3, 7), (2, 5), (7, 11), (8, 12), (5, 8)]
            };
            for (beat, (lo, hi)) in (0i64..).zip(line) {
                for i in 0..4 {
                    let pos = at + beat * 4 + i;
                    let here = s.sixteenth(pos)?;
                    let double = t.chance(D::Accent, pos, set.density.get());
                    if black {
                        if i == 3 && !double {
                            continue;
                        }
                        for offset in [lo, hi] {
                            w.guitars.push(Placed {
                                at: here,
                                len: Q::sixteenths(1),
                                v: Fretted {
                                    touch: Touch::Tremolo,
                                    ..fretted(
                                        r.key + 24 + offset,
                                        if i == 0 { 0.95 } else { 0.79 },
                                        None,
                                    )?
                                },
                            });
                        }
                    } else if i == 0 {
                        for offset in [lo, hi] {
                            w.guitars.push(Placed {
                                at: here,
                                len: Q::sixteenths(2),
                                v: fretted(r.key + 12 + offset, 0.94, None)?,
                            });
                        }
                    } else if i == 2 || (i == 3 && double) {
                        w.guitars.push(Placed {
                            at: here,
                            len: CHUG,
                            v: chug(r.key, i == 2, 0.0)?,
                        });
                    }
                }
            }
        }
        Style::Deathcore => {
            // Short double-kick bursts separated by a full beat of air.
            for i in [0, 1, 2, 6, 7, 12, 13, 14, 16, 17, 22, 23, 24] {
                let head = matches!(i, 0 | 6 | 12 | 16 | 22);
                if !head && !t.chance(D::Accent, at + i, set.density.lerp(0.4, 1.0)) {
                    continue;
                }
                let fret = if i >= 22 {
                    1 + turn
                } else if i == 12 {
                    6
                } else {
                    0
                };
                w.guitars.push(Placed {
                    at: s.sixteenth(at + i)?,
                    len: CHUG,
                    v: chug(r.key + fret, head, 0.0)?,
                });
            }
        }
        Style::Doom => {
            for (pos, len, fret) in [(0, 11, 0), (12, 4, 6), (16, 10, 1 + turn)] {
                for interval in [0, 7, 12] {
                    w.guitars.push(Placed {
                        at: s.sixteenth(at + pos)?,
                        len: Q::sixteenths(len),
                        v: fretted(
                            r.key + fret + interval,
                            0.96,
                            Some(Glide::new(0.0, -1.0, Q::ratio::<3, 4>(), Q::BAR)?),
                        )?,
                    });
                }
            }
        }
        Style::Thall => return phrase(t, r, s, at, answer, w),
    }
    for i in r.shape.intervals() {
        w.guitars.push(Placed {
            at: s.sixteenth(at + 28)?,
            len: Q::sixteenths(4),
            v: fretted(
                r.key + i,
                1.0,
                Some(Glide::new(0.0, -5.0, Q::ratio::<1, 2>(), Q::BAR)?),
            )?,
        });
    }
    Ok(())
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

/// The kit's own figures, drawn once a song.
struct Figures {
    cymbals: Pat<(Drum, f64)>,
    ghosts: Pat<(Drum, f64)>,
    snare: f32,
}

fn figures(t: &Takes<ThallGroup>, set: &ThallSettings, bpm: f64) -> Result<Figures, Refused> {
    let china = (Drum::China, 0.85);
    // Above 130 bpm, 16th-note double-kick bursts need the weak foot on the
    // second kick pedal instead of clamping the hi-hat closed (sloshy metal hats).
    let hat = if bpm > 130.0 {
        Drum::OpenHat
    } else {
        Drum::Hat
    };
    let cymbals = match *t.pick(
        D::Cymbals,
        0,
        &[
            (Cymbals::China, 3),
            (Cymbals::ChinaRide, 2),
            (Cymbals::Hats, 1),
        ],
    )? {
        Cymbals::ChinaRide => Pat::Stack(vec![
            every(16, 0, 8, china),
            every(16, 4, 8, (Drum::Ride, 0.7)),
        ]),
        Cymbals::Hats => every(16, 0, 4, (hat, 0.6)),
        Cymbals::China => every(16, 0, 4, china),
    };
    // (A ghost or two a bar, before or after the snare, the same each bar:
    // each place drawn by its own sixteenth, and of those drawn, the most
    // the chaos allows, by a rank drawn for each place.)
    let most = set.chaos.lerp(0.0, 2.99) as usize;
    let places: &[usize] = if set.style == Style::Melodeath {
        &[6, 14]
    } else {
        &[3, 6, 11, 14]
    };
    let mut drawn: Vec<(f64, usize)> = places
        .iter()
        .copied()
        .filter(|p| t.chance(D::Ghosts, *p as i64, 0.6))
        .map(|p| (t.unit(D::GhostRank, p as i64), p))
        .collect();
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ghosts = drawn
        .into_iter()
        .take(most)
        .map(|(_, p)| every(16, p, 16, (Drum::Ghost, 0.42)))
        .collect();
    Ok(Figures {
        cymbals,
        ghosts: Pat::Stack(ghosts),
        snare: t.range(D::SnareTune, 0, -2.0, 1.0) as f32,
    })
}

fn struck(at: Q, drum: Drum, vel: f64, tune: f32) -> Result<Placed<Struck>, Refused> {
    Ok(Placed {
        at,
        len: Q::sixteenths(1),
        v: Struck {
            drum,
            vel: Vel::new(vel)?,
            tune,
            roll: None,
        },
    })
}

fn tiled(
    s: &Section<Sec>,
    p: &Pat<(Drum, f64)>,
    tune: f32,
    crashed: bool,
    fills: &[Span],
    out: &mut Vec<Placed<Struck>>,
) -> Result<(), Refused> {
    let start = s.span.from();
    for e in s.tile(p, Handoff::Cut)? {
        let (drum, v) = e.v;
        // A section-opening crash replaces the riding cymbal on beat one, and
        // a phrase-closing fill replaces the beat's hand strokes under it.
        if crashed
            && e.at == start
            && matches!(
                drum,
                Drum::Crash | Drum::China | Drum::Ride | Drum::Hat | Drum::OpenHat
            )
        {
            continue;
        }
        if fills.iter().any(|span| span.holds(e.at)) {
            continue;
        }
        let tn = if matches!(drum, Drum::Snare | Drum::Ghost) {
            tune
        } else {
            0.0
        };
        out.push(struck(e.at, drum, v, tn)?);
    }
    Ok(())
}

/// The song's sections: an opening, the riff in two-bar phrases, the
/// breakdown, the end; about twenty seconds at its tempo.
fn form(t: &Takes<ThallGroup>, bpm: f64) -> Result<Vec<Section<Sec>>, Refused> {
    let total = ((20.0 * bpm / 240.0).round() as i64).clamp(7, 11);
    let opening = *t.pick(
        D::Intro,
        0,
        &[
            (Some(Opening::Dive), 2),
            (Some(Opening::Pickup), 2),
            (None, 1),
        ],
    )?;
    let ending = *t.pick(D::Ending, 0, &[(Ending::Stab, 2), (Ending::Ring, 1)])?;
    let brk = *t.pick(D::BreakBars, 0, &[(2i64, 2), (3, 1)])?;
    let used = 1 + brk + i64::from(opening.is_some());
    let riffs = (((total - used) / 2).max(1)) * 2;
    let mut plan: Vec<(Sec, Q)> = Vec::new();
    if let Some(o) = opening {
        plan.push((Sec::Intro(o), Q::BAR));
    }
    // (The breakdown last, or between two halves of the riff.)
    let split = riffs >= 4 && t.chance(D::Order, 0, 0.5);
    if split {
        plan.push((Sec::Riff, Q::bars(2)));
        plan.push((Sec::Break, Q::bars(brk)));
        plan.push((Sec::Riff, Q::bars(riffs - 2)));
    } else {
        plan.push((Sec::Riff, Q::bars(riffs)));
        plan.push((Sec::Break, Q::bars(brk)));
    }
    plan.push((Sec::Outro(ending), Q::BAR));
    sections(&plan)
}

/// A thall song from its takes and settings.
pub fn thall(t: &Takes<ThallGroup>, set: &ThallSettings) -> Result<Score<ThallGroup>, Refused> {
    use ThallGroup::{Drums, Form, Mix, Riff};
    let band = match set.tempo {
        TempoBand::Drawn => *t.pick(D::Band, 0, &[(TempoBand::Slow, 1), (TempoBand::Etude, 1)])?,
        b => b,
    };
    let style = set.style;
    let bpm = match (set.tempo, style) {
        (TempoBand::Drawn, Style::Black) => t.range(D::Tempo, 0, 190.0, 218.0),
        (TempoBand::Drawn, Style::Deathcore) => t.range(D::Tempo, 0, 132.0, 158.0),
        (TempoBand::Drawn, Style::Melodeath) => t.range(D::Tempo, 0, 162.0, 188.0),
        (TempoBand::Drawn, Style::Doom) => t.range(D::Tempo, 0, 64.0, 78.0),
        _ => match band {
            TempoBand::Slow => t.range(D::Tempo, 0, 84.0, 112.0),
            TempoBand::Drawn | TempoBand::Etude => t.range(D::Tempo, 0, 120.0, 130.0),
        },
    }
    .round();
    let secs = form(t, bpm)?;
    let r = riff(t, set)?;
    let f = figures(t, set, bpm)?;
    let key = r.key;
    let end = secs.last().map_or(Q::ZERO, |s| s.span.to());

    let mut w = Written {
        guitars: Vec::new(),
        lead: Vec::new(),
    };
    let mut pad: Vec<Placed<Swelled>> = Vec::new();
    let mut pad_silent = Vec::new();
    let mut kit: Vec<Placed<Struck>> = Vec::new();
    let mut gate: Points = vec![(Q::ZERO, OPEN)];
    let mut swell = Line::new();
    swell.to(Q::ZERO, -60.0)?;
    let mut marks = Vec::new();
    let snare_on_three = shift(
        Q::ratio::<1, 2>(),
        seq(vec![Pat::Pure((Drum::Snare, 0.96)), Pat::Silence]),
    );
    for (k, s) in secs.iter().enumerate() {
        let start = s.span.from();
        let name = match s.kind {
            Sec::Intro(_) => "intro",
            Sec::Riff => "riff",
            Sec::Break => "breakdown",
            Sec::Outro(_) => "end",
        };
        // (Its breakdown is the heaviest thing in it, not a rest.)
        let role = match s.kind {
            Sec::Intro(_) => crate::score::Role::Open,
            Sec::Riff | Sec::Break => crate::score::Role::Hard,
            Sec::Outro(_) => crate::score::Role::Close,
        };
        marks.push(Marked {
            name,
            role,
            span: s.span,
        });
        let crashed = k > 0 || matches!(s.kind, Sec::Intro(_));
        if crashed {
            kit.push(struck(start, Drum::Crash, 0.95, 0.0)?);
        }
        match s.kind {
            Sec::Intro(Opening::Dive) => {
                let dive = Glide::new(0.0, -5.0, Q::ZERO, Q::BAR)?;
                for i in r.shape.intervals() {
                    w.guitars.push(Placed {
                        at: start,
                        len: Q::sixteenths(12),
                        v: fretted(key + i, 1.0, Some(dive))?,
                    });
                }
                if bpm >= 190.0 {
                    for (j, drum) in [(0i64, Drum::HighTom), (2, Drum::MidTom)] {
                        kit.push(struck(s.sixteenth(12 + j)?, drum, 0.85, 0.0)?);
                    }
                } else {
                    let pickup = if bpm >= 170.0 {
                        [Drum::Snare, Drum::Snare, Drum::HighTom, Drum::MidTom]
                    } else {
                        [Drum::HighTom, Drum::HighTom, Drum::MidTom, Drum::FloorTom]
                    };
                    for (j, drum) in pickup.iter().enumerate() {
                        let tn = if *drum == Drum::Snare { f.snare } else { 0.0 };
                        kit.push(struck(s.sixteenth(12 + j as i64)?, *drum, 0.85, tn)?);
                    }
                }
            }
            Sec::Intro(Opening::Pickup) => {
                for j in [10i64, 12, 13, 14] {
                    w.guitars.push(Placed {
                        at: s.sixteenth(j)?,
                        len: CHUG,
                        v: chug(key, j == 10 || j == 12, 0.0)?,
                    });
                }
            }
            Sec::Riff => {
                let phrases = s.sixteenths()? / 32;
                for p in 0..phrases {
                    metal_phrase(t, &r, s, p * 32, set, &mut w)?;
                }
                let beat = match style {
                    Style::Black => Pat::Stack(vec![
                        every(16, 1, 2, (Drum::Snare, 0.85)),
                        every(16, 0, 4, (Drum::Crash, 0.68)),
                    ]),
                    Style::Melodeath => Pat::Stack(vec![
                        every(16, 4, 8, (Drum::Snare, 0.95)),
                        every(16, 0, 2, (Drum::Ride, 0.65)),
                        f.ghosts.clone(),
                    ]),
                    Style::Doom => Pat::Stack(vec![
                        snare_on_three.clone(),
                        every(16, 0, 8, (Drum::China, 0.77)),
                    ]),
                    _ => Pat::Stack(vec![
                        snare_on_three.clone(),
                        f.cymbals.clone(),
                        f.ghosts.clone(),
                    ]),
                };
                // A fill closing every second phrase, more of them the
                // more chaos. The hands leave the beat for the fill's beat.
                let mut fill_starts = Vec::new();
                let mut fill_spans = Vec::new();
                for p in 0..phrases {
                    if p % 2 == 1 || p + 1 == phrases {
                        let at = p * 32 + 28;
                        if t.chance(D::Fill, at, 0.3 + 0.6 * set.chaos.get()) {
                            fill_starts.push(at);
                            fill_spans.push(Span::new(s.sixteenth(at)?, s.sixteenth(at + 4)?)?);
                        }
                    }
                }
                tiled(s, &beat, f.snare, crashed, &fill_spans, &mut kit)?;
                for at in fill_starts {
                    if bpm >= 190.0 {
                        for (j, drum) in [(0i64, Drum::HighTom), (2, Drum::MidTom)] {
                            kit.push(struck(s.sixteenth(at + j)?, drum, 0.8, 0.0)?);
                        }
                    } else {
                        let fill_drums = if bpm >= 170.0 {
                            [Drum::Snare, Drum::Snare, Drum::HighTom, Drum::MidTom]
                        } else {
                            [Drum::Snare, Drum::HighTom, Drum::MidTom, Drum::FloorTom]
                        };
                        for (j, drum) in fill_drums.iter().enumerate() {
                            let tn = if *drum == Drum::Snare { f.snare } else { 0.0 };
                            kit.push(struck(s.sixteenth(at + j as i64)?, *drum, 0.8, tn)?);
                        }
                    }
                }
            }
            Sec::Break => {
                // Each bar: the chord held half a bar and cut dead, then the
                // cell's strokes; the last bar the other way round, the
                // chord ringing to the end. A chord every other bar a
                // semitone up.
                let bars = s.sixteenths()? / 16;
                let n = r.cell.len();
                for b in 0..bars {
                    let up = if b % 2 == 1 { 1 } else { 0 };
                    let last = b + 1 == bars;
                    let (held, chugs) = if last { (8i64, 0i64) } else { (0, 8) };
                    let dive = if last {
                        Some(Glide::new(
                            0.0,
                            if style == Style::Deathcore {
                                -12.0
                            } else {
                                -5.0
                            },
                            Q::ratio::<1, 2>(),
                            Q::BAR,
                        )?)
                    } else {
                        None
                    };
                    for i in r.shape.intervals() {
                        w.guitars.push(Placed {
                            at: s.sixteenth(b * 16 + held)?,
                            len: Q::sixteenths(8),
                            v: fretted(key + up + i, 1.0, dive)?,
                        });
                    }
                    for j in 0..8i64 {
                        let i = b * 16 + chugs + j;
                        if let Some(fr) = r.cell.get(i as usize % n).copied().flatten() {
                            // (A head after a rest; the chug half's first
                            // stroke after the held chord too, but not in
                            // the last bar, where chugs come first.)
                            let head = (j == 0 && !last)
                                || r.cell
                                    .get((i as usize + n - 1) % n)
                                    .copied()
                                    .flatten()
                                    .is_none();
                            w.guitars.push(Placed {
                                at: s.sixteenth(i)?,
                                len: CHUG,
                                v: chug(key + up + fr, head, 0.0)?,
                            });
                        }
                    }
                }
                // The stutter: the gate shut on half or all of a sixteenth,
                // most of all over the held chord (the etude's `cc-cs-cs`
                // under its open chord).
                for i in 0..s.sixteenths()? {
                    let bar = i / 16;
                    let held = if bar + 1 == bars { 8..16 } else { 0..8 };
                    let on_chord = held.contains(&(i % 16));
                    if i % 16 < 2 {
                        continue;
                    }
                    let p = if on_chord {
                        set.chaos.lerp(0.4, 0.8)
                    } else {
                        set.chaos.lerp(0.15, 0.4)
                    };
                    let at = s.sixteenth(i)?;
                    if t.chance(D::Stutter, i, p) {
                        let from = if t.chance(D::StutterWhole, i, 0.5) {
                            at
                        } else {
                            at.plus(Q::ratio::<1, 32>())?
                        };
                        gate.push((from, SHUT));
                        gate.push((s.sixteenth(i + 1)?, OPEN));
                    }
                }
                gate.push((s.span.to(), OPEN));
                // The lead answers the stutter: short notes in each bar's
                // chug half, bent up into them; the last bar's a scream
                // bent down over its chord.
                for b in 0..bars {
                    let last = b + 1 == bars;
                    let half = if last { 8 } else { 0 };
                    let places: &[(i64, i64)] = if last { &[(0, 6)] } else { &[(10, 3), (13, 3)] };
                    for (at, len) in places {
                        let deg = *t.pick(
                            D::Line,
                            b * 16 + at,
                            &[(48i32, 2), (49, 2), (51, 1), (53, 1), (55, 1)],
                        )?;
                        let bend = if last {
                            Glide::new(0.0, -2.0, Q::ratio::<1, 2>(), Q::BAR)?
                        } else {
                            Glide::new(-2.0, 0.0, Q::ZERO, Q::ratio::<2, 5>())?
                        };
                        w.lead.push(Placed {
                            at: s.sixteenth(b * 16 + (*at + half) % 16)?,
                            len: Q::sixteenths(*len),
                            v: fretted(key + deg, 0.85, Some(bend))?,
                        });
                    }
                }
                // The lead's room swells through the breakdown and steps
                // back down where it ends: the riff after it stays dry.
                swell.ramp(s, -24.0, -6.0, EDGE)?;
                swell.reach(s.span.to(), -30.0, EDGE)?;
                // The pad, far off: root, fifth and the ninth over them;
                // its strip silent once the breakdown ends (its release
                // too: the riff's rests stay rests).
                for i in [24, 31, 37] {
                    pad.push(Placed {
                        at: start,
                        len: s.len()?,
                        v: Swelled {
                            pitch: Pitch::new(key + i)?,
                            vel: Vel::pct::<60>(),
                        },
                    });
                }
                if s.span.to() < end {
                    pad_silent.push(crate::time::Span::new(s.span.to(), end)?);
                }
                let half = Pat::Stack(vec![
                    snare_on_three.clone(),
                    every(8, 0, 1, (Drum::Ride, 0.7)),
                ]);
                tiled(s, &half, f.snare, crashed, &[], &mut kit)?;
            }
            Sec::Outro(ending) => {
                let len = match ending {
                    Ending::Stab => Q::sixteenths(2),
                    Ending::Ring => Q::BAR,
                };
                for i in r.shape.intervals() {
                    w.guitars.push(Placed {
                        at: start,
                        len,
                        v: fretted(key + i, 1.0, None)?,
                    });
                }
            }
        }
    }

    // The final breakdown bar writes its answering chord before the chugs.
    w.guitars.sort_by_key(|n| n.at);
    let space = Space {
        decay: t.range(D::Room, 0, 4.0, 6.0) as f32,
        size: t.range(D::Room, 1, 1.4, 1.8) as f32,
        damp: 0.5,
        predelay: 0.03,
        echo: (0.75 * 60.0 / bpm) as f32,
        feedback: 0.35,
        echo_low: 400.0,
    };
    let chart = Chart {
        bpm: Bpm::whole(bpm as u32)?,
        end,
        key,
        sections: marks,
        desk: Desk {
            master: MasterSettings::BAND,
            space,
            stage: None,
            room_low_cut: Some(300.0),
            echo_return: Line::new(),
            room_return: Line::new(),
            room_decay: Line::new(),
            level: Line::new(),
        },
    };
    let mut score = Score::new(chart, &[Riff, Form, Mix]);
    let band_bus = score.bus(
        "band",
        &[Riff, Form, Mix],
        BusDecl {
            drive: Some(DriveBus {
                drive: 0.7,
                crossover: 600.0,
            }),
            gate,
            strip: Strip {
                silent: rests(&w.guitars, end)?,
                ..Strip::plain(Track {
                    level: -4.0,
                    bell: Some(fx::desk::Bell {
                        hz: 360.0,
                        q: 1.0,
                        db: -1.5,
                    }),
                    room: Some(match style {
                        Style::Black => -11.0,
                        Style::Doom => -14.0,
                        Style::Deathcore => -28.0,
                        Style::Thall => -15.5,
                        _ => -18.0,
                    }),
                    ..Track::LOW
                })
            },
        },
    )?;
    // The bass: the guitars' roots, a chord's root held.
    let mut bass_notes: Vec<Placed<Fretted>> = Vec::new();
    for n in &w.guitars {
        if bass_notes.last().is_some_and(|l| l.at == n.at) {
            continue;
        }
        let mut root = n.clone();
        if root.v.touch == Touch::Tremolo {
            // The bass moves in quarters under the two tremolo lines.
            if n.at.times(4)?.den() != 1 {
                continue;
            }
            root.v = fretted(n.v.pitch.get() - 24, 0.94, None)?;
            root.len = Q::sixteenths(4);
        } else if style == Style::Melodeath && n.v.pitch.get() >= key + 12 {
            root.v.pitch = Pitch::new(n.v.pitch.get() - 12)?;
        }
        bass_notes.push(root);
    }
    let mut patch = match style {
        Style::Thall => guitar::THALL,
        Style::Black => guitar::SCOOPED,
        Style::Deathcore => guitar::DJENT,
        Style::Melodeath => guitar::GUITAR,
        Style::Doom => guitar::SLUDGE,
    }
    .patch;
    // Two independent mono players are spread by the lowering.
    patch.double = 0.0;
    let guitars = score.guitars(
        "guitars",
        &[Riff, Form],
        Guitars {
            guitar: Guitar::with(patch).tuned(key as f32).seed(11),
            takes: 2,
            notes: w.guitars,
            out: Out::Bus {
                bus: band_bus,
                gain: 0.0,
                driven: true,
            },
        },
    )?;
    score.guitars(
        "bass",
        &[Riff, Form],
        Guitars {
            guitar: Guitar::with(guitar::BASSGTR.patch).tuned(key as f32),
            takes: 1,
            notes: bass_notes,
            out: Out::Bus {
                bus: band_bus,
                gain: 1.9,
                driven: false,
            },
        },
    )?;
    score.guitars(
        "lead",
        &[Riff, Form],
        Guitars {
            guitar: Guitar::with(guitar::LEAD.patch).tuned(key as f32).seed(7),
            takes: 1,
            notes: w.lead,
            out: Out::Strip(Strip {
                track: Track {
                    level: -5.0,
                    echo: Some(-16.0),
                    ..Track::PLAIN
                },
                pump: None,
                rides: vec![(Send::Room, swell)],
                silent: Vec::new(),
                lowpass: Line::new(),
                highpass: Line::new(),
                crush: None,
            }),
        },
    )?;
    score.pads(
        "pad",
        &[Riff, Form],
        Pads {
            setting: pad::DARK.pad,
            notes: pad,
            out: Out::Strip(Strip {
                silent: pad_silent,
                ..Strip::plain(Track {
                    level: -20.0,
                    room: Some(-8.0),
                    ..Track::PLAIN
                })
            }),
        },
    )?;
    // The kick follows the accents. In the blast it yields every
    // second sixteenth to the snare.
    for (at, vel) in score.onsets(guitars)? {
        if style != Style::Black || at.times(8).is_ok_and(|x| x.den() == 1) {
            kit.push(struck(at, Drum::Kick, f64::from(vel.get()) * 0.95, 0.0)?);
        }
    }
    // One drummer plays the whole acoustic kit (feet and hands together, no
    // added ghosts so the riff's rests stay silent), with two bass-drum pedals
    // and the gravity blast roll at black-metal speeds.
    let chart_bpm = bpm as u32;
    let written: Vec<body::Stroke> = kit
        .iter()
        .map(|n| {
            let f16 = n.at.to_f64() * 16.0;
            let step = f16.floor() as i64;
            let late = ((f16 - step as f64) * 8.0).round() as i64;
            body::Stroke {
                step,
                piece: n.v.drum,
                loud: f64::from(n.v.vel.get()),
                late,
            }
        })
        .collect();
    // A metal drummer locks to the click alongside gated guitars: no bar-long
    // clock wander or swung sixteenth lean, and a small uniform +bias keeps
    // every stroke on or slightly behind its written sixteenth so no transient
    // leaks backward into a silent rest while preserving every limb interval.
    let drawn = (t.unit(D::Body, 0) * 9_007_199_254_740_992.0) as u64;
    let base = body::Drummer::new(drawn).plain();
    let steady = base.steady * 0.35;
    let drummer = body::Drummer {
        double: true,
        gravity: style == Style::Black,
        sway: 0.0,
        lean: [0.0; 4],
        push: base.push.abs() * 0.25,
        back: base.back * 0.35,
        drag: base.drag * 0.5,
        steady,
        ..base
    };
    let bias = steady + 0.0015;
    let clock = body::Clock::straight(f64::from(chart_bpm));
    let perf = drummer.perform(&written, clock);
    let end_ticks = (end.to_f64() * 2048.0).round() as i64;
    let mut performed = Vec::with_capacity(perf.played.len());
    for x in &perf.played {
        let bars = (x.at + bias) * f64::from(chart_bpm) / 240.0;
        let ticks = ((bars * 2048.0).round() as i64).clamp(0, end_ticks.saturating_sub(1));
        let at = Q::bars(ticks).over(Q::bars(2048))?;
        let tn = if matches!(x.piece, Drum::Snare | Drum::Ghost) {
            f.snare
        } else {
            0.0
        };
        performed.push(struck(at, x.piece, x.loud, tn)?);
    }
    performed.sort_by_key(|a| a.at);
    let quiet = || {
        GroupStrip::plain(Track {
            level: -4.0,
            ..Track::PLAIN
        })
    };
    let kit_sound = if matches!(style, Style::Black | Style::Doom) {
        kit::STAGE
    } else {
        kit::TIGHT
    };
    score.kit_following(
        "kit",
        &[Form, Drums],
        guitars,
        Kit {
            preset: kit_sound,
            notes: performed,
            groups: KitStrips {
                kick: GroupStrip::plain(Track::LOW),
                snare: GroupStrip::plain(Track {
                    level: -2.0,
                    room: Some(-18.0),
                    ..Track::PLAIN
                }),
                cymbals: GroupStrip::plain(Track {
                    level: -6.0,
                    room: Some(-20.0),
                    ..Track::PLAIN
                }),
                hats: quiet(),
                toms: quiet(),
                hands: quiet(),
            },
        },
    )?;
    Ok(score)
}

/// The gate's threshold open (under everything) and shut (over full scale).
const OPEN: f32 = -96.0;
const SHUT: f32 = 6.0;

// ---- Each option's stable key (what a pick draws by) ------------------------

impl Key for Tuning {
    fn key(self) -> u64 {
        self.lowest() as u64
    }
}

impl Key for Shape {
    fn key(self) -> u64 {
        match self {
            Shape::Ninth => 1,
            Shape::Grind => 2,
            Shape::Tritone => 3,
        }
    }
}

impl Key for TempoBand {
    fn key(self) -> u64 {
        match self {
            TempoBand::Drawn => 0,
            TempoBand::Slow => 1,
            TempoBand::Etude => 2,
        }
    }
}

impl Key for Option<Opening> {
    fn key(self) -> u64 {
        match self {
            None => 0,
            Some(Opening::Dive) => 1,
            Some(Opening::Pickup) => 2,
        }
    }
}

impl Key for Ending {
    fn key(self) -> u64 {
        match self {
            Ending::Stab => 1,
            Ending::Ring => 2,
        }
    }
}

impl Key for Cymbals {
    fn key(self) -> u64 {
        match self {
            Cymbals::China => 1,
            Cymbals::ChinaRide => 2,
            Cymbals::Hats => 3,
        }
    }
}

/// What the cymbals play through the riff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cymbals {
    /// A china on every quarter.
    China,
    /// A china on the half notes, a ride between.
    ChinaRide,
    /// Hats on the quarters (eighths would strike in the cell's hole).
    Hats,
}

/// The edge an automated value steps over where a section hands it on.
const EDGE: Q = Q::ratio::<1, 2048>();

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
