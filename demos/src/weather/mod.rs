//! WEATHER: a demoscene demo of the atmosphere at work, on one real week.
//! NOAA's GFS analyses of 23-29 September 2022: the jet streams and the
//! trade winds as particles, the rain belt and the isobars; Hurricane Ian
//! from orbit along its IBTrACS best track, then inside its eye, then
//! ashore in Florida; a night thunderstorm over METROPOLIS's Manhattan,
//! lightning on NASA's LIS/OTD climatology; and the planet's weather as a
//! whole. To a score where wind is tempo and pressure is harmony.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod data;
mod gfx;
mod grib;
mod music;
mod story;
mod timeline;

use engine::clock::Clock;
use engine::gfx::{Frame as _, Gpu};
use engine::music::Levels;
use engine::{Demo, Layer as _};
use crate::metropolis::Metropolis;

/// WEATHER as the engine runs it.
pub struct Weather {
    world: timeline::World,
    data: Option<Loaded>,
    city: Metropolis,
}

/// The data the GPU side is built from (dropped once it is uploaded).
struct Loaded {
    sky: data::Sky,
    winds: data::Winds,
    lightning: Vec<f32>,
}

/// The fastest wind of each time (m/s) and where.
fn fastest(w: &data::Winds) -> Vec<(f32, f64, f64)> {
    let per = data::NI * data::NJ;
    w.cells
        .chunks(per)
        .map(|c| {
            let (mut best, mut at) = (0.0f32, 0usize);
            for (i, v) in c.iter().enumerate() {
                let s = (v[0] * v[0] + v[1] * v[1]).sqrt();
                if s > best {
                    best = s;
                    at = i;
                }
            }
            let (lat, lon) = grid_ll(at);
            (best, lat, lon)
        })
        .collect()
}

/// The latitude and longitude of GFS cell `i`.
fn grid_ll(i: usize) -> (f64, f64) {
    let (j, k) = (i / data::NI, i % data::NI);
    let lon = k as f64 * 0.5;
    (90.0 - j as f64 * 0.5, if lon > 180.0 { lon - 360.0 } else { lon })
}

/// Per sky time: the heaviest rain, and the lowest pressure and where.
fn extremes(s: &data::Sky) -> (Vec<f32>, Vec<(f32, f64, f64)>) {
    let per = data::NI * data::NJ;
    s.cells
        .chunks(per)
        .map(|c| {
            let rain = c.iter().map(|v| v[1]).fold(0.0f32, f32::max);
            let (mut low, mut at) = (2000.0f32, 0usize);
            for (i, v) in c.iter().enumerate() {
                if v[2] < low {
                    low = v[2];
                    at = i;
                }
            }
            let (lat, lon) = grid_ll(at);
            (rain, (low, lat, lon))
        })
        .unzip()
}

/// The highs and lows of sea-level pressure at sky time `k`: cells that
/// are the extreme of the 10 degrees round them, between 60 S and 70 N.
fn centres(s: &data::Sky, k: usize) -> Vec<(bool, f32, f64, f64)> {
    let per = data::NI * data::NJ;
    let Some(c) = s.cells.get(k * per..(k + 1) * per) else {
        return Vec::new();
    };
    let p = |j: usize, i: usize| c.get(j * data::NI + i % data::NI).map_or(1013.0, |v| v[2]);
    let mut out = Vec::new();
    for j in (40..300).step_by(4) {
        for i in (0..data::NI).step_by(4) {
            let v = p(j, i);
            let (mut lo, mut hi) = (true, true);
            for dj in -10i64..=10 {
                for di in -10i64..=10 {
                    let (jj, ii) = ((j as i64 + dj) as usize, (i as i64 + di + data::NI as i64) as usize);
                    let w = p(jj, ii);
                    lo &= v <= w;
                    hi &= v >= w;
                }
            }
            if (lo && v < 1008.0) || (hi && v > 1020.0) {
                let (lat, lon) = grid_ll(j * data::NI + i);
                out.push((hi, v, lat, lon));
            }
        }
    }
    out.truncate(24);
    out
}

impl Demo for Weather {
    const TITLE: &'static str = "WEATHER";
    const NAME: &'static str = "weather";
    const EXPLORE_KEYS: &'static str = "drag turn, wheel zoom, a/d scrub time, 1 jet 2 surface 3 rain 4 lightning, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    const LOOK: engine::gfx::Look = engine::gfx::Look {
        flare_rays: [40.0, 7.0, 0.6],
        water: false,
        flash_lifts: true,
    };
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Weather, String> {
        let t0 = std::time::Instant::now();
        let (sky, winds, track, lightning, city) = std::thread::scope(|s| {
            let sky = s.spawn(data::sky);
            let winds = s.spawn(data::winds);
            let track = s.spawn(data::ian);
            let lightning = s.spawn(data::lightning);
            let city = s.spawn(Metropolis::load);
            let j = |what: &str| format!("{what} failed to load");
            (
                sky.join().map_err(|_| j("GFS sky")),
                winds.join().map_err(|_| j("GFS winds")),
                track.join().map_err(|_| j("IBTrACS")),
                lightning.join().map_err(|_| j("LIS/OTD")),
                city.join().map_err(|_| j("METROPOLIS")),
            )
        });
        let (sky, winds, track, lightning, city) = (sky??, winds??, track??, lightning??, city??);
        let (rain, lows) = extremes(&sky);
        let at = |lat: f64, lon: f64| {
            let j = ((90.0 - lat) / 0.5) as usize;
            let i = ((lon + 180.0) / 0.5) as usize;
            lightning.rate.get(j * data::LI + i).copied().unwrap_or(0.0)
        };
        let world = timeline::World {
            flashes: lightning.per_second,
            nyc_rate: at(40.75, -73.99),
            maracaibo: at(9.75, -71.6),
            jets: fastest(&winds),
            rain,
            lows,
            centres: centres(&sky, 22),
            track,
        };
        eprintln!("weather: data in {:.1}s", t0.elapsed().as_secs_f32());
        Ok(Weather {
            world,
            data: Some(Loaded {
                sky,
                winds,
                lightning: lightning.rate,
            }),
            city,
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        let d = self.data.take().ok_or("the data is already on the GPU")?;
        let city = self.city.scene(gpu)?;
        gfx::Gfx::new(
            gpu,
            &gfx::Inputs {
                sky: &d.sky,
                winds: &d.winds,
                lightning: &d.lightning,
            },
            city,
        )
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        let mut f = timeline::frame(&self.world, clock, size, levels);
        // The storm falls on METROPOLIS's city, drawn from the storm's
        // camera; its stage (the camera as the city has it) becomes ours.
        if let gfx::Show::Pending(storm, bolt) = f.show {
            if let Some(camera) = f.stage.views.first().map(|v| v.camera) {
                let cf = self.city.layer(&camera, clock, size, levels);
                f.stage = cf.stage().clone();
                f.show = gfx::Show::City(Box::new(cf), storm, bolt);
            } else {
                f.show = gfx::Show::Pending(storm, bolt);
            }
        }
        f
    }

    fn explore(&mut self, e: &mut timeline::Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::explore(e, &self.world, clock, song, size, levels)
    }
}

/// Runs WEATHER with this process's command line.
pub fn run() {
    engine::run::<Weather>();
}
