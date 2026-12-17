//! INSIDE: a demoscene demo down through the Earth. Through the crust and
//! the Moho under Tibet (CRUST1.0), down the mantle past its phase
//! changes (PREM) between the cold slabs sinking under the Pacific rim
//! and the hot piles rising off the core (TX2019slab tomography and its
//! 130,000 relocated earthquakes), the 2011 Tohoku earthquake's P and S
//! waves traced through the planet with the shadow behind the liquid
//! core, the outer core and its dynamo, the solid inner core; then out
//! along the magnetic field (IGRF-14), over the South Atlantic Anomaly,
//! to the aurora (NOAA OVATION). To a score on the Earth's own notes.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

pub mod data;
pub mod gfx;
pub mod igrf;
pub mod music;
pub mod prem;
pub mod timeline;

use engine::Demo;
use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;
use glam::DVec3;

/// INSIDE as the engine runs it.
pub struct Inside {
    world: timeline::World,
    data: Option<Loaded>,
}

/// What the GPU side is built from (dropped once it is uploaded).
struct Loaded {
    tomo: Vec<[f32; 2]>,
    crust: Vec<[f32; 2]>,
    field: Vec<f32>,
    aurora: Vec<f32>,
    lines: Vec<[f32; 8]>,
    dots: Vec<[f32; 4]>,
}

/// Points of the line sets: every ray of the Tohoku fan (both ways round
/// in the plane of its meridian, a hair in front of the cut face), and
/// the field lines.
fn line_points(
    quake: &data::Quake,
    field: &[igrf::Line],
    core: &[igrf::Line],
    aurora: &[igrf::Line],
) -> Vec<[f32; 8]> {
    let mut out = Vec::new();
    let mut id = 0u32;
    let mut push =
        |pts: &mut dyn Iterator<Item = (DVec3, f64)>, set: usize, out: &mut Vec<[f32; 8]>| {
            id += 1;
            for (p, s) in pts {
                out.push([
                    p.x as f32, p.y as f32, p.z as f32, s as f32, id as f32, set as f32, 0.0, 0.0,
                ]);
            }
        };
    let q = timeline::dir(quake.lat, quake.lon);
    let north = (DVec3::Y - q * q.y).normalize_or(DVec3::Z);
    let l = quake.lon.to_radians();
    let face = DVec3::new(l.cos(), 0.0, -l.sin()) * 0.004;
    // Every third ray: enough to see the fronts, few enough to see each.
    for ray in prem::tohoku_fan(timeline::QUAKE_DEPTH).iter().step_by(3) {
        let set = match ray.wave {
            prem::Wave::P => timeline::SET_P,
            prem::Wave::S => timeline::SET_S,
        };
        for side in [1.0, -1.0] {
            let mut pts = ray.path.iter().map(|&[r, theta, t]| {
                let along = q * theta.cos() + north * (side * theta.sin());
                (along * (r / prem::R_EARTH) + face, t)
            });
            push(&mut pts, set, &mut out);
        }
    }
    for (lines, set) in [
        (field, timeline::SET_FIELD),
        (core, timeline::SET_CORE),
        (aurora, timeline::SET_AURORA),
    ] {
        for line in lines {
            push(&mut line.points.iter().copied(), set, &mut out);
        }
    }
    out
}

impl Demo for Inside {
    const TITLE: &'static str = "INSIDE";
    const NAME: &'static str = "inside";
    const EXPLORE_KEYS: &'static str = "drag turn, wheel zoom (inside too), 1-8 views (surface, crust, cut, slabs, plumes, core, field, aurora), r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Inside, String> {
        let t0 = std::time::Instant::now();
        let (tomo, crust, model, aurora, quake, rays) = std::thread::scope(|s| {
            let tomo = s.spawn(data::tomography);
            let crust = s.spawn(data::crust);
            let model = s.spawn(data::igrf);
            let aurora = s.spawn(data::aurora);
            let quake = s.spawn(data::quake);
            let rays = s.spawn(|| prem::tohoku_fan(timeline::QUAKE_DEPTH).len());
            let j = |what: &str| format!("{what} failed to load");
            (
                tomo.join().map_err(|_| j("the tomography")),
                crust.join().map_err(|_| j("the crust")),
                model.join().map_err(|_| j("the field")),
                aurora.join().map_err(|_| j("the aurora")),
                quake.join().map_err(|_| j("the earthquake")),
                rays.join().map_err(|_| j("the rays")),
            )
        });
        let (tomo, crust, model, aurora, quake, _) =
            (tomo??, crust??, model??, aurora??, quake??, rays?);
        if (quake.depth - timeline::QUAKE_DEPTH).abs() > 1.0 {
            return Err(format!(
                "the USGS gives Tohoku's depth as {} km; the rays are traced from {}",
                quake.depth,
                timeline::QUAKE_DEPTH
            ));
        }

        // The field: its strength on the surface, and its lines.
        let (strength, weakest, strongest) = igrf::surface_strength(&model, data::W, data::H);
        let (axis, tilt) = model.dipole();
        let pole = engine::world::Geodetic::from_globe(axis.to_array());
        let (field_lines, core_lines, aurora_lines) = std::thread::scope(|s| {
            let m = &model;
            let field = s.spawn(move || {
                let lats: Vec<f64> = (0..14)
                    .map(|i| 12.0 + 5.0 * f64::from(i))
                    .chain((0..6).map(|i| -15.0 - 10.0 * f64::from(i)))
                    .collect();
                igrf::lines_from(m, 1.0, &lats, 24, 8.0)
            });
            let core = s.spawn(move || {
                let lats: Vec<f64> = (0..17).map(|i| -80.0 + 10.0 * f64::from(i)).collect();
                let mut all = igrf::lines_from(m, RC_UNITS, &lats, 36, 1.8);
                // The strongest flux: the lines from the core's patches.
                all.sort_by(|a, b| {
                    let br = |l: &igrf::Line| {
                        l.points.first().map_or(0.0, |(p, _)| {
                            m.field(*p).dot(p.normalize_or(DVec3::Y)).abs()
                        })
                    };
                    br(b).total_cmp(&br(a))
                });
                all.truncate(220);
                all
            });
            let aurora_lines = s.spawn(|| {
                // Footpoints where OVATION's chance is high, in the north.
                let mut feet = Vec::new();
                for (i, c) in aurora.chance.iter().enumerate() {
                    let (y, x) = (i / data::W, i % data::W);
                    let (lat, lon) = (89.5 - y as f64, -179.5 + x as f64);
                    if lat > 50.0 && *c > aurora.peak * 0.45 && (x + y * 3) % 7 == 0 {
                        feet.push((lat, lon));
                    }
                }
                feet.truncate(140);
                feet.iter()
                    .filter_map(|&(lat, lon)| {
                        let start = timeline::dir(lat, lon) * 1.0005;
                        let up = start.normalize_or(DVec3::Y);
                        let sign = if m.field(start).dot(up) >= 0.0 {
                            1.0
                        } else {
                            -1.0
                        };
                        let l = igrf::trace(m, start, sign, 0.999, 9.0, 30.0);
                        (l.points.len() > 4).then_some(l)
                    })
                    .collect::<Vec<_>>()
            });
            (field.join(), core.join(), aurora_lines.join())
        });
        let (field_lines, core_lines, aurora_lines) = (
            field_lines.map_err(|_| "field lines failed")?,
            core_lines.map_err(|_| "core lines failed")?,
            aurora_lines.map_err(|_| "aurora lines failed")?,
        );
        let core_max = core_lines
            .iter()
            .filter_map(|l| l.points.first())
            .map(|(p, _)| model.field(*p).length())
            .fold(0.0, f64::max);
        let lines = line_points(&quake, &field_lines, &core_lines, &aurora_lines);

        // The crust's numbers.
        let cell = |i: usize| (89.5 - (i / data::W) as f64, -179.5 + (i % data::W) as f64);
        let (mut cmax, mut cmin) = ((0.0f64, 0.0, 0.0), (f64::MAX, 0.0, 0.0));
        let (mut ocean, mut land) = ((0.0f64, 0.0f64), (0.0f64, 0.0f64));
        for (i, (&th, &wet)) in crust.thickness.iter().zip(&crust.ocean).enumerate() {
            let (lat, lon) = cell(i);
            let th = f64::from(th);
            if th > cmax.0 {
                cmax = (th, lat, lon);
            }
            if th < cmin.0 {
                cmin = (th, lat, lon);
            }
            let w = lat.to_radians().cos();
            let acc = if wet { &mut ocean } else { &mut land };
            acc.0 += th * w;
            acc.1 += w;
        }

        // The tomography's extremes in the lower mantle, and the quakes.
        let deep_cells = data::DEPTHS / 2;
        let lower = tomo
            .cells
            .get(..data::W * data::H * deep_cells)
            .unwrap_or(&[]);
        let slowest = lower.iter().map(|c| c[1]).fold(0.0f32, f32::min);
        let fastest = tomo.cells.iter().map(|c| c[1]).fold(0.0f32, f32::max);
        let deepest = tomo
            .quakes
            .iter()
            .map(|q| f64::from(q[2]))
            .fold(0.0, f64::max);
        let dots: Vec<[f32; 4]> = tomo
            .quakes
            .iter()
            .map(|q| {
                let p = timeline::dir(f64::from(q[0]), f64::from(q[1]))
                    * (1.0 - f64::from(q[2]) / prem::R_EARTH);
                [p.x as f32, p.y as f32, p.z as f32, q[2]]
            })
            .collect();

        let fan = prem::tohoku_fan(timeline::QUAKE_DEPTH);
        let world = timeline::World {
            profile: prem::Profile::new(),
            crust_max: cmax,
            crust_min: cmin,
            crust_ocean: ocean.0 / ocean.1.max(1e-9),
            crust_land: land.0 / land.1.max(1e-9),
            quakes: tomo.quakes.len(),
            deepest,
            slowest: f64::from(slowest),
            fastest: f64::from(fastest),
            tilt,
            pole: (pole.lat, pole.lon),
            weakest,
            strongest,
            core_max,
            epoch: model.epoch,
            aurora_time: aurora
                .time
                .replace('T', " ")
                .trim_end_matches('Z')
                .chars()
                .take(16)
                .collect::<String>()
                + " UTC",
            aurora_peak: f64::from(aurora.peak),
            quake,
            arrivals: prem::arrivals(fan),
            p_shadow: prem::p_shadow(fan),
            s_reach: prem::s_reach(fan),
        };
        eprintln!(
            "inside: data in {:.1}s ({} line points, {} quakes)",
            t0.elapsed().as_secs_f32(),
            lines.len(),
            dots.len()
        );
        Ok(Inside {
            world,
            data: Some(Loaded {
                tomo: tomo.cells,
                crust: crust
                    .thickness
                    .iter()
                    .zip(&crust.moho)
                    .map(|(t, m)| [*t, *m])
                    .collect(),
                field: strength,
                aurora: aurora.chance,
                lines,
                dots,
            }),
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        let d = self.data.take().ok_or("the data is already on the GPU")?;
        gfx::Gfx::new(
            gpu,
            &gfx::Inputs {
                tomo: (
                    &d.tomo,
                    [data::W as u32, data::H as u32, data::DEPTHS as u32],
                ),
                crust: &d.crust,
                field: &d.field,
                aurora: &d.aurora,
                raster: [data::W as u32, data::H as u32],
                lines: &d.lines,
                dots: &d.dots,
            },
        )
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(&self.world, clock, size, levels)
    }

    fn explore(
        &mut self,
        e: &mut timeline::Explore,
        clock: Clock,
        song: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> gfx::FrameDesc {
        timeline::explore(e, &self.world, clock, song, size, levels)
    }
}

/// The core-mantle boundary in Earth radii, a hair above it.
const RC_UNITS: f64 = prem::R_CMB / prem::R_EARTH * 1.0005;

/// Runs INSIDE with this process's command line.
pub fn run() {
    engine::run::<Inside>();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The constants the score is written on agree with the downloads.
    #[test]
    fn the_constants_match_the_data() {
        if !std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("data/crust1.0.tar.gz")
            .exists()
        {
            return;
        }
        let q = data::quake().unwrap();
        assert!((q.depth - timeline::QUAKE_DEPTH).abs() < 1.0);
        let c = data::crust().unwrap();
        let (lat, lon) = timeline::TIBET;
        let i = (89.5 - lat) as usize * data::W + (lon + 179.5) as usize;
        assert!(
            (f64::from(c.moho[i]) - timeline::LOCAL_MOHO_KM).abs() < 0.5,
            "{}",
            c.moho[i]
        );
    }
}
