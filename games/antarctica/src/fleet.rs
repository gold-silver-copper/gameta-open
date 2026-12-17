//! Vehicle exteriors in metres, right / up / aft. Put the running gear on
//! the same contact patches used by the drive and flight models.
use crate::chunks::scale_at;
use crate::flight::{Flight, INCIDENCE, Kind, MAIN, ROTOR, SKI, SKID, SPAN, TAIL};
use crate::render::{Finish, ThingVertex, View};
use crate::rover::{LUGS, RADIUS, Rover, TRACK, WHEELBASE};
use glam::{Mat3, Vec3, vec3};
use std::f32::consts::TAU;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
type Paint = ([f32; 3], Finish);
pub const RUBBER: Paint = ([0.015, 0.021, 0.029], Finish::Matte);
pub const STEEL: Paint = ([0.085, 0.108, 0.131], Finish::Enamel);
pub const ALLOY: Paint = ([0.31, 0.38, 0.41], Finish::Enamel);
pub const ORANGE: Paint = ([0.79, 0.103, 0.012], Finish::Enamel);
pub const IVORY: Paint = ([0.80, 0.75, 0.61], Finish::Enamel);
pub const GLASS: Paint = ([0.023, 0.064, 0.093], Finish::Glazing);
pub const LAMP: Paint = ([2.8, 2.42, 1.58], Finish::Enamel);
const RED: Paint = ([0.65, 0.032, 0.018], Finish::Enamel);
const YELLOW: Paint = ([0.95, 0.48, 0.023], Finish::Enamel);
const MOSS: Paint = ([0.17, 0.225, 0.117], Finish::Enamel);
const PETROL: Paint = ([0.031, 0.19, 0.21], Finish::Enamel);
const CANVAS: Paint = ([0.22, 0.155, 0.08], Finish::Wool);

pub struct Model<'a> {
    pub out: &'a mut Vec<ThingVertex>,
    pub origin: Vec3,
    pub axes: Mat3,
}

impl Model<'_> {
    /// Bend the assembled mesh in chassis space so the glazing, running
    /// gear and paint follow the same folds as the skin. A crushed nose,
    /// buckled roof pillars and asymmetric spar failure break the silhouette.
    pub fn crumple(&mut self, start: usize, speed: f32, bank: f32) {
        let Some(vertices) = self.out.get_mut(start..) else {
            return;
        };
        let damage = (0.48 + speed * 0.027).min(1.);
        let inverse = self.axes.transpose();
        for face in vertices.as_chunks_mut::<3>().0 {
            for vertex in &mut *face {
                let mut p = inverse * (Vec3::from(vertex.pos) - self.origin);
                let nose = (-p.z - 0.45).max(0.);
                let roof = (p.y - 0.65).max(0.);
                let fold = (p.z * 8. + p.x * 2.).sin();
                let spar = (p.x.abs() - 1.5).max(0.);
                let low = p.x * bank.signum() > 0.;
                let soot = (0.24 + 0.58 * nose + 0.15 * fold).clamp(0.1, 0.93);
                p.z += damage * (0.53 * nose + 0.13 * roof + 0.06 * fold * nose);
                p.x += damage * (0.16 * roof - 0.28 * spar * p.x.signum());
                p.y += damage
                    * (0.1 * fold * nose - 0.34 * roof - 0.12 * nose
                        + spar * if low { 0.4 } else { -0.73 });
                vertex.pos = (self.origin + self.axes * p).to_array();
                vertex.color = vertex
                    .color
                    .map(|c| c.min(0.8) * (1. - soot) + 0.012 * soot);
                vertex.finish = Finish::Matte as u32;
            }
            let [a, b, c] = face.each_ref().map(|v| Vec3::from(v.pos));
            if let Some(normal) = (b - a).cross(c - a).try_normalize() {
                for vertex in face {
                    vertex.normal = normal.to_array();
                }
            }
        }
    }

    pub fn quad(&mut self, points: [Vec3; 4], color: Paint) {
        let (color, finish) = color;
        let [a, b, c, d] = ThingVertex::quad(points, self.axes, self.origin, color, finish);
        self.out.extend([a, b, c]);
        if c.pos != d.pos {
            self.out.extend([a, c, d]);
        }
    }

    // Half-axes allow raked windows and shoes following the belt.
    pub fn solid(&mut self, p: Vec3, a: Vec3, b: Vec3, c: Vec3, color: Paint) {
        let c = if a.cross(b).dot(c) < 0. { -c } else { c };
        for (n, u, v) in [(a, b, c), (b, c, a), (c, a, b)] {
            for side in [-1., 1.] {
                let m = p + n * side;
                let u = u * side;
                self.quad([m - u - v, m + u - v, m + u + v, m - u + v], color);
            }
        }
    }

    pub fn part(&mut self, p: [f32; 3], size: [f32; 3], color: Paint) {
        let [w, h, d] = size;
        self.solid(p.into(), X * w * 0.5, Y * h * 0.5, Z * d * 0.5, color);
    }

    fn rail(&mut self, a: Vec3, b: Vec3, r: f32, color: Paint) {
        let n = (b - a).normalize();
        let u = n.any_orthonormal_vector() * r;
        self.solid((a + b) * 0.5, u, n.cross(u), (b - a) * 0.5, color);
    }

    pub fn tube(&mut self, a: Vec3, b: Vec3, r: f32, color: Paint) {
        let n = (b - a).normalize();
        let u = n.any_orthonormal_vector() * r;
        let v = n.cross(u);
        let steps = if r > 0.15 { 16 } else { 8 };
        let rim = |i| {
            let (s, c) = (i as f32 * TAU / steps as f32).sin_cos();
            u * c + v * s
        };
        for i in 0..steps {
            let (l, h) = (rim(i), rim(i + 1));
            self.quad([a + l, a + h, b + h, b + l], color);
            self.quad([a, a + h, a + l, a + l], color);
            self.quad([b, b + l, b + h, b + h], color);
        }
    }

    // Join successive elliptic stations. Each paint belongs to the bay
    // forward of its frame. Leave both ends open for engine and tail fittings.
    fn skin(&mut self, sections: &[(f32, f32, f32, f32, Paint)]) {
        let point = |&(z, y, w, h, _): &(_, _, _, _, _), i| {
            let (s, c) = (i as f32 * TAU / 16.).sin_cos();
            vec3(w * c, y + h * s, z)
        };
        for (a, b) in sections.iter().zip(sections.iter().skip(1)) {
            for i in 0..16 {
                // Changing the aspect of an ellipse twists the bay. Keep
                // continuous paint coordinates but light each triangle by
                // its own normal rather than borrowing the first one's.
                let p = point(a, i);
                let r = point(b, i + 1);
                let t = point(b, i);
                let (color, finish) = b.4;
                let [u, v, w, x] = ThingVertex::quad(
                    [p, point(a, i + 1), r, t],
                    self.axes,
                    self.origin,
                    color,
                    finish,
                );
                self.out.extend([u, v, w]);
                let normal = (self.axes * (r - p).cross(t - p).normalize()).to_array();
                self.out
                    .extend([u, w, x].map(|v| ThingVertex { normal, ..v }));
            }
        }
    }

    // Stencil onto the panel rather than a floating caption. The sign of
    // the local abscissa picks the side of the hull and hence the baseline.
    pub fn stencil(&mut self, p: Vec3, text: &str, height: f32, paint: Paint) {
        let mut brush = crate::cockpit::Shop {
            out: self.out,
            origin: self.origin + self.axes * p,
            axes: self.axes * Mat3::from_rotation_y(p.x.signum() * TAU * 0.25),
        };
        brush.legend(Vec3::ZERO, text, height, paint.0);
    }

    // Broken edges, exposed primer and trapped dirt along a boot sill.
    pub fn sill(&mut self, p: Vec3, length: f32) {
        let side = p.x.signum();
        self.part(p.into(), [0.019, 0.046, length], STEEL);
        for (k, h) in [
            0.019, 0.009, 0.036, 0.013, 0.048, 0.018, 0.026, 0.023, 0.007,
        ]
        .into_iter()
        .enumerate()
        {
            let z = length * (k as f32 - 4.) / 9.;
            let q = p + vec3(0.013 * side, -0.017 + h * 0.5, z);
            self.part(
                q.into(),
                [0.009, h, length * 0.092],
                if k % 3 == 0 { RUBBER } else { ALLOY },
            );
        }
    }

    fn wheel(&mut self, centre: Vec3, normal: Vec3) {
        // Block tread, stamped rim, projecting free-wheel hub.
        let face = centre + normal * 0.117;
        self.tube(centre - normal * 0.117, face, 0.355, RUBBER);
        self.tube(face, face + normal * 0.022, 0.236, IVORY);
        self.tube(face + normal * 0.022, face + normal * 0.036, 0.187, MOSS);
        self.tube(face + normal * 0.036, face + normal * 0.081, 0.095, STEEL);
        for i in 0..LUGS {
            let (s, c) = (i as f32 * TAU / LUGS as f32).sin_cos();
            let n = Y * c + normal.cross(Y) * s;
            self.solid(
                centre + n * (RADIUS - 0.018),
                normal * 0.131,
                n * 0.018,
                normal.cross(n) * 0.045,
                RUBBER,
            );
            if i % 4 == 0 {
                self.part((face + normal * 0.044 + n * 0.14).into(), [0.036; 3], ALLOY);
            }
        }
    }

    fn truck(&mut self) {
        self.part([0., 0.58, 0.], [1.06, 0.34, 3.4], STEEL);
        self.part([0., 0.91, 0.], [1.48, 0.55, 3.28], MOSS);
        let rake = vec3(0., 0.338, 0.113);
        self.solid(vec3(0., 1.528, -0.06), X * 0.739, rake, Z * 0.57, RUBBER);
        self.part([0., 1.89, -0.005], [1.62, 0.093, 1.39], IVORY);
        self.part([0., 1.852, -0.013], [1.644, 0.027, 1.411], ALLOY);
        self.solid(vec3(0., 1.528, -0.654), X * 0.028, rake, Z * 0.017, MOSS);
        self.rail(
            vec3(-0.62, 1.219, -0.77),
            vec3(-0.268, 1.273, -0.75),
            0.014,
            ALLOY,
        );
        self.rail(
            vec3(-0.537, 1.239, -0.76),
            vec3(-0.062, 1.327, -0.74),
            0.012,
            RUBBER,
        );
        // Short canvas load bay, tied down beneath a rolled rear flap.
        self.part([0., 1.448, 1.1], [1.49, 0.57, 1.08], CANVAS);
        self.tube(
            vec3(-0.722, 1.69, 1.64),
            vec3(0.722, 1.69, 1.64),
            0.087,
            CANVAS,
        );
        // A spade stowed blade down alongside the spare.
        self.rail(
            vec3(0.15, 1.77, 1.789),
            vec3(0.33, 0.91, 1.886),
            0.026,
            CANVAS,
        );
        self.part([0.15, 1.765, 1.79], [0.209, 0.055, 0.057], STEEL);
        self.part([0.33, 0.895, 1.891], [0.209, 0.32, 0.043], ALLOY);
        self.part([0., 0.613, 1.7], [1.78, 0.13, 0.17], STEEL);
        self.wheel(vec3(-0.21, 1.21, 1.77), Z);
        self.part([0.48, 1.124, 1.745], [0.35, 0.528, 0.19], RED);
        self.part([0.48, 1.4, 1.745], [0.21, 0.08, 0.08], STEEL);
        self.part([0.48, 1.124, 1.84], [0.38, 0.077, 0.024], RUBBER);
        // Radiator, vertical slats and bumper. No trademark or badges.
        self.part([0., 0.924, -1.649], [0.86, 0.46, 0.042], RUBBER);
        for k in -4..=4 {
            self.part(
                [k as f32 * 0.086, 0.924, -1.678],
                [0.037, 0.44, 0.024],
                ALLOY,
            );
        }
        self.part([0., 0.61, -1.756], [1.87, 0.168, 0.173], STEEL);
        self.part([0., 1.19, -1.2], [1.06, 0.06, 0.923], MOSS);
        for s in [-1., 1.] {
            self.part(
                [0., RADIUS, s * WHEELBASE * 0.5],
                [TRACK, 0.12, 0.14],
                STEEL,
            );
            for z in [-1., 1.] {
                let z = z * WHEELBASE * 0.5;
                self.wheel(vec3(s * TRACK * 0.5, RADIUS, z), X * s);
                self.part([s * 0.802, 0.845, z], [0.29, 0.123, 1.01], MOSS);
                self.part([s * 0.802, 0.55, z + 0.492], [0.258, 0.51, 0.035], RUBBER);
            }
            self.part([s * 0.78, 0.57, 0.], [0.25, 0.082, 1.12], ALLOY);
            self.part([s * 0.748, 0.91, -0.072], [0.018, 0.572, 1.105], RUBBER);
            self.part([s * 0.748, 0.91, -0.072], [0.027, 0.541, 1.065], MOSS);
            self.sill(vec3(s * 0.767, 0.652, -0.072), 1.04);
            self.stencil(vec3(s * 0.766, 0.804, -0.085), "R 04", 0.139, IVORY);
            for h in [0.741, 1.087] {
                self.part([s * 0.778, h, -0.593], [0.042, 0.059, 0.128], STEEL);
                self.part([s * 0.799, h, -0.588], [0.022, 0.083, 0.029], ALLOY);
            }
            for z in [-0.604, 0.48] {
                self.solid(vec3(s * 0.749, 1.527, z), X * 0.025, rake, Z * 0.039, MOSS);
            }
            for h in [1.213, 1.821] {
                self.part(
                    [s * 0.753, h, -0.06 + (h - 1.527) / 3.],
                    [0.041, 0.039, 1.151],
                    MOSS,
                );
            }
            // Louvre, bonnet clamps and a red-tipped snow-depth wand.
            self.part([s * 0.746, 1.03, -1.011], [0.024, 0.19, 0.449], STEEL);
            for k in -3..=3 {
                self.part(
                    [s * 0.768, 1.03, -1.011 + k as f32 * 0.057],
                    [0.029, 0.157, 0.028],
                    MOSS,
                );
            }
            self.part([s * 0.756, 1.089, -1.466], [0.043, 0.209, 0.057], ALLOY);
            self.part([s * 0.783, 0.997, -1.466], [0.043, 0.047, 0.105], RUBBER);
            self.part([s * 0.836, 1.18, -1.574], [0.021, 0.651, 0.021], ALLOY);
            self.part([s * 0.836, 1.499, -1.574], [0.043, 0.113, 0.043], ORANGE);
            self.part([s * 0.761, 0.96, -0.072], [0.02, 0.092, 1.04], IVORY);
            self.part([s * 0.78, 1.084, 0.295], [0.074, 0.049, 0.18], STEEL);
            self.part([s * 0.823, 1.084, 0.295], [0.021, 0.027, 0.157], ALLOY);
            self.part([s * 0.749, 1.26, 1.088], [0.018, 0.036, 1.026], CANVAS);
            for z in [0.92, 1.18] {
                self.rail(
                    vec3(s * 0.763, 1.246, z - 0.097),
                    vec3(s * 0.764, 1.102, z),
                    0.012,
                    IVORY,
                );
                self.rail(
                    vec3(s * 0.764, 1.102, z),
                    vec3(s * 0.763, 1.246, z + 0.097),
                    0.012,
                    IVORY,
                );
            }
            for z in [0.72, 1.42] {
                self.part([s * 0.745, 1.41, z], [0.027, 0.697, 0.061], RUBBER);
                self.part([s * 0.747, 1.22, z], [0.035, 0.07, 0.09], ALLOY);
            }
            self.solid(
                vec3(0.36 * s, 1.528, -0.635),
                X * 0.323,
                rake * 0.88,
                Z * 0.012,
                GLASS,
            );
            self.solid(
                vec3(0.743 * s, 1.528, -0.06),
                X * 0.012,
                rake * 0.87,
                Z * 0.503,
                GLASS,
            );
            self.solid(
                vec3(0.749 * s, 1.528, -0.28),
                X * 0.021,
                rake,
                Z * 0.018,
                MOSS,
            );
            self.rail(
                vec3(s * 0.74, 1.161, -0.59),
                vec3(s * 0.931, 1.45, -0.594),
                0.018,
                STEEL,
            );
            self.part([s * 0.922, 1.467, -0.594], [0.135, 0.195, 0.055], STEEL);
            self.part([s * 0.922, 1.467, -0.564], [0.115, 0.173, 0.016], GLASS);
            let lens = vec3(0.584 * s, 0.973, -1.712);
            self.tube(lens, lens + Z * 0.105, 0.148, STEEL);
            self.tube(lens - Z * 0.012, lens, 0.119, ALLOY);
            self.tube(lens - Z * 0.025, lens - Z * 0.012, 0.096, IVORY);
            self.part([s * 0.692, 0.816, 1.68], [0.13, 0.177, 0.074], RED);
            self.part([s * 0.487, 0.61, -1.846], [0.072, 0.215, 0.081], YELLOW);
        }
    }

    fn runner(&mut self, x: f32, z: f32, width: f32, length: f32) {
        self.part([x, 0.058, z], [width, 0.105, length], STEEL);
        self.part([x, 0.125, z], [width * 0.45, 0.104, length * 0.94], ALLOY);
        let half = length * 0.5;
        let tip = length * 0.09;
        self.solid(
            vec3(x, 0.058 + tip * 0.42, z - half - tip),
            X * width * 0.5,
            Y * 0.052,
            vec3(0., tip * 0.42, -tip),
            RED,
        );
    }

    fn plane(&mut self, phase: f32) {
        self.skin(&[
            (-2.08, 1.97, 0.56, 0.56, STEEL),
            (-1.97, 1.97, 0.61, 0.61, ALLOY),
            (-1.42, 1.97, 0.62, 0.61, PETROL),
            (-1.34, 1.97, 0.6, 0.61, RUBBER),
            (-0.82, 1.88, 0.72, 0.76, PETROL),
            (0.38, 1.85, 0.78, 0.88, PETROL),
            (1.63, 1.81, 0.717, 0.84, PETROL),
            (3.52, 1.67, 0.451, 0.58, IVORY),
            (3.91, 1.64, 0.408, 0.52, RED),
            (4.11, 1.62, 0.386, 0.49, IVORY),
            (4.50, 1.58, 0.342, 0.44, RED),
            (6.16, 1.46, 0.156, 0.2, IVORY),
            (6.44, 1.42, 0.055, 0.073, ALLOY),
        ]);
        // Air-cooled radial, two blades, polished spinner.
        self.tube(vec3(0., 1.97, -2.09), vec3(0., 1.97, -2.06), 0.55, RUBBER);
        for k in 0..9 {
            let (s, c) = (k as f32 * TAU / 9.).sin_cos();
            let p = vec3(0., 1.97, -2.1);
            let u = vec3(s, c, 0.);
            self.tube(p + u * 0.23, p + u * 0.465, 0.077, STEEL);
        }
        self.tube(vec3(0., 1.97, -2.39), vec3(0., 1.97, -2.06), 0.181, ALLOY);
        self.part([0., 1.962, 0.489], [1.488, 1.588, 2.357], PETROL);
        self.part([0., 1.146, 0.344], [1.503, 0.098, 2.049], STEEL);
        self.tube(
            vec3(-0.336, 1.336, -1.631),
            vec3(-0.415, 1.132, -0.976),
            0.071,
            STEEL,
        );
        let rake = vec3(0., 0.344, 0.134);
        self.solid(vec3(0., 2.438, -0.83), X * 0.693, rake, Z * 0.154, STEEL);
        self.runner(0., TAIL, 0.195, 1.21);
        self.rail(
            vec3(0., 0.13, TAIL),
            vec3(0., 1.35, TAIL - 0.2),
            0.067,
            STEEL,
        );
        self.rail(
            vec3(0., 0.14, TAIL),
            vec3(0., 1.24, TAIL - 0.83),
            0.051,
            ALLOY,
        );
        // Swept fin, contrasting rudder, horizontal stabiliser.
        self.solid(
            vec3(0., 2.22, 5.935),
            X * 0.085,
            vec3(0., 0.853, 0.377),
            Z * 0.48,
            PETROL,
        );
        self.solid(
            vec3(0., 2.22, 6.476),
            X * 0.062,
            vec3(0., 0.85, 0.275),
            Z * 0.14,
            RED,
        );
        self.part([0., 1.619, 5.676], [4.08, 0.115, 1.054], IVORY);
        for s in [-1., 1.] {
            let blade = Mat3::from_rotation_z(-phase) * vec3(0.79, 0.613, 0.) * s;
            let hub = vec3(0., 1.97, -2.245);
            self.solid(
                hub + blade * 0.53,
                blade * 0.53,
                blade.cross(Z) * 0.059,
                Z * 0.025,
                RUBBER,
            );
            self.solid(
                hub + blade * 1.094,
                blade * 0.038,
                blade.cross(Z) * 0.059,
                Z * 0.025,
                YELLOW,
            );
            self.part([s * 2.062, 1.623, 5.676], [0.192, 0.113, 1.03], RED);
            self.solid(
                vec3(0.35 * s, 2.443, -0.99),
                X * 0.304,
                rake * 0.86,
                Z * 0.015,
                GLASS,
            );
            self.part([s * 0.756, 1.944, 0.104], [0.076, 1.614, 1.406], RUBBER);
            self.part([s * 0.774, 1.944, 0.104], [0.058, 1.581, 1.37], PETROL);
            self.part([s * 0.813, 2.42, 0.08], [0.032, 0.61, 1.227], RUBBER);
            self.part([s * 0.826, 2.42, 0.08], [0.021, 0.534, 1.15], GLASS);
            self.part([s * 0.748, 2.37, 1.24], [0.031, 0.539, 0.796], RUBBER);
            self.part([s * 0.759, 2.37, 1.24], [0.024, 0.492, 0.737], GLASS);
            self.part([s * 0.798, 1.981, 0.104], [0.043, 0.126, 1.37], IVORY);
            self.part([s * 0.747, 1.981, 1.242], [0.023, 0.126, 0.821], IVORY);
            self.part([s * 0.815, 1.809, 0.558], [0.072, 0.131, 0.114], STEEL);
            self.part([s * 0.856, 1.828, 0.482], [0.049, 0.052, 0.245], ALLOY);
            self.sill(vec3(s * 0.809, 1.19, 0.104), 1.338);
            self.stencil(vec3(s * 0.809, 1.532, 0.11), "P 07", 0.249, IVORY);
            for h in [1.321, 1.804, 2.594] {
                self.part([s * 0.812, h, -0.582], [0.053, 0.126, 0.068], ALLOY);
                self.part([s * 0.831, h, -0.582], [0.039, 0.059, 0.071], STEEL);
            }
            for k in -4..=4 {
                self.part(
                    [s * 0.809, 1.241, 0.104 + k as f32 * 0.143],
                    [0.021, 0.024, 0.024],
                    ALLOY,
                );
            }
            self.part([s * 0.916, 0.897, 0.159], [0.52, 0.069, 0.633], STEEL);
            self.rail(
                vec3(s * 0.824, 0.918, 0.285),
                vec3(s * 0.694, 1.513, 0.285),
                0.029,
                ALLOY,
            );
            self.runner(s * SKI, -MAIN, 0.409, 2.32);
            let foot = vec3(s * SKI, 0.177, -MAIN);
            for z in [-1.12, 0.184] {
                self.rail(foot, vec3(s * 0.55, 1.44, z), 0.058, ALLOY);
            }
            self.rail(foot, vec3(0., 1.14, -0.3), 0.039, STEEL);
            self.rail(foot + Z * 0.815, vec3(s * 0.55, 1.44, 0.184), 0.018, STEEL);
            // Dihedral, wing-tip paint and a separate trailing flap.
            for (a, b, paint) in [
                (0., 5.8, IVORY),
                (5.8, 6.15, RED),
                (6.15, 6.48, IVORY),
                (6.48, SPAN, RED),
            ] {
                let d = (b - a) * 0.5;
                let m = (a + b) * 0.5;
                let chord = vec3(0., -0.042, 0.94);
                self.solid(
                    vec3(s * m, 2.877 + m * 0.028, 0.01),
                    vec3(s * d, d * 0.028, 0.),
                    Y * 0.093,
                    chord,
                    paint,
                );
            }
            self.solid(
                vec3(s * 3.593, 2.908, 1.059),
                vec3(2.84 * s, 0.079, 0.),
                Y * 0.048,
                Z * 0.099,
                ALLOY,
            );
            self.rail(
                vec3(s * 0.36, 1.257, -0.829),
                vec3(s * 4.3, 2.972, -0.74),
                0.049,
                STEEL,
            );
            self.rail(
                vec3(s * 0.57, 1.257, 0.98),
                vec3(s * 4.3, 2.972, 0.54),
                0.035,
                ALLOY,
            );
        }
    }

    fn helicopter(&mut self, phase: f32) {
        // Two-point skids and pressed lower bowl under a faceted bubble.
        self.skin(&[
            (-1.591, 1.494, 0.031, 0.054, GLASS),
            (-1.562, 1.494, 0.24, 0.303, GLASS),
            (-1.372, 1.50, 0.533, 0.624, GLASS),
            (-0.814, 1.535, 0.866, 0.922, GLASS),
            (-0.13, 1.542, 0.949, 1.034, GLASS),
            (0.432, 1.493, 0.837, 0.95, GLASS),
            (0.76, 1.46, 0.704, 0.784, RED),
            (0.99, 1.48, 0.557, 0.578, STEEL),
        ]);
        self.skin(&[
            (-1.4, 1.12, 0.334, 0.10, RED),
            (-1.193, 0.994, 0.679, 0.285, RED),
            (-0.582, 0.949, 0.947, 0.436, RED),
            (0.268, 0.945, 0.963, 0.465, RED),
            (0.871, 1.009, 0.773, 0.361, RED),
            (1.585, 1.078, 0.547, 0.172, STEEL),
        ]);
        let bow = [
            vec3(0., 1.12, -1.431),
            vec3(0., 1.49, -1.612),
            vec3(0., 2.14, -1.397),
            vec3(0., 2.477, -0.818),
            vec3(0., 2.586, -0.13),
            vec3(0., 2.447, 0.444),
        ];
        for (a, b) in bow.iter().zip(bow.iter().skip(1)) {
            self.rail(*a, *b, 0.024, IVORY);
        }
        self.tube(vec3(0., 0.884, -1.4), vec3(0., 0.884, -1.182), 0.125, STEEL);
        self.tube(vec3(0., 0.884, -1.416), vec3(0., 0.884, -1.4), 0.096, IVORY);
        self.part([0., 1.507, 1.35], [0.922, 1., 0.779], STEEL);
        self.tube(vec3(0., 1.566, 1.01), vec3(0., 2.51, 0.6), 0.212, ALLOY);
        self.tube(vec3(0., 2.207, 0.6), vec3(0., 3.10, 0.6), 0.085, STEEL);
        self.tube(vec3(0., 2.514, 0.6), vec3(0., 2.734, 0.6), 0.167, ALLOY);
        let hub = vec3(0., 3.076, 0.6);
        // Open triangular truss. Cross braces get shorter towards the tail.
        let rail = |i: i32, s: f32| {
            let t = i as f32 / 6.;
            let r = 0.483 - 0.41 * t;
            vec3(
                s * r,
                1.403 + 0.416 * t + if s == 0. { r * 1.44 } else { 0. },
                1.55 + 4.85 * t,
            )
        };
        self.rail(rail(0, 0.), rail(6, 0.), 0.039, ALLOY);
        self.rail(
            rail(0, 0.) + Y * 0.075,
            rail(6, 0.) + Y * 0.075,
            0.019,
            RUBBER,
        );
        self.solid(
            vec3(0., 2.189, 6.183),
            X * 0.061,
            vec3(0., 0.673, 0.18),
            Z * 0.247,
            RED,
        );
        self.part([0., 1.894, 5.08], [2.18, 0.061, 0.552], IVORY);
        let tail = vec3(0.254, 1.925, 6.405);
        self.tube(tail - X * 0.341, tail + X * 0.07, 0.084, STEEL);
        self.rail(rail(5, 0.), vec3(0., 0.739, 6.717), 0.034, ALLOY);
        for s in [-1., 1.] {
            let x = s * SKID;
            self.tube(vec3(x, 0.059, -1.04), vec3(x, 0.059, 1.677), 0.062, STEEL);
            self.tube(vec3(x, 0.059, -1.04), vec3(x, 0.23, -1.393), 0.059, ALLOY);
            for z in [-1., 1.] {
                self.rail(vec3(x, 0.073, z), vec3(s * 0.448, 0.903, z), 0.061, ALLOY);
                self.part([x, 0.069, z], [0.167, 0.132, 0.295], RUBBER);
            }
            // Door frame follows the changing section of the canopy.
            let seal = [
                vec3(s * 0.692, 1.113, -1.107),
                vec3(s * 0.798, 1.53, -1.016),
                vec3(s * 0.604, 2.223, -0.847),
                vec3(s * 0.449, 2.49, -0.116),
                vec3(s * 0.598, 2.204, 0.384),
                vec3(s * 0.887, 1.506, 0.412),
                vec3(s * 0.844, 1.064, 0.471),
            ];
            for (a, b) in seal.iter().zip(seal.iter().skip(1)) {
                self.rail(*a, *b, 0.035, RED);
            }
            self.part([s * 0.91, 1.047, -0.148], [0.126, 0.194, 0.919], RED);
            self.stencil(vec3(s * 0.982, 1.047, -0.148), "H 03", 0.134, IVORY);
            self.part([s * 0.913, 1.197, 0.204], [0.14, 0.085, 0.098], ALLOY);
            self.part([s * 0.987, 1.198, 0.135], [0.046, 0.051, 0.201], STEEL);
            self.part([s * 0.924, 1.325, 0.167], [0.052, 0.194, 0.302], STEEL);
            self.part([s * 0.949, 1.325, 0.167], [0.027, 0.158, 0.265], GLASS);
            self.part([s * 0.964, 1.344, 0.167], [0.026, 0.015, 0.253], ALLOY);
            self.tube(
                vec3(s * 0.926, 0.422, -0.715),
                vec3(s * 0.926, 0.422, 0.531),
                0.041,
                ALLOY,
            );
            for z in [-0.603, 0.42] {
                self.rail(
                    vec3(s * 0.926, 0.422, z),
                    vec3(s * 0.499, 0.801, z),
                    0.038,
                    STEEL,
                );
            }
            for k in 0..6 {
                self.part(
                    [s * 0.517, 1.241 + k as f32 * 0.094, 1.397],
                    [0.229, 0.053, 0.75],
                    ALLOY,
                );
            }
            let tank = vec3(s * 0.682, 1.995, 1.138);
            self.tube(tank - Z * 0.486, tank + Z * 0.575, 0.261, RED);
            for z in [-0.28, 0.34] {
                self.tube(tank + Z * z, tank + Z * (z + 0.056), 0.267, IVORY);
            }
            self.rail(rail(0, s), rail(6, s), 0.034, ALLOY);
            for k in 0..6 {
                let (p, q) = (rail(k, s), rail(k + 1, s));
                self.rail(p, rail(k, 0.), 0.021, PETROL);
                self.rail(p, rail(k + 1, 0.), 0.022, ALLOY);
                if s > 0. {
                    self.rail(q, rail(k + 1, -s), 0.018, STEEL);
                }
            }
            let v = Mat3::from_rotation_y(phase) * vec3(0.955, 0., 0.296).normalize() * s;
            self.rail(hub, hub + v * 0.91, 0.056, ALLOY);
            self.rail(hub + v * 0.47, hub + v * 0.47 - Y * 0.365, 0.017, ALLOY);
            self.rail(hub + v * 0.47 - Y * 0.365, hub - Y * 0.36, 0.018, STEEL);
            for (a, b, paint) in [
                (0.81, 4.61, RUBBER),
                (4.61, 4.79, IVORY),
                (4.79, 4.96, RUBBER),
                (4.96, ROTOR, YELLOW),
            ] {
                self.solid(
                    hub + v * (a + b) * 0.5,
                    v * (b - a) * 0.5,
                    Y * 0.027,
                    v.cross(Y) * 0.154,
                    paint,
                );
            }
            let t = Mat3::from_rotation_x(phase * 5.) * vec3(0., 0.75, 0.661) * s;
            self.solid(
                tail + t * 0.35,
                X * 0.021,
                t * 0.35,
                t.cross(X) * 0.062,
                RUBBER,
            );
            self.solid(
                tail + t * 0.741,
                X * 0.021,
                t * 0.041,
                t.cross(X) * 0.062,
                YELLOW,
            );
        }
    }
}

fn offset(view: &View, x: f64, y: f64, h: f64) -> Vec3 {
    let k = scale_at(view.x, view.y);
    vec3(
        ((x - view.x) * k) as f32,
        (h - view.h) as f32,
        ((view.y - y) * k) as f32,
    )
}

fn attitude(yaw: f32, pitch: f32, roll: f32) -> Mat3 {
    Mat3::from_rotation_y(-yaw) * Mat3::from_rotation_x(pitch) * Mat3::from_rotation_z(-roll)
}

pub fn rover(out: &mut Vec<ThingVertex>, view: &View, r: &Rover) {
    let start = out.len();
    let mut m = Model {
        out,
        origin: offset(view, r.at.x, r.at.y, f64::from(r.height)),
        axes: attitude(r.yaw, r.pitch, r.roll),
    };
    m.truck();
    if let Some(speed) = r.impact() {
        m.crumple(start, speed, r.roll);
    }
}

pub fn aircraft(out: &mut Vec<ThingVertex>, view: &View, f: &Flight) {
    let start = out.len();
    // Tail-down incidence is built into the parked plane; skis stay level.
    let rig = if f.kind == Kind::Plane { INCIDENCE } else { 0. };
    let mut m = Model {
        out,
        origin: offset(view, f.x, f.y, f.h - f.kind.eye()),
        axes: attitude(f.yaw, f.pitch - rig, f.roll),
    };
    match f.kind {
        Kind::Plane => m.plane(f.phase),
        Kind::Heli => m.helicopter(f.phase),
    }
    if let Some(hit) = f.impact() {
        m.crumple(start, hit.severity, hit.bank);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crushing_shortens_the_nose_and_keeps_the_mesh_lit_in_world_space() {
        let origin = vec3(13., 0.5, 32.);
        let axes = attitude(0.7, -0.12, 0.26);
        let mut out = Vec::new();
        for cab in [0, 1, 2] {
            out.clear();
            let mut m = Model {
                out: &mut out,
                axes,
                origin,
            };
            match cab {
                0 => m.truck(),
                1 => m.plane(0.3),
                _ => m.helicopter(1.2),
            }
            let nose = |v: &[ThingVertex]| {
                v.iter()
                    .map(|v| -(axes.transpose() * (Vec3::from(v.pos) - origin)).z)
                    .fold(0., f32::max)
            };
            let reach = nose(m.out);
            m.crumple(0, 15., 0.26);
            assert!(nose(&out) < reach - 0.25);
            for v in &out {
                assert!(Vec3::from(v.pos).is_finite());
                assert!(Vec3::from(v.normal).is_normalized());
                assert!(Vec3::from(v.color).is_finite());
            }
        }
    }

    #[test]
    fn standing_gear_supports_the_hull_and_lit_faces_have_outward_winding() {
        let mut out = Vec::new();
        let axes = attitude(1.1, 0.15, -0.18);
        let origin = vec3(17., -3., 23.);
        for cab in [0, 1, 2] {
            out.clear();
            let mut m = Model {
                out: &mut out,
                axes,
                origin,
            };
            match cab {
                0 => m.truck(),
                1 => m.plane(0.),
                _ => m.helicopter(0.),
            }
            let local = |v: &ThingVertex| axes.transpose() * (Vec3::from(v.pos) - origin);
            for [a, b, c] in out.as_chunks::<3>().0 {
                let p = local(a);
                assert!(p.length() < 9. && p.y > -0.025);
                let normal = (local(b) - p).cross(local(c) - p).normalize();
                assert!(
                    (axes * normal).dot(a.normal.into()) > 0.998,
                    "bad face {a:?} in {cab}"
                );
            }
            // Neither axle nor the tail ski may be floating in space.
            let touches = |x: f32, z: f32| {
                out.as_chunks::<3>().0.iter().any(|[a, b, c]| {
                    let foot = vec3(x, 0., z);
                    [(a, b), (b, c), (c, a)].into_iter().any(|(u, v)| {
                        let start = local(u);
                        let edge = local(v) - start;
                        let t = (foot - start).dot(edge) / edge.length_squared();
                        foot.distance(start + edge * t.clamp(0., 1.)) < 0.23
                    })
                })
            };
            for s in [-1., 1.] {
                match cab {
                    0 => assert!(
                        [-1., 1.]
                            .into_iter()
                            .all(|a| touches(TRACK * 0.5 * s, WHEELBASE * 0.5 * a))
                    ),
                    1 => assert!(touches(SKI * s, -MAIN) && touches(0., TAIL)),
                    _ => assert!(touches(SKID * s, -1.) && touches(SKID * s, 1.)),
                }
            }
        }
    }
}
