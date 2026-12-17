//! Open-channel hydraulics for surveyed stream reaches: turns the sampled bed
//! and water-table grid into physically bounded local velocity vectors (m/s)
//! that accelerate over steeper riffles, steer around gravel bars into the
//! deeper thalweg, and ease gently along shallow margins.
use glam::{FloatExt, Vec2, vec2};

const MAX_SPEED: f32 = 1.65;

/// Compute local horizontal flow velocity (m/s) for every interior vertex of
/// the `(cells + 1) x (cells + 1)` surveyed patch grid.
pub(super) fn velocity_grid(
    wet: &[(f32, f32)],
    width: usize,
    cells: usize,
    step: f32,
    axis: Vec2,
) -> Vec<Vec2> {
    let dir = axis.normalize_or_zero();
    let side = vec2(-dir.y, dir.x);
    let inv_span = (2. * step).recip();
    let sample = |i: usize, j: usize| wet.get(j * width + i).copied().unwrap_or((0., 0.));
    let depth_at = |i: usize, j: usize| {
        let (bed, w) = sample(i, j);
        (w - bed).max(0.)
    };
    let stride = cells + 1;
    (0..stride * stride)
        .map(|k| {
            let (i, j) = (k % stride + 1, k / stride + 1);
            let (bed, w) = sample(i, j);
            let depth = w - bed;
            if depth <= 0.01 || w <= 0. || dir == Vec2::ZERO {
                return Vec2::ZERO;
            }
            let (_, w_w) = sample(i - 1, j);
            let (_, w_e) = sample(i + 1, j);
            let (_, w_n) = sample(i, j - 1);
            let (_, w_s) = sample(i, j + 1);
            let down = vec2(w_w - w_e, w_n - w_s) * inv_span;
            let grad_d = vec2(
                depth_at(i + 1, j) - depth_at(i - 1, j),
                depth_at(i, j + 1) - depth_at(i, j - 1),
            ) * inv_span;
            let grade = down.dot(dir).max(0.);
            let lateral = (down.dot(side) * 2.5 + grad_d.dot(side) * 0.42).clamp(-0.42, 0.42)
                * depth.smoothstep(0.05, 0.9);
            let tangent = (dir + side * lateral).normalize_or(dir);
            let depth_factor = depth.clamp(0., 2.5).powf(0.45) * depth.smoothstep(0.02, 0.35);
            let speed = ((0.32 + 2.8 * grade.sqrt()) * depth_factor).clamp(0., MAX_SPEED);
            tangent * speed
        })
        .collect()
}
