//! The edit stage of the one writer: for a genre that edits its drums,
//! the arrangement's groove is recorded in takes, cut into chop sentences
//! and worked by an editor's moves; the moves are published as cues, the
//! band's lines answer them, and only then does the band play.
//!
//! ```text
//! plan -> arrange -> edit (takes, chops, moves, handovers) -> answer -> perform
//! ```

mod answer;
mod chop;
mod handover;
mod hook;
mod moves;
mod shapes;
mod take;
mod worlds;

pub use moves::Move;
pub use worlds::{WORLDS, World};

use super::compose::{arrange, plan};
use super::genre::GenreSpec;
use super::{Arrangement, Band, Plan, Track};
use crate::pattern::form::Placed;
use crate::pattern::lane::Cue;
use crate::pattern::line::Line;
use crate::pattern::line::{Intent, Note};
use crate::pattern::score::{Chain, Cuts, Edit, Fit, Out, Part, Play, Role, Score, Strip, Tape};
use crate::pattern::time::{Q, Refused, Span, refuse};
use chop::Clause;
use seed::Rng;
use synth::instruments::Kind;
use synth::instruments::node::KitPreset;
use take::{Reel, SLICES};

/// How a genre edits its drums: the reel, and how hard the editor works.
#[derive(Clone, Copy, Debug)]
pub struct EditSpec {
    pub kit: KitPreset,
    /// The kit of each take in turn.
    pub kits: [KitPreset; 3],
    /// The pitched kicks that answer the editor, one drawn a song (none:
    /// the kit's own kick answers).
    pub kicks: &'static [&'static synth::instruments::node::GabberPreset],
    pub chain: Chain,
    /// Takes recorded (1 to 3).
    pub takes: u8,
    /// Moves a bar at full heat.
    pub per_bar: f32,
    pub weights: &'static [(Move, f32)],
    /// How hard the tape plays in a quiet section (0 to 1).
    pub quiet: f32,
    /// How far (dB) the mix sits under the drops where nothing is hot.
    pub under: f32,
    /// How much of a hot bar's unstruck slices the chop silences.
    pub choke: f32,
}

/// What the edit stage hands on: the tape, and the moves it published.
pub struct Edited {
    pub tape: Tape,
    pub cues: Vec<Cue>,
    /// The bars the tape is silent through.
    pub rests: Vec<Span>,
    /// The handovers, where each begins.
    pub said: Vec<(Q, &'static str)>,
}

/// The bars (from zero) the written kit plays in.
fn sounding(kit: &Line, bars: usize) -> Vec<bool> {
    let mut on = vec![false; bars];
    if let Line::Drums(strokes) = kit {
        for s in strokes {
            if let Some(b) = usize::try_from(s.at.floor())
                .ok()
                .and_then(|b| on.get_mut(b))
            {
                *b = true;
            }
        }
    }
    on
}

/// Where a bar stands: its heat, its place in its section, its role, the
/// next section's role on its last bar, and which take leads it.
struct Here {
    heat: f32,
    nth: i64,
    role: Role,
    next: Option<Role>,
    lead: usize,
}

/// How hot bar `bar` of its section is, and where in its sentence it is.
/// The nth drop is led by the nth take.
fn heat(plan: &Plan, bar: i64, takes: usize) -> Here {
    let at = Q::bars(bar);
    let gap = Here {
        heat: 0.0,
        nth: 0,
        role: Role::Gap,
        next: None,
        lead: 0,
    };
    let Some(i) = plan.sections.iter().position(|s| s.span.holds(at)) else {
        return gap;
    };
    let Some(s) = plan.sections.get(i) else {
        return gap;
    };
    let drops = plan
        .sections
        .iter()
        .take(i)
        .filter(|s| s.role == Role::Hard)
        .count();
    let lead = if s.role == Role::Hard {
        drops % takes.max(1)
    } else {
        0
    };
    let from = s.span.from().floor();
    let bars = (s.span.to().floor() - from).max(1);
    let next = (bar + 1 == s.span.to().floor())
        .then(|| plan.sections.get(i + 1).map(|n| n.role))
        .flatten();
    let progress = (bar - from) as f32 / bars as f32;
    let h = match s.role {
        Role::Hard => s.energy * (0.7 + 0.5 * progress),
        Role::Lift => s.energy * progress * 0.6,
        _ => 0.0,
    };
    Here {
        heat: h,
        nth: bar - from,
        role: s.role,
        next,
        lead,
    }
}

/// The plays and gestures of one sounding bar.
fn bar_moves(
    spec: &EditSpec,
    (h, role, next): (f32, Role, Option<Role>),
    rng: &mut Rng,
    said: &mut Option<(u32, &'static str)>,
) -> Vec<moves::Placed> {
    let mut out = moves::bar(h, spec.per_bar, h * h * 0.5, spec.weights, rng);
    if let Some(next) = next {
        let (name, hand) = handover::moves(role, next);
        *said = hand.first().map(|x| (x.0, name));
        if let Some(first) = hand.first().map(|x| x.0) {
            out.retain(|m| m.play.step + m.play.steps <= first);
        }
        for &(step, m) in hand {
            let (steps, edits, what) = m.shape();
            out.push(moves::Placed {
                play: Play { step, steps, edits },
                what,
            });
        }
    }
    if role == Role::Quiet || role == Role::Open || role == Role::Close {
        quieten(&mut out, spec.quiet);
    }
    out
}

/// The steps of a hot bar no move holds whose slice no kick or snare
/// struck, cut to silence with chance `heat`: the chop speaks where it hit.
fn choke(plays: &mut Vec<Play>, ground: &[usize], reel: &Reel, heat: f32, rng: &mut Rng) {
    let mut free = [true; SLICES];
    for p in plays.iter() {
        for i in p.step..p.step + p.steps {
            if let Some(f) = free.get_mut(i as usize) {
                *f = false;
            }
        }
    }
    for (step, slice) in ground.iter().enumerate() {
        let empty = !reel.onsets.get(*slice).copied().unwrap_or(true);
        if free.get(step).copied().unwrap_or(false) && empty && rng.chance(heat) {
            plays.push(Play {
                step: step as u32,
                steps: 1,
                edits: vec![Edit::Rest],
            });
        }
    }
}

/// Every free pair of sixteenths of a quiet bar played softly.
fn quieten(out: &mut Vec<moves::Placed>, v: f32) {
    let mut free = [true; SLICES];
    for m in out.iter() {
        for i in m.play.step..m.play.step + m.play.steps {
            if let Some(f) = free.get_mut(i as usize) {
                *f = false;
            }
        }
    }
    for step in (0..SLICES as u32).step_by(2) {
        if free
            .get(step as usize..step as usize + 2)
            .is_some_and(|f| f.iter().all(|x| *x))
        {
            out.push(moves::Placed {
                play: Play {
                    step,
                    steps: 2,
                    edits: vec![Edit::Velocity(v)],
                },
                what: crate::pattern::lane::Gesture::Repitch { by: 0.0 },
            });
        }
    }
}

/// Record, chop and edit the kit line; publish every move as a cue.
pub fn edit(kit: &Line, plan: &Plan, spec: &EditSpec, seed: u64) -> Result<Edited, Refused> {
    let reel: Reel = take::record(kit, plan, spec, seed)?;
    let bars = usize::try_from(plan.end.floor()).unwrap_or(0);
    let on = sounding(kit, bars);
    let mut rng = Rng::stream(seed, seed::from_text("editor"), 0);
    let mut phrases = Vec::with_capacity(bars);
    let mut cues = Vec::new();
    let mut rests = Vec::new();
    let mut said = Vec::new();
    for (b, sounds) in on.iter().enumerate() {
        let bar = b as i64;
        let at = Q::bars(bar);
        let Here {
            heat: h,
            nth,
            role,
            next,
            lead,
        } = heat(plan, bar, reel.takes);
        let clause = if h > 0.0 {
            Clause::of(nth)
        } else if nth % 2 == 0 {
            Clause::Call
        } else {
            Clause::Borrowed
        };
        let ground = chop::sentence(&reel, (clause, nth, lead), h, &mut rng);
        let mut plays = Vec::new();
        if *sounds {
            let mut hand = None;
            let moves = bar_moves(spec, (h, role, next), &mut rng, &mut hand);
            if let Some((step, name)) = hand {
                said.push((at.plus(Q::sixteenths(i64::from(step)))?, name));
            }
            for m in moves {
                if !matches!(m.play.edits.as_slice(), [Edit::Velocity(_)]) {
                    let from = at.plus(Q::sixteenths(i64::from(m.play.step)))?;
                    let to = from.plus(Q::sixteenths(i64::from(m.play.steps)))?;
                    cues.push(Cue {
                        span: Span::new(from, to)?,
                        what: m.what,
                    });
                }
                plays.push(m.play);
            }
            if h > 0.0 {
                choke(&mut plays, &ground, &reel, spec.choke * h, &mut rng);
            }
        } else {
            rests.push(Span::new(at, Q::bars(bar + 1))?);
            plays.push(Play {
                step: 0,
                steps: SLICES as u32,
                edits: vec![Edit::Rest],
            });
        }
        plays.sort_by_key(|p| p.step);
        phrases.push(Cuts {
            at,
            step: Q::sixteenths(1),
            ground,
            plays,
        });
    }
    Ok(Edited {
        tape: Tape {
            take: reel.take,
            grid: Q::sixteenths(1),
            phrases,
            fit: Fit::Record,
            inside: true,
        },
        cues,
        rests,
        said,
    })
}

fn strip(level: f32) -> Strip {
    Strip::plain(synth::fx::desk::Track {
        level,
        ..synth::fx::desk::Track::LOW
    })
}

/// The one writer: plan, arrange, edit when the genre edits, answer, play.
pub fn write(spec: &GenreSpec, editing: Option<&EditSpec>, seed: u64) -> Result<Score, Refused> {
    let plan = plan(spec, seed, None)?;
    let mut arr = arrange(spec, &plan, seed)?;
    let mut band = spec.band.build_for(&plan, seed);
    let Some(e) = editing else {
        return Ok(band.perform(&arr)?.0);
    };
    let Some(i) = arr.tracks.iter().position(|t| t.role == Kind::Drums) else {
        return refuse("an edited genre needs drums");
    };
    let kit = arr.tracks.remove(i);
    let edited = edit(&kit.music, &plan, e, seed)?;
    let hooked = hook::hook(&mut arr)?;
    let kick = answer::answer(&mut arr, &edited.cues, &edited.rests)?;
    answer::room(&mut band.desk, &edited.cues)?;
    answer::arc(&mut band.desk, &plan, e.under)?;
    let (mut score, _) = band.perform(&arr)?;
    score.push::<Part>(
        "breaks",
        Part::Tape {
            tape: Box::new(edited.tape),
            out: Out::Strip(strip(-3.0)),
        },
    )?;
    if let Some(h) = hooked {
        score.push::<Part>("hook", h)?;
    }
    score.publish_moves(edited.cues);
    score.publish_said(edited.said);
    if let Some(k) = kick {
        for (name, part) in kicked(k, &plan, e, seed)?.parts() {
            score.push::<Part>(name, part.clone())?;
        }
    }
    Ok(score)
}

/// The answering kicks played: on a pitched kick tuned to the tonic when
/// the genre has them (never a semitone or a tritone from the key), else
/// on the kit.
fn kicked(k: Track, plan: &Plan, e: &EditSpec, seed: u64) -> Result<Score, Refused> {
    let mut rng = Rng::stream(seed, seed::from_text("kick"), 0);
    let (Some(preset), Line::Drums(hits)) = (rng.pick(e.kicks), &k.music) else {
        let kicks = Arrangement {
            plan: plan.clone(),
            tracks: vec![k],
        };
        return Ok(Band::new(e.kit).perform(&kicks)?.0);
    };
    let pitch = (36 + plan.key) as f32;
    let mut notes: Vec<Placed<Note>> = Vec::new();
    for (i, h) in hits.iter().enumerate() {
        let next = hits.get(i + 1).map_or(plan.end, |n| n.at);
        let len = next.minus(h.at)?.min(Q::sixteenths(4));
        if len > Q::ZERO {
            notes.push(Placed {
                at: h.at,
                len,
                v: Note {
                    pitch,
                    vel: h.v.vel,
                    intent: Intent::default(),
                },
            });
        }
    }
    let track = Track::new("answer kick", Line::Notes(Kind::Bass, vec![notes]));
    let band = Band::with_desk("kick", super::plain_desk()).seat(
        super::ListedPlayer {
            name: preset.name,
            role: Kind::Bass,
            recipe: synth::instruments::node::Gabber::new(**preset),
            pitch: Some(synth::instruments::node::Gabber::PITCH),
        },
        strip(-4.0),
    );
    let arr = Arrangement {
        plan: plan.clone(),
        tracks: vec![track],
    };
    Ok(band.perform(&arr)?.0)
}

/// A breakcore song of `seed`: its world drawn, then the one writer.
pub fn breakcore(seed: u64) -> Result<Score, Refused> {
    let mut rng = Rng::stream(seed, seed::from_text("world"), 0);
    let Some(world) = rng.pick(&WORLDS) else {
        return refuse("no worlds");
    };
    let (spec, e) = world.spec();
    let mut score = write(&spec, Some(&e), seed)?;
    score.drew("world", world.name.to_string());
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every move that clears the tape is answered: a kick where the tape
    /// comes back, and no pitched note starting inside it.
    #[test]
    fn clearing_moves_are_answered_by_kick_and_silence() {
        for seed in 1..4 {
            let (spec, e) = WORLDS[seed as usize].spec();
            let plan = plan(&spec, seed, None).unwrap();
            let mut arr = arrange(&spec, &plan, seed).unwrap();
            let i = arr
                .tracks
                .iter()
                .position(|t| t.role == Kind::Drums)
                .unwrap();
            let kit = arr.tracks.remove(i);
            let edited = edit(&kit.music, &plan, &e, seed).unwrap();
            let kick = answer::answer(&mut arr, &edited.cues, &edited.rests)
                .unwrap()
                .unwrap();
            let Line::Drums(kicks) = &kick.music else {
                panic!("kicks are drums")
            };
            let clears: Vec<_> = edited.cues.iter().filter(|c| c.what.clears()).collect();
            assert!(!clears.is_empty(), "seed {seed}: no clearing move");
            for c in &clears {
                let to = c.span.to();
                let back = to < plan.end
                    && !clears.iter().any(|d| d.span.holds(to))
                    && !edited.rests.iter().any(|r| r.holds(to));
                let barrage = c.what == crate::pattern::lane::Gesture::Barrage;
                let landed = kicks.iter().any(|k| c.span.holds(k.at));
                assert!(barrage || !landed, "a kick in {c:?}");
                assert!(
                    !back || kicks.iter().any(|k| k.at == to),
                    "{c:?} unanswered"
                );
                for t in &arr.tracks {
                    if let Line::Notes(_, voices) = &t.music {
                        let inside = voices
                            .iter()
                            .flatten()
                            .filter(|n| n.v.intent.glide.is_none() || n.at != c.span.from())
                            .any(|n| c.span.holds(n.at));
                        assert!(!inside, "{}: a note inside {c:?}", t.name);
                    }
                }
            }
        }
    }

    #[test]
    fn every_world_writes() {
        for w in &WORLDS {
            let (spec, e) = w.spec();
            for seed in 1..6 {
                let r = write(&spec, Some(&e), seed);
                assert!(r.is_ok(), "{} {seed}: {:?}", w.name, r.err());
            }
        }
    }

    #[test]
    fn same_seed_same_edit() {
        let (spec, e) = WORLDS[0].spec();
        let cut = || {
            let plan = plan(&spec, 7, None).unwrap();
            let arr = arrange(&spec, &plan, 7).unwrap();
            let kit = arr.tracks.iter().find(|t| t.role == Kind::Drums).unwrap();
            edit(&kit.music, &plan, &e, 7).unwrap()
        };
        let (a, b) = (cut(), cut());
        assert_eq!(a.cues, b.cues);
        assert_eq!(a.tape.phrases, b.tape.phrases);
        assert!(breakcore(7).is_ok());
    }
}
