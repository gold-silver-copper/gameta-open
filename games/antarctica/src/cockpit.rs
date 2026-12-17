//! Driver's-eye fittings. Metres, right / up / aft.
use crate::flight::{ROTOR, SPAN};
use crate::render::{Finish, ThingVertex};
use glam::{Mat3, Vec3, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cab {
    Cat,
    Rover,
    Plane,
    Heli,
}

impl Cab {
    fn trim(self) -> Finish {
        if self == Self::Rover {
            Finish::Timber
        } else {
            Finish::Enamel
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Instruments {
    /// Signed road speed on land; airspeed in the aircraft.
    pub speed: f32,
    pub ground_speed: f32,
    pub trim: f32,
    pub vertical: f32,
    pub altitude: f32,
    pub throttle: f32,
    pub yaw: f32,
    /// Bearing of the base beacon clockwise from the nose, radians. No fix at base.
    pub home: Option<f32>,
    pub pitch: f32,
    pub roll: f32,
    pub steer: f32,
    pub pull: f32,
    pub belts: [f32; 2],
    pub rpm: f32,
    pub slip: f32,
    pub gear: i8,
}

type Paint = [f32; 3];
const INK: Paint = [0.009, 0.013, 0.017];
const BAKELITE: Paint = [0.036, 0.043, 0.048];
const CHROME: Paint = [0.54, 0.61, 0.64];
const LUME: Paint = [1.72, 1.78, 1.31];
const VERMILION: Paint = [1.65, 0.109, 0.012];
const BRASS: Paint = [0.82, 0.49, 0.16];
const IVORY: Paint = [0.93, 0.78, 0.49];
const WALNUT: Paint = [0.26, 0.081, 0.033];
const COMPASS: Vec3 = vec3(0.265, -0.052, -0.673);
const AMBER: Paint = [2.6, 1.23, 0.018];
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub(crate) struct Shop<'a> {
    pub out: &'a mut Vec<ThingVertex>,
    pub axes: Mat3,
    pub origin: Vec3,
}

fn bearing(angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    vec3(s, c, 0.)
}

impl Shop<'_> {
    fn plate(&mut self, points: [Vec3; 4], color: Paint) {
        self.face(points, color, Finish::Matte);
    }

    pub fn face(&mut self, points: [Vec3; 4], color: Paint, finish: Finish) {
        let [a, b, c, d] = ThingVertex::quad(points, self.axes, self.origin, color, finish);
        self.out.extend([a, b, c]);
        if d.pos != c.pos {
            self.out.extend([a, c, d]);
        }
    }

    /// Place after the opaque furnishings, far panes before near ones.
    pub fn pane(&mut self, centre: Vec3, right: Vec3, up: Vec3, finish: Finish) {
        let (u, v) = (right, up);
        self.face(
            [
                centre - u - v,
                centre + u - v,
                centre + u + v,
                centre - u + v,
            ],
            [1.; 3],
            finish,
        );
    }

    fn block(&mut self, p: Vec3, a: Vec3, b: Vec3, c: Vec3, color: Paint, finish: Finish) {
        for (n, u, v) in [(a, b, c), (b, c, a), (c, a, b)] {
            for s in [-1., 1.] {
                let m = p + n * s;
                let u = u * s;
                self.face([m - u - v, m + u - v, m + u + v, m - u + v], color, finish);
            }
        }
    }

    pub fn part(&mut self, p: Vec3, size: Vec3, color: Paint) {
        self.panelled(p, size, color, Finish::Enamel);
    }

    pub fn panelled(&mut self, p: Vec3, size: Vec3, color: Paint, finish: Finish) {
        self.block(
            p,
            X * size.x * 0.5,
            Y * size.y * 0.5,
            Z * size.z * 0.5,
            color,
            finish,
        );
    }

    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, color: Paint) {
        let w = (b - a).normalize();
        let u = w.any_orthonormal_vector();
        self.block(
            (a + b) * 0.5,
            u * r,
            w.cross(u) * r,
            (b - a) * 0.5,
            color,
            Finish::Matte,
        );
    }

    // Screen printing on the panel and instrument faces.
    fn stroke(&mut self, a: Vec3, b: Vec3, width: f32, color: Paint) {
        let t = Z.cross(b - a).normalize() * (width * 0.5);
        self.plate([a - t, b - t, b + t, a + t], color);
    }

    pub fn disc(&mut self, p: Vec3, r: f32, color: Paint) {
        let steps = if r < 0.01 { 8 } else { 32 };
        let rim = |k| p + bearing(k as f32 * TAU / steps as f32) * r;
        for k in 0..steps {
            self.plate([p, rim(k + 1), rim(k), rim(k)], color);
        }
    }

    // A shallow glass face below the painted scale, in dial radii.
    fn glass(&mut self, p: Vec3, r: f32) {
        let vertex = |unit: Vec3| ThingVertex {
            pos: (self.origin + self.axes * (p + r * unit)).to_array(),
            normal: self.axes.z_axis.to_array(),
            color: INK,
            finish: Finish::Dial as u32,
            face: [unit.x, unit.y, 1., 1.],
        };
        for k in 0..32 {
            let rim = |j: i32| vertex(bearing(j as f32 * TAU / 32.));
            self.out.extend([vertex(Vec3::ZERO), rim(k + 1), rim(k)]);
        }
    }

    fn numeral(&mut self, p: Vec3, n: u32) {
        let d = 0.0031;
        let mut q = p + X
            * (if n >= 100 {
                -3. * d
            } else if n >= 10 {
                -1.5 * d
            } else {
                0.
            });
        let segments = [
            (-1, 2, 1, 2),
            (1, 2, 1, 0),
            (1, 0, 1, -2),
            (-1, -2, 1, -2),
            (-1, 0, -1, -2),
            (-1, 2, -1, 0),
            (-1, 0, 1, 0),
        ];
        for divisor in [100, 10, 1] {
            if n < divisor && divisor > 1 {
                continue;
            }
            let bits = match (n / divisor) % 10 {
                0 => 63,
                1 => 6,
                2 => 91,
                3 => 79,
                4 => 102,
                5 => 109,
                6 => 125,
                7 => 7,
                8 => 127,
                _ => 111,
            };
            for (j, (x, y, u, v)) in segments.iter().copied().enumerate() {
                if bits & (1 << j) != 0 {
                    let pt = |a: i32, b: i32| q + vec3(a as f32, b as f32, 0.) * d;
                    self.stroke(pt(x, y), pt(u, v), 0.0018, LUME);
                }
            }
            q += X * 3. * d;
        }
    }

    // Brush lettering on a nine point grid (top left = 0, bottom right = 8).
    pub fn legend(&mut self, p: Vec3, text: &str, height: f32, ink: Paint) {
        for (j, ch) in text.bytes().enumerate() {
            let lines = match ch {
                b'A' => "6028 35",
                b'B' => "602543 4586",
                b'C' => "2068",
                b'D' => "601576",
                b'E' => "2068 35",
                b'F' => "602 35",
                b'G' => "206854",
                b'H' => "06 28 35",
                b'I' => "02 17 68",
                b'K' => "06 32 38",
                b'L' => "068",
                b'M' => "60428",
                b'N' => "6082",
                b'O' => "02860",
                b'P' => "60253",
                b'R' => "6025348",
                b'S' => "203586",
                b'T' => "02 17",
                b'U' => "0682",
                b'V' => "072",
                b'W' => "06482",
                b'X' => "08 26",
                b'/' => "62",
                b'0' => "02860",
                b'1' => "317 68",
                b'2' => "025368",
                b'3' => "0286 45",
                b'4' => "035 28",
                b'7' => "027",
                _ => continue,
            };
            let x = (j as f32 - (text.len() as f32 - 1.) * 0.5) * 0.98;
            let point = |k: u8| {
                let n = k - b'0';
                let y = 0.5 - (n / 3) as f32 * 0.5;
                p + height * vec3(x + ((n % 3) as f32 - 1.) * 0.32 + 0.08 * y, y, 0.)
            };
            for path in lines.split(' ') {
                for (a, b) in path.bytes().zip(path.bytes().skip(1)) {
                    self.stroke(point(a), point(b), height * 0.145, ink);
                }
            }
        }
    }

    fn bezel(&mut self, p: Vec3) {
        self.disc(p - Z * 0.005, 0.067, INK);
        self.disc(p - Z * 0.004, 0.064, CHROME);
        self.disc(p - Z * 0.003, 0.061, BAKELITE);
        self.glass(p - Z * 0.002, 0.057);
        for a in [0.25, 0.75, 1.25, 1.75] {
            let q = p + bearing(a * PI) * 0.086;
            self.disc(q, 0.004, CHROME);
            self.stroke(
                q - X * 0.003 + Z * 0.001,
                q + X * 0.003 + Z * 0.001,
                0.001,
                INK,
            );
        }
    }

    // 270 degree sweep; five labelled divisions, with a red limit sector.
    pub fn dial(&mut self, p: Vec3, value: f32, full: u32, zero: u32) {
        self.bezel(p);
        let axis = |t: f32| bearing((t - 0.5) * 1.5 * PI);
        for k in 0..=20 {
            let v = axis(k as f32 / 20.);
            let major = k % 5 == 0;
            self.stroke(
                p + v * if major { 0.044 } else { 0.049 },
                p + v * 0.055,
                if major { 0.003 } else { 0.0016 },
                if k >= 18 { VERMILION } else { LUME },
            );
            if major {
                let label = full * k / 20;
                let q = p + v * 0.032;
                self.numeral(q, label.abs_diff(zero));
                if label < zero {
                    self.stroke(q - X * 0.015, q - X * 0.01, 0.002, LUME);
                }
            }
        }
        let v = axis(((value + zero as f32) / full as f32).clamp(0., 1.));
        let q = p + Z * 0.002;
        self.stroke(q - v * 0.016, q + v * 0.05, 0.004, LUME);
        self.stroke(
            q + v * 0.034 + Z * 0.001,
            q + v * 0.052 + Z * 0.001,
            0.005,
            VERMILION,
        );
        self.disc(q + Z * 0.002, 0.007, BRASS);
    }

    fn horizon(&mut self, p: Vec3, i: Instruments) {
        self.bezel(p);
        self.disc(p, 0.056, [0.07, 0.36, 0.71]);
        // A chord slides down the ball as the nose comes up. Looking
        // forward, a right bank raises the right end of the horizon.
        let half = (i.pitch * 1.8).tanh().acos();
        let rim = |t: f32| p + Z * 0.001 + bearing(PI - i.roll + t * half) * 0.056;
        let root = rim(-1.);
        for k in 1..24 {
            let b = rim(k as f32 / 12. - 1.);
            self.plate(
                [root, rim((k + 1) as f32 / 12. - 1.), b, b],
                [0.45, 0.19, 0.065],
            );
        }
        self.stroke(root + Z * 0.001, rim(1.) + Z * 0.001, 0.002, LUME);
        let q = p + Z * 0.004;
        for s in [-1., 1.] {
            self.stroke(q + X * s * 0.01, q + X * s * 0.043, 0.005, BRASS);
        }
        self.disc(q, 0.005, VERMILION);
    }

    // A dash-mounted radio compass. The white lubber line stays with the nose;
    // the card turns under it. Keep the letters upright as they pass the index.
    fn compass(&mut self, i: Instruments) {
        let p = COMPASS;
        self.part(
            p + vec3(0., -0.078, -0.052),
            vec3(0.142, 0.015, 0.095),
            BAKELITE,
        );
        let rim = |k| p + bearing(k as f32 * TAU / 32.) * 0.084 - Z * 0.005;
        let depth = Z * 0.098;
        for k in 0..32 {
            let (a, b) = (rim(k), rim(k + 1));
            self.plate([a, b, b - depth, a - depth], BAKELITE);
        }
        self.disc(p - Z * 0.005, 0.084, INK);
        self.disc(p - Z * 0.004, 0.081, CHROME);
        self.disc(p - Z * 0.003, 0.078, BAKELITE);
        self.disc(p - Z * 0.002, 0.068, BRASS);
        self.glass(p - Z * 0.001, 0.066);
        for s in [-1., 1.] {
            self.disc(p + vec3(s * 0.072, 0., 0.), 0.003, CHROME);
        }
        let index = p + Y * 0.064 + Z * 0.001;
        let top = index + Y * 0.014;
        self.plate(
            [index, top + X * 0.009, top - X * 0.009, top - X * 0.009],
            LUME,
        );
        for k in 0..36 {
            let v = bearing(k as f32 * TAU / 36. - i.yaw);
            let major = k % 3 == 0;
            let ink = if k == 0 { VERMILION } else { LUME };
            self.stroke(
                p + v * if major { 0.055 } else { 0.059 },
                p + v * 0.064,
                if major { 0.005 } else { 0.002 },
                ink,
            );
            let label = match k {
                0 => "N",
                9 => "E",
                18 => "S",
                27 => "W",
                _ => continue,
            };
            self.legend(p + v * 0.045, label, 0.018, ink);
        }
        // Short counterweight and a broad, unmistakable arrowhead. The radio
        // needle withdraws out of sight without a fix; the card still works.
        if let Some(angle) = i.home {
            let v = bearing(angle);
            let q = p + Z * 0.002;
            let base = q + v * 0.016;
            let wing = Z.cross(v) * 0.012;
            let tip = q + v * 0.033;
            self.stroke(q - v * 0.021, base + v * 0.001, 0.006, AMBER);
            self.plate([base + wing, base - wing, tip, tip], AMBER);
        }
        self.disc(p + Z * 0.003, 0.006, BRASS);
        self.disc(p + Z * 0.004, 0.003, INK);
    }

    // Truck ribbon speedometer with expedition instruments fitted in pairs alongside.
    fn ribbon(&mut self, q: Vec3, i: Instruments) {
        self.part(q - Z * 0.006, vec3(0.337, 0.131, 0.009), CHROME);
        self.part(q - Z * 0.001, vec3(0.325, 0.119, 0.003), INK);
        let start = q + vec3(-0.14, 0.006, 0.002);
        for k in 0..=20 {
            let p = start + X * (k as f32 * 0.014);
            let major = k % 4 == 0;
            self.stroke(
                p,
                p + Y * if major { 0.019 } else { 0.009 },
                0.0025,
                if k > 16 { VERMILION } else { IVORY },
            );
            if major {
                self.numeral(p + Y * 0.034, k * 5);
            }
        }
        let a = start - Y * 0.009;
        self.stroke(a, a + X * 0.28, 0.012, CHROME);
        let needle = a + Z * 0.002 + X * (0.28 * (i.speed.abs() * 0.036).min(1.));
        self.stroke(a + Z * 0.002 - X * 0.004, needle, 0.012, VERMILION);
        self.stroke(
            needle + Z * 0.001,
            needle + Z * 0.001 + Y * 0.031,
            0.005,
            VERMILION,
        );
        let (label, paint) = if i.speed < -0.1 {
            ("REV", AMBER)
        } else {
            ("KM/H", IVORY)
        };
        self.legend(q + vec3(0., -0.031, 0.002), label, 0.017, paint);
        for s in [-1., 1.] {
            self.stroke(
                q + vec3(s * 0.05, -0.031, 0.002),
                q + vec3(s * 0.14, -0.031, 0.002),
                0.003,
                BRASS,
            );
        }
        self.dial(q - X * 0.396, i.rpm * 0.01, 60, 0);
        self.legend(q + vec3(-0.396, -0.037, 0.001), "RPM", 0.009, IVORY);
        if i.gear > 0 {
            self.numeral(q + vec3(0.10, -0.05, 0.003), i.gear as u32);
        }
        if i.slip > 1. {
            self.disc(q + vec3(-0.10, -0.05, 0.003), 0.008, AMBER);
        }
        self.horizon(q - X * 0.248, i);
        self.dial(q + X * 0.248, i.altitude * 0.01, 60, 0);
        self.dial(q + X * 0.396, i.vertical, 40, 20);
    }

    // The snowcat's pair of belt repeaters. A compressed scale preserves
    // the opposed directions at a slow pivot as well as the high road gear.
    fn belt(&mut self, p: Vec3, side: f32, i: Instruments) {
        let [left, right] = i.belts;
        let run = if side < 0. { left } else { right };
        self.part(p - Z * 0.006, vec3(0.191, 0.124, 0.013), CHROME);
        self.part(p, vec3(0.179, 0.111, 0.008), INK);
        let q = p + vec3(0., -0.015, 0.006);
        self.legend(
            q + Y * 0.043,
            if side < 0. { "PORT" } else { "STBD" },
            0.016,
            IVORY,
        );
        self.stroke(q - X * 0.074, q + X * 0.074, 0.004, CHROME);
        for k in -5i32..=5 {
            let x = q + X * k as f32 * 0.0146;
            self.stroke(
                x - Y * 0.018,
                x + Y * 0.016,
                if k == 0 { 0.005 } else { 0.002 },
                if k < 0 { VERMILION } else { IVORY },
            );
        }
        let arm = q + Z * 0.002 + X * 0.074 * (run.asinh() / 16_f32.asinh()).clamp(-1., 1.);
        self.stroke(arm - Y * 0.023, arm + Y * 0.022, 0.009, AMBER);
    }

    fn trim_scale(&mut self, p: Vec3, trim: f32) {
        self.part(p - Z * 0.006, vec3(0.187, 0.089, 0.012), INK);
        self.legend(p + vec3(0., 0.023, 0.002), "TRIM", 0.014, IVORY);
        for k in -4i32..=4 {
            let v = p + vec3(k as f32 * 0.018, -0.012, 0.002);
            self.stroke(
                v - Y * 0.014,
                v + Y * 0.012,
                if k == 0 { 0.005 } else { 0.002 },
                IVORY,
            );
        }
        let v = p + vec3(trim * 0.48, -0.012, 0.005);
        self.part(v, vec3(0.009, 0.042, 0.005), VERMILION);
    }

    fn fittings(&mut self, cab: Cab, i: Instruments) {
        if cab == Cab::Plane {
            self.trim_scale(vec3(-0.47, -0.246, -0.714), i.trim);
            let p = vec3(0.47, -0.243, -0.714);
            self.dial(p, i.ground_speed * 1.944, 160, 0);
            self.legend(p + vec3(0., -0.037, 0.001), "GS KT", 0.009, IVORY);
            return;
        }
        for s in [-1., 1.] {
            if cab == Cab::Cat {
                self.belt(vec3(s * 0.48, -0.243, -0.712), s, i);
            } else {
                let vent = vec3(s * 0.536, -0.25, -0.714);
                self.part(vent, vec3(0.081, 0.103, 0.009), INK);
                for k in -2..=2 {
                    self.part(
                        vent + vec3(0., k as f32 * 0.018, 0.006),
                        vec3(0.073, 0.006, 0.006),
                        CHROME,
                    );
                }
            }
            let grip = vec3(s * 0.476, -0.365, -0.664);
            for t in [-1., 1.] {
                let end = grip + X * t * 0.086;
                self.rod(end, end - Z * 0.07, 0.009, CHROME);
                self.disc(end - Z * 0.062, 0.019, BAKELITE);
            }
            self.rod(grip - X * 0.092, grip + X * 0.092, 0.009, CHROME);
            self.rod(
                grip - X * 0.068,
                grip + X * 0.068,
                0.014,
                if cab == Cab::Rover { IVORY } else { INK },
            );
        }
    }

    // Open chin windows leave only a small instrument pedestal. Give
    // ground speed the centre below the horizon for the last few feet.
    fn pedestal(&mut self, i: Instruments) {
        self.part(
            vec3(0., -0.714, -0.804),
            vec3(0.274, 0.716, 0.157),
            BAKELITE,
        );
        self.part(vec3(0., -0.288, -0.822), vec3(0.488, 0.344, 0.194), INK);
        self.part(
            vec3(0., -0.288, -0.724),
            vec3(0.463, 0.326, 0.018),
            BAKELITE,
        );
        self.part(vec3(0., -0.119, -0.796), vec3(0.493, 0.022, 0.262), INK);
        self.rod(
            vec3(0.21, -0.16, -0.785),
            COMPASS + vec3(0., -0.08, -0.066),
            0.019,
            CHROME,
        );
        let q = vec3(0., -0.212, -0.706);
        self.horizon(q, i);
        for (dx, dy, v, full, zero, label) in [
            (-1., 0., i.speed * 1.944, 120, 0, "AIR KT"),
            (1., 0., i.vertical, 40, 20, "M/S"),
            (-1., -1., i.throttle * 100., 100, 0, "COL"),
            (0., -1., i.ground_speed * 1.944, 80, 0, "GS KT"),
            (1., -1., i.altitude * 0.01, 60, 0, "HM"),
        ] {
            let p = q + vec3(dx * 0.146, dy * 0.15, 0.);
            self.dial(p, v, full, zero);
            self.legend(p + vec3(0., -0.037, 0.001), label, 0.009, IVORY);
        }
        self.trim_scale(vec3(0., -0.524, -0.714), i.trim);
    }

    fn panel(&mut self, cab: Cab, i: Instruments, paint: Paint) {
        if cab == Cab::Heli {
            self.pedestal(i);
            return;
        }
        let width = 1.26;
        self.part(vec3(0., -0.46, -0.82), vec3(width, 0.62, 0.18), paint);
        self.part(
            vec3(0., -0.15, -0.787),
            vec3(width + 0.024, 0.026, 0.235),
            BAKELITE,
        );
        self.part(vec3(0., -0.154, -0.668), vec3(width, 0.004, 0.004), CHROME);
        self.fittings(cab, i);
        let fascia = match cab {
            Cab::Rover => WALNUT,
            Cab::Cat => [0.074, 0.079, 0.083],
            _ => BAKELITE,
        };
        self.panelled(
            vec3(0., -0.245, -0.728),
            vec3(width - 0.018, 0.16, 0.01),
            fascia,
            cab.trim(),
        );
        for y in [-0.168, -0.322] {
            self.part(
                vec3(0., y, -0.721),
                vec3(width - 0.018, 0.005, 0.004),
                CHROME,
            );
            for k in -4..=4 {
                let x = k as f32 * (width - 0.045) / 8.;
                self.disc(vec3(x, y, -0.718), 0.005, BRASS);
            }
        }
        let q = vec3(0., -0.243, -0.716);
        if cab == Cab::Rover {
            self.ribbon(q, i);
        } else {
            self.dial(q - X * 0.284, i.rpm * 0.01, 40, 0);
            if cab == Cab::Cat && i.slip > 1. {
                self.disc(q + vec3(-0.365, 0., 0.003), 0.008, AMBER);
            }
            let (value, full, unit) = if cab == Cab::Cat {
                (i.speed.abs() * 3.6, 60, "KM/H")
            } else {
                (i.speed * 1.944, 160, "AIR KT")
            };
            self.dial(q - X * 0.142, value, full, 0);
            self.horizon(q, i);
            self.dial(q + X * 0.142, i.altitude * 0.01, 60, 0);
            // Zero at twelve. Leave room for a full-power zoom climb.
            let range = if cab == Cab::Plane { 40 } else { 20 };
            self.dial(q + X * 0.284, i.vertical, 2 * range, range);
            for (x, text) in [
                (-0.284, "RPM"),
                (-0.142, unit),
                (0.142, "HM"),
                (0.284, "M/S"),
            ] {
                self.legend(q + vec3(x, -0.037, 0.001), text, 0.009, IVORY);
            }
        }
        let strip = vec3(0., -0.38, -0.731);
        self.panelled(
            strip,
            vec3(0.673, 0.104, 0.006),
            if cab == Cab::Rover { WALNUT } else { BAKELITE },
            cab.trim(),
        );
        for (k, text) in [
            "IGN", "FUEL", "GEN", "HEAT", "AUX", "NAV", "FOG", "LAMP", "TEST",
        ]
        .iter()
        .enumerate()
        {
            let k = k as i32 - 4;
            self.legend(vec3(k as f32 * 0.072, -0.411, -0.724), text, 0.012, IVORY);
            let p = vec3(k as f32 * 0.072, -0.368, -0.726);
            self.disc(p, 0.019, INK);
            self.disc(p + Z * 0.002, 0.014, CHROME);
            let tip = p + vec3(0., if k % 3 == 0 { -0.018 } else { 0.018 }, 0.032);
            self.rod(p, tip, 0.005, CHROME);
            self.part(
                tip,
                Vec3::splat(0.016),
                if k < -2 { VERMILION } else { BAKELITE },
            );
        }
    }

    fn blades(&mut self, cab: Cab, phase: f32) {
        let (hub, normal, span, root, tip) = match cab {
            Cab::Plane => {
                let hub = vec3(0., -0.32, -2.1);
                self.disc(hub + Z * 0.03, 0.163, VERMILION);
                self.disc(hub + Z * 0.031, 0.144, CHROME);
                (hub, Z, bearing(phase) * 1.08, 0.052, 0.019)
            }
            Cab::Heli => {
                let hub = vec3(0., 1.196, 0.60);
                self.rod(hub - Y * 0.8, hub, 0.075, BAKELITE);
                (
                    hub,
                    -Y,
                    vec3(phase.sin(), 0., phase.cos()) * ROTOR,
                    0.135,
                    0.093,
                )
            }
            _ => return,
        };
        for s in [-1., 1.] {
            let v = span * s;
            let tangent = v.normalize().cross(normal);
            let edge = |t: f32, sign: f32| {
                hub + v * t + tangent * (sign * (root + (tip - root) * t) - 0.035 * t * t)
            };
            for (a, b, paint) in [
                (0., 0.55, BAKELITE),
                (0.55, 0.87, BAKELITE),
                (0.87, 0.9, IVORY),
                (0.9, 0.94, INK),
                (0.94, 1., BRASS),
            ] {
                self.plate(
                    [edge(a, -1.), edge(a, 1.), edge(b, 1.), edge(b, -1.)],
                    paint,
                );
            }
        }
    }

    fn canopy(&mut self, paint: Paint) {
        // The pilot sits between the bows of the canopy, not behind
        // a flat windscreen. Keep the snow visible beside both boots.
        self.part(vec3(0., -1.081, 0.), vec3(1.25, 0.061, 1.652), BAKELITE);
        self.part(vec3(0., -0.208, 0.65), vec3(1.366, 1.792, 0.093), paint);
        self.part(vec3(0., 0.598, 0.302), vec3(0.758, 0.093, 0.783), BAKELITE);
        for s in [-1., 1.] {
            let arch = [
                vec3(s * 0.473, -1.066, -0.692),
                vec3(s * 0.644, -0.61, -1.034),
                vec3(s * 0.744, -0.106, -0.932),
                vec3(s * 0.682, 0.212, -0.759),
                vec3(s * 0.487, 0.467, -0.461),
                vec3(s * 0.24, 0.603, -0.049),
            ];
            for (a, b) in arch.iter().zip(arch.iter().skip(1)) {
                self.rod(*a, *b, 0.023, paint);
                self.rod(*a - X * s * 0.028, *b - X * s * 0.028, 0.009, INK);
            }
            let sill = vec3(s * 0.644, -0.61, -1.034);
            self.rod(sill, vec3(0., -0.491, -1.295), 0.012, BAKELITE);
            self.rod(sill, vec3(s * 0.708, -0.616, 0.067), 0.026, paint);
            self.rod(
                vec3(s * 0.708, -0.616, 0.067),
                vec3(s * 0.635, -0.501, 0.63),
                0.031,
                paint,
            );
            self.rod(
                vec3(s * 0.65, -0.57, 0.368),
                vec3(s * 0.60, 0.435, 0.355),
                0.021,
                paint,
            );
            self.rod(
                vec3(s * 0.60, 0.435, 0.355),
                vec3(s * 0.24, 0.603, -0.049),
                0.026,
                paint,
            );
            self.rod(
                vec3(s * 0.69, -0.608, -0.403),
                vec3(s * 0.69, -0.608, -0.185),
                0.036,
                CHROME,
            );
            self.part(
                vec3(s * 0.251, -0.954, -0.653),
                vec3(0.192, 0.055, 0.112),
                INK,
            );
            self.rod(
                vec3(s * 0.25, -0.96, -0.653),
                vec3(s * 0.25, -1.064, -0.73),
                0.024,
                CHROME,
            );
        }
    }

    fn cowling(&mut self, paint: Paint) {
        // A dark anti-glare strip along the circular radial cowling.
        let arc = |k: i32| vec3(0., -0.842, -1.428) + bearing(k as f32 * PI / 16.) * 0.62;
        for k in -8..8 {
            let (a, b) = (arc(k), arc(k + 1));
            self.face(
                [a - Z * 0.596, a + Z * 0.596, b + Z * 0.596, b - Z * 0.596],
                if (-1..1).contains(&k) {
                    BAKELITE
                } else {
                    paint
                },
                Finish::Enamel,
            );
            self.rod(a - Z * 0.595, b - Z * 0.595, 0.018, CHROME);
            self.rod(a - Z * 0.267, b - Z * 0.267, 0.008, BAKELITE);
        }
    }

    fn frame(&mut self, cab: Cab, paint: Paint) {
        let rake = match cab {
            Cab::Cat => 0.86,
            Cab::Rover => 0.725,
            Cab::Plane => 0.59,
            Cab::Heli => return self.canopy(paint),
        };
        self.part(vec3(0., 0.369, -rake), vec3(1.31, 0.066, 0.069), paint);
        self.part(vec3(0., 0.335, -rake), vec3(1.28, 0.012, 0.07), INK);
        if cab == Cab::Cat {
            self.part(vec3(-0.117, 0.076, -0.853), vec3(0.024, 0.565, 0.045), INK);
            self.part(
                vec3(-0.117, 0.076, -0.827),
                vec3(0.009, 0.565, 0.012),
                CHROME,
            );
            let badge = vec3(0., 0.362, -rake + 0.038);
            self.part(badge, vec3(0.34, 0.047, 0.008), INK);
            self.legend(badge + Z * 0.005, "POLAR TRACK", 0.024, IVORY);
            for k in -6i32..=6 {
                if k.abs() >= 2 {
                    self.disc(badge + X * k as f32 * 0.095, 0.009, CHROME);
                }
            }
        }
        self.part(
            vec3(0., 0.408, 0.25),
            vec3(1.32, 0.045, 1. + 2. * rake),
            BAKELITE,
        );
        if cab == Cab::Plane {
            self.part(
                vec3(0., 0.512, -0.187),
                vec3(2. * SPAN, 0.136, 1.859),
                IVORY,
            );
        }
        self.part(vec3(0., -0.72, 0.16), vec3(1.33, 0.055, 1.96), BAKELITE);
        self.part(vec3(0., -0.15, 0.69), vec3(1.32, 1.14, 0.04), paint);
        for s in [-1., 1.] {
            let x = s * 0.63;
            let a = vec3(x, -0.23, -0.88);
            let b = vec3(x, 0.37, -rake);
            self.rod(a, b, 0.033, paint);
            self.rod(a - X * s * 0.037, b - X * s * 0.037, 0.009, INK);
            self.rod(a + Z * 0.048, b + Z * 0.048, 0.005, CHROME);
            self.part(vec3(x, -0.45, -0.08), vec3(0.054, 0.54, 1.56), paint);
            self.part(vec3(x, -0.185, -0.08), vec3(0.07, 0.024, 1.56), INK);
            self.part(vec3(x, 0.1, 0.31), vec3(0.05, 0.58, 0.07), paint);
            let door = vec3(s * 0.602, -0.465, -0.14);
            self.part(door, vec3(0.01, 0.445, 1.06), BAKELITE);
            for k in -2..=2 {
                self.panelled(
                    door + vec3(-s * 0.008, k as f32 * 0.071, 0.),
                    vec3(0.008, 0.062, 1.02),
                    if cab == Cab::Rover { WALNUT } else { paint },
                    cab.trim(),
                );
            }
            let latch = door + vec3(-s * 0.032, 0.17, -0.406);
            self.rod(latch, latch + X * s * 0.035, 0.022, CHROME);
            self.rod(latch, latch + Z * 0.13, 0.012, CHROME);
            if cab == Cab::Plane {
                self.rod(
                    vec3(s * 0.56, -0.17, -0.88),
                    vec3(s * 0.11, 0.37, -rake),
                    0.015,
                    BAKELITE,
                );
                self.rod(
                    vec3(x, -0.35, -0.31),
                    vec3(s * 2.75, 0.45, -0.36),
                    0.041,
                    paint,
                );
                self.part(
                    vec3(6.58 * s, 0.43, -0.187),
                    vec3(0.55, 0.023, 1.86),
                    VERMILION,
                );
            } else if cab == Cab::Rover {
                // Paired quarterlights, and a single sweep on the driver's side.
                self.rod(a - X * s * 0.114, b - X * s * 0.064, 0.011, BAKELITE);
                let post = vec3(s * 0.665, -0.339, -1.667);
                self.rod(post, post + Y * 0.29, 0.012, CHROME);
                self.rod(post + Y * 0.245, post + Y * 0.303, 0.019, VERMILION);
                self.part(
                    vec3(s * 0.667, -0.397, -1.422),
                    vec3(0.355, 0.113, 0.631),
                    paint,
                );
                if s < 0. {
                    self.part(
                        vec3(-0.325, 0.294, -rake + 0.061),
                        vec3(0.495, 0.113, 0.03),
                        WALNUT,
                    );
                    self.part(
                        vec3(-0.325, 0.301, -rake + 0.079),
                        vec3(0.475, 0.084, 0.012),
                        BAKELITE,
                    );
                    self.rod(
                        vec3(-0.475, 0.359, -rake),
                        vec3(-0.475, 0.342, -rake + 0.073),
                        0.011,
                        BRASS,
                    );
                    self.rod(
                        vec3(-0.34, -0.148, -0.89),
                        vec3(-0.142, -0.103, -0.89),
                        0.006,
                        CHROME,
                    );
                    self.rod(
                        vec3(-0.446, -0.078, -0.89),
                        vec3(0.162, -0.128, -0.89),
                        0.007,
                        INK,
                    );
                }
            } else {
                // Parked wipers.
                self.rod(
                    vec3(s * 0.53, -0.15, -0.89),
                    vec3(s * 0.31, -0.091, -0.89),
                    0.006,
                    BAKELITE,
                );
                self.rod(
                    vec3(s * 0.08, -0.117, -0.89),
                    vec3(s * 0.54, -0.065, -0.89),
                    0.007,
                    INK,
                );
            }
        }
        if cab == Cab::Plane {
            self.cowling(paint);
        } else {
            self.part(vec3(0., -0.396, -1.45), vec3(1.061, 0.38, 1.11), paint);
            for s in [-1., 1.] {
                let x = s * 0.387;
                self.part(vec3(x, -0.205, -1.45), vec3(0.023, 0.016, 1.11), BAKELITE);
                self.part(vec3(x, -0.191, -1.848), vec3(0.052, 0.017, 0.082), CHROME);
            }
        }
    }

    fn controls(&mut self, cab: Cab, i: Instruments) {
        if cab == Cab::Heli {
            for (base, p) in [
                (
                    vec3(0., -0.73, -0.4),
                    vec3(0.105 + i.steer * 0.09, -0.37, -0.44 + i.pull * 0.1),
                ),
                (
                    vec3(-0.325, -0.64, 0.14),
                    vec3(-0.325, -0.52 + i.throttle * 0.15, -0.30),
                ),
            ] {
                self.rod(base, p, 0.016, CHROME);
                self.rod(p - (p - base).normalize() * 0.09, p + Y * 0.044, 0.024, INK);
                self.part(p + Y * 0.062, vec3(0.024, 0.015, 0.024), VERMILION);
            }
            return;
        }
        let cat = matches!(cab, Cab::Cat | Cab::Rover);
        let p = if cat {
            vec3(0., -0.37, -0.46)
        } else {
            vec3(0., -0.36, -0.48 + i.pull * 0.10)
        };
        let turn = Mat3::from_rotation_z(-i.steer * if cat { 0.88 } else { 0.60 });
        self.rod(p, vec3(0., -0.43, -0.74), 0.031, BAKELITE);
        if cat {
            let rim = |k| p + turn * bearing(k as f32 * TAU / 40.) * 0.185;
            for k in 0..40 {
                if cab == Cab::Rover {
                    self.rod(
                        rim(k),
                        rim(k + 1),
                        0.011,
                        if k % 10 == 0 { BRASS } else { IVORY },
                    );
                    let horn = |j| p + (rim(j) - p) * 0.75 + Z * 0.015;
                    self.rod(horn(k), horn(k + 1), 0.003, CHROME);
                } else {
                    self.rod(rim(k), rim(k + 1), 0.014, INK);
                }
            }
            for k in [10, 20, 30] {
                self.rod(p, rim(k), 0.012, CHROME);
            }
        } else {
            for s in [-1., 1.] {
                let elbow = p + turn * vec3(s * 0.18, -0.074, 0.);
                self.rod(p, elbow, 0.016, CHROME);
                self.rod(elbow, elbow + turn * Y * 0.146, 0.021, INK);
                self.rod(
                    elbow + turn * Y * 0.146,
                    elbow + turn * Y * 0.156,
                    0.012,
                    VERMILION,
                );
            }
        }
        self.part(p, vec3(0.085, 0.075, 0.064), BAKELITE);
        self.disc(p + Z * 0.033, 0.03, CHROME);
        self.disc(p + Z * 0.034, 0.023, INK);
        self.stroke(
            p + Z * 0.035,
            p + Z * 0.035 + turn * Y * 0.022,
            0.005,
            BRASS,
        );
    }
}

pub fn faces(out: &mut Vec<ThingVertex>, cab: Cab, i: Instruments, phase: f32) {
    let axes = Mat3::from_rotation_y(-i.yaw)
        * Mat3::from_rotation_x(i.pitch)
        * Mat3::from_rotation_z(-i.roll);
    let mut shop = Shop {
        out,
        axes,
        origin: Vec3::ZERO,
    };
    let paint = match cab {
        Cab::Rover => [0.174, 0.226, 0.117],
        Cab::Cat => [0.611, 0.095, 0.023],
        Cab::Plane => [0.041, 0.131, 0.145],
        Cab::Heli => [0.507, 0.046, 0.014],
    };
    shop.blades(cab, phase);
    shop.frame(cab, paint);
    shop.panel(cab, i, paint);
    shop.compass(i);
    shop.controls(cab, i);
    if cab != Cab::Heli {
        let rake = match cab {
            Cab::Cat => 0.009,
            Cab::Rover => 0.064,
            _ => 0.121,
        };
        shop.pane(
            vec3(0., 0.082, -0.88 + rake),
            X * 0.625,
            vec3(0., 0.26, rake),
            Finish::Pane,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nose_up_shows_more_sky_on_the_attitude_indicator() {
        let ground = |pitch| {
            let mut out = Vec::new();
            Shop {
                out: &mut out,
                origin: Vec3::ZERO,
                axes: Mat3::IDENTITY,
            }
            .horizon(
                Vec3::ZERO,
                Instruments {
                    pitch,
                    ..Default::default()
                },
            );
            out.iter()
                .filter(|v| v.color == [0.45, 0.19, 0.065])
                .map(|v| v.pos[1])
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert!(ground(0.3) < ground(0.) && ground(0.) < ground(-0.3));
    }

    #[test]
    fn compass_tracks_grid_north_and_relative_beacon_independently() {
        for yaw in [0., PI * 0.5, -2.1, TAU + 0.8] {
            for home in [None, Some(0.), Some(PI * 0.5), Some(-2.4)] {
                let mut out = Vec::new();
                Shop {
                    out: &mut out,
                    axes: Mat3::IDENTITY,
                    origin: Vec3::ZERO,
                }
                .compass(Instruments {
                    yaw,
                    home,
                    ..Default::default()
                });
                // The red markings straddle grid north; the outermost amber
                // point is the arrow tip. Inspect these in the plane of the dial.
                let marks = |paint| {
                    out.iter()
                        .filter(move |v| v.color == paint)
                        .map(|v| (Vec3::from(v.pos) - COMPASS).with_z(0.))
                };
                // The upright N spans a wider angle than the tick. Read the
                // outer tip of the tick, where the pilot lines up the index.
                let north = marks(VERMILION)
                    .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
                    .unwrap();
                assert!(north.normalize().dot(bearing(-yaw)) > 0.999);
                let tip =
                    marks(AMBER).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
                assert_eq!(tip.is_some(), home.is_some());
                if let Some(angle) = home {
                    assert!(tip.unwrap().normalize().dot(bearing(angle)) > 0.999);
                }
            }
        }
    }

    #[test]
    fn cockpit_turns_with_driver() {
        for cab in [Cab::Cat, Cab::Rover, Cab::Plane, Cab::Heli] {
            let i = Instruments {
                pitch: 0.68,
                roll: -0.56,
                steer: 1.,
                pull: 1.,
                ..Default::default()
            };
            let mut a = Vec::new();
            let mut b = Vec::new();
            faces(&mut a, cab, i, 0.71);
            faces(&mut b, cab, Instruments { yaw: 1., ..i }, 0.71);
            assert!(!a.is_empty());
            assert_eq!(a.len(), b.len());
            let center = Mat3::from_rotation_x(i.pitch) * Mat3::from_rotation_z(-i.roll) * COMPASS;
            for (v, w) in a.iter().zip(&b) {
                assert!(Vec3::from(v.normal).is_normalized());
                let pos = Vec3::from(v.pos);
                let turned = Mat3::from_rotation_y(1.) * Vec3::from(w.pos);
                // Only the compass card can move relative to the dashboard.
                assert!(
                    pos.distance(turned) < 1e-5
                        || (pos.distance(center) < 0.066 && turned.distance(center) < 0.066)
                );
            }
        }
    }
}
