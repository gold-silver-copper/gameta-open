//! Give each part to the player in its chair. The chart, arrangement,
//! routing and part order belong to the song.
use crate::pattern::line::Line;
use crate::pattern::score::{BusDecl, Desk, Out, Part, Score, Strip};
use crate::pattern::time::{Refused, refuse};
use crate::pattern::tower::genre::LowPair;
use crate::pattern::tower::{
    Arrangement, GuitarPlayer, KitPlayer, ListedPlayer, PadPlayer, Plan, Track,
};
use synth::instruments::Kind as Role;
use synth::instruments::node::{self, KitPreset, Listed};
use synth::song::{Port, Semitones};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Compass,
    NoHit,
    NoSeat,
    InvalidStroke,
    NoGlide,
    NoJoin,
    NoMute,
    NoAccent,
    Reach,
    Crowded,
    Fast,
}

/// One entry per source voice, in rank order. `part` locates the
/// result even where a chair spills onto a second strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seating {
    pub seat: &'static str,
    pub part: &'static str,
    pub octaves: i32,
}

/// Indices refer to source notes in voice-major order (or strokes in
/// written order). A lost gesture is not a lost note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub name: &'static str,
    pub role: Role,
    pub given: usize,
    pub voices: Vec<Option<Seating>>,
    pub missed: Vec<(usize, Reason)>,
    pub gestures: Vec<(usize, Reason)>,
}

impl Report {
    pub fn new(name: &'static str, role: Role) -> Self {
        Self {
            name,
            role,
            given: 0,
            voices: Vec::new(),
            missed: Vec::new(),
            gestures: Vec::new(),
        }
    }

    // A seat reports indices local to its own lines. Translate once here,
    // including where a high voice was taken before the bass.
    fn absorb(
        &mut self,
        local: Report,
        base: usize,
        count: usize,
        played: &Part,
    ) -> Result<(), Refused> {
        let sounded = match played {
            Part::Kit(k) => k.notes.len(),
            Part::Guitars(g) => g.notes.len(),
            Part::Wobble(w) => w.notes.len(),
            Part::Pads(p) => p.notes.len(),
            Part::Voiced { voice, .. } => voice.placed().len(),
            Part::Tape { tape, .. } => tape.take.players.iter().map(|v| v.placed().len()).sum(),
        };
        if sounded + local.missed.len() != count {
            return refuse(format!(
                "{}: {sounded} played and {} missed of {count}",
                local.name,
                local.missed.len()
            ));
        }
        if local.given != count {
            return refuse(format!(
                "{} counted {} of {count} events",
                local.name, local.given
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (i, reason) in local.missed {
            if i >= count || !seen.insert(i) {
                return refuse(format!("invalid missed index {i}"));
            }
            self.missed.push((base + i, reason));
        }
        for (i, reason) in local.gestures {
            if i >= count {
                return refuse(format!("invalid concession index {i}"));
            }
            self.gestures.push((base + i, reason));
        }
        Ok(())
    }
}

/// A player sees every note it will play before committing to any hit.
/// Report indices are local to `music`, in voice-major order. One entry
/// in `voices` per pitched voice records its single octave decision.
pub trait Player: Send + Sync {
    fn name(&self) -> &'static str;
    fn role(&self) -> Role;
    fn polyphony(&self) -> Option<usize>;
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
    pub name: &'static str,
    pub desk: Desk,
    seats: Vec<Seat>,
    pub(crate) low_pair: Option<LowPair>,
}

type Parts = Vec<(&'static str, Part)>;

impl Band {
    pub fn with_desk(name: &'static str, desk: Desk) -> Self {
        Self {
            name,
            desk,
            seats: Vec::new(),
            low_pair: None,
        }
    }

    pub(crate) fn low_mono(&mut self, hz: f32) {
        for seat in &mut self.seats {
            if seat.player.role() == Role::Bass {
                seat.strip.track.low_mono = true;
                seat.strip.track.crossover = hz;
            }
        }
    }

    pub(crate) fn feature_lead(&mut self) {
        for seat in &mut self.seats {
            if seat.player.role() == Role::Lead {
                seat.strip.track.level = -1.0;
            }
        }
    }

    pub(crate) fn lead_echo(&mut self, db: f32) {
        for s in &mut self.seats {
            if matches!(s.player.role(), Role::Lead | Role::Colour) {
                s.strip.track.echo = Some(db);
            }
        }
    }

    /// A band for reassigning existing performances. Its strokes already
    /// have a player's timing, so do not put a second drummer over them.
    pub fn new(kit: KitPreset) -> Self {
        Self::with_desk("as written", super::tower::plain_desk())
            .seat(KitPlayer::written(kit), plain())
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

    pub fn listed<K: Listed>(
        self,
        role: Role,
        name: &'static str,
        recipe: K,
        pitch: Option<Port<K, Semitones>>,
    ) -> Self {
        self.seat(
            ListedPlayer {
                role,
                name,
                recipe,
                pitch,
            },
            plain(),
        )
    }
    pub fn guitar(self, role: Role, name: &'static str, guitar: node::Guitar, takes: u8) -> Self {
        self.seat(
            GuitarPlayer {
                role,
                name,
                guitar,
                takes,
            },
            plain(),
        )
    }
    pub fn pad(self, role: Role, name: &'static str, setting: node::pad::Setting) -> Self {
        self.seat(
            PadPlayer {
                role,
                name,
                setting,
            },
            plain(),
        )
    }

    /// Perform a new arrangement with this band's own desk and routing.
    pub fn perform(&self, arr: &Arrangement) -> Result<(Score, Vec<Report>), Refused> {
        arr.plan.validate()?;
        let mut score = Score::new(arr.plan.chart(self.desk.clone()));
        let mut reports = Vec::new();
        let (mut bass, mut rhythm) = (None, None);
        for t in &arr.tracks {
            let (parts, report) = self.assign(t, &arr.plan, None)?;
            for (name, part) in parts {
                if matches!(part, Part::Guitars(_)) {
                    match t.role {
                        Role::Bass => bass = Some(score.parts().len()),
                        Role::Chords => rhythm = Some(score.parts().len()),
                        _ => {}
                    }
                }
                score.push::<Part>(name, part)?;
            }
            reports.push(report);
        }
        if let (Some(drive), Some(bass), Some(rhythm)) = (self.low_pair, bass, rhythm) {
            couple(&mut score, drive, bass, rhythm, &arr.plan)?;
        }
        Ok((score, reports))
    }

    fn assign(
        &self,
        t: &Track,
        plan: &Plan,
        source: Option<&Part>,
    ) -> Result<(Parts, Report), Refused> {
        if t.role != t.music.role() {
            return refuse(format!("{} has two roles", t.name));
        }
        let mut report = Report::new(t.name, t.role);
        report.given = t.music.count();
        let mut parts = Vec::new();
        let mut seats = self
            .seats
            .iter()
            .filter(|s| s.player.role() == t.role && s.player.accepts(&t.music));
        let out = |s: &Seat| {
            source.and_then(output).unwrap_or_else(|| {
                let mut strip = s.strip.clone();
                strip
                    .silent
                    .extend(plan.sections.iter().filter_map(|section| {
                        (section.role == crate::pattern::score::Role::Gap
                            && !section.active.contains(t.role))
                        .then_some(section.span)
                    }));
                Out::Strip(strip)
            })
        };
        if let Line::Notes(_, voices) = &t.music {
            let mut ends = vec![0];
            let mut total = 0;
            for voice in voices {
                let mut until = crate::pattern::time::Q::ZERO;
                for n in voice {
                    if n.at < until
                        || n.len <= crate::pattern::time::Q::ZERO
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
            let high = matches!(t.role, Role::Lead | Role::Colour);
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
                let music = Line::Notes(t.role, chunk.to_vec());
                let name = if parts.is_empty() {
                    t.name
                } else {
                    seat.player.name()
                };
                let (part, mut local) = seat.player.perform(&music, plan, out(seat))?;
                if local.voices.len() != n {
                    return refuse(format!(
                        "{} did not account for {n} voices",
                        seat.player.name()
                    ));
                }
                for (rank, assignment) in range.clone().zip(local.voices.drain(..)) {
                    if let Some(v) = report.voices.get_mut(rank) {
                        *v = assignment.map(|a| Seating { part: name, ..a });
                    }
                }
                let base = ends
                    .get(range.start)
                    .copied()
                    .ok_or_else(|| Refused("missing voice offset".into()))?;
                report.absorb(local, base, music.count(), &part)?;
                parts.push((name, part));
            }
            for rank in ranks {
                if let (Some(&a), Some(&b)) = (ends.get(rank), ends.get(rank + 1)) {
                    report.missed.extend((a..b).map(|i| (i, Reason::NoSeat)));
                }
            }
        } else if let Some(seat) = seats.next() {
            let (mut part, local) = seat.player.perform(&t.music, plan, out(seat))?;
            report.absorb(local, 0, t.music.count(), &part)?;
            if let (Some(Part::Kit(old)), Part::Kit(new)) = (source, &mut part) {
                new.groups = old.groups.clone();
            }
            parts.push((t.name, part));
        } else {
            report
                .missed
                .extend((0..report.given).map(|i| (i, Reason::NoSeat)));
        }
        Ok((parts, report))
    }
}

/// The rhythm player's hand shuts the whole low pair, amp tails and all.
/// In a full-energy breakdown the gate also bites on the last sixteenth
/// of every beat, with a shorter answer on alternate beats.
fn couple(
    score: &mut Score,
    pair: LowPair,
    bass: usize,
    rhythm: usize,
    plan: &Plan,
) -> Result<(), Refused> {
    use crate::pattern::time::{Q, Span};
    let Some((_, Part::Guitars(g))) = score.parts().get(rhythm) else {
        return refuse("missing rhythm guitar");
    };
    let mut strip = Strip::plain(pair.strip);
    let mut until = Q::ZERO;
    for n in &g.notes {
        if n.at > until {
            strip.silent.push(Span::new(until, n.at)?);
        }
        until = until.max(n.at.plus(n.len)?);
    }
    if until < plan.end {
        strip.silent.push(Span::new(until, plan.end)?);
    }
    let (open, shut) = pair.threshold_db;
    let mut gate = vec![(Q::ZERO, open)];
    for s in &plan.sections {
        if s.role != crate::pattern::score::Role::Hard || s.energy < pair.min_energy {
            continue;
        }
        let mut closed = false;
        for i in 0..s.span.len()?.times(32)?.floor() {
            let next = pair.gate & (1 << (i % 32)) != 0;
            if closed != next {
                let at = s.span.from().plus(Q::ratio::<1, 32>().times(i)?)?;
                gate.push((at, if next { shut } else { open }));
                closed = next;
            }
        }
        if closed {
            gate.push((s.span.to(), open));
        }
    }
    let bus = score.bus(
        "low pair",
        BusDecl {
            drive: Some(pair.amp),
            gate,
            strip,
        },
    )?;
    for (i, gain, driven) in [(rhythm, pair.rhythm_db, true), (bass, pair.bass_db, false)] {
        let Some((_, Part::Guitars(g))) = score.parts_mut().get_mut(i) else {
            return refuse("missing low guitar");
        };
        // Only the coupled players alternate the hand on a run. Keep the
        // written dynamics and articulations of every other guitar intact.
        let mut next = None;
        for n in g.notes.iter_mut().filter(|n| n.len < Q::sixteenths(1)) {
            // A new section starts a fresh stroke, even across a pickup.
            let first = plan.sections.iter().any(|s| s.span.from() == n.at);
            n.v.touch = if !first && next == Some(n.at) {
                n.v.vel =
                    crate::pattern::score::Vel::new(f64::from(n.v.vel.get() * pair.upstroke))?;
                dsp::Touch::Up
            } else {
                dsp::Touch::Picked
            };
            next = Some(n.at.plus(Q::sixteenths(1))?);
        }
        g.out = Out::Bus { bus, gain, driven };
    }
    Ok(())
}

fn plain() -> Strip {
    Strip::plain(synth::fx::desk::Track::PLAIN)
}

impl Score {
    /// Reassign a score while preserving its strips, buses and part handles.
    /// Additional players go after the originals.
    pub fn given_to(&self, band: &Band) -> Result<(Self, Vec<Report>), Refused> {
        let arr = self.lift()?;
        let mut score = self.clone();
        let mut reports = Vec::new();
        let mut extra = Vec::new();
        for ((_, part), track) in score
            .parts_mut()
            .iter_mut()
            .filter(|p| !matches!(p.1, Part::Tape { .. }))
            .zip(&arr.tracks)
        {
            let (parts, report) = band.assign(track, &arr.plan, Some(part))?;
            let mut players = parts.into_iter();
            if let Some((_, played)) = players.next() {
                *part = played;
            } else {
                match part {
                    Part::Guitars(g) => g.notes.clear(),
                    Part::Pads(p) => p.notes.clear(),
                    Part::Wobble(w) => w.notes.clear(),
                    Part::Voiced { voice, .. } => voice.rest(),
                    Part::Kit(k) => k.notes.clear(),
                    Part::Tape { .. } => return refuse("cannot reseat tape"),
                }
            }
            extra.extend(players);
            reports.push(report);
        }
        for (name, part) in extra {
            score.push::<Part>(name, part)?;
        }
        Ok((score, reports))
    }
}

fn output(part: &Part) -> Option<Out> {
    Some(match part {
        Part::Guitars(g) => g.out.clone(),
        Part::Wobble(w) => w.out.clone(),
        Part::Pads(p) => p.out.clone(),
        Part::Voiced { out, .. } => out.clone(),
        _ => return None,
    })
}
