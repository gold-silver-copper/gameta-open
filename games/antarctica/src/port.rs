//! Hook Anchorage, a fictional field station near Talbot Glacier on REMA
//! 07_44. The beach faces grid north. West along the strand is a kilometre
//! of low, continuous snow; no grading or edits to the elevation model.
use crate::chunks::scale_at;
use crate::cockpit::Shop;
use crate::render::{Finish, Frustum, ThingVertex, View};
use crate::stations::Block;
use crate::terrain::Sampler;
use crate::walker::FOOTING;
use glam::{DVec2, Mat3, Vec3, dvec2, vec3};

pub const ORIGIN: DVec2 = dvec2(-2_444_640., 1_232_475.);

pub fn departure() -> f64 {
    crate::sky::unix_of(1964, 10, 6, 8, 35)
}

/// Draft in metres east, up from the sea, south. The map is north up.
pub fn map(x: f32, z: f32) -> DVec2 {
    ORIGIN + dvec2(x.into(), (-z).into()) / scale_at(ORIGIN.x, ORIGIN.y)
}

pub fn near(x: f64, y: f64, reach: f64) -> bool {
    ORIGIN.distance_squared(dvec2(x, y)) <= reach * reach
}

type Paint = [f32; 3];
const RED: Paint = [0.36, 0.043, 0.018];
const RUST: Paint = [0.19, 0.048, 0.016];
const STEEL: Paint = [0.095, 0.13, 0.14];
const TAR: Paint = [0.014, 0.022, 0.028];
const CREAM: Paint = [0.68, 0.63, 0.48];
const OCHRE: Paint = [0.65, 0.27, 0.035];
const GLOW: Paint = [3.1, 1.42, 0.36];
const GLASS: Paint = [0.04, 0.10, 0.13];
const CAP: Paint = [0.76, 0.84, 0.87];

/// Cache the joinery in local coordinates, not as a list of world-space
/// boxes reconstructed for every camera and every film exposure.
struct Part {
    centre: Vec3,
    radius: f32,
    vertices: Vec<ThingVertex>,
}

pub struct Port {
    parts: Vec<Part>,
    pub blocks: Vec<Block>,
    /// Aircraft clearance above the pier; never walls across the footpath.
    pub above: Vec<Block>,
    houses: usize,
    pub deck: Block,
}

fn solid(centre: Vec3, size: Vec3) -> Block {
    let at = map(centre.x, centre.z);
    let k = scale_at(at.x, at.y) as f32;
    Block {
        x: at.x,
        y: at.y,
        turn: 0.,
        foot: centre.y - size.y / 2.,
        w: size.x / k,
        h: size.y,
        d: size.z / k,
        color: STEEL,
    }
}

impl Port {
    fn part(&mut self, origin: Vec3, make: impl FnOnce(&mut Shop<'_>)) {
        let mut vertices = Vec::new();
        make(&mut Shop {
            out: &mut vertices,
            axes: Mat3::IDENTITY,
            origin,
        });
        let radius = vertices
            .iter()
            .map(|v| Vec3::from(v.pos).distance_squared(origin))
            .fold(0., f32::max)
            .sqrt();
        self.parts.push(Part {
            centre: origin,
            radius,
            vertices,
        });
    }

    pub fn houses(&self) -> impl Iterator<Item = &Block> {
        self.blocks.iter().take(self.houses)
    }

    pub fn build(s: &mut Sampler) -> Self {
        let mut foot = |x, z| {
            let at = map(x, z);
            vec3(x, s.ground(at.x, at.y, FOOTING).h, z)
        };
        let lip = foot(0., -13.).y + 0.12;
        let mut p = Self {
            deck: solid(vec3(0., lip - 0.22, -41.), vec3(7., 0.44, 56.)),
            blocks: Vec::new(),
            above: Vec::new(),
            houses: 0,
            parts: Vec::new(),
        };
        let hut = foot(-16., 11.);
        let shed = foot(21., 10.);
        for (base, width, depth, height, color, name) in [
            (hut, 9., 7., 3.65, RED, "RADIO"),
            (shed, 12., 10., 5.5, STEEL, "HOOK"),
            (foot(-26., 14.), 6., 6., 2.9, STEEL, "FUEL"),
        ] {
            p.blocks.push(solid(
                base + Vec3::Y * height * 0.5,
                vec3(width, height + 1., depth),
            ));
            p.above.push(solid(
                base + vec3(-width * 0.32, height + 1., -1.),
                vec3(0.57, 2.18, 0.57),
            ));
            p.part(base, |m| house(m, width, depth, height, color, name));
        }
        p.houses = p.blocks.len();
        p.part(hut, aerial);
        p.blocks
            .push(solid(hut + vec3(0., 8., 0.), vec3(1.4, 16., 1.4)));
        p.part(vec3(0., lip, 0.), pier);
        for side in [-1., 1.] {
            p.blocks.push(solid(
                vec3(side * 3.34, lip + 0.33, -41.),
                vec3(0.47, 0.66, 55.4),
            ));
            for i in 0..4 {
                p.above.push(solid(
                    vec3(side * 3.34, lip + 1.18, -13.4 - 15. * i as f32),
                    vec3(0.43, 2.36, 0.43),
                ));
            }
        }
        let crane = vec3(-1.93, lip, -40.);
        p.blocks
            .push(solid(crane + vec3(0., 5.67, 0.), vec3(3., 11.34, 3.)));
        let mut boom = solid(crane + BOOM * 0.5, vec3(BOOM.x.hypot(BOOM.z), 12.2, 1.65));
        boom.turn = (-BOOM.z).atan2(BOOM.x);
        p.above.push(boom);
        p.part(crane, derrick);
        let boat = vec3(8.5, 0., -52.);
        p.blocks
            .push(solid(boat + vec3(0., 4.5, 0.), vec3(8., 9.5, 28.)));
        p.above
            .push(solid(boat + vec3(0., 10., -1.), vec3(0.32, 7., 0.32)));
        p.above
            .push(solid(boat + vec3(0., 11.5, -1.), vec3(4.5, 0.12, 0.12)));
        p.part(boat, tender);
        for (x, z) in [(-2.2, -19.), (2.25, -27.), (-2.25, -57.)] {
            let base = vec3(x, lip, z);
            p.blocks
                .push(solid(base + Vec3::Y * 0.8, vec3(1.8, 1.6, 2.4)));
            p.part(base, cargo);
        }
        // Breakaway cane markers, paired all the way out to the far end.
        for i in 0..=15 {
            for z in [-13., 11.] {
                p.part(foot(-35. - 60. * i as f32, z), |m| {
                    m.part(vec3(0., 0.53, 0.), vec3(0.075, 1.5, 0.075), RUST);
                    m.part(
                        vec3(0., 1., 0.),
                        vec3(0.12, 0.49, 0.66),
                        if i == 15 { RED } else { OCHRE },
                    );
                    m.part(vec3(0., 1.35, 0.), vec3(0.19, 0.18, 0.19), GLOW);
                });
            }
        }
        // Windrow of fragmented ice. Keep the ship's berth and landing
        // channel clear. A slab must have water under its entire footprint.
        let mut rng = seed::Rng::new(1964);
        for _ in 0..136 {
            let x = rng.range(-170., 170.);
            let z = -46. - 0.12 * x.abs() - rng.unit().powi(2) * 115.;
            let r = rng.range(0.45, 4.6);
            if x.abs() < 18.
                || ![-r, r].into_iter().all(|u| {
                    [-r, r].into_iter().all(|v| {
                        let at = map(x + u, z + v);
                        s.ground(at.x, at.y, FOOTING).sea
                    })
                })
            {
                continue;
            }
            p.part(vec3(x, 0., z), |m| floe(m, r, &mut rng));
        }
        p
    }

    pub fn pier_from(&self, x: f64, y: f64, h: f64) -> [f32; 4] {
        if !near(x, y, 5_000.) {
            return [0.; 4];
        }
        let k = scale_at(x, y);
        [
            ((self.deck.x - x) * k) as f32,
            self.deck.top() - h as f32,
            ((y - self.deck.y) * k) as f32,
            1.,
        ]
    }

    pub fn faces(&self, out: &mut Vec<ThingVertex>, v: &View, clip: &Frustum) {
        if !near(v.x, v.y, 5_000.) {
            return;
        }
        let d = (ORIGIN - dvec2(v.x, v.y)) * scale_at(v.x, v.y);
        let offset = vec3(d.x as f32, -v.h as f32, -d.y as f32);
        for part in &self.parts {
            if clip.sphere(part.centre + offset, part.radius) {
                out.extend(part.vertices.iter().map(|v| ThingVertex {
                    pos: (Vec3::from(v.pos) + offset).to_array(),
                    ..*v
                }));
            }
        }
    }
}

fn floe(m: &mut Shop<'_>, radius: f32, rng: &mut seed::Rng) {
    let h = radius * rng.range(0.05, 0.22);
    let spin = rng.range(-3., 3.);
    let rim: [Vec3; 7] = std::array::from_fn(|i| {
        let (s, c) = (spin + std::f32::consts::TAU * i as f32 / 7.).sin_cos();
        vec3(c, 0., -s * 0.63) * rng.range(0.48, 1.) * radius + Vec3::Y * h
    });
    let centre = Vec3::Y * (h * 1.19);
    for (&a, &b) in rim.iter().zip(rim.iter().cycle().skip(1)) {
        m.face([a, b, centre, centre], CAP, Finish::Matte);
        m.face(
            [a, a - Vec3::Y * 1.4 * h, b - Vec3::Y * 1.4 * h, b],
            [0.24, 0.45, 0.54],
            Finish::Matte,
        );
    }
}

fn house(m: &mut Shop<'_>, w: f32, d: f32, h: f32, paint: Paint, label: &str) {
    let roof = h + 0.62;
    let z = d * 0.5;
    m.panelled(
        vec3(0., (h - 0.65) * 0.5, 0.),
        vec3(w, h + 0.65, d),
        paint,
        Finish::Siding,
    );
    m.part(vec3(0., 0.01, 0.), vec3(w + 0.08, 0.8, d + 0.08), TAR);
    for side in [-1., 1.] {
        let edge = w * 0.5 * side;
        // Capped standing seams and an uneven drip of oxide below each one.
        for i in 0..d as i32 {
            let along = i as f32 + 0.5 - z;
            m.part(vec3(edge, h / 2., along), vec3(0.09, h, 0.035), RUST);
            let run = 0.3 + 0.14 * (i * 7 % 4) as f32;
            m.part(
                vec3(edge, h - run / 2., along - 0.04),
                vec3(0.016, run, 0.061),
                RUST,
            );
        }
        let eave = vec3(edge + side * 0.24, h, 0.);
        let ridge = vec3(0., roof, 0.);
        let end = Vec3::Z * (z + 0.2) * side;
        m.face(
            [ridge + end, eave + end, eave - end, ridge - end],
            CAP,
            Finish::Matte,
        );
        m.face(
            [
                vec3(-edge, h, z * side),
                vec3(edge, h, z * side),
                ridge + Vec3::Z * z * side,
                ridge + Vec3::Z * z * side,
            ],
            paint,
            Finish::Matte,
        );
        m.rod(eave - end, eave + end, 0.095, TAR);
        m.rod(ridge + end, eave + end, 0.09, TAR);
        m.rod(ridge - end, eave - end, 0.09, TAR);
        for i in [-1., 0., 1.] {
            let along = i * 1.92;
            m.part(vec3(edge, 2.24, along), vec3(0.24, 1.14, 1.64), TAR);
            for j in [-1., 1.] {
                let tint = if i == 1. && j < 0. { GLASS } else { GLOW };
                m.panelled(
                    vec3(edge, 2.24, along + j * 0.37),
                    vec3(0.26, 0.89, 0.66),
                    tint,
                    Finish::Glazing,
                );
            }
            m.part(vec3(edge, 1.68, along), vec3(0.4, 0.09, 1.67), CAP);
            m.part(vec3(edge, 2.47, along), vec3(0.28, 0.054, 1.61), TAR);
            m.part(vec3(edge, 2.85, along), vec3(0.52, 0.13, 1.78), TAR);
        }
        m.part(vec3(edge, h / 2., z), vec3(0.2, h, 0.2), TAR);
    }
    if h > 4. {
        let axes = m.axes;
        m.axes *= Mat3::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        m.legend(vec3(0., 4.08, w / 2. + 0.057), "HOOK", 1.21, CREAM);
        m.axes = axes;
    }
    let door = if h > 4. { 7.5 } else { 1.46 };
    m.part(vec3(0., (h - 1.) / 2., z), vec3(door, h - 0.9, 0.16), TAR);
    for i in 0..8 {
        m.part(
            vec3(0., 0.22 + (h - 1.1) * i as f32 / 8., z + 0.078),
            vec3(door - 0.2, (h - 1.1) / 8. - 0.026, 0.058),
            STEEL,
        );
    }
    for side in [-1., 1.] {
        m.part(
            vec3(door * 0.58 * side, 1.7, z),
            vec3(0.17, 0.36, 0.28),
            GLOW,
        );
    }
    m.legend(vec3(0., h - 0.48, z + 0.018), label, 0.52, CREAM);
    m.part(vec3(-w * 0.32, h + 0.98, -1.), vec3(0.38, 2., 0.38), TAR);
    m.part(vec3(-w * 0.32, h + 2., -1.), vec3(0.57, 0.18, 0.57), RUST);
}

fn aerial(m: &mut Shop<'_>) {
    for sign in [-1., 1.] {
        for side in [-1., 1.] {
            let a = vec3(0.49 * sign, 4., 0.49 * side);
            let b = vec3(0.16 * sign, 14., 0.16 * side);
            m.rod(a, b, 0.065, RUST);
            m.rod(b, vec3(3.2 * sign, 3.9, 2.5 * side), 0.015, TAR);
            for i in 0..8 {
                let x = a.lerp(b, i as f32 / 8.);
                let y = a.lerp(b, (i + 1) as f32 / 8.);
                let cross = if side == sign {
                    vec3(-1., 1., 1.)
                } else {
                    vec3(1., 1., -1.)
                };
                m.rod(x, y * cross, 0.036, STEEL);
            }
        }
    }
    for i in 0..3 {
        let y = 11. + 1.35 * i as f32;
        m.part(vec3(0., y, 0.), vec3(3., 0.075, 0.085), TAR);
    }
    m.part(vec3(0., 14., 0.), vec3(0.56, 0.4, 0.56), TAR);
    m.part(
        vec3(0., 14.42, 0.),
        vec3(0.31, 0.46, 0.31),
        [5.8, 0.12, 0.012],
    );
}

fn pier(m: &mut Shop<'_>) {
    m.part(vec3(0., -0.31, -41.), vec3(6.9, 0.26, 56.), TAR);
    for i in 0..140 {
        let shade = 0.11 + ((37 * i) % 11) as f32 * 0.005;
        m.panelled(
            vec3(0., -0.1, -13.2 - i as f32 * 0.4),
            vec3(7., 0.2, 0.392),
            [shade, shade * 0.76, shade * 0.61],
            Finish::Timber,
        );
    }
    for side in [-1., 1.] {
        for i in 0..12 {
            let x = 3.34 * side;
            let z = -13.4 - 5. * i as f32;
            m.part(vec3(x, -0.48, z), vec3(0.44, 2., 0.44), TAR);
            m.part(vec3(x, 0.53, z), vec3(0.47, 0.08, 0.47), CAP);
            if i % 3 == 1 {
                m.part(vec3(x, 0.79, z), vec3(0.24, 0.5, 0.24), TAR);
                m.part(vec3(x, 1.04, z), vec3(0.39, 0.12, 0.67), OCHRE);
                for j in 0..4 {
                    m.part(
                        vec3(x, 0.6 + 0.075 * j as f32, z),
                        vec3(0.29, 0.05, 0.34),
                        CREAM,
                    );
                }
            }
            if i % 3 == 0 {
                m.part(vec3(x, 1.27, z), vec3(0.13, 1.55, 0.13), RUST);
                m.part(vec3(x, 2.13, z), vec3(0.23, 0.28, 0.23), GLOW);
                m.part(vec3(x, 2.31, z), vec3(0.43, 0.1, 0.43), TAR);
            }
        }
        for y in [0.25, 0.48] {
            m.rod(
                vec3(side * 3.34, y, -13.4),
                vec3(side * 3.34, y, -68.4),
                0.048,
                STEEL,
            );
        }
    }
}

fn cargo(m: &mut Shop<'_>) {
    m.panelled(
        vec3(0., 0.77, 0.),
        vec3(1.72, 1.54, 2.38),
        [0.27, 0.15, 0.06],
        Finish::Timber,
    );
    for side in [-1., 1.] {
        m.part(vec3(side * 0.54, 0.78, 0.), vec3(0.10, 1.56, 2.4), TAR);
        m.rod(
            vec3(-0.8, 0.05, 1.21 * side),
            vec3(0.8, 1.48, 1.21 * side),
            0.055,
            OCHRE,
        );
    }
    m.part(vec3(0., 1.56, 0.), vec3(1.69, 0.055, 2.33), CAP);
}

const BOOM: Vec3 = vec3(10.5, 9.9, -2.);

fn derrick(m: &mut Shop<'_>) {
    m.part(vec3(0., 1.5, 0.), vec3(2.6, 3., 2.8), RUST);
    m.part(vec3(0., 3.1, 0.), vec3(4., 0.38, 3.8), TAR);
    m.part(vec3(-0.73, 4.45, 0.), vec3(2.4, 2.5, 3.), OCHRE);
    m.part(vec3(-0.73, 4.85, 0.), vec3(2.44, 0.86, 3.04), GLASS);
    m.part(vec3(-0.73, 5.71, 0.), vec3(2.57, 0.15, 3.23), CAP);
    // Bolt plates, inspection ladder and striping on the fixed pedestal.
    for j in 0..7 {
        m.part(
            vec3(0., 0.29 + j as f32 * 0.40, 1.43),
            vec3(0.65, 0.05, 0.08),
            STEEL,
        );
    }
    for side in [-1., 1.] {
        m.part(vec3(0.33 * side, 1.46, 1.44), vec3(0.06, 2.71, 0.07), OCHRE);
        m.part(vec3(1.31 * side, 0.48, 0.), vec3(0.04, 0.44, 2.85), TAR);
        for j in 0..6 {
            let a = vec3(1.35 * side, 0.31, -1.23 + j as f32 * 0.46);
            m.rod(a, a + vec3(0., 0.33, 0.22), 0.069, OCHRE);
        }
    }
    let crown = vec3(0., 11., 0.);
    let end = BOOM;
    for side in [-1., 1.] {
        let root = vec3(1., 3.5, side * 0.67);
        let tip = end + Vec3::Z * side * 0.32;
        let peak = crown + Vec3::Z * side * 0.34;
        m.rod(root, peak, 0.12, RED);
        m.rod(peak, vec3(-2.2, 3.15, side * 1.5), 0.08, TAR);
        m.rod(peak, tip, 0.034, TAR);
        for y in [0., 0.72] {
            m.rod(root + Vec3::Y * y, tip + Vec3::Y * y, 0.079, OCHRE);
        }
        for i in 0..14 {
            let node = |j| root.lerp(tip, j as f32 / 14.) + Vec3::Y * (j % 2) as f32 * 0.72;
            m.rod(node(i), node(i + 1), 0.044, RUST);
        }
        m.rod(tip, end - Vec3::Y * 5.4, 0.029, TAR);
    }
    m.part(crown, vec3(0.55, 0.66, 0.91), GLOW);
    m.part(end - Vec3::Y * 5.45, vec3(0.49, 0.56, 0.31), OCHRE);
    m.part(end - Vec3::Y * 5.93, vec3(0.17, 0.43, 0.14), TAR);
}

fn tender(m: &mut Shop<'_>) {
    // The blunt stern lies out to sea. Flared bow and a continuous rubbing
    // strake, then a little wheelhouse, funnel and the nav lights on its mast.
    for side in [-1., 1.] {
        let stations = [(-14., 3.4), (-11., 4.), (6., 4.), (12., 2.4), (14., 0.)];
        for [a, b] in stations.array_windows() {
            for (lo, hi, paint) in [
                (-1., 0.48, RUST),
                (0.48, 2.1, TAR),
                (2.1, 2.32, CREAM),
                (2.32, 2.7, TAR),
            ] {
                let rail = |&(z, x): &(f32, f32), y: f32| {
                    vec3(x * side * (0.93 + y * 0.026), y + z.max(0.) * 0.042, z)
                };
                let mut panel = [rail(a, lo), rail(a, hi), rail(b, hi), rail(b, lo)];
                if side < 0. {
                    panel.reverse();
                }
                m.face(panel, paint, Finish::Enamel);
            }
        }
        for i in -3..=3 {
            let z = 1.25 * i as f32 - 2.;
            let p = vec3(3.04 * side, 4.3, z);
            m.part(p, vec3(0.13, 0.74, 0.65), TAR);
            m.part(
                p,
                vec3(0.16, 0.53, 0.45),
                if i % 3 == 0 { GLOW } else { GLASS },
            );
            let x = side * 3.95;
            m.rod(vec3(x, 2.59, z), vec3(x, 3.39, z), 0.036, STEEL);
        }
        m.rod(
            vec3(3.95 * side, 3.39, -6.),
            vec3(3.95 * side, 3.39, 5.),
            0.039,
            STEEL,
        );
        // Discarded tyres slung over the strake as fenders.
        for z in [-9., -4., 1., 5.] {
            let hook = vec3(4.15 * side, 1.5, z);
            let loop_at = |k| {
                let (s, c) = (k as f32 * std::f32::consts::TAU / 12.).sin_cos();
                hook + vec3(0., c, s) * 0.48
            };
            m.rod(loop_at(0), hook + vec3(0., 1.6, 0.), 0.039, CREAM);
            for k in 0..12 {
                m.rod(loop_at(k), loop_at(k + 1), 0.124, TAR);
            }
        }
        m.rod(
            vec3(3.9 * side, 2.63, 5.),
            vec3(3.9 * side, 3.7, 5.),
            0.045,
            CREAM,
        );
        m.rod(vec3(3.9 * side, 3.7, 5.), vec3(0., 4.1, 14.), 0.047, CREAM);
        m.part(
            vec3(3.48 * side, 7.38, -1.),
            vec3(0.26, 0.35, 0.27),
            if side < 0. {
                [0.18, 3.2, 1.]
            } else {
                [4., 0.04, 0.03]
            },
        );
    }
    m.part(vec3(0., 1., -14.), vec3(6.8, 3.36, 0.12), TAR);
    m.part(vec3(0., 2.5, -2.), vec3(7.66, 0.32, 19.), STEEL);
    m.part(vec3(0., 4., -2.), vec3(6., 3., 10.), CREAM);
    m.part(vec3(0., 6., -1.), vec3(6.8, 2., 4.5), RED);
    for i in -2..=2 {
        m.part(
            vec3(i as f32 * 1.27, 6.35, -1.),
            vec3(1.1, 0.82, 4.52),
            if i < 0 { GLOW } else { GLASS },
        );
    }
    m.part(vec3(0., 7.13, -1.), vec3(7.43, 0.22, 5.), CAP);
    m.part(vec3(0., 7., -5.5), vec3(1.66, 3.1, 1.82), RED);
    m.part(vec3(0., 8.8, -5.5), vec3(1.72, 0.83, 1.88), TAR);
    m.part(vec3(0., 10., -1.), vec3(0.18, 6., 0.18), CREAM);
    m.part(vec3(0., 11.5, -1.), vec3(4.5, 0.12, 0.12), TAR);
    m.part(vec3(0., 13.22, -1.), vec3(0.31, 0.52, 0.31), GLOW);
    m.rod(vec3(0., 12.7, -1.), vec3(0., 3.8, 13.), 0.023, STEEL);
    m.rod(vec3(-2.45, 2.8, 11.), vec3(-5.1, 0.85, 18.6), 0.058, TAR);
}
