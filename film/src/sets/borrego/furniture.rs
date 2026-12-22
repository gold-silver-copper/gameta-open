//! The town's street furniture: fences, walls, power poles and wire spans, signs, mailboxes,
//! barrels and barriers, built once as standing geometry for the town renderer.

use crate::sets::borrego::look::{Mesh, Pose};
use crate::sets::borrego::mesh;
use crate::borrego_world::{Fence, Prop, Sign, Town};
use glam::{DQuat, DVec3, Mat3, Vec2, Vec3};

/// A rigid piece: where it stands in the design's frame and its look (in its own frame).
#[derive(Clone, Debug)]
struct Piece {
    pose: Pose,
    mesh: Mesh,
    /// Too thin to be worth drawing far off.
    fine: bool,
}

/// A rod drawn between two points in the design's frame, with half thickness and colour.
#[derive(Clone, Copy, Debug)]
struct Rod {
    a: DVec3,
    b: DVec3,
    radius: f32,
    colour: [u8; 4],
}

/// A prop as built: its frame in the world and what it is made of.
#[derive(Clone, Debug)]
pub struct Design {
    pub frame: Pose,
    pieces: Vec<Piece>,
    rods: Vec<Rod>,
    /// Fine meshes in the design's frame (chain-link fabric).
    skins: Vec<Mesh>,
}

fn srgb(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 255]
}

const STEEL: [u8; 4] = [168, 172, 174, 255];
const TIMBER: [u8; 4] = [112, 88, 64, 255];
const WIRE: [u8; 4] = [60, 60, 58, 255];
/// How far a rail's piece stops short of the post at each end, metres.
const RAIL_GAP: f64 = 0.2;
const POLE: [u8; 4] = [92, 72, 54, 255];
const BLOCK: [u8; 4] = [178, 166, 148, 255];
/// How far a wall sits above the ground so its skirt reaches down cleanly, metres.
const CLEAR_OF_GROUND: f64 = 0.03;

impl Design {
    /// Nothing yet, standing at `frame`.
    fn new(frame: Pose) -> Design {
        Design {
            frame,
            pieces: Vec::new(),
            rods: Vec::new(),
            skins: Vec::new(),
        }
    }

    /// Nothing at all.
    fn none() -> Design {
        Design::new(Pose {
            pos: DVec3::ZERO,
            rot: DQuat::IDENTITY,
        })
    }

    /// Appends the prop as it stands, in the world, to `out`. Fine detail (rods thinner than a
    /// centimetre, skins) only if `fine`.
    pub fn draw_standing(&self, fine: bool, out: &mut Mesh) {
        let place = |p: DVec3| self.frame.apply(p).as_vec3();
        let turn = |n: Vec3| (self.frame.rot * n.as_dvec3()).as_vec3();
        let mut add = |m: &Mesh, to_world: &dyn Fn(Vec3) -> Vec3, turn_n: &dyn Fn(Vec3) -> Vec3| {
            let base = out.positions.len() as u32;
            out.positions
                .extend(m.positions.iter().map(|p| to_world(*p)));
            out.normals.extend(m.normals.iter().map(|n| turn_n(*n)));
            out.colours.extend(&m.colours);
            out.tris.extend(m.tris.iter().map(|t| t.map(|i| i + base)));
        };
        for piece in self.pieces.iter().filter(|p| fine || !p.fine) {
            let pose = Pose {
                pos: self.frame.apply(piece.pose.pos),
                rot: self.frame.rot * piece.pose.rot,
            };
            add(&piece.mesh, &|p| pose.apply(p.as_dvec3()).as_vec3(), &|n| {
                (pose.rot * n.as_dvec3()).as_vec3()
            });
        }
        if fine {
            for skin in &self.skins {
                add(skin, &|p| place(p.as_dvec3()), &turn);
            }
        }
        for rod in &self.rods {
            if fine || rod.radius >= 0.01 {
                mesh::rod(out, place(rod.a), place(rod.b), rod.radius, rod.colour);
            }
        }
    }
}

/// The frame of a prop standing at `at` with its x along `x` on the ground.
fn frame(at: Vec3, x: Vec2) -> Pose {
    let x = x.normalize_or(Vec2::X);
    Pose {
        pos: at.as_dvec3(),
        // Turning about y by a carries x to (cos a, -sin a) on the ground (x, z).
        rot: DQuat::from_rotation_y(f64::from((-x.y).atan2(x.x))),
    }
}

/// A point of `p` in `frame`'s own coordinates.
fn local(frame: &Pose, p: Vec3) -> DVec3 {
    frame.rot.inverse() * (p.as_dvec3() - frame.pos)
}

/// An upright piece standing on the ground at `foot`, its look `mesh` given with the foot at the
/// origin.
fn post(foot: DVec3, height: f64, yaw: DQuat, mut mesh: Mesh) -> Piece {
    let half = height * 0.5;
    for p in &mut mesh.positions {
        p.y -= half as f32;
    }
    Piece {
        pose: Pose {
            pos: foot + DVec3::Y * half,
            rot: yaw,
        },
        mesh,
        fine: false,
    }
}

/// Every prop's design, in the town's order.
pub fn designs(town: &Town) -> Vec<Design> {
    town.props()
        .iter()
        .enumerate()
        .map(|(i, p)| design(p, i))
        .collect()
}

/// Every wire span's design.
pub fn span_designs(town: &Town) -> Vec<Design> {
    town.spans()
        .iter()
        .filter_map(|&(a, b)| {
            let (pa, pb) = (town.props().get(a)?, town.props().get(b)?);
            Some(span(pa, pb))
        })
        .collect()
}

/// The design of `prop`, given its index for anything rolled per prop (colours).
fn design(prop: &Prop, index: usize) -> Design {
    let roll = seed::unit(seed::mix(0x960b, index as u64));
    match prop {
        Prop::Fence { kind, posts, tied } => fence(*kind, posts, *tied),
        Prop::Wall { joints, height } => wall(joints, *height),
        Prop::Pole { at, height, arm } => pole(*at, *height, *arm, roll),
        Prop::Sign { at, facing, kind } => sign(*at, *facing, *kind),
        Prop::Mailbox { at, facing } => mailbox(*at, *facing),
        Prop::Barrel { at } => barrel(*at, roll),
        Prop::Barrier { at, facing } => barrier(*at, *facing, index),
    }
}

fn fence(kind: Fence, posts: &[Vec3], tied: bool) -> Design {
    let (Some(first), Some(last)) = (posts.first(), posts.last()) else {
        return Design::none();
    };
    let f = frame(*first, Vec2::new(last.x - first.x, last.z - first.z));
    let mut d = Design::new(f);
    let (height, rails, look): (f64, &[f64], (f32, [u8; 4])) = match kind {
        Fence::Chain => (1.5, &[1.45], (0.022, STEEL)),
        Fence::Wood => (1.25, &[1.1, 0.7, 0.3], (0.035, srgb(132, 104, 76))),
        Fence::Wire => (1.2, &[1.05, 0.8, 0.55, 0.3], (0.004, WIRE)),
    };
    // A tied run's first point is the post of the run before: none of its own there.
    let own = usize::from(tied);
    for p in posts.iter().skip(own) {
        let foot_at = local(&f, *p);
        let mut m = Mesh::default();
        match kind {
            Fence::Chain => {
                mesh::prism(
                    &mut m,
                    Vec3::ZERO,
                    (0.0, height as f32),
                    (0.03, 0.03),
                    6,
                    STEEL,
                );
                mesh::prism(
                    &mut m,
                    Vec3::Y * height as f32,
                    (0.0, 0.04),
                    (0.04, 0.02),
                    6,
                    STEEL,
                );
            }
            Fence::Wood => mesh::cuboid(
                &mut m,
                Vec3::Y * (height as f32 * 0.5),
                Vec3::new(0.045, height as f32 * 0.5, 0.045),
                Mat3::IDENTITY,
                TIMBER,
            ),
            Fence::Wire => mesh::cuboid(
                &mut m,
                Vec3::Y * (height as f32 * 0.5),
                Vec3::new(0.02, height as f32 * 0.5, 0.012),
                Mat3::IDENTITY,
                srgb(70, 88, 70),
            ),
        }
        d.pieces.push(post(foot_at, height, DQuat::IDENTITY, m));
    }
    for pair in posts.windows(2) {
        let &[pa, pb] = pair else { continue };
        let (a, b) = (local(&f, pa), local(&f, pb));
        for &h in rails {
            let across = b - a;
            let length = across.length();
            let half = (length * 0.5 - RAIL_GAP).max(0.05);
            let (r, colour) = look;
            let mut m = Mesh::default();
            let end = Vec3::Y * half as f32;
            mesh::rod(&mut m, -end, end, r, colour);
            let pose = Pose {
                pos: (a + b) * 0.5 + DVec3::Y * h,
                rot: DQuat::from_rotation_arc(DVec3::Y, across.normalize_or(DVec3::X)),
            };
            d.pieces.push(Piece {
                pose,
                mesh: m,
                fine: r < 0.01,
            });
            for (at, side) in [(a, -1.0), (b, 1.0)] {
                d.rods.push(Rod {
                    a: at + DVec3::Y * h,
                    b: pose.apply(DVec3::Y * (side * half)),
                    radius: r,
                    colour,
                });
            }
        }
        if kind == Fence::Chain {
            d.skins.push(chain_link(a, b, height as f32 - 0.08));
        }
    }
    d
}

/// Chain-link fabric from post `a` to post `b` (in a fence's frame), `height` tall: thin
/// diamond strands both ways, standing a little off the posts' line.
fn chain_link(a: DVec3, b: DVec3, height: f32) -> Mesh {
    let mut m = Mesh::default();
    let (a, b) = (a.as_vec3(), b.as_vec3());
    let along = b - a;
    let length = along.length();
    if length < 0.1 {
        return m;
    }
    let x = along / length;
    let normal = x.cross(Vec3::Y).normalize_or(Vec3::Z);
    let off = normal * 0.035;
    let pitch = 0.22;
    let width = 0.012;
    let colour = srgb(150, 156, 158);
    let point = |s: f32, y: f32| a + x * s + Vec3::Y * y + off;
    let count = ((length + height) / pitch).ceil() as i32;
    for dir in [1.0f32, -1.0] {
        for k in 0..count {
            // Strand from the bottom at s0 rising at 45 degrees, clipped to the bay.
            let s0 = if dir > 0.0 {
                k as f32 * pitch - height
            } else {
                k as f32 * pitch
            };
            let (mut t0, mut t1) = (0.0f32, height);
            // s = s0 + dir * t must stay within 0..length.
            let lo = if dir > 0.0 { -s0 } else { s0 - length };
            let hi = if dir > 0.0 { length - s0 } else { s0 };
            t0 = t0.max(lo);
            t1 = t1.min(hi);
            if t1 - t0 < 0.05 {
                continue;
            }
            let p0 = point(s0 + dir * t0, t0 + 0.04);
            let p1 = point(s0 + dir * t1, t1 + 0.04);
            let w = x * (width * 0.7);
            mesh::face(&mut m, [p0 - w, p0 + w, p1 + w, p1 - w], colour);
        }
    }
    m
}

fn wall(joints: &[Vec3], height: f32) -> Design {
    let (Some(first), Some(last)) = (joints.first(), joints.last()) else {
        return Design::none();
    };
    let f = frame(*first, Vec2::new(last.x - first.x, last.z - first.z));
    let mut d = Design::new(f);
    let thick = 0.2;
    for pair in joints.windows(2) {
        let &[pa, pb] = pair else { continue };
        let (a, b) = (local(&f, pa), local(&f, pb));
        let length = a.distance(b);
        let base = a.y.max(b.y) + CLEAR_OF_GROUND;
        let skirt = (a.y - b.y).abs() as f32 + CLEAR_OF_GROUND as f32;
        let centre = DVec3::new(
            (a.x + b.x) * 0.5,
            base + f64::from(height) * 0.5,
            (a.z + b.z) * 0.5,
        );
        let x = (b - a).with_y(0.0).normalize_or(DVec3::X);
        let rot = DQuat::from_rotation_arc(DVec3::X, x);
        let half = Vec3::new(length as f32 * 0.5 - 0.005, height * 0.5, thick * 0.5);
        let mut m = Mesh::default();
        mesh::cuboid(&mut m, Vec3::ZERO, half, Mat3::IDENTITY, BLOCK);
        mesh::cuboid(
            &mut m,
            Vec3::Y * -(half.y + skirt * 0.5),
            Vec3::new(half.x, skirt * 0.5, half.z),
            Mat3::IDENTITY,
            BLOCK,
        );
        mesh::cuboid(
            &mut m,
            Vec3::Y * (half.y + 0.03),
            Vec3::new(half.x + 0.005, 0.03, half.z + 0.025),
            Mat3::IDENTITY,
            srgb(150, 140, 126),
        );
        // Courses of block, scored into the face.
        let courses = (height / 0.2).round() as i32;
        for k in 1..courses {
            let y = -half.y + k as f32 * height / courses as f32;
            for s in [-1.0f32, 1.0] {
                // Wound to face out on either side.
                let line = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| {
                    let p = Vec3::new(i * s * half.x, y + j * 0.008, s * half.z);
                    ::mesh::lift(p, Vec3::Z * s)
                });
                mesh::face(&mut m, line, srgb(140, 130, 116));
            }
        }
        d.pieces.push(Piece {
            pose: Pose { pos: centre, rot },
            mesh: m,
            fine: false,
        });
    }
    d
}

/// Where a pole's wires hang from, in the world: the two ends of its cross arm and the
/// telephone line lower down.
fn wire_points(at: Vec3, height: f32, arm: Vec2) -> [Vec3; 3] {
    let arm = Vec3::new(arm.x, 0.0, arm.y).normalize_or(Vec3::X);
    let top = at + Vec3::Y * (height - 0.55);
    [
        top + arm * 1.05,
        top - arm * 1.05,
        at + Vec3::Y * (height - 2.6),
    ]
}

fn pole(at: Vec3, height: f32, arm: Vec2, roll: f32) -> Design {
    let f = frame(at, arm);
    let mut d = Design::new(f);
    let h = height;
    let mut m = Mesh::default();
    mesh::prism(&mut m, Vec3::ZERO, (0.0, h), (0.15, 0.11), 8, POLE);
    // Cross arm with its insulators, and a brace.
    let arm_y = h - 0.55;
    mesh::cuboid(
        &mut m,
        Vec3::new(0.0, arm_y, 0.0),
        Vec3::new(1.2, 0.05, 0.05),
        Mat3::IDENTITY,
        TIMBER,
    );
    for x in [-1.05f32, 1.05] {
        mesh::prism(
            &mut m,
            Vec3::new(x, arm_y + 0.05, 0.0),
            (0.0, 0.16),
            (0.04, 0.03),
            6,
            srgb(90, 120, 110),
        );
    }
    mesh::rod(
        &mut m,
        Vec3::new(-0.6, arm_y - 0.03, 0.0),
        Vec3::new(0.0, arm_y - 0.6, 0.0),
        0.02,
        TIMBER,
    );
    mesh::cuboid(
        &mut m,
        Vec3::new(0.0, h - 2.6, 0.12),
        Vec3::new(0.05, 0.05, 0.06),
        Mat3::IDENTITY,
        srgb(70, 70, 66),
    );
    if roll < 0.3 {
        // A transformer can on its bracket.
        mesh::prism(
            &mut m,
            Vec3::new(0.0, h - 2.0, -0.38),
            (0.0, 1.0),
            (0.26, 0.26),
            10,
            srgb(120, 124, 120),
        );
    }
    d.pieces.push(post(DVec3::ZERO, f64::from(h), DQuat::IDENTITY, m));
    d
}

/// The wires between two poles, given their props: each sagging a little under its weight.
fn span(a: &Prop, b: &Prop) -> Design {
    let (
        Prop::Pole {
            at: pa,
            height: ha,
            arm: aa,
        },
        Prop::Pole {
            at: pb,
            height: hb,
            arm: ab,
        },
    ) = (a, b)
    else {
        return Design::none();
    };
    let (wa, mut wb) = (wire_points(*pa, *ha, *aa), wire_points(*pb, *hb, *ab));
    // Arms facing opposite ways would cross the wires: pair each end with its nearer one.
    if let (Some(a0), Some(b0), Some(b1)) = (wa.first(), wb.first(), wb.get(1))
        && a0.distance(*b1) < a0.distance(*b0)
    {
        wb.swap(0, 1);
    }
    let f = frame(*pa, Vec2::new(pb.x - pa.x, pb.z - pa.z));
    let mut d = Design::new(f);
    let segments = 6;
    for (k, (p, q)) in wa.iter().zip(&wb).enumerate() {
        let (p, q) = (local(&f, *p), local(&f, *q));
        let sag = 0.025 * p.distance(q);
        let radius = if k == 2 { 0.012 } else { 0.009 };
        let colour = srgb(40, 40, 40);
        let mut prev = p;
        for s in 1..segments {
            let t = s as f64 / segments as f64;
            let at = p.lerp(q, t) - DVec3::Y * (4.0 * sag * t * (1.0 - t));
            d.rods.push(Rod {
                a: prev,
                b: at,
                radius,
                colour,
            });
            prev = at;
        }
        d.rods.push(Rod {
            a: prev,
            b: q,
            radius,
            colour,
        });
    }
    d
}

fn sign(at: Vec3, facing: Vec2, kind: Sign) -> Design {
    let f = frame(at, facing.perp());
    let mut d = Design::new(f);
    // The frame's x is `facing.perp()`, so its -z is `facing`: the face looks along -z, and
    // reads along -x for someone facing it.
    let normal = Vec3::new(0.0, 0.0, -1.0);
    let (h, mut m) = (2.5f32, Mesh::default());
    mesh::prism(&mut m, Vec3::ZERO, (0.0, h), (0.03, 0.03), 6, STEEL);
    let face = Vec3::new(0.0, h - 0.4, -0.04);
    match kind {
        Sign::Stop => {
            mesh::plate(
                &mut m,
                face + Vec3::Z * 0.005,
                normal,
                0.4,
                8,
                srgb(235, 235, 230),
            );
            mesh::plate(&mut m, face, normal, 0.37, 8, srgb(176, 24, 24));
            mesh::letters(
                &mut m,
                "STOP",
                face,
                Vec3::NEG_X,
                normal,
                0.16,
                srgb(240, 240, 236),
            );
        }
        Sign::Street => {
            let top = Vec3::new(0.0, h - 0.1, 0.0);
            mesh::cuboid(
                &mut m,
                top,
                Vec3::new(0.45, 0.08, 0.01),
                Mat3::IDENTITY,
                srgb(30, 110, 60),
            );
            mesh::cuboid(
                &mut m,
                top + Vec3::Y * 0.17,
                Vec3::new(0.01, 0.08, 0.45),
                Mat3::IDENTITY,
                srgb(30, 110, 60),
            );
        }
        Sign::Speed => {
            mesh::cuboid(
                &mut m,
                face,
                Vec3::new(0.3, 0.38, 0.01),
                Mat3::IDENTITY,
                srgb(236, 236, 232),
            );
            mesh::letters(
                &mut m,
                "SPEED",
                face + Vec3::new(0.0, 0.2, -0.01),
                Vec3::NEG_X,
                normal,
                0.08,
                srgb(20, 20, 20),
            );
            mesh::letters(
                &mut m,
                "25",
                face + Vec3::new(0.0, -0.08, -0.01),
                Vec3::NEG_X,
                normal,
                0.26,
                srgb(20, 20, 20),
            );
        }
    }
    d.pieces.push(post(DVec3::ZERO, f64::from(h), DQuat::IDENTITY, m));
    d
}

fn mailbox(at: Vec3, facing: Vec2) -> Design {
    let f = frame(at, facing.perp());
    let mut d = Design::new(f);
    let h = 1.15f32;
    let mut m = Mesh::default();
    mesh::cuboid(
        &mut m,
        Vec3::Y * (h * 0.5 - 0.1),
        Vec3::new(0.045, h * 0.5 - 0.1, 0.045),
        Mat3::IDENTITY,
        TIMBER,
    );
    let body = Vec3::new(0.0, h - 0.1, -0.05);
    mesh::cuboid(
        &mut m,
        body,
        Vec3::new(0.1, 0.1, 0.25),
        Mat3::IDENTITY,
        srgb(52, 54, 58),
    );
    mesh::cuboid(
        &mut m,
        body + Vec3::new(0.11, 0.08, 0.1),
        Vec3::new(0.01, 0.07, 0.02),
        Mat3::IDENTITY,
        srgb(200, 30, 26),
    );
    d.pieces.push(post(DVec3::ZERO, f64::from(h), DQuat::IDENTITY, m));
    d
}

fn barrel(at: Vec3, roll: f32) -> Design {
    let f = frame(at, Vec2::X);
    let (r, h) = (0.29f32, 0.88f32);
    let colour = match (roll * 4.0) as u32 {
        0 => srgb(30, 70, 140),
        1 => srgb(120, 60, 34),
        2 => srgb(200, 160, 30),
        _ => srgb(70, 90, 60),
    };
    let mut m = Mesh::default();
    mesh::prism(&mut m, Vec3::Y * -h * 0.5, (0.0, h), (r, r), 12, colour);
    for y in [-0.15f32, 0.15] {
        mesh::prism(
            &mut m,
            Vec3::Y * (y - 0.015),
            (0.0, 0.03),
            (r + 0.01, r + 0.01),
            12,
            colour,
        );
    }
    Design {
        pieces: vec![Piece {
            pose: Pose {
                pos: DVec3::Y * f64::from(h * 0.5 + 0.005),
                rot: DQuat::IDENTITY,
            },
            mesh: m,
            fine: false,
        }],
        ..Design::new(f)
    }
}

fn barrier(at: Vec3, facing: Vec2, index: usize) -> Design {
    let f = frame(at, facing.perp());
    let (l, w0, w1, h) = (0.95f32, 0.28f32, 0.12f32, 0.8f32);
    let colour = if index.is_multiple_of(2) {
        srgb(230, 100, 20)
    } else {
        srgb(232, 232, 226)
    };
    let mut m = Mesh::default();
    let p = |x: f32, y: f32, z: f32| Vec3::new(x * l, y, z);
    let (b, t) = (-h * 0.5, h * 0.5);
    // Two sloping sides, two ends and a top.
    for s in [-1.0f32, 1.0] {
        let [c0, c1, c2, c3] = [
            p(-1.0, b, s * w0),
            p(1.0, b, s * w0),
            p(1.0, t, s * w1),
            p(-1.0, t, s * w1),
        ];
        if s > 0.0 {
            mesh::face(&mut m, [c1, c0, c3, c2], colour);
        } else {
            mesh::face(&mut m, [c0, c1, c2, c3], colour);
        }
        let [e0, e1, e2, e3] = [p(s, b, -w0), p(s, b, w0), p(s, t, w1), p(s, t, -w1)];
        if s > 0.0 {
            mesh::face(&mut m, [e0, e1, e2, e3], colour);
        } else {
            mesh::face(&mut m, [e1, e0, e3, e2], colour);
        }
    }
    mesh::face(
        &mut m,
        [
            p(-1.0, t, w1),
            p(1.0, t, w1),
            p(1.0, t, -w1),
            p(-1.0, t, -w1),
        ],
        colour,
    );
    Design {
        pieces: vec![Piece {
            pose: Pose {
                pos: DVec3::Y * f64::from(h * 0.5 + 0.005),
                rot: DQuat::IDENTITY,
            },
            mesh: m,
            fine: false,
        }],
        ..Design::new(f)
    }
}
