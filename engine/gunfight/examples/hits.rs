//! How many hits down a person (`people.ron`'s rules, through the game's
//! own `body::health::take`): each class and cartridge's ball round, and
//! each armour-piercing round, against each armour class: the torso from
//! the front (a shell's pellets all landing) and the head. Bleeding left
//! out; each cell a fresh person and fresh armour.
//!
//! The `hits` example (`hits > table.md`); `$ASSETS` names another assets
//! folder.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use glam::{Vec2, Vec3};
use gunfight_sim::{
    DefId, PersonId, World,
    body::{self, Part, health},
    content::items::{AmmoDef, ArmorKind, Load},
    items::{Item, Place, Wear},
    rounds::Hurt,
    weapon::muzzle_velocity,
};

/// One round's pellets on `part`, again until `person` is down: the rounds.
fn hits_to_down(
    world: &mut World,
    person: PersonId,
    part: Part,
    (hurt, pellets): (Hurt, u32),
) -> u32 {
    let down = world.content.people.health.down_hp;
    for n in 1..=60 {
        for _ in 0..pellets {
            let hit = health::Hit {
                by: None,
                part,
                damage: hurt.damage,
                threat: hurt.threat,
                local_way: Vec2::new(-1.0, 0.0),
            };
            health::take(world, person, hit, Vec2::ZERO);
        }
        if world.people.get(person).is_none_or(|p| p.health.hp <= down) {
            return n;
        }
    }
    61
}

/// The first item of each armour class among `kinds`.
fn classes(content: &gunfight_sim::Content, kinds: &[ArmorKind]) -> BTreeMap<String, DefId> {
    let mut out = BTreeMap::new();
    for (id, d) in content.items() {
        let Some(a) = d.armor().filter(|a| kinds.contains(&a.kind)) else {
            continue;
        };
        if let Some(c) = &a.class {
            out.entry(c.clone()).or_insert(id);
        }
    }
    out
}

/// `person` wearing `def`, a plate in a carrier's front.
fn wear(world: &mut World, person: PersonId, carrier: DefId, def: DefId) {
    let dressed = Place::Worn {
        person,
        on: Wear::Dressed,
    };
    let insert = world
        .content
        .item(def)
        .and_then(|d| d.armor())
        .is_some_and(|a| a.kind == ArmorKind::Insert);
    if insert {
        let c = world.items.insert(Item::new(carrier, dressed));
        world
            .items
            .insert(Item::new(def, Place::Mounted { parent: c, slot: 0 }));
    } else {
        world.items.insert(Item::new(def, dressed));
    }
}

/// The table of `rows` against the classes of `armour`, on `part`.
fn table(
    world: &mut World,
    (title, part): (&str, Part),
    rows: &[(String, Hurt, u32)],
    (armour, carrier): (&BTreeMap<String, DefId>, DefId),
) -> Result<(), String> {
    let names: Vec<&str> = armour.keys().map(String::as_str).collect();
    println!("\n{title}\n\n| round | none | {} |", names.join(" | "));
    println!("|---|---|{}", "---|".repeat(names.len()));
    for (label, hurt, pellets) in rows {
        let mut row = format!("| {label} |");
        for def in std::iter::once(None).chain(armour.values().map(Some)) {
            let person = body::spawn(world, Vec3::ZERO, 0.0);
            if let Some(def) = def {
                wear(world, person, carrier, *def);
            }
            row.push_str(&format!(
                " {} |",
                hits_to_down(world, person, part, (*hurt, *pellets))
            ));
        }
        println!("{row}");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let assets = std::env::var_os("ASSETS").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../games/gunfight/assets"
            ))
        },
        PathBuf::from,
    );
    let content = Arc::new(gunfight_sim::Content::load(&assets.join("data"))?);
    let of_load = |cartridge: &str, load: Load| -> Option<&AmmoDef> {
        content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == cartridge && a.load == load)
    };
    let hurt = |ammo: &AmmoDef, barrel: f32| {
        (
            Hurt::of(&content, ammo, muzzle_velocity(&content, ammo, barrel)),
            ammo.pellets.max(1),
        )
    };
    let mut rows: Vec<(String, Hurt, u32)> = Vec::new();
    let mut seen = BTreeMap::new();
    for (_, d) in content.items() {
        let Some(w) = d.weapon() else { continue };
        if seen
            .insert((format!("{:?}", w.class), w.cartridge.clone()), ())
            .is_some()
        {
            continue;
        }
        let shell = [Load::Ball, Load::Buck]
            .iter()
            .find_map(|l| of_load(&w.cartridge, *l));
        let Some(ammo) = shell else { continue };
        let (h, p) = hurt(ammo, w.barrel_length_m.max(0.1));
        rows.push((format!("{:?} {}", w.class, w.cartridge), h, p));
    }
    let mut cartridges: Vec<&String> = content.people.rounds.keys().collect();
    cartridges.sort();
    for c in cartridges {
        for (load, name) in [(Load::Ap, "AP"), (Load::Slug, "slug")] {
            if let Some(ammo) = of_load(c, load) {
                let (h, p) = hurt(ammo, 0.4);
                rows.push((format!("{name} {c}"), h, p));
            }
        }
    }
    let carrier = content.item_id("carrier.light").ok_or("no carrier.light")?;
    let mut world = gunfight_sim::map::world(content.clone(), 1, None)?;
    let torso = classes(&content, &[ArmorKind::Soft, ArmorKind::Insert]);
    let head = classes(&content, &[ArmorKind::Helmet, ArmorKind::Mask]);
    table(
        &mut world,
        ("Hits to down, torso from the front", Part::Torso),
        &rows,
        (&torso, carrier),
    )?;
    table(
        &mut world,
        ("Hits to down, head from the front", Part::Head),
        &rows,
        (&head, carrier),
    )?;
    Ok(())
}
