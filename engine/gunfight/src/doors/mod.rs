//! Doors: each doorway's leaves, bodies of the engine hung on a hinge at
//! the jamb, swinging either way up to square with the wall. A body
//! walking into a leaf pushes it as its hand would, the leaf's edge
//! carried out of its way at its pace, and a leaf swung into a body standing
//! in its way stops against it; `Act::Interact` (F) swings the leaf
//! in front open, or shut if it stands open. Being matter, a shut leaf
//! hides what is past it from every pair of eyes and stops what a round
//! does not go through, and the walking grid passes it (it is not the
//! still matter): a bot walks through a doorway by pushing its door.

use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec2, Vec3};
use voxphys::{BodyId, Filter, Frame, Joining, JointId, Kind, Owner};
use voxphys_matter::Pose;

use crate::{
    body::{LOOSE, model::block},
    content::plan::DoorStyle,
    intent::Act,
    world::World,
};

/// A leaf's thickness and height (m), its matter, the gap left at its
/// edges and under it (m), and how hard its hinge drags (N·m·s/rad).
const THICK_M: f32 = 0.045;
const HEIGHT_M: f32 = 2.0;
const HEAVY_THICK_M: f32 = 0.07;
const MATTER: &str = "wood";
const GAP_M: f32 = 0.02;
const DRAG: f32 = 25.0;
/// How far round the hinge a leaf swings either way (rad): up to square
/// with the wall, short of the wall's face.
const SWING_RAD: f32 = FRAC_PI_2 - 0.05;
/// A walker's half breadth the leaf is pushed from (m), and how much
/// faster than the walker the leaf's edge is carried away.
const BREADTH_M: f32 = 0.26;
const PUSH_LEAD: f32 = 1.3;
/// How far ahead a hand works a door (m), how fast it swings a leaf
/// (rad/s), and how far open a leaf is shut by it rather than opened
/// (rad).
const REACH_M: f32 = 1.1;
const SWING_RAD_S: f32 = 2.5;
const OPEN_RAD: f32 = 0.3;

/// A doorway as the map lays it: its middle (m), the unit vector along its
/// wall, its width (m) and its style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Doorway {
    pub at: Vec2,
    pub along: Vec2,
    pub width: f32,
    pub style: DoorStyle,
}

/// A leaf hung: its body, its hinge (m, on the ground), its length (m), the
/// way it points from its hinge shut (a unit vector), and its hinge joint.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Door {
    pub body: BodyId,
    pub hinge: Vec2,
    pub length: f32,
    pub shut: Vec2,
    pub joint: JointId,
}

impl Door {
    /// The way the leaf points from its hinge now (a unit vector), if its
    /// body is still there.
    fn way(&self, world: &World) -> Option<Vec2> {
        let b = world.physics.body(self.body)?;
        Some((b.pose().rot * Vec3::X).truncate().normalize_or(self.shut))
    }

    /// How far round from shut it stands (rad, either way).
    fn open_rad(&self, world: &World) -> f32 {
        self.way(world).map_or(0.0, |w| self.shut.angle_to(w))
    }
}

/// Every doorway's leaves hung in the world: one leaf, two (a double
/// door's, from either jamb), or none (a broken door's).
pub fn hang(world: &mut World, doorways: &[Doorway]) -> Result<(), String> {
    let wood = world
        .physics
        .materials()
        .id(MATTER)
        .ok_or("doors: no material wood")?;
    for d in doorways {
        let (thick, leaves): (f32, &[f32]) = match d.style {
            DoorStyle::Hinged => (THICK_M, &[-1.0]),
            DoorStyle::Heavy => (HEAVY_THICK_M, &[-1.0]),
            DoorStyle::Double => (THICK_M, &[-1.0, 1.0]),
            DoorStyle::Broken => continue,
        };
        let length = (d.width / leaves.len() as f32 - GAP_M * 1.5).max(0.2);
        for &end in leaves {
            let hinge = d.at + d.along * end * (d.width * 0.5 - GAP_M);
            let shut = -d.along * end;
            let rot = Quat::from_rotation_z(shut.to_angle());
            let middle = (hinge + shut * length * 0.5).extend(GAP_M + HEIGHT_M * 0.5);
            let object = block(Vec3::new(length, thick, HEIGHT_M), wood);
            let body = world
                .physics
                .add(object, Pose::new(middle, rot), Kind::Dynamic);
            world.physics.set_filter(
                body,
                Filter {
                    category: LOOSE,
                    mask: LOOSE,
                    group: 0,
                },
            );
            world.physics.make_whole(body);
            let pin = hinge.extend(GAP_M + HEIGHT_M * 0.5);
            let Some(pose) = world.physics.body(body).map(|b| b.pose()) else {
                continue;
            };
            let frames = [
                Frame {
                    at: pose.to_local(pin),
                    turn: Quat::IDENTITY,
                },
                Frame { at: pin, turn: rot },
            ];
            let joining = Joining::Hinge {
                range: (-SWING_RAD, SWING_RAD),
            };
            let Some(joint) = world.physics.join(body, Owner::Still, frames, joining) else {
                continue;
            };
            world.physics.damp(joint, DRAG);
            world.doors.push(Door {
                body,
                hinge,
                length,
                shut,
                joint,
            });
        }
    }
    Ok(())
}

/// Swings `door`'s leaf at `rad_s` about its hinge (toward +z turned
/// positive), unless it already swings that way faster.
fn swing(world: &mut World, door: &Door, rad_s: f32) {
    let Some(b) = world.physics.body(door.body) else {
        return;
    };
    let now = b.angular().z;
    if (rad_s > 0.0 && now >= rad_s) || (rad_s < 0.0 && now <= rad_s) {
        return;
    }
    let arm = b.middle() - door.hinge.extend(b.middle().z);
    let spin = Vec3::Z * rad_s;
    world.physics.set_velocity(door.body, spin.cross(arm), spin);
}

/// The hands stage's part: each person on its feet pushes the leaves its
/// walk carries it into, and works the one in front if its intent says.
pub fn doors(world: &mut World) {
    if world.doors.is_empty() {
        return;
    }
    let doors = world.doors.clone();
    let walkers: Vec<(Vec2, Vec2, Vec2, bool)> = world
        .people
        .iter()
        .filter(|(_, p)| p.condition() == crate::body::Condition::Up)
        .map(|(_, p)| {
            let at = p.at.truncate();
            let facing = (p.intent.aim - at).normalize_or(Vec2::from_angle(p.facing));
            (at, p.velocity, facing, p.intent.act == Some(Act::Interact))
        })
        .collect();
    for door in &doors {
        let Some(way) = door.way(world) else { continue };
        let normal = way.perp();
        for &(at, velocity, facing, works) in &walkers {
            let from = at - door.hinge;
            let along = from.dot(way);
            if !(0.0..=door.length + BREADTH_M).contains(&along) {
                continue;
            }
            let side = from.dot(normal);
            let r = along.clamp(0.2, door.length);
            if works {
                let ahead = (door.hinge + way * r - at).dot(facing);
                if (0.0..REACH_M).contains(&ahead) && side.abs() < REACH_M {
                    // Open: shut it; shut: away from the hand.
                    let open = door.open_rad(world);
                    let rad_s = if open.abs() > OPEN_RAD {
                        -open.signum() * SWING_RAD_S
                    } else {
                        -side.signum() * SWING_RAD_S
                    };
                    swing(world, door, rad_s);
                }
                continue;
            }
            // Pushed: the walker within its breadth of the leaf, going at it.
            let into = -velocity.dot(normal) * side.signum();
            if side.abs() < BREADTH_M + THICK_M && into > 0.0 {
                swing(world, door, -side.signum() * into * PUSH_LEAD / r);
            } else if side.abs() < BREADTH_M + THICK_M
                && world
                    .physics
                    .body(door.body)
                    .is_some_and(|b| b.angular().z * side > 0.0)
            {
                // Swung into a body standing in its way: the leaf stops against it.
                world
                    .physics
                    .set_velocity(door.body, Vec3::ZERO, Vec3::ZERO);
            }
        }
    }
}
