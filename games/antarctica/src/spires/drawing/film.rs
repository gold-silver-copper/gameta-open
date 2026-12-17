//! Field film. A shutter press resolves the scene (before the ground glass
//! and lettering) at twice the paper resolution. Separate the colours once;
//! the negative is then discarded. The folio keeps only runs of flat ink.
use super::{HEIGHT, WIDTH, Wash};
use crate::render::View;
use glam::Vec3;
use gpu::{Color, rgb, wgpu::TextureFormat};

pub const SIZE: [u32; 2] = [(WIDTH * 2) as u32, (HEIGHT * 2) as u32];

// film_alpha in land.wgsl emits 16d + m, where d is an integer in
// 0..=15 and m in 0..=3. After 4x MSAA, rounding the mean to a byte
// cannot carry m into the density sum. Never average *codes* again:
// keep that sum for each pixel of the 2x2 reduction. Alpha from opaque
// fittings (255) saturates; an ambiguous dye falls back to optical RGB.
const _: () = assert!(crate::render::SAMPLES == 4);
const FULL: u8 = 4 * 4 * 15;

fn density(alpha: u8) -> u8 {
    (alpha >> 2).min(4 * 15)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ink {
    Sky,
    Sea,
    Ice,
    Snow,
    Rock,
    Optical,
}

impl Ink {
    fn read(alpha: u8) -> Self {
        match alpha {
            0 => Self::Sky,
            // Partial coverage cannot be assigned a confident material.
            16..=243 if alpha & 12 == 0 => match alpha & 3 {
                0 => Self::Sea,
                1 => Self::Ice,
                2 => Self::Snow,
                _ => Self::Rock,
            },
            _ => Self::Optical,
        }
    }
}

#[derive(Clone, Copy)]
struct Sample {
    ink: Ink,
    density: u8,
    glint: f32,
    value: f32,
    red: f32,
    blue: f32,
}

// Normalise the channel order of a platform surface and the scripted
// surface. A non-sRGB attachment holds linear light, not display values.
fn samples(bytes: &[u8], format: TextureFormat) -> Option<Vec<Sample>> {
    use TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
    let bgr = match format {
        Rgba8Unorm | Rgba8UnormSrgb => false,
        Bgra8Unorm | Bgra8UnormSrgb => true,
        _ => return None,
    };
    if bytes.len() != WIDTH * HEIGHT * 16 {
        return None;
    }
    let channel = |v: u16| {
        let t = f32::from(v) / 4.;
        if format.is_srgb() {
            t
        } else if t < 0.8 {
            t * 12.92
        } else {
            255. * (1.055 * (t / 255.).powf(1. / 2.4) - 0.055)
        }
    };
    let mut out = Vec::with_capacity(WIDTH * HEIGHT);
    for pair in bytes.as_chunks::<{ WIDTH * 16 }>().0 {
        let (top, bottom) = pair.split_at(WIDTH * 8);
        for (a, b) in top.as_chunks::<8>().0.iter().zip(bottom.as_chunks::<8>().0) {
            let mut channels = [0_u16; 4];
            let mut strength = 0;
            let mut ink = None;
            let mut peak = 0;
            for pixel in a.as_chunks::<4>().0.iter().chain(b.as_chunks::<4>().0) {
                let &[_, green, _, mask] = pixel;
                let dye = Ink::read(mask);
                ink = Some(if ink.is_none_or(|previous| previous == dye) {
                    dye
                } else {
                    Ink::Optical
                });
                strength += density(mask);
                peak = peak.max(green);
                for (sum, &v) in channels.iter_mut().zip(pixel) {
                    *sum += u16::from(v);
                }
            }
            let [mut r, g, mut b, _] = channels.map(channel);
            if bgr {
                std::mem::swap(&mut r, &mut b);
            }
            out.push(Sample {
                ink: ink?,
                density: strength,
                glint: channel(u16::from(peak) * 4) - g,
                value: 0.22 * r + 0.68 * g + 0.10 * b,
                red: r - g,
                blue: b - g,
            });
        }
    }
    Some(out)
}

struct Stock {
    dark: f32,
    span: f32,
    dawn: f32,
    night: f32,
    air: f32,
    key: Color,
    mid: Color,
    light: Color,
}

impl Stock {
    fn new(samples: &[Sample], view: &View) -> Self {
        let sun = view.sun_disc_elevation;
        let toward = (-view.axes.z_axis).dot(view.sun_disc).clamp(0., 1.);
        let sight = (view.haze - 400.).max(0.);
        // A little latitude in the exposure for white-on-white ridges.
        // Don't print the last traces of a whiteout as solid mountains.
        let mut values: Vec<_> = samples.iter().map(|s| s.value as u8).collect();
        values.sort_unstable();
        let tail = values.len() / 50;
        let low = f32::from(values.get(tail).copied().unwrap_or(0));
        let high = f32::from(values.iter().rev().nth(tail).copied().unwrap_or(255));
        let dawn = ((16. - sun) / 7.).clamp(0., 1.) * (0.15 + 0.85 * toward);
        let night = ((-sun - 3.) / 11.).clamp(0., 1.);
        let key = rgb(0x10233d)
            .mix(rgb(0x351f44), dawn)
            .mix(rgb(0x0a1631), night);
        let mid = rgb(0x50809b)
            .mix(rgb(0xa96267), dawn)
            .mix(rgb(0x496491), night);
        let light = rgb(0xcae7dc)
            .mix(rgb(0xffc270), dawn)
            .mix(rgb(0x72cfba), night);
        Self {
            dark: low,
            span: high - low,
            dawn,
            night,
            key,
            mid,
            light,
            air: sight / (sight + 1100.),
        }
    }

    fn print(&self, s: Sample, ray: Vec3, sun: Vec3, row: usize) -> Color {
        let normal = ((s.value - self.dark) / self.span.max(52.)).clamp(0., 1.);
        let weight = self.air * 0.72 * (self.span / 52.).min(1.);
        let value = (s.value / 255.) * (1. - weight) + weight * normal;
        let steps = |v: f32| (v.clamp(0., 1.) * 10.).round() * 0.1;
        let shade = steps(value);
        let (key, mid, light) = (self.key, self.mid, self.light);
        let paper = rgb(0xfff3d4);
        let tint = |t: f32| {
            if t <= 0.5 {
                key.mix(mid, 2. * t)
            } else if t < 0.85 {
                mid.mix(light, (t - 0.5) / 0.35)
            } else {
                light.mix(paper, (t - 0.85) / 0.15)
            }
        };
        // Far relief returns to the colour of the sky. Exposing a
        // material mask at full strength revealed peaks through fog.
        let atmosphere = || {
            if self.night > 0.6 {
                // Judge green by saturation: through a curtain of aurora
                // even the almost-white moon has a green cast.
                if s.red < -9. && s.red < -0.1 * s.value && s.blue < 6. {
                    return key.mix(rgb(0x6bd2b4), steps(1.2 * value));
                }
                // Auto-exposure can push the moon's halo to paper white.
                // Reserve the last inks for actual highlights. A sharp
                // glint lifts a faint star, never darkens the disc.
                let tone = steps((value * 1.4).min(0.45 + 0.0035 * s.value));
                if s.ink == Ink::Sky && s.glint > 21. && tone < 0.9 {
                    return rgb(0x9ccfdf);
                }
                return tint(tone);
            }
            let sky = 0.12 + 0.74 * value + 0.13 * (0.6 - ray.y);
            let warm = 0.72 - 1.03 * ray.y + 0.48 * (value - 0.7);
            tint(steps(sky + (warm - sky) * self.dawn))
        };
        // land.wgsl packs ink and transmittance into linear alpha.
        // Only uncovered sky receives the disc. Mixed strokes use RGB.
        let pigment = match s.ink {
            Ink::Sky if self.night > 0.6 => atmosphere(),
            Ink::Sky => {
                let chord = ray.distance(sun);
                if chord < 0.012 && sun.y > -0.02 {
                    paper
                } else {
                    let base = atmosphere();
                    let glow = steps((1. - chord * 5.5).max(0.) * self.dawn);
                    base.mix(rgb(0xffce79), glow * 0.8)
                }
            }
            Ink::Sea => {
                // The rough sea scatters the reflection much farther
                // vertically than horizontally. Break the path in strips.
                let broken = ((row * 7) % 17) as f32 / 17.;
                let across = (ray.x * sun.z - ray.z * sun.x).abs();
                if sun.y > 0.
                    && ray.reflect(Vec3::Y).dot(sun) > 0.98
                    && across < 0.006 + 0.021 * broken
                    && row % 4 != 1
                {
                    if across < 0.011 {
                        rgb(0xffd47d)
                    } else {
                        rgb(0xe78250)
                    }
                } else {
                    key.mix(mid, shade * 0.53)
                }
            }
            Ink::Ice => rgb(0x133457).mix(rgb(0x89d8dc), shade),
            Ink::Snow => {
                tint(steps(value * 0.89 + 0.11)).mix(paper, 0.15 * self.dawn * (1. - self.night))
            }
            Ink::Rock => key.mix(mid, steps(1.45 * value)),
            Ink::Optical if s.red > 26. => {
                let warm = if -s.blue > s.red * 1.25 {
                    rgb(0xe5a646)
                } else {
                    rgb(0xe6572e)
                };
                key.mix(warm, (1.75 * shade).min(1.))
                    .mix(paper, ((shade - 0.68) * 2.4).clamp(0., 1.))
            }
            Ink::Optical => tint(shade),
        };
        let pigment = if s.ink != Ink::Sky && s.density < FULL {
            atmosphere().mix(pigment, f32::from(s.density) / f32::from(FULL))
        } else {
            pigment
        };
        let veil = rgb(0x203154).mix(rgb(0xf6f3e7), (s.value / 16.).round() / 16.);
        veil.mix(pigment, self.air)
    }
}

pub(super) fn develop(bytes: &[u8], format: TextureFormat, view: &View) -> Option<Wash> {
    let samples = samples(bytes, format)?;
    let stock = Stock::new(&samples, view);
    let mut wash = Wash::blank();
    let lens = (0.5 * view.fov).tan();
    for (row, line) in samples.as_chunks::<WIDTH>().0.iter().enumerate().rev() {
        for (col, (column, sample)) in wash.columns.iter_mut().zip(line).enumerate() {
            let x = (2. * (col as f32 + 0.5) - WIDTH as f32) / HEIGHT as f32;
            let y = 1. - 2. * (row as f32 + 0.5) / HEIGHT as f32;
            let ray = view.axes * glam::vec3(x * lens, y * lens, -1.).normalize();
            Wash::lay(column, row, stock.print(*sample, ray, view.sun_disc, row));
        }
    }
    Some(wash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lunar_limb_is_not_a_dim_star_in_a_bright_halo() {
        let stock = Stock {
            dark: 8.,
            span: 52.,
            dawn: 0.,
            night: 1.,
            air: 1.,
            key: rgb(0x0a1631),
            mid: rgb(0x496491),
            light: rgb(0x72cfba),
        };
        let sky = |value, glint, red| {
            let sample = Sample {
                ink: Ink::Sky,
                density: 0,
                glint,
                value,
                red,
                blue: 0.,
            };
            let [r, g, b, _] = stock.print(sample, Vec3::Z, -Vec3::Y, 0).encoded();
            0.22 * r + 0.68 * g + 0.10 * b
        };
        // The air around the moon is bright but smooth. At its limb
        // the negative sees a brighter patch with a much sharper peak.
        assert!(sky(150., 45., 0.) > sky(80., 0., 0.));
        assert!(sky(150., 0., 0.) >= sky(150., 45., 0.));
        assert!(sky(35., 50., 0.) > sky(35., 0., 0.));
        assert!(sky(210., 0., -12.) > sky(120., 0., -35.));
    }

    #[test]
    fn material_does_not_print_through_opaque_air() {
        let stock = Stock {
            dark: 125.,
            span: 110.,
            dawn: 0.,
            night: 0.,
            air: 0.8,
            key: rgb(0x112244),
            mid: rgb(0x508090),
            light: rgb(0xaacca0),
        };
        let print = |ink, density| {
            stock.print(
                Sample {
                    value: 125.,
                    ink,
                    density,
                    glint: 0.,
                    red: 0.,
                    blue: 0.,
                },
                -Vec3::Z,
                Vec3::Y,
                1,
            )
        };
        let veiled = print(Ink::Sea, 0);
        for ink in [Ink::Snow, Ink::Rock, Ink::Optical] {
            assert_eq!(print(ink, 0), veiled);
        }
        assert_ne!(print(Ink::Snow, FULL), print(Ink::Rock, FULL));
    }

    #[test]
    fn partial_coverage_preserves_transmission_through_both_reductions() {
        // All possible sums across four terrain samples, including both
        // neighbours of the ideal resolve when it lies between bytes.
        for d in 0..=60_u16 {
            for ink in 0..=12 {
                let sum = 16 * d + ink;
                for alpha in [sum / 4, sum.div_ceil(4)] {
                    assert_eq!(u16::from(density(alpha as u8)), d);
                }
            }
        }
        // One faint snow sample out of sixteen, the rest fully veiled.
        // The old layout turned that 1/240 contribution into 3/15.
        let mut gray = [125, 125, 125, 1].repeat(WIDTH * HEIGHT * 4);
        gray[3] = (1 + 1 + 1 + 18) / 4;
        let edge = samples(&gray, TextureFormat::Rgba8UnormSrgb).unwrap();
        assert_eq!(edge[0].ink, Ink::Optical);
        assert_eq!(edge[0].density, 1);
        assert_eq!(edge[1].density, 0);
    }

    #[test]
    fn channel_order_and_mixed_coverage_do_not_change_the_subject() {
        use TextureFormat::{Bgra8UnormSrgb, Rgba8UnormSrgb};
        let rgba = [180, 75, 30, 0, 180, 75, 30, 241].repeat(WIDTH * HEIGHT * 2);
        let bgra = [30, 75, 180, 0, 30, 75, 180, 241].repeat(WIDTH * HEIGHT * 2);
        let a = samples(&rgba, Rgba8UnormSrgb).unwrap();
        let b = samples(&bgra, Bgra8UnormSrgb).unwrap();
        for (a, b) in a.iter().zip(b.iter()) {
            assert!(a.red > 0. && a.blue < 0. && a.red == b.red && a.blue == b.blue);
            // Sky next to glacier ice, not a strip of open water.
            assert_eq!(a.ink, Ink::Optical);
        }
        assert!(samples(&rgba[1..], Rgba8UnormSrgb).is_none());
    }
}
