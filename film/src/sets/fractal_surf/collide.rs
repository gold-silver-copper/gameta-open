//! A built chunk as something the body's hull is swept through: each of
//! its triangles a brush (`body::Brush::triangle`, traced as Source traces
//! a displacement's), filed by the cells it reaches so a sweep meets only
//! those near it. The same triangles are the ones drawn.
//!
//! A collider is in its chunk's own frame, in Source units from the
//! chunk's corner, so its triangles' numbers are small wherever the chunk
//! stands. The sweep is not: it comes in the body's units from the place's
//! origin, which never moves, and loses the chunk's corner in single
//! precision. A position's last bit reaches the trace's 1/32 u skin about
//! 6.6 km (262144 u) from the origin; well before that the sweep is no
//! longer exact.

use crate::sets::fractal_surf::body::{Brush, Trace, trace_brushes};
use crate::sets::fractal_surf::hook::M;
use glam::Vec3;
use world_art::ColoredMesh;

pub struct Collider {
    /// The chunk's triangles, each a brush, in `walk`'s grid of the chunk's cells.
    grid: walk::Grid<Brush>,
}

impl Collider {
    /// The collider of a chunk's mesh (metres from its corner), its cells `cell` metres.
    pub fn of(mesh: &ColoredMesh, cell: f32) -> Collider {
        let tris = mesh.corners().filter_map(|[a, b, c]| {
            let (a, b, c) = (a * M, b * M, c * M);
            Some(([a, b, c], Brush::triangle(a, b, c)?))
        });
        Collider {
            grid: walk::Grid::new(tris, cell * M),
        }
    }

    /// Sweeps the box `mins..maxs` from `a` by `delta` (units, from the
    /// chunk's corner) through the chunk's triangles.
    pub fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        let b = a + delta;
        let mut near: Vec<&Brush> = Vec::new();
        self.grid.near_once(
            a.min(b) + mins - Vec3::ONE,
            a.max(b) + maxs + Vec3::ONE,
            |t| near.push(&t.data),
        );
        trace_brushes(near.into_iter(), a, delta, mins, maxs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sets::fractal_surf::body::surfer::{Ride, off, ride};
    use crate::sets::fractal_surf::body::{Body, Convars, DIST_EPSILON, HULL_MAX, HULL_MIN, Intent, Solid};
    use world_gen::explore::gpu::NO_WORLD;
    use world_gen::explore::mesher::{Local, Met, mesh};
    use world_gen::explore::service::Probe;

    struct Shape<F: Fn(Vec3) -> f32>(F);

    impl<F: Fn(Vec3) -> f32> Local for Shape<F> {
        fn met(&self, p: Vec3, _cell: f32) -> Met {
            Met {
                probe: Probe {
                    d: (self.0)(p),
                    tone: 0.5,
                    glow: 0.0,
                },
                region: 0,
                other: NO_WORLD,
                share: 0.0,
            }
        }

        fn colour(&self, _paint: &Met, _ao: f32) -> [f32; 4] {
            [1.0; 4]
        }
    }

    struct One(Collider);

    impl Solid for One {
        fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
            self.0.trace(a, delta, mins, maxs)
        }
    }

    fn collider(f: impl Fn(Vec3) -> f32) -> One {
        let built = mesh(&Shape(f), 2.0).0;
        assert!(built.is_some());
        One(built.map_or_else(
            || Collider {
                grid: walk::Grid::new(std::iter::empty(), 1.0),
            },
            |m| Collider::of(&m, 2.0),
        ))
    }

    /// A meshed chunk's floor holds the hull a 32nd of a unit over it, and
    /// a run across it at 250 u/s never leaves the ground at a seam.
    #[test]
    fn a_chunk_floor_is_stood_and_run_on() {
        let floor = collider(|p| p.y - 9.3);
        let top = 9.3 * M;
        let t = floor.trace(
            Vec3::new(400.0, top + 80.0, 300.0),
            Vec3::NEG_Y * 200.0,
            HULL_MIN,
            HULL_MAX,
        );
        assert!((t.end.y - top - DIST_EPSILON).abs() < 0.02, "{t:?}");
        let cv = Convars::surf();
        let mut b = Body::at(Vec3::new(100.0, top + 1.0, 120.0));
        // Across the chunk, toward +x and +z.
        let go = Intent {
            yaw: std::f32::consts::PI - 0.7,
            fwd: 1.0,
            ..Intent::default()
        };
        for tick in 0..300 {
            b.step(&floor, go, &cv);
            assert!(tick < 20 || b.ground.is_some(), "tick {tick}: {b:?}");
        }
        assert!((b.hspeed() - 250.0).abs() < 0.01, "{}", b.hspeed());
    }

    /// A meshed 55° face surfs: no tick is lost to a triangle's seam.
    #[test]
    fn a_chunk_face_surfs() {
        let deg = 55.0f32.to_radians();
        let n = Vec3::new(deg.sin(), deg.cos(), 0.0);
        let face = collider(move |p| (p - Vec3::new(16.0, 10.0, 16.0)).dot(n));
        let cv = Convars::surf();
        let mut b = Body::at(Vec3::new(6.0, 10.0 + 10.0 * deg.tan() + 1.5, 16.0) * M);
        let mut ticks = 0;
        while b.surf.is_none() && ticks < 200 {
            b.step(&face, Intent::default(), &cv);
            ticks += 1;
        }
        assert!(b.surf.is_some(), "{b:?}");
        for _ in 0..30 {
            let at = b.pos;
            b.step(&face, Intent::default(), &cv);
            assert!(b.ground.is_none());
            assert!(
                (b.pos - at).length() > 0.5 * b.vel.length() * cv.interval(),
                "a lost tick at {at}"
            );
        }
    }

    /// A field meshed as the world is, chunk by chunk (2 m cells), over a
    /// block of chunks (those its surface comes near): what the body rides
    /// in the tests below.
    struct Strip(Vec<(Vec3, Collider)>);

    impl Strip {
        fn of(f: impl Fn(Vec3) -> f32 + Copy, chunks: [i32; 3]) -> Strip {
            let side = 32.0;
            let mut out = Vec::new();
            for x in 0..chunks[0] {
                for y in 0..chunks[1] {
                    for z in 0..chunks[2] {
                        let corner = Vec3::new(x as f32, y as f32, z as f32) * side;
                        if f(corner + Vec3::splat(0.5 * side)).abs() > 40.0 {
                            continue;
                        }
                        if let Some(m) = mesh(&Shape(move |p: Vec3| f(p + corner)), 2.0).0 {
                            out.push((corner * M, Collider::of(&m, 2.0)));
                        }
                    }
                }
            }
            Strip(out)
        }
    }

    impl Solid for Strip {
        fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
            let mut best = Trace::clear(a + delta);
            let b = a + delta;
            let (lo, hi) = (a.min(b) + mins, a.max(b) + maxs);
            for (corner, c) in &self.0 {
                // A chunk's mesh reaches a cell before its corner and two
                // past its far face.
                if hi.cmplt(*corner - Vec3::splat(3.0 * M)).any()
                    || lo.cmpgt(*corner + Vec3::splat(37.0 * M)).any()
                {
                    continue;
                }
                let t = c.trace(a - *corner, delta, mins, maxs);
                let solid = best.start_solid || t.start_solid;
                if t.all_solid || t.fraction < best.fraction {
                    best = t;
                }
                best.start_solid = solid;
            }
            best.end = a + delta * best.fraction;
            best
        }
    }

    /// Five seconds of ticks.
    const FIVE_SECONDS: u32 = 500;

    /// Twelve rides along a meshed face `deg` from level, 190 m long and
    /// 250 m high: from 600, 800 and 1000 u/s along its level line, each
    /// from four places (so the hull meets the facets' seams differently),
    /// for five seconds (30 to 127 m). `swell` (metres) makes the face
    /// uneven as terrain is: it swells and dips by that much every few
    /// metres, so its facets tilt against each other. With each ride, the
    /// speed it began at.
    fn rides(deg: f32, swell: f32, surf_everything: bool) -> Vec<(f32, Ride)> {
        let a = deg.to_radians();
        let n = Vec3::new(a.sin(), a.cos(), 0.0);
        let p0 = Vec3::new(8.0, 240.0, 6.0);
        let face = move |p: Vec3| {
            (p - p0).dot(n) + swell * (p.z * 0.7).sin() * (p.y * 0.9 + p.z * 0.23).sin()
        };
        let strip = Strip::of(face, [5, 8, 6]);
        let cv = Convars {
            surf_everything,
            ..Convars::surf()
        };
        let mut out = Vec::new();
        for speed in [600.0, 800.0, 1000.0] {
            for z in [0.0, 1.3, 2.9, 4.1] {
                let at = off((p0 + Vec3::Z * z) * M, n, 10.0);
                out.push((speed, ride(&strip, &cv, at, n, 1.0, speed, FIVE_SECONDS)));
            }
        }
        out
    }

    /// The least share of its speed (along the level line) any of the
    /// rides fell to, the least any ended with, and the least share of the
    /// five seconds any was on the face.
    fn worst(rides: &[(f32, Ride)]) -> (f32, f32, f32) {
        rides
            .iter()
            .fold((f32::MAX, f32::MAX, f32::MAX), |w, (s, r)| {
                (
                    w.0.min(r.least / s),
                    w.1.min(r.end / s),
                    w.2.min(r.on as f32 / FIVE_SECONDS as f32),
                )
            })
    }

    /// A flat face made of the mesher's facets surfs as one face: at 46,
    /// 47, 55 and 64 degrees (the surf range is over 45.6), in CS:S's movement
    /// alone and in surf everything, a ride of five seconds along its level
    /// line keeps every unit of its speed, is on the face all the while
    /// (but the first ticks, coming onto it) and is never left standing.
    /// (It failed, in CS:S's movement alone: 10 of 12 rides on the 47
    /// degree face and 3 of 12 on the 64 degree one stopped dead within
    /// the five seconds, and in both modes every ride on the 46 degree
    /// face ended standing on it, a facet's edge taken for level ground.)
    #[test]
    fn a_ride_along_a_flat_meshed_face_keeps_its_speed_for_five_seconds() {
        for deg in [46.0, 47.0, 55.0, 64.0] {
            for surf_everything in [false, true] {
                let rides = rides(deg, 0.0, surf_everything);
                let (least, end, on) = worst(&rides);
                eprintln!(
                    "flat {deg} degrees, surf everything {surf_everything}: least {least:.4}, end {end:.4}, on the face {on:.2}"
                );
                assert!(
                    least > 0.999 && on > 0.95 && rides.iter().all(|(_, r)| !r.stood),
                    "{deg} degrees, surf everything {surf_everything}: {rides:?}"
                );
            }
        }
    }

    /// An uneven face surfs too, and what a ride loses on it is to the
    /// face's shape, not to its facets' seams: on a 55 and a 64 degree
    /// face that swells and dips by 2, 4, 8 and 15 cm every few metres, no
    /// ride of five seconds is stopped or left standing in either mode.
    /// The speed it keeps along the level line falls with the swell: it
    /// leaves the face at each crest and loses, landing back on it, the
    /// part of its speed that goes into the face. The worst of the twelve
    /// rides keeps, of its speed after five seconds (55 / 64 degrees):
    /// 99.9 / 99.9 % at 2 cm, 99.1 / 99.7 % at 4 cm, 95.4 / 98.1 % at 8 cm
    /// and 86.4 / 93.3 % at 15 cm, and is on the face 80, 62, 35 and 22 %
    /// of the time; the bounds below are a notch under those.
    /// (It failed: 39 of these 96 rides were stopped dead in CS:S's
    /// movement alone and 7 in surf everything, a facet's edge met as a
    /// wall across the ride.)
    #[test]
    fn a_ride_along_an_uneven_meshed_face_is_never_stopped() {
        for deg in [55.0, 64.0] {
            for (swell, keeps, on_face) in [
                (0.02, 0.995, 0.75),
                (0.04, 0.98, 0.55),
                (0.08, 0.94, 0.3),
                (0.15, 0.85, 0.18),
            ] {
                for surf_everything in [false, true] {
                    let rides = rides(deg, swell, surf_everything);
                    let (least, end, on) = worst(&rides);
                    eprintln!(
                        "{deg} degrees, swell {swell} m, surf everything {surf_everything}: least {least:.4}, end {end:.4}, on the face {on:.2}"
                    );
                    assert!(
                        least > keeps && on > on_face && rides.iter().all(|(_, r)| !r.stood),
                        "{deg} degrees, swell {swell}, surf everything {surf_everything}: {rides:?}"
                    );
                }
            }
        }
    }
}
