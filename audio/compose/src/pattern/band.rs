//! Give each part to the player in its chair. The chart, arrangement,
//! routing and part order belong to the song.
use crate::pattern::line::Line;
use crate::pattern::score::{Desk, Out, Part, Score, Strip};
use crate::pattern::time::{Q, Refused, refuse};
use crate::pattern::tower::{Arrangement, Plan, Track};
use synth::instruments::Kind as Role;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Compass,
    NoHit,
    NoSeat,
}

/// Indices refer to source notes in voice-major order (or strokes in
/// written order).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub given: usize,
    /// The octaves each source voice was moved, where somebody took it.
    pub voices: Vec<Option<i32>>,
    pub missed: Vec<(usize, Reason)>,
}

impl Report {
    // A seat reports indices local to its own lines. Translate once here,
    // including where a high voice was taken before the bass.
    fn absorb(&mut self, local: Report, base: usize, played: &Part) -> Result<(), Refused> {
        let sounded = match played {
            Part::Guitars(g) => g.notes.len(),
            Part::Wobble(w) => w.notes.len(),
            Part::Pads(p) => p.notes.len(),
            Part::Voiced { voice, .. } => voice.placed().len(),
            Part::Tape { tape, .. } => tape.take.players.iter().map(|v| v.placed().len()).sum(),
        };
        let (given, missed) = (local.given, local.missed.len());
        if sounded + missed != given {
            return refuse(format!("{sounded} played and {missed} missed of {given}"));
        }
        let missed = local.missed.into_iter().map(|(i, why)| (base + i, why));
        self.missed.extend(missed);
        Ok(())
    }
}

/// A player sees every note it will play before committing to any hit.
/// Report indices are local to `music`, in voice-major order. One entry
/// in `voices` per pitched voice is its single octave decision.
pub trait Player: Send + Sync {
    fn name(&self) -> &'static str;
    fn role(&self) -> Role;
    fn polyphony(&self) -> Option<usize>;
    /// The lowest and the highest note it plays, where it plays notes.
    fn compass(&self) -> Option<(f32, f32)> {
        None
    }
    /// The colour chair can contain both pitched parts and noise sweeps.
    fn accepts(&self, music: &Line) -> bool {
        !matches!(music, Line::Sweeps(_))
    }
    fn perform(&self, music: &Line, plan: &Plan, out: Out) -> Result<(Part, Report), Refused>;
}

struct Seat {
    player: Box<dyn Player>,
    strip: Strip,
}

pub struct Band {
    desk: Desk,
    seats: Vec<Seat>,
}

type Parts = Vec<(&'static str, Part)>;

impl Band {
    pub fn new(desk: Desk) -> Self {
        Self {
            desk,
            seats: Vec::new(),
        }
    }

    /// Declare seats in preference order. Spill seat names must be unique
    /// within the score: each is given its own strip and naming scope.
    pub fn seat(mut self, player: impl Player + 'static, strip: Strip) -> Self {
        self.seats.push(Seat {
            player: Box::new(player),
            strip,
        });
        self
    }

    /// The lowest and the highest whole note of who sits in this chair.
    pub fn compass(&self, role: Role) -> Option<(f32, f32)> {
        let seat = self.seats.iter().find(|s| s.player.role() == role)?;
        let (lo, hi) = seat.player.compass()?;
        Some((lo.ceil(), hi.floor()))
    }

    /// Perform a new arrangement with this band's own desk and routing.
    pub fn perform(&self, arr: &Arrangement) -> Result<(Score, Vec<Report>), Refused> {
        let mut score = Score::new(arr.plan.chart(self.desk.clone()));
        let mut reports = Vec::new();
        for t in &arr.tracks {
            let (parts, report) = self.assign(t, &arr.plan)?;
            for (name, part) in parts {
                score.push(name, part)?;
            }
            reports.push(report);
        }
        Ok((score, reports))
    }

    fn assign(&self, t: &Track, plan: &Plan) -> Result<(Parts, Report), Refused> {
        let role = t.music.role();
        let mut report = Report {
            given: t.music.count(),
            ..Report::default()
        };
        let mut parts = Vec::new();
        let mut seats =
            (self.seats.iter()).filter(|s| s.player.role() == role && s.player.accepts(&t.music));
        let out = |s: &Seat| Out::Strip(s.strip.clone());
        if let Line::Notes(_, voices) = &t.music {
            let mut ends = vec![0];
            let mut total = 0;
            for voice in voices {
                let mut until = Q::ZERO;
                for n in voice {
                    if n.at < until
                        || n.len <= Q::ZERO
                        || n.at >= plan.end
                        || !n.v.pitch.is_finite()
                    {
                        return refuse(format!("{}: invalid monophonic note {n:?}", t.name));
                    }
                    until = n.at.plus(n.len)?;
                }
                total += voice.len();
                ends.push(total);
            }
            report.voices.resize(voices.len(), None);
            // Take contiguous ranks; a player receives low-to-high voices
            // even when its chair takes from the top of the pile.
            let high = matches!(role, Role::Lead | Role::Colour);
            let mut ranks = 0..voices.len();
            for seat in seats {
                if ranks.is_empty() && !parts.is_empty() {
                    break;
                }
                let n = seat
                    .player
                    .polyphony()
                    .unwrap_or(ranks.len())
                    .min(ranks.len());
                let range = if high {
                    ranks.end -= n;
                    ranks.end..ranks.end + n
                } else {
                    ranks.start += n;
                    ranks.start - n..ranks.start
                };
                let Some(chunk) = voices.get(range.clone()) else {
                    return refuse("seat past voice count");
                };
                let music = Line::Notes(role, chunk.to_vec());
                let name = if parts.is_empty() {
                    t.name
                } else {
                    seat.player.name()
                };
                let (part, local) = seat.player.perform(&music, plan, out(seat))?;
                if local.voices.len() != n {
                    return refuse(format!(
                        "{} did not account for {n} voices",
                        seat.player.name()
                    ));
                }
                for (rank, octaves) in range.clone().zip(&local.voices) {
                    if let Some(v) = report.voices.get_mut(rank) {
                        *v = *octaves;
                    }
                }
                let base = ends
                    .get(range.start)
                    .copied()
                    .ok_or_else(|| Refused("missing voice offset".into()))?;
                report.absorb(local, base, &part)?;
                parts.push((name, part));
            }
            for rank in ranks {
                if let (Some(&a), Some(&b)) = (ends.get(rank), ends.get(rank + 1)) {
                    report.missed.extend((a..b).map(|i| (i, Reason::NoSeat)));
                }
            }
        } else if let Some(seat) = seats.next() {
            let (part, local) = seat.player.perform(&t.music, plan, out(seat))?;
            report.absorb(local, 0, &part)?;
            parts.push((t.name, part));
        } else {
            report
                .missed
                .extend((0..report.given).map(|i| (i, Reason::NoSeat)));
        }
        Ok((parts, report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::form::Placed;
    use crate::pattern::line::{Intent, Note};
    use crate::pattern::score::{Bpm, Role as SectionRole, Section, Vel};
    use crate::pattern::time::Span;
    use crate::pattern::tower::{ListedPlayer, PadPlayer, plain_desk};
    use synth::fx::desk::Track as Channel;
    use synth::instruments::node;

    /// Voices of a note a bar, each given its pitches.
    fn pair(voices: [[f32; 2]; 2]) -> Arrangement {
        let span = Span::new(Q::ZERO, Q::bars(2)).unwrap();
        let section = Section {
            name: "hard",
            role: SectionRole::Hard,
            span,
            energy: 0.8,
        };
        let note = |(bar, pitch)| Placed {
            at: Q::bars(bar),
            len: Q::BAR,
            v: Note {
                pitch,
                vel: Vel::pct::<75>(),
                intent: Intent::default(),
            },
        };
        let voices = voices.map(|v| (0..).zip(v).map(note).collect::<Vec<_>>());
        Arrangement {
            plan: Plan::new(Bpm::whole(120).unwrap(), 0, Q::bars(2), vec![section]).unwrap(),
            tracks: vec![Track {
                name: "pair",
                music: Line::Notes(Role::Pad, voices.to_vec()),
            }],
        }
    }

    fn plain() -> Strip {
        Strip::plain(Channel::PLAIN)
    }

    #[test]
    fn a_seat_moves_voices_in_opposite_octaves_but_never_splits_one() {
        let arr = pair([[12.0, 24.0], [115.0, 103.0]]);
        let all = |n: usize| (0..n).map(|i| (i, Reason::NoSeat)).collect::<Vec<_>>();
        let empty = Band::new(plain_desk());
        let (score, reports) = empty.perform(&arr).unwrap();
        assert!(score.parts().is_empty());
        assert_eq!((reports[0].given, &reports[0].missed), (4, &all(4)));
        let keys = ListedPlayer {
            name: "keys",
            role: Role::Pad,
            recipe: node::Grand::new(),
            pitch: None,
        };
        let (score, reports) = empty.seat(keys, plain()).perform(&arr).unwrap();
        assert_eq!(reports[0].voices, [Some(1), Some(-1)]);
        assert!(reports[0].missed.is_empty());
        let Part::Voiced { voice, .. } = &score.parts()[0].1 else {
            panic!("keys")
        };
        assert_eq!(voice.placed().len(), 4);
    }

    #[test]
    fn a_full_seat_spills_whole_voices_before_refusing_any() {
        let arr = pair([[36.0, 38.0], [55.0, 57.0]]);
        let one = ListedPlayer {
            name: "one",
            role: Role::Pad,
            recipe: node::Wobble::new(node::wobble::GROWL),
            pitch: Some(node::Wobble::PITCH),
        };
        let band = Band::new(plain_desk()).seat(one, plain());
        let missed = band.perform(&arr).unwrap().1.remove(0).missed;
        assert_eq!(missed, [(2, Reason::NoSeat), (3, Reason::NoSeat)]);
        let upper = PadPlayer {
            name: "upper",
            role: Role::Pad,
            setting: node::pad::DARK.pad,
        };
        let (score, reports) = band.seat(upper, plain()).perform(&arr).unwrap();
        assert!(reports[0].missed.is_empty());
        let names: Vec<_> = score.parts().iter().map(|p| p.0).collect();
        assert_eq!(names, ["pair", "upper"]);
        crate::pattern::lower::lower(&score).unwrap();
    }
}
