//! The moving air over the Range, beyond the thermal columns themselves:
//! which ground heats first, the slow sink that feeds the columns, slope
//! and valley breezes, lee waves with their rotors, travelling gust lines
//! and the faster, veered flow above cloud base. Everything is a closed
//! form of place, height and time, so a sample at a later time is the
//! forecast and no weather needs saving.
use super::{REACH, Range, WIND, point};
use glam::{FloatExt, Vec2, Vec3, vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

/// What the sun is doing to the ground right now. `Day::sky` fills it in.
#[derive(Clone, Copy)]
pub struct Sky {
    /// Bearing towards the sun over the ground, scaled by its strength
    /// in [0, 1]. Zero from dusk to dawn.
    pub(crate) sun: Vec2,
    /// Surface heat balance in [-1, 1]: slopes warm by day, drain by night.
    pub(crate) balance: f32,
    /// Sunlight minus stored heat: positive in the morning, negative late.
    pub(crate) lead: f32,
    /// Fractional change in runoff since the annual mean.
    pub(crate) runoff: f32,
}

impl Sky {
    /// No slope breeze and every site alike, as before the first step.
    pub const CALM: Self = Self {
        sun: Vec2::ZERO,
        balance: 0.,
        lead: 0.,
        runoff: 0.,
    };
}

/// Distance between lee-wave crests. Compressed with the rest of the map.
const WAVELENGTH: f32 = 1100.;
/// Spacing of gust lines along the wind, and their speed over the ground.
const GUST_SPACING: f32 = 620.;
const GUST_SPEED: f32 = 6.5;

/// Share of the surrounding sink felt at distance `d` from a thermal axis:
/// none in the core, all of it beyond the column's reach.
pub(super) fn clear(d: f32) -> f32 {
    let edge = (1. - (d / REACH).powi(2)).max(0.);
    1. - edge * edge
}

/// Air between the columns settles to replace what they carry up. Nothing
/// near the ground, where a launch needs still air, and nothing above the
/// columns' tops.
pub(super) fn subsidence(h: f32) -> f32 {
    0.22 * h.smoothstep(60., 260.) * (1. - h / 1050.).max(0.)
}

/// Above the convective layer the wind strengthens and veers.
pub(super) fn aloft(flow: Vec2, h: f32) -> Vec2 {
    let jet = h.smoothstep(1150., 2400.);
    if jet <= 0. {
        return flow;
    }
    Vec2::from_angle(-0.3 * jet).rotate(flow) * (1. + 0.45 * jet)
}

impl Range {
    /// How well the ground at a thermal's foot turns sunlight into lift,
    /// about one. Low sun favours slopes that face it; dry rock answers
    /// the morning sun early and fades early, wet ground lags and lingers.
    pub(super) fn heater(self, foot: Vec2) -> f32 {
        let sky = self.sky;
        let day = sky.sun.length();
        if day <= 0. && sky.lead == 0. {
            return 1.;
        }
        let ground = self.terrain(foot);
        let dry = (ground.bed - ground.water_y).smoothstep(2., 70.)
            * (1. - 0.6 * self.air_fetch(foot, ground.bed));
        let step = sky.sun.normalize_or_zero() * 70.;
        let facing =
            ((self.relief(foot - step) - self.relief(foot + step)) / 140.).clamp(-0.5, 0.5);
        let aspect = 0.6 * facing * (1.5 - day) * (day / 0.4).min(1.);
        let quick = 0.75 * dry * sky.lead / (self.heat() + 0.25);
        let regional = crate::climate::at(self, foot).map_or(0., |c| {
            0.38 * (0.5 - c.rain) + 0.18 * (c.warmth - 0.5) + 0.08 * (c.stone - 0.5)
        });
        (1. + regional + aspect + 0.28 * day * (dry - 0.5) + quick).clamp(0.55, 1.45)
    }

    /// Anabatic flow up warmed slopes by day and a shallower, faster
    /// drainage down them at night, following the incline. The lowest
    /// metre and a half stays still for a perched or launching bird.
    pub(super) fn slope_wind(self, p: Vec2, h: f32) -> Vec3 {
        let drive = self.sky.balance;
        if drive == 0. || h <= 1.5 || h >= 150. {
            return Vec3::ZERO;
        }
        // A wider footprint higher up: the valley, not the boulder.
        let span = 28. + 0.5 * h;
        let rise = |v: Vec2| (self.relief(p + v * span) - self.relief(p - v * span)) / (2. * span);
        let grade = vec2(rise(Vec2::X), rise(Vec2::Y));
        let steep = grade.length();
        let (depth, speed) = if drive > 0. {
            let facing = -grade.dot(self.sky.sun) / steep.max(1e-3);
            (24., 2.2 * drive * (0.65 + 0.35 * facing.clamp(-1., 1.)))
        } else {
            (9., 3. * drive)
        };
        let jet = h / depth * (1. - h / depth).exp();
        let fade = h.smoothstep(1.5, 8.) * (1. - h.smoothstep(90., 150.));
        // Full strength from a one-in-four slope; gentler ground scales it.
        let gain = 4. / (4. * steep).max(1.);
        let pace = speed * jet * fade * gain / (1. + steep * steep).sqrt();
        point(grade * pace, steep * steep * pace)
    }

    /// Vertical air of the lee-wave train and the strength of the rotor
    /// turbulence beneath it. Relief upwind at quarter wavelengths drives a
    /// damped wave whose crests lean upwind with height; the weights sum to
    /// zero, so level ground and open water raise nothing. `here` is the
    /// relief under the sample.
    pub(super) fn lee_wave(self, p: Vec2, h: f32, here: f32) -> (f32, f32) {
        let wave = h.smoothstep(120., 420.) * (1. - h.smoothstep(2100., 3000.));
        let rotor = h.smoothstep(40., 160.) * (1. - h.smoothstep(220., 380.));
        if self.mountain <= 0. || wave + rotor <= 0. {
            return (0., 0.);
        }
        let step = WIND.normalize() * (0.25 * WAVELENGTH);
        let tilt = 0.0021 * h;
        let mut weights = [0f32; 6];
        let mut mean = 0.;
        for (j, w) in weights.iter_mut().enumerate() {
            let j = j as f32;
            *w = -(-0.3 * j).exp() * (j * FRAC_PI_2 + tilt).sin();
            mean += *w / 6.;
        }
        let mut forcing = 0.;
        for (j, w) in weights.iter().enumerate() {
            let height = if j == 0 {
                here
            } else {
                self.relief(p - step * j as f32)
            };
            forcing += (w - mean) * height;
        }
        let raw = 0.4 * self.prevailing().length() * TAU / WAVELENGTH * forcing;
        let w = raw / (1. + raw.abs() / 6.);
        (
            self.mountain * wave * w,
            0.8 * self.mountain * rotor * (w.abs() / 3.).min(1.),
        )
    }

    /// Gust lines sweeping downwind: a surge in [0, 1] that arrives sharply
    /// and dies away slowly, and the signed vertical air around its edge,
    /// rising ahead of the surge and settling behind. Lines bow across the
    /// wind and differ in strength; each fades to nothing before the next.
    pub(super) fn gust_line(self, p: Vec2, t: f32) -> (f32, f32) {
        let dir = WIND.normalize();
        let across = p.dot(dir.perp());
        let phase = (self.seed % 613) as f32 * 0.071;
        let bow = 90. * (across * 0.004 + phase).sin() + 40. * (across * 0.011 - 0.013 * t).sin();
        let s = (p.dot(dir) - GUST_SPEED * t + bow) / GUST_SPACING + phase;
        // At a fixed place `x` runs down from one to zero as a line passes.
        let x = s - s.floor();
        let power = 0.4 + 0.6 * self.scatter(vec2(s.floor(), 91.));
        let bell = |u: f32| (1. - u * u).max(0.).powi(2);
        let surge = (1. - x).smoothstep(0., 0.1) * x * x;
        let edge = bell((x - 0.95) / 0.05) - 0.3 * bell((x - 0.75) / 0.15);
        (power * surge, power * edge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;

    #[test]
    fn lee_waves_need_wind_and_relief_and_stay_bounded() {
        let calm = Range::new(47);
        let mut land = calm;
        land.set_heat(0.);
        land.weather(true, 30.);
        let (mut up, mut down) = (false, false);
        for i in -120..=120 {
            let p = vec2(i as f32 * 40., 300.);
            let here = land.floor(p);
            assert_eq!(calm.lee_wave(p, 700., here), (0., 0.));
            assert_eq!(land.lee_wave(p, 30., here), (0., 0.));
            let (w, rotor) = land.lee_wave(p, 700., here);
            assert!(w.abs() < 6. && rotor == 0.);
            let (low, rotor) = land.lee_wave(p, 190., here);
            assert!(low.abs() < 6. && (0. ..=0.8).contains(&rotor));
            up |= w > 0.3;
            down |= w < -0.3;
        }
        assert!(up && down);
    }

    #[test]
    fn slopes_breathe_uphill_by_day_and_drain_by_night() {
        let mut land = Range::new(47);
        assert_eq!(land.slope_wind(Vec2::ZERO, 12.), Vec3::ZERO);
        let mut slopes = 0;
        for i in -60..=60 {
            let p = vec2(i as f32 * 35., -140.);
            let span = 28. + 0.5 * 12.;
            let rise = |v: Vec2| land.floor(p + v * span) - land.floor(p - v * span);
            let grade = vec2(rise(Vec2::X), rise(Vec2::Y)) / (2. * span);
            land.sky = Sky {
                sun: Vec2::X,
                balance: 1.,
                lead: 0.,
                runoff: 0.,
            };
            let day = land.slope_wind(p, 12.);
            assert_eq!(land.slope_wind(p, 1.5), Vec3::ZERO);
            assert_eq!(land.slope_wind(p, 150.), Vec3::ZERO);
            land.sky.balance = -1.;
            land.sky.sun = Vec2::ZERO;
            let night = land.slope_wind(p, 12.);
            assert!(day.length() < 2.3 && night.length() < 3.1);
            if grade.length() > 0.15 {
                slopes += 1;
                assert!(day.xz().dot(grade) > 0. && day.y > 0.);
                assert!(night.xz().dot(grade) < 0. && night.y < 0.);
            }
        }
        assert!(slopes > 0);
    }

    #[test]
    fn every_site_keeps_a_bounded_share_of_the_day() {
        for seed in 0..4 {
            let mut land = Range::new(seed);
            let feet: Vec<Vec2> = (0..25)
                .filter_map(|i| land.anchor(vec2((i % 5 - 2) as f32, (i / 5 - 2) as f32), |_| true))
                .collect();
            for &foot in &feet {
                assert_eq!(land.heater(foot), 1.);
            }
            let mut day = crate::day::Day::default();
            for minute in 0..96 {
                day.turns = f64::from(minute) / 96.;
                land.set_heat(day.heat());
                land.sky = day.sky();
                for &foot in &feet {
                    let site = land.heater(foot);
                    assert!((0.55..=1.45).contains(&site));
                    assert_eq!(site, land.heater(foot));
                    if land.heat() == 0. {
                        assert_eq!(land.activity(foot, 100., 80.), 0.);
                    }
                }
            }
        }
    }

    #[test]
    fn gust_lines_arrive_smoothly_and_clear_between_surges() {
        let land = Range::new(47);
        let p = vec2(310., -75.);
        let mut last = land.gust_line(p, 0.);
        let (mut peak, mut lull) = (0f32, 1f32);
        for i in 1..6000 {
            let now = land.gust_line(p, i as f32 * 0.05);
            assert!((0. ..=1.).contains(&now.0) && now.1.abs() <= 1.);
            assert!((now.0 - last.0).abs() < 0.1 && (now.1 - last.1).abs() < 0.1);
            peak = peak.max(now.0);
            lull = lull.min(now.0);
            last = now;
        }
        assert!(peak > 0.3 && lull < 0.01);
    }
}
