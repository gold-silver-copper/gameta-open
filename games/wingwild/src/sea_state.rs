//! Linear deep-water wave kinematics derived from the shared three-mode swell
//! contract in `ocean::waves`. Used for crest-relative skimming drag and
//! wave-steepness checks without adding extra modes outside the GPU contract.
use glam::{Vec2, vec2};

const GRAVITY: f32 = 9.81;

/// Horizontal orbital surface velocity (m/s) at world position `p`.
/// Crests advance in the propagation direction; troughs pull opposite to it.
pub(super) fn orbital_velocity(modes: [[f32; 4]; 3], p: Vec2) -> Vec2 {
    let mut drift = Vec2::ZERO;
    for [kx, kz, amp, phase] in modes {
        let k = vec2(kx, kz);
        let wn = k.length();
        if wn > 0. {
            let omega = (GRAVITY * wn).sqrt();
            let dir = k / wn;
            drift += dir * (amp * omega * (k.dot(p) + phase).sin());
        }
    }
    drift
}

/// Dimensionless downward crest acceleration (`-eta_tt / g = sum(k_i * eta_i)`).
/// Positive across steep crests, negative in troughs, bounded by `sum(k_i * A_i)`.
pub(super) fn crest_steepness(modes: [[f32; 4]; 3], p: Vec2) -> f32 {
    let mut steep = 0.;
    for [kx, kz, amp, phase] in modes {
        let k = vec2(kx, kz);
        let wn = k.length();
        steep += wn * amp * (k.dot(p) + phase).sin();
    }
    steep
}

/// Upper bound on orbital speed (`sum(|A_i| * omega_i)`) for the active modes.
#[cfg(test)]
pub(super) fn max_orbital_speed(modes: [[f32; 4]; 3]) -> f32 {
    modes
        .into_iter()
        .map(|[kx, kz, amp, _]| {
            let wn = vec2(kx, kz).length();
            amp.abs() * (GRAVITY * wn).sqrt()
        })
        .sum()
}
