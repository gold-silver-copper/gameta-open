//! Exercise the real single-site build, player trigger, damage stages and save path.
use std::{path::Path, sync::Arc};

use gunfight_sim::{
    Content, Event, Owner, checkpoint, hearing,
    items::{Item, Place},
    map::sandbox::{Opening, encounter},
    sight, weapon,
};

#[test]
fn a_pistol_hole_survives_reload_then_a_frag_opens_the_doorway() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data");
    let content = Arc::new(Content::load(&data).unwrap());
    for (site, seed) in [("home", 21), ("warehouse", 56)] {
        let mut world = encounter(
            content.clone(), seed, site, "kit.defender", "enemy.guard", 0, Opening::Defend,
        ).unwrap();
        let player = world.player.unwrap();
        for _ in 0..30 {
            world.step();
        }
        let p = world.people.get(player).unwrap();
        let from = p.at.truncate().extend(1.5);
        let to = p.intent.aim.extend(1.5);
        let way = (to - from).normalize();
        let hit = world.physics.scene()
            .walk_lazy((from, way, from.distance(to)), |_| true)
            .next().expect("defender faces a closed door");
        let owner = hit.owner;
        assert!(world.doors.iter().any(|d| Owner::Body(d.body) == owner));
        let leaf = world.physics.object(owner).unwrap();
        let intact: Vec<_> = leaf.voxels().map(|(v, _)| v).collect();
        let beyond = world.physics.scene()
            .walk_lazy((from, way, from.distance(to)), |o| o == owner)
            .last().unwrap().t_out;
        world.people.get_mut(player).unwrap().intent.trigger = true;
        world.step();
        assert!(world.events.iter().any(|e| matches!(e, Event::Shot { by, .. } if *by == player)));
        assert!(world.events.iter().any(|e| matches!(e,
            Event::Struck { by, at, material, energy_j, .. }
            if *by == player && *material == hit.matter.material && *energy_j > 0.
                && ((at - from).dot(way) - hit.t_in).abs() < 0.1
        )), "{site}: shot must strike the actual leaf");
        assert!(world.rounds.iter().any(|r| r.by == player && (r.at - from).dot(way) > beyond)
            || world.events.iter().any(|e| matches!(e, Event::Struck { at, .. }
                if (at - from).dot(way) > beyond + 0.1)), "{site}: shot must emerge");
        world.people.get_mut(player).unwrap().intent.trigger = false;
        world.step();
        let leaf = world.physics.object(owner).expect("a pistol hit should not remove the door");
        let holes: Vec<_> = intact.iter().filter(|&&v| leaf.get(v).is_none()).collect();
        assert!(!holes.is_empty() && holes.len() < intact.len() / 2, "{site}: local hole");
        let mut bytes = Vec::new();
        checkpoint::write(&world, &mut bytes).unwrap();
        drop(world);
        let mut world = checkpoint::read(content.clone(), bytes.as_slice()).unwrap();
        let leaf = world.physics.object(owner).unwrap();
        assert!(holes.iter().all(|&&v| leaf.get(v).is_none()));
        assert_eq!(leaf.len() + holes.len(), intact.len());

        // The leaf still provides cover off the shot line. Shorten only the
        // fuse to isolate a close blast from the grenade's unpredictable bounce.
        let ray = (from.with_z(1.0), to.with_z(1.0));
        assert!(!sight::clear(&world, ray, &[]));
        let loss = hearing::wall_db(&world, ray.0, ray.1);
        let frag = content.item_id("grenade.frag").unwrap();
        let grenade = world.items.insert(Item::new(frag, Place::Ground(from)));
        weapon::throw::throw(&mut world, player, grenade);
        world.items.get_mut(grenade).unwrap().lit = Some((world.steps, player));
        world.step();
        assert!(world.events.iter().any(|e| matches!(e, Event::Blast { item, .. } if *item == grenade)));
        assert!(!world.doors.iter().any(|d| Owner::Body(d.body) == owner));
        // A blasted leaf is still physical cover until it actually moves.
        for _ in 0..gunfight_sim::STEPS_PER_S {
            if sight::clear(&world, ray, &[]) {
                break;
            }
            world.step();
        }
        assert!(sight::clear(&world, ray, &[]), "{site}: blast must open the firing lane");
        assert!(hearing::wall_db(&world, ray.0, ray.1) < loss);
    }
}
