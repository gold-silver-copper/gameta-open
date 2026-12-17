//! BLOCK: one brutalist slab block, built from oriented boxes and props.
//!
//! Metres, Y up, north is -Z. The slab stands on x -12..12, z 0..10 with
//! cross walls at x -12, -4, 1, 8 and a corridor along z 8..10. Levels are
//! 3.2 m apart: -1 parking, 0 shop and lobby, 1 and 2 flats, 3 roof. The
//! stair core fills x 8..12, the lift tower hangs off the south face, the
//! courtyard lies north over the parking hall and is closed by the surf
//! wall. Everything here is ordinary collision: the same boxes are drawn,
//! walked on, surfed and heard.
use crate::api::{Block, Kind, Light, Mat, Prop, Room};
use glam::{Mat3, Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI};

pub mod atlas;
mod furnish;
mod homes;
pub mod nord;
mod shell;
#[cfg(test)]
mod tests;

/// Floor to floor.
const H: f32 = 3.2;
const SLAB: f32 = 0.3;
const RISE: f32 = 0.2;
const GOING: f32 = 0.3;
/// Yaw of something whose front looks this way.
const NORTH: f32 = 0.0;
const EAST: f32 = FRAC_PI_2;
const SOUTH: f32 = PI;
const WEST: f32 = -FRAC_PI_2;

fn level(n: i32) -> f32 {
    n as f32 * H
}

/// Finish: material and packed sRGB.
#[derive(Clone, Copy)]
struct Skin(Mat, u32);

const CONCRETE: Skin = Skin(Mat::Concrete, 0xb4aea4);
const SHADOW: Skin = Skin(Mat::Concrete, 0x7d7a75);
const PLASTER: Skin = Skin(Mat::Plaster, 0xe8e1d3);
const OAK: Skin = Skin(Mat::Wood, 0xb88a5b);
const WALNUT: Skin = Skin(Mat::Wood, 0x654331);
const PLY: Skin = Skin(Mat::Wood, 0xd6c4a0);
const STEEL: Skin = Skin(Mat::Metal, 0x8b9399);
const IRON: Skin = Skin(Mat::Metal, 0x2a2d31);
const GLASS: Skin = Skin(Mat::Glass, 0xb7dfe4);
const WHITE: Skin = Skin(Mat::Plastic, 0xeeece6);
const SIGNAL: Skin = Skin(Mat::Metal, 0xf06a2c);
const TEAL: Skin = Skin(Mat::Metal, 0x2f8f8c);
const WARM: u32 = 0xffd9a8;
const COOL: u32 = 0xdcebff;

fn shade(s: Skin, k: f32) -> Skin {
    let ch = |shift: u32| ((((s.1 >> shift) & 0xff) as f32 * k).clamp(0.0, 255.0) as u32) << shift;
    Skin(s.0, ch(16) | ch(8) | ch(0))
}

/// Solid box between two corners, in whatever space the caller works in.
fn part(a: Vec3, b: Vec3, s: Skin) -> Block {
    let (lo, hi) = (a.min(b), a.max(b));
    let half = ((hi - lo) * 0.5).max(Vec3::splat(0.004));
    Block {
        center: (lo + hi) * 0.5,
        half,
        rot: Quat::IDENTITY,
        mat: s.0,
        color: s.1,
        solid: true,
    }
}

/// Decoration: drawn, never collided with.
fn ghost(a: Vec3, b: Vec3, s: Skin) -> Block {
    Block {
        solid: false,
        ..part(a, b, s)
    }
}

/// A place and facing. Local space has the front on -Z and right on +X.
#[derive(Clone, Copy)]
struct Spot {
    pos: Vec3,
    yaw: f32,
}

fn spot(x: f32, y: f32, z: f32, yaw: f32) -> Spot {
    Spot {
        pos: vec3(x, y, z),
        yaw,
    }
}

impl Spot {
    fn turn(self) -> Quat {
        Quat::from_rotation_y(-self.yaw)
    }
    fn at(self, local: Vec3) -> Vec3 {
        self.pos + self.turn() * local
    }
    fn sub(self, local: Vec3, yaw: f32) -> Spot {
        Spot {
            pos: self.at(local),
            yaw: self.yaw + yaw,
        }
    }
}

/// A hole in a wall: span along the wall, heights above the wall's base.
#[derive(Clone, Copy)]
struct Gap {
    a: f32,
    b: f32,
    lo: f32,
    hi: f32,
    glass: bool,
}

fn open(a: f32, b: f32, lo: f32, hi: f32) -> Gap {
    Gap {
        a,
        b,
        lo,
        hi,
        glass: false,
    }
}
fn glass(a: f32, b: f32, lo: f32, hi: f32) -> Gap {
    Gap {
        glass: true,
        ..open(a, b, lo, hi)
    }
}
fn door(a: f32) -> Gap {
    open(a, a + 1.0, 0.0, 2.15)
}
fn window(a: f32, b: f32) -> Gap {
    glass(a, b, 0.9, 2.5)
}

/// A straight wall on a grid line: along X at z = `at`, or along Z at x = `at`.
#[derive(Clone, Copy)]
struct Run {
    along_x: bool,
    at: f32,
    a: f32,
    b: f32,
    y: f32,
    h: f32,
    t: f32,
}

struct Site {
    room: Room,
    next: u32,
}

impl Site {
    fn solid(&mut self, a: Vec3, b: Vec3, s: Skin) {
        self.room.blocks.push(part(a, b, s));
    }

    fn trim(&mut self, a: Vec3, b: Vec3, s: Skin) {
        self.room.blocks.push(ghost(a, b, s));
    }

    /// Plate `a..b` with one rectangular hole `ha..hb` (x and z only).
    fn ring(&mut self, a: Vec3, b: Vec3, ha: Vec3, hb: Vec3, s: Skin) {
        self.solid(a, vec3(ha.x, b.y, b.z), s);
        self.solid(vec3(hb.x, a.y, a.z), b, s);
        self.solid(vec3(ha.x, a.y, a.z), vec3(hb.x, b.y, ha.z), s);
        self.solid(vec3(ha.x, a.y, hb.z), vec3(hb.x, b.y, b.z), s);
    }

    fn piece(&mut self, run: Run, span: (f32, f32), rise: (f32, f32), s: Skin) {
        if span.1 - span.0 < 0.01 || rise.1 - rise.0 < 0.01 {
            return;
        }
        let (y0, y1, t) = (run.y + rise.0, run.y + rise.1, run.t * 0.5);
        if run.along_x {
            self.solid(
                vec3(span.0, y0, run.at - t),
                vec3(span.1, y1, run.at + t),
                s,
            );
        } else {
            self.solid(
                vec3(run.at - t, y0, span.0),
                vec3(run.at + t, y1, span.1),
                s,
            );
        }
    }

    /// Fixed pane with a dark frame filling `g`.
    fn glaze(&mut self, run: Run, g: Gap) {
        self.piece(Run { t: 0.03, ..run }, (g.a, g.b), (g.lo, g.hi), GLASS);
        let bar = Run { t: 0.08, ..run };
        let (w, h) = ((g.a, g.b), (g.lo, g.hi));
        for (span, rise) in [
            (w, (g.lo, g.lo + 0.05)),
            (w, (g.hi - 0.05, g.hi)),
            ((g.a, g.a + 0.05), h),
            ((g.b - 0.05, g.b), h),
        ] {
            self.piece(bar, span, rise, IRON);
        }
    }

    fn wall(&mut self, run: Run, s: Skin, gaps: &[Gap]) {
        let mut cuts = gaps.to_vec();
        cuts.sort_by(|p, q| p.a.total_cmp(&q.a));
        let mut from = run.a;
        for g in cuts {
            self.piece(run, (from, g.a), (0.0, run.h), s);
            self.piece(run, (g.a, g.b), (0.0, g.lo), s);
            self.piece(run, (g.a, g.b), (g.hi, run.h), s);
            if g.glass {
                self.glaze(run, g);
            }
            from = g.b;
        }
        self.piece(run, (from, run.b), (0.0, run.h), s);
    }

    /// Slanted slab. `top` is the middle of the upper edge of its walking
    /// face, `down` the horizontal fall line, `size` is (length along the
    /// edge, thickness, length down the slope). Steeper than 45.6 degrees
    /// (pitch 0.8) it is a surf ramp rather than a floor.
    fn slope(&mut self, top: Vec3, down: Vec3, pitch: f32, size: Vec3, s: Skin) {
        let d = down.normalize_or_zero();
        let (sin, cos) = pitch.sin_cos();
        let z = d * cos - Vec3::Y * sin;
        let y = d * sin + Vec3::Y * cos;
        let rot = Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)).normalize();
        let center = top + z * (size.z * 0.5) - y * (size.y * 0.5);
        self.room.blocks.push(Block {
            center,
            half: size * 0.5,
            rot,
            mat: s.0,
            color: s.1,
            solid: true,
        });
    }

    /// Straight flight rising along `dir` from `foot`, the middle of the
    /// bottom riser. The last tread is level with the landing it reaches.
    fn stairs(&mut self, foot: Vec3, dir: Vec3, width: f32, steps: u32, s: Skin) {
        let side = dir.cross(Vec3::Y) * (width * 0.5);
        for i in 0..steps {
            let n = i as f32;
            let top = Vec3::Y * ((n + 1.0) * RISE);
            self.solid(
                foot + dir * (n * GOING) + top - side,
                foot + dir * ((n + 1.0) * GOING) + top - Vec3::Y * 0.4 + side,
                s,
            );
        }
    }

    /// Bakes local parts into the static world.
    fn fixed(&mut self, at: Spot, parts: Vec<Block>) {
        let r = at.turn();
        self.room.blocks.extend(parts.into_iter().map(|b| Block {
            center: at.pos + r * b.center,
            rot: r * b.rot,
            ..b
        }));
    }

    fn prop(&mut self, name: &str, at: Spot, kind: Kind, mass: f32, parts: Vec<Block>) {
        self.next += 1;
        self.room.props.push(Prop {
            id: self.next,
            name: name.into(),
            pos: at.pos,
            yaw: at.yaw,
            parts,
            kind,
            mass,
            ..Prop::default()
        });
    }

    fn loose(&mut self, name: &str, at: Spot, mass: f32, parts: Vec<Block>) {
        self.prop(name, at, Kind::Loose, mass, parts);
    }

    /// Leaves the last door, slider or lift at the far end of its travel.
    fn ajar(&mut self) {
        let Some(p) = self.room.props.last_mut() else {
            return;
        };
        match p.kind {
            Kind::Swing(a) => p.yaw += a,
            Kind::Slide(d) | Kind::Lift(d) => p.pos += d,
            _ => return,
        }
        p.active = true;
        p.open = 1.0;
    }

    /// Hinged leaf: `at` is the hinge foot, the closed leaf runs along
    /// local +X, `size` is (width, height, thickness).
    fn swing(&mut self, name: &str, at: Spot, arc: f32, size: Vec3, s: Skin) {
        let t = size.z * 0.5;
        let grip = size.y * 0.47;
        let parts = vec![
            part(vec3(0.004, 0.0, -t), vec3(size.x - 0.004, size.y, t), s),
            ghost(
                vec3(size.x - 0.12, grip, -t - 0.035),
                vec3(size.x - 0.07, grip + 0.1, t + 0.035),
                STEEL,
            ),
        ];
        self.prop(name, at, Kind::Swing(arc), 12.0, parts);
    }

    /// Wall plate whose face looks along the spot's front.
    fn switch(&mut self, at: Spot, group: u16) {
        let parts = vec![
            part(vec3(-0.05, -0.07, -0.02), vec3(0.05, 0.07, 0.0), WHITE),
            ghost(
                vec3(-0.015, -0.03, -0.028),
                vec3(0.015, 0.03, -0.02),
                SIGNAL,
            ),
        ];
        self.prop("Light switch", at, Kind::Switch(group), 0.2, parts);
        if let Some(p) = self.room.props.last_mut() {
            p.active = true;
        }
    }

    fn light(&mut self, pos: Vec3, color: u32, radius: f32, power: f32, group: u16) {
        self.room.lights.push(Light {
            pos,
            color,
            radius,
            power,
            group,
        });
    }

    /// Ceiling fitting: `at` is the middle of its top face.
    fn lamp(&mut self, at: Vec3, color: u32, power: f32, group: u16) {
        self.trim(
            at - vec3(0.24, 0.05, 0.24),
            at + vec3(0.24, 0.0, 0.24),
            Skin(Mat::Light, color),
        );
        self.light(at - Vec3::Y * 0.3, color, 7.5, power, group);
    }
}

pub fn build() -> Room {
    let mut s = Site {
        room: Room::default(),
        next: 0,
    };
    s.ground();
    s.basement();
    s.tower();
    s.core();
    s.lift();
    s.roof();
    s.decks();
    s.skyline();
    s.doors();
    s.flat();
    s.neighbour();
    s.upper();
    s.street();
    s.cellar();
    s.yard();
    let y = level(1);
    s.room.spawn = vec3(3.55, y, 6.8);
    s.room.yaw = NORTH;
    // The first few stand in the flat and on its balcony, in view at spawn.
    s.room.bots = vec![
        vec3(3.55, y, 1.9),
        vec3(3.55, y, -0.9),
        vec3(2.6, y, 3.9),
        vec3(0.0, 0.0, -4.0),
        vec3(0.0, y, 9.0),
        vec3(3.0, 0.0, 5.0),
        vec3(6.0, 0.0, -14.0),
        vec3(14.0, y, -6.0),
        vec3(-4.0, level(3), 1.5),
        vec3(-3.0, -H, -10.0),
        vec3(0.0, level(2), -23.0),
        vec3(-18.0, 0.0, -8.0),
        vec3(4.0, 0.0, 16.0),
    ];
    let places = [
        ("Flat 2B", s.room.spawn),
        ("Balcony", vec3(2.0, y, -0.9)),
        ("Courtyard", vec3(0.0, 0.0, -4.5)),
        ("Stair core", vec3(10.0, y, 6.8)),
        ("Roof ridge", vec3(6.85, level(3) + 2.0, 5.0)),
        ("Buttress slide", vec3(-11.0, level(3), 4.5)),
        ("Surf wall", vec3(0.0, level(2), -23.0)),
        ("Walkway", vec3(14.0, y, -6.0)),
        ("Skate loft", vec3(-8.2, level(2), 6.3)),
        ("Corner shop", vec3(-7.5, 0.0, 3.0)),
        ("Parking", vec3(3.0, -H, -9.5)),
        ("Laundry", vec3(-1.5, -H + 0.02, 5.0)),
        ("Street", vec3(4.0, 0.0, 16.0)),
    ];
    s.room.places = places
        .into_iter()
        .map(|(name, p)| (name.to_string(), p))
        .collect();
    s.room
}
