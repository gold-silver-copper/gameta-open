//! Parsimonious Tonnetz voice-leading, inertial pedal bass, and melodic
//! attunement.
//!
//! A tiny initial state `(orbit, reach, wing, major)` unfolds into a whole
//! song's harmonic trajectory:
//! - Chords move only by the Neo-Riemannian involutions `P`, `L`, `R` acting
//!   directly on concrete voiced pitches `[root, third, fifth]`, so every
//!   chord change keeps two exact pitches frozen and shifts one voice by 1 or
//!   2 semitones.
//! - Locally, the triad revolves around a held pivot voice for `orbit` steps
//!   before breaking the pivot and transferring to the newly born voice.
//! - Globally, the walk expands to Tonnetz graph distance `reach` (crossing
//!   into chromatic mediants and hexatonic poles), reflects along a shortest
//!   non-backtracking geodesic back to the home tonic (unwinding pitch drift),
//!   and launches each new excursion along the next of the 6 tonic wings.
//! - An inertial bass holds its pitch across chord changes while its pitch
//!   class remains inside the moving triad (creating emergent inversions) and
//!   drops to the new root only when ejected.
//! - Any melody passed through `attune` keeps its rhythm and contour while
//!   its strong notes project onto the live triad (<= 2 semitones) and its
//!   passing notes project onto the live triad's nearest local mode (<= 1).

use crate::pattern::tower::Scale;

/// One of the three Neo-Riemannian parsimonious involutions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    P,
    L,
    R,
}

impl Op {
    pub const ALL: [Op; 3] = [Op::P, Op::L, Op::R];

    const fn index(self) -> usize {
        match self {
            Op::P => 0,
            Op::L => 1,
            Op::R => 2,
        }
    }

    /// Semitones moved by the single changing voice.
    pub const fn cost(self) -> i32 {
        match self {
            Op::P | Op::L => 1,
            Op::R => 2,
        }
    }
}

/// A consonant triad voiced in concrete semitones relative to tonic (`0` at
/// `world.octave`): `[root, third, fifth]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Triad {
    pub pitches: [i32; 3],
    pub major: bool,
}

impl Triad {
    pub const fn home(major: bool) -> Self {
        Self {
            pitches: if major { [0, 4, 7] } else { [0, 3, 7] },
            major,
        }
    }

    pub const fn root_pc(self) -> u8 {
        self.pitches[0].rem_euclid(12) as u8
    }

    pub const fn vertex(self) -> usize {
        (self.root_pc() as usize) * 2 + if self.major { 1 } else { 0 }
    }

    /// Pitch-class bitmask of the triad's three notes.
    pub const fn mask(self) -> u16 {
        let [a, b, c] = self.pitches;
        (1u16 << a.rem_euclid(12)) | (1u16 << b.rem_euclid(12)) | (1u16 << c.rem_euclid(12))
    }

    pub const fn contains_pc(self, pc: i32) -> bool {
        (self.mask() & (1u16 << pc.rem_euclid(12))) != 0
    }

    pub const fn sum(self) -> i32 {
        let [a, b, c] = self.pitches;
        a + b + c
    }

    /// Exact pitch-space involution: two voices remain identical, one shifts
    /// by 1 (`P`, `L`) or 2 (`R`) semitones.
    pub const fn apply(self, op: Op) -> Self {
        let [r, t, f] = self.pitches;
        if self.major {
            match op {
                Op::P => Self {
                    pitches: [r, t - 1, f],
                    major: false,
                },
                Op::L => Self {
                    pitches: [t, f, r - 1],
                    major: false,
                },
                Op::R => Self {
                    pitches: [f + 2, r, t],
                    major: false,
                },
            }
        } else {
            match op {
                Op::P => Self {
                    pitches: [r, t + 1, f],
                    major: true,
                },
                Op::L => Self {
                    pitches: [f + 1, r, t],
                    major: true,
                },
                Op::R => Self {
                    pitches: [t, f, r - 2],
                    major: true,
                },
            }
        }
    }

    /// The pitch newly created by applying `op` to `self`.
    pub const fn moved_to(self, op: Op) -> i32 {
        let next = self.apply(op);
        let [r, t, f] = next.pitches;
        if self.major {
            match op {
                Op::P => t,
                Op::L => f,
                Op::R => r,
            }
        } else {
            match op {
                Op::P => t,
                Op::L => r,
                Op::R => f,
            }
        }
    }

    /// The unique operation that breaks (moves) `pitch` if `pitch` is in the triad.
    pub const fn escape_op(self, pitch: i32) -> Option<Op> {
        let [r, t, f] = self.pitches;
        if pitch == t {
            Some(Op::P)
        } else if pitch == r {
            Some(if self.major { Op::L } else { Op::R })
        } else if pitch == f {
            Some(if self.major { Op::R } else { Op::L })
        } else {
            None
        }
    }

    /// Sorted voiced pitches, lowest first.
    pub const fn sorted(self) -> [i32; 3] {
        let [mut a, mut b, mut c] = self.pitches;
        if a > b {
            (a, b) = (b, a);
        }
        if b > c {
            (b, c) = (c, b);
        }
        if a > b {
            (a, b) = (b, a);
        }
        [a, b, c]
    }
}

/// Small initial state that unfolds into a whole song's harmony.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    /// Steps to orbit a single pivot voice before transferring (`1..=4`, typically 2 or 3).
    pub orbit: u8,
    /// Tonnetz graph distance horizon where outward momentum reflects (`2..=4`).
    pub reach: u8,
    /// Starting wing (`0..12`: `wing % 6` picks the initial launch, `wing / 6` picks direction).
    pub wing: u8,
    /// Whether the home tonic triad is major (`true`) or minor (`false`).
    pub major: bool,
}

/// The harmonic state at one bar of the song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarState {
    pub triad: Triad,
    /// Operation that entered this bar (`None` on bar 0 or dwell bars).
    pub op: Option<Op>,
    /// Tonnetz graph distance from home tonic (`0..=5`).
    pub dist: u8,
    /// Current pivot pitch (one of `triad.pitches`).
    pub pivot: i32,
    /// Inertial bass pitch in semitones relative to tonic (`-5..=6`).
    pub bass: i32,
    /// Whether the bass attacks anew on this bar (`false` = sustained pedal hold).
    pub bass_attack: bool,
}

/// Pitch-class vertex step on the 24-vertex Tonnetz graph (`id = pc * 2 + major`).
const fn vertex_step(v: usize, op: Op) -> usize {
    let pc = (v / 2) as i32;
    let major = v % 2 == 1;
    let next_pc = match (major, op) {
        (_, Op::P) => pc,
        (true, Op::L) => (pc + 4).rem_euclid(12),
        (true, Op::R) => (pc + 9).rem_euclid(12),
        (false, Op::L) => (pc + 8).rem_euclid(12),
        (false, Op::R) => (pc + 3).rem_euclid(12),
    };
    (next_pc as usize) * 2 + if major { 0 } else { 1 }
}

/// Undirected Tonnetz distance from `home` for all 24 vertices.
fn distances(home: usize) -> [u8; 24] {
    let mut dist = [u8::MAX; 24];
    let mut queue = [0usize; 24];
    let (mut head, mut tail) = (0usize, 0usize);
    if let Some(d) = dist.get_mut(home) {
        *d = 0;
    }
    if let Some(q) = queue.get_mut(tail) {
        *q = home;
        tail += 1;
    }
    while head < tail {
        let Some(&u) = queue.get(head) else {
            break;
        };
        head += 1;
        let du = dist.get(u).copied().unwrap_or(u8::MAX);
        for op in Op::ALL {
            let v = vertex_step(u, op);
            if dist.get(v).copied() == Some(u8::MAX) {
                if let Some(d) = dist.get_mut(v) {
                    *d = du.saturating_add(1);
                }
                if let Some(q) = queue.get_mut(tail) {
                    *q = v;
                    tail += 1;
                }
            }
        }
    }
    dist
}

/// Shortest non-backtracking path length from `(v, entered_via)` to `home`.
/// Indexed as `v * 3 + entered_via.index()`.
fn nb_distances(home: usize) -> [u8; 72] {
    let mut dist = [u8::MAX; 72];
    let mut queue = [0usize; 72];
    let (mut head, mut tail) = (0usize, 0usize);
    for op in Op::ALL {
        let s = home * 3 + op.index();
        if let Some(d) = dist.get_mut(s) {
            *d = 0;
        }
        if let Some(q) = queue.get_mut(tail) {
            *q = s;
            tail += 1;
        }
    }
    while head < tail {
        let Some(&s) = queue.get(head) else {
            break;
        };
        head += 1;
        let ds = dist.get(s).copied().unwrap_or(u8::MAX);
        let v = s / 3;
        let entered_op = match s % 3 {
            0 => Op::P,
            1 => Op::L,
            _ => Op::R,
        };
        // Predecessor `u` stepped to `v` via `entered_op`; so `u = vertex_step(v, entered_op)`.
        // Any arrival `prev_op != entered_op` at `u` can transition to `(v, entered_op)`.
        let u = vertex_step(v, entered_op);
        for prev_op in Op::ALL {
            if prev_op == entered_op {
                continue;
            }
            let ps = u * 3 + prev_op.index();
            if dist.get(ps).copied() == Some(u8::MAX) {
                if let Some(d) = dist.get_mut(ps) {
                    *d = ds.saturating_add(1);
                }
                if let Some(q) = queue.get_mut(tail) {
                    *q = ps;
                    tail += 1;
                }
            }
        }
    }
    dist
}

/// Each of the 6 tonic wings gives a distinct `(first_op, pivot_role_index)`
/// such that `first_op` preserves `triad.pitches[pivot_role_index]`.
const fn wing_launch(major: bool, wing: u8) -> (Op, usize) {
    let w = wing % 6;
    if major {
        match w {
            0 => (Op::R, 1), // I -> vi -> IV  (diatonic third-star)
            1 => (Op::L, 2), // I -> iii -> V  (diatonic fifth-star)
            2 => (Op::R, 0), // I -> vi -> VI  (chromatic mediant root-star)
            3 => (Op::L, 1), // I -> iii -> III (chromatic mediant third-star)
            4 => (Op::P, 2), // I -> i -> bVI  (parallel minor fifth-star)
            _ => (Op::P, 0), // I -> i -> bIII (parallel minor root-star)
        }
    } else {
        match w {
            0 => (Op::L, 0), // i -> bVI -> iv  (diatonic root-star)
            1 => (Op::R, 2), // i -> III -> v   (diatonic fifth-star)
            2 => (Op::L, 1), // i -> bVI -> bvi (gothic third-star)
            3 => (Op::R, 1), // i -> III -> iii (mediant third-star)
            4 => (Op::P, 0), // i -> I -> vi    (Picardy root-star)
            _ => (Op::P, 2), // i -> I -> #iii  (Picardy fifth-star)
        }
    }
}

/// Fold a pitch class `0..12` into the bass register `-5..=6` (nearest to `prev`
/// when possible while staying strictly inside `-5..=6`).
const fn bass_register(pc: u8) -> i32 {
    let r = (pc % 12) as i32;
    if r > 6 { r - 12 } else { r }
}

/// Unfold `bars` bars of the Tonnetz harmony law from `params`.
pub fn walk(params: Params, bars: usize) -> Vec<BarState> {
    if bars == 0 {
        return Vec::new();
    }
    let orbit = params.orbit.clamp(1, 4);
    let reach = params.reach.clamp(2, 4);
    let wing_dir: u8 = if (params.wing / 6).is_multiple_of(2) {
        1
    } else {
        5
    };
    let home_triad = Triad::home(params.major);
    let home_v = home_triad.vertex();
    let home_sum = home_triad.sum();
    let dist_table = distances(home_v);
    let nb_table = nb_distances(home_v);

    let mut triad = home_triad;
    let mut wing = params.wing % 6;
    let (_, init_role) = wing_launch(params.major, wing);
    let mut pivot = triad.pitches.get(init_role).copied().unwrap_or(0);
    let mut outward = true;
    let mut last_op: Option<Op> = None;
    let mut steps_on_pivot: u8 = 0;
    // Dwell one extra bar on bar 0 so home tonic establishes clearly.
    let mut dwell_left: u8 = 1;
    let mut bass: i32 = 0;
    let mut bass_hold: u8 = 1;

    let mut out = Vec::with_capacity(bars);
    out.push(BarState {
        triad,
        op: None,
        dist: 0,
        pivot,
        bass,
        bass_attack: true,
    });

    for _ in 1..bars {
        if dwell_left > 0 {
            dwell_left -= 1;
            let keep_bass = bass_hold < 4;
            let bass_attack = !keep_bass;
            bass_hold = if keep_bass { bass_hold + 1 } else { 1 };
            out.push(BarState {
                triad,
                op: None,
                dist: dist_table.get(triad.vertex()).copied().unwrap_or(0),
                pivot,
                bass,
                bass_attack,
            });
            continue;
        }

        let curr_dist = dist_table.get(triad.vertex()).copied().unwrap_or(0);
        let chosen: Op;

        if curr_dist == 0 {
            let drift = triad.sum() - home_sum;
            let mut picked_wing = None;
            for step in 0..6u8 {
                let cand = (wing + step * wing_dir) % 6;
                let (first_op, _) = wing_launch(params.major, cand);
                if Some(first_op) == last_op {
                    continue;
                }
                if picked_wing.is_none() {
                    picked_wing = Some(cand);
                }
                let next_drift = triad.apply(first_op).sum() - home_sum;
                if drift.abs() < 9 || next_drift.abs() < drift.abs() {
                    picked_wing = Some(cand);
                    break;
                }
            }
            wing = picked_wing.unwrap_or(wing);
            let (first_op, role) = wing_launch(params.major, wing);
            chosen = first_op;
            pivot = triad.pitches.get(role).copied().unwrap_or(triad.pitches[0]);
            steps_on_pivot = 1;
            outward = true;
        } else if outward {
            let esc = triad.escape_op(pivot);
            // Non-backtracking orbit op keeping `pivot` frozen.
            let orbit_op = Op::ALL
                .into_iter()
                .find(|&op| Some(op) != last_op && Some(op) != esc);

            let want_orbit = steps_on_pivot < orbit;
            let drift = (triad.sum() - home_sum).abs();
            let orbit_valid = orbit_op.is_some_and(|op| {
                let next = triad.apply(op);
                let nv = next.vertex();
                let next_drift = (next.sum() - home_sum).abs();
                dist_table.get(nv).copied().unwrap_or(0) > 0
                    && (drift < 9 || next_drift <= drift)
            });

            if want_orbit && orbit_valid && let Some(op) = orbit_op {
                chosen = op;
                steps_on_pivot += 1;
            } else {
                // Transfer pivot: break current pivot via `esc` if valid (and
                // not worsening large pitch drift), else pick the non-backtracking
                // outward step that also keeps register bounded.
                let esc_valid = esc.is_some_and(|op| {
                    let next = triad.apply(op);
                    let next_drift = (next.sum() - home_sum).abs();
                    Some(op) != last_op
                        && dist_table.get(next.vertex()).copied().unwrap_or(0) > 0
                        && (drift < 9 || next_drift <= drift)
                });
                chosen = if esc_valid && let Some(op) = esc {
                    op
                } else {
                    Op::ALL
                        .into_iter()
                        .filter(|&op| Some(op) != last_op)
                        .max_by_key(|&op| {
                            let next = triad.apply(op);
                            let d = dist_table.get(next.vertex()).copied().unwrap_or(0);
                            let next_drift = (next.sum() - home_sum).abs();
                            let bounded = i32::from(drift < 9 || next_drift <= drift);
                            let pref_p = i32::from(op == Op::P);
                            (bounded, d, pref_p, -next_drift)
                        })
                        .unwrap_or(Op::P)
                };
                pivot = triad.moved_to(chosen);
                steps_on_pivot = 1;
            }
        } else {
            // Non-backtracking geodesic homing back to home tonic, breaking ties
            // by unwinding pitch-space drift toward `home_sum`.
            chosen = Op::ALL
                .into_iter()
                .filter(|&op| Some(op) != last_op)
                .min_by_key(|&op| {
                    let next = triad.apply(op);
                    let nb = nb_table
                        .get(next.vertex() * 3 + op.index())
                        .copied()
                        .unwrap_or(u8::MAX);
                    let drift = (next.sum() - home_sum).abs();
                    (nb, drift, op.cost())
                })
                .unwrap_or(Op::P);
            let next = triad.apply(chosen);
            // Keep pivot if still present; otherwise adopt the common tone
            // closest to home centroid.
            if !next.pitches.contains(&pivot) {
                pivot = next
                    .pitches
                    .into_iter()
                    .filter(|p| triad.pitches.contains(p))
                    .min_by_key(|p| (*p * 3 - home_sum).abs())
                    .unwrap_or(next.pitches[0]);
            }
        }

        let next_triad = triad.apply(chosen);
        let next_dist = dist_table.get(next_triad.vertex()).copied().unwrap_or(0);

        if outward && next_dist >= reach {
            outward = false;
            dwell_left = 1;
        } else if !outward && next_dist == 0 {
            outward = true;
            wing = (wing + wing_dir) % 6;
            dwell_left = 1;
            steps_on_pivot = 0;
        }

        // Inertial pedal bass: hold while its pitch class remains in the triad
        // (and within 4 bars, and not clashing with tonic cadence).
        let at_cadence_off_root = next_dist == 0 && bass.rem_euclid(12) != 0;
        let can_hold = next_triad.contains_pc(bass) && bass_hold < 4 && !at_cadence_off_root;
        let bass_attack;
        if can_hold {
            bass_attack = false;
            bass_hold += 1;
        } else {
            bass = bass_register(next_triad.root_pc());
            bass_attack = true;
            bass_hold = 1;
        }

        triad = next_triad;
        last_op = Some(chosen);
        out.push(BarState {
            triad,
            op: Some(chosen),
            dist: next_dist,
            pivot,
            bass,
            bass_attack,
        });
    }

    out
}

/// Bitmask of the local 7-note modal scale built around `triad`, preserving
/// as many tones as possible from the song's home scale (`home_mask`, rotated
/// relative to tonic = 0).
pub fn local_scale_mask(triad: Triad, home_scale: Scale) -> u16 {
    let home_mask = home_scale.pitch_classes(0);
    let r = i32::from(triad.root_pc());
    let has = |offset: i32| (home_mask & (1u16 << (r + offset).rem_euclid(12))) != 0;
    let offsets: [i32; 7] = if triad.major {
        let fourth = if has(6) && !has(5) { 6 } else { 5 };
        let seventh = if has(10) && !has(11) { 10 } else { 11 };
        [0, 2, 4, fourth, 7, 9, seventh]
    } else {
        let second = if has(1) && !has(2) { 1 } else { 2 };
        let sixth = if has(9) && !has(8) { 9 } else { 8 };
        let seventh = if has(11) && !has(10) { 11 } else { 10 };
        [0, second, 3, 5, 7, sixth, seventh]
    };
    let mut mask = 0u16;
    for off in offsets {
        mask |= 1u16 << (r + off).rem_euclid(12);
    }
    mask
}

/// Project a MIDI pitch `raw` onto the nearest pitch in `target_mask` (pitch
/// classes relative to `home_key`), breaking ties to preserve melodic contour
/// relative to `(prev_raw, prev_out)`.
pub fn attune_pitch(
    raw: f32,
    triad: Triad,
    home_key: i32,
    home_scale: Scale,
    strong: bool,
    prev: Option<(f32, f32)>,
) -> f32 {
    let mask = if strong {
        triad.mask()
    } else {
        local_scale_mask(triad, home_scale)
    };
    let base = raw.round() as i32;
    let frac = raw - base as f32;
    let in_mask = |midi: i32| {
        let rel = (midi - home_key).rem_euclid(12);
        (mask & (1u16 << rel)) != 0
    };
    if in_mask(base) {
        return raw;
    }
    let desired_dir = prev.map(|(pr, po)| {
        let raw_dir = (raw - pr).total_cmp(&0.0);
        (raw_dir, po.round() as i32)
    });
    for d in 1..=6i32 {
        let (lo, hi) = (base - d, base + d);
        match (in_mask(lo), in_mask(hi)) {
            (true, false) => return lo as f32 + frac,
            (false, true) => return hi as f32 + frac,
            (true, true) => {
                if let Some((raw_dir, prev_midi)) = desired_dir {
                    use std::cmp::Ordering;
                    let pick = match raw_dir {
                        Ordering::Greater if hi != prev_midi => hi,
                        Ordering::Less if lo != prev_midi => lo,
                        Ordering::Greater => lo,
                        Ordering::Less => hi,
                        Ordering::Equal => {
                            if (lo - prev_midi).abs() <= (hi - prev_midi).abs() {
                                lo
                            } else {
                                hi
                            }
                        }
                    };
                    return pick as f32 + frac;
                }
                return lo as f32 + frac;
            }
            (false, false) => {}
        }
    }
    raw
}
