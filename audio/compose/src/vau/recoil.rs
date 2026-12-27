//! Adaptive excitable performance: a three-timescale neuromotor law governing
//! timing, force, timbre, and stroke choice over a song.
//!
//! Each performer carries a small continuous state `(v, w, u)`:
//! - `v`: fast motor excitability / attention (relaxes toward tonic arousal `mu`
//!   set by section `heat`, charged by score accents, positive quadratic
//!   feedback, and an optional cue stream's alpha-synapse kernel).
//! - `w`: fast refractory recoil (spikes on peak firing and decays over a beat,
//!   carving a post-burst shadow of omitted breaths, soft dark ghosts, and
//!   laid-back microtiming).
//! - `u`: slow phrase-scale satiation (accumulates across bursts and decays
//!   over multiple bars, alternating fresh ratchet bursts with resonant
//!   open-hat lifts so phrasing breathes across bars without locking into a
//!   short cycle).

use super::music::{Event, Music, What};
use crate::pattern::time::{Q, Refused};
use std::collections::BTreeMap;
use synth::instruments::node::Drum;

/// Fast excitability decay constant (sixteenths).
const TAU_V: f64 = 3.2;
/// Alpha-synapse cue rebound peak time (sixteenths after a cue onset).
const TAU_S: f64 = 1.5;
/// What brings its hats back to the loudness of the written ones.
const AS_WRITTEN: f32 = 0.7;
/// Cue influence horizon (sixteenths).
const CUE_HORIZON: f64 = 8.0;

/// The performer's three-timescale dynamical state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub v: f64,
    pub w: f64,
    pub u: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            v: 0.35,
            w: 0.0,
            u: 0.0,
        }
    }
}

/// Song-level temperament and local arousal driving the performer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Sensitivity to score accents, cue drive, and self-excitation (`0.2..=2.5`).
    pub gain: f64,
    /// Recovery timescale multiplier in beats (`0.2..=3.0`).
    pub rest: f64,
    /// Ambient section heat (`0.0..=1.0`), setting tonic arousal `mu`.
    pub heat: f64,
}

/// What the excitable hand decides to do with an incoming onset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    /// Deep refractory trough: omit non-anchor stroke (a breath).
    Drop,
    /// Recovering shadow: soft, dark, laid-back ghost stroke.
    Ghost,
    /// Ordinary stroke shaped continuously by `(v, w, u)`.
    Normal,
    /// Peak release while phrase-satiated: bright open-hat lift or accent.
    Open,
    /// Peak release while wrist-fresh: multi-stroke ratchet burst (`2..=4`).
    Burst(u8),
}

/// Output of one onset step of the excitable performer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepOut {
    pub next: State,
    pub kind: Response,
    /// Effective readiness `v_k - 0.85 * w_m` before reset.
    pub readiness: f64,
    /// Velocity multiplier `0.24..=1.0` applied to written velocity.
    pub vel_scale: f64,
    /// Microtiming offset in sixteenths (`-0.10..=0.25`; negative = eager push,
    /// positive = laid-back drag).
    pub micro_six: f64,
    /// Head-tension tuning shift in semitones (`-2.0..=1.6`).
    pub tune_delta: f32,
    /// Additional lowpass darkening (`0.0..=0.42`) during refractory recovery.
    pub dark_delta: f32,
}

/// Cue drive at time `t` (in sixteenths) from sorted cue onsets `(time_six, vel)`:
/// instantaneous inhibitory ducking at coincidence (`d == 0`) followed by a
/// delayed alpha-synapse rebound peaking `TAU_S` sixteenths later.
pub fn cue_drive(cues: &[(f64, f64)], t: f64) -> f64 {
    // (Only those within the horizon, found by halving: the cues are sorted.)
    let from = cues.partition_point(|c| t - c.0 > CUE_HORIZON);
    let to = cues.partition_point(|c| t - c.0 >= -1e-6);
    let mut drive = 0.0;
    for &(tc, ac) in cues.get(from..to).unwrap_or_default() {
        let d = t - tc;
        if d < 1e-6 {
            drive -= 0.30 * ac;
        } else {
            let ratio = d / TAU_S;
            drive += ac * ratio * (1.0 - ratio).exp();
        }
    }
    drive.clamp(-0.45, 1.20)
}

/// Advance the three-timescale excitable performer by one onset separated by
/// `dt_sixteenths` from the previous onset.
pub fn step(state: State, dt_sixteenths: f64, written_vel: f64, i_cue: f64, p: Params) -> StepOut {
    let dt = dt_sixteenths.max(0.0);
    let gain = p.gain.clamp(0.2, 2.5);
    let rest = p.rest.clamp(0.2, 3.0);
    let heat = p.heat.clamp(0.0, 1.0);
    let mu = 0.18 + 0.56 * heat;
    let tau_w = 1.75 * rest;
    let tau_u = 28.0 * rest;

    let v_m = mu + (state.v - mu) * (-dt / TAU_V).exp();
    let w_m = state.w * (-dt / tau_w).exp();
    let u_m = state.u * (-dt / tau_u).exp();

    let a_k = written_vel.clamp(0.05, 1.0);
    let dv = gain * (0.18 * a_k + 0.36 * i_cue + 0.25 * v_m * v_m) - 0.22 * w_m - 0.14 * u_m;
    let v_k = (v_m + dv).clamp(0.0, 2.2);
    let e_k = v_k - 0.85 * w_m;
    let fire_th = 1.14 + 0.24 * u_m;

    let (kind, next) = if e_k < 0.24 {
        (
            Response::Drop,
            State {
                v: v_k,
                w: w_m,
                u: u_m,
            },
        )
    } else if e_k < 0.58 {
        (
            Response::Ghost,
            State {
                v: v_k,
                w: w_m + 0.03,
                u: u_m,
            },
        )
    } else if e_k < fire_th {
        (
            Response::Normal,
            State {
                v: v_k,
                w: w_m + 0.06,
                u: u_m,
            },
        )
    } else if u_m < 0.44 {
        let over = e_k - fire_th;
        let m: u8 = if over < 0.16 {
            2
        } else if over < 0.36 {
            3
        } else {
            4
        };
        (
            Response::Burst(m),
            State {
                v: 0.22,
                w: w_m + 0.62 + 0.14 * f64::from(m),
                u: u_m + 0.24 + 0.08 * f64::from(m),
            },
        )
    } else {
        (
            Response::Open,
            State {
                v: 0.30,
                w: w_m + 0.48,
                u: u_m + 0.03,
            },
        )
    };

    let scale = ((e_k - 0.18) / 1.00).clamp(0.0, 1.0);
    let vel_scale = 0.24 + 0.76 * scale;
    let micro_six = (0.24 * w_m + 0.05 * u_m - 0.09 * (v_k - mu)).clamp(-0.10, 0.25);
    let tune_delta = (1.6 * (v_k - 0.70) - 1.3 * w_m).clamp(-2.0, 1.6) as f32;
    let dark_delta = match kind {
        Response::Burst(_) | Response::Open => 0.0,
        _ => (0.42 * (w_m - 0.12).clamp(0.0, 1.0)) as f32,
    };

    StepOut {
        next,
        kind,
        readiness: e_k,
        vel_scale,
        micro_six,
        tune_delta,
        dark_delta,
    }
}

/// Extract sorted cue onset times (in sixteenths) and normalized velocities.
fn cue_onsets(cue: &Music, lean: f64) -> Vec<(f64, f64)> {
    let mut by_at: BTreeMap<Q, f64> = BTreeMap::new();
    for e in &cue.events {
        let vel = match e.what {
            What::Hit { vel, .. } | What::Note { vel, .. } => f64::from(vel),
            _ => continue,
        };
        let norm = (vel / lean).clamp(0.1, 1.0);
        by_at
            .entry(e.at)
            .and_modify(|v| *v = v.max(norm))
            .or_insert(norm);
    }
    by_at
        .into_iter()
        .map(|(at, v)| (at.to_f64() * 16.0, v))
        .collect()
}

/// Perform `music` through the adaptive excitable law, optionally listening to
/// `cue`. Events stay inside `[0, music.len)` and `music.told` is preserved.
pub fn perform(music: &Music, cue: &Music, p: Params) -> Result<Music, Refused> {
    if music.len.0 <= Q::ZERO || music.events.is_empty() {
        return Ok(music.clone());
    }
    let lean = 0.62 + 0.42 * p.heat.clamp(0.0, 1.0);
    let cues = cue_onsets(cue, lean);
    let mut out = Music::rest(music.len.0);
    out.told.clone_from(&music.told);

    let mut groups: BTreeMap<Q, Vec<Event>> = BTreeMap::new();
    for e in &music.events {
        match e.what {
            What::Hit { .. } | What::Note { .. } => {
                groups.entry(e.at).or_default().push(e.clone());
            }
            _ => out.events.push(e.clone()),
        }
    }

    let eps = Q::ratio::<1, 2048>();
    let latest = music.len.0.minus(eps).unwrap_or(Q::ZERO).max(Q::ZERO);
    let mut state = State::default();
    let mut prev_t: Option<f64> = None;

    for (at, group) in groups {
        let t_six = at.to_f64() * 16.0;
        let dt = prev_t.map_or(0.0, |prev| (t_six - prev).max(0.0));
        prev_t = Some(t_six);

        let max_vel = group
            .iter()
            .filter_map(|e| match e.what {
                What::Hit { vel, .. } | What::Note { vel, .. } => Some(f64::from(vel)),
                _ => None,
            })
            .fold(0.5_f64, f64::max);
        let written_vel = (max_vel / lean).clamp(0.05, 1.0);
        let i_cue = cue_drive(&cues, t_six);
        let s = step(state, dt, written_vel, i_cue, p);
        state = s.next;

        let shift_ticks = (s.micro_six * 128.0).round() as i64;
        let shift = Q::bars(shift_ticks).over(Q::bars(2048))?;
        let placed_at = at.plus(shift)?.clamp(Q::ZERO, latest);

        for ev in group {
            emit_event(&mut out, ev, placed_at, music.len.0, lean as f32, s)?;
        }
    }

    // (Its bursts and lifts add up: it is as loud as what was written.)
    for e in &mut out.events {
        if let What::Hit { drum, vel, .. } = &mut e.what
            && !matches!(drum, Drum::Kick | Drum::Snare | Drum::Clap)
        {
            *vel *= AS_WRITTEN;
        }
    }
    out.events.sort_by_key(|e| e.at);
    Ok(out)
}

fn emit_event(
    out: &mut Music,
    ev: Event,
    placed_at: Q,
    total_len: Q,
    lean: f32,
    s: StepOut,
) -> Result<(), Refused> {
    let scale = s.vel_scale as f32;
    match ev.what {
        What::Hit {
            drum,
            vel,
            tune,
            mut air,
        } => {
            let anchor = matches!(drum, Drum::Kick | Drum::Snare | Drum::Clap);
            match s.kind {
                Response::Drop if !anchor && vel < 0.92 * lean => {}
                Response::Drop | Response::Ghost => {
                    let piece = if drum == Drum::Snare && vel < 0.88 * lean {
                        Drum::Ghost
                    } else if drum == Drum::OpenHat {
                        Drum::Hat
                    } else {
                        drum
                    };
                    let floor = if anchor { 0.62 * vel } else { 0.06 };
                    air.dark = (air.dark + s.dark_delta).clamp(0.0, 0.85);
                    out.events.push(Event {
                        at: placed_at,
                        what: What::Hit {
                            drum: piece,
                            vel: (vel * scale).max(floor).clamp(0.06, 1.0),
                            tune: tune + s.tune_delta,
                            air,
                        },
                        ..ev
                    });
                }
                Response::Normal => {
                    air.dark = (air.dark + s.dark_delta).clamp(0.0, 0.85);
                    out.events.push(Event {
                        at: placed_at,
                        what: What::Hit {
                            drum,
                            vel: (vel * scale).clamp(0.08, 1.0),
                            tune: tune + s.tune_delta,
                            air,
                        },
                        ..ev
                    });
                }
                Response::Open => {
                    let piece = if drum == Drum::Hat {
                        Drum::OpenHat
                    } else {
                        drum
                    };
                    air.dark = (air.dark * 0.5).clamp(0.0, 0.85);
                    out.events.push(Event {
                        at: placed_at,
                        what: What::Hit {
                            drum: piece,
                            vel: (vel * 1.12).clamp(0.08, 1.0),
                            tune: tune + s.tune_delta + 0.6,
                            air,
                        },
                        ..ev
                    });
                }
                Response::Burst(m) => {
                    air.dark = (air.dark * 0.4).clamp(0.0, 0.85);
                    if drum == Drum::Kick {
                        out.events.push(Event {
                            at: placed_at,
                            what: What::Hit {
                                drum,
                                vel: (vel * 1.08).clamp(0.08, 1.0),
                                tune: tune + s.tune_delta * 0.5,
                                air,
                            },
                            ..ev.clone()
                        });
                        let pickup = placed_at.plus(Q::ratio::<1, 32>())?;
                        if pickup < total_len {
                            out.events.push(Event {
                                at: pickup,
                                len: Q::ratio::<1, 32>(),
                                what: What::Hit {
                                    drum,
                                    vel: (vel * 0.52).clamp(0.08, 1.0),
                                    tune: tune - 0.5,
                                    air,
                                },
                                ..ev
                            });
                        }
                    } else if matches!(drum, Drum::Snare | Drum::Clap) {
                        out.events.push(Event {
                            at: placed_at,
                            what: What::Hit {
                                drum,
                                vel: (vel * 1.08).clamp(0.08, 1.0),
                                tune: tune + s.tune_delta * 0.6,
                                air,
                            },
                            ..ev.clone()
                        });
                        let drag = placed_at.plus(Q::ratio::<1, 32>())?;
                        if drag < total_len {
                            out.events.push(Event {
                                at: drag,
                                len: Q::ratio::<1, 32>(),
                                what: What::Hit {
                                    drum: Drum::Ghost,
                                    vel: (vel * 0.42).clamp(0.08, 1.0),
                                    tune: tune - 1.2,
                                    air,
                                },
                                ..ev
                            });
                        }
                    } else {
                        let sub_len = Q::sixteenths(1).over(Q::bars(i64::from(m)))?;
                        for j in 0..m {
                            let sub_at = placed_at.plus(sub_len.times(i64::from(j))?)?;
                            if sub_at >= total_len {
                                break;
                            }
                            let contour = if j == 0 {
                                0.96
                            } else if j + 1 == m && m >= 3 {
                                0.88
                            } else {
                                (0.82 - 0.12 * f32::from(j.saturating_sub(1))).max(0.45)
                            };
                            out.events.push(Event {
                                at: sub_at,
                                len: sub_len,
                                what: What::Hit {
                                    drum,
                                    vel: (vel * contour * 1.08).clamp(0.08, 1.0),
                                    tune: tune + s.tune_delta - 0.65 * f32::from(j),
                                    air,
                                },
                                ..ev.clone()
                            });
                        }
                    }
                }
            }
        }
        What::Note {
            pitch,
            vel,
            joined,
            short,
            accent,
            bend,
            mut air,
            marks,
        } => {
            let max_len = total_len.minus(placed_at)?;
            if max_len <= Q::ZERO {
                return Ok(());
            }
            let len = ev.len.min(max_len);
            match s.kind {
                Response::Drop if ev.len <= Q::sixteenths(2) => {}
                Response::Drop | Response::Ghost => {
                    air.dark = (air.dark + s.dark_delta).clamp(0.0, 0.85);
                    out.events.push(Event {
                        at: placed_at,
                        len,
                        what: What::Note {
                            pitch,
                            vel: (vel * (0.38 + 0.62 * scale)).clamp(0.08, 1.0),
                            joined,
                            short: short || ev.len <= Q::sixteenths(4),
                            accent: false,
                            bend,
                            air,
                            marks,
                        },
                        ..ev
                    });
                }
                Response::Normal => {
                    air.dark = (air.dark + s.dark_delta).clamp(0.0, 0.85);
                    out.events.push(Event {
                        at: placed_at,
                        len,
                        what: What::Note {
                            pitch,
                            vel: (vel * (0.38 + 0.62 * scale)).clamp(0.08, 1.0),
                            joined,
                            short,
                            accent,
                            bend,
                            air,
                            marks,
                        },
                        ..ev
                    });
                }
                Response::Open | Response::Burst(_) => {
                    air.dark = (air.dark * 0.5).clamp(0.0, 0.85);
                    out.events.push(Event {
                        at: placed_at,
                        len,
                        what: What::Note {
                            pitch,
                            vel: (vel * 1.12).clamp(0.08, 1.0),
                            joined,
                            short: false,
                            accent: true,
                            bend,
                            air,
                            marks,
                        },
                        ..ev
                    });
                }
            }
        }
        _ => out.events.push(ev),
    }
    Ok(())
}
