//! DEEP TIME: a demoscene demo that travels through time instead of space.
//! The camera holds on the one planet while the clock runs: Pangaea 250
//! million years ago, the continents drifting to today on the PALEOMAP
//! PaleoDEMs, the Himalaya rising; the ice of the Last Glacial Maximum and
//! the sea 120 metres lower, Doggerland and Beringia dry; the thaw and the
//! first cities' lights; then forward, the sea rising over Manhattan, the
//! Netherlands and Shanghai metre by metre. To a hand-written score.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

mod data;
mod gfx;
mod music;
mod timeline;

use engine::clock::Clock;
use engine::gfx::{Card, Frame, Gpu, Mix, Renderer, Scene, Views};
use engine::music::Levels;
use engine::{Demo, Layer as _};
use crate::metropolis::Metropolis;

/// DEEP TIME as the engine runs it.
pub struct DeepTime {
    world: timeline::World,
    data: Option<Loaded>,
    city: Metropolis,
}

/// The data the GPU side is built from (dropped once it is uploaded).
struct Loaded {
    paleo: data::Paleo,
    ice: data::Ice,
    elevation: (Vec<f32>, [u32; 2]),
    regions: Vec<data::Region>,
    flood: data::Region,
}

/// The demo's scene, and METROPOLIS's for the flooded Manhattan.
pub struct Scenes {
    own: gfx::Gfx,
    city: <Metropolis as Demo>::Scene,
}

type CityFrame = <<Metropolis as Demo>::Scene as Scene>::Frame;

/// A frame: the demo's own, and over Manhattan METROPOLIS's city under it.
pub struct DFrame {
    own: gfx::FrameDesc,
    city: Option<CityFrame>,
}

impl Frame for DFrame {
    fn post(&mut self) -> &mut engine::gfx::PostU {
        &mut self.own.post
    }
    fn glyphs(&self) -> &[engine::gfx::Glyph] {
        &self.own.glyphs
    }
    fn stage(&self) -> &engine::gfx::Stage {
        &self.own.stage
    }
}

/// The scene as one (the frames draw through [`DeepTime::render`]).
impl Scene for Scenes {
    type Frame = DFrame;
    fn warmup(&self) -> f64 {
        self.city.warmup()
    }
    fn seek(&mut self, t: f64) {
        self.city.seek(t);
    }
    fn prepare(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, views: &Views, frame: &DFrame, size: [u32; 2]) {
        self.own.prepare(gpu, enc, views, &frame.own, size);
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, frame: &DFrame, size: [u32; 2]) {
        self.own.draw(pass, views, &frame.own, size);
    }
}

/// The Himalaya's height in each PaleoDEM frame over today's: the 99th
/// percentile of the ground in a box round Tibet (in each frame's own
/// coordinates, so it follows India north).
fn himalaya(p: &data::Paleo) -> Vec<f32> {
    let [w, h] = [p.size[0] as usize, p.size[1] as usize];
    let per = w * h;
    let mut out = Vec::new();
    for i in 0..p.ages.len() {
        let mut v: Vec<f32> = Vec::new();
        for y in 0..h {
            let lat = 90.0 - (y as f32 + 0.5) * 180.0 / h as f32;
            if !(0.0..=45.0).contains(&lat) {
                continue;
            }
            for x in 0..w {
                let lon = -180.0 + (x as f32 + 0.5) * 360.0 / w as f32;
                if (60.0..=110.0).contains(&lon)
                    && let Some(e) = p.elev.get(i * per + y * w + x)
                {
                    v.push(*e);
                }
            }
        }
        v.sort_by(f32::total_cmp);
        out.push(v.get(v.len() * 99 / 100).copied().unwrap_or(0.0).max(0.0));
    }
    let today = out.first().copied().unwrap_or(1.0).max(1.0);
    out.iter().map(|x| (x / today).clamp(0.0, 1.0)).collect()
}

impl Demo for DeepTime {
    const TITLE: &'static str = "DEEP TIME";
    const NAME: &'static str = "deeptime";
    const EXPLORE_KEYS: &'static str = "drag turn, wheel zoom, a/d scrub time, 1-4 eras, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = Scenes;
    type Explore = timeline::Explore;

    fn load() -> Result<DeepTime, String> {
        let t0 = std::time::Instant::now();
        let (paleo, ice, sea, elevation, regions, flood, city) = std::thread::scope(|s| {
            let paleo = s.spawn(data::paleo);
            let ice = s.spawn(data::ice);
            let sea = s.spawn(data::sea_level);
            let elevation = s.spawn(data::elevation);
            let regions = s.spawn(|| {
                timeline::REGIONS
                    .iter()
                    .map(|&((lat, lon), z, n, dz)| data::region(lat, lon, z, n, dz))
                    .collect::<Result<Vec<_>, String>>()
            });
            let ((lat, lon), z, n) = timeline::FLOOD;
            let flood = s.spawn(move || data::region(lat, lon, z, n, None));
            let city = s.spawn(Metropolis::load);
            let j = |what: &str| format!("{what} failed to load");
            (
                paleo.join().map_err(|_| j("paleogeography")),
                ice.join().map_err(|_| j("ice")),
                sea.join().map_err(|_| j("sea level")),
                elevation.join().map_err(|_| j("elevation")),
                regions.join().map_err(|_| j("regions")),
                flood.join().map_err(|_| j("Manhattan")),
                city.join().map_err(|_| j("METROPOLIS")),
            )
        });
        let (paleo, ice, sea, elevation, regions, flood, city) = (paleo??, ice??, sea??, elevation??, regions??, flood??, city??);
        let world = timeline::World {
            sea,
            paleo_ages: paleo.ages.clone(),
            ice_ages: ice.ages.clone(),
            himalaya: himalaya(&paleo),
            regions: regions.iter().map(|r| (r.extent_m, r.centre)).collect(),
            flood: (flood.extent_m, flood.centre),
        };
        eprintln!("deeptime: data in {:.1}s", t0.elapsed().as_secs_f32());
        Ok(DeepTime {
            world,
            data: Some(Loaded {
                paleo,
                ice,
                elevation,
                regions,
                flood,
            }),
            city,
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<Scenes, String> {
        let d = self.data.take().ok_or("the data is already on the GPU")?;
        let own = gfx::Gfx::new(
            gpu,
            &gfx::Inputs {
                paleo: &d.paleo,
                ice: &d.ice,
                elevation: &d.elevation,
                regions: &d.regions,
                flood: &d.flood,
            },
        )?;
        Ok(Scenes {
            own,
            city: self.city.scene(gpu)?,
        })
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> DFrame {
        let (own, city) = timeline::frame(&self.world, clock, size, levels);
        let city = city.then(|| {
            let camera = own.stage.views.first().map(|v| v.camera).unwrap_or_else(|| engine::world::Camera::look(
                engine::world::Space::Globe,
                glam::DVec3::Z * 3.0,
                glam::DVec3::ZERO,
                glam::DVec3::Y,
                40.0,
                0.1,
                None,
            ));
            self.city.layer(&camera, clock, size, levels)
        });
        DFrame { own, city }
    }

    fn explore(&mut self, e: &mut timeline::Explore, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> DFrame {
        DFrame {
            own: timeline::explore(e, &self.world, clock, song, size, levels),
            city: None,
        }
    }

    /// Over Manhattan the city (METROPOLIS's layer) and the water (ours)
    /// meet by depth; otherwise the demo's own scene alone.
    fn render(r: &mut Renderer, scene: &mut Scenes, frame: &mut DFrame, size: [u32; 2], out: &wgpu::TextureView) {
        match &frame.city {
            Some(city) => {
                let mut hud = Card {
                    post: frame.own.post,
                    glyphs: std::mem::take(&mut frame.own.glyphs),
                    stage: frame.own.stage.clone(),
                };
                r.render_mix((&mut scene.city, city), (&mut scene.own, &frame.own), Mix::Depth(1.0), &mut hud, size, out);
                frame.own.glyphs = hud.glyphs;
            }
            None => r.render(&mut scene.own, &mut frame.own, size, out),
        }
    }
}

/// Runs DEEP TIME with this process's command line.
pub fn run() {
    engine::run::<DeepTime>();
}
