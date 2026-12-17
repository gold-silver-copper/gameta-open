//! A finite seeded desert gorge cut into an endless sandstone plateau.
//!
//! The gorge is a fixed set of longitudinal strips. Stations sit every 8 m
//! downstream (`u = -z`) and carry 45 knots at fixed offsets from the
//! piecewise-linear centre line. `bed` interpolates exactly the triangles
//! that `draw` emits, so contact, wind and the mesh share one surface.
use crate::plumage::Mesh;
use crate::range::Range;
use glam::{FloatExt, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

const START: f32 = -600.;
const STEP: f32 = 8.;
const STATIONS: usize = 575;
/// Plateau height, also the gorge's rim and its value beyond the strips.
const RIM: f32 = 172.;
const FAR: f32 = 16000.;
/// Horizontal sandstone beds: benches form where a riser tops out.
const STRATA: [f32; 5] = [1.5, 41., 79., 124., RIM];
const EDGE: f32 = 370.;
const KNOTS: [f32; 45] = [
    -370., -318., -274., -236., -204., -178., -156., -138., -122., -108., -95., -85., -75., -67.,
    -59., -51., -43., -35., -27., -20., -13., -6., 0., 6., 13., 20., 27., 35., 43., 51., 59., 67.,
    75., 85., 95., 108., 122., 138., 156., 178., 204., 236., 274., 318., 370.,
];

fn knot(k: usize) -> f32 {
    KNOTS.get(k).copied().unwrap_or(EDGE)
}

fn station(i: usize) -> f32 {
    START + STEP * i as f32
}

fn bell(x: f32) -> f32 {
    (1. - x * x).max(0.).powi(2)
}

/// Smooth meander offset at downstream distance `u`, and the signed bend:
/// positive where the centre of curvature lies towards +x.
fn meander(land: Range, u: f32) -> (f32, f32) {
    let ramp = u.smoothstep(290., 900.);
    if ramp <= 0. {
        return (0., 0.);
    }
    let flip = if land.scatter(vec2(5., 29.)) < 0.5 {
        -1.
    } else {
        1.
    };
    let (k1, k2) = (TAU / 1650., TAU / 610.);
    let a1 = (u * k1 + TAU * land.scatter(vec2(11., 7.))).sin();
    let a2 = (u * k2 + TAU * land.scatter(vec2(-3., 19.))).sin();
    let x = flip * ramp * (62. * a1 + 15. * a2);
    let (c1, c2) = (62. * k1 * k1, 15. * k2 * k2);
    (x, -flip * ramp * (c1 * a1 + c2 * a2) / (c1 + c2))
}

/// Terrain height at a knot: lateral offset `w` from the centre at station `u`.
fn height(land: Range, u: f32, w: f32) -> f32 {
    let (_, bend) = meander(land, u);
    let side = if w < 0. { -1. } else { 1. };
    let a = w.abs();
    // Keep both arch reaches regular so their wall contract holds exactly.
    let near = crate::arch::SITES
        .iter()
        .fold(f32::MAX, |m, z| m.min((u + z).abs()));
    let free = near.smoothstep(24., 60.);
    // No buttresses in the launch lane down to the first arch.
    let lane = 1. - bell((u - 150.) / 170.);
    let basin = u.smoothstep(1350., 1750.) * (1. - u.smoothstep(2300., 2750.));
    let inner = (bend * side).max(0.) * free;
    let outer = (-bend * side).max(0.) * free;
    let phase = TAU * land.scatter(vec2(side, 41.));
    let scallop = 0.14 * free * (u / 53. + phase).sin();
    let spur = land.noise(vec2(u / 95., side * 17.)).smoothstep(0.55, 0.85);
    let crowd = (14. * spur * lane * free + 8. * outer).min(16.);
    // Effective distance from the axis: larger means the wall stands closer.
    let q = (a / ((1. + 1.15 * basin) * (1. + scallop)) + crowd - 8. * inner).max(0.);
    let r = (q - 38.) / 52. + 0.09 * (land.noise(vec2(u / 41., side * 13. + a / 29.)) - 0.5);
    // Inside the wall foot there is no rock, only the river and its bars.
    let wall = if r > 0. {
        let tier = r.min(1.) * 4.;
        let j = (tier as usize).min(3);
        let lo = STRATA.get(j).copied().unwrap_or(0.);
        let hi = STRATA.get(j + 1).copied().unwrap_or(RIM);
        lo + (hi - lo) * (tier - j as f32).smoothstep(0.45 - 0.3 * inner, 0.8)
    } else {
        f32::MIN
    };
    // Deeper thalweg, point bars on inside bends, braided bars in the basin.
    let depth = (q / 38.).min(1.);
    let mut wet = -4.2 + 3.4 * depth * depth;
    if inner > 0. {
        let bar = 2.4 + 1.8 * land.noise(vec2(u / 70., side * 5.));
        wet += inner * bar * bell((q - 24.) / 12.);
    }
    if basin > 0. {
        let isle = (land.noise(vec2(u / 55., w / 24.)) - 0.42).max(0.);
        wet += basin * 4.6 * isle * bell((q - 20.) / 22.);
    }
    // The hanging valley ends in a rounded promontory whose flat nose holds
    // the launch pad at y = 66, then pours off into the river by u = 64.
    let lip = 8.6 - a * a / 60.;
    let fall = ((u - lip) / 56.).clamp(0., 1.);
    let mut pour = -6. * fall;
    if fall < 1. {
        let gully = 1. - 0.18 * a.smoothstep(10., 26.) * land.noise(vec2(a / 9., u / 23.));
        let hang = (66. + 0.25 * (-8. - u).max(0.)).min(RIM - 6.);
        pour += hang * gully * (1. - fall.powf(1.5));
    }
    let band = a.smoothstep(195., 220.) * (1. - a.smoothstep(300., 345.));
    let mesa = if band > 0. {
        let n = land.noise(vec2(u / 150., side * 5. + a / 70.));
        46. * band * n.smoothstep(0.56, 0.64)
    } else {
        0.
    };
    let h = wet.max(pour).max(wall) + mesa;
    let g = u.smoothstep(START, -380.) * (1. - u.smoothstep(3650., 4000.));
    RIM + (h - RIM) * g
}

/// Station index and fraction for signed world `z`, clamped to the strips.
fn frame(z: f32) -> (usize, f32) {
    let f = ((-z - START) / STEP).clamp(0., STATIONS as f32);
    let i = (f as usize).min(STATIONS - 1);
    (i, f - i as f32)
}

/// Centre-line x at signed world `z`: straight for u < 290, constant past the end.
pub fn center(land: Range, z: f32) -> f32 {
    let (i, t) = frame(z);
    let c0 = meander(land, station(i)).0;
    c0.lerp(meander(land, station(i + 1)).0, t)
}

/// Bed height at `p = (x, z)`, exactly on the emitted triangles.
pub fn bed(land: Range, p: Vec2) -> f32 {
    let f = (-p.y - START) / STEP;
    if !(0. ..STATIONS as f32).contains(&f) {
        return RIM;
    }
    let (i, t) = frame(p.y);
    let (u0, u1) = (station(i), station(i + 1));
    let w = p.x - meander(land, u0).0.lerp(meander(land, u1).0, t);
    if !w.is_finite() || w.abs() >= EDGE {
        return RIM;
    }
    let k = KNOTS.partition_point(|&v| v <= w).clamp(1, KNOTS.len() - 1) - 1;
    let (w0, w1) = (knot(k), knot(k + 1));
    let s = (w - w0) / (w1 - w0);
    let ha = height(land, u0, w0);
    let hc = height(land, u1, w1);
    // Each strip cell is a parallelogram split along its a-c diagonal.
    if s >= t {
        let hb = height(land, u0, w1);
        ha + s * (hb - ha) + t * (hc - hb)
    } else {
        let hd = height(land, u1, w0);
        ha + t * (hd - ha) + s * (hc - hd)
    }
}

/// Emit the whole gorge and a flat plateau reaching 15 km beyond it, as
/// material 1 with smooth vertex normals in the colour channel.
pub fn draw(mesh: &mut Mesh, land: Range) {
    let cols = KNOTS.len();
    let centers: Vec<f32> = (0..=STATIONS)
        .map(|i| meander(land, station(i)).0)
        .collect();
    let heights: Vec<f32> = (0..=STATIONS)
        .flat_map(|i| KNOTS.map(|w| height(land, station(i), w)))
        .collect();
    let at = |i: usize, k: usize| {
        let (i, k) = (i.min(STATIONS), k.min(cols - 1));
        vec3(
            centers.get(i).copied().unwrap_or(0.) + knot(k),
            heights.get(i * cols + k).copied().unwrap_or(RIM),
            -station(i),
        )
    };
    let verts: Vec<[f32; 7]> = (0..=STATIONS)
        .flat_map(|i| (0..cols).map(move |k| (i, k)))
        .map(|(i, k)| {
            let along = at(i.saturating_sub(1), k) - at(i + 1, k);
            let across = at(i, k + 1) - at(i, k.saturating_sub(1));
            let n = along.cross(across).normalize_or(Vec3::Y);
            let p = at(i, k);
            [p.x, p.y, p.z, n.x, n.y, n.z, 1.]
        })
        .collect();
    let v = |i: usize, k: usize| verts.get(i * cols + k).copied().unwrap_or_default();
    let flat = |x: f32, u: f32| [x, RIM, -u, 0., 1., 0., 1.];
    mesh.0.reserve(STATIONS * (cols + 1) * 6 + 12);
    // Corners run a, b across (+w) and d downstream (+u); the winding
    // matches `Mesh::landscape`.
    let mut quad = |a: [f32; 7], b: [f32; 7], c: [f32; 7], d: [f32; 7]| {
        mesh.0.extend([a, c, b, a, d, c]);
    };
    for i in 0..STATIONS {
        for k in 0..cols - 1 {
            quad(v(i, k), v(i, k + 1), v(i + 1, k + 1), v(i + 1, k));
        }
        let c0 = centers.get(i).copied().unwrap_or(0.);
        let c1 = centers.get(i + 1).copied().unwrap_or(0.);
        let (u0, u1) = (station(i), station(i + 1));
        quad(flat(c0 - FAR, u0), v(i, 0), v(i + 1, 0), flat(c1 - FAR, u1));
        quad(
            v(i, cols - 1),
            flat(c0 + FAR, u0),
            flat(c1 + FAR, u1),
            v(i + 1, cols - 1),
        );
    }
    let first = centers.first().copied().unwrap_or(0.);
    let last = centers.last().copied().unwrap_or(0.);
    let end = station(STATIONS);
    quad(
        flat(first - FAR, START - FAR),
        flat(first + FAR, START - FAR),
        flat(first + FAR, START),
        flat(first - FAR, START),
    );
    quad(
        flat(last - FAR, end),
        flat(last + FAR, end),
        flat(last + FAR, end + FAR),
        flat(last - FAR, end + FAR),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bed_lies_on_the_emitted_triangles_and_repeats() {
        let land = Range::canyon(3);
        let (mut mesh, mut again) = (Mesh::default(), Mesh::default());
        draw(&mut mesh, land);
        draw(&mut again, land);
        assert!(mesh.0 == again.0);
        assert!(mesh.0.len() / 3 < 55_000);
        for tri in mesh.0.as_chunks::<3>().0.iter().step_by(29) {
            let p = tri.iter().map(|v| vec3(v[0], v[1], v[2])).sum::<Vec3>() / 3.;
            let y = bed(land, vec2(p.x, p.z));
            assert!(y.is_finite() && (y - p.y).abs() < 0.05, "{p} vs {y}");
        }
    }

    #[test]
    fn launch_lane_and_arch_reaches_keep_their_contract() {
        for seed in 0..6 {
            let land = Range::canyon(seed);
            for (x, z) in [(0., 0.), (2., 0.), (-2., 1.5), (1., -2.)] {
                assert!((bed(land, vec2(x, z)) - 66.).abs() < 1e-3);
            }
            assert!(bed(land, vec2(0., -66.)) < 0.);
            for u in [-30., 100., 275.] {
                assert_eq!(center(land, -u), 0.);
            }
            for du in crate::arch::SITES
                .into_iter()
                .flat_map(|z| [-z - 16., -z, -z + 16.])
            {
                let c = center(land, -du);
                for w in [-35., -20., 0., 20., 35.] {
                    assert!(bed(land, vec2(c + w, -du)) < 12., "seed {seed} u {du}");
                }
                for w in [-200., -120., -95., 95., 120., 200.] {
                    assert!(bed(land, vec2(c + w, -du)) >= 145., "seed {seed} u {du}");
                }
            }
        }
    }
}
