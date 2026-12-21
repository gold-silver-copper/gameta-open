//! All lengths in half-frame heights. A wedge goes from broad butt to point.
use std::f32::consts::TAU;
type Wedge = [f32; 4];
// AN (sky) and DINGIR (deity) are readings of the same star sign, 𒀭.
const AN: &[Wedge] = &[
    [-0.24, 0., 0.51, 0.],
    [0., 0.24, 0., -0.48],
    [-0.17, 0.17, 0.34, -0.34],
    [-0.17, -0.17, 0.34, 0.34],
];
// Schematic ductus, not a facsimile of a particular tablet.
const KI: &[Wedge] = &[
    [-0.24, 0.16, 0.39, 0.],
    [-0.24, -0.16, 0.39, 0.],
    [-0.18, 0.11, 0., -0.24],
    [-0.12, 0., 0.27, 0.],
    [0.14, 0.21, 0., -0.44],
];
const LUGAL: &[Wedge] = &[
    [-0.25, 0.14, 0.21, 0.],
    [-0.25, 0., 0.21, 0.],
    [-0.25, -0.14, 0.21, 0.],
    [-0.08, 0.22, 0., -0.44],
    [0.01, 0.17, 0.24, 0.],
    [0.01, 0., 0.23, 0.],
    [0.01, -0.17, 0.24, 0.],
    [0.16, 0.24, 0., -0.48],
];

// A vacant place stays blank. Group upright units and corner tens in threes.
fn digit(n: u32, x: f32) -> Vec<Wedge> {
    let mut strokes = Vec::new();
    for i in 0..n / 10 {
        let dx = x - 0.25 + 0.135 * (i / 3) as f32;
        let dy = -0.13 - 0.145 * (i % 3) as f32;
        for slope in [-0.061, 0.061] {
            strokes.push([dx, dy, 0.104, slope]);
        }
    }
    for i in 0..n % 10 {
        strokes.push([
            x + 0.035 + 0.083 * (i % 3) as f32,
            -0.075 - 0.15 * (i / 3) as f32,
            0.,
            -0.13,
        ]);
    }
    strokes
}
fn number(mut n: u32, right: f32) -> Vec<Wedge> {
    let mut out = Vec::new();
    let mut x = right;
    while n > 0 {
        out.splice(..0, digit(n % 60, x));
        n /= 60;
        x -= 0.61;
    }
    out
}
pub fn tablet() -> Vec<Wedge> {
    let mut out = Vec::new();
    for (x, sign) in [(-0.92, AN), (-0.31, AN), (0.3, KI), (0.91, LUGAL)] {
        out.extend(sign.iter().map(|[a, b, c, d]| [x + a, b + 0.36, *c, *d]));
    }
    out.extend(number(23, -0.92));
    out.extend(number(59, -0.31));
    out.extend(number(61, 0.91));
    out
}
// Wedge counts at act boundaries, in the same order as the inscription.
pub fn written(bar: f32, total: usize) -> f32 {
    let sky = (2 * AN.len()) as f32;
    let earth = (KI.len() + LUGAL.len()) as f32;
    let phase = |start: f32| ((bar - start) / 12.).clamp(0., 1.);
    sky * phase(0.) + earth * phase(12.) + (total as f32 - sky - earth) * phase(24.)
}
// Successively set back terraces; base y, height, half width, construction bar.
pub const TIERS: [Wedge; 3] = [
    [-0.53, 0.46, 1.24, -4.],
    [-0.07, 0.31, 0.81, 12.],
    [0.24, 0.23, 0.47, 24.],
];
pub const RADIUS: f32 = 0.32;
pub fn roll(bar: f32) -> [f32; 4] {
    let period = TAU * RADIUS;
    let distance = bar * period / 8.;
    [RADIUS, period, distance, distance / RADIUS]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wedges_are_inside_the_tablet() {
        for [x, y, u, v] in tablet() {
            assert!(u.hypot(v) > 0.1);
            for (a, b) in [(x, y), (x + u, y + v)] {
                assert!(a.abs() < 1.28 && b.abs() < 0.7);
            }
        }
    }
    #[test]
    fn writing_never_erases_and_stops_before_firing() {
        let n = tablet().len();
        let mut previous = 0.;
        for tick in 0..=48 * 16 {
            let progress = written(tick as f32 / 16., n);
            assert!(progress >= previous && progress <= n as f32);
            if tick >= 36 * 16 {
                assert_eq!(progress, n as f32);
            }
            previous = progress;
        }
    }
    #[test]
    fn sexagesimal_carries_and_places() {
        for n in 0..3600 {
            let mut decoded = 0;
            for [x, _, dx, _] in number(n, 0.) {
                decoded += if dx == 0. { 1 } else { 5 } * if x < -0.3 { 60 } else { 1 };
            }
            assert_eq!(decoded, n);
        }
    }
    #[test]
    fn terraces_rest_on_the_previous_course() {
        for pair in TIERS.windows(2) {
            let [y, h, w, t] = pair[0];
            let [base, _, next, start] = pair[1];
            assert!((y + h - base).abs() < 1e-6 && next < w && start >= t + 12.);
        }
    }
    #[test]
    fn cylinder_rolls_without_slip() {
        for i in 0..128 {
            let bar = i as f32 / 3.;
            let [r, p, x, a] = roll(bar);
            let [_, _, y, b] = roll(bar + 8.);
            assert!(
                (x - r * a).abs() < 1e-5 && (y - x - p).abs() < 1e-5 && (b - a - TAU).abs() < 1e-5
            );
        }
    }
}
