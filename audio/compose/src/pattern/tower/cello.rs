//! Whole-part bowed-string player (`CelloPlayer`) wrapping
//! [`synth::instruments::node::CellistPart`] across all four sizes (violin, viola,
//! cello, double bass), plus the acoustic [`chamber`] band preset.
//!
//! Each `CelloPlayer` seat is monophonic (`polyphony() == Some(1)`), plans
//! its whole part upfront via `dsp::cello::Cellist` (DP fingering, bow
//! alternation/budgeting, crossing pre-lean, slurs, vibrato), and emits
//! `Part::Voiced` through [`PerformedCello`] with 100% note accounting and
//! zero changes to `lower.rs`.

use super::{Band, KitPlayer, ListedPlayer, Plan, Player, Reason, Report, Seating, plain_desk};
use crate::pattern::form::Placed;
use crate::pattern::line::{Line, Note};
use crate::pattern::lower::beat;
use crate::pattern::score::{Out, Part, Strip, Turned, Voice};
use crate::pattern::time::{Q, Refused, refuse};
use dsp::cello::Ask;
use std::any::Any;
use synth::fx::desk::Track;
use synth::instruments::Kind as Role;
use synth::instruments::node::{self, CellistPart, CelloPreset, cello, kit, struck};
use synth::song::{Beat, NodeRef, Note as SongNote, Pair, SongBuilder};

/// Whole-part coupled bowed-string player for any of the four sizes
/// (`violin`, `viola`, `cello`, `bass`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelloPlayer {
    pub role: Role,
    pub name: &'static str,
    pub preset: CelloPreset,
    pub seed: u32,
    /// Closed-loop pitch rehearsal passes (0 = fast unrehearsed default).
    pub rehearse: usize,
}

impl CelloPlayer {
    pub const fn new(role: Role, name: &'static str, preset: CelloPreset) -> Self {
        Self {
            role,
            name,
            preset,
            seed: 0xCE11_0001,
            rehearse: 0,
        }
    }

    pub const fn violin(role: Role, name: &'static str) -> Self {
        Self::new(role, name, cello::VIOLIN)
    }

    pub const fn viola(role: Role, name: &'static str) -> Self {
        Self::new(role, name, cello::VIOLA)
    }

    pub const fn cello(role: Role, name: &'static str) -> Self {
        Self::new(role, name, cello::CELLO)
    }

    pub const fn bass(role: Role, name: &'static str) -> Self {
        Self::new(role, name, cello::BASS)
    }

    pub const fn seed(mut self, seed: u32) -> Self {
        self.seed = seed;
        self
    }

    pub const fn rehearse(mut self, times: usize) -> Self {
        self.rehearse = times;
        self
    }
}

/// A pre-planned [`CellistPart`] wrapped as a [`Voice`] so it slots cleanly
/// into `Part::Voiced` with exact note placement and 100% note accounting.
#[derive(Clone, Debug, PartialEq)]
pub struct PerformedCello {
    part: CellistPart,
    /// Seated notes actually realized into `part.asks` (1:1 with `asks`).
    notes: Vec<Placed<Note>>,
    /// How long a bar is (seconds).
    bar: f64,
}

impl PerformedCello {
    pub fn part(&self) -> &CellistPart {
        &self.part
    }

    #[cfg(test)]
    pub(in crate::pattern) fn notes(&self) -> &[Placed<Note>] {
        &self.notes
    }

    pub fn asks(&self) -> &[Ask] {
        &self.part.asks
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
        let node = s.add(part);
        let mut end = Q::ZERO;
        for n in &self.notes {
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
                "string" => {
                    let mut asks = part.asks.to_vec();
                    for (a, n) in asks.iter_mut().zip(&self.notes) {
                        let into =
                            n.at.plus(n.len.over(Q::bars(2))?.min(Q::ratio::<1, 48>()))?;
                        let on = t.at(into).unwrap_or(-1.0).round();
                        a.string = (on >= 0.0).then_some(on as u8);
                    }
                    part.asks = asks.into();
                }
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
        Some(1)
    }

    fn perform(&self, music: &Line, plan: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let mut report = Report::new(self.name, self.role);
        let voice = match music {
            Line::Notes(_, voices) => match voices.as_slice() {
                [] => None,
                [one] => Some(one),
                _ => return refuse("cello player takes one monophonic voice per seat"),
            },
            Line::Drums(_) => return refuse("cello player needs pitched notes"),
            Line::Sweeps(notes) => {
                report.given = notes.len();
                report
                    .missed
                    .extend((0..notes.len()).map(|i| (i, Reason::NoHit)));
                None
            }
        };

        let (lo, hi) = self.preset.range();
        let fits = |pitch: f32| pitch.is_finite() && (lo..=hi).contains(&pitch);
        let sec_per_bar = 240.0 / plan.bpm.get().max(1.0);

        let mut asks = Vec::new();
        let mut seated_notes = Vec::new();

        if let Some(voice) = voice {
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
            report.voices.push(Some(Seating {
                seat: self.name,
                part: self.name,
                octaves,
            }));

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
                if intent.joined && !slur {
                    report.gestures.push((idx, Reason::NoJoin));
                }
                if intent.glide.is_some() {
                    report.gestures.push((idx, Reason::NoGlide));
                }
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
        }

        restarted(self.preset, self.seed, self.rehearse, &asks);
        let part = CellistPart::new(self.preset, asks)
            .seed(self.seed)
            .rehearse(self.rehearse);
        let performed = PerformedCello {
            part,
            notes: seated_notes,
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

fn strip(level: f32, room: Option<f32>) -> Strip {
    Strip::plain(Track {
        level,
        room,
        ..Track::LOW
    })
}

/// An acoustic chamber ensemble showcasing coupled bowed strings
/// (`CelloPlayer` violin/viola/cello/bass) alongside single-instance
/// `PipePads`, `Lutes`, `Bars`, and an acoustic `STAGE` drum kit.
pub fn chamber() -> Band {
    Band::with_desk("chamber", plain_desk())
        .seat(KitPlayer::new(kit::STAGE, 1), strip(-5.0, Some(-12.0)))
        .seat(
            CelloPlayer::bass(Role::Bass, "double bass").seed(0xBA55),
            strip(-4.0, Some(-14.0)),
        )
        .seat(
            CelloPlayer::cello(Role::Chords, "cello").seed(0xCE11),
            strip(-5.0, Some(-10.0)),
        )
        .seat(
            CelloPlayer::viola(Role::Chords, "viola").seed(0x710A),
            strip(-5.0, Some(-10.0)),
        )
        .seat(
            CelloPlayer::violin(Role::Lead, "violin").seed(0x7101),
            strip(-4.0, Some(-10.0)),
        )
        .seat(
            ListedPlayer {
                role: Role::Pad,
                name: "organ pads",
                recipe: node::PipePads::new(),
                pitch: Some(node::PipePads::PITCH),
            },
            strip(-4.0, Some(-10.0)),
        )
        .seat(
            ListedPlayer {
                role: Role::Colour,
                name: "oud",
                recipe: node::Lutes::new(struck::OUD),
                pitch: Some(node::Lutes::PITCH),
            },
            strip(-5.0, Some(-10.0)),
        )
        .seat(
            ListedPlayer {
                role: Role::Colour,
                name: "vibes",
                recipe: node::Bars::new(struck::VIBES),
                pitch: Some(node::Bars::PITCH),
            },
            strip(-6.0, Some(-10.0)),
        )
}

// Bench only (never merged): notes that begin on the frame the last one
// ended, against the same with the last one ended a frame sooner.
static SEEN: std::sync::Mutex<Vec<(&'static str, Vec<i32>)>> = std::sync::Mutex::new(Vec::new());

fn restarted(preset: CelloPreset, seed: u32, rehearse: usize, asks: &[Ask]) {
    const F: f64 = 48_000.0;
    if asks.len() < 4 || asks.len() == 128 {
        return;
    }
    let key = (preset.name, asks.iter().map(|a| a.pitch as i32).collect::<Vec<_>>());
    {
        let mut seen = SEEN.lock().unwrap();
        if seen.contains(&key) {
            return;
        }
        seen.push(key);
    }
    let fr = |t: f64| (t * F).round() as i64;
    // (Every ask on whole frames, and at most 60 seconds of a part.)
    let start = asks[0].at - 0.1;
    let asks: Vec<Ask> = asks
        .iter()
        .take_while(|a| a.at + a.len < start + 60.0)
        .map(|a| {
            let (from, to) = (fr(a.at - start), fr(a.at + a.len - start));
            Ask { at: from as f64 / F, len: (to - from) as f64 / F, ..*a }
        })
        .collect();
    let meets = |k: usize| {
        k > 0 && !asks[k].slur && fr(asks[k - 1].at + asks[k - 1].len) == fr(asks[k].at)
    };
    let sooner: Vec<Ask> = (0..asks.len())
        .map(|k| {
            let cut = if k + 1 < asks.len() && meets(k + 1) { 1.0 / F } else { 0.0 };
            Ask { len: asks[k].len - cut, ..asks[k] }
        })
        .collect();
    let end = asks.last().map_or(0, |a| fr(a.at + a.len) as usize + 4_800);
    let covers = SongNote::new(Beat::ZERO, Beat::ratio(end as i64, 24_000).unwrap(), ());
    let planned = |asks: &[Ask]| {
        let part = CellistPart::new(preset, asks.to_vec()).seed(seed).rehearse(rehearse);
        alone(part, end, |s, n| s.note(n, covers.clone()))
    };
    let live = |asks: &[Ask]| {
        alone(node::Cello::new(preset), end, |s, n| {
            for a in asks {
                let hit = cello::Drawn { slur: a.slur, ..cello::Drawn::at(a.pitch) };
                let beat = |k: i64| Beat::ratio(k, 24_000).unwrap();
                let (from, to) = (fr(a.at), fr(a.at + a.len));
                s.note(n, SongNote::new(beat(from), beat(to - from), hit).velocity(0.7));
            }
        })
    };
    let level = |x: &[f32], a: &Ask| {
        // (The whole note from its first 50 ms on.)
        let (from, to) = (fr(a.at) as usize + 2_400, fr(a.at + a.len) as usize);
        let y = &x[from.min(x.len())..to.min(x.len()).max(from.min(x.len()))];
        10.0 * (y.iter().map(|v| v * v).sum::<f32>() / y.len().max(1) as f32 + 1e-12).log10()
    };
    for (how, a, b) in [
        ("planned", planned(&asks), planned(&sooner)),
        ("live", live(&asks), live(&sooner)),
    ] {
        let d: Vec<f32> = (0..asks.len())
            .filter(|k| meets(*k) && asks[*k].len > 0.1)
            .map(|k| level(&a, &asks[k]) - level(&b, &asks[k]))
            .collect();
        let over = |db: f32| d.iter().filter(|v| v.abs() > db).count();
        let most = d.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        println!(
            "RESTART {how} {} notes {} meet {} over1 {} over2 {} over3 {} most {most:.1}",
            preset.name.replace(' ', "-"), asks.len(), d.len(), over(1.0), over(2.0), over(3.0)
        );
    }
}

fn alone<K: synth::song::Kind + Clone>(
    recipe: K,
    end: usize,
    write: impl FnOnce(&mut SongBuilder, NodeRef<K>),
) -> Vec<f32> {
    use synth::song::{SongFrame, Tempo, TempoMap};
    let held = Tempo::hold(120_000).unwrap();
    let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, held)]).unwrap();
    let mut s = SongBuilder::new(map);
    let n = s.add(recipe);
    s.output(n, 0, 0);
    s.output(n, 1, 1);
    write(&mut s, n);
    let song = s.build().unwrap();
    let late = song.latency() as usize;
    let x = synth::mixer::render(&song, end + late, 2).unwrap();
    x.chunks(2).skip(late).map(|c| c[0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::line::Intent;
    use crate::pattern::measure::render;
    use crate::pattern::score::{Bpm, Role as SectionRole, Vel};
    use crate::pattern::time::Span;
    use crate::pattern::tower::{
        Arrangement, BarChord, PlannedSection, RoleMask, Scale, Track as ArrTrack,
    };
    use web_time::Instant;

    fn verify_chamber_cross(label: &str, arr: &Arrangement) {
        let band = chamber();
        let (score, reports) = band.perform(arr).unwrap();
        assert_eq!(reports.len(), arr.tracks.len());
        // 100% note accounting across every track.
        for (track, rep) in arr.tracks.iter().zip(&reports) {
            assert_eq!(rep.given, track.music.count(), "{label}: {}", track.name);
        }
        // Confirm at least one CelloPlayer realized a PerformedCello part.
        let cello_parts: Vec<&PerformedCello> = score
            .parts()
            .iter()
            .filter_map(|(_, p)| match p {
                Part::Voiced { voice, .. } => voice.any().downcast_ref::<PerformedCello>(),
                _ => None,
            })
            .collect();
        assert!(
            !cello_parts.is_empty(),
            "{label}: expected PerformedCello parts in chamber score"
        );
        let total_asks: usize = cello_parts.iter().map(|c| c.asks().len()).sum();
        assert!(total_asks > 0, "{label}: cello parts had zero asks");

        let cpu_ns = || -> Option<u64> {
            std::fs::read_to_string("/proc/thread-self/schedstat")
                .ok()?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        };
        let started = Instant::now();
        let before = cpu_ns();
        let audio = render(&score, 0.0).unwrap();
        let elapsed = before.zip(cpu_ns()).map_or_else(
            || started.elapsed().as_secs_f32(),
            |(a, b)| (b.saturating_sub(a) as f64 * 1e-9) as f32,
        );
        let secs = (audio.len() / 2) as f32 / crate::pattern::lower::RATE as f32;
        let cpu = elapsed / secs.max(1e-6);

        assert!(
            audio.iter().all(|v| v.is_finite()),
            "{label}: non-finite audio"
        );
        let peak = audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 1e-3, "{label}: audio silent (peak={peak})");
        assert!(cpu < 1.0, "{label}: render too slow ({cpu:.3} s/s)");

        // Same-run determinism on the lowered render.
        let again = render(&score, 0.0).unwrap();
        assert_eq!(
            audio.len(),
            again.len(),
            "{label}: determinism length mismatch"
        );
        assert!(
            audio
                .iter()
                .zip(&again)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "{label}: not same-run deterministic"
        );

        let lufs = dsp::measure::loudness(&audio, crate::pattern::lower::RATE as f32);
        eprintln!(
            "{label}: cello_parts={}, asks={total_asks}, duration={secs:.1}s, lufs={lufs:.1}, peak={peak:.3}, cpu={cpu:.3} s/s",
            cello_parts.len()
        );
    }

    #[test]
    fn chamber_thall_performs_and_renders() {
        let thall_arr = crate::pattern::tests::audit::thall_page(1);
        verify_chamber_cross("chamber thall", &thall_arr);
    }

    #[test]
    fn classical_trap_performs_and_renders() {
        let trap_arr = crate::pattern::tests::audit::trap_page(1);
        verify_chamber_cross("classical trap", &trap_arr);
    }

    fn two_bars() -> Plan {
        Plan::new(
            Bpm::whole(120).unwrap(),
            0,
            Scale::Aeolian,
            Q::bars(2),
            vec![PlannedSection {
                name: "hard",
                role: SectionRole::Hard,
                span: Span::new(Q::ZERO, Q::bars(2)).unwrap(),
                energy: 0.8,
                active: RoleMask::ALL,
            }],
            vec![BarChord::default(); 2],
            Vec::new(),
        )
        .unwrap()
    }

    #[test]
    fn a_join_needs_a_preceding_stroke_at_the_arrival() {
        let player = CelloPlayer::cello(Role::Lead, "solo");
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
        let line = Line::pitched(
            Role::Lead,
            vec![
                note(0, 48., false, true),
                note(4, 50., false, true),
                note(12, 52., true, true),
                note(16, 53., false, true),
                note(20, 120., false, false),
                note(24, 55., false, true),
                note(28, 57., false, true),
            ],
        )
        .unwrap();
        let (part, report) = player
            .perform(&line, &two_bars(), Out::Strip(strip(-3., None)))
            .unwrap();
        assert_eq!(report.given, 7);
        assert_eq!(report.missed, [(4, Reason::Compass)]);
        assert_eq!(report.gestures, [0, 2, 3, 5].map(|i| (i, Reason::NoJoin)));
        let Part::Voiced { voice, .. } = part else {
            panic!("missing solo")
        };
        let solo = voice.any().downcast_ref::<PerformedCello>().unwrap();
        let bows: Vec<_> = solo.asks().iter().map(|a| a.slur).collect();
        assert_eq!(bows, [false, true, false, false, false, true]);
    }

    #[test]
    fn cello_player_preserves_slurs_and_accounts_for_compass() {
        let plan = two_bars();
        let notes = vec![
            Placed {
                at: Q::ZERO,
                len: Q::sixteenths(4),
                v: Note {
                    pitch: 48.0,
                    vel: Vel::pct::<80>(),
                    intent: Intent::default(),
                },
            },
            Placed {
                at: Q::sixteenths(4),
                len: Q::sixteenths(4),
                v: Note {
                    pitch: 50.0,
                    vel: Vel::pct::<80>(),
                    intent: Intent {
                        joined: true,
                        ..Intent::default()
                    },
                },
            },
            Placed {
                at: Q::sixteenths(8),
                len: Q::sixteenths(8),
                v: Note {
                    pitch: 55.0,
                    vel: Vel::pct::<90>(),
                    intent: Intent {
                        joined: true,
                        accent: true,
                        ..Intent::default()
                    },
                },
            },
        ];
        let music = Line::pitched(Role::Lead, notes).unwrap();
        let arr = Arrangement {
            plan,
            tracks: vec![ArrTrack::new("melody", music)],
        };
        let band = Band::with_desk("solo cello", plain_desk())
            .seat(CelloPlayer::cello(Role::Lead, "cello"), strip(-3.0, None));
        let (score, reports) = band.perform(&arr).unwrap();
        assert_eq!(reports[0].given, 3);
        assert!(reports[0].missed.is_empty());
        // Native slur support: zero Reason::NoJoin concessions!
        assert!(
            !reports[0]
                .gestures
                .iter()
                .any(|(_, r)| *r == Reason::NoJoin),
            "CelloPlayer must preserve slurs without NoJoin concession: {:?}",
            reports[0].gestures
        );
        let (_, part) = &score.parts()[0];
        let Part::Voiced { voice, .. } = part else {
            panic!("expected Part::Voiced");
        };
        let performed = voice.any().downcast_ref::<PerformedCello>().unwrap();
        assert_eq!(performed.asks().len(), 3);
        assert!(!performed.asks()[0].slur);
        assert!(performed.asks()[1].slur);
        assert!(performed.asks()[2].slur);

        let audio = render(&score, 0.0).unwrap();
        assert!(audio.iter().all(|v| v.is_finite()));
        assert!(audio.iter().any(|v| v.abs() > 1e-3));
    }
}
