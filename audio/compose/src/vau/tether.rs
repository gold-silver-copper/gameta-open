//! Coupled picking hands: three string players (`guitars`, `wall`, `bass`)
//! tethered in frustrated Sakaguchi phase, driven by wrist fatigue and pulsed
//! Adler locking to the drums.
//!
//! Each hand carries two continuous state variables `(theta, fatigue)`:
//! - `theta` (radians, mod 2pi): phase of the hand's picking cycle. Near `0`
//!   (`cos(theta) = +1`) the hand locks to the drums, opens up into ringing
//!   tremolo/downstrokes, and digs in; near `pi` (`cos(theta) = -1`) it tires,
//!   muting short strokes and easing into softer upstrokes to recover; on
//!   `sin(theta) > 0` it drags behind the drums before snapping back to lock.
//! - `fatigue` (`0..=1`): wrist load that builds on rapid picking strokes
//!   (faster when digging in) and decays exponentially across rests and gaps.
//!
//! Frustrated phase coupling (`alpha = pi` between `guitars` and `wall`,
//! `±2pi/3` with `bass`) makes the in-phase state ("both guitars as one") an
//! unstable repeller while keeping `guitars` and `wall` symmetric so they take
//! equal turns. Each song's `(coupling, lock)` sets both coupling/swell speed
//! and pulsed Adler drum-locking strength.

use super::music::{Music, What};
use crate::pattern::time::{Q, Refused};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use synth::instruments::node::Drum;

/// Symmetric base wrist drift (rad/beat): equal for both guitars, slower bass.
const W_BASE: [f64; 3] = [0.11, 0.11, 0.07];
/// Fatigue-to-drift slope (rad/beat).
const BETA: f64 = 0.62;
/// Exponential wrist fatigue recovery constant (beats).
const TAU_F: f64 = 4.5;
/// Wrist fatigue added per full-velocity stroke.
const ETA: f64 = 0.06;
/// Maximum RK2 sub-step (beats).
const MAX_DT: f64 = 0.25;
/// Coupling phase lag between guitars and bass (2pi / 3).
const THIRD_TURN: f64 = TAU / 3.0;
/// Guitar-to-bass coupling weight relative to guitar-to-wall coupling.
const BASS_WEIGHT: f64 = 0.45;
/// Hand names in order `[guitars, wall, bass]`.
const HANDS: [&str; 3] = ["guitars", "wall", "bass"];
/// Default guitar `touch` sensitivities (dB over vel 0..1) if unknown.
pub const DEFAULT_TOUCHES: [f64; 3] = [60.0, 90.0, 40.0];

/// Song-level parameters of the coupled picking-hand law.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Frustrated phase coupling and wrist-cycle tension (`0.2..=2.0`).
    pub coupling: f64,
    /// Pulsed Adler drum-locking strength (`0..=1.5`).
    pub lock: f64,
}

/// Six-variable continuous state of the three coupled picking hands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub theta: [f64; 3],
    pub fatigue: [f64; 3],
}

/// Continuous post-amp gain (dB) and warmth (`dark`, `0..=0.85`) rides for
/// the three tethered hands `[guitars, wall, bass]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StripRides {
    /// `(time_bars, gain_db, dark)` points for each hand.
    pub hands: [Vec<(Q, f32, f32)>; 3],
}

impl StripRides {
    /// Rides for player `name`, if it is one of the tethered hands.
    pub fn for_part(&self, name: &str) -> Option<&[(Q, f32, f32)]> {
        let idx = hand_of(Some(name))?;
        self.hands.get(idx).map(Vec::as_slice)
    }
}

/// Wrap an angle into `[0, 2pi)`.
fn wrap(x: f64) -> f64 {
    x.rem_euclid(TAU)
}

/// Phase velocity `d(theta)/dt` (rad/beat) of the three frustrated oscillators.
/// `coupling` scales both frustrated repulsion and natural wrist-cycle speed so
/// different songs swell at their own rates.
pub fn deriv(theta: [f64; 3], fatigue: [f64; 3], coupling: f64) -> [f64; 3] {
    let [t0, t1, t2] = theta;
    let [f0, f1, f2] = fatigue;
    let kp = coupling.clamp(0.0, 2.0);
    let kb = BASS_WEIGHT * kp;
    let speed = 0.58 + 0.72 * kp;
    let w0 = speed * (W_BASE[0] + BETA * f0.clamp(0.0, 1.0));
    let w1 = speed * (W_BASE[1] + BETA * f1.clamp(0.0, 1.0));
    let w2 = speed * (W_BASE[2] + BETA * f2.clamp(0.0, 1.0));
    [
        w0 + kp * (t1 - t0 - PI).sin() + kb * (t2 - t0 - THIRD_TURN).sin(),
        w1 + kp * (t0 - t1 - PI).sin() + kb * (t2 - t1 + THIRD_TURN).sin(),
        w2 + kb * (t0 - t2 + THIRD_TURN).sin() + kb * (t1 - t2 - THIRD_TURN).sin(),
    ]
}

/// Advance the continuous phase and fatigue state by `dt_beats` beats using
/// sub-stepped midpoint (RK2) integration and exact exponential fatigue decay.
pub fn advance(mut state: State, dt_beats: f64, coupling: f64) -> State {
    let total = dt_beats.max(0.0);
    if total <= 1e-12 {
        return state;
    }
    let steps = (total / MAX_DT).ceil().max(1.0) as usize;
    let h = total / steps as f64;
    let decay = (-h / TAU_F).exp();
    let half_decay = (-0.5 * h / TAU_F).exp();
    for _ in 0..steps {
        let k1 = deriv(state.theta, state.fatigue, coupling);
        let mid_th = [
            state.theta[0] + 0.5 * h * k1[0],
            state.theta[1] + 0.5 * h * k1[1],
            state.theta[2] + 0.5 * h * k1[2],
        ];
        let mid_f = [
            state.fatigue[0] * half_decay,
            state.fatigue[1] * half_decay,
            state.fatigue[2] * half_decay,
        ];
        let k2 = deriv(mid_th, mid_f, coupling);
        state.theta = [
            wrap(state.theta[0] + h * k2[0]),
            wrap(state.theta[1] + h * k2[1]),
            wrap(state.theta[2] + h * k2[2]),
        ];
        state.fatigue = [
            state.fatigue[0] * decay,
            state.fatigue[1] * decay,
            state.fatigue[2] * decay,
        ];
    }
    state
}

/// Apply one pulsed Adler locking impulse from a drum hit of strength `v_d`.
/// Fresh hands lock more strongly; fatigued hands slip past the saddle-node.
pub fn drum_lock(mut state: State, v_d: f64, lock: f64) -> State {
    let kd = lock.clamp(0.0, 1.5);
    let v = v_d.clamp(0.0, 1.0);
    let mult = [1.0, 1.0, 1.2];
    let [t0, t1, t2] = state.theta;
    let [f0, f1, f2] = state.fatigue;
    let kick = |t: f64, f: f64, m: f64| wrap(t - kd * m * v * (1.0 - 0.55 * f) * t.sin());
    state.theta = [
        kick(t0, f0, mult[0]),
        kick(t1, f1, mult[1]),
        kick(t2, f2, mult[2]),
    ];
    state
}

/// Accumulate wrist fatigue from one picking stroke of `hand` (`0..=2`).
/// Digging in while surging forward (`cos(theta) > 0`) tires the wrist faster.
pub fn strike(mut state: State, hand: usize, vel: f64) -> State {
    if let (Some(&th), Some(f)) = (state.theta.get(hand), state.fatigue.get_mut(hand)) {
        let effort = (1.0 + 0.8 * th.cos()) / 1.8;
        *f = (*f + ETA * vel.clamp(0.05, 1.0) * effort).clamp(0.0, 1.0);
    }
    state
}

/// Hand index (`0 = guitars`, `1 = wall`, `2 = bass`) if `part` is one of them.
pub fn hand_of(part: Option<&str>) -> Option<usize> {
    let name = part?;
    HANDS.iter().position(|&h| h == name)
}

/// Drum impulse weight of a kit piece.
fn drum_weight(d: Drum) -> f64 {
    match d {
        Drum::Kick | Drum::Snare => 1.0,
        Drum::Ghost | Drum::HighTom | Drum::MidTom | Drum::FloorTom | Drum::Timpani => 0.45,
        _ => 0.30,
    }
}

/// Modest, symmetric, zero-bias post-amp gain ride (dB) and warm bridge-damping
/// lowpass (`dark`, 0..0.65) for hand `h` at phase `th`, fatigue `fat`, and
/// section `depth`.
fn post_amp(h: usize, th: f64, fat: f64, depth: f64) -> (f32, f32) {
    let swell = th.cos();
    let fg = 0.5 * (1.0 + swell);
    if h == 2 {
        // Bass: unity gain ride and very gentle top rounding keep every bar within < 1 dB.
        let dark = (depth * 0.14 * (1.0 - fg)).clamp(0.0, 0.16) as f32;
        (0.0, dark)
    } else {
        // Guitars (L) & Wall (R): symmetric +-1.3 dB breath centered at +0.9 dB
        // (offsetting the warm-filter rolloff so both guitars stay within +-0.5 dB mean
        // and >= -3.5 dB worst bar; >75% of the full-mix change comes from playing).
        let gain_db = depth * (0.9 + 1.3 * swell);
        // Warm tone sweep (0.25 ~ 6.7 kHz open down to 0.59 ~ 1.8 kHz tired/muted):
        // strong mid/upper-mid tone shift without burying broadband RMS or raising >5 kHz.
        let dark = (depth * (0.25 + 0.31 * (1.0 - fg) + 0.03 * fat)).clamp(0.0, 0.59) as f32;
        (gain_db as f32, dark)
    }
}

/// One onset group (all simultaneous notes of a chord played by one hand).
struct Group {
    at: Q,
    indices: Vec<usize>,
    max_vel: f64,
    next_at: Option<Q>,
}

/// Perform `guitars`, `wall`, and `bass` in `music` through the coupled
/// picking-hand law, returning continuous per-beat post-amp strip rides.
pub fn perform(
    music: &mut Music,
    params: Params,
    touches: [f64; 3],
) -> Result<StripRides, Refused> {
    let mut sections: Vec<(Q, Q, f64)> = Vec::new();
    let mut hushes: Vec<(Q, Q)> = Vec::new();
    let mut drums: BTreeMap<Q, f64> = BTreeMap::new();
    let mut hand_maps: [BTreeMap<Q, Vec<usize>>; 3] =
        [BTreeMap::new(), BTreeMap::new(), BTreeMap::new()];

    for (idx, ev) in music.events.iter().enumerate() {
        match &ev.what {
            What::Section { heat, .. } => {
                sections.push((ev.at, ev.at.plus(ev.len)?, f64::from(*heat)));
            }
            What::Stands(_) => {}
            What::Hush => {
                hushes.push((ev.at, ev.at.plus(ev.len)?));
            }
            What::Hit { drum, vel, .. } => {
                let s = drum_weight(*drum) * f64::from(*vel);
                let entry = drums.entry(ev.at).or_insert(0.0);
                if s > *entry {
                    *entry = s;
                }
            }
            What::Note { .. } => {
                if let Some(h) = hand_of(ev.part.as_deref())
                    && let Some(map) = hand_maps.get_mut(h)
                {
                    map.entry(ev.at).or_default().push(idx);
                }
            }
            What::Read(_)
            | What::Sweep { .. }
            | What::Sway { .. }
            | What::Turn { .. }
            | What::Out(_)
            | What::Over(..)
            | What::Joins(_) => {}
        }
    }

    if hand_maps.iter().all(BTreeMap::is_empty) {
        return Ok(StripRides::default());
    }

    let mut groups: [Vec<Group>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut timeline: BTreeMap<Q, bool> = BTreeMap::new();
    for &t in drums.keys() {
        timeline.insert(t, false);
    }
    for (h, map) in hand_maps.into_iter().enumerate() {
        let entries: Vec<(Q, Vec<usize>)> = map.into_iter().collect();
        for (k, (at, indices)) in entries.iter().enumerate() {
            timeline.insert(*at, false);
            let max_vel = indices
                .iter()
                .filter_map(|&idx| match music.events.get(idx)?.what {
                    What::Note { vel, .. } => Some(f64::from(vel)),
                    _ => None,
                })
                .fold(0.0_f64, f64::max);
            let next_at = entries.get(k + 1).map(|(nt, _)| *nt);
            if let Some(dst) = groups.get_mut(h) {
                dst.push(Group {
                    at: *at,
                    indices: indices.clone(),
                    max_vel,
                    next_at,
                });
            }
        }
    }

    let beat = Q::ratio::<1, 4>();
    let total_beats = (music.len.0.to_f64() * 4.0).ceil().max(0.0) as i64;
    for k in 0..=total_beats {
        let t = beat.times(k)?;
        if t <= music.len.0 {
            timeline.insert(t, true);
        }
    }

    let mut group_at: [BTreeMap<Q, usize>; 3] = [BTreeMap::new(), BTreeMap::new(), BTreeMap::new()];
    for (h, gs) in groups.iter().enumerate() {
        if let Some(m) = group_at.get_mut(h) {
            for (pos, g) in gs.iter().enumerate() {
                m.insert(g.at, pos);
            }
        }
    }

    let drum_vec: Vec<(f64, f64)> = drums.iter().map(|(t, &s)| (t.to_f64(), s)).collect();
    let nearest_drum = |bar_t: f64| -> f64 {
        let tol = 1.0 / 32.0 + 1e-6;
        let idx = drum_vec.partition_point(|&(dt, _)| dt < bar_t - tol);
        let mut best = 0.0_f64;
        for &(dt, s) in drum_vec.get(idx..).unwrap_or_default() {
            if dt > bar_t + tol {
                break;
            }
            if s > best {
                best = s;
            }
        }
        best
    };

    let section_at = |t: Q| -> (f64, Q) {
        for &(a, b, heat) in &sections {
            if t >= a && t < b {
                return (heat, b);
            }
        }
        (0.0, music.len.0)
    };

    let next_hush_from = |t: Q| -> Option<Q> {
        hushes
            .iter()
            .filter_map(|&(a, b)| {
                if t >= a && t < b {
                    Some(t)
                } else if a > t {
                    Some(a)
                } else {
                    None
                }
            })
            .min()
    };

    let tick = Q::ratio::<1, 192>();
    let fast_gap = Q::ratio::<1, 8>();
    // Only 16th-note rapid strokes (`<= 1/16`, already palm-muted in bare `pulse`) toggle
    // between open `Touch::Tremolo` and `Touch::Muted`; longer notes (`>= 2/16`) keep sustain.
    let short_span = Q::sixteenths(1);
    let mut state = State::default();
    let mut prev_t = Q::ZERO;
    let mut prev_hand_at: [Option<Q>; 3] = [None; 3];
    let mut alt_up: [bool; 3] = [false; 3];
    let mut ride_maps: [BTreeMap<Q, (f32, f32)>; 3] =
        [BTreeMap::new(), BTreeMap::new(), BTreeMap::new()];

    for (t, is_beat) in timeline {
        let dt_beats = (t.to_f64() - prev_t.to_f64()).max(0.0) * 4.0;
        state = advance(state, dt_beats, params.coupling);
        prev_t = t;

        if let Some(&v_d) = drums.get(&t) {
            state = drum_lock(state, v_d, params.lock);
        }

        let (heat, sec_end) = section_at(t);
        // Quiet/still/close sections (heat <= 0.38) stay untouched; hard sections get full depth.
        let depth = ((heat - 0.38) / 0.30).clamp(0.0, 1.0);

        if is_beat {
            for h in 0..3 {
                let th = state.theta.get(h).copied().unwrap_or(0.0);
                let fat = state.fatigue.get(h).copied().unwrap_or(0.0);
                let (gain_db, dark) = post_amp(h, th, fat, depth);
                if let Some(m) = ride_maps.get_mut(h) {
                    m.insert(t, (gain_db, dark));
                }
            }
        }

        let drum_hit = nearest_drum(t.to_f64());
        let hush_bound = next_hush_from(t);

        for h in 0..3 {
            let Some(&pos) = group_at.get(h).and_then(|m| m.get(&t)) else {
                continue;
            };
            let Some(group) = groups.get(h).and_then(|gs| gs.get(pos)) else {
                continue;
            };

            let is_fast = prev_hand_at
                .get(h)
                .and_then(|&p| p)
                .is_some_and(|p| t.minus(p).is_ok_and(|d| d <= fast_gap));
            if let Some(up) = alt_up.get_mut(h) {
                *up = if is_fast { !*up } else { false };
            }
            if let Some(slot) = prev_hand_at.get_mut(h) {
                *slot = Some(t);
            }
            let up = alt_up.get(h).copied().unwrap_or(false);

            let th = state.theta.get(h).copied().unwrap_or(0.0);
            let fat = state.fatigue.get(h).copied().unwrap_or(0.0);
            let swell = th.cos();
            let fg = 0.5 * (1.0 + swell);
            let slip = th.sin().max(0.0);
            let touch_norm =
                (60.0 / touches.get(h).copied().unwrap_or(60.0).max(30.0)).clamp(0.55, 1.0);

            // Microtiming drag during a phase slip (up to 6/192 bar on guitars, 2/192 on bass);
            // keep bar-1 downbeats of bass anchored so no bar loses its downbeat across an edge.
            let is_bar_downbeat = t.minus(Q::bars(t.floor())).is_ok_and(|r| r == Q::ZERO);
            let max_ticks = if h == 2 {
                if is_bar_downbeat { 0.0 } else { 2.0 }
            } else {
                6.0
            };
            let raw_ticks = (depth * slip * (0.40 + 0.60 * fat) * max_ticks).round() as i64;
            let lag = if raw_ticks > 0 {
                let want = tick.times(raw_ticks)?;
                let mut bound = sec_end;
                if let Some(na) = group.next_at {
                    bound = bound.min(na);
                }
                if let Some(hb) = hush_bound {
                    bound = bound.min(hb);
                }
                let room = bound.minus(t).unwrap_or(Q::ZERO);
                if room > tick {
                    want.min(room.minus(tick)?)
                } else {
                    Q::ZERO
                }
            } else {
                Q::ZERO
            };

            let up_f = if up { 1.0 } else { 0.0 };
            if h < 2 && is_fast && depth > 0.1 {
                let (base_g, base_d) = post_amp(h, th, fat, depth);
                let stroke_g =
                    (depth * fg * (0.35 * (drum_hit - 0.40) - 0.50 * (up_f - 0.5))) as f32;
                let stroke_d = (depth * fg * 0.06 * up_f) as f32;
                if let Some(m) = ride_maps.get_mut(h) {
                    m.insert(
                        t,
                        (
                            (base_g + stroke_g).clamp(-0.6, 2.5),
                            (base_d + stroke_d).clamp(0.0, 0.62),
                        ),
                    );
                }
            }

            for &idx in &group.indices {
                let Some(ev) = music.events.get_mut(idx) else {
                    continue;
                };
                if lag > Q::ZERO && ev.len > lag.plus(tick)? {
                    ev.at = ev.at.plus(lag)?;
                    ev.len = ev.len.minus(lag)?;
                }
                let is_short_note = ev.len <= short_span;
                let mut struck = false;
                // (Where it does nothing it does nothing at all.)
                if depth > 0.0
                    && let What::Note {
                        vel,
                        joined,
                        short,
                        accent,
                        air,
                        ..
                    } = &mut ev.what
                {
                    if h == 2 {
                        // Bass: preserve written sustain (`short`), soft ghosts, and downstroke
                        // weight so every bar stays < 1 dB while force and pocket follow the drums.
                        let dv = depth * (0.03 * swell + 0.02 * fg * (drum_hit - 0.75));
                        *vel = (f64::from(*vel) + dv).clamp(f64::from(*vel).min(0.10), 0.96) as f32;
                        let target_dark = (depth * 0.14 * (1.0 - fg)).clamp(0.0, 0.16) as f32;
                        air.dark = air.dark.max(target_dark).clamp(0.0, 0.85);
                        if depth >= 0.4 && !*short && fg > 0.65 && drum_hit >= 0.75 {
                            *accent = true;
                        }
                    } else {
                        // Guitars (L) & Wall (R): playing-first performance.
                        // Open ringing Touch::Tremolo on beat-aligned downstrokes during a surge
                        // crest (4/bar) so rapid picking shifts from open bloom to palm-muted chugs
                        // without pushing guitars' song mean above +0.5 dB.
                        let is_quarter = t.times(4).is_ok_and(|q| q.den() == 1);
                        let open_accent = depth >= 0.35
                            && is_short_note
                            && swell > 0.45
                            && !up
                            && is_quarter
                            && drum_hit >= 0.65;
                        let muted_short = depth >= 0.35 && is_short_note && swell < -0.15;
                        let dv = if open_accent {
                            depth * touch_norm * (-0.38 + 0.06 * swell)
                        } else if muted_short {
                            depth * touch_norm * (-0.06 + 0.03 * swell)
                        } else if !is_short_note {
                            // Sustained chords stay full-sustain downstrokes; picking force
                            // drives tone from crisp crunch to saturated roar.
                            depth * touch_norm * (0.16 * swell + 0.05 * fg * (drum_hit - 0.45))
                        } else {
                            depth
                                * touch_norm
                                * (0.10 * swell + 0.06 * fg * (drum_hit - 0.45)
                                    - 0.09 * (up_f - 0.5) * fg)
                        };
                        *vel = (f64::from(*vel) + dv).clamp(f64::from(*vel).min(0.15), 0.96) as f32;
                        let target_dark = (depth
                            * (0.25 + 0.31 * (1.0 - fg) + 0.03 * fat + 0.06 * up_f * fg))
                            .clamp(0.0, 0.62) as f32;
                        air.dark = air.dark.max(target_dark).clamp(0.0, 0.85);
                        air.room += (depth * (2.0 * (1.0 - fg) - 1.2 * fg)) as f32;
                        if depth >= 0.35 {
                            if is_short_note {
                                if open_accent {
                                    *accent = true;
                                    *joined = true;
                                    *short = false;
                                } else if muted_short {
                                    *short = true;
                                    *accent = false;
                                    struck = true;
                                } else if up && drum_hit < 0.5 {
                                    *joined = true;
                                    *accent = false;
                                    *short = false;
                                } else {
                                    *accent = true;
                                    struck = true;
                                    *short = false;
                                }
                            } else {
                                // Sustained chords keep full ring; accent when surging forward.
                                *short = false;
                                struck = true;
                                *accent = swell > 0.15;
                            }
                        }
                    }
                }
                if struck {
                    ev.what.struck();
                }
            }

            state = strike(state, h, group.max_vel);
        }
    }

    let mut rides = StripRides::default();
    for (h, m) in ride_maps.into_iter().enumerate() {
        if let Some(dst) = rides.hands.get_mut(h) {
            *dst = m.into_iter().map(|(t, (g, d))| (t, g, d)).collect();
        }
    }
    Ok(rides)
}

/// Trace the law's continuous `(cos(theta_0), cos(theta_1), cos(theta_2))`
/// sampled on each half-bar of `music` (for testing and analysis).
pub fn trace_half_bars(music: &Music, params: Params) -> Vec<[f64; 3]> {
    let mut drums: BTreeMap<Q, f64> = BTreeMap::new();
    let mut hand_vel: [BTreeMap<Q, f64>; 3] = [BTreeMap::new(), BTreeMap::new(), BTreeMap::new()];
    for ev in &music.events {
        match &ev.what {
            What::Hit { drum, vel, .. } => {
                let s = drum_weight(*drum) * f64::from(*vel);
                let entry = drums.entry(ev.at).or_insert(0.0);
                if s > *entry {
                    *entry = s;
                }
            }
            What::Note { vel, .. } => {
                if let Some(h) = hand_of(ev.part.as_deref())
                    && let Some(m) = hand_vel.get_mut(h)
                {
                    let entry = m.entry(ev.at).or_insert(0.0);
                    let v = f64::from(*vel);
                    if v > *entry {
                        *entry = v;
                    }
                }
            }
            _ => {}
        }
    }
    let total_half_bars = (music.len.0.to_f64() * 2.0).floor().max(0.0) as usize;
    let mut timeline: BTreeMap<Q, ()> = BTreeMap::new();
    for &t in drums.keys() {
        timeline.insert(t, ());
    }
    for m in &hand_vel {
        for &t in m.keys() {
            timeline.insert(t, ());
        }
    }
    let half = Q::ratio::<1, 2>();
    for k in 0..total_half_bars {
        if let Ok(t) = half.times(k as i64) {
            timeline.insert(t, ());
        }
    }
    let mut state = State::default();
    let mut prev_t = Q::ZERO;
    let mut out = vec![[0.0; 3]; total_half_bars];
    let mut counts = vec![0usize; total_half_bars];
    for t in timeline.into_keys() {
        let dt_beats = (t.to_f64() - prev_t.to_f64()).max(0.0) * 4.0;
        state = advance(state, dt_beats, params.coupling);
        prev_t = t;
        if let Some(&v_d) = drums.get(&t) {
            state = drum_lock(state, v_d, params.lock);
        }
        let hb = (t.to_f64() * 2.0).floor() as usize;
        if let (Some(acc), Some(cnt)) = (out.get_mut(hb), counts.get_mut(hb)) {
            acc[0] += state.theta[0].cos();
            acc[1] += state.theta[1].cos();
            acc[2] += state.theta[2].cos();
            *cnt += 1;
        }
        for (h, m) in hand_vel.iter().enumerate() {
            if let Some(&v) = m.get(&t) {
                state = strike(state, h, v);
            }
        }
    }
    for (acc, cnt) in out.iter_mut().zip(counts) {
        if cnt > 0 {
            let inv = 1.0 / cnt as f64;
            acc[0] *= inv;
            acc[1] *= inv;
            acc[2] *= inv;
        }
    }
    out
}
