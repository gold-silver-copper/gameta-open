//! What the walker hears besides the music: the wind, and their own steps
//! (`audio/sfx`'s). This is what the place gives them: the ground a step
//! lands on, the rock the wind whistles over, and the music ([`Score`]:
//! who plays it in calm and in a storm, and what it is told).
//!
//! The ground decides a step, not the gust of the moment: rock where the
//! map's rock share is over half; bare blue ice where the map has it (Hui
//! and Scambos's map); a crust of wind glaze up on the high ice, where the
//! katabatic wind blows hard over the years; else snow, squeaking below
//! about -10 C.

mod running;

use crate::cockpit::Cab;
use synth::play::{Out, Sound};
pub use compose::door::sfx::steps::Ground;
use compose::door::sfx::{Wind, WindKnobs, steps::Steps};

/// Who writes and plays the music of calm weather: dungeon synth's band
/// at its slowest (60 to 72 beats a minute), with no drums and no
/// harpsichord, ever. Standing, the pad and the consort's theme; the organ's
/// pedal comes in when the walker walks.
pub fn calm() -> compose::door::Band {
    use compose::door::chair;
    let never = 2.0;
    compose::door::Band {
        setting: compose::door::Setting {
            tempo: Some((60.0, 72.0)),
            ..compose::door::Setting::default()
        },
        ..compose::door::Band::of(&compose::door::DUNGEON_SYNTH)
    }
    .joining(chair::BASS, 0.4)
    .joining(chair::RIFF, never)
    .joining(chair::DRUMS, never)
}

/// Who writes and plays a storm's: black metal's composer, guitars, bass
/// and drums over dungeon synth's pad and lead. The guitars, the bass and
/// the pad play as soon as the storm has the music; the lead comes in as
/// it grows, the drums when the walker walks in it.
pub fn storm() -> compose::door::Band {
    use compose::door::chair;
    let mut band = compose::door::Band::of(&compose::door::BLACK_METAL);
    for chair in [chair::PAD, chair::LEAD] {
        if let Some(player) = compose::door::DUNGEON_SYNTH.players.get(chair) {
            band = band.with(chair, *player);
        }
    }
    band.joining(chair::LEAD, 0.6).joining(chair::DRUMS, 0.75)
}

/// How much of a storm it must be for the storm's band to take the music
/// over, and how little for the calm one to have it back (a wind of 15
/// and of 11.4 m/s, or as much drift): apart, so that a wind about one of
/// them does not cross back and forth.
pub const STORM: (f32, f32) = (0.5, 0.3);

/// What the walker is doing and the weather, as the music hears of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weather {
    /// 0 standing .. 1 walking.
    pub moving: f32,
    /// The wind, m/s.
    pub wind: f32,
    /// The snow drifting, 0..1.
    pub drift: f32,
    /// 0 the sun well up .. 1 night.
    pub dark: f32,
    /// How exposed the walker stands, 0..1.
    pub open: f32,
}

impl Weather {
    /// How much of a storm it is, 0..1: the wind over 6 m/s (all of it at
    /// 24), or the drift, whichever is more.
    pub fn storm(&self) -> f32 {
        let gust = ((self.wind - 6.0) / 18.0).clamp(0.0, 1.0);
        gust.max(self.drift.clamp(0.0, 1.0))
    }

    /// What the door is told. Intensity follows motion and the storm: 0.2
    /// standing in calm air, half walking in it, and all of it (the song's
    /// peak) walking in a full storm. The room is the open land. The tempo
    /// follows the light: in the dark the song is as slow as it goes,
    /// with the sun up it is at its own tempo and over, and walking lifts
    /// it a little.
    pub fn params(&self) -> [(compose::door::Param, f32); 3] {
        let dark = self.dark.clamp(0.0, 1.0);
        [
            (
                compose::door::Param::Intensity,
                0.2 + 0.3 * self.moving + 0.5 * self.storm(),
            ),
            (compose::door::Param::Place, 0.3 + 0.7 * self.open),
            (compose::door::Param::Speed, 0.6 * (1.0 - dark) + 0.25 * self.moving),
        ]
    }
}

/// The walk's music: the calm band's songs, the storm's when one rises.
pub struct Score {
    pub music: compose::door::Music,
    /// The storm's band has the music.
    stormy: bool,
    /// Seconds it has played.
    age: f32,
}

impl Score {
    /// Songs from `seed` on `out`, in calm weather until told otherwise.
    pub fn start(out: &Out, seed: u64) -> Score {
        let mut music = compose::door::Music::start(out, &calm(), seed);
        music.pace(pace(0.0));
        // The other band's song is made ahead: a storm has its song when
        // it rises, and the calm when it falls.
        music.expect(&[calm(), storm()]);
        Score {
            music,
            stormy: false,
            age: 0.0,
        }
    }

    /// Once a frame of `dt` seconds: the weather now. A storm that rises
    /// past [`STORM`] crosses the music into the storm's band's song on
    /// the next bar line, and one that falls away crosses it back where
    /// the section playing ends. In the dark the horn's call
    /// is held back to a third: it comes forward with the light.
    pub fn tell(&mut self, weather: &Weather, dt: f32) {
        let storm = weather.storm();
        let (rises, falls) = STORM;
        if (storm >= rises && !self.stormy) || (storm <= falls && self.stormy) {
            self.stormy = !self.stormy;
            self.music
                .band(&if self.stormy { self::storm() } else { calm() });
            if self.stormy {
                // A storm arrives: on the next bar line.
                self.music.next_song();
            } else {
                // The calm comes back when the passage playing has ended.
                self.music.end_song();
            }
        }
        for (p, v) in weather.params() {
            self.music.set(p, v);
        }
        let light = 1.0 - weather.dark.clamp(0.0, 1.0);
        self.music.hold(compose::door::chair::LEAD, 0.33 + 0.67 * light, 4.0);
        self.age += dt.max(0.0);
        self.music.pace(pace(self.age));
        self.music.frame(dt);
    }
}

/// What is underfoot, for the step's sound.
#[derive(Clone, Copy, Debug, Default)]
pub struct Underfoot {
    /// The map's share of rock, 0 to 1.
    pub rock: f32,
    /// Degrees Celsius.
    pub temperature: f32,
    /// Metres above the sea.
    pub height: f32,
    /// How hard the katabatic wind blows here over the seasons, m/s
    /// ([`crate::weather::windswept`]): a property of the place.
    pub windswept: f32,
    /// Whether the map has blue ice here.
    pub blue: bool,
}

/// What is underfoot at `x`, `y` in `air`.
pub fn underfoot(
    s: &mut crate::terrain::Sampler,
    x: f64,
    y: f64,
    air: &crate::weather::Air,
) -> Underfoot {
    let g = crate::terrain::Land::ground(s, x, y, crate::walker::FOOTING);
    Underfoot {
        rock: g.rock,
        temperature: air.temperature,
        height: g.h,
        windswept: crate::weather::windswept(s, x, y),
        blue: s.blue(x, y),
    }
}

/// How much of the ground within a couple of hundred metres of `x`, `y`
/// is rock, 0 to 1 (what the wind whistles on).
pub fn rock_around(s: &mut crate::terrain::Sampler, x: f64, y: f64) -> f32 {
    let r = 150.0;
    let around = (0..8).map(|k| {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
        crate::terrain::Land::ground(s, x + r * a.cos(), y + r * a.sin(), 32.0).rock
    });
    around.sum::<f32>() / 8.0
}

/// How many bars the music takes to follow the game, `age` seconds after
/// it started: quick at first, so it sounds at once rather than bringing
/// its roles in one by one over the slow pace, then slow.
pub fn pace(age: f32) -> f32 {
    if age < 20.0 { 1.0 } else { 8.0 }
}

/// Where wind glaze lies: on the high ice (above 1,500 m) where the
/// katabatic wind blows from this hard over the seasons, m/s. The surveys
/// map glaze over about a tenth of the East Antarctic ice above 1,500 m
/// (Scambos and others 2012: 11 percent); this is the speed the windiest
/// tenth of the high ice blows at (tested).
pub const GLAZE: f32 = 5.5;

/// What a step lands on: rock where the map's rock share is over half;
/// blue ice where its map has it; a crust on the high ice where the long
/// wind packs it; else snow, squeaking below -10 C.
pub fn footing(u: Underfoot) -> Ground {
    if u.rock > 0.5 {
        Ground::Rock
    } else if u.blue {
        Ground::Ice
    } else if u.height >= 1500.0 && u.windswept >= GLAZE {
        Ground::Crust
    } else if u.temperature < -10.0 {
        Ground::ColdSnow
    } else {
        Ground::Snow
    }
}

/// Steps, wind, ski edges, engine and running gear.
pub struct Sounds {
    steps: Steps,
    /// The wind's dials.
    pub wind: WindKnobs,
    pub snow: compose::door::sfx::snow::FoleyKnobs,
    engine: compose::door::sfx::EngineKnobs,
    motion: running::Motion,
    _running: Sound,
    _snow: Sound,
    _engine: Sound,
    _wind: Sound,
}

impl Sounds {
    pub fn start(out: Out) -> Sounds {
        let wind = WindKnobs::default();
        let sound = out.add(Wind::new(wind.clone()));
        let snow = compose::door::sfx::snow::FoleyKnobs::default();
        snow.volume.set(0.75);
        let engine = compose::door::sfx::EngineKnobs::default();
        let motion = running::Motion::default();
        // A storm's roar and a step stand out of the music a little.
        out.duck(0.3);
        Sounds {
            steps: Steps::new(&out),
            wind,
            _wind: sound,
            _snow: out.add(compose::door::sfx::snow::Foley::new(snow.clone())),
            _engine: out.add(compose::door::sfx::Engine::new(engine.clone(), 1.7, 29)),
            _running: out.add(running::Running::new(motion.clone())),
            motion,
            snow,
            engine,
        }
    }

    /// Update the exhaust and the motion heard through the cab together.
    /// Speed in m/s along the tread, or through the air for aircraft.
    pub fn running(&self, cab: Cab, note: compose::door::sfx::EngineNote, speed: f32, level: f32) {
        self.engine.set(Some(note), level);
        self.motion.set(cab, note, speed, level);
    }

    pub fn impact(&self) {
        self.motion.impact.set(1.);
    }

    pub fn stopped(&self) {
        self.engine.set(None, 0.0);
        self.motion.quiet();
    }

    /// A step on `g`, `loud` 0..1, from the foot on the `side` (-1 left, 1 right).
    pub fn step(&mut self, g: Ground, loud: f32, side: f32) {
        self.steps.step(g, loud, side);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_underfoot_is_the_real_surface() -> Result<(), String> {
        use antarctica::tiles::{Level, proj};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let store = crate::terrain::Store::open(&dir)?;
        let mut s = crate::terrain::Sampler::new(&store);
        let cold = crate::weather::Air {
            temperature: -30.0,
            ..crate::weather::Air::default()
        };
        // Over the ice above 1,500 m, every 50 km: a crust over about the
        // tenth the surveys find glazed (11 percent of the East Antarctic
        // ice above 1,500 m), not nowhere, not everywhere.
        let (mut high, mut crust) = (0, 0);
        for i in -54..54 {
            for j in -46..46 {
                let (x, y) = (f64::from(i) * 50_000.0, f64::from(j) * 50_000.0);
                let g = s.data(x, y, Level::Continent);
                if g.sea || g.h <= 1500.0 || g.rock >= 0.5 {
                    continue;
                }
                high += 1;
                crust += usize::from(footing(underfoot(&mut s, x, y, &cold)) == Ground::Crust);
            }
        }
        let share = crust as f32 / high.max(1) as f32;
        assert!(
            (0.06..0.18).contains(&share),
            "{crust} of {high} high points are crust"
        );
        // Blue ice where the map has it (the Byrd Glacier's, Cape
        // Crozier's), and not where it hasn't: the places a wind rule once
        // called ice (the dry valleys, the mountains, the windy coasts).
        for (lat, lon) in [(-80.3333333, 159.0), (-77.5166667, 169.4)] {
            let (x, y) = proj::to_map(lat, lon);
            assert_eq!(
                footing(underfoot(&mut s, x, y, &cold)),
                Ground::Ice,
                "{lat} {lon}"
            );
        }
        // The calm domes are not crust.
        for (lat, lon, not) in [
            (-80.35, 77.4, Ground::Crust),
            (-89.99, 0.0, Ground::Crust),
            (-78.4667, 106.8, Ground::Crust),
            (-77.6167, 163.0, Ground::Ice),
            (-77.6, 161.0, Ground::Ice),
            (-78.1667, 162.6667, Ground::Ice),
            (-67.6044, 62.8708, Ground::Ice),
            (-67.0, 142.6667, Ground::Ice),
        ] {
            let (x, y) = proj::to_map(lat, lon);
            assert_ne!(footing(underfoot(&mut s, x, y, &cold)), not, "{lat} {lon}");
        }
        Ok(())
    }

    #[test]
    fn each_ground_breaks_as_it_does() {
        // The ground decides, from what the place is (its rock, its long
        // katabatic wind, the cold), never the gust of the moment: Underfoot
        // holds no wind of the moment to flip on.
        let at = |rock, temperature, height, windswept| {
            footing(Underfoot {
                rock,
                temperature,
                height,
                windswept,
                blue: false,
            })
        };
        let blue = |rock| {
            footing(Underfoot {
                rock,
                temperature: -20.0,
                height: 1000.0,
                windswept: 2.0,
                blue: true,
            })
        };
        assert_eq!(blue(0.0), Ground::Ice);
        assert_eq!(blue(0.8), Ground::Rock);
        assert_eq!(at(0.8, -30.0, 2500.0, 14.0), Ground::Rock);
        assert_eq!(at(0.0, -30.0, 2500.0, 8.0), Ground::Crust);
        // Low down, however hard it blows, the snow is snow.
        assert_eq!(at(0.0, -5.0, 200.0, 14.0), Ground::Snow);
        assert_eq!(at(0.0, -30.0, 3000.0, 3.0), Ground::ColdSnow);
        assert_eq!(at(0.0, -5.0, 300.0, 3.0), Ground::Snow);
    }
}
