//! How a region looks: its time of day (the sun's height, colour and
//! bearing), its sky and the fog that is the sky's horizon colour, and its
//! grade. Rolled from the region's numbers; where two regions meet the look
//! eases from one to the other with the distance to the frontier.

use crate::sets::fractal_surf::field::{self, BAND, Region};
use glam::{Vec2, Vec3, vec3};
use seed::num::{lerp, smoothstep};

/// The times of day: name, sun elevation (deg), sun colour, horizon,
/// zenith, exposure, glow (how much the field's glow shows).
type Day = (&'static str, f32, [f32; 3], [f32; 3], [f32; 3], f32, f32);
const DAYS: [Day; 6] = [
    (
        "at dawn",
        15.0,
        [1.0, 0.74, 0.58],
        [0.7, 0.5, 0.44],
        [0.22, 0.3, 0.52],
        0.8,
        0.5,
    ),
    (
        "at noon",
        50.0,
        [1.0, 0.96, 0.9],
        [0.55, 0.64, 0.74],
        [0.16, 0.34, 0.66],
        0.62,
        0.15,
    ),
    (
        "in the afternoon",
        38.0,
        [1.0, 0.84, 0.64],
        [0.66, 0.66, 0.7],
        [0.17, 0.33, 0.64],
        0.68,
        0.25,
    ),
    (
        "at golden hour",
        12.0,
        [1.0, 0.68, 0.4],
        [0.78, 0.58, 0.36],
        [0.26, 0.34, 0.54],
        0.74,
        0.35,
    ),
    (
        "at dusk",
        7.0,
        [1.0, 0.46, 0.3],
        [0.58, 0.34, 0.36],
        [0.13, 0.11, 0.27],
        0.95,
        0.8,
    ),
    (
        "at blue hour",
        4.0,
        [0.5, 0.62, 1.0],
        [0.18, 0.24, 0.42],
        [0.03, 0.05, 0.13],
        1.3,
        1.2,
    ),
];

/// A material: name, dominant, complement, accent (linear colours).
pub type Material = (&'static str, [f32; 3], [f32; 3], [f32; 3]);

/// The materials a region is made of: name, dominant albedo (linear), the
/// complement that takes the recesses, the pool walls and the spire's
/// blend, and the accent that glows where the field marks it. Each pair
/// reads in a thumbnail. The march shader's table is made from this one.
pub const MATERIALS: [Material; 8] = [
    (
        "sandstone and cobalt",
        [0.62, 0.36, 0.18],
        [0.1, 0.2, 0.6],
        [1.0, 0.7, 0.3],
    ),
    (
        "jade and amber",
        [0.08, 0.4, 0.26],
        [0.78, 0.42, 0.08],
        [1.0, 0.62, 0.18],
    ),
    (
        "bone and cobalt",
        [0.6, 0.52, 0.4],
        [0.08, 0.18, 0.62],
        [0.35, 0.6, 1.0],
    ),
    (
        "rust and violet",
        [0.56, 0.18, 0.06],
        [0.3, 0.12, 0.5],
        [1.0, 0.42, 0.12],
    ),
    (
        "basalt and ember",
        [0.07, 0.07, 0.09],
        [0.5, 0.1, 0.03],
        [1.0, 0.32, 0.06],
    ),
    (
        "amethyst and gold",
        [0.3, 0.13, 0.5],
        [0.72, 0.54, 0.12],
        [1.0, 0.8, 0.3],
    ),
    (
        "ice and rose",
        [0.38, 0.54, 0.7],
        [0.62, 0.22, 0.38],
        [0.55, 0.9, 1.0],
    ),
    (
        "moss and rose",
        [0.22, 0.36, 0.08],
        [0.64, 0.22, 0.32],
        [1.0, 0.45, 0.55],
    ),
];

/// The materials as WGSL: `mat(hue, k)`, k 0 dominant, 1 complement, 2
/// accent.
pub fn materials_wgsl() -> String {
    let v = |c: [f32; 3]| format!("vec3<f32>({:?}, {:?}, {:?})", c[0], c[1], c[2]);
    let items: Vec<String> = MATERIALS
        .iter()
        .flat_map(|m| [v(m.1), v(m.2), v(m.3)])
        .collect();
    format!(
        "var<private> MATS: array<vec3<f32>, {n}> = array<vec3<f32>, {n}>({});\nfn mat(hue: f32, k: i32) -> vec3<f32> {{\n    return MATS[min(i32(fract(hue) * {m}.0), {last}) * 3 + k];\n}}\n",
        items.join(", "),
        n = MATERIALS.len() * 3,
        m = MATERIALS.len(),
        last = MATERIALS.len() - 1
    )
}

/// The nearest region to home made of material `m` (searching outward),
/// as its cell.
pub fn region_of(m: usize) -> Option<(i32, i32)> {
    (1..12)
        .flat_map(|r: i32| {
            (-r..=r)
                .flat_map(move |z| (-r..=r).map(move |x| (x, z)))
                .filter(move |&(x, z)| x.abs().max(z.abs()) == r)
        })
        .find(|&(x, z)| material(field::region(x, z).hue) == m)
}

/// Where a region's fog takes 95%: from FOG_NEAR to FOG_NEAR + FOG_SPAN (u).
pub const FOG_NEAR: f32 = 55_000.0;
pub const FOG_SPAN: f32 = 30_000.0;

/// The region's material, from its hue (eight bands).
pub fn material(hue: f32) -> usize {
    ((hue.rem_euclid(1.0) * MATERIALS.len() as f32) as usize).min(MATERIALS.len() - 1)
}

const KINDS: [&str; 3] = ["Menger Lattice", "Sierpinski Octahedra", "Mandelbox Halls"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub sun: Vec3,
    pub sun_col: Vec3,
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// Where the fog takes 95% (u).
    pub fog: f32,
    pub exposure: f32,
    pub saturation: f32,
    pub contrast: f32,
    /// Warm (+) or cool (-) white balance.
    pub warmth: f32,
    pub glow: f32,
    pub hue: f32,
}

fn grey(c: Vec3) -> Vec3 {
    Vec3::splat(c.dot(vec3(0.2126, 0.7152, 0.0722)))
}

pub fn day(r: &Region) -> usize {
    ((r.day * DAYS.len() as f32) as usize).min(DAYS.len() - 1)
}

/// "Menger Lattice at dusk".
pub fn name(r: &Region) -> String {
    let kind = if r.kind == 0 && r.tilt != 0.0 {
        "Leaning Lattice"
    } else {
        KINDS.get(r.kind as usize).copied().unwrap_or("")
    };
    let mat = MATERIALS.get(material(r.hue)).map(|m| m.0).unwrap_or("");
    format!(
        "{kind}, {mat}, {}",
        DAYS.get(day(r)).map(|d| d.0).unwrap_or("")
    )
}

pub fn of(r: &Region) -> Look {
    let (_, elev, col, horizon, zenith, exposure, glow) =
        DAYS.get(day(r)).copied().unwrap_or(DAYS[1]);
    // A pale stone takes less light than a dark one, so bone stays cream
    // and basalt doesn't sink: exposure by the stone's brightness against
    // jade's.
    let stone = MATERIALS
        .get(material(r.hue))
        .map(|m| grey(Vec3::from(m.1)).x)
        .unwrap_or(0.32);
    let exposure = exposure * (0.32 / stone.max(0.01)).clamp(0.6, 1.1);
    // Home's sun stands across its canyon, a little ahead: one wall warm,
    // the other in cool shadow.
    let az = if r.centre == field::region(0, 0).centre {
        1.05
    } else {
        r.hue * 37.0 + 1.3
    };
    let e = elev.to_radians();
    let sun = vec3(e.cos() * az.sin(), e.sin(), e.cos() * az.cos());
    let sun_col = Vec3::from(col) * 2.4;
    // The sky is calmer than the world: the time of day's sky, leaned a
    // little toward the complement of what the region is made of.
    let (_, base, _, accent) = MATERIALS
        .get(material(r.hue))
        .copied()
        .unwrap_or(MATERIALS[0]);
    let lean = Vec3::from(accent).lerp(grey(Vec3::from(base)), 0.5);
    let horizon = Vec3::from(horizon).lerp(lean * grey(Vec3::from(horizon)).x * 1.6, 0.12);
    let zenith = Vec3::from(zenith);
    let f = r.hue * 7.3;
    Look {
        sun,
        sun_col,
        zenith,
        horizon,
        fog: FOG_NEAR + FOG_SPAN * f.fract(),
        exposure,
        saturation: 1.05 + 0.15 * ((f * 1.7).fract() - 0.5),
        contrast: 1.05 + 0.1 * ((f * 2.3).fract() - 0.5),
        warmth: 0.06 * ((f * 3.1).fract() - 0.5) + if day(r) == 5 { -0.04 } else { 0.02 },
        glow,
        hue: r.hue,
    }
}

fn mix(a: &Look, b: &Look, t: f32) -> Look {
    Look {
        sun: a.sun.lerp(b.sun, t).normalize_or(Vec3::Y),
        sun_col: a.sun_col.lerp(b.sun_col, t),
        zenith: a.zenith.lerp(b.zenith, t),
        horizon: a.horizon.lerp(b.horizon, t),
        fog: lerp(a.fog, b.fog, t),
        exposure: lerp(a.exposure, b.exposure, t),
        saturation: lerp(a.saturation, b.saturation, t),
        contrast: lerp(a.contrast, b.contrast, t),
        warmth: lerp(a.warmth, b.warmth, t),
        glow: lerp(a.glow, b.glow, t),
        // The hue is a phase: ease the short way round.
        hue: a.hue + ((b.hue - a.hue + 0.5).rem_euclid(1.0) - 0.5) * t,
    }
}

/// The look at the eye (metres): the nearest region's, easing into the
/// next one's across the band either side of the frontier.
pub fn at(eye: Vec3) -> (Look, String) {
    let eye = crate::sets::fractal_surf::body::units(eye);
    let q = Vec2::new(eye.x, eye.z);
    let [a, b, _] = field::nearest3(q);
    let n = (b.centre - a.centre).normalize_or_zero();
    let past = (q - (a.centre + b.centre) * 0.5).dot(n);
    // 0 deep in a, 0.5 at the frontier.
    let t = smoothstep(0.0, 1.0, (0.5 + 0.5 * past / BAND).min(0.5));
    (mix(&of(&a), &of(&b), t), name(&a))
}
