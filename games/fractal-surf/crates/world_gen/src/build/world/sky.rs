//! A region's sky and post grade, and how each blends.
//!
//! The sky is a fractal drawn by the game's sky shader (`sky.wgsl`) in
//! every direction. What a region decides is which fractal, its shape and
//! the cosine palette it is coloured from; the palette is made from the
//! region's own palette and light (`Sky::of`), so the sky belongs to the
//! world under it.

use crate::content::BiomeLighting;
use crate::rng::{pick, unit_hash};
use crate::art::field::{Palette, srgb_to_linear};
use crate::num::Portable;

/// A cosine palette (Quilez): `a + b * cos(2π (c t + d))` per channel,
/// linear RGB in display units. Made by [`CosinePalette::around`], it turns
/// a colour round the grey axis as `t` runs, so `t` and `t + 0.5` are
/// complementary: every accent comes with its opposite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CosinePalette {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub c: [f32; 3],
    pub d: [f32; 3],
}

/// `f` of each pair of channels of `a` and `b`.
fn zip3(a: [f32; 3], b: [f32; 3], f: impl Fn(f32, f32) -> f32) -> [f32; 3] {
    let ([a0, a1, a2], [b0, b1, b2]) = (a, b);
    [f(a0, b0), f(a1, b1), f(a2, b2)]
}

/// `a` eased toward `b` by `t`.
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    zip3(a, b, |a, b| a + (b - a) * t)
}

impl CosinePalette {
    /// The palette whose `t = 0` has `colour`'s hue, swung from grey by
    /// `vivid` times the colour's own brightness, whatever its saturation,
    /// turning once round the hue wheel per unit of `t`. Its mean, `a`,
    /// keeps a little of the colour's own hue.
    pub fn around(colour: [f32; 3], vivid: f32) -> Self {
        let grey = (colour[0] + colour[1] + colour[2]) / 3.0;
        let e = colour.map(|c| c - grey);
        // The colour's offset from grey in an orthonormal basis of the
        // plane across the grey axis: its hue angle and its reach.
        let u = (2.0 * e[0] - e[1] - e[2]) / 6.0_f32.sqrt();
        let v = (e[1] - e[2]) / 2.0_f32.sqrt();
        let angle = v.patan2(u) / std::f32::consts::TAU;
        let reach = grey * vivid;
        // A vector of length r across the grey axis has channels
        // r·sqrt(2/3)·cos(θ - 2πi/3).
        let swing = reach * (2.0_f32 / 3.0).sqrt();
        Self {
            a: e.map(|c| grey * 0.75 + c * 0.3),
            b: [swing; 3],
            c: [1.0; 3],
            d: [angle, angle - 1.0 / 3.0, angle + 1.0 / 3.0].map(|d| d.rem_euclid(1.0)),
        }
    }

    pub fn at(&self, t: f32) -> [f32; 3] {
        let phase = zip3(self.c, self.d, |c, d| std::f32::consts::TAU * (c * t + d));
        let wave = phase.map(Portable::pcos);
        zip3(self.a, zip3(self.b, wave, |b, w| b * w), |a, bw| {
            (a + bw).max(0.0)
        })
    }

    /// Eased toward `other` by `t`, each phase the short way round.
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let d = zip3(self.d, other.d, |from, to| {
            let step = (to - from + 0.5).rem_euclid(1.0) - 0.5;
            (from + step * t).rem_euclid(1.0)
        });
        Self {
            a: mix3(self.a, other.a, t),
            b: mix3(self.b, other.b, t),
            c: mix3(self.c, other.c, t),
            d,
        }
    }
}

/// The fractal a sky is drawn as (`sky.wgsl`, `family`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkyFractal {
    /// A hyperbolic tiling of the dome, its rim at the horizon, flowing.
    Hyperbolic,
    /// A mandala: the dome folded into sectors round the zenith and an
    /// iterated fold inside.
    Kaleidoscope,
    /// A domain-warped noise field, its level lines lit.
    Warp,
    /// A Mandelbox seen from inside, glowing where its folds pass near.
    Mandelbox,
    /// Packed spheres of an Apollonian gasket, all round.
    Apollonian,
    /// Kali's set: nebulae of folded space.
    Kaliset,
}

impl SkyFractal {
    pub const ALL: [Self; 6] = [
        Self::Hyperbolic,
        Self::Kaleidoscope,
        Self::Warp,
        Self::Mandelbox,
        Self::Apollonian,
        Self::Kaliset,
    ];

    /// The number the sky shader branches on.
    pub const fn code(self) -> f32 {
        match self {
            Self::Hyperbolic => 0.0,
            Self::Kaleidoscope => 1.0,
            Self::Warp => 2.0,
            Self::Mandelbox => 3.0,
            Self::Apollonian => 4.0,
            Self::Kaliset => 5.0,
        }
    }
}

/// A region's sky: its fractal and shape, the palette it cycles through,
/// and the colour it settles to at the horizon, which the fog takes too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sky {
    pub fractal: SkyFractal,
    /// The fractal's own parameters, each 0 to 1; the shader maps them.
    pub shape: [f32; 4],
    pub palette: CosinePalette,
    /// The sky at the horizon, linear RGB in display units: the fog's
    /// colour, so the far world dissolves into the sky.
    pub horizon: [f32; 3],
    /// How fast its hue swings round the world's and back, swings a
    /// second.
    pub flow: f32,
    /// How bright the folds' edges burn, in the complementary hue.
    pub glow: f32,
}

impl Sky {
    /// What draws before any region is known: a violet hyperbolic dome.
    pub const DEFAULT: Self = Self {
        fractal: SkyFractal::Hyperbolic,
        shape: [0.5; 4],
        palette: CosinePalette {
            a: [0.1, 0.06, 0.14],
            b: [0.08; 3],
            c: [1.0; 3],
            d: [0.8, 0.47, 0.13],
        },
        horizon: [0.14, 0.08, 0.2],
        flow: 0.015,
        glow: 0.5,
    };

    /// The sky over a region seen in `light`, its world painted from
    /// `palette` (sRGB stops), rolled from `seed`. Its hue is the world's,
    /// leaned toward the light's sky (which carries the time of day and the
    /// visit's tint); its brightness is the light's sky's, so a night
    /// region is a dark sky with bright folds and noon a pale one. It is
    /// quieter than the world: less saturated than its paint (`vivid`
    /// under 1) and its folds burning softly, so the world is the most
    /// saturated thing in view and its forms read against it.
    pub fn of(palette: &Palette, light: &BiomeLighting, seed: u64) -> Self {
        let roll = |salt: u64| unit_hash(seed, 0x5C1E_0000 ^ salt);
        let world = palette.at(0.65 + 0.3 * roll(1)).map(srgb_to_linear);
        let lit_sky = mix3(light.sky_zenith, light.sky_horizon, 0.6);
        let luminance = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        // The world's hue at the light's brightness.
        let level = luminance(lit_sky).clamp(0.025, 0.45);
        let hue = mix3(world, lit_sky, 0.3);
        let scale = level / luminance(hue).max(1e-3);
        let colour = hue.map(|c| c * scale);
        let palette = CosinePalette::around(colour, 0.45 + 0.3 * roll(2));
        // The horizon: the palette's own colour, a step brighter than the
        // sky's mean, as a real sky is near the horizon.
        let horizon = mix3(palette.a, palette.at(0.0), 0.5).map(|c| c * 1.15);
        let fractal = pick(&SkyFractal::ALL, roll(3)).unwrap_or(SkyFractal::Hyperbolic);
        Self {
            fractal,
            shape: [roll(4), roll(5), roll(6), roll(7)],
            palette,
            horizon,
            flow: 1.0 / (45.0 + 60.0 * roll(8)),
            glow: 0.35 + 0.3 * roll(9),
        }
    }

    /// The sky straight up, for what reflects it.
    pub fn zenith(&self) -> [f32; 3] {
        self.palette.a
    }

    /// Eased toward `other` by `t`. The fractal itself cannot ease: it is
    /// `other`'s from halfway (the game crossfades two fractals instead).
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Self {
            fractal: if t >= 0.5 {
                other.fractal
            } else {
                self.fractal
            },
            shape: {
                let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (self.shape, other.shape);
                [m(a0, b0), m(a1, b1), m(a2, b2), m(a3, b3)]
            },
            palette: self.palette.lerp(&other.palette, t),
            horizon: mix3(self.horizon, other.horizon, t),
            flow: m(self.flow, other.flow),
            glow: m(self.glow, other.glow),
        }
    }
}

/// A world's post-processing grade: what the camera does to the finished
/// frame while the player is in this world. Data here, applied and blended
/// by the game's lighting follower at the lighting rate, as the sky is.
/// Every field is a float so two grades blend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldGrade {
    /// Bloom intensity, 0 (off) to ~0.35 (the void worlds' neon).
    pub bloom: f32,
    /// Post-tonemap exposure bias. Small: the exposure regime is owned by
    /// the biome lighting; this only nudges a world hotter or dimmer.
    pub exposure: f32,
    /// White-balance shift, -1 (cool) to 1 (warm).
    pub temperature: f32,
    /// Green-magenta tint, -1 to 1.
    pub tint: f32,
    /// Post-tonemap saturation, 1 = untouched.
    pub saturation: f32,
    /// Midtone contrast, 1 = untouched.
    pub contrast: f32,
}

impl WorldGrade {
    /// The neutral grade: what the game renders with no world in reach.
    pub const DEFAULT: Self = Self {
        bloom: 0.12,
        exposure: 0.0,
        temperature: 0.0,
        tint: 0.0,
        saturation: 1.0,
        contrast: 1.0,
    };

    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Self {
            bloom: m(self.bloom, other.bloom),
            exposure: m(self.exposure, other.exposure),
            temperature: m(self.temperature, other.temperature),
            tint: m(self.tint, other.tint),
            saturation: m(self.saturation, other.saturation),
            contrast: m(self.contrast, other.contrast),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palette made round a colour starts at it and turns to its
    /// complement halfway: the accent and its opposite.
    #[test]
    fn a_palette_turns_from_its_colour_to_its_complement() {
        let colour = [0.4, 0.1, 0.05];
        let palette = CosinePalette::around(colour, 1.0);
        let start = palette.at(0.0);
        let half = palette.at(0.5);
        // Redder than it is blue at the start, bluer than red halfway.
        assert!(start[0] > start[2] + 0.1, "{start:?}");
        assert!(half[2] > half[0] + 0.1, "{half:?}");
        // Halfway is the start mirrored through the mean.
        for i in 0..3 {
            let mirrored = (2.0 * palette.a[i] - start[i]).max(0.0);
            assert!((half[i] - mirrored).abs() < 1e-4, "{half:?} vs {start:?}");
        }
    }

    /// Regions far apart see different skies: every fractal is drawn, and
    /// their palettes differ.
    #[test]
    fn regions_roll_every_fractal() {
        let palette = Palette::new(vec![(0.0, [0.1, 0.2, 0.5]), (1.0, [0.9, 0.6, 0.3])]);
        let light = crate::content::BiomeKit::Nebula.lighting();
        let skies: Vec<Sky> = (0..200)
            .map(|seed| Sky::of(&palette, &light, seed))
            .collect();
        for fractal in SkyFractal::ALL {
            assert!(
                skies.iter().any(|sky| sky.fractal == fractal),
                "{fractal:?}"
            );
        }
        assert!(
            skies
                .iter()
                .all(|sky| sky.horizon.iter().all(|c| c.is_finite() && *c >= 0.0))
        );
    }
}
