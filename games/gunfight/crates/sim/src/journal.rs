//! A field journal reconstructed from the current visitor and readable maps.

use crate::{PersonId, World, atlas, calendar, content::items::Serving, needs, residents};

pub struct Section {
    pub title: &'static str,
    pub lines: Vec<String>,
}

fn provisions(world: &World, who: PersonId) -> Section {
    let mut lines = Vec::new();
    for (kind, name) in [(Serving::Water, "Water"), (Serving::Food, "Food")] {
        let (count, nearby) = needs::provisions(world, who, kind);
        let extra = match (count, nearby) {
            (_, false) => "",
            (0, true) => " - some nearby",
            (_, true) => " - more nearby",
        };
        lines.push(format!("{name}: {count} carried{extra}"));
    }
    Section {
        title: "Provisions (portions)",
        lines,
    }
}

fn maps(world: &World, who: PersonId) -> Option<Section> {
    let mut marks: Vec<_> = atlas::readable(world, who)
        .into_iter()
        .flat_map(|sheet| atlas::marks(world, sheet).iter().rev())
        .collect();
    if marks.is_empty() {
        return None;
    }
    // Stable ties keep carried sheets first, newest pencil strokes first.
    marks.sort_by_key(|m| std::cmp::Reverse(m.step));
    let lines = marks
        .into_iter()
        .take(6)
        .map(|m| {
            if let atlas::Sign::Text { parcel, .. } = m.sign {
                return format!(
                    "Last text: {} at map no. {}",
                    m.sign.name(),
                    usize::from(parcel) + 1
                );
            }
            format!(
                "{} - {} at {}, {} m",
                atlas::dated(m.step),
                m.sign.name(),
                m.at.x.round() as i32,
                m.at.y.round() as i32
            )
        })
        .collect();
    Some(Section {
        title: "Recent map marks",
        lines,
    })
}

/// No active reader, no journal. A sheet can change hands; a meeting cannot.
pub fn sections(world: &World) -> Vec<Section> {
    let Some((who, me)) = world.player.zip(world.me()) else {
        return Vec::new();
    };
    if !world.up(who) {
        return Vec::new();
    }
    let mut lines = vec![calendar::describe(world)];
    if me.health.bleed_hp_s() > 0.0 {
        lines.push("Bleeding".into());
    } else if !me.health.wounds.is_empty() {
        lines.push("Wounded".into());
    }
    lines.extend(me.needs.feelings().into_iter().map(String::from));
    if lines.len() == 1 {
        lines.push("No complaints".into());
    }
    let today = Section {
        title: "Today",
        lines,
    };
    let mut result = vec![today, provisions(world, who)];
    if let Some(lines) = residents::recollections(world) {
        result.push(Section {
            title: "People I've met",
            lines,
        });
    }
    result.extend(maps(world, who));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{body, items};
    use glam::{Vec2, Vec3};

    fn text(world: &World) -> String {
        sections(world)
            .into_iter()
            .flat_map(|s| s.lines)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn promise_runs_through_the_due_day() {
        let (mut world, _, _) = residents::traders();
        let due = calendar::day(world.steps) + 1;
        world.steps = 40 * 3600 - 1;
        assert!(text(&world).contains(&format!("by day {due}")));
        world.steps += 1;
        let after = text(&world);
        assert!(after.contains(&format!("Day {} 00:00", due + 1)));
        assert!(after.contains(&format!("Missed the day {due}")));
        assert!(!after.contains("Bring"));
    }

    #[test]
    fn trade_and_introduction_belong_only_to_the_visitor() {
        let (mut world, _, guest) = residents::traders();
        needs::stock(&mut world, guest).unwrap();
        world.steps += 24 * 3600;
        residents::greet(&mut world, guest).unwrap();
        let first = text(&world);
        assert!(first.contains("Met Test on day 1"));
        assert!(first.contains("Day 2: traded"));
        assert!(!first.contains("Bring"));
        world.player = None;
        assert!(sections(&world).is_empty());
        let next = body::spawn(&mut world, Vec3::Y, 0.0);
        world.player = Some(next);
        assert!(!text(&world).contains("Test"));
        residents::greet(&mut world, next).unwrap();
        let second = text(&world);
        assert!(second.contains("Met Test on day 2"));
        assert!(!second.contains("traded"));
    }

    #[test]
    fn count_remaining_portions_not_packages_or_floor_stock() {
        let (mut world, _, guest) = residents::traders();
        for _ in 0..2 {
            needs::stock(&mut world, guest).unwrap();
        }
        let bottles: Vec<_> = items::stowed(&world.items, guest)
            .filter(|(id, _)| world.def(*id).unwrap().provision().unwrap().kind == Serving::Water)
            .map(|(id, i)| (id, i.portions(&world.content).unwrap()))
            .collect();
        let [(a, full), (b, other)] = bottles[..] else {
            panic!("Expected two stowed bottles");
        };
        world.items.get_mut(a).unwrap().consumed = 1;
        assert!(text(&world).contains(&format!("Water: {} carried", full - 1 + other)));
        world.items.get_mut(b).unwrap().consumed = other;
        needs::supplies(&mut world, Vec3::Y).unwrap();
        assert!(text(&world).contains(&format!("Water: {} carried - more nearby", full - 1)));
        world.items.get_mut(a).unwrap().consumed = full;
        assert!(text(&world).contains("Water: 0 carried - some nearby"));
    }

    #[test]
    fn pencil_marks_require_access_to_the_sheet() {
        let (mut world, _, guest) = residents::traders();
        atlas::issue(&mut world, guest).unwrap();
        let sheet = atlas::readable(&world, guest)[0];
        for i in 0..7 {
            world.steps += 60;
            let at = Vec2::X * i as f32;
            atlas::mark(&mut world, guest, sheet, at, atlas::Sign::Warning).unwrap();
        }
        let first = text(&world);
        assert_eq!(first, text(&world));
        assert_eq!(first.matches("danger").count(), 6);
        assert!(first.contains("day 1 08:07 - danger"));
        assert!(!first.contains("08:01"));
        let next = body::spawn(&mut world, Vec3::Y, 0.0);
        world.player = Some(next);
        assert!(!text(&world).contains("danger"));
    }
}
