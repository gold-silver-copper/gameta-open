//! Whole-part players. Only the player knows how its instrument speaks.
use super::{Plan, Player, Reason, Report, Seating};
use crate::body::{Clock, Drummer, Stroke, Why};
use crate::form::{Line as Curve, Placed};
use crate::line::{Intent, Line, Note};
use crate::score::{
    Fretted, GroupStrip, Growled, Guitars, Kit, KitStrips, Mouth, Out, Pads, Part, Pitch, Sounding,
    Swelled, Vel, Voiced, Wobble,
};
use crate::time::{Q, Refused, refuse};
use instruments::Kind as Role;
use instruments::node::{self, KitPreset, Listed};
use song::{Kind, Port, Semitones};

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
        for (n, ask) in play(&self.guitar, music, true, false, &mut report)? {
            let touch = if ask.short {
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
    fn perform(&self, music: &Line, _: &Plan, out: Out) -> Result<(Part, Report), Refused> {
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
        // Look ahead to the next attack. Nearer answers speak faster;
        // a short attack gets a closed vowel, accents more drive. A long
        // sustain changes colour at the next section even without a strike.
        for (i, (n, ask)) in hits.iter().enumerate() {
            let until = hits.get(i + 1).map_or(plan.end, |x| x.0.at);
            let gap = until.minus(n.at)?;
            let dense = gap <= Q::ratio::<1, 4>();
            let duration = n.len.min(gap);
            for s in plan
                .sections
                .iter()
                .filter(|s| s.span.to() > n.at && s.span.from() < until)
            {
                let at = n.at.max(s.span.from());
                let heat = s.energy;
                let cycles = if dense || ask.accent { 2 } else { 1 };
                let period = duration.min(Q::ratio::<1, 2>()).over(Q::bars(cycles))?;
                periods.push((at, period));
                let open = if ask.short { 0.35 } else { 1.0 };
                depth.to(at, open * (0.28 + 0.72 * heat))?;
                fold.to(at, 0.24 * heat + if ask.accent { 0.08 } else { 0.0 })?;
                throat.to(at, 0.35 * heat + if dense { -0.12 } else { 0.06 })?;
                drive.to(at, 5.0 * heat + if ask.accent { 2.0 } else { 0.0 })?;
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
