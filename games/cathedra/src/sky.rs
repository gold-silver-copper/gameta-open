//! The hour, and what it makes of the sky: where the sun and the moon
//! stand, what colour their light is, and how much the sky itself gives.
//! The town lies at 48 degrees north in late summer; x is east, z south.

use glam::Vec3;
use seed::num::smoothstep;

/// Minutes a day of the town takes, unless told otherwise: a real day's.
pub const DAY: f32 = 24.0 * 60.0;
const LATITUDE: f32 = 48.0;
/// How far north of the sky's equator the sun stands, degrees.
const SUN_NORTH: f32 = 12.0;
/// Days from one new moon to the next.
const MONTH: f32 = 29.5;

#[derive(Clone, Copy, Debug)]
pub struct Sky {
    /// 0..24, noon at 12. (Kept finer than the light needs: at a real
    /// day's pace a frame moves it by less than a coarser number could hold.)
    pub hour: f64,
    /// Days since the new moon.
    pub age: f64,
    /// Minutes a whole day takes (0: the hour stands still).
    pub day: f32,
}

/// The sky's lights at one moment. Colours are light (linear), and carry
/// their strength: a white wall in full noon sun is about 1.
#[derive(Clone, Copy, Debug)]
pub struct Lights {
    /// The way to the sun and to the moon (unit vectors; below the ground at times).
    pub sun: Vec3,
    pub moon: Vec3,
    /// How much of the moon's face is lit, 0..1.
    pub phase: f32,
    /// The one light that throws shadows now: the sun by day, the moon by
    /// night. Kept a little above the ground so its shadows stay finite.
    pub key: Vec3,
    pub key_colour: Vec3,
    /// What a face open to the whole sky gets from it.
    pub sky_colour: Vec3,
    /// 0 by day, 1 in full night.
    pub night: f32,
}

/// The way to a body `north` degrees from the sky's equator, `angle`
/// degrees past its highest point.
fn toward(north: f32, angle: f32) -> Vec3 {
    let (lat, dec, h) = (
        LATITUDE.to_radians(),
        north.to_radians(),
        angle.to_radians(),
    );
    let up = lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos();
    let northward = lat.cos() * dec.sin() - lat.sin() * dec.cos() * h.cos();
    let east = -dec.cos() * h.sin();
    Vec3::new(east, up, -northward).normalize_or(Vec3::Y)
}

impl Sky {
    /// `hour` on a night two days before the full moon.
    pub fn new(hour: f32) -> Sky {
        Sky {
            hour: f64::from(hour).rem_euclid(24.0),
            age: f64::from(MONTH) * 0.5 - 2.0,
            day: DAY,
        }
    }

    /// `dt` seconds pass.
    pub fn pass(&mut self, dt: f32) {
        if self.day <= 0.0 {
            return;
        }
        let hours = f64::from(dt) / (f64::from(self.day) * 2.5);
        self.hour = (self.hour + hours).rem_euclid(24.0);
        self.age = (self.age + hours / 24.0).rem_euclid(f64::from(MONTH));
    }

    /// The same day, at `hour`.
    pub fn set(&mut self, hour: f32) {
        self.hour = f64::from(hour).rem_euclid(24.0);
    }

    pub fn lights(&self) -> Lights {
        let sun_angle = (self.hour as f32 - 12.0) * 15.0;
        let sun = toward(SUN_NORTH, sun_angle);
        // The moon trails the sun by its age; the full moon rides low when the sun rides high.
        let behind = self.age as f32 / MONTH * 360.0;
        let moon = toward(
            -SUN_NORTH * (behind.to_radians() * 0.5).sin(),
            sun_angle - behind,
        );
        let phase = 0.5 - 0.5 * behind.to_radians().cos();

        // The sun: white and strong when high, gold then ember then red as
        // it sinks, gone a little under the skyline.
        let high = smoothstep(0.0, 0.5, sun.y);
        let low_colour =
            Vec3::new(1.0, 0.36, 0.1).lerp(Vec3::new(1.0, 0.66, 0.3), smoothstep(0.02, 0.2, sun.y));
        let sun_colour = low_colour.lerp(Vec3::new(1.0, 0.94, 0.8), high)
            * (0.55 + 0.75 * high)
            * smoothstep(-0.035, 0.05, sun.y);
        let night = 1.0 - smoothstep(-0.14, 0.1, sun.y);
        let moon_colour = Vec3::new(0.3, 0.42, 0.75)
            * (0.3 * (0.15 + 0.85 * phase) * smoothstep(0.0, 0.12, moon.y));
        // The moon takes over only once the sun's light is quite gone.
        let dark = smoothstep(-0.035, -0.14, sun.y);
        let (key, key_colour) = if sun.y > -0.035 {
            (sun, sun_colour)
        } else {
            (moon, moon_colour * dark)
        };
        // By day a cool fill, only a little bluer than white (shade is
        // cool beside the sun's warm, and stone, timber and grass keep
        // their own colours in it); a violet dusk; a night that is nearly
        // nothing but the moon's share.
        let dusk = smoothstep(0.35, 0.0, sun.y) * (1.0 - night);
        let day_sky = Vec3::new(0.44, 0.5, 0.6).lerp(Vec3::new(0.36, 0.26, 0.42), dusk);
        let night_sky = Vec3::new(0.012, 0.016, 0.034) + moon_colour * 0.22;
        Lights {
            sun,
            moon,
            phase,
            key: Vec3::new(key.x, key.y.max(0.07), key.z).normalize_or(Vec3::Y),
            key_colour,
            sky_colour: day_sky.lerp(night_sky, night),
            night,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sun rises in the east, stands in the south at noon, sets in
    /// the west and is under the ground at midnight; the night is dark.
    #[test]
    fn the_sun_keeps_its_path() {
        let at = |hour| Sky::new(hour).lights();
        let (dawn, noon, dusk, midnight) = (at(7.0), at(12.0), at(17.0), at(0.0));
        assert!(dawn.sun.x > 0.5 && dawn.sun.y > 0.0, "{:?}", dawn.sun);
        assert!(noon.sun.z > 0.5 && noon.sun.x.abs() < 0.01 && noon.sun.y > 0.7);
        assert!(dusk.sun.x < -0.5 && dusk.sun.y > 0.0);
        assert!(midnight.sun.y < -0.3 && midnight.night > 0.99);
        assert!(noon.night < 0.01);
        assert!(noon.key_colour.max_element() > 4.0 * midnight.key_colour.max_element());
        assert!(noon.sky_colour.max_element() > 6.0 * midnight.sky_colour.max_element());
        // Higher at noon than at any other hour, and never a jump in the light.
        let mut before = at(0.0);
        for step in 1..=24 * 60 {
            let now = at(step as f32 / 60.0);
            assert!(now.sun.y <= noon.sun.y + 1e-4);
            assert!(now.key.y > 0.0 && now.key.is_normalized());
            let jump = (now.key_colour - before.key_colour).abs().max_element();
            assert!(
                jump < 0.06,
                "the light jumps by {jump} at {}",
                step as f32 / 60.0
            );
            before = now;
        }
    }

    /// Near the full moon, the moon is up at midnight and its light throws the shadows.
    #[test]
    fn the_moon_lights_the_night() {
        let l = Sky::new(0.0).lights();
        assert!(l.moon.y > 0.2 && l.phase > 0.9, "{l:?}");
        assert!(l.key.dot(l.moon) > 0.99 && l.key_colour.z > l.key_colour.x);
        // (A day of 24 minutes: a minute is an hour.)
        let mut sky = Sky::new(23.5);
        sky.day = 24.0;
        sky.pass(60.0);
        assert!((sky.hour - 0.5).abs() < 1e-3);
        sky.day = 0.0;
        sky.pass(600.0);
        assert!((sky.hour - 0.5).abs() < 1e-3);
    }

    /// A day takes a real day unless told otherwise: an hour of frames,
    /// at any number of frames a second, moves the sky one hour on and
    /// makes the moon a twenty-fourth of a day older; and the same
    /// frames move it the same every time.
    #[test]
    fn a_day_takes_a_real_day() {
        for rate in [60, 144, 1000] {
            let mut sky = Sky::new(17.2);
            let mut again = sky;
            let (hour, age) = (sky.hour, sky.age);
            for _ in 0..3600 * rate {
                sky.pass(1.0 / rate as f32);
                again.pass(1.0 / rate as f32);
            }
            let (hours, days) = (sky.hour - hour, sky.age - age);
            assert!(
                (hours - 1.0).abs() < 1e-4,
                "{rate} frames a second: {hours} hours"
            );
            assert!(
                (days - 1.0 / 24.0).abs() < 1e-5,
                "{rate} frames a second: {days} days"
            );
            assert!(sky.hour == again.hour && sky.age == again.age);
        }
        // A whole day brings the same hour round.
        let mut sky = Sky::new(6.0);
        for _ in 0..24 * 60 {
            sky.pass(60.0);
        }
        assert!((sky.hour - 6.0).abs() < 1e-6, "{}", sky.hour);
    }
}
