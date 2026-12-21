//! The 64 colours everything in this crate is drawn in: eight ramps of
//! eight shades, dark to light. A sprite stores a ramp and a shade for each
//! texel, never a colour; light moves a texel along its ramp (and, when the
//! light is coloured, across to the ramp of that colour) by lighting it as
//! light and then pressing the result to the nearest of the 64.
//!
//! [`shade`] is that rule on the CPU: the reference a GPU shader is written
//! to, and what the tests of the sprites light them with.

use std::sync::OnceLock;

/// Shades in a ramp.
pub const SHADES: usize = 8;
/// Colours in the palette.
pub const COLOURS: usize = 64;

/// One of the palette's eight ramps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Ramp {
    /// Cut stone in shade, iron, steel, wolf fur.
    Stone,
    /// Limestone, linen, bone, sheepskin.
    Lime,
    /// Timber, leather, bear fur.
    Wood,
    /// Crimson cloth, copper.
    Ruby,
    /// Gold, bronze, flame.
    Gold,
    /// Forest cloth, verdigris.
    Green,
    /// Cobalt cloth.
    Blue,
    /// Silk, dusk.
    Rose,
}

impl Ramp {
    pub const ALL: [Ramp; 8] = [
        Ramp::Stone,
        Ramp::Lime,
        Ramp::Wood,
        Ramp::Ruby,
        Ramp::Gold,
        Ramp::Green,
        Ramp::Blue,
        Ramp::Rose,
    ];

    /// Its number, 0 to 7: what a sprite's texel stores.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The ramp numbered `index` (taken round past 7).
    pub fn from_index(index: u8) -> Ramp {
        Ramp::ALL
            .get(usize::from(index) % Ramp::ALL.len())
            .copied()
            .unwrap_or(Ramp::Stone)
    }
}

/// The ramps as the look's own table writes them: eight colours each,
/// dark to light, as `rrggbb`, a line a ramp in [`Ramp::ALL`]'s order.
const RAMPS: [&str; 8] = [
    "0b0a14 1d1b2a 2f2c3f 413d55 5d5a72 848197 aba8bb d2cfe0",
    "1a1420 3a2f35 5a4b49 7a665e 998473 b7a38a d6c3a1 f4e2b8",
    "140c10 2d1c19 452c22 5e3c2b 795037 966945 b38152 d09a60",
    "1c0810 420e17 67131e 8d1925 ae272d c93d36 e4543f ff6a48",
    "2a1008 5c2e0f 8d4b16 bf691d de8933 e9ac5a f4cf81 fff2a8",
    "08140c 132d17 1e4523 295e2e 417a3b 679b4a 8ebb59 b4dc68",
    "060a24 0b1753 102482 1531b1 274bd0 4572e0 6299ef 80c0ff",
    "140824 311242 4e1d5f 6b277d 8d3f94 b365a4 d98ab4 ffb0c4",
];

/// The darkest colour there is: ink, never black.
const INK: u32 = 0x0b0a14;

/// The 64 colours as bytes, read from [`RAMPS`] once.
fn all() -> &'static [[u8; 3]; COLOURS] {
    static READ: OnceLock<[[u8; 3]; COLOURS]> = OnceLock::new();
    READ.get_or_init(|| {
        let mut out = [seed::num::rgb(INK); COLOURS];
        let words = RAMPS.iter().flat_map(|ramp| ramp.split(' '));
        for (slot, word) in out.iter_mut().zip(words) {
            *slot = seed::num::rgb(u32::from_str_radix(word, 16).unwrap_or(INK));
        }
        out
    })
}

/// The colour of `ramp` at `shade` (0 darkest; past 7 is 7), as sRGB bytes.
pub fn rgb(ramp: Ramp, shade: u8) -> [u8; 3] {
    let at = usize::from(ramp.index()) * SHADES + usize::from(shade).min(SHADES - 1);
    all().get(at).copied().unwrap_or(seed::num::rgb(INK))
}

/// Every colour of the palette with its ramp and shade, ramp by ramp.
pub fn colours() -> impl Iterator<Item = (Ramp, u8, [u8; 3])> {
    Ramp::ALL
        .into_iter()
        .flat_map(|ramp| (0..SHADES as u8).map(move |shade| (ramp, shade, rgb(ramp, shade))))
}

/// The palette as a shader takes it: 64 colours, sRGB-encoded 0..1, ramp
/// `r` shade `s` at `r * 8 + s`.
pub fn table() -> [[f32; 4]; COLOURS] {
    let mut out = [[0.0, 0.0, 0.0, 1.0]; COLOURS];
    for (slot, (_, _, [r, g, b])) in out.iter_mut().zip(colours()) {
        *slot = [r, g, b, 255].map(|v| f32::from(v) / 255.0);
    }
    out
}

/// The ramp and shade of the palette colour nearest `colour` (sRGB bytes).
pub fn nearest(colour: [u8; 3]) -> (Ramp, u8) {
    let far = |[r, g, b]: [u8; 3]| {
        let d = |a: u8, b: u8| i32::from(a) - i32::from(b);
        let [dr, dg, db] = [d(r, colour[0]), d(g, colour[1]), d(b, colour[2])];
        dr * dr + dg * dg + db * db
    };
    colours()
        .min_by_key(|(_, _, c)| far(*c))
        .map_or((Ramp::Stone, 0), |(ramp, shade, _)| (ramp, shade))
}

/// `colour` pressed to the palette.
pub fn quantize(colour: [u8; 3]) -> [u8; 3] {
    let (ramp, shade) = nearest(colour);
    rgb(ramp, shade)
}

/// Whether `colour` is one of the 64.
pub fn holds(colour: [u8; 3]) -> bool {
    colours().any(|(_, _, c)| c == colour)
}

/// `value` (0..=1) counted in `steps` whole steps: light falls in steps,
/// never in a gradient.
pub fn stepped(value: f32, steps: f32) -> f32 {
    (value.clamp(0.0, 1.0) * steps).round() / steps
}

/// One light on a sprite, in the sprite's own space: x to its right, y up,
/// z out of the picture toward the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Toward the light, any length.
    pub toward: [f32; 3],
    /// The light's colour as linear light (1 is full).
    pub colour: [f32; 3],
    /// What reaches every texel whichever way it faces.
    pub ambient: [f32; 3],
}

impl Light {
    /// A white sun high over the eye's left shoulder, with a cool fill.
    pub const NOON: Light = Light {
        toward: [-0.45, 0.65, 0.6],
        colour: [1.0, 0.97, 0.9],
        ambient: [0.36, 0.38, 0.48],
    };
}

/// A sprite texel's normal as it is stored: each part -1..=1 in a byte.
pub fn pack_normal(normal: [f32; 3]) -> [u8; 3] {
    normal.map(|v| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8)
}

/// The normal a stored texel holds, unit length (straight out when the
/// bytes hold none).
pub fn unpack_normal([x, y, z]: [u8; 3]) -> [f32; 3] {
    let n = [x, y, z].map(|v| f32::from(v) / 255.0 * 2.0 - 1.0);
    let len = dot(n, n).sqrt();
    if len < 1e-4 {
        [0.0, 0.0, 1.0]
    } else {
        n.map(|v| v / len)
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// The colour a sprite texel shows under `light`: `albedo` is
/// `[ramp, shade, luster, alpha]` and `normal` `[nx, ny, nz, glow]` as
/// [`crate::folk::SpriteSurface`] stores them. Lit as light, glint and glow
/// added, then pressed to the palette; `None` where the texel is empty.
pub fn shade(albedo: [u8; 4], normal: [u8; 4], light: &Light) -> Option<[u8; 3]> {
    let [ramp, level, luster, alpha] = albedo;
    if alpha < 128 {
        return None;
    }
    let [nx, ny, nz, glow] = normal;
    let n = unpack_normal([nx, ny, nz]);
    let len = dot(light.toward, light.toward).sqrt().max(1e-4);
    let toward = light.toward.map(|v| v / len);
    let facing = stepped(dot(n, toward).max(0.0), 4.0);
    // The glint: the light's mirror image seen from straight in front.
    let half = [toward[0], toward[1], toward[2] + 1.0];
    let half_len = dot(half, half).sqrt().max(1e-4);
    let mirror = (dot(n, half) / half_len).max(0.0).powi(24);
    let glint = stepped(mirror, 2.0) * f32::from(luster) / 255.0;
    let index = (f32::from(level) / 255.0 * (SHADES - 1) as f32).round() as u8;
    let base =
        rgb(Ramp::from_index(ramp), index).map(|v| seed::num::srgb_to_linear(f32::from(v) / 255.0));
    let glow = f32::from(glow) / 255.0;
    let mut out = [0u8; 3];
    for (k, slot) in out.iter_mut().enumerate() {
        let (b, c, a) = (
            base.get(k).copied().unwrap_or(0.0),
            light.colour.get(k).copied().unwrap_or(0.0),
            light.ambient.get(k).copied().unwrap_or(0.0),
        );
        // What glows is as bright as its own colour at least, and never
        // brighter: a flame keeps its colour in any light.
        let light = a + c * facing;
        let light = if glow > 0.0 {
            (light + glow * 1.2).min(1.0)
        } else {
            light
        };
        let lit = b * light + c * glint * 0.6;
        *slot = (seed::num::linear_to_srgb(lit.clamp(0.0, 1.0)) * 255.0).round() as u8;
    }
    Some(quantize(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_is_sixty_four_colours_each_found_as_itself() {
        let all: Vec<_> = colours().collect();
        assert_eq!(all.len(), COLOURS);
        for (ramp, shade, colour) in &all {
            assert_eq!(nearest(*colour), (*ramp, *shade));
            assert!(holds(*colour));
            assert_eq!(Ramp::from_index(ramp.index()), *ramp);
        }
        let distinct: std::collections::BTreeSet<_> = all.iter().map(|(_, _, c)| *c).collect();
        assert_eq!(distinct.len(), COLOURS, "no colour is in the palette twice");
    }

    #[test]
    fn every_ramp_runs_dark_to_light_and_none_is_black() {
        let luma = |[r, g, b]: [u8; 3]| 2 * u32::from(r) + 5 * u32::from(g) + u32::from(b);
        for ramp in Ramp::ALL {
            for shade in 1..SHADES as u8 {
                assert!(luma(rgb(ramp, shade)) > luma(rgb(ramp, shade - 1)));
            }
            assert_ne!(rgb(ramp, 0), [0, 0, 0]);
        }
    }

    #[test]
    fn any_colour_is_pressed_to_the_palette() {
        let mut rng = seed::Rng::new(7);
        for _ in 0..500 {
            let c = [0; 3].map(|_: u8| rng.below(256) as u8);
            assert!(holds(quantize(c)));
        }
    }

    #[test]
    fn more_light_never_makes_a_texel_darker_and_the_result_is_a_palette_colour() {
        let luma = |[r, g, b]: [u8; 3]| 2 * u32::from(r) + 5 * u32::from(g) + u32::from(b);
        let [nx, ny, nz] = pack_normal([0.0, 0.0, 1.0]);
        for ramp in Ramp::ALL {
            let albedo = [ramp.index(), 146, 0, 255];
            let mut last = 0;
            for strength in 0..=10 {
                let s = strength as f32 / 10.0;
                let light = Light {
                    toward: [0.0, 0.0, 1.0],
                    colour: [s; 3],
                    ambient: [0.1; 3],
                };
                let Some(lit) = shade(albedo, [nx, ny, nz, 0], &light) else {
                    panic!("an opaque texel shows a colour");
                };
                assert!(holds(lit));
                assert!(luma(lit) >= last, "{ramp:?} darkened at {s}");
                last = luma(lit);
            }
        }
        assert_eq!(shade([0, 0, 0, 0], [0; 4], &Light::NOON), None);
    }

    #[test]
    fn a_normal_survives_its_bytes() {
        for n in [[0.0, 0.0, 1.0], [0.6, 0.0, 0.8], [-0.6, 0.8, 0.0]] {
            let back = unpack_normal(pack_normal(n));
            for (a, b) in n.iter().zip(back) {
                assert!((a - b).abs() < 0.02, "{n:?} came back {back:?}");
            }
        }
    }
}
