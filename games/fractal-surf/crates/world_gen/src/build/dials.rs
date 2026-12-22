//! A region's dials: how this visit to its world differs from the last.
//!
//! A world is authored once -- its layout, palettes, light and sky -- and a
//! long journey meets it more than once. The dials are drawn from the region's
//! seed and turn the authored world into this visit's: the time of day it
//! is seen at, how its palette is shifted, and how large and how dense its
//! structures are built. The light and grade are transformed here (the
//! region's sky is made from them, `world::Sky`), for
//! every world; a world's interior field reads the scale and density
//! (`volume::Visit`).

use crate::content::BiomeLighting;

use super::tint::Tint;
use super::volume::Vary;
use super::world::WorldGrade;
use crate::rng::unit_hash;
use crate::num::Portable;

/// The time of day a region is seen at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeOfDay {
    /// As the world was authored.
    Authored,
    /// A low pink-gold sun, cool shadows.
    Dawn,
    /// A high white sun, short shadows, the sky at its clearest.
    Noon,
    /// A low amber sun, long shadows, everything warm and saturated.
    Golden,
    /// A low red sun, the sky deepening to violet.
    Dusk,
    /// The sun just gone: deep blue light, the first stars.
    BlueHour,
    /// Moonlight and stars; the world's own lights carry it.
    Night,
}

/// How this visit to a world differs from the last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dials {
    pub time: TimeOfDay,
    /// How the palette, sky and grade are coloured (`tint`).
    pub tint: Tint,
    /// How large structures are built: 1 as authored.
    pub scale: f32,
    /// How densely structures stand: 1 as authored.
    pub density: f32,
    /// How a world's field takes its own parameters this visit
    /// (`volume::Visit::vary`), and the seed it rolls them from: the
    /// region's.
    pub rolls: Vary,
    pub seed: u64,
}

impl Dials {
    /// The dials of a region, drawn from its seed.
    pub fn of(region_seed: u64) -> Self {
        let roll = |salt: u64| unit_hash(region_seed, 0xD1A1_0000 ^ salt);
        let time = match roll(1) {
            r if r < 0.24 => TimeOfDay::Authored,
            r if r < 0.36 => TimeOfDay::Dawn,
            r if r < 0.47 => TimeOfDay::Noon,
            r if r < 0.59 => TimeOfDay::Golden,
            r if r < 0.72 => TimeOfDay::Dusk,
            r if r < 0.84 => TimeOfDay::BlueHour,
            _ => TimeOfDay::Night,
        };
        Self {
            time,
            tint: Tint::rolled(roll),
            scale: 0.7 + 0.8 * roll(4),
            density: 0.55 + 0.45 * roll(5),
            rolls: Vary::Rolled,
            seed: region_seed,
        }
    }

    /// The authored light, at this visit's time of day, its sky's colours
    /// turned with the palette, and its fill the sky's (`sky_light`).
    pub fn light(&self, light: BiomeLighting) -> BiomeLighting {
        let light = sky_light(self.timed_light(light));
        let turn = |c: [f32; 3]| self.tint.linear(c);
        let [r, g, b] = turn([light.fog_color[0], light.fog_color[1], light.fog_color[2]]);
        BiomeLighting {
            sky_zenith: turn(light.sky_zenith),
            sky_horizon: turn(light.sky_horizon),
            fog_color: [r, g, b, light.fog_color[3]],
            ..light
        }
    }

    fn timed_light(&self, light: BiomeLighting) -> BiomeLighting {
        let Some(look) = self.time.look() else {
            return light;
        };
        let mix = |a: f32, b: f32| a + (b - a) * look.weight;
        let mix3 = |a: [f32; 3], b: [f32; 3]| [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])];
        let tint3 = |a: [f32; 3], t: [f32; 3]| mix3(a, [a[0] * t[0], a[1] * t[1], a[2] * t[2]]);
        // The sun keeps its bearing and drops to the time's elevation.
        let [x, y, z] = light.sun_direction;
        let flat = (x * x + z * z).sqrt().max(1e-3);
        let authored_elevation = (-y).patan2(flat);
        let elevation = mix(authored_elevation, look.elevation.to_radians());
        let sun_direction = [
            x / flat * elevation.pcos(),
            -elevation.psin(),
            z / flat * elevation.pcos(),
        ];
        BiomeLighting {
            sun_direction,
            sun_color: tint3(light.sun_color, look.sun),
            sun_illuminance: mix(light.sun_illuminance, light.sun_illuminance * look.sun_gain),
            fill_color: tint3(light.fill_color, look.fill),
            fill_illuminance: mix(
                light.fill_illuminance,
                light.fill_illuminance * look.fill_gain,
            ),
            ambient_color: tint3(light.ambient_color, look.fill),
            ambient_brightness: mix(
                light.ambient_brightness,
                light.ambient_brightness * look.fill_gain,
            ),
            fog_color: {
                let [r, g, b] = tint3(
                    [light.fog_color[0], light.fog_color[1], light.fog_color[2]],
                    look.horizon,
                );
                [r, g, b, light.fog_color[3]]
            },
            sky_zenith: tint3(light.sky_zenith, look.zenith),
            sky_horizon: tint3(light.sky_horizon, look.horizon),
            exposure_ev100: light.exposure_ev100 + look.exposure * look.weight,
            ..light
        }
    }

    /// The authored grade, at this visit's time of day, leaned the visit's
    /// way.
    pub fn grade(&self, grade: WorldGrade) -> WorldGrade {
        self.tint.grade(self.timed_grade(grade))
    }

    fn timed_grade(&self, grade: WorldGrade) -> WorldGrade {
        let Some(look) = self.time.look() else {
            return grade;
        };
        let mix = |a: f32, b: f32| a + (b - a) * look.weight;
        WorldGrade {
            bloom: mix(grade.bloom, grade.bloom + look.bloom),
            temperature: mix(grade.temperature, look.temperature),
            saturation: mix(grade.saturation, grade.saturation * look.saturation),
            ..grade
        }
    }
}

/// The most the fill may be of the sun. A fill brighter than this lights a
/// face turned from the sun nearly as well as one facing it, and the forms
/// go flat.
const FILL_OF_SUN: f32 = 0.25;

/// `light` with its fill as the sky's light: the fill is the sky filling
/// the shadows, a light from one side that reaches every face turned its
/// way whatever stands between. Of it, at most a quarter of the sun stays
/// that light; the whole of it also comes from the sky on every side, as
/// the ambient, which the world's occlusion takes from its hollows. So
/// ridges catch the light, hollows hold shadow, and a face turned from both
/// lights is still seen. A dome of sky lighting a level face with the
/// fill's illuminance lights a wall with half of it: the ambient (a
/// luminance, as Bevy takes it) is that half over pi.
fn sky_light(light: BiomeLighting) -> BiomeLighting {
    BiomeLighting {
        fill_illuminance: light
            .fill_illuminance
            .min(light.sun_illuminance * FILL_OF_SUN),
        ambient_brightness: light.ambient_brightness
            + light.fill_illuminance / std::f32::consts::TAU,
        ..light
    }
}

/// The furthest a palette is turned, degrees.
pub const MAX_HUE_SHIFT: f32 = 50.0;

/// What a time of day does to a world: tints are multipliers on the
/// authored colours, blended in by `weight`, so a world keeps its own
/// character at any hour.
struct TimeLook {
    weight: f32,
    /// The sun's elevation, degrees.
    elevation: f32,
    sun: [f32; 3],
    sun_gain: f32,
    fill: [f32; 3],
    fill_gain: f32,
    zenith: [f32; 3],
    horizon: [f32; 3],
    /// Exposure shift, EV100: lower is brighter.
    exposure: f32,
    bloom: f32,
    temperature: f32,
    saturation: f32,
}

impl TimeOfDay {
    fn look(self) -> Option<TimeLook> {
        Some(match self {
            Self::Authored => return None,
            Self::Dawn => TimeLook {
                weight: 0.65,
                elevation: 9.0,
                sun: [1.0, 0.78, 0.68],
                sun_gain: 0.65,
                fill: [0.85, 0.88, 1.1],
                fill_gain: 0.85,
                zenith: [0.8, 0.85, 1.05],
                horizon: [1.12, 0.92, 0.95],
                exposure: -0.4,
                bloom: 0.04,
                temperature: 0.1,
                saturation: 1.03,
            },
            Self::Noon => TimeLook {
                weight: 0.6,
                elevation: 68.0,
                sun: [1.0, 0.98, 0.95],
                sun_gain: 1.15,
                fill: [1.0, 1.0, 1.04],
                fill_gain: 1.0,
                zenith: [0.92, 1.0, 1.12],
                horizon: [1.04, 1.05, 1.08],
                exposure: 0.3,
                bloom: -0.02,
                temperature: -0.04,
                saturation: 1.05,
            },
            Self::Golden => TimeLook {
                weight: 0.7,
                elevation: 13.0,
                sun: [1.0, 0.8, 0.52],
                sun_gain: 0.85,
                fill: [0.95, 0.88, 0.98],
                fill_gain: 0.9,
                zenith: [0.92, 0.92, 1.0],
                horizon: [1.18, 1.0, 0.78],
                exposure: -0.3,
                bloom: 0.06,
                temperature: 0.18,
                saturation: 1.12,
            },
            Self::BlueHour => TimeLook {
                weight: 0.8,
                elevation: 2.0,
                sun: [0.65, 0.72, 1.0],
                sun_gain: 0.12,
                fill: [0.7, 0.8, 1.15],
                fill_gain: 0.5,
                zenith: [0.3, 0.38, 0.8],
                horizon: [0.55, 0.58, 0.98],
                exposure: -1.0,
                bloom: 0.12,
                temperature: -0.25,
                saturation: 0.95,
            },
            Self::Dusk => TimeLook {
                weight: 0.65,
                elevation: 5.0,
                sun: [1.0, 0.6, 0.4],
                sun_gain: 0.55,
                fill: [0.92, 0.8, 1.1],
                fill_gain: 0.75,
                zenith: [0.62, 0.55, 0.88],
                horizon: [1.12, 0.85, 0.78],
                exposure: -0.6,
                bloom: 0.05,
                temperature: 0.18,
                saturation: 1.0,
            },
            Self::Night => TimeLook {
                weight: 0.85,
                elevation: 40.0,
                sun: [0.62, 0.72, 1.0],
                sun_gain: 0.07,
                fill: [0.6, 0.66, 1.0],
                fill_gain: 0.22,
                zenith: [0.08, 0.09, 0.16],
                horizon: [0.2, 0.22, 0.32],
                exposure: -1.3,
                bloom: 0.2,
                temperature: -0.15,
                saturation: 0.8,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_time_of_day_is_drawn() {
        let times: std::collections::HashSet<_> = (0..200)
            .map(|seed| format!("{:?}", Dials::of(seed).time))
            .collect();
        assert_eq!(times.len(), 7, "every time of day is drawn");
    }

    /// In every world at every time of day the sun leads: the fill is at
    /// most a quarter of it, and the sky lights a face turned from both
    /// with no less than it did before the fill was held back.
    #[test]
    fn the_sun_leads_and_the_sky_fills() {
        for kit in crate::content::ALL_BIOME_KITS {
            for seed in 0..64 {
                let dials = Dials::of(seed);
                let timed = dials.timed_light(kit.lighting());
                let light = dials.light(kit.lighting());
                assert!(
                    light.fill_illuminance <= light.sun_illuminance * FILL_OF_SUN + 1e-3,
                    "{kit:?} at {:?}: fill {} for sun {}",
                    dials.time,
                    light.fill_illuminance,
                    light.sun_illuminance
                );
                assert!(
                    light.ambient_brightness > timed.ambient_brightness,
                    "{kit:?} at {:?}",
                    dials.time
                );
            }
        }
    }
}
