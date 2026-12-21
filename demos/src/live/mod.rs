//! LIVE: a demoscene demo that is different every time it runs. At launch
//! it takes the planet's pulse from live public feeds (every airliner in
//! the air, the earthquakes and fires of the past day, the ISS's orbit),
//! computes the Sun and the Moon for this second, and plays the planet as
//! it is now: from orbit, over the busy hemispheres, through the restless
//! Earth, under the ISS, into the night side's lights. The score's pulse
//! is the number of aircraft in the air, and the quakes strike in it.
//! After the acts it stays on as the live view, on the wall clock, while
//! background threads keep streaming the feeds ([`feeds`]). Without a
//! network it plays a recorded snapshot and says so.
//!
//! Keys: Space pause, Left/Right previous/next scene, E the live view,
//! F fullscreen, Esc or Q quit.

mod feeds;
mod gfx;
mod instances;
mod music;
mod orbit;
mod places;
mod sky;
mod timeline;

use engine::Demo;
use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;
use gfx::Point;

/// LIVE as the engine runs it.
pub struct Live {
    world: timeline::World,
    points: Option<Vec<Point>>,
}

/// The records of the aircraft in region `r`.
fn region_stats(r: usize, flights: &[feeds::Flight]) -> timeline::RegionStats {
    let Some(reg) = places::REGIONS.get(r) else {
        return timeline::RegionStats::default();
    };
    let inside: Vec<&feeds::Flight> = flights
        .iter()
        .filter(|f| places::inside(reg, f64::from(f.lat), f64::from(f.lon)))
        .collect();
    let name = |f: &feeds::Flight| if f.callsign.is_empty() { "UNNAMED".to_string() } else { feeds::clean(&f.callsign) };
    let highest = inside.iter().max_by(|a, b| a.alt.total_cmp(&b.alt)).map(|f| (name(f), f.alt)).unwrap_or_default();
    let fastest = inside.iter().max_by(|a, b| a.speed.total_cmp(&b.speed)).map(|f| (name(f), f.speed)).unwrap_or_default();
    timeline::RegionStats {
        region: r,
        count: inside.len(),
        highest,
        fastest,
    }
}

/// The ISS's minutes round the Earth, from the elements' mean motion.
fn period_min(tle: &[String; 2]) -> f64 {
    tle[1].get(52..63).and_then(|s| s.trim().parse::<f64>().ok()).map_or(92.9, |revs| 1440.0 / revs.max(1.0))
}

/// The acts' world, their points and their score, from the feeds' state
/// `s` (shared as `state`) and the city lights.
fn world_of(state: feeds::Shared, s: &feeds::State, lights: &places::Lights) -> Result<(timeline::World, Vec<Point>, music::Busy), String> {
        // The acts play now, or at the snapshot's moment when the aircraft
        // could not be fetched (so the sky, hour and traffic agree).
        let epoch = if s.flights.live { s.origin } else { s.recorded };
        let orbit = orbit::Orbit::new(&s.tle.data)?;
        let flights = &s.flights.data;
        let ranked = places::busiest(flights.iter().map(|x| (f64::from(x.lat), f64::from(x.lon))));
        let top = |i: usize| ranked.get(i).map_or(0, |r| r.0);
        let fires = places::busiest(s.fires.data.iter().map(|x| (f64::from(x.lat), f64::from(x.lon))));
        let night_at = epoch + timeline::sim(185.0);
        let world = timeline::World {
            epoch,
            origin: s.origin,
            state,
            live: timeline::Sources {
                flights: s.flights.live,
                quakes: s.quakes.live,
                fires: s.fires.live,
                iss: s.tle.live,
            },
            recorded: s.recorded,
            flights: flights.len(),
            regions: [region_stats(top(0), flights), region_stats(top(1), flights)],
            quakes: s
                .quakes
                .data
                .iter()
                .map(|q| timeline::QuakeInfo {
                    dt: f64::from(q.dt),
                    mag: q.mag,
                    lat: f64::from(q.lat),
                    lon: f64::from(q.lon),
                    place: q.place.clone(),
                })
                .collect(),
            fires: s.fires.data.len(),
            fire_power_gw: s.fires.data.iter().map(|x| f64::from(x.frp)).sum::<f64>() / 1000.0,
            fire_region: fires.first().copied().unwrap_or((0, 0)),
            period_min: period_min(&s.tle.data),
            night_region: lights.darkest_bright_region(night_at),
            dark_share: lights.in_the_dark(night_at),
            orbit,
        };
        let busy = music::Busy::of(s, epoch);
    let centre = epoch - s.origin + (timeline::sim(150.0) + timeline::sim(174.0)) * 0.5;
    let pts = instances::build(s, &world.orbit, centre, instances::Mode::Acts);
    Ok((world, pts, busy))
}

impl Demo for Live {
    const TITLE: &'static str = "LIVE";
    const NAME: &'static str = "live";
    const EXPLORE_KEYS: &'static str = "drag turn, wheel zoom, a/d time rate, space real time, 1-4 layers, i ride the ISS, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Live, String> {
        let t0 = std::time::Instant::now();
        let state = feeds::start()?;
        let lights = engine::assets::night_lights().map(|img| places::Lights::new(&img));
        feeds::first_round(&state, 12.0);
        let lights = lights?;
        let s = state.read().map_err(|_| "the feeds' state is poisoned")?.clone();
        let (world, pts, busy) = world_of(state.clone(), &s, &lights)?;
        let bpm = busy.bpm();
        music::set(busy);
        eprintln!(
            "live: {} ({} aircraft, {} quakes, {} fires) in {:.1}s; pulse {bpm:.1} BPM",
            if s.flights.live { "live" } else { "recorded" },
            s.flights.data.len(),
            s.quakes.data.len(),
            s.fires.data.len(),
            t0.elapsed().as_secs_f32(),
        );
        Ok(Live { world, points: Some(pts) })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        let pts = self.points.take().ok_or("the points are already on the GPU")?;
        gfx::Gfx::new(gpu, &pts)
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(&self.world, clock, size, levels)
    }

    fn explore(&mut self, e: &mut timeline::Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::explore(e, &self.world, clock, song, size, levels)
    }
}

/// Runs LIVE with this process's command line.
pub fn run() {
    engine::run::<Live>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::Explore as _;

    fn world() -> (timeline::World, feeds::Shared) {
        let state = std::sync::Arc::new(std::sync::RwLock::new(feeds::State::recorded(feeds::now()).unwrap()));
        let img = engine::data::Image {
            size: [4, 2],
            pixels: vec![200; 32],
        };
        let s = state.read().unwrap().clone();
        let (w, pts, busy) = world_of(state.clone(), &s, &places::Lights::new(&img)).unwrap();
        assert!(pts.len() > s.flights.data.len() + s.fires.data.len());
        assert_eq!(busy.flights, s.flights.data.len());
        (w, state)
    }

    /// The live view runs on the wall clock: it builds the points once,
    /// again when a feed brings news, and says what is live.
    #[test]
    fn the_live_view_follows_the_feeds() {
        let (w, state) = world();
        let mut e = timeline::Explore::new(0.0);
        let clock = engine::clock::Clock::default();
        let lv = [0.0; engine::music::BANDS];
        let f1 = timeline::explore(&mut e, &w, clock, clock, [640, 400], &lv);
        assert!(f1.upload.is_some(), "the first frame builds the points");
        assert!(!f1.glyphs.is_empty());
        let f2 = timeline::explore(&mut e, &w, clock, clock, [640, 400], &lv);
        assert!(f2.upload.is_none(), "nothing new, nothing rebuilt");
        // A live report arrives.
        {
            let mut s = state.write().unwrap();
            let mut fl = s.flights.data.clone();
            fl.truncate(100);
            let at = feeds::now();
            s.set_flights(fl, at);
        }
        let f3 = timeline::explore(&mut e, &w, clock, clock, [640, 400], &lv);
        let pts = f3.upload.expect("a new report rebuilds the points");
        // 100 live ones fading in, the snapshot's fading out.
        let fading_in = pts.iter().filter(|p| p.a[3] == gfx::FLIGHT && p.b[3] > -1e8).count();
        assert_eq!(fading_in, 100);
        // The GPU's clock is the wall clock from the origin.
        let g = feeds::now() - w.origin;
        assert!((f64::from(f3.points.time[0]) - g).abs() < 5.0);
    }
}
