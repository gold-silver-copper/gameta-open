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
    fn perform(&self, music: &Line, _: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let mut report = Report::new(self.name, self.role);
        let mut notes = Vec::new();
        // A rigged part has no hammer flag. Record that concession, and
        // keep the hand moving on connected strokes instead of restarting
        // every one with a heavy downstroke. Bends have their own curve.
        let mut follow = None;
        for (n, ask) in play(&self.guitar, music, true, false, &mut report)? {
            let mut vel = n.v.vel;
            let touch = if ask.short && matches!(self.role, Role::Bass | Role::Chords) {
                let up = follow == Some(n.at);
                follow = Some(n.at.plus(Q::sixteenths(1))?);
                if up {
                    vel = Vel::pct::<70>();
                    dsp::Touch::Up
                } else {
                    vel = Vel::pct::<97>();
                    dsp::Touch::Picked
                }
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
                    vel,
                    touch,
                    glide: n.v.glide,
                },
            });
        }
        Ok((
            Part::Guitars(Guitars {
                guitar: self.guitar,
                takes: self.takes,
                notes,
                out,
            }),
            report,
        ))
    }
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
    fn perform(&self, music: &Line, plan: &Plan, mut out: Out) -> Result<(Part, Report), Refused> {
        // Do not erase a writer's filter ride on a reassigned part. In
        // open space let the upper partials flower towards the hand-off.
        if self.role == Role::Pad
            && let Out::Strip(strip) = &mut out
            && strip.lowpass.is_empty()
        {
            for s in &plan.sections {
                let top = 1250.0 + 4800.0 * s.energy;
                let (from, to) = match s.role {
                    SectionRole::Open | SectionRole::Quiet | SectionRole::Lift => (620.0, top),
                    SectionRole::Close => (top, 530.0),
                    SectionRole::Hard => (0.6 * top, 0.45 * top),
                    SectionRole::Gap => (400.0, 400.0),
                };
                strip
                    .lowpass
                    .reach(s.span.from(), from, Q::ratio::<1, 2048>())?;
                strip.lowpass.to(s.span.to(), to)?;
            }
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

pub struct WobblePlayer {
    pub name: &'static str,
    pub role: Role,
    pub preset: node::WobblePreset,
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
    fn perform(&self, music: &Line, plan: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let mut report = Report::new(self.name, self.role);
        let hits = play(
            &node::Wobble::new(self.preset),
            music,
            true,
            true,
            &mut report,
        )?;
        let mut notes = Vec::new();
        let mut periods = Vec::new();
        let (mut depth, mut fold, mut throat, mut drive) =
            (Curve::new(), Curve::new(), Curve::new(), Curve::new());
        // The first attack owns the question. Replies tighten the pulse,
        // and the last bar trades triplets against straight sixteenths.
        let sections: Vec<_> = super::compose::occurrences(plan).collect();
        for (i, (n, ask)) in hits.iter().enumerate() {
            let until = hits.get(i + 1).map_or(plan.end, |x| x.0.at);
            let dense = until.minus(n.at)? <= Q::ratio::<1, 4>();
            let release = n.at.plus(n.len)?.min(until);
            for &(pass, s) in &sections {
                if s.span.to() <= n.at || s.span.from() >= release {
                    continue;
                }
                let mut at = n.at.max(s.span.from());
                // Also articulate long tones at bar lines, not only on
                // retrigger. Lift has an actual ramp even on a pedal tone.
                while at < release.min(s.span.to()) {
                    let local = at.minus(s.span.from())?;
                    let bar = local.floor();
                    let turn = bar % 4 == 3;
                    let answer = (bar / 4 + pass as i64) % 2 == 1;
                    let progress = (local.to_f64() / s.span.len()?.to_f64()) as f32;
                    let lift = s.role == SectionRole::Lift;
                    let heat = if lift {
                        s.energy * (0.38 + 0.62 * progress)
                    } else {
                        s.energy
                    };
                    let tight = turn || (s.role == SectionRole::Hard && pass > 0 && dense);
                    let rate = if lift {
                        if progress < 0.35 {
                            2
                        } else if progress < 0.6 {
                            4
                        } else if progress < 0.8 {
                            8
                        } else {
                            16
                        }
                    } else if tight {
                        if answer || ask.short { 16 } else { 12 }
                    } else if dense || ask.short {
                        8
                    } else if answer || ask.accent || n.len < Q::ratio::<1, 2>() {
                        4
                    } else {
                        2
                    };
                    periods.push((at, Q::BAR.over(Q::bars(rate))?));
                    let colour = if answer { 1.0 } else { -1.0 };
                    let bite = if ask.accent { 1.0 } else { 0.0 };
                    let open = if ask.short { 0.48 } else { 1.0 };
                    depth.to(at, open * (0.24 + 0.68 * heat + 0.08 * bite))?;
                    fold.to(at, 0.23 * heat + 0.07 * colour + 0.08 * bite)?;
                    throat.to(
                        at,
                        0.28 * heat - 0.16 * colour + if ask.joined { 0.08 } else { 0.0 },
                    )?;
                    drive.to(at, 5.0 * heat + 2.0 * bite + if tight { 1.25 } else { 0.0 })?;
                    at = s.span.from().plus(Q::bars(bar + 1))?;
                }
            }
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
        let mouth = (!periods.is_empty()).then_some(Mouth { periods, depth });
        Ok((
            Part::Wobble(Wobble {
                preset: self.preset,
                notes,
                mouth,
                fold,
                throat,
                drive,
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
        let groups = KitStrips {
            kick: group(),
            snare: group(),
            hands: group(),
            hats: group(),
            toms: group(),
            cymbals: group(),
        };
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
