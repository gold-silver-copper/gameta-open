use super::*;
use crate::save::valid_layout;
use crate::space::{Space, WIDTH};

#[test]
fn rooms_fit_the_editor_and_have_repeatable_prop_identities() {
    for build in [foundry, terminal] {
        let room = build();
        assert!(valid_layout(&room.props, &room.lights));
        assert!(
            room.blocks.iter().all(|b| b.center.is_finite()
                && b.half.min_element() > 0.0
                && b.rot.is_normalized())
        );
        assert!(room.blocks.len() <= 3000 && room.props.len() <= 400 && room.lights.len() <= 64);
        assert!(room.props.iter().map(|p| p.parts.len()).sum::<usize>() <= 3000);
        let again = build();
        assert!(
            room.props
                .iter()
                .map(|p| (p.id, &p.name, p.pos))
                .eq(again.props.iter().map(|p| (p.id, &p.name, p.pos)))
        );
        for p in &room.props {
            assert!(p.id < 1 << 31 && p.parts.iter().any(|b| b.solid));
            if let Kind::Switch(g) = p.kind {
                assert!(room.lights.iter().any(|l| l.group == g && l.power > 0.0));
            }
        }
        let surf = room.blocks.iter().filter(|b| {
            let normal = b.rot * Vec3::Y;
            b.solid && (0.3..0.69).contains(&normal.y) && b.half.x >= 9.0 && b.half.z >= 1.5
        });
        assert!(surf.count() >= 3);
    }
}

#[test]
fn starts_have_floor_and_headroom_and_first_robots_are_in_view() {
    for room in [foundry(), terminal()] {
        let space = Space::new(&room);
        let places = room.places.iter().map(|(name, p)| (name.as_str(), *p));
        let bots = room.bots.iter().map(|&p| ("robot", p));
        for (name, p) in places.chain(bots).chain([("spawn", room.spawn)]) {
            assert!(
                space.clear(p + Vec3::Y * 0.01, 2.1),
                "blocked {name} at {p}"
            );
            let foot = space.ray(p + Vec3::Y * 0.05, Vec3::NEG_Y * 0.12);
            assert!(
                foot.blocked && foot.normal.y > 0.7,
                "missing floor for {name} at {p}"
            );
        }
        let eye = room.spawn + Vec3::Y * 1.67;
        let forward = Quat::from_rotation_y(-room.yaw) * Vec3::NEG_Z;
        assert!(room.bots.len() >= 3);
        for &p in room.bots.iter().take(3) {
            let delta = p + Vec3::Y * 1.03 - eye;
            assert!(
                delta.normalize_or_zero().dot(forward) > 0.8 && !space.ray(eye, delta).blocked,
                "hidden robot at {p}"
            );
        }
    }
}

#[test]
fn lifts_are_targetable_and_have_room_for_a_standing_passenger() {
    for room in [foundry(), terminal()] {
        let space = Space::new(&room);
        let mut lifts = 0;
        for p in &room.props {
            let Kind::Lift(d) = p.kind else { continue };
            if d.y <= 0.0 {
                continue;
            }
            lifts += 1;
            let top = space.ray(p.pos + Vec3::Y, Vec3::NEG_Y);
            assert_eq!(top.id, p.id, "{} cannot be boarded", p.name);
            let lo = vec3(-WIDTH, 0.01, -WIDTH);
            let hi = vec3(WIDTH, 2.1, WIDTH);
            assert!(
                !space.sweep(top.end, d, lo, hi, p.id).blocked,
                "{} lacks clearance",
                p.name
            );
        }
        assert!(lifts > 0);
    }
}

#[test]
fn closing_the_entry_panel_really_changes_the_walkable_route() {
    for mut room in [foundry(), terminal()] {
        let mut space = Space::new(&room);
        let (panel, d) = room
            .props
            .iter_mut()
            .find_map(|p| match p.kind {
                Kind::Slide(d) if p.active => Some((p, d)),
                _ => None,
            })
            .expect("room needs an open sliding panel");
        let closed = panel.pos - d;
        let through = |space: &Space| {
            space.sweep(
                closed - Vec3::Z,
                Vec3::Z * 2.0,
                vec3(-WIDTH, 0.02, -WIDTH),
                vec3(WIDTH, 2.1, WIDTH),
                0,
            )
        };
        assert!(!through(&space).blocked);
        panel.pos = closed;
        space.update(panel);
        assert_eq!(through(&space).id, panel.id);
    }
}
