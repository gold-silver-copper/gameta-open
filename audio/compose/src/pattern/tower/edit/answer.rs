//! The band's answer to the editor, before anyone plays: one genre-blind
//! pass over the arrangement's lines from the cues alone. A move that
//! stops or clears the tape shuts every pitched line through it, the bass
//! struck again where the tape comes back, and a kick lands there; a
//! barrage is kicks doubling under it; a hard roll gets a kick on its
//! last stroke. No player knows.

use crate::pattern::form::Placed;
use crate::pattern::lane::{Cue, Gesture, punch};
use crate::pattern::line::Line;
use crate::pattern::score::{Struck, Vel};
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::{Arrangement, Track};
use synth::instruments::node::Drum;

fn kick(at: Q, vel: f64) -> Result<Placed<Struck>, Refused> {
    Ok(Placed {
        at,
        len: Q::sixteenths(1),
        v: Struck {
            drum: Drum::Kick,
            vel: Vel::new(vel)?,
            tune: 0.0,
            roll: None,
        },
    })
}

/// The kicks answering one cue.
fn kicks(c: &Cue, end: Q, out: &mut Vec<Placed<Struck>>) -> Result<(), Refused> {
    let to = c.span.to();
    if c.what.clears() && to < end {
        out.push(kick(to, 1.0)?);
    }
    if c.what == Gesture::Barrage {
        // eighths, then sixteenths: the kick doubling into the return
        let len = c.span.len()?;
        let half = c.span.from().plus(len.over(Q::bars(2))?)?;
        let mut at = c.span.from();
        while at < to {
            out.push(kick(at, 0.9)?);
            at = at.plus(Q::sixteenths(if at < half { 2 } else { 1 }))?;
        }
    }
    if matches!(c.what, Gesture::Roll { .. }) && to < end {
        out.push(kick(to, 0.95)?);
    }
    Ok(())
}

/// Change the arrangement's lines to answer `cues`; returns the answering
/// kick as a track of its own (none when nothing asks for one).
pub fn answer(arr: &mut Arrangement, cues: &[Cue]) -> Result<Option<Track>, Refused> {
    let mut hits = Vec::new();
    for c in cues {
        kicks(c, arr.plan.end, &mut hits)?;
    }
    for t in &mut arr.tracks {
        if let Line::Notes(_, voices) = &mut t.music {
            for c in cues.iter().filter(|c| c.what.clears()) {
                for v in voices.iter_mut() {
                    punch(v, c.span, true)?;
                }
            }
        }
    }
    hits.sort_by_key(|h| h.at);
    hits.dedup_by_key(|h| h.at);
    Ok((!hits.is_empty()).then(|| Track::new("answer kick", Line::Drums(hits))))
}
