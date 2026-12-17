//! Contracts of the built room: valid data, real ground under every start
//! point, play in view at spawn, and the promised kinds of interaction.
use super::*;
use crate::save::valid_layout;
use crate::space::{Space, WIDTH};

fn grounded(space: &Space, p: Vec3) -> bool {
    space.ray(p + Vec3::Y * 0.05, Vec3::NEG_Y * 0.3).blocked
}

fn up(b: &Block) -> f32 {
    (b.rot * Vec3::Y).y
}

#[test]
fn layout_is_valid_and_within_budget() {
    let room = build();
    assert!(valid_layout(&room.props, &room.lights));
    assert!(
        room.props.iter().all(|p| p.id < 1 << 31),
        "the high id bit is reserved"
    );
    assert!(
        room.blocks
            .iter()
            .all(|b| b.center.is_finite() && b.half.min_element() > 0.0 && b.rot.is_normalized())
    );
    assert!(room.blocks.len() <= 3000, "{} blocks", room.blocks.len());
    assert!(room.props.len() <= 400, "{} props", room.props.len());
    assert!(room.props.iter().map(|p| p.parts.len()).sum::<usize>() <= 3000);
    assert!(room.lights.len() <= 64, "{} lights", room.lights.len());
}

#[test]
fn building_twice_gives_the_same_room() {
    let text = |r: &Room| {
        format!(
            "{:?}{:?}{:?}{:?}{:?}",
            r.blocks, r.props, r.lights, r.bots, r.places
        )
    };
    assert_eq!(text(&build()), text(&build()));
}

#[test]
fn every_start_point_is_clear_and_on_the_ground() {
    let room = build();
    let space = Space::new(&room);
    let starts = room
        .places
        .iter()
        .map(|(name, p)| (name.as_str(), *p))
        .chain(room.bots.iter().map(|p| ("bot", *p)));
    for (name, p) in starts.chain([("spawn", room.spawn)]) {
        assert!(
            space.clear(p + Vec3::Y * 0.01, 2.1),
            "{name} at {p} is obstructed"
        );
        assert!(grounded(&space, p), "{name} at {p} has no floor");
    }
    assert!(room.places.len() >= 8 && room.bots.len() >= 8);
}

#[test]
fn play_is_in_view_at_spawn() {
    let room = build();
    let space = Space::new(&room);
    let eye = room.spawn + Vec3::Y * 1.67;
    let seen = room
        .bots
        .iter()
        .filter(|b| !space.ray(eye, **b + Vec3::Y * 1.03 - eye).blocked)
        .count();
    assert!(seen >= 3, "only {seen} robot posts visible from spawn");
    // The open slider gives a walking line from spawn onto the balcony.
    let (lo, hi) = (vec3(-WIDTH, 0.02, -WIDTH), vec3(WIDTH, 1.8, WIDTH));
    let balcony = vec3(room.spawn.x, room.spawn.y, -0.9);
    assert!(
        !space
            .sweep(room.spawn + Vec3::Y * 0.01, balcony - room.spawn, lo, hi, 0)
            .blocked
    );
}

#[test]
fn loose_things_rest_on_something() {
    let room = build();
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
        assert!(under.blocked, "{} at {} floats", p.name, p.pos);
        assert!(
            p.parts.iter().any(|b| b.solid),
            "{} cannot be picked up",
            p.name
        );
    }
}

#[test]
fn the_promised_interactions_exist() {
    let room = build();
    let count = |f: fn(&Kind) -> bool| room.props.iter().filter(|p| f(&p.kind)).count();
    assert!(count(|k| matches!(k, Kind::Swing(_))) >= 20);
    assert!(count(|k| matches!(k, Kind::Slide(_))) >= 4);
    assert!(count(|k| matches!(k, Kind::Lift(_))) >= 1);
    assert!(count(|k| matches!(k, Kind::Breakable)) >= 15);
    assert!(count(|k| matches!(k, Kind::Loose)) >= 60);
    for p in &room.props {
        match p.kind {
            Kind::Switch(g) => assert!(
                room.lights.iter().any(|l| l.group == g),
                "switch {g} lights nothing"
            ),
            Kind::Lift(d) | Kind::Slide(d) => assert!(d.length() > 0.2, "{} goes nowhere", p.name),
            _ => {}
        }
        assert!(
            p.parts.iter().any(|b| b.solid) || matches!(p.kind, Kind::Fixed),
            "{} cannot be aimed at",
            p.name
        );
    }
}

#[test]
fn there_is_water_to_float_in_and_slants_to_surf() {
    let room = build();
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
    assert!(surf >= 4, "{surf} surf faces");
    assert!(banks >= 3, "{banks} walkable banks");
    assert!(water >= 2, "{water} pools");
    // Every tread of a core flight is really there, one riser above the
    // last, with standing headroom under the flight above.
    let space = Space::new(&room);
    for i in 0..8 {
        let n = i as f32;
        let tread = vec3(9.05, level(0) + (n + 1.0) * RISE, 5.6 - (n + 0.5) * GOING);
        assert!(
            space.ray(tread + Vec3::Y * 0.05, Vec3::NEG_Y * 0.1).blocked,
            "tread {i} missing at {tread}"
        );
        assert!(
            !space.ray(tread + Vec3::Y * 0.1, Vec3::Y * 2.0).blocked,
            "no headroom over tread {i}"
        );
    }
}
