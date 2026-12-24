//! Reusable genre-blind tape-chopping drum player ([`TapePlayer`]) and
//! [`breakcore_chopped`] band preset.
//!
//! Decouples tape capture and slice-chopping from any single genre writer:
//! given any [`Line::Drums`] and [`Plan`], [`TapePlayer`] records the drum
//! strokes through a configurable [`KitPreset`] + [`Chain`] onto a
//! [`score::Take`] reel and generates a [`Part::Tape`] edit schedule whose
//! chop/stutter/reverse/stop/gate activity responds purely to [`Plan`]
//! section [`Role`](crate::pattern::score::Role) and `energy`.

use super::{
    Band, ListedPlayer, PadPlayer, Plan, Player, Reason, Report, WobblePlayer, plain_desk,
};
use crate::pattern::form::Placed;
use crate::pattern::line::Line;
use crate::pattern::score::{
    Chain, Cuts, Edit, Fit, Mark, Out, Part, Play, Role as SectionRole, Sounding, Strip, Take,
    Tape, Voiced,
};
use crate::pattern::time::{Q, Refused, refuse};
use synth::fx::desk::Track;
use synth::instruments::Kind as Role;
use synth::instruments::node::{self, Drum, Kit, KitPreset, Stroke, band, kit, pad, wobble};
use synth::song::Kind as _;

/// Pure data specification controlling how [`TapePlayer`] chops a recorded
/// drum reel in response to section role and energy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChopSpec {
    /// Overall chop density (0..1).
    pub density: f32,
    /// Probability weight for `Edit::Strike` stutter/drill fills (0..1).
    pub stutter_rate: f32,
    /// Probability weight for `Edit::Reverse` slices (0..1).
    pub reverse_rate: f32,
    /// Probability weight for `Edit::Brake` tape stops (0..1).
    pub stop_rate: f32,
    /// Probability weight for `Edit::Gate` rhythmic chopping (0..1).
    pub gate_rate: f32,
    /// Deterministic seed driving slice reordering and edit placement.
    pub seed: u64,
}

impl ChopSpec {
    pub const fn new(seed: u64) -> Self {
        Self {
            density: 0.75,
            stutter_rate: 0.45,
            reverse_rate: 0.25,
            stop_rate: 0.20,
            gate_rate: 0.20,
            seed,
        }
    }
}

/// Default warm, punchy recording chain for a drum reel.
pub const TAPE_CHAIN: Chain = Chain {
    room: -14.0,
    decay: 0.55,
    size: 0.45,
    threshold: -16.0,
    ratio: 4.5,
    makeup: 5.0,
    drive: 0.25,
    wear: 0.18,
    tone: 13_500.0,
};

/// A reusable [`Player`] that records any [`Line::Drums`] onto a tape reel
/// and chops it into a [`Part::Tape`] according to [`ChopSpec`] and [`Plan`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapePlayer {
    pub name: &'static str,
    pub kit: KitPreset,
    pub chain: Chain,
    pub spec: ChopSpec,
}

impl TapePlayer {
    pub const fn new(kit: KitPreset, spec: ChopSpec) -> Self {
        Self {
            name: "tape drums",
            kit,
            chain: TAPE_CHAIN,
            spec,
        }
    }

    pub const fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    pub const fn chain(mut self, chain: Chain) -> Self {
        self.chain = chain;
        self
    }
}

fn mark_of(drum: Drum) -> Mark {
    match drum {
        Drum::Kick => Mark::Kick,
        Drum::Snare | Drum::Clap => Mark::Snare,
        Drum::Ghost => Mark::Ghost,
        Drum::HighTom | Drum::MidTom | Drum::FloorTom | Drum::Timpani => Mark::Tom,
        Drum::Hat
        | Drum::OpenHat
        | Drum::Ride
        | Drum::Crash
        | Drum::China
        | Drum::Cowbell
        | Drum::Agogo => Mark::Hat,
    }
}

/// Deterministic SplitMix64 step returning a uniform float in `[0, 1)`.
fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn next_unit(state: &mut u64) -> f32 {
    ((next_u64(state) >> 40) as f32) / ((1u32 << 24) as f32)
}

impl Player for TapePlayer {
    fn name(&self) -> &'static str {
        self.name
    }

    fn role(&self) -> Role {
        Role::Drums
    }

    fn polyphony(&self) -> Option<usize> {
        None
    }

    fn perform(&self, music: &Line, plan: &Plan, out: Out) -> Result<(Part, Report), Refused> {
        let Line::Drums(strokes) = music else {
            return refuse("tape drum player needs drums");
        };
        let mut report = Report::new(self.name, Role::Drums);
        report.given = strokes.len();

        let mut notes = Vec::with_capacity(strokes.len());
        let mut marks = Vec::with_capacity(strokes.len());
        for (i, s) in strokes.iter().enumerate() {
            let hit = Stroke {
                drum: s.v.drum,
                tune: s.v.tune,
                roll: s.v.roll.unwrap_or(0.0),
            };
            if !Kit::playable(&hit) {
                report.missed.push((i, Reason::InvalidStroke));
                continue;
            }
            marks.push((s.at, mark_of(s.v.drum)));
            notes.push(Placed {
                at: s.at,
                len: s.len,
                v: Sounding {
                    hit,
                    vel: s.v.vel,
                    glide: None,
                },
            });
        }

        let kit_voice = Voiced {
            recipe: Kit::new(self.kit),
            notes,
            pitch: None,
            levels: Vec::new(),
        };

        let total_bars = plan.end.floor().max(1);
        let length = Q::bars(total_bars);
        let grid = Q::sixteenths(2); // 8 eighth-note slices per bar.
        let slices_per_bar = 8usize;
        let total_slices = (total_bars as usize) * slices_per_bar;

        // Index kick/snare slices so Hard/Lift chops draw from punchy hits.
        let mut strong_slices: Vec<usize> = Vec::new();
        for &(at, mark) in &marks {
            if matches!(mark, Mark::Kick | Mark::Snare) {
                let idx = (at.to_f64() * slices_per_bar as f64).floor() as usize;
                if idx < total_slices && !strong_slices.contains(&idx) {
                    strong_slices.push(idx);
                }
            }
        }

        let take = Take {
            bpm: plan.bpm,
            players: vec![Box::new(kit_voice)],
            chain: self.chain,
            length,
            tail: Q::BAR,
            marks,
        };

        let density = self.spec.density.clamp(0.0, 1.0);
        let mut phrases = Vec::with_capacity(total_bars as usize);

        for bar in 0..total_bars {
            let bar_q = Q::bars(bar);
            let sec = plan.sections.iter().find(|s| s.span.holds(bar_q));
            let (role, energy, sec_progress) = match sec {
                Some(s) => {
                    let from = s.span.from().to_f64();
                    let span_bars = (s.span.to().to_f64() - from).max(1.0);
                    let prog = ((bar as f64 - from) / span_bars).clamp(0.0, 1.0) as f32;
                    (s.role, s.energy.clamp(0.0, 1.0), prog)
                }
                None => (SectionRole::Hard, 0.8, 0.5),
            };

            let base_slice = (bar as usize) * slices_per_bar;
            let mut ground: Vec<usize> = (0..slices_per_bar)
                .map(|k| (base_slice + k).min(total_slices.saturating_sub(1)))
                .collect();
            let mut plays = Vec::new();

            let mut rng = self
                .spec
                .seed
                .wrapping_add((bar as u64).wrapping_mul(0x517C_C1B7_2722_0A95));

            match role {
                SectionRole::Open | SectionRole::Quiet | SectionRole::Gap => {
                    // Straight, clean playback of the recorded groove in Open/Quiet/Gap.
                }
                SectionRole::Close => {
                    let act = 0.25 * density * energy;
                    if act > 0.05 && next_unit(&mut rng) < self.spec.stop_rate * act + 0.15 {
                        plays.push(Play {
                            reads: None,
                            step: 6,
                            steps: 2,
                            edits: vec![Edit::Brake(2.0)],
                        });
                    }
                }
                SectionRole::Lift => {
                    let act = (0.35 + 0.65 * sec_progress) * density * energy.max(0.4);
                    // Reorder late-bar slices toward strong hits as tension rises.
                    for step in 4..slices_per_bar {
                        if next_unit(&mut rng) < 0.4 * act
                            && !strong_slices.is_empty()
                            && let Some(slot) = ground.get_mut(step)
                        {
                            let pick = (next_u64(&mut rng) as usize) % strong_slices.len();
                            if let Some(&s_idx) = strong_slices.get(pick) {
                                *slot = s_idx;
                            }
                        }
                    }
                    // Rising end-of-bar stutter drill in upper half of Lift.
                    if sec_progress >= 0.5 && act > 0.1 {
                        let n = if sec_progress > 0.75 { 4 } else { 3 };
                        plays.push(Play {
                            reads: None,
                            step: 6,
                            steps: 2,
                            edits: vec![Edit::Strike {
                                n,
                                ratio: Some(0.82),
                                fall: 0.0,
                            }],
                        });
                    }
                }
                SectionRole::Hard => {
                    let act = density * energy.max(0.5);
                    // Chop/rearrange offbeat slices onto punchy kick/snare slices.
                    for step in 1..slices_per_bar {
                        if next_unit(&mut rng) < 0.45 * act
                            && !strong_slices.is_empty()
                            && let Some(slot) = ground.get_mut(step)
                        {
                            let pick = (next_u64(&mut rng) as usize) % strong_slices.len();
                            if let Some(&s_idx) = strong_slices.get(pick) {
                                *slot = s_idx;
                            }
                        }
                    }
                    // Schedule non-overlapping plays across the 8 eighth-note steps.
                    let mut step = 0u32;
                    while step < slices_per_bar as u32 {
                        let r = next_unit(&mut rng);
                        let p_stop = if step == 6 {
                            self.spec.stop_rate * act
                        } else {
                            0.0
                        };
                        let p_stutter = self.spec.stutter_rate * act;
                        let p_rev = self.spec.reverse_rate * act;
                        let p_gate = self.spec.gate_rate * act;

                        if step == 6 && r < p_stop {
                            plays.push(Play {
                                reads: None,
                                step,
                                steps: 2,
                                edits: vec![Edit::Brake(2.2)],
                            });
                            step += 2;
                        } else if step >= 2 && r < p_stop + p_stutter * 0.6 {
                            let len = if step <= 6 && next_unit(&mut rng) < 0.35 {
                                2
                            } else {
                                1
                            };
                            let n = if len == 2 {
                                4
                            } else {
                                2 + (next_u64(&mut rng) % 2) as u16
                            };
                            let ratio = (next_unit(&mut rng) < 0.6).then_some(0.80);
                            let fall = if next_unit(&mut rng) < 0.5 { -1.5 } else { 0.0 };
                            plays.push(Play {
                                reads: None,
                                step,
                                steps: len,
                                edits: vec![Edit::Strike { n, ratio, fall }],
                            });
                            step += len;
                        } else if step >= 1 && r < p_stop + p_stutter * 0.6 + p_rev * 0.5 {
                            plays.push(Play {
                                reads: None,
                                step,
                                steps: 1,
                                edits: vec![Edit::Reverse],
                            });
                            step += 1;
                        } else if step >= 2
                            && r < p_stop + p_stutter * 0.6 + p_rev * 0.5 + p_gate * 0.4
                        {
                            plays.push(Play {
                                reads: None,
                                step,
                                steps: 1,
                                edits: vec![Edit::Gate {
                                    cells: 4,
                                    mask: 0b1010,
                                }],
                            });
                            step += 1;
                        } else {
                            step += 1;
                        }
                    }
                    // Guarantee at least one rhythmic chop edit per Hard bar when density > 0.
                    if plays.is_empty() && density > 0.0 {
                        plays.push(Play {
                            reads: None,
                            step: 6,
                            steps: 2,
                            edits: vec![Edit::Strike {
                                n: 3,
                                ratio: Some(0.84),
                                fall: -1.0,
                            }],
                        });
                    }
                }
            }

            phrases.push(Cuts {
                at: bar_q,
                step: grid,
                ground,
                plays,
            });
        }

        let tape = Tape {
            take,
            grid,
            phrases,
            fit: Fit::Record,
            inside: true,
        };
        Ok((
            Part::Tape {
                tape: Box::new(tape),
                out,
            },
            report,
        ))
    }
}

fn strip(level: f32, room: Option<f32>) -> Strip {
    Strip::plain(Track {
        level,
        room,
        ..Track::LOW
    })
}

/// A genre-blind breakcore-chopped band combining [`TapePlayer`] on drums
/// with synth bass, wobble/pad chords, lead, and colour seats.
pub fn breakcore_chopped(seed: u64) -> Band {
    Band::with_desk("breakcore chopped", plain_desk())
        .seat(
            TapePlayer::new(kit::TIGHT, ChopSpec::new(seed)),
            strip(-3.0, None),
        )
        .seat(
            ListedPlayer {
                role: Role::Bass,
                name: "reese bass",
                recipe: node::Band::new(band::REESE),
                pitch: Some(node::Band::PITCH),
            },
            strip(-4.0, None),
        )
        .seat(
            WobblePlayer {
                role: Role::Chords,
                name: "growl",
                preset: wobble::GROWL,
                vowel: None,
            },
            strip(-6.0, None),
        )
        .seat(
            PadPlayer {
                role: Role::Chords,
                name: "chords pad",
                setting: pad::DARK.pad,
            },
            strip(-8.0, Some(-10.0)),
        )
        .seat(
            ListedPlayer {
                role: Role::Lead,
                name: "saw lead",
                recipe: node::Band::new(band::SAW_LEAD),
                pitch: Some(node::Band::PITCH),
            },
            strip(-6.0, Some(-10.0)),
        )
        .seat(
            PadPlayer {
                role: Role::Pad,
                name: "pad",
                setting: pad::AIR_PADS.pad,
            },
            strip(-10.0, Some(-8.0)),
        )
        .seat(
            ListedPlayer {
                role: Role::Colour,
                name: "glockenspiel",
                recipe: node::Bars::new(node::struck::GLOCKENSPIEL),
                pitch: Some(node::Bars::PITCH),
            },
            strip(-9.0, Some(-10.0)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::measure::render;
    use crate::pattern::tower::Arrangement;
    use std::time::Instant;

    fn verify_breakcore_cross(label: &str, arr: &Arrangement, seed: u64) {
        let band = breakcore_chopped(seed);
        let (score, reports) = band.perform(arr).unwrap();

        // 100% drum stroke accounting.
        let drum_idx = arr
            .tracks
            .iter()
            .position(|t| t.role == Role::Drums)
            .expect("arrangement has drums");
        assert_eq!(reports[drum_idx].given, arr.tracks[drum_idx].music.count());
        assert!(
            reports[drum_idx].missed.is_empty(),
            "{label}: unexpected missed drum strokes: {:?}",
            reports[drum_idx].missed
        );

        // Locate the generated Part::Tape and verify Hard vs Open/Quiet edit contrast.
        let tape = score
            .parts()
            .iter()
            .find_map(|(_, p)| match p {
                Part::Tape { tape, .. } => Some(tape.as_ref()),
                _ => None,
            })
            .expect("band must emit Part::Tape for drums");

        let mut hard_edits = 0usize;
        let mut quiet_edits = 0usize;
        for phrase in &tape.phrases {
            if let Some(sec) = arr.plan.sections.iter().find(|s| s.span.holds(phrase.at)) {
                let count: usize = phrase.plays.iter().map(|p| p.edits.len()).sum();
                match sec.role {
                    SectionRole::Hard => hard_edits += count,
                    SectionRole::Open | SectionRole::Quiet => quiet_edits += count,
                    _ => {}
                }
            }
        }
        assert!(
            hard_edits > 0,
            "{label}: Hard sections must have non-empty tape chop edits"
        );
        assert_eq!(
            quiet_edits, 0,
            "{label}: Open/Quiet sections must stay clean (got {quiet_edits} edits)"
        );

        // Lower & render: finite, audible, < 1.0 s/s, same-run deterministic.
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
        assert!(peak > 1e-3, "{label}: audio silent");
        assert!(cpu < 1.0, "{label}: render too slow ({cpu:.3} s/s)");

        let again = render(&score, 0.0).unwrap();
        assert!(
            audio
                .iter()
                .zip(&again)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "{label}: not same-run deterministic"
        );

        let lufs = dsp::measure::loudness(&audio, crate::pattern::lower::RATE as f32);
        eprintln!(
            "{label}: phrases={}, hard_edits={hard_edits}, quiet_edits={quiet_edits}, duration={secs:.1}s, lufs={lufs:.1}, peak={peak:.3}, cpu={cpu:.3} s/s",
            tape.phrases.len()
        );
    }

    #[test]
    fn breakcore_thall_and_breakcore_trap_chop_and_render() {
        let thall_arr = crate::pattern::tests::audit::thall_page(1);
        verify_breakcore_cross("breakcore thall", &thall_arr, 11);

        let trap_arr = crate::pattern::tests::audit::trap_page(1);
        verify_breakcore_cross("breakcore trap", &trap_arr, 23);
    }
}
