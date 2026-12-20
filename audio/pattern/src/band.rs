//! Give each part to the player in its chair. The chart, arrangement,
//! routing, lock dependencies and part order belong to the song.
use crate::draw::Group;
use crate::form::Placed;
use crate::line::{Intent, Line, Note};
use crate::score::{Fretted, Guitars, Kit, Out, Pads, Part, Pitch, Score, Sounding, Swelled, Voiced};
use crate::time::{Refused, refuse};
use instruments::Kind as Role;
use instruments::node::{self, KitPreset, Listed};
use song::{Kind, Port, Semitones};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Compass,
    NoHit,
    Simultaneous,
    InvalidStroke,
    NoGlide,
    NoJoin,
    NoMute,
    NoAccent,
}

/// Indices refer to the source line. A lost gesture is not a lost note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub name: &'static str,
    pub role: Role,
    pub given: usize,
    pub octaves: i32,
    pub missed: Vec<(usize, Reason)>,
    pub gestures: Vec<(usize, Reason)>,
}

type Player = dyn Fn(&[Placed<Note>], Out, &mut Report) -> Result<Part, Refused>;

pub struct Band {
    kit: KitPreset,
    players: Vec<(Role, Box<Player>)>,
}

impl Band {
    pub fn new(kit: KitPreset) -> Self {
        Self { kit, players: Vec::new() }
    }

    /// A catalogue row, with its typed pitch port if bends are wanted.
    pub fn listed<K: Listed>(mut self, role: Role, recipe: K, pitch: Option<Port<K, Semitones>>) -> Self {
        self.players.push((role, Box::new(move |line, out, report| {
            let notes = play(&recipe, line, pitch.is_some(), true, report);
            let voice = Voiced { recipe: recipe.clone(), notes, pitch, levels: Vec::new() };
            Ok(Part::Voiced { voice: Box::new(voice), out })
        })));
        self
    }

    /// Same player, but wire the rig and takes after the strings.
    pub fn guitar(mut self, role: Role, guitar: node::Guitar, takes: u8) -> Self {
        self.players.push((role, Box::new(move |line, out, report| {
            let mut notes = Vec::new();
            for n in play(&guitar, line, true, false, report) {
                notes.push(Placed { at: n.at, len: n.len, v: Fretted {
                    pitch: integer(n.v.hit.pitch)?, touch: n.v.hit.touch,
                    vel: n.v.vel, glide: n.v.glide,
                }});
            }
            Ok(Part::Guitars(Guitars { guitar, takes, notes, out }))
        })));
        self
    }

    /// This shape has an ensemble after the pad.
    pub fn pad(mut self, role: Role, setting: node::pad::Setting) -> Self {
        self.players.push((role, Box::new(move |line, out, report| {
            let mut notes = Vec::new();
            for n in play(&node::Pad::with(setting), line, false, false, report) {
                notes.push(Placed { at: n.at, len: n.len, v: Swelled {
                    pitch: integer(n.v.hit.pitch)?, vel: n.v.vel,
                }});
            }
            Ok(Part::Pads(Pads { setting, notes, out }))
        })));
        self
    }
}

fn integer(p: f32) -> Result<Pitch, Refused> {
    if p.fract() != 0.0 {
        return refuse(format!("fractional pitch {p} on a whole-note part"));
    }
    Pitch::new(p as i32)
}

impl<G: Group> Score<G> {
    pub fn given_to(&self, band: &Band) -> Result<(Self, Vec<Report>), Refused> {
        let mut score = self.clone();
        let mut reports = Vec::new();
        for (name, _, part) in &mut score.parts {
            let line = part.line(self.chart.bpm.get())?;
            let role = line.role();
            let mut report = Report {
                name, role, given: 0, octaves: 0, missed: Vec::new(), gestures: Vec::new(),
            };
            *part = match line {
                Line::Drums(notes) => {
                    report.given = notes.len();
                    let kit = node::Kit::new(band.kit);
                    let mut strokes = Vec::new();
                    for (i, n) in notes.into_iter().enumerate() {
                        let hit = node::Stroke::of(n.v.drum).tuned(n.v.tune).roll(n.v.roll.unwrap_or(0.0));
                        if kit.plays(&hit) {
                            strokes.push(n);
                        } else {
                            report.missed.push((i, Reason::InvalidStroke));
                        }
                    }
                    if let Part::Kit(k) = part {
                        Part::Kit(Box::new(Kit { preset: band.kit, notes: strokes, groups: k.groups.clone() }))
                    } else {
                        let notes = strokes.into_iter().map(|n| Placed {
                            at: n.at, len: n.len, v: Sounding {
                                hit: node::Stroke::of(n.v.drum).tuned(n.v.tune).roll(n.v.roll.unwrap_or(0.0)),
                                vel: n.v.vel, glide: None,
                            },
                        }).collect();
                        Part::Voiced {
                            voice: Box::new(Voiced { recipe: kit, notes, pitch: None, levels: Vec::new() }),
                            out: output(part)?,
                        }
                    }
                }
                Line::Notes(_, notes) => {
                    report.given = notes.len();
                    let Some((_, player)) = band.players.iter().rev().find(|p| p.0 == role) else {
                        return refuse(format!("nobody playing {role:?}"));
                    };
                    player(&notes, output(part)?, &mut report)?
                }
            };
            reports.push(report);
        }
        Ok((score, reports))
    }
}

fn output(part: &Part) -> Result<Out, Refused> {
    Ok(match part {
        Part::Guitars(g) => g.out.clone(),
        Part::Wobble(w) => w.out.clone(),
        Part::Pads(p) => p.out.clone(),
        Part::Voiced { out, .. } => out.clone(),
        _ => return refuse("no single output for this part"),
    })
}

/// Keep the loudest playable note at each onset, ties to the lowest,
/// then to written order. The next attack takes over from a held note.
/// Choose the one octave shift admitting most notes, ties nearest home.
fn play<K: Listed>(
    row: &K, line: &[Placed<Note>], bends: bool, joins: bool, report: &mut Report,
) -> Vec<Placed<Sounding<K::Hit>>> {
    let (lo, hi) = row.range();
    let fits = |pitch: f32| (lo..=hi).contains(&pitch);
    let moved = |n: &Placed<Note>, octave: i32| n.v.pitch + (12 * octave) as f32;
    report.octaves = (-10i32..=10).max_by_key(|&octave| {
        let count = line.iter().filter(|n| fits(moved(n, octave))).count();
        (count, -octave.abs())
    }).unwrap_or(0);
    let mut order: Vec<_> = line.iter().enumerate().collect();
    order.sort_by(|(_, a), (_, b)| a.at.cmp(&b.at).then_with(|| {
        if row.mono() {
            b.v.vel.get().total_cmp(&a.v.vel.get()).then(a.v.pitch.total_cmp(&b.v.pitch))
        } else {
            std::cmp::Ordering::Equal
        }
    }));
    let mut notes: Vec<Placed<Sounding<K::Hit>>> = Vec::new();
    for (i, n) in order {
        let pitch = moved(n, report.octaves);
        if !fits(pitch) {
            report.missed.push((i, Reason::Compass));
            continue;
        }
        if row.mono() && notes.last().is_some_and(|old| old.at == n.at) {
            report.missed.push((i, Reason::Simultaneous));
            continue;
        }
        let intent = n.v.intent;
        // An unpitched row (noise sweep, drum machine) can advertise
        // a nominal note but is indifferent to the pitch asked for.
        let unpitched = lo == hi && row.hits(pitch) == row.hits(pitch + 1.0);
        let choice = row.hits(pitch).into_iter()
            .filter(|(_, h)| !unpitched && row.plays(h) && (joins || !row.legato(h)))
            .min_by_key(|(word, h)| concessions(intent, word, row.legato(h), bends).count());
        let Some((word, hit)) = choice else {
            report.missed.push((i, Reason::NoHit));
            continue;
        };
        report.gestures.extend(concessions(intent, word, row.legato(&hit), bends).map(|r| (i, r)));
        notes.push(Placed { at: n.at, len: n.len, v: Sounding {
            hit, vel: n.v.vel, glide: intent.glide.filter(|_| bends),
        }});
    }
    notes
}

fn concessions(ask: Intent, word: &str, joined: bool, bends: bool) -> impl Iterator<Item = Reason> {
    [
        (ask.joined && !joined).then_some(Reason::NoJoin),
        (ask.short && !matches!(word, "short" | "muted" | "staccato" | "dead" | "shut")).then_some(Reason::NoMute),
        (ask.accent && !matches!(word, "hard" | "open" | "picked")).then_some(Reason::NoAccent),
        (ask.glide.is_some() && !bends).then_some(Reason::NoGlide),
    ].into_iter().flatten()
}
