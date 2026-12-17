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
    event::Event,
    ids::PersonId,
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
    /// Authoritative initial voxel count of the intact door leaf (avoids volume-quantization bias).
    #[serde(default)]
    pub initial_voxels: u32,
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
            let initial_voxels = u32::try_from(object.len()).unwrap_or(u32::MAX);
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
                initial_voxels,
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

/// Drives a door leaf kicked by `person` along `push_dir` and emits a slam event.
pub(crate) fn kick_door(world: &mut World, person: PersonId, body: BodyId, push_dir: Vec2) {
    let Some(door) = world.doors.iter().copied().find(|d| d.body == body) else {
        return;
    };
    let Some(way) = door.way(world) else {
        return;
    };
    let normal = way.perp();
    let sign = push_dir.dot(normal).signum();
    if sign != 0.0 {
        swing(world, &door, sign * SWING_RAD_S * 2.4);
        let mid = (door.hinge + way * (door.length * 0.5)).extend(1.0);
        world.events.push(Event::Door {
            by: Some(person),
            at: mid,
            slam: true,
        });
    }
}

/// Checks hinged doors after voxel damage: any leaf whose body vanished or
/// took enough ballistic/explosive damage (~16% of leaf mass, ~2 close shotgun
/// blasts or a rifle burst) snaps cleanly off its hinge with splintering debris.
pub(crate) fn check_damaged(world: &mut World) {
    if world.doors.is_empty() {
        return;
    }
    let v_m = crate::map::VOXEL_M;
    let mut snapped: Vec<(usize, Door, Vec3)> = Vec::new();
    for (idx, &door) in world.doors.iter().enumerate() {
        let expected = if door.initial_voxels > 0 {
            door.initial_voxels as f32
        } else {
            ((door.length / v_m).ceil() * (THICK_M / v_m).ceil() * (HEIGHT_M / v_m).ceil()).max(20.0)
        };
        let (missing, count, at) = match world.physics.body(door.body) {
            Some(b) => (
                false,
                world
                    .physics
                    .object(Owner::Body(door.body))
                    .map_or(0, |o| o.len()),
                b.middle(),
            ),
            None => (true, 0, door.hinge.extend(1.0)),
        };
        // Snap once a major structural section (>= 70 voxels or >= 12% of leaf mass) is blasted out
        // (~2 close shotgun blasts or a rifle burst; single pistol shots still leave a bullet hole).
        let lost = (expected - count as f32).max(0.0);
        if missing || lost >= 70.0 || (count as f32) < expected * 0.88 {
            snapped.push((idx, door, at));
        }
    }
    let wood = world.physics.materials().id(MATTER);
    for (idx, door, at) in snapped.into_iter().rev() {
        world.physics.sever(door.joint);
        let normal = door.shut.perp();
        if world.physics.body(door.body).is_some() {
            world
                .physics
                .set_velocity(door.body, (normal * 2.2).extend(0.6), Vec3::new(1.0, 0.5, 2.2));
        }
        world.doors.remove(idx);
        world.add_rubble_mark(at.truncate(), 2);
        world.events.push(Event::Door {
            by: None,
            at,
            slam: true,
        });
        if let Some(material) = wood {
            world.events.push(Event::Broke {
                at,
                material,
                voxels: 18,
                impulse: (normal * 3.5).extend(0.8),
            });
        }
    }
}

/// Applies explosion overpressure to hinged doors: unhinges leaves within 3.2 m
/// and blasts them across the doorway; slams leaves open up to `radius_m`.
pub(crate) fn blast_doors(world: &mut World, at: Vec3, radius_m: f32) {
    if world.doors.is_empty() {
        return;
    }
    let mut to_sever: Vec<(usize, Door, Vec3, Vec2)> = Vec::new();
    let mut to_slam: Vec<(Door, Vec2)> = Vec::new();
    for (idx, &door) in world.doors.iter().enumerate() {
        let mid = world
            .physics
            .body(door.body)
            .map_or_else(|| (door.hinge + door.shut * (door.length * 0.5)).extend(1.0), |b| b.middle());
        let delta = mid.truncate() - at.truncate();
        let dist = delta.length();
        if dist > radius_m {
            continue;
        }
        // Solid non-glass still walls shield doors on the far side from blast overpressure.
        if dist > 0.35 && let Some(still) = world.physics.object(Owner::Still) {
            let from = Vec3::new(at.x, at.y, 1.0);
            let to = Vec3::new(mid.x, mid.y, 1.0);
            let ray = (to - from).normalize_or_zero();
            let mut shielded = false;
            still.walk_with(from, ray, (dist - 0.15).max(0.05), |c| {
                if c.t_in > 0.12
                    && crate::event::break_kind(world, c.matter.material) != crate::event::BreakKind::Glass
                {
                    shielded = true;
                    return false;
                }
                true
            });
            if shielded {
                continue;
            }
        }
        let dir = delta.normalize_or(door.shut.perp());
        if dist <= 3.2 {
            to_sever.push((idx, door, mid, dir));
        } else {
            to_slam.push((door, dir));
        }
    }
    for (door, dir) in to_slam {
        if let Some(way) = door.way(world) {
            let sign = dir.dot(way.perp()).signum();
            if sign != 0.0 {
                swing(world, &door, sign * SWING_RAD_S * 2.8);
                let mid = (door.hinge + way * (door.length * 0.5)).extend(1.0);
                world.events.push(Event::Door {
                    by: None,
                    at: mid,
                    slam: true,
                });
            }
        }
    }
    let wood = world.physics.materials().id(MATTER);
    for (idx, door, mid, dir) in to_sever.into_iter().rev() {
        world.physics.sever(door.joint);
        if world.physics.body(door.body).is_some() {
            let speed = 5.5;
            world.physics.set_velocity(
                door.body,
                (dir * speed).extend(1.6),
                Vec3::new(dir.y * 2.5, -dir.x * 2.5, 4.5),
            );
        }
        world.doors.remove(idx);
        world.add_rubble_mark(mid.truncate(), 2);
        world.events.push(Event::Door {
            by: None,
            at: mid,
            slam: true,
        });
        if let Some(material) = wood {
            world.events.push(Event::Broke {
                at: mid,
                material,
                voxels: 14,
                impulse: (dir * 6.0).extend(1.5),
            });
        }
    }
}

/// The hands stage's part: each person on its feet pushes the leaves its
/// walk carries it into, and works the one in front if its intent says.
pub fn doors(world: &mut World) {
    if world.doors.is_empty() {
        return;
    }
    let doors = world.doors.clone();
    let walkers: Vec<(PersonId, Vec2, Vec2, Vec2, bool)> = world
        .people
        .iter()
        .filter(|(_, p)| p.condition() == crate::body::Condition::Up)
        .map(|(id, p)| {
            let at = p.at.truncate();
            let facing = (p.intent.aim - at).normalize_or(Vec2::from_angle(p.facing));
            (id, at, p.velocity, facing, p.intent.act == Some(Act::Interact))
        })
        .collect();
    for door in &doors {
        let Some(way) = door.way(world) else { continue };
        let normal = way.perp();
        for &(id, at, velocity, facing, works) in &walkers {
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
                    let mid = (door.hinge + way * (door.length * 0.5)).extend(1.0);
                    world.events.push(Event::Door {
                        by: Some(id),
                        at: mid,
                        slam: false,
                    });
                }
                continue;
            }
            // Pushed: the walker within its breadth of the leaf, going at it.
            // Creeping eases doors open silently; walking creaks closed doors;
            // sprinting/barging slams them open loudly.
            let into = -velocity.dot(normal) * side.signum();
            if side.abs() < BREADTH_M + THICK_M && into > 0.0 {
                let prev_spin = world
                    .physics
                    .body(door.body)
                    .map_or(0.0, |b| b.angular().z.abs());
                let open = door.open_rad(world).abs();
                swing(world, door, -side.signum() * into * PUSH_LEAD / r);
                if prev_spin < 0.5 && (into > 2.2 || (into > 0.75 && open < 0.35)) {
                    let mid = (door.hinge + way * (door.length * 0.5)).extend(1.0);
                    world.events.push(Event::Door {
                        by: Some(id),
                        at: mid,
                        slam: into > 2.2,
                    });
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use voxphys::Physics;
    use voxphys_matter::Object;

    #[test]
    fn blast_unhinges_close_door_and_slams_midrange_door() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        hang(
            &mut world,
            &[
                Doorway {
                    at: Vec2::new(0.0, 0.0),
                    along: Vec2::X,
                    width: 1.0,
                    style: DoorStyle::Hinged,
                },
                Doorway {
                    at: Vec2::new(4.5, 0.0),
                    along: Vec2::X,
                    width: 1.0,
                    style: DoorStyle::Hinged,
                },
            ],
        )
        .expect("hang doors");
        assert_eq!(world.doors.len(), 2);
        blast_doors(&mut world, Vec3::new(0.0, -1.2, 0.5), 5.5);
        assert_eq!(world.doors.len(), 1, "close door blown off hinges, mid-range door remains hung");
        assert!(
            world.events.iter().any(|e| matches!(e, Event::Door { slam: true, .. })),
            "blast doors emit slam event"
        );
        assert!(
            world.events.iter().any(|e| matches!(e, Event::Broke { voxels, .. } if *voxels >= 10)),
            "unhinged door emits wood breakage"
        );
    }

    #[test]
    fn door_push_acoustics_scale_with_walker_speed() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        hang(
            &mut world,
            &[Doorway {
                at: Vec2::ZERO,
                along: Vec2::X,
                width: 1.0,
                style: DoorStyle::Hinged,
            }],
        )
        .expect("hang door");
        let walker = crate::body::spawn(&mut world, Vec3::new(0.0, -0.2, 0.0), std::f32::consts::FRAC_PI_2);
        // Creeping stays silent.
        world.people.get_mut(walker).unwrap().velocity = Vec2::new(0.0, 0.5);
        doors(&mut world);
        assert!(world.events.is_empty(), "creeping through door stays quiet");

        // Reset door spin; brisk walk into closed door emits a creak.
        let body = world.doors[0].body;
        world.physics.set_velocity(body, Vec3::ZERO, Vec3::ZERO);
        world.people.get_mut(walker).unwrap().velocity = Vec2::new(0.0, 1.3);
        doors(&mut world);
        assert!(world.events.iter().any(|e| matches!(e, Event::Door { slam: false, .. })));

        // Reset door spin; sprinting barge slams door open.
        world.events.clear();
        world.physics.set_velocity(body, Vec3::ZERO, Vec3::ZERO);
        world.people.get_mut(walker).unwrap().velocity = Vec2::new(0.0, 3.0);
        doors(&mut world);
        assert!(world.events.iter().any(|e| matches!(e, Event::Door { slam: true, .. })));
    }

    #[test]
    fn close_range_shotgun_breaches_wooden_door_off_its_hinges() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        hang(
            &mut world,
            &[Doorway {
                at: Vec2::new(2.0, 0.0),
                along: Vec2::Y,
                width: 1.0,
                style: DoorStyle::Hinged,
            }],
        )
        .expect("hang door");
        assert_eq!(world.doors.len(), 1);
        let shooter = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        let buck = content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == "12ga" && a.pellets > 1)
            .expect("12ga buckshot");
        // Fire 2 close-range buckshot blasts across the door leaf.
        for shot in 0..2u32 {
            for p in 0..buck.pellets {
                let ang = (p as f32 / buck.pellets as f32) * std::f32::consts::TAU + shot as f32;
                let spread = if p == 0 { 0.0 } else { 0.045 };
                let dir = Vec3::new(1.0, ang.cos() * spread, ang.sin() * spread).normalize();
                world.rounds.push(crate::rounds::Round {
                    at: Vec3::new(0.5, (shot as f32 - 0.5) * 0.12, 1.05),
                    velocity: dir * 395.0,
                    projectile: buck.projectile(),
                    by: shooter,
                    age_s: 0.0,
                    seed: 500 + shot * 31 + p,
                    tracer: false,
                    hurt: crate::rounds::Hurt::of(&content, buck, 395.0),
                    passed: Vec::new(),
                    cracked: false,
                });
            }
            crate::rounds::rounds(&mut world);
            crate::matter::damage(&mut world);
        }
        assert!(
            world.doors.is_empty(),
            "two close-range 12ga buckshot blasts must breach wooden door off its hinges"
        );
        assert!(
            !world.rubble_marks.is_empty(),
            "breached door must scatter timber rubble marks"
        );
    }

    #[test]
    fn blast_doors_shields_door_behind_solid_wall_and_scatters_splinters() {
        use voxphys_matter::Voxel;
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).expect("load content"));
        let concrete = content.materials.id("concrete").expect("concrete");
        let mut still = Object::new(crate::map::VOXEL_M);
        // Solid concrete wall at x = -1.0 m (voxel x = -34..=-30) shielding a door at x = -2.0 m.
        for ix in -34..=-30 {
            for iy in -32..=32 {
                for iz in 0..=72 {
                    still.set(glam::IVec3::new(ix, iy, iz), Some(Voxel::new(concrete, 0)));
                }
            }
        }
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        hang(
            &mut world,
            &[
                Doorway {
                    at: Vec2::new(-2.0, 0.0),
                    along: Vec2::Y,
                    width: 1.0,
                    style: DoorStyle::Hinged,
                },
                Doorway {
                    at: Vec2::new(2.0, 0.0),
                    along: Vec2::Y,
                    width: 1.0,
                    style: DoorStyle::Hinged,
                },
            ],
        )
        .expect("hang doors");
        assert_eq!(world.doors.len(), 2);

        blast_doors(&mut world, Vec3::new(0.0, 0.0, 0.8), 6.0);
        assert_eq!(
            world.doors.len(),
            1,
            "blast must unhinge exposed door at +2 m while concrete wall shields door at -2 m"
        );
        assert!(
            world.doors[0].hinge.x < 0.0,
            "surviving door must be the wall-shielded one at x = -2 m"
        );
        assert!(
            world.rubble_marks.iter().any(|&(_, kind)| kind == 2),
            "blast-unhinged door must scatter timber splinters on the floor"
        );
    }
}
