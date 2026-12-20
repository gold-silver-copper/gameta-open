//! Give each part to the player in its chair. The chart, arrangement,
//! routing, lock dependencies and part order belong to the song.
use crate::draw::Group;
use crate::form::Placed;
use crate::line::{Intent, Line, Note, Voice};
use crate::score::{
    Fretted, Guitars, Kit, Out, Pads, Part, Pitch, Score, Sounding, Swelled, Voiced,
};
use crate::time::{Refused, refuse};
use instruments::Kind as Role;
use instruments::node::{self, KitPreset, Listed};
use song::{Kind, Port, Semitones};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Compass,
    NoHit,
    NoSeat,
    InvalidStroke,
    NoGlide,
    NoJoin,
    NoMute,
    NoAccent,
}

/// One entry per source voice, in rank order. `part` locates the
/// result even where a chair spills onto a second strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seating {
    pub seat: &'static str,
    pub part: &'static str,
    pub octaves: i32,
}

/// Indices refer to source notes in voice-major order (or strokes in
/// written order). A lost gesture is not a lost note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub name: &'static str,
    pub role: Role,
    pub given: usize,
    pub voices: Vec<Option<Seating>>,
    pub missed: Vec<(usize, Reason)>,
    pub gestures: Vec<(usize, Reason)>,
}

type Player = dyn Fn(&[Voice], Out, &mut Report, Destination) -> Result<Part, Refused>;

#[derive(Clone, Copy)]
struct Destination {
    seat: &'static str,
    part: &'static str,
}

struct Seat {
    role: Role,
    name: &'static str,
    capacity: Option<usize>,
    player: Box<Player>,
}

pub struct Band {
    kit: KitPreset,
    players: Vec<Seat>,
}

impl Band {
    pub fn new(kit: KitPreset) -> Self {
        Self {
            kit,
            players: Vec::new(),
        }
    }

    /// Seats are tried in declaration order for their role. A spill
    /// seat's name doubles as its part name, unique within the score.
    fn seat<K: Listed>(
        mut self,
        role: Role,
        name: &'static str,
        recipe: K,
        make: impl Fn(&K, &[Voice], Out, &mut Report, Destination) -> Result<Part, Refused> + 'static,
    ) -> Self {
        self.players.push(Seat {
            role,
            name,
            capacity: recipe.polyphony(),
            player: Box::new(move |voices, out, report, dest| {
                make(&recipe, voices, out, report, dest)
            }),
        });
        self
    }

    /// A catalogue row, with its typed pitch port if bends are wanted.
    pub fn listed<K: Listed>(
        self,
        role: Role,
        name: &'static str,
        recipe: K,
        pitch: Option<Port<K, Semitones>>,
    ) -> Self {
        self.seat(
            role,
            name,
            recipe,
            move |recipe, voices, out, report, dest| {
                let notes = play(recipe, voices, pitch.is_some(), true, report, dest);
                let voice = Voiced {
                    recipe: recipe.clone(),
                    notes,
                    pitch,
                    levels: Vec::new(),
                };
                Ok(Part::Voiced {
                    voice: Box::new(voice),
                    out,
                })
            },
        )
    }

    /// Same player, but wire the rig and takes after the strings.
    pub fn guitar(self, role: Role, name: &'static str, guitar: node::Guitar, takes: u8) -> Self {
        self.seat(
            role,
            name,
            guitar,
            move |guitar, voices, out, report, dest| {
                let mut notes = Vec::new();
                for n in play(guitar, voices, true, false, report, dest) {
                    notes.push(Placed {
                        at: n.at,
                        len: n.len,
                        v: Fretted {
                            pitch: integer(n.v.hit.pitch)?,
                            touch: n.v.hit.touch,
                            vel: n.v.vel,
                            glide: n.v.glide,
                        },
                    });
                }
                Ok(Part::Guitars(Guitars {
                    guitar: *guitar,
                    takes,
                    notes,
                    out,
                }))
            },
        )
    }

    /// This shape has an ensemble after the pad.
    pub fn pad(self, role: Role, name: &'static str, setting: node::pad::Setting) -> Self {
        self.seat(
            role,
            name,
            node::Pad::with(setting),
            |pad, voices, out, report, dest| {
                let mut notes = Vec::new();
                for n in play(pad, voices, false, false, report, dest) {
                    notes.push(Placed {
                        at: n.at,
                        len: n.len,
                        v: Swelled {
                            pitch: integer(n.v.hit.pitch)?,
                            vel: n.v.vel,
                        },
                    });
                }
                Ok(Part::Pads(Pads {
                    setting: pad.setting,
                    notes,
                    out,
                }))
            },
        )
    }
}

fn integer(p: f32) -> Result<Pitch, Refused> {
    if p.fract() != 0.0 {
        return refuse(format!("fractional pitch {p} on a whole-note part"));
    }
    Pitch::new(p as i32)
}

impl<G: Group> Score<G> {
    /// Assign each written part its role's ordered seats. Each seat
    /// takes whole voices, from the bottom up. Unassigned notes are
    /// reported, never arpeggiated or folded into another octave alone.
    pub fn given_to(&self, band: &Band) -> Result<(Self, Vec<Report>), Refused> {
        let mut score = self.clone();
        let mut reports = Vec::new();
        let mut extra = Vec::new();
        for (name, reads, part) in score.parts_mut() {
            let line = part.line(self.chart.bpm.get())?;
            let role = line.role();
            let mut report = Report {
                name,
                role,
                given: 0,
                voices: Vec::new(),
                missed: Vec::new(),
                gestures: Vec::new(),
            };
            *part = match line {
                Line::Drums(notes) => {
                    report.given = notes.len();
                    let kit = node::Kit::new(band.kit);
                    let mut strokes = Vec::new();
                    for (i, n) in notes.into_iter().enumerate() {
                        let hit = node::Stroke::of(n.v.drum)
                            .tuned(n.v.tune)
                            .roll(n.v.roll.unwrap_or(0.0));
                        if kit.plays(&hit) {
                            strokes.push(n);
                        } else {
                            report.missed.push((i, Reason::InvalidStroke));
                        }
                    }
                    if let Part::Kit(k) = part {
                        Part::Kit(Box::new(Kit {
                            preset: band.kit,
                            notes: strokes,
                            groups: k.groups.clone(),
                        }))
                    } else {
                        let notes = strokes
                            .into_iter()
                            .map(|n| Placed {
                                at: n.at,
                                len: n.len,
                                v: Sounding {
                                    hit: node::Stroke::of(n.v.drum)
                                        .tuned(n.v.tune)
                                        .roll(n.v.roll.unwrap_or(0.0)),
                                    vel: n.v.vel,
                                    glide: None,
                                },
                            })
                            .collect();
                        Part::Voiced {
                            voice: Box::new(Voiced {
                                recipe: kit,
                                notes,
                                pitch: None,
                                levels: Vec::new(),
                            }),
                            out: output(part)?,
                        }
                    }
                }
                Line::Notes(_, voices) => {
                    // All chairs seat from the bottom up. Never split a
                    // voice between seats, even when a seat has rests.
                    let mut remaining = voices.as_slice();
                    let mut first = None;
                    for seat in band.players.iter().filter(|p| p.role == role) {
                        if first.is_some() && remaining.is_empty() {
                            break;
                        }
                        let n = seat
                            .capacity
                            .unwrap_or(remaining.len())
                            .min(remaining.len());
                        let (here, rest) = remaining
                            .split_at_checked(n)
                            .ok_or_else(|| Refused("seat past voice count".into()))?;
                        remaining = rest;
                        let dest = Destination {
                            seat: seat.name,
                            part: if first.is_none() { name } else { seat.name },
                        };
                        let played = (seat.player)(here, output(part)?, &mut report, dest)?;
                        if first.is_none() {
                            first = Some(played);
                        } else {
                            extra.push((dest.part, reads.clone(), played));
                        }
                    }
                    for voice in remaining {
                        report.voices.push(None);
                        for _ in voice {
                            report.missed.push((report.given, Reason::NoSeat));
                            report.given += 1;
                        }
                    }
                    let Some(played) = first else {
                        // The slot stays in the routing, but nobody played.
                        match part {
                            Part::Guitars(g) => g.notes.clear(),
                            Part::Pads(p) => p.notes.clear(),
                            Part::Wobble(w) => w.notes.clear(),
                            Part::Voiced { voice, .. } => voice.rest(),
                            _ => return refuse("no pitched slot"),
                        }
                        reports.push(report);
                        continue;
                    };
                    played
                }
            };
            reports.push(report);
        }
        // Append, never insert: the chart's existing pump and bus handles
        // still refer to their original parts. Each seat has its own scope.
        for (name, reads, part) in extra {
            score.push::<Part>(name, &reads, part)?;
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

/// One octave decision for each whole voice, admitting the most notes,
/// ties nearest home. Merge into one hit stream for the seat's instrument.
fn play<K: Listed>(
    row: &K,
    voices: &[Voice],
    bends: bool,
    joins: bool,
    report: &mut Report,
    dest: Destination,
) -> Vec<Placed<Sounding<K::Hit>>> {
    let (lo, hi) = row.range();
    let fits = |pitch: f32| (lo..=hi).contains(&pitch);
    let moved = |n: &Placed<Note>, octave: i32| n.v.pitch + (12 * octave) as f32;
    let mut notes = Vec::new();
    for voice in voices {
        let octaves = (-10i32..=10)
            .max_by_key(|&octave| {
                let count = voice.iter().filter(|n| fits(moved(n, octave))).count();
                (count, -octave.abs())
            })
            .unwrap_or(0);
        report.voices.push(Some(Seating {
            seat: dest.seat,
            part: dest.part,
            octaves,
        }));
        for n in voice {
            let i = report.given;
            report.given += 1;
            let pitch = moved(n, octaves);
            if !fits(pitch) {
                report.missed.push((i, Reason::Compass));
                continue;
            }
            let intent = n.v.intent;
            // An unpitched row (noise sweep, drum machine) can advertise
            // a nominal note but is indifferent to the pitch asked for.
            let unpitched = lo == hi && row.hits(pitch) == row.hits(pitch + 1.0);
            let choice = row
                .hits(pitch)
                .into_iter()
                .filter(|(_, h)| !unpitched && row.plays(h) && (joins || !row.legato(h)))
                .min_by_key(|(word, h)| concessions(intent, word, row.legato(h), bends).count());
            let Some((word, hit)) = choice else {
                report.missed.push((i, Reason::NoHit));
                continue;
            };
            report
                .gestures
                .extend(concessions(intent, word, row.legato(&hit), bends).map(|r| (i, r)));
            notes.push(Placed {
                at: n.at,
                len: n.len,
                v: Sounding {
                    hit,
                    vel: n.v.vel,
                    glide: intent.glide.filter(|_| bends),
                },
            });
        }
    }
    notes.sort_by_key(|n| n.at);
    notes
}

fn concessions(ask: Intent, word: &str, joined: bool, bends: bool) -> impl Iterator<Item = Reason> {
    [
        (ask.joined && !joined).then_some(Reason::NoJoin),
        (ask.short && !matches!(word, "short" | "muted" | "staccato" | "dead" | "shut"))
            .then_some(Reason::NoMute),
        (ask.accent && !matches!(word, "hard" | "open" | "picked")).then_some(Reason::NoAccent),
        (ask.glide.is_some() && !bends).then_some(Reason::NoGlide),
    ]
    .into_iter()
    .flatten()
}
