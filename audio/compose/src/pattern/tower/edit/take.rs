//! Takes: the arrangement's drop groove played by drummers with bodies,
//! one after another onto one reel, cut where they were struck.

use super::EditSpec;
use crate::pattern::body::{Clock, Drummer, Stroke};
use crate::pattern::form::Placed;
use crate::pattern::line::Line;
use crate::pattern::score::{Mark, Role, Sounding, Struck, Take, Voiced};
use crate::pattern::time::{Q, Refused, refuse};
use crate::pattern::tower::Plan;
use crate::pattern::tower::tape::mark_of;
use synth::instruments::node::{Kit, Stroke as Hit};

/// Sixteenths a take-bar is cut into.
pub const SLICES: usize = 16;

/// The reel and where on it each take's struck slices are.
pub struct Reel {
    pub take: Take,
    pub bars: i64,
    pub takes: usize,
    /// For each take, the slices a kick or a snare starts.
    pub struck: Vec<Vec<(usize, Mark)>>,
    /// Whether a kick or a snare was struck on each slice of the reel.
    pub onsets: Vec<bool>,
}

impl Reel {
    /// The slice `i` of bar `bar` of take `take`.
    pub fn slice(&self, take: usize, bar: i64, i: usize) -> usize {
        let bar = usize::try_from(bar.rem_euclid(self.bars)).unwrap_or(0);
        (take * usize::try_from(self.bars).unwrap_or(1) + bar) * SLICES + i
    }
}

/// The written groove of the `nth` hard section (round again when there
/// are fewer), `bars` long, from zero: each drop its own break.
fn groove(kit: &Line, plan: &Plan, nth: usize, bars: i64) -> Result<Vec<Placed<Struck>>, Refused> {
    let Line::Drums(strokes) = kit else {
        return refuse("takes need drums");
    };
    let drops: Vec<_> = plan
        .sections
        .iter()
        .filter(|s| s.role == Role::Hard)
        .collect();
    let Some(drop) = drops.get(nth % drops.len().max(1)) else {
        return refuse("no hard section to record");
    };
    let from = drop.span.from();
    let to = from.plus(Q::bars(bars))?;
    let mut out = Vec::new();
    for s in strokes.iter().filter(|s| s.at >= from && s.at < to) {
        out.push(Placed {
            at: s.at.minus(from)?,
            len: s.len,
            v: s.v.clone(),
        });
    }
    Ok(out)
}

/// One drummer's take of `written`, placed `offset` bars into the reel.
fn played(
    written: &[Placed<Struck>],
    drummer: &Drummer,
    bpm: f64,
    offset: Q,
    swing: i64,
) -> Result<Vec<Placed<Struck>>, Refused> {
    let strokes: Vec<Stroke> = written
        .iter()
        .map(|n| Stroke {
            step: (n.at.to_f64() * 16.0).round() as i64,
            piece: n.v.drum,
            loud: f64::from(n.v.vel.get()),
            late: 0,
        })
        .collect();
    let mut out = Vec::new();
    for hit in drummer.perform(&strokes, Clock::straight(bpm)).played {
        let Some(n) = hit.from.and_then(|i| written.get(i)) else {
            continue;
        };
        // a slice is read from its grid line on: a stroke ahead of it would
        // lose its head, so the body is late or on time, never early
        // the off sixteenths `swing` eighths of a sixteenth late
        let odd = (n.at.to_f64() * 16.0).round() as i64 % 2 == 1;
        let late = (hit.parts(8) + if odd { swing } else { 0 }).clamp(0, 4);
        let at =
            n.at.plus(Q::sixteenths(late).over(Q::bars(8))?)?
                .max(Q::ZERO);
        let mut v = n.v.clone();
        v.vel = crate::pattern::score::Vel::new(hit.loud.clamp(0.0, 1.0))?;
        out.push(Placed {
            at: offset.plus(at)?,
            len: n.len,
            v,
        });
    }
    out.sort_by_key(|n| n.at);
    Ok(out)
}

/// Record `spec.takes` takes of the drop groove onto one reel.
/// Each take is another drop's groove, another drummer and another kit,
/// four bars long, one after another on the reel.
pub fn record(kit: &Line, plan: &Plan, spec: &EditSpec, seed: u64) -> Result<Reel, Refused> {
    let bars = 4;
    let takes = usize::from(spec.takes.clamp(1, 3));
    let mut players: Vec<Box<dyn crate::pattern::score::Voice>> = Vec::new();
    let mut marks = Vec::new();
    let mut struck = Vec::new();
    for k in 0..takes {
        let written = groove(kit, plan, k, bars)?;
        let mut notes = Vec::new();
        let key = seed::from_text("take").wrapping_add(k as u64);
        let drummer = Drummer::new(seed::mix(seed, key));
        let offset = Q::bars(bars * k as i64);
        let swing = seed::Rng::stream(seed, seed::from_text("swing"), k as u64).below(4) as i64;
        let take = played(&written, &drummer, plan.bpm.get(), offset, swing)?;
        let mut mine = Vec::new();
        for n in &take {
            let mark = mark_of(n.v.drum);
            marks.push((n.at, mark));
            let step = (n.at.minus(offset)?.to_f64() * 16.0).floor() as usize;
            let per = SLICES * bars as usize;
            if matches!(mark, Mark::Kick | Mark::Snare) && step < per {
                mine.push((k * per + step, mark));
            }
            notes.push(Placed {
                at: n.at,
                len: n.len,
                v: Sounding {
                    hit: Hit {
                        drum: n.v.drum,
                        tune: n.v.tune,
                        roll: n.v.roll.unwrap_or(0.0),
                    },
                    vel: n.v.vel,
                    glide: None,
                },
            });
        }
        mine.dedup_by_key(|x| x.0);
        struck.push(mine);
        let kit = spec.kits.get(k).copied().unwrap_or(spec.kit);
        players.push(Box::new(Voiced {
            recipe: Kit::new(kit),
            notes,
            pitch: None,
            levels: Vec::new(),
        }));
    }
    let mut onsets = vec![false; SLICES * usize::try_from(bars).unwrap_or(1) * takes];
    for (at, _) in marks
        .iter()
        .filter(|m| matches!(m.1, Mark::Kick | Mark::Snare))
    {
        let i = (at.to_f64() * SLICES as f64).floor() as usize;
        if let Some(o) = onsets.get_mut(i) {
            *o = true;
        }
    }
    let take = Take {
        bpm: plan.bpm,
        players,
        chain: spec.chain,
        length: Q::bars(bars * takes as i64),
        tail: Q::BAR,
        marks,
    };
    Ok(Reel {
        take,
        onsets,
        bars,
        takes,
        struck,
    })
}
