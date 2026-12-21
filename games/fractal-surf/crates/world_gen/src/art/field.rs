//! The building blocks of the world's look: noise, palettes and colour
//! spaces.

use glam::Vec3;
use crate::num::Portable;

/// Deterministic value noise in space, 0..1, and its fractal sums.
/// Cheap, seedable, and continuous; tiling, so a point may be wrapped into
/// its first tile to stay exact in `f32` however far out it is.
/// Its hash is `world.wgsl`'s `noise_hash`, bit for bit.
#[derive(Debug, Clone, Copy)]
pub struct Noise {
    pub seed: u32,
}

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self { seed }
    }

    fn hash(&self, x: i32, y: i32, z: i32) -> f32 {
        let h = seed::scramble32(
            crate::num::bits32(x).wrapping_mul(0x8da6_b343)
                ^ crate::num::bits32(y).wrapping_mul(0x6c8e_9cf5)
                ^ crate::num::bits32(z).wrapping_mul(0xd816_3841)
                ^ self.seed.wrapping_mul(0x9e37_79b9),
        );
        crate::num::count32(h & 0x00ff_ffff) / 16_777_215.0
    }

    /// Smooth value noise at `p`, 0..1, repeating every `tile` cells along
    /// each axis: no steeper than 1.5 along an axis.
    pub fn value(&self, p: Vec3, tile: i32) -> f32 {
        let cell = p.floor();
        let local = p - cell;
        let w = local * local * (Vec3::splat(3.0) - 2.0 * local);
        let [x, y, z] = [cell.x, cell.y, cell.z].map(crate::num::floor_i32);
        let at = |x: i32, y: i32, z: i32| {
            let tile = tile.max(1);
            self.hash(x.rem_euclid(tile), y.rem_euclid(tile), z.rem_euclid(tile))
        };
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let plane = |y: i32| {
            let near = lerp(at(x, y, z), at(x + 1, y, z), w.x);
            let far = lerp(at(x, y, z + 1), at(x + 1, y, z + 1), w.x);
            lerp(near, far, w.z)
        };
        lerp(plane(y), plane(y + 1), w.y)
    }

    /// Fractal sum of `octaves` value-noise layers, each `lacunarity` times
    /// finer, roughly -1..1, repeating every `tile` along each axis.
    pub fn fbm(&self, p: Vec3, octaves: u32, lacunarity: i32, gain: f32, tile: i32) -> f32 {
        let mut sum = 0.0;
        let mut amplitude = 0.5;
        let mut frequency = 1;
        let mut norm = 0.0;
        for octave in 0..octaves {
            let shifted = Noise::new(self.seed.wrapping_add(octave.wrapping_mul(0x51ed_270b)));
            let finer = p * crate::num::int(frequency);
            sum += (shifted.value(finer, tile.saturating_mul(frequency)) * 2.0 - 1.0) * amplitude;
            norm += amplitude;
            amplitude *= gain;
            frequency = frequency.saturating_mul(lacunarity);
        }
        sum / norm.max(1e-6)
    }
}

/// A gradient of colours over 0..1, sRGB-encoded stops (made linear where
/// they are drawn: `surface` in `volume.wgsl`).
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub stops: Vec<(f32, [f32; 3])>,
}

impl Palette {
    pub fn new(stops: Vec<(f32, [f32; 3])>) -> Self {
        let mut stops = stops;
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self { stops }
    }

    /// The palette with every stop's hue turned `degrees`.
    pub fn turned(mut self, degrees: f32) -> Self {
        for (_, colour) in &mut self.stops {
            *colour = turn_hue_srgb(*colour, degrees);
        }
        self
    }

    pub fn at(&self, t: f32) -> [f32; 3] {
        let t = t.clamp(0.0, 1.0);
        let Some(first) = self.stops.first() else {
            return [0.5; 3];
        };
        if t <= first.0 {
            return first.1;
        }
        for pair in self.stops.windows(2) {
            let &[(t0, c0), (t1, c1)] = pair else {
                continue;
            };
            if t <= t1 {
                let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
                return [
                    c0[0] + (c1[0] - c0[0]) * f,
                    c0[1] + (c1[1] - c0[1]) * f,
                    c0[2] + (c1[2] - c0[2]) * f,
                ];
            }
        }
        self.stops.last().map_or([0.5; 3], |s| s.1)
    }
}

/// sRGB transfer, one channel: encoded (0..1) to linear.
pub fn srgb_to_linear(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).ppowf(2.4)
    }
}

/// sRGB transfer, one channel: linear to encoded (0..1).
pub fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.ppowf(1.0 / 2.4) - 0.055
    }
}

/// Linear RGB to OKLCH: lightness 0..1, chroma (~0..0.37), hue in degrees.
/// `OKLab` rather than CIELAB for anything that picks by hue: its hue angle is
/// even around the wheel, where CIELAB's blues bend toward purple.
pub fn linear_to_oklch(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|v| v.max(0.0));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let lightness = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    [
        lightness,
        a.phypot(b),
        b.patan2(a).to_degrees().rem_euclid(360.0),
    ]
}

/// OKLCH to linear RGB. Out-of-gamut colours are brought in by lowering
/// chroma at the same lightness and hue, never by clipping a channel --
/// clipping shifts the hue, which is the one thing a picked colour must
/// keep.
pub fn oklch_to_linear([lightness, chroma, hue]: [f32; 3]) -> [f32; 3] {
    let to_rgb = |chroma: f32| {
        let (sin, cos) = hue.to_radians().psin_cos();
        let (a, b) = (chroma * cos, chroma * sin);
        let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).ppowi(3);
        let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).ppowi(3);
        let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).ppowi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    };
    let in_gamut = |rgb: [f32; 3]| rgb.iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v));
    if in_gamut(to_rgb(chroma)) {
        return to_rgb(chroma).map(|v| v.clamp(0.0, 1.0));
    }
    // Bisect on chroma: zero chroma is grey, always in gamut for 0..1
    // lightness.
    let (mut inside, mut outside) = (0.0_f32, chroma);
    for _ in 0..24 {
        let mid = (inside + outside) * 0.5;
        if in_gamut(to_rgb(mid)) {
            inside = mid;
        } else {
            outside = mid;
        }
    }
    to_rgb(inside).map(|v| v.clamp(0.0, 1.0))
}

/// A linear RGB colour with its hue turned `degrees` round the OKLCH
/// wheel, its lightness and chroma kept. No turn returns it untouched.
pub fn turn_hue_linear(c: [f32; 3], degrees: f32) -> [f32; 3] {
    if degrees == 0.0 {
        return c;
    }
    let [lightness, chroma, hue] = linear_to_oklch(c);
    oklch_to_linear([lightness, chroma, (hue + degrees).rem_euclid(360.0)])
}

/// An sRGB colour with its hue turned as [`turn_hue_linear`] turns it.
pub fn turn_hue_srgb(c: [f32; 3], degrees: f32) -> [f32; 3] {
    if degrees == 0.0 {
        return c;
    }
    turn_hue_linear(c.map(srgb_to_linear), degrees).map(linear_to_srgb)
}
