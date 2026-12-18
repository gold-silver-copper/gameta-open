//! Local time and the region's weather, addressed by completed world tick.
//! Neither a new life nor loading a checkpoint starts another clock or RNG.

use std::f32::consts::TAU;

use crate::World;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const START: u64 = 8 * HOUR;
const SEASON: u64 = 12;
const YEAR: u64 = 4 * SEASON;

/// Local day number, starting at 1. Split before adding the initial eight
/// hours so even the last representable tick has a date.
pub fn day(steps: u64) -> u64 {
    1 + steps / DAY + (steps % DAY + START) / DAY
}

/// The first tick at this local hour (modulo 24) for a scenario start.
pub fn at_hour(hour: u8) -> u64 {
    (u64::from(hour) * HOUR + DAY - START) % DAY
}

fn time(steps: u64) -> u64 {
    (steps % DAY + START) % DAY
}

fn season(steps: u64) -> &'static str {
    match (day(steps) - 1) % YEAR / SEASON {
        0 => "Spring",
        1 => "Summer",
        2 => "Autumn",
        _ => "Winter",
    }
}

/// The same conditions for the whole map. Daylight, cloud cover and the
/// two precipitation rates are fractions. The seasonal waves run from
/// -1 to 1 and cross season boundaries continuously.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Weather {
    /// Fraction of the dense fog bank, shared by simulation and sight pass.
    pub fog: f32,
    pub daylight: f32,
    pub cloud: f32,
    pub rain: f32,
    pub snow: f32,
    pub outside_c: f32,
    /// Positive toward midsummer, negative toward midwinter.
    pub warmth: f32,
    /// Positive toward spring green, negative toward autumn leaf fall.
    pub green: f32,
}

impl Weather {
    fn name(self) -> &'static str {
        if self.fog > 0.5 {
            "Fog"
        } else if self.snow > self.rain {
            "Snow"
        } else if self.rain > 0.0 {
            "Rain"
        } else if self.cloud > 0.5 {
            "Cloudy"
        } else {
            "Clear"
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A front takes four game hours to pass. Interpolate between its two
/// endpoints, sharing each endpoint with the next front, even at midnight.
fn moisture(seed: u32, steps: u64) -> f32 {
    const FRONT: u64 = 4 * HOUR;
    let region = seed::mix(u64::from(seed), u64::from_le_bytes(*b"moisture"));
    let at = |i| seed::unit(seed::mix(region, i));
    let i = steps / FRONT;
    let t = smooth((steps % FRONT) as f32 / FRONT as f32);
    at(i) * (1.0 - t) + at(i + 1) * t
}

fn sample(seed: u32, steps: u64) -> Weather {
    let hour = time(steps) as f32 / HOUR as f32;
    let date = ((day(steps) - 1) % YEAR) as f32 + hour / 24.0;
    let phase = TAU * (date - SEASON as f32 / 2.0) / YEAR as f32;
    let (warmth, green) = phase.sin_cos();

    // Nine to fifteen hours of sun, with an hour of twilight at each end.
    let half_day = 6.0 + 1.5 * warmth;
    let daylight = smooth(half_day + 0.5 - (hour - 12.0).abs());
    // Spring and autumn are wetter. Cloud builds before the rain starts.
    let moisture = moisture(seed, steps) + 0.12 * green * green;
    let cloud = smooth((moisture - 0.25) / 0.5);
    let precipitation = smooth((moisture - 0.68) / 0.32);
    // Warmest mid-afternoon. An overcast sky moderates the daily swing.
    let daily = ((hour - 15.0) * TAU / 24.0).cos();
    let outside_c = 11.0 + 15.0 * warmth + daily * (6.0 - 3.0 * cloud) - 2.0 * precipitation;
    let snow = precipitation * smooth((2.0 - outside_c) / 2.0);
    Weather {
        fog: 0.0,
        daylight,
        cloud,
        rain: precipitation - snow,
        snow,
        outside_c,
        warmth,
        green,
    }
}

/// Current conditions, including the light and precipitation for drawing.
pub fn weather(world: &World) -> Weather {
    world.sky.unwrap_or_else(|| natural(world))
}

/// Conditions before a scenario sets its light and precipitation.
pub fn natural(world: &World) -> Weather {
    sample(world.seed, world.steps)
}

/// Unsheltered air temperature in degrees Celsius.
pub fn outside_c(world: &World) -> f32 {
    weather(world).outside_c
}

/// Liquid precipitation, from dry (0) to full rain (1).
pub fn rain(world: &World) -> f32 {
    weather(world).rain
}

/// A compact ASCII date, local time and weather for the interface.
pub fn describe(world: &World) -> String {
    description(weather(world), world.steps)
}

fn description(sky: Weather, steps: u64) -> String {
    let clock = time(steps);
    format!(
        "Day {} {:02}:{:02} {} {}",
        day(steps),
        clock / HOUR,
        clock % HOUR / MINUTE,
        sky.name(),
        season(steps),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_hours_round_trip_on_the_first_clock_cycle() {
        for hour in 0..24 {
            let tick = at_hour(hour);
            assert!(tick < DAY);
            assert_eq!(time(tick), u64::from(hour) * HOUR);
        }
    }

    #[test]
    fn clock_rolls_at_local_midnight() {
        for (tick, prefix) in [
            (0, "Day 1 08:00 "),
            (59, "Day 1 08:00 "),
            (60, "Day 1 08:01 "),
            (57_599, "Day 1 23:59 "),
            (57_600, "Day 2 00:00 "),
            (86_400, "Day 2 08:00 "),
        ] {
            let text = description(sample(1, tick), tick);
            assert!(text.starts_with(prefix) && text.is_ascii());
        }
        assert!(day(u64::MAX) >= day(u64::MAX - 1));
    }

    #[test]
    fn seasons_turn_every_twelve_local_days() {
        for (days, before, after) in [
            (12, "Spring", "Summer"),
            (24, "Summer", "Autumn"),
            (36, "Autumn", "Winter"),
            (48, "Winter", "Spring"),
        ] {
            let boundary = days * DAY - START;
            assert_eq!(season(boundary - 1), before);
            assert_eq!(season(boundary), after);
        }
        // At 18:00 the summer sun is still up; the winter sun has set.
        let evening = |days: u64| sample(2, days * DAY + 10 * HOUR);
        assert!(evening(18).daylight > evening(42).daylight);
        assert!(evening(18).outside_c > evening(42).outside_c);
    }

    #[test]
    fn fronts_are_repeatable_smooth_and_regional() {
        let mut wet = false;
        let mut dry = false;
        let mut snowy = false;
        let mut different = false;
        for hour in 0..YEAR * 24 {
            let tick = hour * HOUR;
            let now = sample(17, tick);
            let next = sample(17, tick + 1);
            let before = sample(17, tick.saturating_sub(1));
            different |= sample(18, tick).cloud != now.cloud;
            assert_eq!(sample(17, tick), now);
            assert!((0.0..=1.0).contains(&now.rain));
            assert!((0.0..=1.0).contains(&now.snow));
            for neighbour in [before, next] {
                assert!((now.rain - neighbour.rain).abs() < 0.01);
                assert!((now.snow - neighbour.snow).abs() < 0.01);
                assert!((now.outside_c - neighbour.outside_c).abs() < 0.01);
            }
            if now.rain + now.snow > 0.0 {
                assert!(now.cloud > 0.5);
            }
            wet |= now.rain > 0.2;
            dry |= now.cloud == 0.0;
            snowy |= now.snow > 0.2;
        }
        assert!(wet && dry && snowy && different);
    }
}
