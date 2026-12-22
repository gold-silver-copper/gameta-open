use super::*;
use crate::borrego_world::river::RiverMap;
use crate::borrego_world::surface::tests::rough_world;
use crate::borrego_world::{BAKE_SIZE, CELL, Form, WORLD_SIZE};

/// A dry desert fan falling gently (1.5 %) towards +z, with a steep ridge
/// west of x = -6 km where no town can stand.
fn fan_of(fall: f32) -> World {
    let mut world = rough_world();
    let n = BAKE_SIZE;
    for i in 0..n * n {
        let at = Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5) * CELL - WORLD_SIZE * 0.5;
        let ridge = if at.x < -6_000.0 {
            (-6_000.0 - at.x) * 0.3
        } else {
            0.0
        };
        world.height.put(i, 400.0 - fall * at.y + ridge);
        world.strata.put(i, 400.0);
    }
    world.water.data.fill(-12.0);
    world.cover.ground.fill(0);
    world.cover.plants.fill(0);
    for texel in world.cover.site.as_chunks_mut::<4>().0 {
        *texel = [0x88, 255, 20, 0];
    }
    world.rivers = RiverMap::empty(n * n);
    world.with_town(Vec2::new(-4_000.0, 1_000.0))
}

/// A fan falling as gently as most.
fn fan() -> World {
    fan_of(0.015)
}

/// Points along a street's centre line, away from its ends.
fn along(s: &Street, steps: usize) -> impl Iterator<Item = Vec2> + '_ {
    (1..steps).map(move |k| s.a.lerp(s.b, k as f32 / steps as f32))
}

/// The town stands on the flat fan, not the ridge, a dirt road leads from it
/// to the spot it was founded from, and the same world founds the same town.
#[test]
fn a_town_stands_on_gentle_ground_with_a_road_to_it() {
    let world = fan();
    let town = world.town().expect("a town on the fan");
    let near = Vec2::new(-4_000.0, 1_000.0);
    let off = town.centre().distance(near);
    assert!((900.0..=3_600.0).contains(&off), "{off}");
    for corner in [
        Vec2::new(-1.0, -1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, -1.0),
        Vec2::new(-1.0, 1.0),
    ] {
        let p = town.world(corner * town.half());
        assert!(p.x > -6_000.0, "town reaches the ridge at {p}");
    }
    let road_end = town
        .streets()
        .iter()
        .map(|s| s.distance(near))
        .fold(f32::MAX, f32::min);
    assert!(
        road_end < 30.0,
        "the nearest road ends {road_end} m from the spot"
    );
    // Main street runs across the fall of the land.
    assert!(town.along().y.abs() < 0.1, "{}", town.along());
    let again = fan();
    let other = again.town().expect("a town");
    assert_eq!(town.buildings(), other.buildings());
    assert_eq!(town.props(), other.props());
    assert!(town.buildings().len() > 150, "{}", town.buildings().len());
    let has = |u: Use| town.buildings().iter().any(|b| b.kind == u);
    for u in [
        Use::House,
        Use::Shop,
        Use::Station,
        Use::Motel,
        Use::Church,
        Use::School,
        Use::Trailer,
        Use::Tower,
    ] {
        assert!(has(u), "no {u:?}");
    }
}

/// Across every carriageway the ground is level with its centre (graded, on
/// a fan falling 1.5 %), a sidewalk stands a curb above its street, and the
/// ground says asphalt on paved streets and gravel on dirt ones.
#[test]
fn streets_are_graded_paved_and_curbed() {
    let world = fan();
    let town = world.town().expect("a town");
    let mut walks = 0;
    for s in town.streets() {
        let across = (s.b - s.a).normalize().perp();
        for p in along(s, 4) {
            let centre = world.height(p.x, p.y);
            for side in [-1.0f32, 1.0] {
                let q = p + across * side * (s.half - 0.6);
                let h = world.height(q.x, q.y);
                // Level across, but for the fan's own fall and a curb where
                // another street's sidewalk reaches in.
                assert!(
                    (h - centre).abs() < 0.015 * s.half + CURB + 1e-3,
                    "{p} {q}: {centre} {h}"
                );
            }
            let on = world.ground(p.x, p.y).shares;
            let crossing = town
                .streets()
                .iter()
                .filter(|o| o.distance(p) < o.half + o.walk + 1.5)
                .count();
            if crossing == 1 {
                if s.paved {
                    assert!(on.asphalt > 0.99, "{p}: {on:?}");
                } else {
                    assert!(on.gravel > 0.99 && on.asphalt < 0.01, "{p}: {on:?}");
                }
                if s.walk > 0.0 {
                    let w = p + across * (s.half + s.walk * 0.5 + 0.5);
                    let fall = world.base(w).height - world.base(p).height;
                    let up = world.height(w.x, w.y) - world.height(p.x, p.y) - fall;
                    let crossed = town
                        .streets()
                        .iter()
                        .filter(|o| o.distance(w) < o.half + o.walk + 1.5)
                        .count();
                    let padded = town.pads().iter().any(|pad| pad.signed_distance(w) < 1.5);
                    if crossed == 1 && !padded {
                        walks += 1;
                        assert!(
                            (up - CURB).abs() < 0.03,
                            "{w}: sidewalk {up} above the street"
                        );
                        assert!(world.ground(w.x, w.y).shares.concrete > 0.99);
                    }
                }
            }
        }
    }
    assert!(walks > 20, "{walks}");
    let asphalt = world.ground(town.centre().x, town.centre().y + 40.0);
    let earth = world.ground(-20_000.0, 20_000.0);
    assert!(asphalt.surface.rolling < earth.surface.rolling);
}

/// No building stands on a street or in another, every solid reaches the
/// ground under it, and every prop stands on the ground.
#[test]
fn buildings_and_props_stand_on_the_ground_clear_of_the_streets() {
    // As gentle as most sites, and nearly the steepest a town is founded on.
    for world in [fan(), fan_of(0.055)] {
        stands_on_the_ground_clear_of_the_streets(&world);
    }
}

fn stands_on_the_ground_clear_of_the_streets(world: &World) {
    let town = world.town().expect("a town");
    let footprint = |b: &Block| -> Vec<Vec2> {
        let r = b.right * b.half.x;
        let f = b.right.perp() * b.half.z;
        let c = Vec2::new(b.centre.x, b.centre.z);
        let mut points = vec![c];
        for (x, z) in [
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (1.0, 0.0),
            (-1.0, 0.0),
        ] {
            points.push(c + r * x * 0.98 + f * z * 0.98);
        }
        points
    };
    for (i, b) in town.buildings().iter().enumerate() {
        let main = b.blocks.first().expect("a main block");
        for p in footprint(main) {
            for s in town.streets() {
                assert!(
                    s.distance(p) > s.half,
                    "{:?} {i} stands on a street at {p}",
                    b.kind
                );
            }
            for (j, other) in town.buildings().iter().enumerate() {
                if j != i {
                    assert!(
                        !other.blocks.iter().any(|o| o.covers(p, -0.05)),
                        "{:?} {i} stands in {:?} {j} at {p}",
                        b.kind,
                        other.kind
                    );
                }
            }
        }
        for block in &b.blocks {
            let bottom = block.centre.y - block.half.y;
            if bottom < b.floor {
                for p in footprint(block) {
                    assert!(
                        bottom < world.height(p.x, p.y),
                        "{:?} {i} floats at {p}",
                        b.kind
                    );
                }
            }
        }
    }
    let on_ground = |p: Vec3| (world.height(p.x, p.z) - p.y).abs() < 0.01;
    for prop in town.props() {
        let ok = match prop {
            Prop::Fence { posts, .. } => posts.len() >= 2 && posts.iter().all(|p| on_ground(*p)),
            Prop::Wall { joints, .. } => joints.len() >= 2 && joints.iter().all(|p| on_ground(*p)),
            Prop::Pole { at, .. } | Prop::Sign { at, .. } | Prop::Mailbox { at, .. } => {
                on_ground(*at)
            }
            Prop::Barrel { at } | Prop::Barrier { at, .. } => on_ground(*at),
        };
        assert!(ok, "{prop:?}");
    }
    for &(a, b) in town.spans() {
        assert!(matches!(town.props().get(a), Some(Prop::Pole { .. })));
        assert!(matches!(town.props().get(b), Some(Prop::Pole { .. })));
    }
    assert!(town.spans().len() > 40);
}

/// Wild plants make way for streets and buildings; planted palms line the
/// main street, each found once.
#[test]
fn plants_make_way_and_palms_line_the_main_street() {
    let world = fan();
    let town = world.town().expect("a town");
    let plants: Vec<_> = world.plants_near(town.centre(), 700.0).collect();
    for plant in &plants {
        let at = Vec2::new(plant.at.x, plant.at.z);
        for s in town.streets() {
            assert!(s.distance(at) > s.half, "{plant:?} on a street");
        }
    }
    let palms = plants
        .iter()
        .filter(|p| p.form == Form::Palm && town.local(Vec2::new(p.at.x, p.at.z)).y.abs() < 12.0)
        .count();
    assert!(palms > 30, "{palms}");
    let first = plants.first().expect("plants");
    let at = Vec2::new(first.at.x, first.at.z);
    assert_eq!(world.plants_near(at, 1.0).filter(|p| p == first).count(), 1);
}

/// No span of wire runs further than the poles stand apart, and none reaches the ground.
#[test]
fn wires_run_pole_to_pole_above_the_ground() {
    let world = fan();
    let town = world.town().expect("a town");
    let pole = |i: usize| match town.props().get(i) {
        Some(Prop::Pole { at, height, .. }) => (*at, *height),
        other => panic!("not a pole: {other:?}"),
    };
    assert!(town.spans().len() > 40);
    for &(a, b) in town.spans() {
        let ((pa, ha), (pb, hb)) = (pole(a), pole(b));
        let length = Vec2::new(pa.x - pb.x, pa.z - pb.z).length();
        assert!(length < 50.0, "a span of {length} m");
        let (ta, tb) = (pa.y + ha - 2.6, pb.y + hb - 2.6);
        let mid = (pa + pb) * 0.5;
        let lowest = (ta + tb) * 0.5 - 0.025 * length;
        assert!(lowest - world.height(mid.x, mid.z) > 3.0);
    }
}

/// A house's driveway runs to its carport, on whichever side of the street the house is.
#[test]
fn driveways_lead_to_carports() {
    let world = fan();
    let town = world.town().expect("a town");
    let mut carports = 0;
    for b in town.buildings().iter().filter(|b| b.kind == Use::House) {
        for roof in &b.blocks {
            if matches!(roof.finish, Finish::Metal(_)) && roof.half.y < 0.1 {
                carports += 1;
                let c = Vec2::new(roof.centre.x, roof.centre.z);
                assert!(
                    town.pads()
                        .iter()
                        .any(|p| p.cover == Covering::Gravel && p.signed_distance(c) < 0.0),
                    "no driveway under the carport at {c}"
                );
            }
        }
    }
    assert!(carports > 5, "{carports}");
}

/// No cell has more street pieces filed than the curb sums keep room for.
#[test]
fn street_cells_fit_the_curb_sums() {
    let world = fan();
    let town = world.town().expect("a town");
    for z in -40..40 {
        for x in -40..40 {
            let p = town.centre() + Vec2::new(x as f32, z as f32) * 16.0;
            assert!(town.street_cells.at(p).len() <= MOST_NEAR, "{p}");
        }
    }
}
