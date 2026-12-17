use seed::num::wrap_angle;
use std::f32::consts::PI;

/// The wing's angle of zero lift (camber), radians.
pub const ZERO_LIFT: f32 = -3.0 * PI / 180.0;

/// Lift coefficient against angle of attack (radians): linear while the
/// flow is attached, then a smooth fall to the flat-plate curve (after
/// cirrus's flight model).
pub fn lift_curve(alpha: f32, slope: f32, stall: f32) -> (f32, f32) {
    let a = wrap_angle(alpha);
    let separated = sigmoid(((a - ZERO_LIFT).abs() - (stall - ZERO_LIFT)) / 0.025);
    let attached = slope * (a - ZERO_LIFT).clamp(-0.8, 0.8);
    let plate = 1.1 * (2.0 * a).sin();
    (attached * (1.0 - separated) + plate * separated, separated)
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}
