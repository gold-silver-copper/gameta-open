//! The four shots. Each raises its own town at war (`kinds::War`), waits
//! in `ready` until everything round its camera is there and drawn and
//! its fires are lit, then draws its camera's move.

use super::war::{War, build_in};
use crate::stage::{Cam, Scene};
use architecture::kinds::Kind;
use cathedra::country::{Country, Start};
use cathedra::land::NO_RIDGE;
use cathedra::render::{Atmosphere, Renderer, SKYLINE, View};
use cathedra::sky::{Lights, Sky};
use cathedra::world::{Stood, World};
use glam::{Vec2, Vec3};
use gothic::stone::Light;
use gpu::{Gpu, wgpu};
use std::sync::Arc;

/// The town of this seed: its cathedral is a tall one with west towers.
const SEED: u32 = 1;
/// The light's box round the cathedral, each way.
const LIT: f32 = 224.0;

/// Coventry, 14 November 1940: the cathedral gutted and burning at night.
pub fn coventry() -> Box<dyn Scene> {
    Box::new(Shot::new(War::Blitz))
}

/// Monte Cassino, February 1944: the abbey broken on its height at dawn, under the shells.
pub fn cassino() -> Box<dyn Scene> {
    Box::new(Shot::new(War::Siege))
}

/// Cologne, March to May 1945: the morning after, the cathedral whole in a flattened town.
pub fn koeln() -> Box<dyn Scene> {
    Box::new(Shot::new(War::Fallen))
}

/// Dresden, 13-14 February 1945: the old town in the firestorm, the great church lit by fire.
pub fn dresden() -> Box<dyn Scene> {
    Box::new(Shot::new(War::Firestorm))
}

struct Shot {
    war: War,
    world: Option<World>,
    renderer: Option<Renderer>,
    /// The cathedral's lot, once it is there.
    church: Option<Stood>,
    lit: bool,
    /// Frames the precalc has waited with nothing more to come.
    quiet: u32,
}

impl Shot {
    fn new(war: War) -> Shot {
        Shot {
            war,
            world: None,
            renderer: None,
            church: None,
            lit: false,
            quiet: 0,
        }
    }

    /// Lot coordinates (across the front, back from the street, up from
    /// the floor) of the cathedral to the world.
    fn at(&self, u: f32, v: f32, y: f32) -> Vec3 {
        match &self.church {
            Some(s) => {
                let p = s.stand.at(u, v);
                Vec3::new(p.x, s.level + y, p.y)
            }
            None => Vec3::new(u, y, v),
        }
    }

    fn lot(&self) -> Vec2 {
        self.church.map_or(Vec2::new(100.0, 180.0), |s| s.stand.lot.size)
    }

    /// The middle of the cathedral.
    fn middle(&self) -> Vec3 {
        let l = self.lot();
        self.at(l.x * 0.5, l.y * 0.5, 0.0)
    }

    /// The camera `k` (0..1) of the way through the shot.
    fn cam(&self, k: f32) -> Cam {
        let l = self.lot();
        let mid = l.x * 0.5;
        match self.war {
            // A slow walk up the roofless nave toward the east window.
            War::Blitz => {
                let a = Cam {
                    eye: self.at(mid + 1.5, 22.0, 1.8).into(),
                    at: self.at(mid - 0.5, 120.0, 34.0).into(),
                };
                let b = Cam {
                    eye: self.at(mid - 0.5, 72.0, 2.1).into(),
                    at: self.at(mid - 1.0, 170.0, 19.0).into(),
                };
                crate::stage::dolly(a, b, k)
            }
            // A slow approach over the rubble toward the west front, the towers rising.
            War::Fallen => {
                let a = Cam {
                    eye: self.at(mid - 70.0, -105.0, 9.0).into(),
                    at: self.at(mid, 10.0, 4.0).into(),
                };
                let b = Cam {
                    eye: self.at(mid - 12.0, -48.0, 4.5).into(),
                    at: self.at(mid, 10.0, 32.0).into(),
                };
                crate::stage::dolly(a, b, k)
            }
            // A slow crane up outside the church, its windows lit by the fire inside.
            War::Firestorm => {
                let a = Cam {
                    eye: self.at(mid - 95.0, -55.0, 5.0).into(),
                    at: self.at(mid, 55.0, 18.0).into(),
                };
                let b = Cam {
                    eye: self.at(mid - 105.0, -40.0, 34.0).into(),
                    at: self.at(mid, 65.0, 14.0).into(),
                };
                crate::stage::dolly(a, b, k)
            }
            // A slow approach from low on the slope, looking up at the abbey.
            _ => {
                let a = Cam {
                    eye: self.at(mid - 24.0, -11.0, 1.6).into(),
                    at: self.at(mid - 2.0, 40.0, 20.0).into(),
                };
                let b = Cam {
                    eye: self.at(mid - 12.0, -10.0, 2.0).into(),
                    at: self.at(mid + 2.0, 40.0, 24.0).into(),
                };
                crate::stage::dolly(a, b, k)
            }
        }
    }

    fn lights(&self) -> Lights {
        match self.war {
            War::Fallen => {
                let mut l = Sky::new(8.2).lights();
                let grey = Vec3::splat(l.key_colour.dot(Vec3::splat(1.0 / 3.0)));
                l.key_colour = (l.key_colour * 0.5 + grey * 0.5) * 0.7;
                l.sky_colour = l.sky_colour * 0.5 + Vec3::new(0.14, 0.12, 0.09);
                l
            }
            War::Blitz | War::Firestorm => {
                let mut l = Sky::new(23.0).lights();
                l.key_colour = Vec3::new(0.22, 0.3, 0.55) * 0.5;
                l.sky_colour = Vec3::new(0.05, 0.016, 0.01);
                l
            }
            _ => {
                let mut l = Sky::new(6.55).lights();
                l.sky_colour = l.sky_colour * 0.8 + Vec3::new(0.06, 0.05, 0.06);
                l
            }
        }
    }

    /// The shell burst at `t`, if one is flashing: where, how bright.
    fn burst(&self, t: f32) -> Option<(Vec3, f32)> {
        if self.war != War::Siege {
            return None;
        }
        const AT: [f32; 9] = [1.2, 2.9, 4.1, 6.3, 7.0, 8.8, 10.6, 12.1, 13.4];
        AT.iter().enumerate().find_map(|(i, &s)| {
            let d = t - s;
            (0.0..0.7).contains(&d).then(|| {
                let h = seed::mix(i as u64, 0x5e11);
                let r = |k: u64| ((seed::mix(h, k) % 1000) as f32) / 1000.0;
                let l = self.lot();
                let p = self.at(l.x * (r(1) * 1.6 - 0.3), l.y * (r(2) * 0.9 - 0.4), 2.0 + r(3) * 8.0);
                (p, 9.0 * (-d * 6.0).exp())
            })
        })
    }

    /// Brings the town round `at`: what the workers raised goes to the renderer.
    fn bring(&mut self, gpu: &Gpu, at: Vec3) {
        let (Some(world), Some(r)) = (&mut self.world, &mut self.renderer) else {
            return;
        };
        world.follow(at);
        for key in world.gone.drain(..) {
            r.remove(key);
        }
        for (key, drawn) in world.fresh.drain(..) {
            if !drawn.indices.is_empty() {
                r.add(gpu, key, drawn);
            }
        }
        while r.uploading() > 0 {
            let (whole, _) = r.upload(gpu, world.rank(at));
            for key in whole {
                world.drawn(key);
            }
        }
    }

    /// The light's maps drawn round the cathedral, with its fires.
    fn relight(&mut self, gpu: &Gpu) {
        let mid = self.middle();
        let (Some(world), Some(r)) = (&self.world, &mut self.renderer) else {
            return;
        };
        let lo = Vec3::new(mid.x - LIT, world.low() - 1.0, mid.z - LIT);
        let hi = Vec3::new(mid.x + LIT, world.top() + 2.0, mid.z + LIT);
        let mut lights: Vec<Light> = world
            .lights()
            .filter(|l| l.pos.cmpge(lo).all() && l.pos.cmple(hi).all())
            .copied()
            .collect();
        lights.sort_by(|a, b| a.pos.distance(mid).total_cmp(&b.pos.distance(mid)));
        lights.truncate(255);
        r.region_changed(gpu, lo, hi, mid.y - 16.0, &lights);
    }
}

impl Scene for Shot {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        let war = self.war;
        let country = Arc::new(Country::with_builder(SEED, move |kind, lot| {
            build_in(war, kind, lot)
        }));
        self.world = Some(World::with_country(country, Start::Cathedral));
        self.renderer = Some(Renderer::new(gpu, format).map_err(|e| e.to_string())?);
        Ok(())
    }

    fn ready(&mut self, gpu: &Gpu, _target: &wgpu::TextureView, _size: [u32; 2]) -> Result<bool, String> {
        let Some(world) = &mut self.world else {
            return Ok(false);
        };
        // (The workers raise the town in wall-clock time; a script's frames
        // come faster than that, and the precalc counts frames.)
        std::thread::sleep(std::time::Duration::from_millis(12));
        let Some((start, _, _)) = world.started() else {
            return Ok(false);
        };
        if self.church.is_none() {
            // The cathedral is a little ahead of where a walker starts:
            // once all round the start is there, the great church nearest it.
            self.bring(gpu, start);
            let waiting = self.world.as_ref().map_or(1, |w| w.counts().1);
            self.quiet = if waiting == 0 { self.quiet + 1 } else { 0 };
            if self.quiet < 10 {
                return Ok(false);
            }
            self.quiet = 0;
            if let Some(w) = &self.world {
                // The greatest church near the start.
                let near = |s: &&Stood| s.stand.centre().distance(Vec2::new(start.x, start.z)) < 260.0;
                self.church = w
                    .stoods()
                    .filter(|s| matches!(s.stand.kind, Kind::Cathedral | Kind::Minster))
                    .filter(near)
                    .min_by(|a, b| {
                        let far = |s: &Stood| s.stand.centre().distance(Vec2::new(start.x, start.z));
                        far(a).total_cmp(&far(b))
                    })
                    .copied();
            }
            return Ok(false);
        }
        let mid = self.middle();
        self.bring(gpu, mid);
        let waiting = self.world.as_ref().map_or(1, |w| w.counts().1);
        self.quiet = if waiting == 0 { self.quiet + 1 } else { 0 };
        if self.quiet < 30 {
            return Ok(false);
        }
        if !self.lit {
            self.relight(gpu);
            self.lit = true;
        }
        Ok(true)
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let cam = self.cam(t / length.max(1e-3));
        let eye = Vec3::from(cam.eye);
        self.bring(gpu, self.middle());
        if self.renderer.as_ref().is_some_and(|r| r.stale) {
            self.relight(gpu);
        }
        let flash = self.burst(t);
        let atmosphere = match self.war {
            War::Fallen => Atmosphere {
                mode: 2.0,
                smoke: 0.4,
                glow: 0.0,
                fire: self.middle() - Vec3::Y * 4.0,
                spread: 200.0,
                ..Default::default()
            },
            War::Firestorm => Atmosphere {
                mode: 1.0,
                smoke: 0.45,
                glow: 0.6,
                fire: self.middle() + Vec3::Y * 4.0,
                spread: 140.0,
                ..Default::default()
            },
            War::Blitz => Atmosphere {
                mode: 1.0,
                smoke: 1.0,
                glow: 1.0,
                fire: self.middle() + Vec3::Y * 4.0,
                spread: 110.0,
                ..Default::default()
            },
            _ => Atmosphere {
                mode: 2.0,
                smoke: 0.9,
                glow: 0.25,
                fire: self.middle() - Vec3::Y * 6.0,
                spread: 160.0,
                flash: flash.map_or(Vec3::ZERO, |f| f.0),
                flash_power: flash.map_or(0.0, |f| f.1),
                flash_reach: 40.0,
            },
        };
        let skyline = self
            .world
            .as_ref()
            .map_or([[[NO_RIDGE; 4], [0.0; 4]]; SKYLINE], World::skyline);
        let view = View {
            eye: view::Eye::looking(eye, Vec3::from(cam.at) - eye),
            fov: 62f32.to_radians(),
            time: t,
            exposure: match self.war {
                War::Blitz => 1.6,
                War::Firestorm => 1.05,
                War::Fallen => 1.1,
                _ => 1.2,
            },
            sky: self.lights(),
            skyline,
            atmosphere,
        };
        let Some(r) = &mut self.renderer else {
            return Ok(());
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        r.draw(gpu, &mut encoder, target, size, &view);
        r.submit(gpu, encoder);
        Ok(())
    }
}
