//! Whole-part players. Only the player knows how its instrument speaks.
use super::{Plan, Player, Reason, Report};
use crate::pattern::form::{Line as Curve, Placed};
use crate::pattern::line::{Intent, Line, Note};
use crate::pattern::score::{
    Fretted, Growled, Mouth, Out, Pads, Part, Pitch, Rigged, Role as SectionRole, Sounding,
    Swelled, Voiced, Wobble,
};
use crate::pattern::time::{Q, Refused, refuse};
use synth::instruments::Kind as Role;
use synth::instruments::node::{self, Listed};
use synth::song::{Kind, Port, Semitones};

fn integer(p: f32) -> Result<Pitch, Refused> {
    if p.fract() != 0.0 {
        return refuse(format!("fractional pitch {p} on a whole-note part"));
    }
    Pitch::new(p as i32)
}

type Attacks<H> = Vec<(Placed<Sounding<H>>, Intent)>;

/// One octave decision for each whole voice, admitting the most notes,
/// ties nearest home. Merge into one hit stream for the seat's instrument.
fn play<K: Listed>(
    row: &K,
    music: &Line,
    bends: bool,
    joins: bool,
    report: &mut Report,
) -> Result<Attacks<K::Hit>, Refused> {
    let Line::Notes(_, voices) = music else {
        return refuse("pitched player needs notes");
    };
    if row.polyphony().is_some_and(|n| voices.len() > n) {
        return refuse("too many voices for one seat");
    }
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
        report.voices.push(Some(octaves));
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
                .min_by_key(|(word, h)| concessions(intent, word, row.legato(h), bends));
            let Some((_, hit)) = choice else {
                report.missed.push((i, Reason::NoHit));
                continue;
            };
            notes.push((
                Placed {
                    at: n.at,
                    len: n.len,
                    v: Sounding {
                        hit,
                        vel: n.v.vel,
                        glide: intent.glide.filter(|_| bends),
                    },
                },
                intent,
            ));
        }
    }
    notes.sort_by_key(|n| n.0.at);
    Ok(notes)
}

/// How much of what is asked for a hit cannot do.
fn concessions(ask: Intent, word: &str, joined: bool, bends: bool) -> usize {
    [
        ask.joined && !joined,
        ask.short && !matches!(word, "short" | "muted" | "staccato" | "dead" | "shut"),
        ask.accent && !matches!(word, "hard" | "open" | "picked"),
        ask.glide.is_some() && !bends,
    ]
    .into_iter()
    .filter(|lost| *lost)
    .count()
}

pub struct ListedPlayer<K: Listed> {
    pub name: &'static str,
    pub role: Role,
    pub recipe: K,
    pub pitch: Option<Port<K, Semitones>>,
}

impl<K: Listed> Player for ListedPlayer<K> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn role(&self) -> Role {
        self.role
    }
    fn polyphony(&self) -> Option<usize> {
        self.recipe.polyphony()
    }
    fn compass(&self) -> Option<(f32, f32)> {
        Some(self.recipe.range())
    }
    fn accepts(&self, music: &Line) -> bool {
        matches!(music, Line::Sweeps(_)) == (&self.recipe as &dyn std::any::Any).is::<node::Riser>()
    }
    fn perform(&self, music: &Line, _: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let mut report = Report::default();
        if let (Line::Sweeps(sweeps), Some(recipe)) = (
            music,
            (&self.recipe as &dyn std::any::Any).downcast_ref::<node::Riser>(),
        ) {
            let mut notes = Vec::new();
            report.given = sweeps.len();
            for (i, n) in sweeps.iter().enumerate() {
                let (a, b) = (n.v.from_hz, n.v.to_hz);
                let (low, high, way) = if a < b {
                    (a, b, node::Way::Up)
                } else {
                    (b, a, node::Way::Down)
                };
                let hit = node::Sweep { low, high, way };
                if recipe.plays(&hit) {
                    notes.push(Placed {
                        at: n.at,
                        len: n.len,
                        v: Sounding {
                            hit,
                            vel: n.v.vel,
                            glide: None,
                        },
                    });
                } else {
                    report.missed.push((i, Reason::NoHit));
                }
            }
            let voice = Voiced {
                recipe: *recipe,
                notes,
                pitch: Some(node::Riser::PITCH),
            };
            return Ok((
                Part::Voiced {
                    voice: Box::new(voice),
                    out,
                },
                report,
            ));
        }
        let notes = play(&self.recipe, music, self.pitch.is_some(), true, &mut report)?
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        let voice = Voiced {
            recipe: self.recipe.clone(),
            notes,
            pitch: self.pitch,
        };
        Ok((
            Part::Voiced {
                voice: Box::new(voice),
                out,
            },
            report,
        ))
    }
}

/// Seconds a tremolo's pick lies on the ringing string before it lets go
/// (an estimate).
const PICK: f32 = 0.003;

pub struct GuitarPlayer {
    pub name: &'static str,
    pub role: Role,
    pub guitar: node::Guitar,
    pub takes: u8,
}

impl Player for GuitarPlayer {
    fn name(&self) -> &'static str {
        self.name
    }
    fn role(&self) -> Role {
        self.role
    }
    fn polyphony(&self) -> Option<usize> {
        self.guitar.polyphony()
    }
    fn compass(&self) -> Option<(f32, f32)> {
        Some(self.guitar.range())
    }
    fn perform(&self, music: &Line, _: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let mut report = Report::default();
        let mut notes = Vec::new();
        let mut guitar = self.guitar;
        // A rigged part has no hammer flag. Record that concession, and
        // keep the hand moving on connected strokes instead of restarting
        // every one with a heavy downstroke. Bends have their own curve.
        for (n, ask) in play(&self.guitar, music, true, false, &mut report)? {
            let touch = if ask.tremolo {
                guitar.patch.contact = PICK;
                dsp::Touch::Tremolo
            } else if ask.short {
                dsp::Touch::Muted
            } else if ask.accent {
                dsp::Touch::Picked
            } else if ask.joined {
                dsp::Touch::Up
            } else {
                n.v.hit.touch
            };
            notes.push(Placed {
                at: n.at,
                len: n.len,
                v: Fretted {
                    pitch: integer(n.v.hit.pitch)?,
                    vel: n.v.vel,
                    touch,
                    glide: n.v.glide,
                    joined: ask.joined && matches!(touch, dsp::Touch::Up),
                },
            });
        }
        Ok((
            Part::Voiced {
                voice: Box::new(Rigged {
                    guitar,
                    takes: self.takes,
                    spread: 1.0,
                    notes,
                }),
                out,
            },
            report,
        ))
    }
}

/// A writer's filter ride is relative to an open strip (18 kHz). Multiply
/// at both sets of knots so neither a short dip nor a section edge is lost.
fn under_ride(ceiling: Curve, ride: &Curve) -> Result<Curve, Refused> {
    if ride.is_empty() {
        return Ok(ceiling);
    }
    if ceiling.is_empty() {
        return Ok(ride.clone());
    }
    ceiling.with(ride, |top, ride| {
        let open = ride.unwrap_or(18_000.0) / 18_000.0;
        top.unwrap_or(18_000.0) * open.clamp(0.0, 1.0)
    })
}

pub struct PadPlayer {
    pub name: &'static str,
    pub role: Role,
    pub setting: node::pad::Setting,
}

impl Player for PadPlayer {
    fn name(&self) -> &'static str {
        self.name
    }
    fn role(&self) -> Role {
        self.role
    }
    fn polyphony(&self) -> Option<usize> {
        node::Pad::with(self.setting).polyphony()
    }
    fn compass(&self) -> Option<(f32, f32)> {
        Some(node::Pad::with(self.setting).range())
    }
    fn perform(&self, music: &Line, plan: &Plan, mut out: Out) -> Result<(Part, Report), Refused> {
        // In open space let the upper partials flower towards the hand-off.
        if self.role == Role::Pad
            && let Out::Strip(strip) = &mut out
        {
            let mut ceiling = Curve::new();
            for s in &plan.sections {
                let top = 1250.0 + 4800.0 * s.energy;
                let (from, to) = match s.role {
                    SectionRole::Open | SectionRole::Quiet | SectionRole::Lift => (620.0, top),
                    SectionRole::Close => (top, 530.0),
                    SectionRole::Hard => (0.6 * top, 0.45 * top),
                    SectionRole::Gap => (400.0, 400.0),
                };
                ceiling.reach(s.span.from(), from, Q::ratio::<1, 2048>())?;
                ceiling.to(s.span.to(), to)?;
            }
            strip.lowpass = under_ride(ceiling, &strip.lowpass)?;
        }
        let mut report = Report::default();
        let mut notes = Vec::new();
        for (n, _) in play(
            &node::Pad::with(self.setting),
            music,
            false,
            false,
            &mut report,
        )? {
            notes.push(Placed {
                at: n.at,
                len: n.len,
                v: Swelled {
                    pitch: integer(n.v.hit.pitch)?,
                    vel: n.v.vel,
                },
            });
        }
        Ok((
            Part::Voiced {
                voice: Box::new(Pads {
                    setting: self.setting,
                    notes,
                }),
                out,
            },
            report,
        ))
    }
}

#[derive(Default)]
struct Vowels {
    periods: Vec<(Q, Q)>,
    depth: Curve,
    fold: Curve,
    throat: Curve,
    drive: Curve,
}

/// Draw a bar of whole-beat subdivisions. The first downbeat continues
/// the quarter-note pulse across the gap, and every bar has a reply.
fn rates(rng: &mut seed::Rng, fast: f32, first: bool) -> [i64; 4] {
    let mut rates = std::array::from_fn(|_| {
        let x = rng.unit();
        if x < 0.2 + 0.35 * (1.0 - fast) {
            4
        } else if x < 0.55 + 0.15 * (1.0 - fast) {
            8
        } else if x < 0.82 {
            12
        } else {
            16
        }
    });
    let [a, b, c, d] = &mut rates;
    if first {
        *a = 4;
    }
    if *a == *b && *b == *c && *c == *d {
        *c = if *a == 4 { 8 } else { 4 };
    }
    rates
}

impl Vowels {
    // The mouth never restarts mid-cycle. Every period divides a beat,
    // including the triplet. Split beats fall back to the subdivision
    // shared by the attacks, so a pickup also finds the mouth closed.
    fn phrase<H>(
        &mut self,
        plan: &Plan,
        hits: &Attacks<H>,
        voice: Option<(&super::genre::Vowel, u64)>,
    ) -> Result<(), Refused> {
        let vowel = voice.map(|(v, _)| v);
        let beat = Q::ratio::<1, 4>();
        let mut next = 0;
        for (pass, section) in plan.passes() {
            let beats = section.span.len()?.times(4)?.floor();
            let mut minimum = 4;
            let mut syncopation = seed::Rng::stream(
                voice.map_or(plan.bpm.get().to_bits(), |(_, seed)| seed),
                seed::from_text("vowels"),
                pass as u64,
            );
            let mut bar = [4; 4].into_iter();
            for i in 0..beats {
                let at = section.span.from().plus(beat.times(i)?)?;
                let end = at.plus(beat)?;
                let answer = (i / 4 + pass as i64) % 2 == 1;
                let lift = section.role == SectionRole::Lift;
                let heat = section.energy
                    * if lift {
                        0.35 + 0.65 * i as f32 / beats as f32
                    } else {
                        1.0
                    };
                let mut rate: i64 = match section.role {
                    SectionRole::Lift if i >= beats - 2 => 16,
                    SectionRole::Lift if i * 4 >= beats * 3 => 12,
                    SectionRole::Lift if i * 2 >= beats => 8,
                    SectionRole::Hard => {
                        if i % 4 == 0 {
                            bar = rates(&mut syncopation, vowel.map_or(0.5, |v| v.fast), i == 0)
                                .into_iter();
                        }
                        bar.next()
                            .ok_or_else(|| Refused("missing wobble beat".into()))?
                    }
                    _ => 4,
                };
                if lift {
                    rate = rate.max(minimum);
                }
                let mut bite = 0.0;
                while let Some((note, intent)) = hits.get(next) {
                    if note.at >= end {
                        break;
                    }
                    if intent.accent {
                        bite = 1.0;
                    }
                    if note.at > at {
                        rate = if note.at.minus(at)? == Q::ratio::<1, 8>() && rate <= 8 {
                            8
                        } else {
                            16
                        };
                    }
                    next += 1;
                }
                if lift {
                    minimum = rate;
                }
                let speed = (rate - 4) as f32 / 12.0;
                let reply = if answer { 1.0 } else { -1.0 };
                let edge = Q::ratio::<1, 32>();
                let period = Q::BAR.over(Q::bars(rate))?;
                let change = self.periods.last().is_some_and(|&(_, last)| period != last);
                self.periods.push((at, period));
                let depth =
                    (0.20 + 0.68 * heat + 0.12 * speed).min(1.0) * vowel.map_or(1.0, |v| v.depth);
                if let Some(&(_, last)) = self.depth.points().last() {
                    self.depth.to(at, last)?;
                }
                // Even a slower reply can bark after a fast pulse. Ease
                // out of the closed phase over its first sixteenth.
                if change {
                    self.depth.reach(at, 0.0, Q::ratio::<1, 2048>())?;
                    self.depth.to(at.plus(Q::sixteenths(1))?, depth)?;
                } else {
                    self.depth.reach(at, depth, edge)?;
                }
                if vowel.is_some_and(|v| v.smooth) {
                    let target = vowel.map_or(4.0, |v| v.drive_db) * heat + 1.5 * speed + bite;
                    if let Some(&(_, last)) = self.drive.points().last() {
                        self.drive.to(at, last)?;
                    }
                    self.drive.reach(at, target, edge)?;
                } else {
                    for (line, target) in [
                        (
                            &mut self.fold,
                            vowel.map_or(0.14, |v| v.fold) * heat + 0.08 * speed + 0.05 * reply,
                        ),
                        (
                            &mut self.throat,
                            vowel.map_or(0.32, |v| v.throat) * heat - 0.16 * speed + 0.13 * reply,
                        ),
                        (
                            &mut self.drive,
                            vowel.map_or(4.0, |v| v.drive_db) * heat + 1.5 * speed + bite,
                        ),
                    ] {
                        if let Some(&(_, last)) = line.points().last() {
                            line.to(at, last)?;
                        }
                        line.reach(at, target, edge)?;
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct WobblePlayer {
    pub name: &'static str,
    pub role: Role,
    pub preset: node::WobblePreset,
    pub vowel: Option<(&'static super::genre::Vowel, u64)>,
}

impl Player for WobblePlayer {
    fn name(&self) -> &'static str {
        self.name
    }
    fn role(&self) -> Role {
        self.role
    }
    fn polyphony(&self) -> Option<usize> {
        Some(1)
    }
    fn compass(&self) -> Option<(f32, f32)> {
        Some(node::Wobble::new(self.preset).range())
    }
    fn perform(&self, music: &Line, plan: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let mut report = Report::default();
        let mut out = out;
        if let Out::Strip(strip) = &mut out {
            if let Some((v, _)) = self.vowel {
                strip.track.width = v.width;
                strip.track.crossover = 150.0;
                strip.track.low_mono = true;
            }
            // Keep the formants, roll off the fold's upper partials.
            let mut ceiling = Curve::new();
            for s in &plan.sections {
                ceiling.to(
                    s.span.from(),
                    1500.0 + (self.vowel.map_or(6000.0, |(v, _)| v.ceiling_hz) - 1500.0) * s.energy,
                )?;
            }
            strip.lowpass = under_ride(ceiling, &strip.lowpass)?;
        }
        let hits = play(
            &node::Wobble::new(self.preset),
            music,
            true,
            true,
            &mut report,
        )?;
        let mut notes = Vec::new();
        let mut rides = Vowels::default();
        if !hits.is_empty() {
            rides.phrase(plan, &hits, self.vowel)?;
        }
        for (n, _) in hits {
            notes.push(Placed {
                at: n.at,
                len: n.len,
                v: Growled {
                    pitch: integer(n.v.hit.pitch)?,
                    vel: n.v.vel,
                    glide: n.v.glide,
                    gain: 0.0,
                },
            });
        }
        Ok((
            Part::Voiced {
                voice: Box::new(Wobble {
                    preset: self.preset,
                    notes,
                    mouth: (!rides.periods.is_empty()).then_some(Mouth {
                        periods: rides.periods,
                        depth: rides.depth,
                        open: Curve::new(),
                        struck: Vec::new(),
                    }),
                    fold: rides.fold,
                    throat: rides.throat,
                    drive: rides.drive,
                }),
                out,
            },
            report,
        ))
    }
}

#[test]
fn a_filter_ride_stays_inside_each_players_sound() -> Result<(), Refused> {
    use super::genre::{BASSES, Sound};
    use crate::pattern::{
        score::{Bpm, Section, Strip},
        time::Span,
    };
    let plan = Plan::new(
        Bpm::whole(140)?,
        0,
        Q::BAR,
        vec![Section {
            name: "drop",
            role: SectionRole::Hard,
            span: Span::new(Q::ZERO, Q::BAR)?,
            energy: 1.,
        }],
    )?;
    let mut ride = Strip::plain(synth::fx::desk::Track::LOW);
    let half = Q::sixteenths(8);
    ride.lowpass.to(half, 9000.)?;
    ride.lowpass.to(Q::BAR, 18000.)?;
    for name in ["deep-bass", "brostep-bass"] {
        let (_, Sound::Formant(preset, v)) = *BASSES.iter().find(|(key, _)| *key == name).unwrap()
        else {
            panic!()
        };
        let player = WobblePlayer {
            name,
            role: Role::Bass,
            preset: *preset,
            vowel: Some((v, 0)),
        };
        let (part, _) = player.perform(
            &Line::Notes(Role::Bass, vec![]),
            &plan,
            Out::Strip(ride.clone()),
        )?;
        let Out::Strip(s) = part.out() else { panic!() };
        assert_eq!(s.track.width, v.width, "{name}");
        assert_eq!(
            s.lowpass.points(),
            &[
                (Q::ZERO, v.ceiling_hz * 0.5),
                (half, v.ceiling_hz * 0.5),
                (Q::BAR, v.ceiling_hz)
            ],
            "{name}"
        );
    }
    let pad = PadPlayer {
        name: "pad",
        role: Role::Pad,
        setting: node::pad::WARM.pad,
    };
    let (part, _) = pad.perform(&Line::Notes(Role::Pad, vec![]), &plan, Out::Strip(ride))?;
    let Out::Strip(s) = part.out() else { panic!() };
    let from = 0.6 * 6050.;
    let to = 0.45 * 6050.;
    assert_eq!(
        s.lowpass.points(),
        &[
            (Q::ZERO, from * 0.5),
            (half, (from + to) * 0.25),
            (Q::BAR, to)
        ]
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::line::Sweep;
    use crate::pattern::score::{Bpm, Section, Strip, Vel};
    use crate::pattern::time::Span;
    use synth::fx::desk::Track;

    fn plan(energy: f32) -> Plan {
        let section = Section {
            name: "drop",
            role: SectionRole::Hard,
            span: Span::new(Q::ZERO, Q::bars(2)).unwrap(),
            energy,
        };
        Plan::new(Bpm::whole(120).unwrap(), 0, Q::bars(2), vec![section]).unwrap()
    }

    fn out() -> Out {
        Out::Strip(Strip::plain(Track::LOW))
    }

    fn line(role: Role, notes: &[(i64, f32)]) -> Line {
        let note = |&(at, pitch): &(i64, f32)| Placed {
            at: Q::sixteenths(at),
            len: Q::sixteenths(2),
            v: Note {
                pitch,
                vel: Vel::pct::<80>(),
                intent: Intent::default(),
            },
        };
        Line::pitched(role, notes.iter().map(note).collect()).unwrap()
    }

    /// Whatever they sit at, players play what they can reach as it is written:
    /// when, how long and how high.
    #[test]
    fn a_player_plays_what_is_written() {
        let lead = Role::Lead;
        let guitar = node::Guitar::with(node::guitar::GUITAR.patch);
        let keys = ListedPlayer {
            name: "keys",
            role: lead,
            recipe: node::Grand::new(),
            pitch: None,
        };
        let players: [(Box<dyn Player>, f32); 4] = [
            (
                Box::new(GuitarPlayer {
                    name: "guitar",
                    role: lead,
                    guitar,
                    takes: 1,
                }),
                52.0,
            ),
            (
                Box::new(WobblePlayer {
                    name: "bass",
                    role: lead,
                    preset: node::wobble::GROWL,
                    vowel: None,
                }),
                36.0,
            ),
            (Box::new(keys), 67.0),
            (
                Box::new(PadPlayer {
                    name: "pad",
                    role: lead,
                    setting: node::pad::DARK.pad,
                }),
                55.0,
            ),
        ];
        for (player, root) in players {
            let notes = [0, 2, 5].map(|k| (2 * k, root + k as f32));
            let (part, report) = player
                .perform(&line(lead, &notes), &plan(0.5), out())
                .unwrap();
            assert_eq!((report.given, report.missed.len()), (3, 0));
            assert_eq!(report.voices, [Some(0)], "{}", player.name());
            let high = |p: Pitch| p.get() as f32;
            let is: Vec<(Q, Q, f32)> = if let Some(g) = part.voice::<Rigged>() {
                (g.notes.iter())
                    .map(|n| (n.at, n.len, high(n.v.pitch)))
                    .collect()
            } else if let Some(w) = part.voice::<Wobble>() {
                (w.notes.iter())
                    .map(|n| (n.at, n.len, high(n.v.pitch)))
                    .collect()
            } else if let Some(p) = part.voice::<Pads>() {
                (p.notes.iter())
                    .map(|n| (n.at, n.len, high(n.v.pitch)))
                    .collect()
            } else {
                let keys = part.voice::<Voiced<node::Grand>>().unwrap();
                (keys.notes.iter())
                    .map(|n| (n.at, n.len, n.v.hit.pitch))
                    .collect()
            };
            let two = Q::sixteenths(2);
            let want = notes.map(|(at, pitch)| (Q::sixteenths(at), two, pitch));
            assert_eq!(is, want, "{}", player.name());
        }
    }

    /// A mouth opens wider the hotter the scene, and is shut at the next stroke
    /// even where that falls between two beats.
    #[test]
    fn a_mouth_goes_by_the_scene_and_the_next_stroke() {
        let player = WobblePlayer {
            name: "bass",
            role: Role::Bass,
            preset: node::wobble::GROWL,
            vowel: None,
        };
        let play = |energy, notes: &[(i64, f32)]| {
            let music = line(Role::Bass, notes);
            let (part, _) = player.perform(&music, &plan(energy), out()).unwrap();
            let w = part.voice::<Wobble>().unwrap();
            let mouth = w.mouth.clone().unwrap();
            let first = |l: &Curve| l.points()[0].1;
            let wide = [&mouth.depth, &w.fold, &w.throat].map(first);
            (mouth.periods[0], wide)
        };
        let two = [(0, 36.0), (2, 36.0)];
        let ((start, period), loud) = play(0.9, &two);
        let (_, quiet) = play(0.1, &two);
        assert!(
            loud.iter().zip(quiet).all(|(l, q)| *l > q),
            "{loud:?} {quiet:?}"
        );
        let ((_, alone), _) = play(0.9, &two[..1]);
        assert!(period < alone, "{period:?} against {alone:?}");
        let turns = Q::sixteenths(2).minus(start).unwrap().over(period).unwrap();
        assert_eq!(turns.den(), 1, "open at the second stroke");
    }

    /// Wind goes from where it is told to where it is told, up or down, and only
    /// who has wind is given any.
    #[test]
    fn a_sweep_keeps_its_ends_and_its_way() {
        let ways = [(250.0, 9_000.0), (9_000.0, 250.0)];
        let sweep = |(i, (from_hz, to_hz))| Placed {
            at: Q::bars(i),
            len: Q::BAR,
            v: Sweep {
                from_hz,
                to_hz,
                vel: Vel::pct::<70>(),
            },
        };
        let music = Line::Sweeps((0..).zip(ways).map(sweep).collect());
        let wind = ListedPlayer {
            name: "wind",
            role: Role::Colour,
            recipe: node::Riser::new(node::riser::NOISE),
            pitch: None,
        };
        let keys = ListedPlayer {
            name: "keys",
            role: Role::Colour,
            recipe: node::Grand::new(),
            pitch: None,
        };
        assert!(wind.accepts(&music) && !keys.accepts(&music));
        let (Part::Voiced { voice, .. }, report) = wind.perform(&music, &plan(0.5), out()).unwrap()
        else {
            panic!("no wind")
        };
        assert_eq!((report.given, report.missed.len()), (2, 0));
        let blown = voice.any().downcast_ref::<Voiced<node::Riser>>().unwrap();
        for (n, (from, to)) in blown.notes.iter().zip(ways) {
            let hit = n.v.hit;
            assert_eq!((hit.low, hit.high), (from.min(to), from.max(to)));
            assert_eq!(hit.way == node::Way::Up, from < to);
            assert_eq!((n.len, n.v.vel), (Q::BAR, Vel::pct::<70>()));
        }
    }
}
