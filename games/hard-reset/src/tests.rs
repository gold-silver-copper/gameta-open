use crate::api::{Block, Kind, Prop, Room};
use crate::content::Library;
use crate::items::{Bag, Bin, Cargo, Place};
use crate::maps::Map;
use crate::props::{Edit, Editor};
use crate::settings::{Cmd, Mode};
use crate::sim::{Sim, World};
use crate::space::{Space, WIDTH};
use glam::{Quat, Vec3, vec3};
use surf::body::{U2M, units};

#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn block(center: Vec3, half: Vec3) -> Block {
    Block {
        center,
        half,
        solid: true,
        ..Block::default()
    }
}
pub(super) fn arena() -> Sim {
    let floor = block(Vec3::NEG_Y, vec3(100.0, 1.0, 100.0));
    let room = Room {
        blocks: vec![floor],
        bots: vec![Vec3::NEG_Z * 5.0],
        ..Room::default()
    };
    let mut sim = Sim::new(Map::Block, room, Library::stock().unwrap()).unwrap();
    sim.w.rules.mode = Mode::Movement;
    sim.population();
    sim
}

#[test]
fn map_names_and_save_namespaces_are_unambiguous() {
    let mut paths = std::collections::HashSet::new();
    for map in Map::ALL {
        assert_eq!(
            Map::parse(&["--map".into(), map.id().into()]).unwrap(),
            Some(map)
        );
        for p in [map.manual(), map.auto(false), map.auto(true)] {
            assert!(p.starts_with(&format!("maps/{}/", map.id())) && paths.insert(p));
        }
    }
    assert!(Map::parse(&["--map".into(), "../other".into()]).is_err());
}

#[test]
fn visiting_all_maps_preserves_traveler_and_separates_worlds() {
    let mut archive = crate::save::Archive::default();
    let (mut sim, mut profile) = archive.start(None, Library::stock().unwrap()).unwrap();
    profile.settings.sensitivity = 4.2;
    sim.w.avatar.glasses = !sim.w.avatar.glasses;
    sim.w.bag.slot = 2;
    let look = sim.w.look();
    for (n, map) in Map::ALL.into_iter().enumerate() {
        archive.switch(&mut sim, &profile, map).unwrap();
        assert_eq!(sim.map, map);
        assert_eq!(sim.w.points, 0);
        assert_eq!(sim.w.look(), look);
        assert!(sim.space.clear(sim.w.body.feet, sim.w.body.height));
        sim.w.points = n as u32 + 1;
        sim.route.top = sim.w.points as f32;
    }
    archive.commit(&sim, &profile).unwrap();
    let (requested, _) = archive
        .start(Some(Map::Terminal), Library::stock().unwrap())
        .unwrap();
    assert_eq!(requested.map, Map::Terminal);
    assert_eq!(requested.w.look(), look);
    let (mut sim, profile) = archive.start(None, Library::stock().unwrap()).unwrap();
    assert_eq!(sim.map, Map::Concrete);
    assert_eq!(profile.settings.sensitivity, 4.2);
    for (n, map) in Map::ALL.into_iter().enumerate() {
        archive.switch(&mut sim, &profile, map).unwrap();
        assert_eq!(sim.w.points, n as u32 + 1);
        assert_eq!(sim.route.top, sim.w.points as f32);
        assert_eq!(sim.w.look(), look);
    }
}

#[test]
fn remote_case_never_enters_another_maps_inventory_grid() {
    let mut sim = arena();
    let id = sim
        .w
        .bag
        .items
        .iter()
        .find(|i| i.cargo == Cargo::Case)
        .unwrap()
        .id;
    assert!(sim.drop_item(id));
    let mut away = sim.w.bag.cross(Map::Block, Map::Resort);
    assert!(away.valid());
    assert!(!away.carried(away.get(id).unwrap()));
    assert!(!away.recover(id));
    assert!(!away.same_parcels(&Bag::default(), true));
    assert_eq!(away.cross(Map::Resort, Map::Block), sim.w.bag);
}

#[test]
fn skis_coast_downhill_brake_and_lose_speed_uphill() {
    let mut slope = block(Vec3::NEG_Y * 0.1, vec3(10.0, 0.1, 50.0));
    slope.rot = Quat::from_rotation_x(0.28);
    let room = Room {
        blocks: vec![slope],
        spawn: Vec3::Y * 0.13,
        ..Room::default()
    };
    let mut sim = Sim::new(Map::Resort, room, Library::stock().unwrap()).unwrap();
    sim.w.rules.mode = Mode::Movement;
    sim.population();
    sim.tick(Cmd {
        ski: true,
        ..Cmd::default()
    });
    for _ in 0..80 {
        sim.tick(Cmd::default());
    }
    let speed = sim.w.speed();
    assert!(speed > 1.0 && sim.w.body.vel.z > 0.0);
    for _ in 0..12 {
        sim.tick(Cmd {
            fwd: -1.0,
            ..Cmd::default()
        });
    }
    assert!(sim.w.speed() < speed);
    sim.mover.vel = units(Vec3::NEG_Z * 4.0);
    for _ in 0..10 {
        sim.tick(Cmd::default());
    }
    assert!(sim.w.speed() < 4.0 && sim.w.body.vel.z < 0.0);
}

fn prop(id: u32, pos: Vec3, half: Vec3, kind: Kind) -> Prop {
    Prop {
        id,
        pos,
        kind,
        active: true,
        parts: vec![block(Vec3::ZERO, half)],
        ..Prop::default()
    }
}

#[test]
fn slide_pushes_a_chain_or_moves_nothing() {
    let mut sim = arena();
    let p = vec3(0.0, 1.0, -4.0);
    let half = Vec3::splat(0.2);
    sim.w.props = vec![
        prop(1, p, half, Kind::Slide(Vec3::X * 2.0)),
        prop(2, p + Vec3::X * 0.41, half, Kind::Loose),
        prop(3, p + Vec3::X * 0.82, half, Kind::Loose),
        prop(4, p + Vec3::X * 1.23, half, Kind::Fixed),
    ];
    sim.space.sync(&sim.w.props);
    let before = sim.w.props.clone();
    assert!(!sim.mechanisms(0));
    for (a, b) in sim.w.props.iter().zip(&before) {
        assert_eq!((a.pos, a.open), (b.pos, b.open));
    }
    sim.w.props.pop();
    sim.space.sync(&sim.w.props);
    assert!(sim.mechanisms(0));
    for (a, b) in sim.w.props.iter().zip(&before) {
        assert!(a.pos.x > b.pos.x);
    }
}

#[test]
fn swing_cannot_cross_a_thin_obstacle_between_poses() {
    let mut sim = arena();
    let pivot = vec3(0.0, 1.0, -5.0);
    let mut door = prop(1, pivot, vec3(1.5, 0.8, 0.003), Kind::Swing(2.0));
    door.parts[0].center = Vec3::X * 1.5;
    let pin = pivot + Quat::from_rotation_y(-0.0165) * Vec3::X * 2.7;
    sim.w.props = vec![door, prop(2, pin, Vec3::splat(0.004), Kind::Fixed)];
    sim.space.sync(&sim.w.props);
    assert!(!sim.mechanisms(0));
    assert_eq!(sim.w.props[0].yaw, 0.0);
}

#[test]
fn throwing_a_fragile_object_does_not_pulse_it() {
    let mut sim = arena();
    sim.w.props.push(prop(
        1,
        sim.eye() - Vec3::Z,
        Vec3::splat(0.2),
        Kind::Breakable,
    ));
    sim.space.sync(&sim.w.props);
    sim.interact(false);
    let bag = sim.w.bag.clone();
    for _ in 0..5 {
        sim.tick(Cmd {
            pulse: true,
            ..Cmd::default()
        });
    }
    assert!(sim.held.is_none() && !sim.w.props[0].broken);
    assert_eq!(bag, sim.w.bag);
}

#[test]
fn failed_retry_keeps_the_valid_position() {
    let mut sim = arena();
    let here = sim.w.body.feet;
    let start = Vec3::X * 20.0;
    sim.route.start = Some(start);
    sim.w
        .props
        .push(prop(1, start, Vec3::splat(6.0), Kind::Fixed));
    sim.space.sync(&sim.w.props);
    sim.retry();
    assert!(!sim.running);
    assert_eq!(sim.w.body.feet, here);
    assert!(sim.space.clear(here, sim.w.body.height));
}

#[test]
fn turn_and_air_acceleration_agree_across_render_rates() {
    let run = |batch| {
        let mut sim = arena();
        sim.travel(Vec3::Y * 15.0, 0.0).unwrap();
        let mut turn = crate::Steering::default();
        let mut i = window::Input::default();
        i.press(window::Button::Key(window::KeyCode::ArrowRight));
        i.cursor_delta = [batch as f32, 0.0];
        for _ in 0..100 / batch {
            turn.sample(&Default::default(), &i);
            for n in (1..=batch).rev() {
                turn.turn(&mut sim, n);
                sim.tick(Cmd {
                    fwd: 1.0,
                    ..Cmd::default()
                });
            }
        }
        sim.w.body
    };
    let (a, b) = (run(1), run(5));
    assert!(a.yaw > 2.5 && a.feet.distance(b.feet) < 0.001 && a.vel.distance(b.vel) < 0.001);
}

#[test]
fn aimed_door_beats_parcel_and_undo_cannot_bury_it() {
    let mut sim = arena();
    let mut editor = Editor::default();
    let shelf = prop(1, sim.eye() - Vec3::Z * 1.38, Vec3::splat(0.6), Kind::Fixed);
    sim.room.props.push(shelf.clone());
    sim.w.props.push(shelf);
    sim.space.sync(&sim.w.props);
    sim.selected = Some(1);
    editor.apply(&mut sim, Edit::Remove, 1).unwrap();
    let case = sim
        .w
        .bag
        .items
        .iter()
        .find(|i| i.cargo == Cargo::Case)
        .unwrap()
        .id;
    assert!(sim.drop_item(case));
    editor.undo(&mut sim, false);
    assert_eq!(sim.floor_item(), Some(case));
    assert!(sim.w.reset_layout(&sim.room).is_err());
    let mut door = prop(
        2,
        sim.eye() + Vec3::Z,
        Vec3::splat(0.25),
        Kind::Slide(Vec3::X),
    );
    door.active = false;
    sim.w.props.push(door);
    sim.space.sync(&sim.w.props);
    sim.w.body.yaw = std::f32::consts::PI;
    sim.interact(false);
    assert!(sim.w.props.iter().any(|p| p.id == 2 && p.active));
    assert!(matches!(
        sim.w.bag.get(case).unwrap().place,
        Place::Floor(_)
    ));
}

#[test]
fn edits_fence_rewind_and_reconnect_stops_timing() {
    let mut sim = arena();
    let mut menu = crate::menu::Menu::default();
    sim.tick(Cmd {
        mark: true,
        ..Cmd::default()
    });
    menu.activate(&mut sim, crate::menu::Op::Build, 1);
    let edited = sim.w.avatar;
    sim.tick(Cmd {
        recall: true,
        ..Cmd::default()
    });
    sim.tick(Cmd {
        rewind: true,
        ..Cmd::default()
    });
    assert_eq!(sim.w.avatar, edited);
    sim.running = true;
    sim.w.sync = 0.1;
    sim.w.orbs.push(crate::sim::Orb {
        p: sim.w.body.feet + Vec3::Y,
        v: Vec3::ZERO,
        color: 0,
        life: 1.0,
    });
    sim.opponents();
    assert!(!sim.running);
}

#[test]
fn sweeps_keep_the_same_wall_and_ramp_as_sight() {
    let wall = block(Vec3::NEG_Z * 8.0, vec3(1.0, 3.0, 0.01));
    let mut bank = block(Vec3::X * 8.0, vec3(1.8, 0.12, 4.0));
    bank.rot = Quat::from_rotation_x(1.04);
    let room = Room {
        blocks: vec![wall, bank],
        ..Room::default()
    };
    let space = Space::new(&room);
    let d = Vec3::NEG_Z * 200.0;
    let ray = space.ray(Vec3::ZERO, d);
    let sweep = space.sweep(Vec3::ZERO, d, Vec3::splat(-WIDTH), Vec3::splat(WIDTH), 0);
    assert!(ray.blocked && sweep.blocked);
    assert!((sweep.end.z - ray.end.z - WIDTH).abs() < 0.002);
    let face = space.ray(bank.center + Vec3::Y * 4.0, Vec3::NEG_Y * 8.0);
    assert!(face.blocked && face.normal.y < surf::body::STANDABLE);
    assert!(face.normal.dot(bank.rot * Vec3::Y) > 0.999);
}

#[test]
fn air_strafe_and_chained_jumps_preserve_forward_motion() {
    let mut sim = arena();
    sim.mover.vel = units(Vec3::NEG_Z * 12.0);
    sim.mover.ground = Some(Vec3::Y);
    let jump = Cmd {
        jump: true,
        ..Cmd::default()
    };
    sim.tick(jump);
    assert!(sim.w.body.vel.y > 0.0);
    let v = sim.w.body.vel;
    sim.tick(Cmd { side: 1.0, ..jump });
    assert!(sim.w.body.vel.x > v.x);
    assert!((v.z - sim.w.body.vel.z).abs() < 0.01);
    let mut hops = 1;
    for _ in 0..320 {
        let was_falling = sim.w.body.vel.y <= 0.0;
        sim.tick(jump);
        if was_falling && sim.w.body.vel.y > 0.0 {
            hops += 1;
        }
        assert!(sim.w.speed() > 11.9);
        assert!(sim.w.body.feet.y >= 0.0);
    }
    assert!(hops > 2);
    assert_eq!(sim.w.rules.movement().interval(), 0.01);
    assert!(sim.mover.hspeed() * U2M >= 11.9);
}

#[test]
fn scripted_play_is_repeatable_and_effect_storage_is_bounded() {
    let run = || {
        let mut sim = arena();
        sim.w.rules.mode = Mode::Sandbox;
        sim.w.rules.bots = 1;
        sim.population();
        let mut tags = 0;
        for _ in 0..750 {
            if let Some(b) = sim.w.bots.first() {
                let delta = b.feet + Vec3::Y - sim.eye();
                sim.w.pitch = delta.normalize_or_zero().y.asin();
                sim.w.body.yaw = delta.x.atan2(-delta.z);
            }
            sim.tick(Cmd {
                pulse: true,
                ..Cmd::default()
            });
            tags += usize::from(sim.linked > 0.9);
            assert!(sim.particles.len() <= 384 && sim.w.orbs.len() <= 80);
        }
        assert!(tags > 0 && sim.w.resets > 1);
        (
            sim.w.points,
            sim.w.body.feet,
            sim.w.bots.first().map(|b| b.feet),
        )
    };
    assert_eq!(run(), run());
}

#[test]
fn case_and_contents_are_conserved_through_a_physical_drop() {
    let mut sim = arena();
    let case = sim
        .w
        .bag
        .items
        .iter()
        .find(|i| i.cargo == Cargo::Case)
        .copied()
        .unwrap();
    let inside = sim
        .w
        .bag
        .items
        .iter()
        .find(|i| i.bin() == Some(Bin::Case(case.id)))
        .copied()
        .unwrap();
    assert!(sim.drop_item(case.id));
    assert!(!sim.w.bag.carried(inside));
    assert!(!sim.drop_item(case.id));
    let package = sim
        .w
        .props
        .iter()
        .find(|p| p.id == case.parcel_id())
        .unwrap();
    let start = package.pos;
    for _ in 0..100 {
        sim.tick(Cmd::default());
    }
    let p = sim
        .w
        .props
        .iter()
        .find(|p| p.id == case.parcel_id())
        .unwrap()
        .pos;
    assert!(p.y < start.y && p.y > 0.0);
    let saved = ron::ser::to_string(&sim.w).unwrap();
    let loaded: World = ron::from_str(&saved).unwrap();
    assert!(crate::save::valid(&loaded));
    assert_eq!(loaded.look(), sim.w.look());
    assert_eq!(loaded.bag, sim.w.bag);
    sim.replace(loaded, sim.mover, sim.held, sim.reach).unwrap();
    sim.travel(p + Vec3::Z, 0.0).unwrap();
    sim.w.pitch = (p - sim.eye()).normalize().y.asin();
    sim.interact(false);
    assert!(sim.w.bag.carried(inside));
    assert_eq!(sim.w.bag.get(inside.id), Some(inside));
    assert!(!sim.w.props.iter().any(|p| p.id == case.parcel_id()));
}

#[test]
fn loadout_recall_moves_real_devices_or_nothing() {
    use crate::items::Loadout;
    let mut bag = Bag {
        slot: 2,
        ..Bag::default()
    };
    let kit = Loadout::capture(&bag);
    let old = bag.dock(2).unwrap();
    let spare = bag
        .items
        .iter()
        .find(|i| i.bin() == Some(Bin::Pack) && matches!(i.cargo, Cargo::Pulse(_)))
        .copied()
        .unwrap();
    assert!(bag.transfer(spare.id, old.place, false));
    bag.scuff();
    let condition = bag.get(spare.id).unwrap().condition;
    bag.slot = 0;
    let count = bag.items.len();
    kit.apply(&mut bag).unwrap();
    assert_eq!(bag.slot, 2);
    assert_eq!(bag.dock(2), Some(old));
    assert_eq!(bag.get(spare.id).unwrap().condition, condition);
    assert_eq!(bag.items.len(), count);
    assert!(bag.transfer(old.id, Place::Floor(old.parcel_id()), false));
    let before = bag.clone();
    assert!(kit.apply(&mut bag).is_err());
    assert_eq!(bag, before);
}

#[test]
fn tap_survives_frames_without_steps() {
    use window::{Button, Input, KeyCode};
    let settings = crate::settings::Settings::default();
    let mut input = Input::default();
    let mut cmd = Cmd::default();
    input.press(Button::Key(KeyCode::Backspace));
    input.press(Button::Key(KeyCode::KeyW));
    cmd.poll(&settings, &input);
    input.release_all();
    input.seen();
    cmd.poll(&settings, &input);
    assert!(cmd.rewind && cmd.fwd > 0.0);
}

#[test]
fn rejected_moves_are_atomic_and_stacking_conserves_counts() {
    let mut bag = Bag::default();
    let old = bag.clone();
    let case = bag
        .items
        .iter()
        .find(|i| i.cargo == Cargo::Case)
        .unwrap()
        .id;
    for dest in [Bin::Case(case), Bin::Case(0), Bin::Quick(2)] {
        assert!(!bag.transfer(case, Place::Grid(dest, 0, 0), false));
    }
    assert!(!bag.transfer(case, Place::Grid(Bin::Pack, u8::MAX, 0), false));
    assert_eq!(bag, old);
    let total = |b: &Bag| b.items.iter().map(|i| i.count as usize).sum::<usize>();
    let mut cells = old.items.iter().filter(|i| i.cargo == Cargo::Charge);
    let from = cells.next().unwrap();
    let to = cells.next().unwrap();
    assert!(bag.transfer(from.id, to.place, false));
    assert_eq!(total(&bag), total(&old));
    assert!(bag.valid());
}

#[test]
fn restoring_a_checkpoint_restores_time_and_door_collision() {
    let mut sim = arena();
    let panel = Prop {
        id: 7,
        pos: vec3(0.0, 1.1, -2.0),
        kind: Kind::Slide(Vec3::X * 2.0),
        parts: vec![block(Vec3::ZERO, vec3(0.6, 1.1, 0.07))],
        ..Prop::default()
    };
    sim.w.props.push(panel);
    sim.space.sync(&sim.w.props);
    let t = sim.w.time;
    assert_eq!(sim.pointed(3.0), Some(7));
    sim.tick(Cmd {
        mark: true,
        interact: true,
        ..Cmd::default()
    });
    for _ in 0..100 {
        sim.tick(Cmd::default());
    }
    assert_eq!(sim.pointed(3.0), None);
    sim.tick(Cmd {
        recall: true,
        ..Cmd::default()
    });
    assert_eq!(sim.w.time, t);
    assert_eq!(sim.pointed(3.0), Some(7));
}

#[test]
fn grouping_elapsed_time_into_frames_does_not_change_fixed_motion() {
    use std::time::Duration;
    let run = |ms: u64| {
        let mut clock = window::Clock::new(100, 10);
        let mut sim = arena();
        let c = Cmd {
            fwd: 1.0,
            jump: true,
            ..Cmd::default()
        };
        for _ in 0..2000 / ms {
            for _ in 0..clock.advance(Duration::from_millis(ms)) {
                sim.tick(c);
            }
        }
        (sim.w.time, sim.w.body.feet, sim.w.body.vel)
    };
    let (ticks, feet, vel) = run(5);
    assert!(feet.z < -1.0 && vel.is_finite());
    assert_eq!(ticks, 200);
    assert_eq!(run(40), (ticks, feet, vel));
}

#[test]
fn looks_round_trip_and_invalid_content_is_rejected() {
    let mut dice = crate::items::Dice(0xaced);
    for _ in 0..32 {
        let look = crate::content::Look {
            avatar: dice.avatar(),
            gear: dice.gear(),
        };
        let encoded = ron::ser::to_string(&look).unwrap();
        let decoded: crate::content::Look = ron::from_str(&encoded).unwrap();
        assert!(decoded.valid());
        assert_eq!(decoded, look);
    }
    let mut world = arena().w;
    world.avatar.height = f32::NAN;
    assert!(!crate::save::valid(&world));
    let mut keys = crate::settings::Settings::default();
    assert!(keys.valid());
    assert!(keys.bind(0, window::KeyCode::KeyD));
    assert!(keys.valid());
}

#[test]
fn editor_undo_removes_created_collision_and_redo_restores_it() {
    let mut sim = arena();
    let mut tools = Editor::default();
    tools.apply(&mut sim, Edit::Place, 1).unwrap();
    let id = sim.selected.unwrap();
    assert_eq!(sim.pointed(10.0), Some(id));
    tools.undo(&mut sim, false);
    assert_eq!(sim.pointed(10.0), None);
    tools.undo(&mut sim, true);
    assert_eq!(sim.pointed(10.0), Some(id));
}
