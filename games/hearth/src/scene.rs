use crate::house::*;
use glam::{Affine3A, Quat, Vec3, vec3};
use gunfight_sim::{
    body::rig::{Part, Stand, pose},
    content::people::RigDef,
};

pub fn hill(x: f32, z: f32) -> f32 {
    let edge = (x.abs() - 6.).max(z.abs() - 6.).max(0.);
    let roll =
        (x * 0.115).sin() * 1.8 + (z * 0.19).cos() * 1.2 + (x * 0.37 + z * 0.24).sin() * 0.42;
    let pad = ((x - 9.).abs().max(z.abs()) - 3.5).clamp(0., 1.);
    -0.02
        + pad * ((edge / 10.).min(1.)) * (roll - z * 0.145)
        + ((edge - 38.).max(0.))
            * (0.23
                + 0.16 * (x * 0.09 + z * 0.06).sin()
                + 0.09 * (z * 0.13).cos()
                + 0.034 * (x * 0.42 + z * 0.18).sin())
}
#[derive(Default)]
pub struct Mesh(pub Vec<[f32; 4]>);
impl Mesh {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, colour: u32) {
        for p in [a, b, c] {
            self.0.push([p.x, p.y, p.z, colour as f32]);
        }
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: u32) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }
    fn cuboid(&mut self, frame: Affine3A, c: Vec3, s: Vec3, col: u32) {
        let c = frame.transform_point3(c);
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| frame.transform_vector3(v * s * 0.5));
        for (u, v, n) in [(x, y, z), (y, z, x), (z, x, y)] {
            for face in [c + n, c - n] {
                self.quad(face - u - v, face + u - v, face + u + v, face - u + v, col);
            }
        }
    }
    pub fn block(&mut self, c: Vec3, s: Vec3, col: u32) {
        self.cuboid(Affine3A::IDENTITY, c, s, col);
    }
    fn fir(&mut self, c: Vec3, h: f32) {
        self.block(c + Vec3::Y * h * 0.36, vec3(0.22, h * 0.78, 0.22), 0x432e27);
        for j in 0..8 {
            let y = j as f32 * 0.096;
            let r = h * 0.21 * (1. - y);
            let peak = c + Vec3::Y * h * (0.43 + y * 0.78);
            let point = |i: i32| {
                let a = i as f32 * std::f32::consts::TAU / 16. + j as f32 * 1.7;
                let k = (i % 2) as f32;
                c + vec3(
                    r * a.sin() * (1. - k * 0.36),
                    h * (0.13 + y + k * 0.05),
                    r * a.cos() * (1. - k * 0.36),
                )
            };
            for i in 0..16 {
                self.tri(peak, point(i), point(i + 1), 0x193934 + j * 0x030502);
            }
        }
    }
    pub fn land() -> Self {
        let mut m = Self::default();
        m.block(Vec3::ZERO, Vec3::splat(600.), 0);
        let coord = |i: i32| {
            let t = i as f32;
            t.signum() * (t.abs().min(16.) + (t.abs() - 16.).max(0.) * 2.)
        };
        for i in -96..96 {
            for j in -96..96 {
                let (x, z) = (coord(i), coord(j));
                if (-4. ..4.).contains(&x) && (-3. ..3.).contains(&z) {
                    continue;
                }
                let p = |a, b| {
                    let (x, z) = (coord(a), coord(b));
                    vec3(x, hill(x, z), z)
                };
                m.quad(p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1), 0x647045);
            }
        }
        let mut seed = 17u32;
        let mut rand = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.
        };
        for _ in 0..520 {
            let x = rand() * 150. - 75.;
            let z = rand() * 120. - 78.;
            if x.abs() < 14. && z.abs() < 19. || x.abs() < 3. || (x - 11.).abs() < 4. {
                continue;
            }
            m.fir(vec3(x, hill(x, z) - 0.4, z), 4. + rand() * 12.);
        }
        for _ in 0..6500 {
            let x = rand() * 46. - 23.;
            let z = rand() * 36. - 12.;
            if (-5. ..13.).contains(&x) && z.abs() < 4. || x.abs() < 1.55 || (x - 11.).abs() < 2. {
                continue;
            }
            let a = vec3(x, hill(x, z) - 0.06, z);
            let l = 0.14 + rand() * 0.31;
            for v in [Vec3::X, Vec3::Z] {
                m.tri(
                    a - v * 0.042,
                    a + v * 0.042,
                    a + vec3(0.09, l, 0.02),
                    if l > 0.28 { 0x989349 } else { 0x526538 },
                );
            }
        }
        // Clay courses overlap toward the ridge; exposed rafter tails carry the eaves.
        for sign in [-1., 1.] {
            let frame = Affine3A::from_rotation_translation(
                Quat::from_rotation_x(sign * 0.70),
                vec3(0., 8.57, 0.),
            );
            for i in 0..17 {
                let v = i as f32 * 0.27;
                for j in -16..16 {
                    let x = (j as f32 + 0.5) * 0.295;
                    m.cuboid(
                        frame,
                        vec3(x, 0.09 - v * 0.018, sign * (v + 0.15)),
                        vec3(0.294, 0.09, 0.31),
                        TILE + ((i * 13 + (j + 16) * 7) % 9) as u32 * 0x030202,
                    );
                }
            }
            for i in -6..=6 {
                m.cuboid(
                    frame,
                    vec3(i as f32 * 0.74, -0.13, sign * 2.38),
                    vec3(0.15, 0.21, 4.82),
                    OAK,
                );
            }
            m.cuboid(
                frame,
                vec3(0., -0.08, sign * 4.6),
                vec3(9.55, 0.22, 0.15),
                0x412827,
            );
        }
        m.block(vec3(0., 8.69, 0.), vec3(9.55, 0.15, 0.22), 0xa75336);
        for x in [6.3, 7.6] {
            for i in -6..=6 {
                let p = vec3(x, 0.35, i as f32 * 0.4);
                m.block(p, vec3(0.44, 0.16, 0.29), 0x355939);
                m.block(p + Vec3::Y * 0.1, vec3(0.21, 0.17, 0.23), 0x718743);
            }
        }
        for x in [-5.8, 5.8] {
            for i in 0..10 {
                let z = 4. + i as f32 * 0.85;
                let c = vec3(x, hill(x, z), z);
                m.block(c + Vec3::Y * 0.52, vec3(0.12, 1.12, 0.14), OAK);
                for y in [0.32, 0.86] {
                    m.block(c + vec3(0., y, 0.38), vec3(0.09, 0.14, 0.84), PINE);
                }
            }
        }
        m
    }
    pub fn lamp(&mut self, at: Vec3, lit: bool) {
        for y in [-0.14, 0.14] {
            self.block(at + Vec3::Y * y, vec3(0.23, 0.05, 0.23), IRON);
        }
        self.block(
            at,
            vec3(0.15, 0.26, 0.15),
            if lit { GOLD } else { 0x694b32 },
        );
        for side in [-0.098, 0.098] {
            self.block(at + Vec3::X * side, vec3(0.018, 0.28, 0.018), IRON);
        }
    }
    pub fn house(&mut self, h: &House) {
        for b in &h.blocks {
            if b.kind != Kind::Glass {
                self.block(b.centre(), b.size(), b.colour);
            }
        }
    }
    // One transparent surface per surviving pane, after the opaque draw.
    pub fn glass(&mut self, h: &House) {
        for b in h.blocks.iter().filter(|b| b.kind == Kind::Glass) {
            let z = b.centre().z;
            self.quad(
                vec3(b.lo.x, b.lo.y, z),
                vec3(b.hi.x, b.lo.y, z),
                vec3(b.hi.x, b.hi.y, z),
                vec3(b.lo.x, b.hi.y, z),
                b.colour,
            );
        }
    }
    pub fn person(&mut self, r: &RigDef, stand: &Stand, coat: bool, own: bool) {
        use Part::*;
        let rig = pose(r, stand);
        let transform = Affine3A::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let skin = 0xd99970;
        let cloth = if coat { 0x496359 } else { 0x9e4b38 };
        for part in Part::ALL {
            let frame = transform * rig.part(part);
            let mut layer = |c, s, col| self.cuboid(frame, c, s, col);
            match part {
                Head if !own => {
                    // Build the jaw, cheeks, temples and crown in successively narrower courses.
                    for (z, w, l, c) in [
                        (-0.083, 0.125, 0.17, 0xca845c),
                        (-0.05, 0.152, 0.18, skin),
                        (-0.017, 0.175, 0.184, skin),
                        (0.016, 0.167, 0.18, skin),
                        (0.049, 0.158, 0.174, skin),
                    ] {
                        layer(vec3(0., 0., z), vec3(l, w, 0.034), c);
                    }
                    layer(vec3(0.03, 0., -0.093), vec3(0.115, 0.126, 0.066), 0xbd7656);
                    layer(vec3(0.097, 0., -0.02), vec3(0.034, 0.027, 0.042), skin);
                    for sign in [-1., 1.] {
                        layer(
                            vec3(0.091, sign * 0.04, 0.01),
                            vec3(0.01, 0.022, 0.012),
                            0x312327,
                        );
                        layer(
                            vec3(0.091, sign * 0.04, 0.03),
                            vec3(0.012, 0.039, 0.009),
                            OAK,
                        );
                        layer(
                            vec3(-0.012, sign * 0.089, -0.009),
                            vec3(0.037, 0.023, 0.045),
                            skin,
                        );
                    }
                    layer(vec3(0.09, 0., -0.065), vec3(0.008, 0.052, 0.008), OAK);
                    layer(vec3(-0.073, 0., -0.044), vec3(0.073, 0.188, 0.28), 0x422321);
                    for side in [-1., 1.] {
                        layer(
                            vec3(0.029, side * 0.087, -0.06),
                            vec3(0.08, 0.031, 0.23),
                            0x582c1b,
                        );
                        layer(
                            vec3(0.092, side * 0.04, 0.011),
                            vec3(0.013, 0.016, 0.016),
                            0x242729,
                        );
                        layer(
                            vec3(0.086, side * 0.051, -0.024),
                            vec3(0.017, 0.049, 0.014),
                            0xcd7854,
                        );
                    }
                    layer(vec3(0., 0., 0.14), vec3(0.179, 0.16, 0.046), 0x923c25);
                    layer(vec3(0., 0., 0.092), vec3(0.224, 0.205, 0.084), 0xa84829);
                    layer(vec3(0., 0., 0.062), vec3(0.23, 0.21, 0.032), 0xca652e);
                }
                Head => (),
                Torso => {
                    let w = if coat { 0.46 } else { 0.38 };
                    layer(Vec3::ZERO, vec3(0.235, w - 0.07, 0.47), cloth);
                    layer(vec3(0., 0., 0.077), vec3(0.25, w, 0.225), cloth);
                    layer(vec3(0., 0., -0.18), vec3(0.26, w - 0.015, 0.14), cloth);
                    layer(vec3(0.12, 0., 0.), vec3(0.022, 0.041, 0.41), 0x343d36);
                    if !own {
                        layer(vec3(0., 0., 0.236), vec3(0.287, 0.309, 0.099), 0xc57a34);
                        layer(
                            vec3(0.143, 0.098, 0.107),
                            vec3(0.028, 0.081, 0.219),
                            0xa85727,
                        );
                    }
                    for side in [-1., 1.] {
                        layer(
                            vec3(0.137, side * 0.109, -0.085),
                            vec3(0.044, 0.13, 0.13),
                            0x384942,
                        );
                    }
                    for i in 0..5 {
                        layer(
                            vec3(0.135, 0., 0.15 - 0.08 * i as f32),
                            Vec3::splat(0.018),
                            GOLD,
                        );
                    }
                }
                Pelvis => layer(Vec3::ZERO, vec3(0.25, 0.35, 0.19), IRON),
                UpperArmL | UpperArmR | ForearmL | ForearmR => {
                    layer(Vec3::ZERO, vec3(0.125, 0.122, 0.31), cloth);
                    layer(vec3(0., 0., 0.054), vec3(0.143, 0.141, 0.191), cloth);
                    if matches!(part, ForearmL | ForearmR) {
                        layer(vec3(0., 0., -0.115), vec3(0.131, 0.128, 0.056), 0x313732);
                    }
                }
                HandL | HandR => layer(Vec3::ZERO, vec3(0.092, 0.083, 0.137), skin),
                ThighL | ThighR | ShinL | ShinR => {
                    layer(Vec3::ZERO, vec3(0.153, 0.145, 0.45), 0x34404a)
                }
                FootL | FootR => layer(Vec3::ZERO, vec3(0.27, 0.136, 0.14), 0x402924),
            }
        }
    }
    pub fn rifle(&mut self, frame: Affine3A) {
        for (x, y, z, w, h, l, c) in [
            (0., 0., 0., 0.065, 0.078, 0.38, IRON),
            (0., -0.02, 0.26, 0.054, 0.093, 0.24, OAK),
            (0., -0.024, -0.27, 0.065, 0.064, 0.26, PINE),
            (0., 0., -0.47, 0.027, 0.027, 0.3, IRON),
            (0., -0.095, -0.06, 0.048, 0.16, 0.08, IRON),
            (0., 0.046, 0., 0.045, 0.025, 0.14, 0x596068),
            (0., 0.023, -0.56, 0.012, 0.048, 0.012, IRON),
        ] {
            self.cuboid(frame, vec3(x, y, z), vec3(w, h, l), c);
        }
    }
}
