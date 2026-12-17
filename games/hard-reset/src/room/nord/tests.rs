//! Contracts of RESORT and CONCRETE, as `room::tests` holds them for BLOCK,
//! and the shape that makes each map itself.
use super::*;
use crate::save::valid_layout;
use crate::space::{Space, WIDTH};

fn maps() -> [(&'static str, Room); 2] {
    [("resort", resort()), ("concrete", concrete())]
}
fn up(b: &Block) -> f32 {
    (b.rot * Vec3::Y).y
}
fn open_sky(space: &Space, p: Vec3) -> bool {
    !space.ray(p + Vec3::Y * 1.9, Vec3::Y * 16.0).blocked
}

#[test]
fn layouts_are_valid_and_within_budget() {
    for (name, room) in maps() {
        assert!(valid_layout(&room.props, &room.lights), "{name}");
        assert!(
            room.props.iter().all(|p| p.id < 1 << 31),
            "{name}: the high id bit is reserved"
        );
        assert!(
            room.blocks.iter().all(|b| b.center.is_finite()
                && b.half.min_element() > 0.0
                && b.rot.is_normalized()),
            "{name}"
        );
        assert!(
            room.blocks.len() <= 3000,
            "{name}: {} blocks",
            room.blocks.len()
        );
        assert!(
            room.props.len() <= 400,
            "{name}: {} props",
            room.props.len()
        );
        assert!(
            room.props.iter().map(|p| p.parts.len()).sum::<usize>() <= 3000,
            "{name}"
        );
        assert!(
            room.lights.len() <= 64,
            "{name}: {} lights",
            room.lights.len()
        );
    }
}

#[test]
fn building_twice_gives_the_same_room_and_ids() {
    let text = |r: &Room| {
        format!(
            "{:?}{:?}{:?}{:?}{:?}",
            r.blocks, r.props, r.lights, r.bots, r.places
        )
    };
    assert_eq!(text(&resort()), text(&resort()));
    assert_eq!(text(&concrete()), text(&concrete()));
    let ids = |r: Room| {
        r.props
            .into_iter()
            .map(|p| p.id)
            .collect::<std::collections::HashSet<_>>()
    };
    assert!(ids(resort()).is_disjoint(&ids(concrete())));
}

#[test]
fn every_start_point_is_clear_and_on_the_ground() {
    for (map, room) in maps() {
        let space = Space::new(&room);
        let starts = room
            .places
            .iter()
            .map(|(name, p)| (name.as_str(), *p))
            .chain(room.bots.iter().map(|p| ("bot", *p)));
        for (name, p) in starts.chain([("spawn", room.spawn)]) {
            assert!(
                space.clear(p + Vec3::Y * 0.01, 2.1),
                "{map}: {name} at {p} is obstructed"
            );
            assert!(
                space.ray(p + Vec3::Y * 0.05, Vec3::NEG_Y * 0.3).blocked,
                "{map}: {name} at {p} has no floor"
            );
        }
        assert!(room.places.len() >= 8 && room.bots.len() >= 8, "{map}");
    }
}

#[test]
fn play_is_in_view_at_spawn_and_the_way_ahead_is_free() {
    for (map, room) in maps() {
        let space = Space::new(&room);
        let eye = room.spawn + Vec3::Y * 1.67;
        let ahead = vec3(room.yaw.sin(), 0.0, -room.yaw.cos());
        let seen = |b: &&Vec3| {
            (**b - room.spawn).dot(ahead) > 0.0
                && !space.ray(eye, **b + Vec3::Y * 1.03 - eye).blocked
        };
        let count = room.bots.iter().filter(seen).count();
        assert!(
            count >= 3,
            "{map}: only {count} robot posts in view from spawn"
        );
        let (lo, hi) = (vec3(-WIDTH, 0.02, -WIDTH), vec3(WIDTH, 1.8, WIDTH));
        assert!(
            !space
                .sweep(room.spawn + Vec3::Y * 0.01, ahead * 6.0, lo, hi, 0)
                .blocked,
            "{map}"
        );
    }
}

#[test]
fn loose_things_rest_on_something() {
    for (map, room) in maps() {
        let space = Space::new(&room);
        for p in room
            .props
            .iter()
            .filter(|p| matches!(p.kind, Kind::Loose | Kind::Breakable))
        {
            let under = space.sweep(
                p.pos + Vec3::Y * 0.02,
                Vec3::NEG_Y * 0.12,
                Vec3::ZERO,
                Vec3::ZERO,
                p.id,
            );
            assert!(under.blocked, "{map}: {} at {} floats", p.name, p.pos);
        }
    }
}

#[test]
fn the_promised_interactions_exist() {
    for (map, room) in maps() {
        let count = |f: fn(&Kind) -> bool| room.props.iter().filter(|p| f(&p.kind)).count();
        assert!(count(|k| matches!(k, Kind::Swing(_))) >= 15, "{map}");
        assert!(count(|k| matches!(k, Kind::Slide(_))) >= 3, "{map}");
        assert!(count(|k| matches!(k, Kind::Lift(_))) >= 1, "{map}");
        assert!(count(|k| matches!(k, Kind::Breakable)) >= 12, "{map}");
        assert!(count(|k| matches!(k, Kind::Loose)) >= 50, "{map}");
        assert!(count(|k| matches!(k, Kind::Switch(_))) >= 8, "{map}");
        for p in &room.props {
            match p.kind {
                Kind::Switch(g) => assert!(
                    room.lights.iter().any(|l| l.group == g),
                    "{map}: switch {g} lights nothing"
                ),
                Kind::Lift(d) | Kind::Slide(d) => assert!(
                    d.length() > 0.2 && (p.open == 1.0 || p.open == 0.0),
                    "{map}: {}",
                    p.name
                ),
                _ => {}
            }
            assert!(
                p.parts.iter().any(|b| b.solid),
                "{map}: {} cannot be aimed at",
                p.name
            );
        }
    }
}

#[test]
fn both_maps_have_surf_banks_and_water() {
    for (map, room) in maps() {
        let area = |b: &Block| b.half.x * b.half.z * 4.0;
        let surf = room
            .blocks
            .iter()
            .filter(|b| b.solid && (0.3..0.69).contains(&up(b)) && area(b) >= 40.0)
            .count();
        let banks = room
            .blocks
            .iter()
            .filter(|b| b.solid && (0.72..0.99).contains(&up(b)))
            .count();
        let water = room
            .blocks
            .iter()
            .filter(|b| b.mat == Mat::Water && !b.solid)
            .count();
        assert!(
            surf >= 2 && banks >= 4 && water >= 1,
            "{map}: {surf} surf faces, {banks} banks, {water} pools"
        );
    }
}

#[test]
fn resort_is_a_mountain_under_open_sky() {
    let room = resort();
    let space = Space::new(&room);
    let fall = |b: &Block| b.half.z * 2.0 * (1.0 - up(b) * up(b)).max(0.0).sqrt();
    assert!(
        room.blocks
            .iter()
            .any(|b| b.solid && (0.75..0.95).contains(&up(b)) && fall(b) >= 20.0)
    );
    // Skiing wants 20 m of fall in one floor; the spine's surf faces dip downhill.
    let dips = |b: &Block| (b.rot * Vec3::X).y.abs() > 0.3 && (0.3..0.69).contains(&up(b));
    assert!(room.blocks.iter().filter(|b| b.solid && dips(b)).count() >= 2);
    let rides: Vec<_> = room
        .props
        .iter()
        .filter(|p| matches!(p.kind, Kind::Lift(d) if d.y > 20.0))
        .collect();
    assert!(
        rides.len() >= 2
            && rides.iter().any(|p| p.open == 0.0)
            && rides.iter().any(|p| p.open == 1.0)
    );
    let heights = room.places.iter().map(|(_, p)| p.y);
    assert!(heights.clone().fold(f32::MIN, f32::max) - heights.fold(f32::MAX, f32::min) >= 25.0);
    assert!(
        room.places
            .iter()
            .filter(|(_, p)| open_sky(&space, *p))
            .count()
            >= 5
    );
}

// Keep every fixed collider. Leave unrelated prop physics and opponents
// out of the several thousand real movement ticks below.
fn rider() -> crate::sim::Sim {
    let mut room = concrete();
    room.props.clear();
    let lib = crate::content::Library::stock().unwrap();
    let mut sim = crate::sim::Sim::new(crate::maps::Map::Concrete, room, lib).unwrap();
    sim.w.rules.mode = crate::settings::Mode::Movement;
    sim.population();
    sim
}

#[test]
fn each_escalator_carries_an_idle_rider_onto_the_opposite_landing() {
    let mut sim = rider();
    for (edge, dir) in [(-28.0_f32, 1.0_f32), (-4.0, -1.0)] {
        for (z, start, level, end, goal) in [
            (-1.2, -0.4, depths::U, 7.5, depths::M),
            (1.2, 7.5, depths::M, -0.4, depths::U),
        ] {
            let at = |x: f32, y: f32| vec3(edge + dir * x, y, z);
            sim.travel(at(start, level), 0.0).unwrap();
            for _ in 0..1050 {
                sim.tick(Default::default());
            }
            let feet = sim.w.body.feet;
            assert!(sim.w.body.ground && (feet.y - goal).abs() < 0.01);
            assert!(
                feet.distance(at(end, goal)) < 0.5,
                "{feet} on lane {edge}, {z}"
            );
            for _ in 0..20 {
                sim.tick(Default::default());
            }
            assert!(sim.w.body.feet.distance(feet) < 0.001);
        }
    }
}

#[test]
fn ride_rewinds_resumes_and_transfers_speed_only_on_takeoff() {
    use crate::settings::Cmd;
    let mut sim = rider();
    sim.travel(vec3(-28.4, depths::U, -1.2), WEST).unwrap();
    for _ in 0..411 {
        sim.tick(Cmd::default());
    }
    let mid = sim.mover;
    let tick = sim.w.time;
    assert!(sim.w.body.ground && (-3.0..-1.0).contains(&sim.w.body.feet.y));
    sim.tick(Cmd {
        rewind: true,
        ..Cmd::default()
    });
    assert!(sim.w.body.feet.y > surf::body::metres(mid.pos).y);
    for _ in sim.w.time..tick {
        sim.tick(Cmd::default());
    }
    assert_eq!(sim.mover, mid);
    let saved = sim.w.clone();
    let before = saved.body.feet;
    for _ in 0..60 {
        sim.tick(Cmd {
            fwd: 1.0,
            walk: true,
            ..Cmd::default()
        });
    }
    assert!(sim.w.body.feet.x < before.x && sim.w.body.feet.y > before.y);
    sim.replace(saved, mid, None, 1.7).unwrap();
    sim.tick(Cmd::default());
    assert!(sim.w.body.feet.y < before.y);
    sim.tick(Cmd {
        jump: true,
        ..Cmd::default()
    });
    let launch = sim.w.body.vel;
    assert!(!sim.w.body.ground && launch.y > 0.0 && launch.x > 0.5);
    sim.tick(Cmd::default());
    assert!((sim.w.body.vel.x - launch.x).abs() < 0.001);
}

#[test]
fn held_jump_does_not_add_another_belt_speed_after_each_landing() {
    let mut sim = rider();
    let mut stationary = rider();
    stationary.room.escalators.clear();
    sim.travel(vec3(-28.4, depths::U, -1.2), WEST).unwrap();
    for _ in 0..180 {
        sim.tick(Default::default());
    }
    let hop = crate::settings::Cmd {
        jump: true,
        ..Default::default()
    };
    sim.tick(hop);
    for _ in 0..2 {
        assert!(!sim.w.body.ground);
        for _ in 0..150 {
            // Replay the same incoming tick on the fixed ramp. Surf can
            // legitimately turn some downward speed into downhill speed.
            stationary.mover = sim.mover;
            stationary.w.body = sim.w.body;
            sim.tick(hop);
            if sim.w.body.ground {
                break;
            }
        }
        assert!(sim.w.body.ground && sim.escalator_velocity().y < 0.0);
        stationary.tick(hop);
        assert!(stationary.w.body.ground);
        let impact = stationary.w.body.vel.x;
        sim.tick(hop);
        assert!(!sim.w.body.ground);
        assert!((sim.w.body.vel.x - impact).abs() < 0.001);
    }
}

#[test]
fn concrete_is_sealed_and_three_levels_deep() {
    let room = concrete();
    let space = Space::new(&room);
    for (name, p) in &room.places {
        assert!(!open_sky(&space, *p), "{name} at {p} is open to the sky");
    }
    for level in [0.0, -4.0, -8.0] {
        let here = |p: &Vec3| (p.y - level).abs() < 0.1;
        assert!(
            room.bots.iter().any(here) && room.places.iter().any(|(_, p)| here(p)),
            "nothing on level {level}"
        );
    }
}
