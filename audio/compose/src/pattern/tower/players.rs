//! Whole-part players. Only the player knows how its instrument speaks.
use super::{Plan, Player, Reason, Report, Seating};
use crate::pattern::body::{Clock, Drummer, Stroke, Why};
use crate::pattern::form::{Line as Curve, Placed};
use crate::pattern::line::{Intent, Line, Note};
use crate::pattern::score::Role as SectionRole;
use crate::pattern::score::{
    Fretted, GroupStrip, Growled, Guitars, Kit, KitStrips, Mouth, Out, Pads, Part, Pitch, Sounding,
    Swelled, Vel, Voiced, Wobble,
};
use crate::pattern::time::{Q, Refused, refuse};
use synth::instruments::Kind as Role;
use synth::instruments::node::{self, KitPreset, Listed};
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
    let voices = match music {
        Line::Notes(_, voices) => voices,
        Line::Drums(_) => return refuse("pitched player needs notes"),
        Line::Sweeps(notes) => {
            report.given = notes.len();
            report
                .missed
                .extend((0..notes.len()).map(|i| (i, Reason::NoHit)));
            return Ok(Vec::new());
        }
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
        report.voices.push(Some(Seating {
            seat: report.name,
            part: report.name,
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
        let mut report = Report::new(self.name, self.role);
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
                levels: Vec::new(),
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
            levels: Vec::new(),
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
        let mut report = Report::new(self.name, self.role);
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
            Part::Guitars(Guitars {
                guitar,
                takes: self.takes,
                notes,
                out,
            }),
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
    fn at(line: &Curve, t: Q) -> f32 {
        let pts = line.points();
        let i = pts.partition_point(|&(when, _)| when <= t);
        let (left, right) = pts.split_at(i);
        let Some(&(a, from)) = left.last() else {
            return right.first().map_or(18_000.0, |p| p.1);
        };
        let Some(&(b, to)) = right.first() else {
            return from;
        };
        let f = (t.to_f64() - a.to_f64()) / (b.to_f64() - a.to_f64());
        from + (to - from) * f as f32
    }
    let times = ceiling
        .points()
        .iter()
        .chain(ride.points())
        .map(|&(t, _)| t)
        .collect::<std::collections::BTreeSet<_>>();
    let mut out = Curve::new();
    for t in times {
        out.to(
            t,
            at(&ceiling, t) * (at(ride, t) / 18_000.0).clamp(0.0, 1.0),
        )?;
    }
    Ok(out)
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
        let mut report = Report::new(self.name, self.role);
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
            Part::Pads(Pads {
                setting: self.setting,
                notes,
                out,
            }),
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
        for (pass, section) in super::compose::occurrences(plan) {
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
        let mut report = Report::new(self.name, self.role);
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
            Part::Wobble(Wobble {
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
                out,
            }),
            report,
        ))
    }
}

pub struct KitPlayer {
    preset: KitPreset,
    drummer: Option<Drummer>,
}

impl KitPlayer {
    pub fn new(preset: KitPreset, seed: u64) -> Self {
        let acoustic = node::KitAir::of(&node::Kit::new(preset)).shares();
        Self {
            preset,
            drummer: acoustic.then(|| Drummer::new(seed).plain()),
        }
    }
    /// Transcribe an existing performance including its feel, not a
    /// new interpretation. Drum machines always do this.
    pub fn written(preset: KitPreset) -> Self {
        Self {
            preset,
            drummer: None,
        }
    }
}

impl Player for KitPlayer {
    fn name(&self) -> &'static str {
        self.preset.name
    }
    fn role(&self) -> Role {
        Role::Drums
    }
    fn polyphony(&self) -> Option<usize> {
        None
    }
    fn perform(&self, music: &Line, plan: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let Line::Drums(strokes) = music else {
            return refuse("a kit needs strokes");
        };
        let mut report = Report::new(self.name(), Role::Drums);
        report.given = strokes.len();
        let recipe = node::Kit::new(self.preset);
        let mut source = Vec::new();
        let mut notes = Vec::new();
        for (i, n) in strokes.iter().enumerate() {
            let hit = node::Stroke::of(n.v.drum)
                .tuned(n.v.tune)
                .roll(n.v.roll.unwrap_or(0.0));
            if recipe.plays(&hit) {
                source.push(i);
                notes.push(n.clone());
            } else {
                report.missed.push((i, Reason::InvalidStroke));
            }
        }
        if let Some(drummer) = &self.drummer {
            let written: Vec<_> = notes
                .iter()
                .map(|n| {
                    let at = n.at.to_f64() * 16.0;
                    let step = at.round() as i64;
                    Stroke {
                        step,
                        late: ((at - step as f64) * 8.0).round() as i64,
                        piece: n.v.drum,
                        loud: f64::from(n.v.vel.get()),
                    }
                })
                .collect();
            let performance = drummer.perform(&written, Clock::straight(plan.bpm.get()));
            let mut played = Vec::new();
            for hit in performance.played {
                let Some(n) = hit.from.and_then(|i| notes.get(i)) else {
                    return refuse("unattributed drummer stroke");
                };
                let mut n = n.clone();
                // Realise sticking and dynamic limits on the written grid:
                // an onset is a promise, not a suggestion to humanise.
                n.v.vel = Vel::new(hit.loud)?;
                played.push(n);
            }
            for d in performance.dropped {
                let Some(&i) = source.get(d.index) else {
                    return refuse("unknown dropped stroke");
                };
                report.missed.push((
                    i,
                    match d.why {
                        Why::Fast => Reason::Fast,
                        Why::Crowded => Reason::Crowded,
                        Why::Reach => Reason::Reach,
                    },
                ));
            }
            played.sort_by_key(|n| n.at);
            notes = played;
        }
        let Out::Strip(strip) = out else {
            return refuse("kit needs group strips");
        };
        let group = || GroupStrip {
            track: strip.track,
            rides: strip.rides.clone(),
        };
        let mut groups = KitStrips {
            kick: group(),
            snare: group(),
            hands: group(),
            hats: group(),
            toms: group(),
            cymbals: group(),
        };
        let mut echo = Curve::new();
        for s in &plan.sections {
            if s.throw() {
                let at = s.span.from();
                if at > Q::sixteenths(1) {
                    echo.to(at.minus(Q::ratio::<1, 1024>())?, -60.0)?;
                }
                echo.to(at, 0.0)?;
                echo.to(at.plus(Q::sixteenths(4))?, 0.0)?;
                echo.to(
                    at.plus(Q::sixteenths(4))?.plus(Q::ratio::<1, 2048>())?,
                    -60.0,
                )?;
            }
        }
        if !echo.points().is_empty() {
            groups.snare.rides.push((synth::fx::desk::Bus::Echo, echo));
        }
        Ok((
            Part::Kit(Box::new(Kit {
                preset: self.preset,
                notes,
                groups,
            })),
            report,
        ))
    }
}

#[test]
fn a_filter_ride_stays_inside_each_players_sound() -> Result<(), Refused> {
    use super::{
        BarChord, PlannedSection, RoleMask, Scale,
        genre::{BASSES, Sound},
    };
    use crate::pattern::{
        score::{Bpm, Strip},
        time::Span,
    };
    let plan = Plan::new(
        Bpm::whole(140)?,
        0,
        Scale::Major,
        Q::BAR,
        vec![PlannedSection {
            name: "drop",
            role: SectionRole::Hard,
            span: Span::new(Q::ZERO, Q::BAR)?,
            energy: 1.,
            active: RoleMask::ALL,
        }],
        vec![BarChord::default()],
        vec![],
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
        let (Part::Wobble(w), _) = player.perform(
            &Line::Notes(Role::Bass, vec![]),
            &plan,
            Out::Strip(ride.clone()),
        )?
        else {
            panic!()
        };
        let Out::Strip(s) = w.out else { panic!() };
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
    let (Part::Pads(p), _) =
        pad.perform(&Line::Notes(Role::Pad, vec![]), &plan, Out::Strip(ride))?
    else {
        panic!()
    };
    let Out::Strip(s) = p.out else { panic!() };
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
