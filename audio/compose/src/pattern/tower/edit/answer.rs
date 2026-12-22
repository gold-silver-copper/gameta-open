//! The band's answer to the editor, before anyone plays: one genre-blind
//! pass over the arrangement's lines from the cues alone. A move that
//! stops or clears the tape shuts every pitched line through it, the bass
//! struck again where the tape comes back, and a kick lands there; a
//! barrage is kicks doubling under it; a hard roll gets a kick on its
//! last stroke. No player knows.

use crate::pattern::form::Line as Ride;
use crate::pattern::form::Placed;
use crate::pattern::lane::{Cue, Gesture, punch};
use crate::pattern::line::{Intent, Line, Note};
use crate::pattern::score::{Desk, Glide, Role, Struck, Vel};
use crate::pattern::time::{Q, Refused, Span};
use crate::pattern::tower::{Arrangement, Plan, Track};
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

/// The kicks answering one cue; `back` says whether the tape sounds at a
/// time, so an answer never lands in a cut, a stop or a silent bar.
fn kicks(c: &Cue, back: &dyn Fn(Q) -> bool, out: &mut Vec<Placed<Struck>>) -> Result<(), Refused> {
    let to = c.span.to();
    if c.what.clears() && back(to) {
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
    if matches!(c.what, Gesture::Roll { .. }) && back(to) {
        out.push(kick(to, 0.95)?);
    }
    Ok(())
}

/// A held bass note falling an octave over a stop's span.
fn dive(n: Note, span: Span) -> Result<Placed<Note>, Refused> {
    let glide = Glide::new(0.0, -12.0, Q::ZERO, Q::BAR)?;
    Ok(Placed {
        at: span.from(),
        len: span.len()?,
        v: Note {
            intent: Intent {
                glide: Some(glide),
                ..n.intent
            },
            ..n
        },
    })
}

/// The line's value at `t`, held from its last point at or before it.
fn held(line: &Ride, t: Q) -> f32 {
    line.points()
        .iter()
        .rev()
        .find(|p| p.0 <= t)
        .or(line.points().first())
        .map_or(0.0, |p| p.1)
}

/// `line` pulled to `floor` through each span, and back after it.
fn shut(line: &Ride, spans: &[Span], floor: f32) -> Result<Ride, Refused> {
    let edge = Q::sixteenths(1).over(Q::bars(4))?;
    let mut points: Vec<(Q, f32)> = Vec::new();
    for p in line.points() {
        let inside = spans
            .iter()
            .any(|s| p.0 >= s.from() && p.0 <= s.to().plus(edge).unwrap_or(p.0));
        if !inside {
            points.push(*p);
        }
    }
    for s in spans {
        let back = s.to().plus(edge)?;
        points.push((s.from(), held(line, s.from())));
        points.push((s.from().plus(edge)?, floor));
        points.push((s.to(), floor));
        points.push((back, held(line, back)));
    }
    points.sort_by_key(|p| p.0);
    let mut out = Ride::new();
    for (t, v) in points {
        if out.points().last().is_none_or(|l| l.0 < t) {
            out.to(t, v)?;
        }
    }
    Ok(out)
}

/// The room and the echo shut through every move that stops the tape.
pub fn room(desk: &mut Desk, cues: &[Cue]) -> Result<(), Refused> {
    let spans: Vec<Span> = cues
        .iter()
        .filter(|c| c.what.stops())
        .map(|c| c.span)
        .collect();
    if spans.is_empty() {
        return Ok(());
    }
    desk.room_return = shut(&desk.room_return, &spans, -60.0)?;
    desk.echo_return = shut(&desk.echo_return, &spans, -60.0)?;
    Ok(())
}

/// The mix's level ridden so a section of no heat sits `under` dB below
/// the drops, and the drops climb from the first to the last.
pub fn arc(desk: &mut Desk, plan: &Plan, under: f32) -> Result<(), Refused> {
    let edge = Q::sixteenths(2);
    let drops = plan
        .sections
        .iter()
        .filter(|s| s.role == Role::Hard)
        .count();
    let mut nth = 0;
    let mut level = Ride::new();
    for s in &plan.sections {
        let db = match s.role {
            Role::Hard => {
                let k = nth as f32 / (drops.max(2) - 1) as f32;
                nth += 1;
                2.0 * k
            }
            Role::Lift => -0.6 * under,
            _ => -under,
        };
        match level.points().last().copied() {
            None => level.to(s.span.from(), db)?,
            Some((_, was)) if was.to_bits() == db.to_bits() => {}
            Some((_, was)) => {
                level.to(s.span.from(), was)?;
                level.to(s.span.from().plus(edge)?, db)?;
            }
        }
    }
    desk.level = level;
    Ok(())
}

/// Change the arrangement's lines to answer `cues`; returns the answering
/// kick as a track of its own (none when nothing asks for one).
pub fn answer(
    arr: &mut Arrangement,
    cues: &[Cue],
    rests: &[Span],
) -> Result<Option<Track>, Refused> {
    let end = arr.plan.end;
    let back = |t: Q| {
        t < end
            && !cues.iter().any(|c| c.what.clears() && c.span.holds(t))
            && !rests.iter().any(|r| r.holds(t))
    };
    let mut hits = Vec::new();
    for c in cues {
        kicks(c, &back, &mut hits)?;
    }
    for t in &mut arr.tracks {
        let bass = t.role == synth::instruments::Kind::Bass;
        if let Line::Sweeps(sweeps) = &mut t.music {
            for c in cues.iter().filter(|c| c.what.clears()) {
                punch(sweeps, c.span, false)?;
            }
        }
        if let Line::Notes(_, voices) = &mut t.music {
            // everything falls silent through a clearing move; the bass
            // alone through a retrigger, struck again after either
            let heard = |g: Gesture| g.clears() || (bass && g.retriggers());
            for c in cues.iter().filter(|c| heard(c.what)) {
                for v in voices.iter_mut() {
                    let held = v
                        .iter()
                        .find(|n| {
                            n.at <= c.span.from()
                                && n.at.plus(n.len).is_ok_and(|e| e > c.span.from())
                        })
                        .map(|n| n.v);
                    punch(v, c.span, true)?;
                    // the bass dives an octave with a tape stop
                    if let (true, Gesture::Stop, Some(n)) = (bass, c.what, held) {
                        v.push(dive(n, c.span)?);
                        v.sort_by_key(|n| n.at);
                    }
                }
            }
        }
    }
    hits.sort_by_key(|h| h.at);
    hits.dedup_by_key(|h| h.at);
    Ok((!hits.is_empty()).then(|| Track::new("answer kick", Line::Drums(hits))))
}
