//! One compressed day shared by the light, convection and wildlife.
use glam::{Vec3, vec2, vec3};
use std::f64::consts::TAU;

#[derive(Default, Clone, Copy)]
pub struct Day {
    // Turns after solar noon. Keep a small phase even after a long outing.
    pub(crate) turns: f64,
    // Fraction of an eight-day year from spring equinox, also in [0, 1).
    pub(crate) year: f64,
}

impl Day {
    pub fn step(&mut self, dt: f32) {
        let period = 1440.;
        let days = f64::from(dt) / period;
        self.turns = (self.turns + days).fract();
        self.year = (self.year + days / 8.).fract();
    }

    #[cfg(test)]
    pub fn skip(&mut self) {
        self.turns = if self.turns < 0.25 {
            0.25
        } else if self.turns < 0.5 {
            0.5
        } else {
            0.
        };
    }

    // Revisit the centre of the next season without advancing the sky,
    // stored heat, wind advection or the simulation clock.
    #[cfg(test)]
    pub fn revisit(&mut self) {
        self.year = ((self.year * 4.).round() * 0.25 + 0.25).fract();
    }

    // Spring, summer, autumn, winter. Complementary squared lobes sum to
    // one, with zero slope at each peak (including the calendar seam).
    pub fn seasons(&self) -> [f32; 4] {
        let (s, c) = (self.year * TAU).sin_cos();
        [c, s, -c, -s].map(|x| x.max(0.).powi(2) as f32)
    }

    pub fn minute(&self) -> u16 {
        ((self.turns + 0.5).fract() * 1440.) as u16
    }

    pub fn clock(&self) -> String {
        let minute = self.minute();
        let season = match (self.year * 4.).round() as u8 {
            1 => "SUMMER",
            2 => "AUTUMN",
            3 => "WINTER",
            _ => "SPRING",
        };
        format!("{season}  {:02}:{:02}", minute / 60, minute % 60)
    }

    fn solar(&self) -> (f64, f64, f64) {
        let (west, noon) = (self.turns * TAU).sin_cos();
        let tilt = (self.year * TAU).sin();
        // Stretch the hours around sunrise and sunset, keeping noon and
        // midnight fixed. Monotone in noon for every tilt, so no clipping.
        (west, noon + 0.34 * tilt * west * west, tilt)
    }

    pub fn daylight(&self) -> f32 {
        self.solar().1 as f32
    }

    pub fn light(&self) -> (Vec3, f32) {
        let (west, height, tilt) = self.solar();
        // A single shadow map follows the dominant light. Keep the grazing
        // angle positive as the sun gives way to moonlight and back.
        let azimuth = 0.43 * height as f32 - 1.55 * west as f32;
        let (x, z) = azimuth.sin_cos();
        let y = 0.08 + (0.20 + 0.10 * tilt) * height.max(0.) + 0.15 * (-height).max(0.);
        (vec3(x, y as f32, -z).normalize(), (1. - height) as f32)
    }

    pub fn heat(&self) -> f32 {
        // Stored ground heat lags sunlight by about an hour. The afternoon
        // launch starts at full strength; the night retains mechanical lift.
        let (s, c) = (self.turns * TAU).sin_cos();
        (c + 0.27 * s).clamp(0., 1.) as f32
    }

    /// The sun's present hold on the ground, for site strength and slope
    /// breezes. Bare slopes answer within minutes, well ahead of `heat`.
    pub(crate) fn sky(&self) -> crate::range::Sky {
        let (west, height, _) = self.solar();
        let up = height.clamp(0., 1.) as f32;
        // The same bearing as the key light while the sun is up.
        let azimuth = 0.43 * height as f32 - 1.55 * west as f32;
        let (x, z) = azimuth.sin_cos();
        let (s, c) = (self.turns * TAU).sin_cos();
        let [spring, _, _, winter] = self.seasons();
        crate::range::Sky {
            runoff: 0.38 * spring - 0.52 * winter,
            sun: vec2(x, -z) * up,
            balance: (1.5 * (c + 0.12 * s)).clamp(-1., 1.) as f32,
            lead: up - self.heat(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revisit_changes_day_length_without_changing_heat() {
        let mut day = Day::default();
        day.skip();
        let heat = day.heat();
        assert!(day.daylight().abs() < 1e-6);
        day.revisit();
        assert!(day.daylight() > 0.);
        day.revisit();
        day.revisit();
        assert!(day.daylight() < 0.);
        assert_eq!(day.heat(), heat);
    }

    #[test]
    fn the_sky_warms_slopes_by_day_and_drains_them_at_night() {
        let mut day = Day::default();
        let noon = day.sky();
        assert!((noon.sun.length() - 1.).abs() < 1e-5 && noon.balance == 1.);
        assert!(noon.lead.abs() < 1e-6);
        for i in 0..1440 {
            day.turns = i as f64 / 1440.;
            let sky = day.sky();
            assert!(sky.sun.length() <= 1.0001 && sky.balance.abs() <= 1.);
            // Sunlight leads stored heat before noon and trails it after.
            if day.daylight() > 0.05 && (0.05..0.45).contains(&(0.5 - (day.turns - 0.5).abs())) {
                assert_eq!(sky.lead > 0., day.turns > 0.5);
            }
        }
        day.turns = 0.5;
        let night = day.sky();
        assert!(night.sun.length() == 0. && night.balance == -1. && night.lead == 0.);
    }

    #[test]
    fn seasons_blend_through_wrap() {
        let mut day = Day::default();
        for _ in 0..384 {
            let before = day.seasons();
            day.step(30.);
            let after = day.seasons();
            assert!((after.iter().sum::<f32>() - 1.).abs() < 1e-6);
            for (a, b) in before.into_iter().zip(after) {
                assert!((a - b).abs() < 0.02);
            }
        }
        assert!(day.year.min(1. - day.year) < 1e-9);
    }

    #[test]
    fn sunlight_leads_convection_and_the_key_stays_above_the_horizon() {
        let mut day = Day::default();
        assert_eq!(day.heat(), 1.);
        day.skip();
        let dusk = day.heat();
        day.skip();
        assert_eq!(day.heat(), 0.);
        day.turns = 0.75;
        assert!(day.heat() < dusk);
        for i in 0..1440 {
            day.turns = i as f64 / 1440.;
            let (sun, phase) = day.light();
            assert!(sun.is_normalized() && sun.y > 0.075 && (0. ..=2.).contains(&phase));
        }
    }
}
