//! The day going round and the weather drifting: a full day in ten
//! minutes, dawn to noon to dusk to a night of stars and aurora and back;
//! clear air, haze, snow showers, a storm with lightning.

use cratesynth::score::Mood;
use crate::sets::land::sky::{Hour, Sky};
use glam::{Vec2, Vec3};

/// Seconds a whole day takes.
pub const DAY: f32 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl Part {
    pub fn of(d: f32) -> Part {
        match d.rem_euclid(1.0) {
            x if x < 0.1 => Part::Dawn,
            x if x < 0.42 => Part::Day,
            x if x < 0.58 => Part::Dusk,
            x if x < 0.93 => Part::Night,
            _ => Part::Dawn,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Part::Dawn => "dawn",
            Part::Day => "day",
            Part::Dusk => "dusk",
            Part::Night => "night",
        }
    }
    /// The caption when it begins.
    pub fn caption(self) -> (&'static str, &'static str) {
        match self {
            Part::Dawn => ("Morgengrauen", "Dawn over the valley."),
            Part::Day => ("Mittag", "The sun high over the ridges."),
            Part::Dusk => ("D\u{e4}mmerung", "The light going out of the valley."),
            Part::Night => ("Nacht", "Night. The stars, and the cold."),
        }
    }
    /// The hour the land's own things go by (the town's windows lit at night).
    pub fn hour(self) -> Hour {
        match self {
            Part::Dawn => Hour::Dawn,
            Part::Day => Hour::Grey,
            Part::Dusk => Hour::Dusk,
            Part::Night => Hour::Night,
        }
    }
}

/// The clock on the wall: a day starts at half past five.
pub fn clock(d: f32) -> (u32, u32) {
    let m = ((5.5 + d.rem_euclid(1.0) * 24.0) * 60.0) as u32 % (24 * 60);
    (m / 60, m % 60)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Weather {
    Clear,
    Haze,
    Snow,
    Storm,
}

impl Weather {
    pub fn name(self) -> &'static str {
        match self {
            Weather::Clear => "clear",
            Weather::Haze => "haze",
            Weather::Snow => "snow",
            Weather::Storm => "storm",
        }
    }
    /// Falling snow, fog, haze (thickening, from), as the sky and land take them.
    fn air(self) -> [f32; 4] {
        match self {
            Weather::Clear => [0.0, 0.00008, 0.0001, 3000.0],
            Weather::Haze => [0.0, 0.00035, 0.0004, 1200.0],
            Weather::Snow => [0.45, 0.0009, 0.0006, 800.0],
            Weather::Storm => [0.85, 0.0016, 0.0008, 500.0],
        }
    }
    pub fn caption(self) -> Option<(&'static str, &'static str)> {
        match self {
            Weather::Snow => Some(("Schnee", "Snow showers drifting down the valley.")),
            Weather::Storm => Some(("Sturm", "A storm coming over the ridges.")),
            Weather::Haze => Some(("Dunst", "Haze, and the far ridges going grey.")),
            Weather::Clear => None,
        }
    }
}

/// The air now: where it is heading and how far it has got.
pub struct Air {
    pub now: Weather,
    pub next: Weather,
    /// 0 all `now` .. 1 all `next`.
    pub turn: f32,
    /// Seconds until the weather turns again.
    pub wait: f32,
    /// Lightning: its strength now.
    pub bolt: f32,
}

impl Air {
    /// Clear, or as `FLY_WEATHER` (clear, haze, snow, storm) says.
    pub fn new() -> Air {
        let start = match std::env::var("FLY_WEATHER").as_deref() {
            Ok("haze") => Weather::Haze,
            Ok("snow") => Weather::Snow,
            Ok("storm") => Weather::Storm,
            _ => Weather::Clear,
        };
        Air { now: start, next: start, turn: 1.0, wait: 75.0, bolt: 0.0 }
    }

    /// The weather as named: what it is turning to once halfway there.
    pub fn shown(&self) -> Weather {
        if self.turn > 0.5 { self.next } else { self.now }
    }

    /// One step; `pick` gives 0..1, `beat` the score's beat when one has just begun.
    /// Answers the weather it starts turning to.
    pub fn step(&mut self, dt: f32, beat: Option<u32>, mut pick: impl FnMut() -> f32) -> Option<Weather> {
        self.turn = (self.turn + dt / 20.0).min(1.0);
        self.wait -= dt;
        let mut began = None;
        if self.wait <= 0.0 && self.turn >= 1.0 {
            self.now = self.next;
            let order = [Weather::Clear, Weather::Haze, Weather::Snow, Weather::Clear, Weather::Storm, Weather::Haze];
            let k = (pick() * order.len() as f32) as usize;
            self.next = order.get(k).copied().unwrap_or(Weather::Clear);
            if self.next == self.now {
                self.next = if self.now == Weather::Clear { Weather::Haze } else { Weather::Clear };
            }
            self.turn = 0.0;
            self.wait = 70.0 + pick() * 60.0;
            began = Some(self.next);
        }
        // lightning strikes on the score's strong beats, now and then
        self.bolt = (self.bolt - dt * 5.0).max(0.0);
        if let Some(beat) = beat
            && beat % 2 == 0
            && self.storm() > 0.5
            && pick() < if beat % 4 == 0 { 0.4 } else { 0.15 }
        {
            self.bolt = if beat % 4 == 0 { 3.0 } else { 1.6 };
        }
        began
    }

    fn blend(&self) -> [f32; 4] {
        let (a, b) = (self.now.air(), self.next.air());
        let k = self.turn * self.turn * (3.0 - 2.0 * self.turn);
        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, a[3] + (b[3] - a[3]) * k]
    }
    /// How stormy, 0..1.
    pub fn storm(&self) -> f32 {
        let k = self.turn;
        let s = |w: Weather| if w == Weather::Storm { 1.0 } else { 0.0 };
        s(self.now) * (1.0 - k) + s(self.next) * k
    }
    pub fn haze(&self) -> [f32; 2] {
        let b = self.blend();
        [b[2], b[3]]
    }
}

fn mix3(a: Vec3, b: Vec3, k: f32) -> Vec3 {
    a + (b - a) * k
}

fn toward(azimuth: f32, height: f32) -> Vec3 {
    let (s, c) = azimuth.sin_cos();
    Vec3::new(s * height.cos(), height.sin(), c * height.cos()).normalize_or(Vec3::Y)
}

/// The sun (or the moon) at day `d`, in the place's frame.
pub fn sun(d: f32) -> Vec3 {
    let d = d.rem_euclid(1.0);
    let day = |x: f32| {
        let k = (x / 0.5).clamp(0.0, 1.0);
        toward(k * 2.6 - 0.2, (k * std::f32::consts::PI).sin() * 1.05 + 0.05)
    };
    let moon = toward(2.4, 0.42);
    match d {
        x if x <= 0.5 => day(x),
        x if x < 0.62 => mix3(day(0.5), moon, (x - 0.5) / 0.12).normalize_or(Vec3::Y),
        x if x < 0.9 => moon,
        x => mix3(moon, day(0.0), (x - 0.9) / 0.1).normalize_or(Vec3::Y),
    }
}

/// Noon: no hour of the land's has a clear high sun, so it is made here.
fn noon() -> Sky {
    Sky {
        sun: Vec3::Y,
        sun_color: Vec3::new(1.45, 1.32, 1.12),
        zenith: Vec3::new(0.1, 0.19, 0.42),
        horizon: Vec3::new(0.44, 0.5, 0.58),
        daylight: 1.0,
        storm: 0.0,
        wind: Vec2::new(3.0, 1.0),
        fog: 0.00008,
        aurora: 0.0,
    }
}

fn lerp(a: &Sky, b: &Sky, k: f32) -> Sky {
    let k = k.clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    Sky {
        sun: a.sun,
        sun_color: mix3(a.sun_color, b.sun_color, k),
        zenith: mix3(a.zenith, b.zenith, k),
        horizon: mix3(a.horizon, b.horizon, k),
        daylight: a.daylight + (b.daylight - a.daylight) * k,
        storm: 0.0,
        wind: a.wind.lerp(b.wind, k),
        fog: a.fog + (b.fog - a.fog) * k,
        aurora: a.aurora + (b.aurora - a.aurora) * k,
    }
}

/// The sky at day `d` under `air`, its directions still in the place's
/// frame (`to_world` turns them).
/// `pulse`: the beat, 1 on it falling to 0 (the aurora breathes with it).
pub fn sky(d: f32, air: &Air, pulse: f32, to_world: impl Fn(Vec3) -> Vec3) -> Sky {
    let d = d.rem_euclid(1.0);
    let dawn = Sky::at(Hour::Dawn, 0.0);
    let dusk = Sky::at(Hour::Dusk, 0.0);
    let mut night = Sky::at(Hour::Night, 0.0);
    night.aurora = 0.8;
    let noon = noon();
    let mut s = match d {
        x if x < 0.25 => lerp(&dawn, &noon, x / 0.25),
        x if x < 0.5 => lerp(&noon, &dusk, (x - 0.25) / 0.25),
        x if x < 0.62 => lerp(&dusk, &night, (x - 0.5) / 0.12),
        x if x < 0.9 => night,
        x => lerp(&night, &dawn, (x - 0.9) / 0.1),
    };
    let w = air.blend();
    s.sun = to_world(sun(d));
    s.storm = w[0];
    s.fog = s.fog.max(w[1]);
    // a storm darkens the day
    let grey = air.storm() * 0.55 + w[0] * 0.2;
    s.sun_color *= 1.0 - grey;
    s.daylight *= 1.0 - grey * 0.5;
    s.aurora *= (1.0 - w[0]) * (0.7 + 0.45 * pulse);
    let wind = to_world(Vec3::new(2.0 + w[0] * 8.0, 0.0, 1.0 + w[0] * 6.0));
    s.wind = Vec2::new(wind.x, wind.z);
    s
}

/// The score for the hour and the weather.
pub fn mood(part: Part, weather: Weather) -> Mood {
    if weather == Weather::Storm {
        return Mood::Battle;
    }
    match part {
        Part::Dawn => Mood::Dawn,
        Part::Day => {
            if weather == Weather::Clear {
                Mood::March
            } else {
                Mood::Elegy
            }
        }
        Part::Dusk => Mood::Requiem,
        Part::Night => Mood::Lament,
    }
}
