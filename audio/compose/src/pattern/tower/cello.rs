//! Whole-part bowed-string player ([`CelloPlayer`]) wrapping
//! [`synth::instruments::node::CellistPart`] across all four sizes (violin, viola,
//! cello, double bass).
//!
//! Each `CelloPlayer` takes as many voices as it is given, a bow to each on as few
//! instruments as have a string for every note, plans its whole part upfront via `dsp::cello::Cellist` (DP fingering, bow
//! alternation/budgeting, crossing pre-lean, slurs, vibrato), and emits
//! `Part::Voiced` through [`PerformedCello`] with every note accounted for.

use super::{Plan, Player, Reason, Report};
use crate::pattern::form::Placed;
use crate::pattern::line::{Line, Note};
use crate::pattern::lower::beat;
use crate::pattern::score::{Part, Strip, Turned, Voice};
use crate::pattern::time::{Q, Refused, refuse};
use dsp::cello::Ask;
use std::any::Any;
use synth::instruments::Kind as Role;
use synth::instruments::node::{CellistPart, CelloPreset};
use synth::song::{Beat, NodeRef, Note as SongNote, Pair, SongBuilder};

/// Whole-part coupled bowed-string player for any of the four sizes
/// (`violin`, `viola`, `cello`, `bass`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelloPlayer {
    pub role: Role,
    pub name: &'static str,
    pub preset: CelloPreset,
    pub seed: u32,
}

/// A pre-planned [`CellistPart`] wrapped as a [`Voice`] so it slots cleanly
/// into `Part::Voiced` with exact note placement and 100% note accounting.
#[derive(Clone, Debug, PartialEq)]
pub struct PerformedCello {
    part: CellistPart,
    /// Seated notes actually realized into `part.lines`, 1:1 with them.
    notes: Vec<Vec<Placed<Note>>>,
    /// How long a bar is (seconds).
    bar: f64,
}

impl PerformedCello {
    /// What each bow is asked for.
    pub fn lines(&self) -> &[Vec<Ask>] {
        &self.part.lines
    }

    /// `change` made to every note that is asked for, by the note it was.
    fn changed(
        &self,
        part: &mut CellistPart,
        change: impl Fn(&mut Ask, &Placed<Note>) -> Result<(), Refused>,
    ) -> Result<(), Refused> {
        let mut lines = part.lines.to_vec();
        for (a, n) in (lines.iter_mut().flatten()).zip(self.notes.iter().flatten()) {
            change(a, n)?;
        }
        part.lines = lines.into();
        Ok(())
    }
}

impl PerformedCello {
    /// `part` in the song, and the one note over all of it that tells its
    /// player where the song is (a seek lands within it).
    fn seated(
        &self,
        s: &mut SongBuilder,
        part: CellistPart,
    ) -> Result<NodeRef<CellistPart>, Refused> {
        dsp::cello::player::EXACT.with_borrow_mut(|all| all.extend(part.lines.iter().map(|l| (*part.preset.size, part.seed, l.clone(), part.turns.clone()))));
        let node = s.add(part);
        let mut end = Q::ZERO;
        for n in self.notes.iter().flatten() {
            end = end.max(n.at.plus(n.len)?);
        }
        if end > Q::ZERO {
            s.note(node, SongNote::new(Beat::ZERO, beat(end)?, ()));
        }
        Ok(node)
    }
}

impl Voice for PerformedCello {
    fn sound(&self, s: &mut SongBuilder) -> Result<Pair, Refused> {
        Ok(self.seated(s, self.part.clone())?.pair())
    }

    /// The player reads what is to be turned before anything is planned.
    fn sound_turned(&self, s: &mut SongBuilder, turned: &[Turned]) -> Result<Pair, Refused> {
        if turned.is_empty() {
            return self.sound(s);
        }
        let mut part = self.part.clone();
        let mut live = Vec::new();
        for t in turned {
            // (Bars as seconds, by the tempo the part was planned at.)
            let line: Vec<(f64, f32)> = (t.line.points().iter())
                .map(|(at, v)| (at.to_f64() * self.bar, *v))
                .collect();
            match t.word {
                "bow-force" => part.turns.force = line,
                "bow-place" => part.turns.place = line,
                "vibrato" => part.turns.vibrato = line,
                "mute" => part.turns.mute = line,
                "vibrato-speed" => part.turns.rock = line,
                "unsteady" => part.turns.unsteady = line,
                "attack" => part.turns.attack = line,
                "age" => part.turns.age = line,
                // (A body does not grow while it sounds.)
                "box" => part.turns.body[0] = line.first().map_or(0.0, |p| p.1),
                "box-bright" => part.turns.body[1] = line.first().map_or(0.0, |p| p.1),
                "box-ring" => part.turns.body[2] = line.first().map_or(0.0, |p| p.1),
                "slide" => self.changed(&mut part, |a, n| {
                    let into =
                        n.at.plus(n.len.over(Q::bars(2))?.min(Q::ratio::<1, 48>()))?;
                    a.slide = t.at(into).unwrap_or(0.0);
                    Ok(())
                })?,
                "string" => self.changed(&mut part, |a, n| {
                    let into =
                        n.at.plus(n.len.over(Q::bars(2))?.min(Q::ratio::<1, 48>()))?;
                    let on = t.at(into).unwrap_or(-1.0).round();
                    a.string = (on >= 0.0).then_some(on as u8);
                    Ok(())
                })?,
                _ => live.push(t.clone()),
            }
        }
        let node = self.seated(s, part)?;
        crate::pattern::lower::turn(s, node, &live)?;
        Ok(node.pair())
    }

    fn cloned(&self) -> Box<dyn Voice> {
        Box::new(self.clone())
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, o: &dyn Voice) -> bool {
        o.any().downcast_ref::<PerformedCello>() == Some(self)
    }

    fn placed(&self) -> Vec<(Q, Q, f32)> {
        self.notes
            .iter()
            .flatten()
            .map(|n| (n.at, n.len, n.v.vel.get()))
            .collect()
    }
}

impl Player for CelloPlayer {
    fn name(&self) -> &'static str {
        self.name
    }

    fn role(&self) -> Role {
        self.role
    }

    fn polyphony(&self) -> Option<usize> {
        None
    }

    /// Where a song puts it: it reaches further.
    fn compass(&self) -> Option<(f32, f32)> {
        Some(self.preset.sings())
    }

    fn perform(&self, music: &Line, plan: &Plan, out: Strip) -> Result<(Part, Report), Refused> {
        let mut report = Report::default();
        let Line::Notes(_, voices) = music else {
            return refuse("cello player needs pitched notes");
        };

        let (lo, hi) = self.preset.sings();
        let fits = |pitch: f32| pitch.is_finite() && (lo..=hi).contains(&pitch);
        let sec_per_bar = 240.0 / plan.bpm.get().max(1.0);

        let (mut lines, mut notes) = (Vec::new(), Vec::new());
        for voice in voices {
            let mut asks = Vec::new();
            let mut seated_notes = Vec::new();
            // Whole-octave compass seating maximizing played notes, ties nearest 0.
            let octaves = (-10i32..=10)
                .max_by_key(|&oct| {
                    let count = voice
                        .iter()
                        .filter(|n| fits(n.v.pitch + (12 * oct) as f32))
                        .count();
                    (count, -oct.abs())
                })
                .unwrap_or(0);
            report.voices.push(Some(octaves));

            // A join belongs to the arrival. Only an unshortened departure
            // at that exact score time can keep the same bow moving.
            let mut join_at = None;
            for n in voice {
                let idx = report.given;
                report.given += 1;
                let pitch = n.v.pitch + (12 * octaves) as f32;
                if !fits(pitch) {
                    report.missed.push((idx, Reason::Compass));
                    join_at = None;
                    continue;
                }
                let intent = n.v.intent;
                let slur = intent.joined && join_at == Some(n.at);
                let energy = section_energy(plan, n.at);
                let at = n.at.to_f64() * sec_per_bar;
                let raw_len = (n.len.to_f64() * sec_per_bar).max(0.03);
                let len = if intent.short {
                    (raw_len * 0.55).max(0.04)
                } else {
                    raw_len
                };
                let vel = n.v.vel.get().clamp(0.05, 1.0);
                let accent_db = if intent.accent { 2.5 } else { 0.0 };
                let loud = (20.0 * (0.25 + 0.75 * vel).log10() + 3.0 * (energy - 0.5) + accent_db)
                    .clamp(-14.0, 5.0);
                let tone =
                    (0.85 + 0.35 * energy + if intent.accent { 0.25 } else { 0.0 }).clamp(0.5, 1.8);
                let accent = if intent.accent { 0.8 } else { 0.0 };
                let vibrato = if raw_len >= 0.35 && !intent.short {
                    (0.35 + 0.45 * energy).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                asks.push(Ask {
                    at,
                    len,
                    pitch,
                    slur,
                    slide: 0.0,
                    loud,
                    tone,
                    accent,
                    vibrato,
                    string: None,
                });
                join_at = n.at.plus(n.len).ok().filter(|_| !intent.short);
                seated_notes.push(Placed {
                    at: n.at,
                    len: n.len,
                    v: Note { pitch, ..n.v },
                });
            }
            lines.push(asks);
            notes.push(seated_notes);
        }

        let part = CellistPart::of_lines(self.preset, lines).seed(self.seed);
        let performed = PerformedCello {
            part,
            notes,
            bar: sec_per_bar,
        };
        Ok((
            Part::Voiced {
                voice: Box::new(performed),
                out,
            },
            report,
        ))
    }
}

fn section_energy(plan: &Plan, at: Q) -> f32 {
    plan.sections
        .iter()
        .find(|s| s.span.holds(at))
        .map_or(0.6, |s| s.energy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::line::Intent;
    use crate::pattern::score::{Bpm, Role as SectionRole, Section, Strip, Vel};
    use crate::pattern::time::Span;
    use synth::fx::desk::Track;
    use synth::instruments::node::cello::{CELLO, VIOLA};

    /// What a solo player makes of `notes` in two bars.
    fn solo(preset: CelloPreset, notes: Vec<Placed<Note>>) -> (PerformedCello, Report) {
        let plan = Plan::new(
            Bpm::whole(120).unwrap(),
            0,
            Q::bars(2),
            vec![Section {
                name: "hard",
                role: SectionRole::Hard,
                span: Span::new(Q::ZERO, Q::bars(2)).unwrap(),
                energy: 0.8,
            }],
        )
        .unwrap();
        let player = CelloPlayer {
            role: Role::Lead,
            name: "solo",
            preset,
            seed: 1,
        };
        let line = Line::pitched(Role::Lead, notes).unwrap();
        let out = Strip::plain(Track::LOW);
        let (part, report) = player.perform(&line, &plan, out).unwrap();
        let solo = part.voice::<PerformedCello>().unwrap();
        (solo.clone(), report)
    }

    #[test]
    fn a_join_needs_a_preceding_stroke_at_the_arrival() {
        let note = |at, pitch, short, joined| Placed {
            at: Q::sixteenths(at),
            len: Q::sixteenths(4),
            v: Note {
                pitch,
                vel: Vel::pct::<80>(),
                intent: Intent {
                    short,
                    joined,
                    ..Intent::default()
                },
            },
        };
        // No predecessor, then unbroken, a rest, a shortened departure,
        // and a missing note. None of the gaps may silently extend the bow.
        let (solo, report) = solo(
            CELLO,
            vec![
                note(0, 48., false, true),
                note(4, 50., false, true),
                note(12, 52., true, true),
                note(16, 53., false, true),
                note(20, 120., false, false),
                note(24, 55., false, true),
                note(28, 57., false, true),
            ],
        );
        assert_eq!(report.given, 7);
        assert_eq!(report.missed, [(4, Reason::Compass)]);
        let bows: Vec<_> = solo.lines()[0].iter().map(|a| a.slur).collect();
        assert_eq!(bows, [false, true, false, false, false, true]);
    }

    /// A tune over where a viola sings is played an octave lower, all of it;
    /// one that goes just up to there is played where it is written.
    #[test]
    fn a_tune_too_high_to_sing_is_played_an_octave_lower() {
        for (top, octaves) in [(86.0, 0), (87.0, -1), (91.0, -1)] {
            let notes = [79.0, 82.0, top]
                .into_iter()
                .enumerate()
                .map(|(k, pitch)| Placed {
                    at: Q::sixteenths(4 * k as i64),
                    len: Q::sixteenths(4),
                    v: Note {
                        pitch,
                        vel: Vel::pct::<80>(),
                        intent: Intent::default(),
                    },
                });
            let (_, report) = solo(VIOLA, notes.collect());
            assert_eq!(report.voices, [Some(octaves)], "up to {top}");
            assert!(report.missed.is_empty(), "up to {top}: {:?}", report.missed);
        }
    }
}
