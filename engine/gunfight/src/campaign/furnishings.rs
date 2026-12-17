//! The map owns the wood and steel. Each searchable piece owns a real
//! inventory grid, filled once here, never when someone looks inside.

use super::block::{BODY_M, stands};
use crate::{
    Content,
    ids::Arena,
    items::{self, Item, Place},
    map::{
        dice::Rng,
        layout::{Laid, Prop},
    },
};

/// Dress spare corners, not thresholds. Each new piece has walking room
/// on all sides and keeps clear of every reserved standing place. Blocks
/// use their own room fitter instead.
pub(super) fn place(content: &Content, laid: &mut Laid, dice: &mut Rng) {
    let fixtures = &content.fixtures;
    for site in &laid.sites {
        let Some(theme) = content.plan.map.themes.get(&site.theme) else {
            continue;
        };
        let setting = theme.layout.name();
        let pieces: &[&str] = match setting {
            "home" => &["wardrobe", "nightstand", "armchair", "bookshelf", "plant"],
            "office" => &["filing", "lockers", "chair", "copier", "plant"],
            "market" => &["crate", "shop_shelf", "shop_counter", "barrel"],
            "warehouse" | "compound" | "cqb" => &["lockers", "crate", "pallet", "barrel", "drum"],
            "field" | "farm" | "village" => &["crate", "hay_bale", "barrel"],
            _ => &["crate", "pallet", "drum", "barrier"],
        };
        // Prefer indoor floors for domestic and office furniture.
        let rooms: Vec<_> = laid
            .zones
            .iter()
            .filter(|(b, name)| {
                site.bounds.contains(b.centre())
                    && *b != site.bounds
                    && theme.floors.iter().any(|(f, _)| f == name)
            })
            .collect();
        for &kind in pieces {
            for _ in 0..64 {
                let indoor = matches!(setting, "home" | "office");
                let room = rooms
                    .get(dice.below(rooms.len()))
                    .filter(|_| indoor)
                    .map_or(site.bounds, |(b, _)| *b);
                let at = room.point(1.0, dice);
                let prop = Prop {
                    kind: kind.into(),
                    at,
                    turn: dice.below(4) as u8,
                };
                let aisle = stands(fixtures, &prop).grown(0.8);
                if !site.bounds.contains(aisle.min)
                    || !site.bounds.contains(aisle.max)
                    || aisle.contains(laid.start)
                    || aisle.contains(site.entry)
                    || site.entries.iter().any(|p| aisle.contains(*p))
                    || site.spots.iter().any(|s| aisle.contains(s.at))
                    || laid
                        .doorways
                        .iter()
                        .any(|d| aisle.grown(d.width).contains(d.at))
                    || laid.pieces.iter().any(|p| aisle.overlaps(p.bounds))
                    || laid
                        .props
                        .iter()
                        .any(|p| aisle.overlaps(stands(fixtures, p)))
                {
                    continue;
                }
                laid.props.push(prop);
                break;
            }
        }
    }
}

fn goods(kind: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match kind {
        "filing" => (
            "container.cabinet",
            &[
                "med.bandage",
                "med.gauze_roll",
                "med.hemostatic",
                "med.field_dressing",
                "med.tourniquet",
            ],
        ),
        "wardrobe" => (
            "container.locker",
            &[
                "clothing.hoodie",
                "clothing.cargo_trousers",
                "clothing.hiking_boots",
                "pack.sling",
                "pack.day",
            ],
        ),
        "lockers" => (
            "container.locker",
            &[
                "rig.duty_belt",
                "clothing.work_gloves",
                "utility.ear_pro",
                "rig.light",
                "helmet.light",
                "grenade.smoke",
                "attach.suppressor_9",
                "attach.suppressor_45",
                "attach.red_dot",
                "attach.laser",
                "attach.angled_grip",
            ],
        ),
        "crate" => (
            "container.crate",
            &[
                "rig.toolbelt",
                "clothing.work_gloves",
                "med.bandage",
                "utility.ear_pro",
                "pack.duffel",
                "grenade.smoke",
                "attach.suppressor_556",
                "attach.compensator_556",
                "attach.flash_hider_ak",
                "attach.holo",
                "attach.vertical_grip",
                "attach.bipod",
            ],
        ),
        _ => return None,
    })
}

pub(super) fn stock(
    content: &Content,
    items: &mut Arena<Item>,
    laid: &Laid,
    dice: &mut Rng,
) -> Result<(), String> {
    let id = |name: &str| {
        content
            .item_id(name)
            .ok_or_else(|| format!("missing {name}"))
    };
    for prop in &laid.props {
        let Some((container, choices)) = goods(&prop.kind) else {
            continue;
        };
        let half = stands(&content.fixtures, prop).grown(-BODY_M).size() * 0.5;
        let place = Place::Fixture {
            at: prop.at.extend(0.85),
            half,
        };
        let owner = items.insert(Item::new(id(container)?, place));
        let mut picks = choices.to_vec();
        dice.shuffle(&mut picks);
        for name in picks.into_iter().take(1 + dice.below(2)) {
            let def = id(name)?;
            let slot = items::room(content, items, def, None, &[owner])
                .ok_or_else(|| format!("{name} doesn't fit in {container}"))?;
            items.insert(Item::new(def, slot));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_varies_with_seed_and_stays_in_its_theme() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Content::load(&data).unwrap();
        for kind in ["filing", "crate", "wardrobe", "lockers"] {
            let prop = Prop {
                kind: kind.into(),
                at: glam::Vec2::ZERO,
                turn: 0,
            };
            let laid = Laid {
                props: vec![prop],
                ..Default::default()
            };
            let (_, choices) = goods(kind).unwrap();
            let try_seed = |seed| {
                let mut arena = Arena::default();
                stock(&content, &mut arena, &laid, &mut Rng::new(seed)).unwrap();
                let items: Vec<_> = arena
                    .iter()
                    .filter_map(|(_, item)| {
                        let parent = item.place.within()?;
                        assert!(matches!(
                            arena.get(parent).unwrap().place,
                            Place::Fixture { .. }
                        ));
                        assert!(choices.contains(&content.item(item.def).unwrap().id.as_str()));
                        Some((item.def, item.place))
                    })
                    .collect();
                assert!((1..=2).contains(&items.len()));
                items
            };
            let first = try_seed(1);
            assert_eq!(first, try_seed(1));
            assert!((2..32).any(|s| try_seed(s) != first));
        }
    }
}
