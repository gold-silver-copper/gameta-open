//! The shots: a camera on a wet street of the city, the night round it.

use crate::sets::nightline::buildings::Kind;
use crate::sets::nightline::map::{Key, Map};
use crate::sets::nightline::render::{LAMPS, Light, Mode, Renderer, View};
use glam::{DVec2, Vec3};
use gpu::{Gpu, wgpu};
use crate::stage::{Cam, Scene, dolly, ease};

/// The city every shot is in: its tallest spire stands on the skyline.
const SEED: u32 = 1940;

/// London, September 1940: blackout, fires, searchlights, flak and
/// barrage balloons; the camera low on a wet street, pushing towards the spire.
pub fn blitz() -> Box<dyn Scene> {
    Box::new(Night::new(Mode::Blitz))
}

/// VE night, 8 May 1945: every light on, searchlights in a V, fireworks;
/// the camera craning up over the avenue.
pub fn ve_night() -> Box<dyn Scene> {
    Box::new(Night::new(Mode::Victory))
}

/// Berlin, 1 September 1939: the city lit, then blacked out district by
/// district towards the camera, high over the avenue, until one searchlight
/// tests the sky.
pub fn berlin_blackout() -> Box<dyn Scene> {
    Box::new(Night::new(Mode::Blackout))
}

/// Hamburg, July 1943: the firestorm. Whole districts burning, a column of
/// fire and smoke over the centre, embers on the storm wind; the camera
/// craning up from the street into the smoke.
pub fn hamburg() -> Box<dyn Scene> {
    Box::new(Night::new(Mode::Storm))
}

/// Berlin, April 1945: ruined blocks, scattered fires, the guns flashing on
/// the horizon and rockets arcing over; the camera low down the avenue.
pub fn berlin_1945() -> Box<dyn Scene> {
    Box::new(Night::new(Mode::Fall))
}

struct Shot {
    from: Cam,
    to: Cam,
    anchor: Vec3,
    fires: Vec<Light>,
}

struct Night {
    mode: Mode,
    renderer: Option<Renderer>,
    map: Option<Map>,
    shot: Option<Shot>,
}

impl Night {
    fn new(mode: Mode) -> Night {
        Night { mode, renderer: None, map: None, shot: None }
    }
}

/// The spire, and the street that runs at it from 450..900 m off.
fn frame(map: &mut Map, mode: Mode) -> Option<Shot> {
    let (base, top, p, dir) = {
        let tile = map.tile(Key::START)?;
        let origin = tile.origin();
        let city = &tile.city;
        let spire = city.buildings.iter().find(|b| b.kind == Kind::Spire)?;
        let top = city
            .masses
            .get(spire.first as usize..(spire.first + spire.count) as usize)?
            .iter()
            .map(|m| m.top)
            .fold(0.0, f64::max);
        let base = spire.centre + origin;
        let mut best: Option<(f64, DVec2, DVec2)> = None;
        for road in &city.roads {
            if road.alley || road.lanes < 2 {
                continue;
            }
            let len = road.length();
            let mut along = 20.0;
            while along < len - 20.0 {
                let p = road.line.point(along, 0.0) + origin;
                let t = road.line.tangent(along).normalize_or_zero();
                let to = base - p;
                let dist = to.length();
                let k = t.dot(to / dist.max(1.0));
                if (450.0..900.0).contains(&dist) && k.abs() > 0.99 {
                    let score = (dist - 650.0).abs() - k.abs() * 400.0 - f64::from(road.lanes) * 10.0;
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, p, t * k.signum()));
                    }
                }
                along += 8.0;
            }
        }
        let (_, p, dir) = best?;
        (base, top, p, dir)
    };
    map.load_now(p);
    let ground = |q: DVec2| map.height(q.x, q.y) as f32;
    let v3 = |q: DVec2, y: f32| [q.x as f32, y, q.y as f32];
    let side = DVec2::new(-dir.y, dir.x);
    let anchor = Vec3::new(base.x as f32, ground(base), base.y as f32);
    let spire_at = |h: f32| [anchor.x, anchor.y + h, anchor.z];
    let top = top as f32 - anchor.y;
    let (from, to) = match mode {
        Mode::Victory => {
            let a = p + side * 1.5;
            let b = p + dir * 150.0;
            (
                Cam { eye: v3(a, ground(a) + 2.0), at: spire_at(top * 0.45) },
                Cam { eye: v3(b, ground(b) + 85.0), at: spire_at(top * 0.25) },
            )
        }
        Mode::Blackout => {
            let a = p - dir * 200.0 + side * 20.0;
            let b = p + dir * 120.0 + side * 8.0;
            let far = |k: f64| v3(base + dir * k, ground(base + dir * k));
            (
                Cam { eye: v3(a, ground(a) + 85.0), at: far(250.0) },
                Cam { eye: v3(b, ground(b) + 60.0), at: far(300.0) },
            )
        }
        Mode::Storm => {
            let a = p + side * 3.0;
            let b = p + dir * 45.0 + side * 3.0;
            (
                Cam { eye: v3(a, ground(a) + 1.7), at: spire_at(top * 0.45) },
                Cam { eye: v3(b, ground(b) + 150.0), at: spire_at(top * 0.6) },
            )
        }
        Mode::Fall => {
            let a = p + side * 5.5;
            let b = a + dir * 70.0;
            (
                Cam { eye: v3(a, ground(a) + 1.1), at: spire_at(top * 0.12) },
                Cam { eye: v3(b, ground(b) + 2.8), at: spire_at(top * 0.2) },
            )
        }
        Mode::Blitz => {
            let a = p + side * 2.5;
            let b = a + dir * 90.0;
            (
                Cam { eye: v3(a, ground(a) + 0.7), at: spire_at(top * 0.2) },
                Cam { eye: v3(b, ground(b) + 7.0), at: spire_at(top * 0.32) },
            )
        }
    };
    let fires = match mode {
        Mode::Blitz => burning(map, p, dir, Burn { most: 12, ahead: 0.75, far: 900.0, apart: 70.0, ruined: false }),
        Mode::Storm => burning(map, p, dir, Burn { most: LAMPS, ahead: 0.2, far: 1200.0, apart: 55.0, ruined: false }),
        Mode::Fall => burning(map, p, dir, Burn { most: LAMPS, ahead: 0.5, far: 900.0, apart: 50.0, ruined: true }),
        _ => Vec::new(),
    };
    Some(Shot { from, to, anchor, fires })
}

/// A block on the skyline: well off the street, far enough to be seen over it.
fn i_far(dist: f64, lateral: f64) -> bool {
    dist > 250.0 && lateral < dist * 0.45
}

/// Which blocks burn: at most `most`, at least `ahead` (cosine) in front
/// of the camera and no further than `far`, `apart` metres from each other;
/// `ruined`: only the stumps of them left to burn.
struct Burn {
    most: usize,
    ahead: f64,
    far: f64,
    apart: f32,
    ruined: bool,
}

/// The blocks burning in sight of the street: the low ones ahead of the
/// camera, either side, set apart from each other.
fn burning(map: &Map, p: DVec2, dir: DVec2, burn: Burn) -> Vec<Light> {
    let mut all: Vec<(f64, Light)> = Vec::new();
    for tile in map.tiles_near(p, burn.far) {
        let origin = tile.origin();
        for m in &tile.city.masses {
            let c = m.centre + origin;
            let to = c - p;
            let dist = to.length();
            let ahead = to.dot(dir) / dist.max(1.0);
            let high = m.top - m.street;
            if m.bottom - m.street > 1.0 || !(10.0..90.0).contains(&high) || !(40.0..burn.far).contains(&dist) || ahead < burn.ahead {
                continue;
            }
            let pick = seed::unit(seed::mix(u64::from(m.seed), 0x6669_7265));
            let r = m.half.max_element().min(28.0) as f32;
            // The blocks lining the street first, then the skyline's.
            let lateral = (to.x * dir.y - to.y * dir.x).abs();
            all.push((
                f64::from(pick) + dist / if burn.ruined { 400.0 } else { 1500.0 } + if lateral < 70.0 || (i_far(dist, lateral)) { 0.0 } else { 0.6 },
                Light {
                    at: Vec3::new(c.x as f32, (m.street + high * if burn.ruined { 0.25 } else { 0.55 }) as f32, c.y as f32),
                    colour: Vec3::new(1.0, 0.38, 0.08) * 8.0,
                    reach: r,
                    high: if burn.ruined { (m.street + high.min(26.0)) as f32 } else { m.top as f32 },
                },
            ));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Light> = Vec::new();
    for (_, l) in all {
        if out.len() >= burn.most {
            break;
        }
        if out.iter().all(|o| (o.at - l.at).length() > burn.apart) {
            out.push(l);
        }
    }
    out
}

impl Scene for Night {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        self.renderer = Some(Renderer::new(gpu, format, SEED));
        Ok(())
    }

    fn ready(&mut self, gpu: &Gpu, _target: &wgpu::TextureView, _size: [u32; 2]) -> Result<bool, String> {
        let map = self.map.get_or_insert_with(|| Map::new(SEED));
        if self.shot.is_none() {
            self.shot = Some(frame(map, self.mode).ok_or("nightline: no street runs at the spire")?);
        }
        let (Some(r), Some(shot)) = (&mut self.renderer, &self.shot) else {
            return Ok(false);
        };
        for cam in [shot.from, shot.to] {
            let at = DVec2::new(cam.eye[0].into(), cam.eye[2].into());
            map.load_now(at);
            r.offer(map);
            r.settle(gpu, at);
        }
        Ok(true)
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let (Some(r), Some(shot)) = (&mut self.renderer, &self.shot) else {
            return Ok(());
        };
        let k = ease(0.0, length.max(0.1), t);
        let cam = dolly(shot.from, shot.to, k * 0.5 + (t / length.max(0.1)) * 0.5);
        let eye = Vec3::from(cam.eye);
        let span = t / length.max(0.1);
        // fov, haze, lamps, exposure.
        let (fov, fog, lamps, exposure) = match self.mode {
            Mode::Blitz => (0.75, [0.016, 0.008, 0.005, 0.0022], 0.0, 1.4),
            Mode::Victory => (0.85, [0.026, 0.014, 0.030, 0.0022], 1.5, 1.25),
            // The city's own glow in the haze, gone with its lights.
            Mode::Blackout => {
                let lit = (1.0 - ease(0.15, 0.85, span)) * 0.5;
                (0.85, [0.010 + 0.024 * lit, 0.010 + 0.013 * lit, 0.016 + 0.004 * lit, 0.0016], 2.0, 1.3)
            }
            Mode::Storm => (0.95, [0.035, 0.012, 0.004, 0.0026], 0.0, 1.15),
            Mode::Fall => (0.72, [0.010, 0.007, 0.006, 0.0024], 0.0, 1.25),
        };
        let view = View {
            eye: view::Eye::looking(eye, (Vec3::from(cam.at) - eye).normalize_or(Vec3::NEG_Z)),
            fov,
            time: t + 3.0,
            mode: self.mode,
            fog,
            lamps,
            anchor: shot.anchor,
            fires: &shot.fires,
            exposure,
            // The blackout's edge: far beyond the city at first, past the eye by the end.
            sweep: if self.mode == Mode::Blackout { 6000.0 - 6300.0 * ease(0.12, 0.82, span) } else { 0.0 },
        };
        r.draw(gpu, (target, size), &view);
        Ok(())
    }
}
