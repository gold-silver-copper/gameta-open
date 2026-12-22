//! The air where the walker is: how cold, and the wind. The wind is the
//! katabatic flow (cold air draining down the ice, turned left by the
//! Earth's turning, strongest on steep slopes and in the dark) and passing
//! weather on top of it (calm days and storms, the same for everyone at the
//! same hour). Above about 7 m/s the wind lifts snow; enough of it hides the
//! world (whiteout).

use crate::terrain::Sampler;
use antarctica::tiles::{Level, proj};
use seed::Noise;
use seed::num::smoothstep;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    /// Degrees Celsius.
    pub temperature: f32,
    /// The wind's way along the map (unit, east and north) and its speed, m/s.
    pub wind: [f64; 2],
    pub speed: f32,
    /// Snow lifted into the air, 0 (none) to 1 (a ground blizzard).
    pub drift: f32,
    /// How far one can see in the air, metres.
    pub sight: f32,
}

/// How hard the katabatic wind blows here over the seasons at its full, m/s:
/// the cold air draining down the ice sheet's broad slope (20 km either
/// way on the 4 km data, so a mountain's own relief doesn't count), with no
/// passing weather or gusts. What packs the high plateau's snow into a
/// crust (wind glaze) over the years.
pub fn windswept(s: &mut Sampler, x: f64, y: f64) -> f32 {
    let d = 20_000.0;
    let mut g = |dx: f64, dy: f64| f64::from(s.data(x + dx, y + dy, Level::Continent).h);
    let (gx, gy) = (
        (g(d, 0.0) - g(-d, 0.0)) / (2.0 * d),
        (g(0.0, d) - g(0.0, -d)) / (2.0 * d),
    );
    (gx.hypot(gy) * 900.0).min(14.0) as f32
}

/// The ice's slope over 10 km at `x`, `y` (rise per metre east, north).
fn fall(s: &mut Sampler, x: f64, y: f64) -> (f64, f64) {
    let d = 10_000.0;
    let mut g = |dx: f64, dy: f64| f64::from(s.data(x + dx, y + dy, Level::Coarse).h);
    (
        (g(d, 0.0) - g(-d, 0.0)) / (2.0 * d),
        (g(0.0, d) - g(0.0, -d)) / (2.0 * d),
    )
}

/// The air at `x`, `y` (map metres), `h` metres above the sea, at `t`
/// (seconds since 1970), with the sun `sun` degrees up.
pub fn air(s: &mut Sampler, x: f64, y: f64, h: f64, t: f64, sun: f64) -> Air {
    let (lat, lon) = proj::to_geo(x, y);
    // The slope of the ice over 10 km, the way the cold air drains.
    let (gx, gy) = fall(s, x, y);
    let slope = gx.hypot(gy);
    let (dx, dy) = if slope > 1e-5 {
        (-gx / slope, -gy / slope)
    } else {
        proj::north(x, y)
    };
    // Turned 40 degrees to the left in the south.
    let (c, sn) = (40f64.to_radians().cos(), 40f64.to_radians().sin());
    let kat = [dx * c - dy * sn, dx * sn + dy * c];
    // Katabatic speed: with the slope, more without the sun to warm the
    // air, little on the flat domes (Dome A is calm, the coast's slopes are not).
    let dark = 1.0 - smoothstep(-6.0, 20.0, sun);
    let kat_speed = (slope * 900.0).min(14.0) * (0.55 + 0.45 * dark);
    // Passing weather: a slow wind of its own, changing over hours, and gusts.
    let hours = t / 3600.0;
    let place = (x / 400_000.0, y / 400_000.0);
    let storm =
        (0.5 + 0.5 * f64::from(Noise::value(0, 3).at(hours / 30.0 + place.0, place.1))).powf(2.5);
    // Storms come in off the ocean and lose themselves up on the high
    // plateau: the domes (Dome A, 4,090 m) have the calmest air on the ice.
    let high = 1.0 - 0.8 * smoothstep(2200.0, 3800.0, h);
    let syn_speed = (2.0 + 22.0 * storm) * high;
    let ang = f64::from(Noise::value(0, 4).at(hours / 50.0, place.0 + place.1))
        * std::f64::consts::PI
        * 2.0;
    let syn = [ang.cos(), ang.sin()];
    let gust = 1.0
        + 0.25 * f64::from(Noise::value(0, 5).at(t / 4.0, 0.5))
        + 0.12 * f64::from(Noise::value(0, 6).at(t / 0.9, 1.5));
    let wx = kat[0] * kat_speed + syn[0] * syn_speed;
    let wy = kat[1] * kat_speed + syn[1] * syn_speed;
    let speed = wx.hypot(wy) * gust;
    let way = if speed > 1e-6 {
        let l = wx.hypot(wy);
        [wx / l, wy / l]
    } else {
        kat
    };
    let temperature = temperature(lat, lon, h, t, sun);
    // Snow drifts from about 7 m/s, more in cold dry snow; a blizzard by 20.
    let drift = smoothstep(7.0, 22.0, speed)
        * (0.7 + 0.3 * smoothstep(-5.0, -25.0, f64::from(temperature)));
    // Clear polar air sees 150 km; drifting snow brings it down to tens of metres.
    let sight = 150_000.0 * (1.0 - drift).powi(6) + 40.0 + 400.0 * (1.0 - drift);
    Air {
        temperature,
        wind: way,
        speed: speed as f32,
        drift: drift as f32,
        sight: sight as f32,
    }
}

/// A rough near-surface temperature, degrees C: colder inland, higher and
/// in winter, with the sun's warmth on top (the measured climate's shape:
/// about 0 on the summer coast, -28 at the Pole in summer, -70 on the
/// winter plateau).
pub fn temperature(lat: f64, _lon: f64, h: f64, t: f64, sun: f64) -> f32 {
    // The year's phase: 0 at the middle of the austral summer (mid January).
    let day_of_year = (t / 86400.0).rem_euclid(365.2422);
    let summer = (std::f64::consts::TAU * (day_of_year - 15.0) / 365.2422).cos();
    let inland = smoothstep(-66.0, -80.0, lat);
    let mean = -9.0 - 15.0 * inland - 0.007 * h.max(0.0);
    let swing = 9.0 + 7.0 * inland;
    let warmth = 4.0 * smoothstep(-4.0, 30.0, sun);
    (mean + swing * summer + warmth) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::unix_of;
    use crate::terrain::Store;

    #[test]
    fn the_high_domes_are_calm_in_summer() -> Result<(), String> {
        // Dome Argus (4,090 m) in December: a few metres a second, the
        // calmest air on the ice sheet (its flat top has no slope to drain).
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let mut s = crate::terrain::Sampler::new(&store);
        let (x, y) = proj::to_map(-80.35, 77.4);
        let mut speeds: Vec<f32> = (1..=31)
            .map(|d| air(&mut s, x, y, 4090.0, unix_of(2026, 12, d, 6, 0), 25.0).speed)
            .collect();
        speeds.sort_by(f32::total_cmp);
        let (median, most) = (
            speeds.get(15).copied().unwrap_or(0.0),
            speeds.last().copied().unwrap_or(0.0),
        );
        assert!(
            median < 6.0 && most < 10.0,
            "median {median:.1}, most {most:.1} m/s"
        );
        Ok(())
    }

    #[test]
    fn the_plateau_in_winter_is_far_colder_than_the_coast_in_summer() {
        let coast = temperature(-67.6, 62.9, 20.0, unix_of(2026, 1, 15, 0, 0), 20.0);
        let pole = temperature(-90.0, 0.0, 2835.0, unix_of(2026, 1, 15, 0, 0), 23.0);
        let winter = temperature(-80.4, 77.4, 4090.0, unix_of(2026, 7, 15, 0, 0), -30.0);
        assert!((-6.0..4.0).contains(&coast), "{coast}");
        assert!((-38.0..-20.0).contains(&pole), "{pole}");
        assert!((-80.0..-50.0).contains(&winter), "{winter}");
    }
}
