//! The hook as a take: the lead's first four bars of the first drop
//! played once to tape, then cut and stabbed at the head of every drop
//! like the breaks, recast at each return, the lead resting under it.

use super::take::SLICES;
use crate::pattern::form::Placed;
use crate::pattern::lane::punch;
use crate::pattern::line::Line;
use crate::pattern::score::{Cuts, Edit, Fit, Mark, Out, Part, Play, Role, Take, Tape};
use crate::pattern::time::{Q, Refused, Span};
use crate::pattern::tower::tape::TAPE_CHAIN;
use crate::pattern::tower::{Arrangement, ListedPlayer, Player};
use synth::instruments::Kind;
use synth::instruments::node::{self, band};

const BARS: i64 = 4;

/// The lead's first bars of the first drop, from zero.
fn phrase(arr: &Arrangement, from: Q) -> Result<Option<Line>, Refused> {
    let Some(lead) = arr.tracks.iter().find(|t| t.role == Kind::Lead) else {
        return Ok(None);
    };
    let Line::Notes(_, voices) = &lead.music else {
        return Ok(None);
    };
    let to = from.plus(Q::bars(BARS))?;
    let mut out = Vec::new();
    for v in voices {
        let mut mine = Vec::new();
        for n in v.iter().filter(|n| n.at >= from && n.at < to) {
            let len = n.len.min(to.minus(n.at)?);
            mine.push(Placed {
                at: n.at.minus(from)?,
                len,
                v: n.v,
            });
        }
        out.push(mine);
    }
    let any = out.iter().any(|v| !v.is_empty());
    Ok(any.then_some(Line::Notes(Kind::Lead, out)))
}

/// One bar of a return: the hook's bar `b`, turned by a beat on each
/// later return, stabbed only where it struck, its last beat stuttered.
fn cut(at: Q, b: i64, nth: usize, onsets: &[bool]) -> Cuts {
    let turn = (nth * 4) % SLICES;
    let ground: Vec<usize> = (0..SLICES)
        .map(|i| (b as usize) * SLICES + (i + turn) % SLICES)
        .collect();
    let mut plays = Vec::new();
    for (step, slice) in ground.iter().enumerate().take(12) {
        if !onsets.get(*slice).copied().unwrap_or(false) && nth > 0 {
            plays.push(Play {
                step: step as u32,
                steps: 1,
                edits: vec![Edit::Rest],
            });
        }
    }
    if b == BARS - 1 {
        plays.push(Play {
            step: 12,
            steps: 4,
            edits: vec![Edit::Strike {
                n: 4,
                ratio: Some(0.85),
                fall: 0.0,
            }],
        });
    }
    Cuts {
        at,
        step: Q::sixteenths(1),
        ground,
        plays,
    }
}

/// Record the hook and cut it at the head of every drop; the lead rests
/// where the hook plays. None when there is no lead in the first drop.
pub fn hook(arr: &mut Arrangement) -> Result<Option<Part>, Refused> {
    let plan = arr.plan.clone();
    let drops: Vec<Span> = plan
        .sections
        .iter()
        .filter(|s| s.role == Role::Hard)
        .map(|s| s.span)
        .collect();
    let Some(first) = drops.first() else {
        return Ok(None);
    };
    let Some(line) = phrase(arr, first.from())? else {
        return Ok(None);
    };
    let player = ListedPlayer {
        name: "hook",
        role: Kind::Lead,
        recipe: node::Band::new(band::SQUARE_LEAD),
        pitch: Some(node::Band::PITCH),
    };
    let out = Out::Strip(crate::pattern::score::Strip::plain(
        synth::fx::desk::Track {
            level: -6.0,
            ..synth::fx::desk::Track::PLAIN
        },
    ));
    let (Part::Voiced { voice, .. }, _) = player.perform(&line, &plan, out.clone())? else {
        return Ok(None);
    };
    let mut onsets = vec![false; SLICES * BARS as usize];
    let mut marks = Vec::new();
    if let Line::Notes(_, voices) = &line {
        for n in voices.iter().flatten() {
            marks.push((n.at, Mark::Tone));
            let i = (n.at.to_f64() * SLICES as f64).floor() as usize;
            if let Some(o) = onsets.get_mut(i) {
                *o = true;
            }
        }
    }
    marks.sort_by_key(|m| m.0);
    let mut phrases = Vec::new();
    for (nth, d) in drops.iter().enumerate() {
        let end = d.to().min(d.from().plus(Q::bars(BARS))?);
        let span = Span::new(d.from(), end)?;
        for b in 0..BARS {
            let at = d.from().plus(Q::bars(b))?;
            if at < end {
                phrases.push(cut(at, b, nth, &onsets));
            }
        }
        for t in arr.tracks.iter_mut().filter(|t| t.role == Kind::Lead) {
            if let Line::Notes(_, voices) = &mut t.music {
                for v in voices.iter_mut() {
                    punch(v, span, false)?;
                }
            }
        }
    }
    let take = Take {
        bpm: plan.bpm,
        players: vec![voice],
        chain: TAPE_CHAIN,
        length: Q::bars(BARS),
        tail: Q::BAR,
        marks,
    };
    let tape = Tape {
        take,
        grid: Q::sixteenths(1),
        phrases,
        fit: Fit::Record,
        inside: true,
    };
    Ok(Some(Part::Tape {
        tape: Box::new(tape),
        out,
    }))
}
