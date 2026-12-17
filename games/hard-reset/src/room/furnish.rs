//! Furniture. Free functions return parts in local space (front on -Z,
//! origin on the floor); `Site` methods place things that need props.
use super::*;

fn legs(x: f32, z: f32, h: f32, s: Skin) -> impl Iterator<Item = Block> {
    [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .map(move |(i, j)| {
            part(
                vec3(i * x - 0.025, 0.0, j * z - 0.025),
                vec3(i * x + 0.025, h, j * z + 0.025),
                s,
            )
        })
}

pub(super) fn table(w: f32, d: f32, h: f32, s: Skin) -> Vec<Block> {
    let mut v = vec![part(
        vec3(-w * 0.5, h - 0.04, -d * 0.5),
        vec3(w * 0.5, h, d * 0.5),
        s,
    )];
    v.extend(legs(
        w * 0.5 - 0.06,
        d * 0.5 - 0.06,
        h - 0.04,
        shade(s, 0.7),
    ));
    v
}

pub(super) fn chair(s: Skin) -> Vec<Block> {
    let mut v = vec![
        part(vec3(-0.22, 0.43, -0.22), vec3(0.22, 0.47, 0.22), s),
        part(vec3(-0.22, 0.47, 0.18), vec3(0.22, 0.9, 0.22), s),
    ];
    v.extend(legs(0.19, 0.19, 0.43, IRON));
    v
}

/// Sofa or, when narrow, an armchair.
pub(super) fn sofa(w: f32, s: Skin) -> Vec<Block> {
    let x = w * 0.5;
    let soft = shade(s, 1.18);
    vec![
        part(vec3(-x, 0.0, -0.45), vec3(x, 0.4, 0.45), s),
        part(vec3(-x, 0.4, 0.2), vec3(x, 0.84, 0.45), s),
        part(vec3(-x, 0.4, -0.45), vec3(-x + 0.16, 0.62, 0.2), s),
        part(vec3(x - 0.16, 0.4, -0.45), vec3(x, 0.62, 0.2), s),
        ghost(vec3(-x + 0.19, 0.4, -0.43), vec3(-0.02, 0.48, 0.18), soft),
        ghost(vec3(0.02, 0.4, -0.43), vec3(x - 0.19, 0.48, 0.18), soft),
        ghost(vec3(-x + 0.19, 0.48, 0.1), vec3(x - 0.19, 0.78, 0.2), soft),
    ]
}

/// Double bed, head on +Z.
pub(super) fn bed(frame: Skin, cover: Skin) -> Vec<Block> {
    let linen = Skin(Mat::Fabric, 0xe9e4d8);
    vec![
        part(vec3(-0.82, 0.0, -1.03), vec3(0.82, 0.28, 1.03), frame),
        part(vec3(-0.78, 0.28, -1.0), vec3(0.78, 0.5, 0.97), linen),
        part(vec3(-0.82, 0.0, 0.97), vec3(0.82, 1.0, 1.03), frame),
        ghost(vec3(-0.8, 0.5, -1.01), vec3(0.8, 0.56, 0.35), cover),
        ghost(vec3(-0.7, 0.5, 0.45), vec3(-0.08, 0.62, 0.9), linen),
        ghost(vec3(0.08, 0.5, 0.45), vec3(0.7, 0.62, 0.9), linen),
    ]
}

/// Top face of board `k` of an `n`-bay shelf `h` tall; board 0 is the plinth.
pub(super) fn rest(h: f32, n: u32, k: u32) -> f32 {
    0.08 + (h - 0.08) * k as f32 / n as f32
}

/// Open-fronted carcass: sides, back and `n + 1` boards.
pub(super) fn shelf(w: f32, h: f32, d: f32, n: u32, s: Skin) -> Vec<Block> {
    let (x, z) = (w * 0.5, d * 0.5);
    let mut v = vec![
        part(vec3(-x, 0.0, -z), vec3(-x + 0.03, h, z), s),
        part(vec3(x - 0.03, 0.0, -z), vec3(x, h, z), s),
        part(vec3(-x, 0.0, z - 0.02), vec3(x, h, z), shade(s, 0.85)),
    ];
    v.extend((0..=n).map(|k| {
        let y = rest(h, n, k);
        part(
            vec3(-x + 0.03, y - 0.03, -z),
            vec3(x - 0.03, y, z - 0.02),
            s,
        )
    }));
    v
}

pub(super) fn plant(h: f32) -> Vec<Block> {
    let leaf = Skin(Mat::Foliage, 0x3f7a45);
    vec![
        part(
            vec3(-0.17, 0.0, -0.17),
            vec3(0.17, 0.32, 0.17),
            Skin(Mat::Stone, 0xb5674a),
        ),
        ghost(vec3(-0.02, 0.32, -0.02), vec3(0.02, h * 0.6, 0.02), WALNUT),
        ghost(vec3(-0.3, h * 0.45, -0.26), vec3(0.24, h * 0.8, 0.3), leaf),
        ghost(
            vec3(-0.2, h * 0.7, -0.22),
            vec3(0.3, h, 0.2),
            shade(leaf, 1.25),
        ),
        ghost(
            vec3(-0.34, h * 0.36, -0.1),
            vec3(-0.06, h * 0.55, 0.34),
            shade(leaf, 0.8),
        ),
    ]
}

pub(super) fn crate_box(size: f32, s: Skin) -> Vec<Block> {
    let x = size * 0.5;
    let band = shade(s, 0.7);
    vec![
        part(vec3(-x, 0.0, -x), vec3(x, size, x), s),
        ghost(
            vec3(-x - 0.006, size * 0.14, -x - 0.006),
            vec3(x + 0.006, size * 0.24, x + 0.006),
            band,
        ),
        ghost(
            vec3(-x - 0.006, size * 0.76, -x - 0.006),
            vec3(x + 0.006, size * 0.86, x + 0.006),
            band,
        ),
    ]
}

pub(super) fn floor_lamp() -> Vec<Block> {
    vec![
        part(vec3(-0.15, 0.0, -0.15), vec3(0.15, 0.03, 0.15), IRON),
        part(vec3(-0.015, 0.03, -0.015), vec3(0.015, 1.4, 0.015), IRON),
        ghost(
            vec3(-0.17, 1.4, -0.17),
            vec3(0.17, 1.7, 0.17),
            Skin(Mat::Light, WARM),
        ),
    ]
}

/// A boxy city car of no particular make, nose on -Z.
pub(super) fn car(paint: Skin) -> Vec<Block> {
    let tyre = Skin(Mat::Rubber, 0x1c1d1f);
    let mut v = vec![
        part(vec3(-0.9, 0.3, -2.1), vec3(0.9, 0.86, 2.1), paint),
        part(
            vec3(-0.8, 0.86, -0.7),
            vec3(0.8, 1.4, 1.3),
            Skin(Mat::Glass, 0x2c3a40),
        ),
        part(vec3(-0.82, 1.4, -0.72), vec3(0.82, 1.46, 1.32), paint),
        ghost(vec3(-0.92, 0.3, -2.14), vec3(0.92, 0.46, 2.14), IRON),
        ghost(
            vec3(-0.8, 0.6, -2.11),
            vec3(-0.45, 0.72, -2.09),
            Skin(Mat::Light, COOL),
        ),
        ghost(
            vec3(0.45, 0.6, -2.11),
            vec3(0.8, 0.72, -2.09),
            Skin(Mat::Light, COOL),
        ),
        ghost(
            vec3(-0.8, 0.62, 2.09),
            vec3(0.8, 0.7, 2.11),
            Skin(Mat::Plastic, 0xb3261e),
        ),
    ];
    for (x, z) in [
        (-0.83_f32, -1.35_f32),
        (0.83, -1.35),
        (-0.83, 1.35),
        (0.83, 1.35),
    ] {
        v.push(part(
            vec3(x - 0.11, 0.0, z - 0.33),
            vec3(x + 0.11, 0.66, z + 0.33),
            tyre,
        ));
    }
    v
}

fn pick(i: u32) -> f32 {
    ((i.wrapping_mul(2_654_435_761) >> 8) & 0xff) as f32 / 255.0
}

impl Site {
    fn thing(&mut self, name: &str, at: Vec3, size: Vec3, s: Skin, kind: Kind) {
        let h = size * vec3(0.5, 0.0, 0.5);
        let mass = (size.x * size.y * size.z * 600.0).clamp(0.2, 60.0);
        self.prop(
            name,
            Spot { pos: at, yaw: 0.0 },
            kind,
            mass,
            vec![part(-h, h + Vec3::Y * size.y, s)],
        );
    }

    /// One loose box standing on `at`.
    pub(super) fn item(&mut self, name: &str, at: Vec3, size: Vec3, s: Skin) {
        self.thing(name, at, size, s, Kind::Loose);
    }

    /// The same, but it shatters when pulsed or thrown hard.
    pub(super) fn fragile(&mut self, name: &str, at: Vec3, size: Vec3, s: Skin) {
        self.thing(name, at, size, s, Kind::Breakable);
    }

    /// A row of `n` books starting at `at`, running along +Z or +X.
    pub(super) fn books(&mut self, at: Vec3, n: u32, along_z: bool) {
        const SPINES: [u32; 6] = [0x9c3b2e, 0x2f5d62, 0xd9b44a, 0x31394a, 0xc9c2b0, 0x6b7f4e];
        let mut run = 0.0;
        for (i, color) in (0..n).zip(SPINES.into_iter().cycle()) {
            let seed = self.next + i;
            let (t, h) = (0.035 + pick(seed) * 0.025, 0.19 + pick(seed + 7) * 0.07);
            let (step, size) = if along_z {
                (Vec3::Z, vec3(0.15, h, t))
            } else {
                (Vec3::X, vec3(t, h, 0.15))
            };
            self.item(
                "Book",
                at + step * (run + t * 0.5),
                size,
                Skin(Mat::Paper, color),
            );
            run += t + 0.006;
        }
    }

    /// Carcass with hinged doors on its front; 0 doors leaves it open.
    pub(super) fn cupboard(&mut self, at: Spot, size: Vec3, bays: u32, doors: u32, s: Skin) {
        self.fixed(at, shelf(size.x, size.y, size.z, bays, PLY));
        let (x, z, leaf) = (
            size.x * 0.5,
            -size.z * 0.5 - 0.011,
            vec3(size.x, size.y - 0.04, 0.02),
        );
        match doors {
            0 => {}
            1 => self.swing(
                "Cabinet door",
                at.sub(vec3(-x, 0.02, z), 0.0),
                -1.75,
                leaf,
                s,
            ),
            _ => {
                let half = leaf * vec3(0.5, 1.0, 1.0);
                self.swing(
                    "Cabinet door",
                    at.sub(vec3(-x, 0.02, z), 0.0),
                    -1.75,
                    half,
                    s,
                );
                self.swing("Cabinet door", at.sub(vec3(x, 0.02, z), PI), 1.75, half, s);
            }
        }
    }

    /// Open-topped drawer; `at` is the foot of its front face.
    pub(super) fn drawer(&mut self, at: Spot, size: Vec3, s: Skin) {
        let (x, h, d) = (size.x * 0.5, size.y, size.z);
        let inner = shade(PLY, 0.9);
        let parts = vec![
            part(vec3(-x, 0.0, -0.02), vec3(x, h, 0.0), s),
            part(vec3(-x + 0.01, 0.0, 0.0), vec3(x - 0.01, 0.015, d), inner),
            part(
                vec3(-x + 0.01, 0.015, 0.0),
                vec3(-x + 0.025, h * 0.8, d),
                inner,
            ),
            part(
                vec3(x - 0.025, 0.015, 0.0),
                vec3(x - 0.01, h * 0.8, d),
                inner,
            ),
            part(
                vec3(-x + 0.01, 0.015, d - 0.015),
                vec3(x - 0.01, h * 0.8, d),
                inner,
            ),
            ghost(
                vec3(-0.07, h * 0.5, -0.045),
                vec3(0.07, h * 0.5 + 0.02, -0.02),
                STEEL,
            ),
        ];
        self.prop(
            "Drawer",
            at,
            Kind::Slide(at.turn() * vec3(0.0, 0.0, -d * 0.8)),
            6.0,
            parts,
        );
    }

    pub(super) fn nightstand(&mut self, at: Spot) {
        self.fixed(at, shelf(0.45, 0.5, 0.4, 1, WALNUT));
        self.drawer(
            at.sub(vec3(0.0, 0.09, -0.2), 0.0),
            vec3(0.38, 0.37, 0.34),
            WALNUT,
        );
    }

    /// Front-loading washer with a porthole that opens.
    pub(super) fn washer(&mut self, at: Spot) {
        let body = vec![
            part(vec3(-0.3, 0.0, -0.3), vec3(0.3, 0.86, 0.3), WHITE),
            ghost(vec3(-0.19, 0.24, -0.305), vec3(0.19, 0.62, -0.3), IRON),
            ghost(vec3(-0.26, 0.74, -0.305), vec3(0.26, 0.82, -0.3), STEEL),
            ghost(
                vec3(0.12, 0.76, -0.31),
                vec3(0.2, 0.8, -0.305),
                Skin(Mat::Light, 0x7dffb0),
            ),
        ];
        self.fixed(at, body);
        self.swing(
            "Washer door",
            at.sub(vec3(-0.2, 0.23, -0.316), 0.0),
            -1.7,
            vec3(0.4, 0.4, 0.02),
            GLASS,
        );
    }

    /// Tree in a concrete planter.
    pub(super) fn tree(&mut self, x: f32, z: f32) {
        let leaf = Skin(Mat::Foliage, 0x4c8a4a);
        self.solid(
            vec3(x - 0.8, 0.0, z - 0.8),
            vec3(x + 0.8, 0.5, z + 0.8),
            CONCRETE,
        );
        self.trim(
            vec3(x - 0.7, 0.5, z - 0.7),
            vec3(x + 0.7, 0.52, z + 0.7),
            Skin(Mat::Stone, 0x4a3b2e),
        );
        self.solid(
            vec3(x - 0.11, 0.5, z - 0.11),
            vec3(x + 0.11, 3.3, z + 0.11),
            WALNUT,
        );
        self.trim(
            vec3(x - 1.5, 2.9, z - 1.3),
            vec3(x + 1.2, 4.6, z + 1.4),
            leaf,
        );
        self.trim(
            vec3(x - 0.9, 4.2, z - 1.0),
            vec3(x + 1.5, 5.6, z + 0.9),
            shade(leaf, 1.2),
        );
        self.trim(
            vec3(x - 1.9, 3.5, z - 0.4),
            vec3(x - 0.6, 4.4, z + 1.7),
            shade(leaf, 0.8),
        );
    }

    /// Rimmed pool: four walls between `a` and `b`, water to just under the rim.
    pub(super) fn basin(&mut self, a: Vec3, b: Vec3, t: f32, s: Skin) {
        self.solid(a, vec3(b.x, b.y, a.z + t), s);
        self.solid(vec3(a.x, a.y, b.z - t), b, s);
        self.solid(vec3(a.x, a.y, a.z + t), vec3(a.x + t, b.y, b.z - t), s);
        self.solid(vec3(b.x - t, a.y, a.z + t), vec3(b.x, b.y, b.z - t), s);
        self.trim(
            a + vec3(t, 0.0, t),
            b - vec3(t, 0.1, t),
            Skin(Mat::Water, 0x4f9fb0),
        );
    }
}
