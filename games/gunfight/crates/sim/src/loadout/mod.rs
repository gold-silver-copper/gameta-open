//! A person's loadout, drawn per seed from the item data by its kit
//! (`kits.ron`): its clothes, armour, rig and pack; its guns of the classes
//! and tags the kit asks for, none above its tier (drawn from the kit's
//! range, and raised by the world's `gear_tier`), each with parts on its
//! sockets and fed with what fits it; its spare feeds and what it carries
//! stowed; its keys bound.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{
    body::Team,
    bots::{GunDraw, Kit},
    content::{
        Content, ItemDef,
        items::{Category, FireMode, GunClass, Layer, Load, Region, SocketDef, WeaponDef},
        plan::Span,
    },
    ids::{DefId, ItemId, PersonId},
    items::{self, Item, Place, Wear},
    map::dice::{Rng, Roll},
    world::World,
};

/// `gunfight.ron`'s `loadout`.
#[derive(Debug, Clone, Deserialize)]
pub struct LoadoutPlan {
    /// The player's kit (`kits.ron`).
    pub player_kit: String,
    /// Full magazines stowed beside the seated one (a gun loaded by hand:
    /// as many loads of loose rounds).
    pub spare_feeds: Span,
    /// How a bot fights with each class of gun.
    pub fight: BTreeMap<GunClass, FightRow>,
    /// What each side wears to tell its own (a kit's `armour.armband` the
    /// chance it does).
    pub armbands: Armbands,
}

/// Each side's armbands.
#[derive(Debug, Clone, Deserialize)]
pub struct Armbands {
    pub player: SideBands,
    pub hostile: SideBands,
}

/// A side's armbands: one colour of these (an item id each) and one choice
/// of limbs, both drawn by the map's seed, so a side wears one way.
#[derive(Debug, Clone, Deserialize)]
pub struct SideBands {
    pub items: Vec<String>,
    pub limbs: Vec<(Vec<Region>, f32)>,
}

impl Armbands {
    fn of(&self, team: Team) -> &SideBands {
        match team {
            Team::Player => &self.player,
            Team::Hostile => &self.hostile,
        }
    }
}

/// How a bot fights with a class of gun: the range it closes to and the one
/// it keeps (m), how long it holds the trigger of an automatic (s), and its
/// time between shots times what.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FightRow {
    pub engage_m: f32,
    pub ideal_m: f32,
    pub burst_s: f32,
    pub refire: f32,
}

impl LoadoutPlan {
    pub(crate) fn problem(&self) -> Option<String> {
        if self.spare_feeds.0 > self.spare_feeds.1 {
            return Some("loadout: least above most".into());
        }
        let bad = self
            .fight
            .values()
            .any(|r| !(r.engage_m > 0.0 && r.ideal_m > 0.0 && r.burst_s >= 0.0 && r.refire > 0.0));
        bad.then(|| "loadout.fight: ranges and refire above 0, burst_s at least 0".into())
    }
}

/// Every kit can draw a gun, and every gun, round and piece of armour in the
/// data can be used: each gun's feed and cartridge exist, its required
/// sockets come filled, every cartridge has a rule, every armour class one.
pub(crate) fn check(content: &Content) -> Result<(), String> {
    let kit = &content.plan.loadout.player_kit;
    content
        .kit(kit)
        .ok_or_else(|| format!("loadout.player_kit: {kit}: no such kit"))?;
    for (_, def) in content.items() {
        if let Some(w) = def.weapon() {
            check_gun(content, def, w)?;
        }
        if let Some(a) = def.ammo()
            && !content.people.rounds.contains_key(&a.cartridge)
        {
            return Err(format!("{}: cartridge {} has no rule", def.id, a.cartridge));
        }
        if let Some(class) = def.armor().and_then(|a| a.class.as_ref())
            && !content.people.armour.contains_key(class)
        {
            return Err(format!("{}: armour class {class} has no rule", def.id));
        }
    }
    let bands = &content.plan.loadout.armbands;
    for side in [&bands.player, &bands.hostile] {
        for id in &side.items {
            let band = content
                .item_id(id)
                .and_then(|d| content.item(d)?.worn.as_ref());
            if !band.is_some_and(|w| w.layer == Layer::Band) {
                return Err(format!(
                    "loadout.armbands: {id}: no such item worn as a band"
                ));
            }
        }
        let limb = |r: &Region| items::ops::band_part(*r).is_some();
        if side.items.is_empty() || side.limbs.iter().any(|(l, _)| !l.iter().all(limb)) {
            return Err("loadout.armbands: a side with no items, or limbs not arms or legs".into());
        }
    }
    for kit in &content.kits {
        let first = kit
            .guns
            .first()
            .ok_or_else(|| format!("{}: no gun", kit.id))?;
        if pick_gun(content, first, f32::MAX, &mut Rng::new(1)).is_none() {
            return Err(format!("{}: no gun of its classes and tags", kit.id));
        }
    }
    Ok(())
}

fn check_gun(content: &Content, def: &ItemDef, w: &WeaponDef) -> Result<(), String> {
    let fits_mag = |d: &ItemDef| {
        d.magazine().is_some_and(|m| {
            w.magazine_family.as_deref() == Some(&m.family) && m.cartridge == w.cartridge
        })
    };
    if w.magazine_family.is_some() && !content.items().any(|(_, d)| fits_mag(d)) {
        return Err(format!("{}: no magazine of its family", def.id));
    }
    if !content
        .items()
        .any(|(_, d)| d.ammo().is_some_and(|a| a.cartridge == w.cartridge))
    {
        return Err(format!("{}: no rounds of {}", def.id, w.cartridge));
    }
    if let Some(s) = w.sockets.iter().find(|s| s.required && s.default.is_none()) {
        return Err(format!("{}: required socket {} comes empty", def.id, s.id));
    }
    let row = content.plan.loadout.fight.get(&w.class);
    row.ok_or_else(|| format!("loadout.fight: no row for {:?}", w.class))
        .map(|_| ())
}

/// `person` given a loadout drawn from `kit`: its side and look, dressed,
/// armed (the kit's first gun in its hands, the rest slung), stowed, its
/// keys bound. The gun in its hands.
pub fn issue(world: &mut World, person: PersonId, kit: &str, seed: u32) -> Result<ItemId, String> {
    let content = world.content.clone();
    let mut dice = Rng::new(u64::from(seed));
    let own = content
        .kit(kit)
        .ok_or_else(|| format!("{kit}: no such kit"))?;
    let tier = dice.between(own.tier.0, own.tier.1) + world.gear_tier;
    if let Some(p) = world.people.get_mut(person) {
        p.team = own.team;
        p.look = content.look_of(&own.look).unwrap_or_default();
    }
    dress(world, person, own, &mut dice);
    armour(world, person, own, tier, &mut dice);
    let mut guns = own
        .guns
        .iter()
        .enumerate()
        .filter_map(|(n, draw)| (n == 0 || dice.chance(draw.chance)).then_some(draw));
    let first = guns.next().ok_or_else(|| format!("{kit}: no gun"))?;
    let rest: Vec<&GunDraw> = guns.collect();
    let first = pick_gun(&content, first, tier, &mut dice)
        .ok_or_else(|| format!("{kit}: no gun of its classes and tags"))?;
    let gun = arm(
        world,
        person,
        first,
        Place::Hands(person),
        (own, tier),
        &mut dice,
    )
    .ok_or_else(|| format!("{kit}: its gun could not be fed"))?;
    let mut slung = Vec::new();
    for (n, draw) in (0u8..).zip(rest) {
        let Some(def) = pick_gun(&content, draw, tier, &mut dice) else {
            continue;
        };
        let place = Place::worn(person, Wear::Slung(n + 1));
        slung.extend(arm(world, person, def, place, (own, tier), &mut dice));
    }
    for &(category, span) in &own.carried {
        for _ in 0..dice.count(span) {
            if let Some(def) = pick(&content, category, &[], tier, &mut dice) {
                put_away(
                    world,
                    person,
                    Item::new(def, Place::Ground(glam::Vec3::ZERO)),
                );
            }
        }
    }
    for g in std::iter::once(gun).chain(slung.iter().copied()) {
        items::ops::park(world, g);
    }
    armbands(world, person, own, seed);
    crate::tasks::bind(world, person, gun, &slung);
    Ok(gun)
}

/// One item of `category` with one of `tags` (none asked: any), not above
/// `tier`, or the lowest of them if none is that low; a smoke grenade (no
/// smoke yet) never.
fn pick(
    content: &Content,
    category: Category,
    tags: &[String],
    tier: f32,
    dice: &mut Rng,
) -> Option<DefId> {
    let fits: Vec<(DefId, &ItemDef)> = content
        .items()
        .filter(|(_, d)| d.category() == category && tagged(d, tags))
        .filter(|(_, d)| {
            d.grenade()
                .is_none_or(|g| g.kind != crate::content::items::GrenadeKind::Smoke)
        })
        .collect();
    within(fits, tier, dice, |_| 1.0)
}

fn tagged(def: &ItemDef, tags: &[String]) -> bool {
    tags.is_empty() || tags.iter().any(|t| def.tags.contains(t))
}

/// One of `fits` not above `tier`, by `weight`; the lowest tier's if none is.
fn within(
    fits: Vec<(DefId, &ItemDef)>,
    tier: f32,
    dice: &mut Rng,
    weight: impl Fn(&ItemDef) -> f32,
) -> Option<DefId> {
    let least = fits
        .iter()
        .map(|(_, d)| d.tier)
        .fold(f32::INFINITY, f32::min);
    let top = tier.max(least);
    dice.by_weight(
        fits.iter()
            .filter(|(_, d)| d.tier <= top)
            .map(|(id, d)| (*id, weight(d))),
    )
}

/// A gun of `draw`'s classes (by their weights) and tags, not above `tier`.
fn pick_gun(content: &Content, draw: &GunDraw, tier: f32, dice: &mut Rng) -> Option<DefId> {
    // The classes with a gun to draw, by their weights.
    let of = |class: GunClass| -> Vec<(DefId, &ItemDef)> {
        content
            .items()
            .filter(|(_, d)| d.weapon().is_some_and(|w| w.class == class) && tagged(d, &draw.tags))
            .collect()
    };
    let classes = draw
        .classes
        .iter()
        .filter(|(c, _)| !of(*c).is_empty())
        .copied();
    let class = dice.by_weight(classes)?;
    within(of(class), tier, dice, |_| 1.0)
}

/// `person` dressed from its kit's clothes: a top, trousers, boots; gloves
/// and a hat by chance, each by the kit's tags.
fn dress(world: &mut World, person: PersonId, kit: &Kit, dice: &mut Rng) {
    let content = world.content.clone();
    let on = |region: Region, d: &ItemDef| {
        d.category() == Category::Clothing
            && tagged(d, &kit.clothes)
            && d.worn.as_ref().is_some_and(|w| w.covers.contains(&region))
    };
    let top = |d: &ItemDef| {
        on(Region::Torso, d)
            && !d
                .worn
                .as_ref()
                .is_some_and(|w| w.covers.contains(&Region::LeftLeg))
    };
    let legs = |d: &ItemDef| on(Region::LeftLeg, d) && !on(Region::Torso, d);
    let feet = |d: &ItemDef| on(Region::LeftFoot, d);
    let hands = |d: &ItemDef| on(Region::LeftHand, d);
    let head = |d: &ItemDef| on(Region::Head, d) && !on(Region::LeftArm, d);
    let mut wear = |test: &dyn Fn(&ItemDef) -> bool, chance: f32| -> Option<DefId> {
        if !dice.chance(chance) {
            return None;
        }
        let fits = content
            .items()
            .filter(|(_, d)| test(d))
            .map(|(id, _)| (id, 1.0));
        let def = dice.by_weight(fits)?;
        world
            .items
            .insert(Item::new(def, Place::worn(person, Wear::Dressed)));
        Some(def)
    };
    // Trousers of the top's pattern, where there are any (the last word of
    // its id: `combat_shirt_woodland`).
    let worn_top = wear(&top, 1.0).and_then(|d| content.item(d));
    let pattern = worn_top
        .and_then(|d| d.id.rsplit('_').next())
        .map(|p| format!("_{p}"));
    let matching = |d: &ItemDef| legs(d) && pattern.as_ref().is_some_and(|p| d.id.ends_with(p));
    if wear(&matching, 1.0).is_none() {
        wear(&legs, 1.0);
    }
    wear(&feet, 1.0);
    wear(&hands, 0.5);
    wear(&head, kit.armour.hat);
}

/// `person`'s armour, rig and pack as its kit says, the plates of any
/// carrier in all its slots.
fn armour(world: &mut World, person: PersonId, kit: &Kit, tier: f32, dice: &mut Rng) {
    let content = world.content.clone();
    let a = &kit.armour;
    let worn = Place::worn(person, Wear::Dressed);
    let draws = [
        (Category::Rig, a.rig),
        (Category::Soft, a.soft),
        (Category::Carrier, a.carrier),
        (Category::Backpack, a.pack),
        (Category::Helmet, a.helmet),
        (Category::Mask, a.mask),
    ];
    for (category, chance) in draws {
        if !dice.chance(chance) {
            continue;
        }
        let Some(def) = pick(&content, category, &kit.clothes, tier, dice) else {
            continue;
        };
        let piece = world.items.insert(Item::new(def, worn));
        let slots = content
            .item(def)
            .and_then(|d| d.armor())
            .map_or(0, |a| a.insert_slots.len());
        let plate = pick(&content, Category::Insert, &[], tier, dice);
        for slot in 0..u16::try_from(slots).unwrap_or(0) {
            if let Some(plate) = plate {
                world.items.insert(Item::new(
                    plate,
                    Place::Mounted {
                        parent: piece,
                        slot,
                    },
                ));
            }
        }
    }
}

/// `person` wearing its side's armbands by its kit's chance (drawn by its
/// own `seed`, apart from the rest of its kit): the colour and limbs the
/// map's seed draws for the side, the same for all of it.
fn armbands(world: &mut World, person: PersonId, kit: &Kit, seed: u32) {
    if !Rng::new(u64::from(seed ^ 0xa12b_a2d5)).chance(kit.armour.armband) {
        return;
    }
    let content = world.content.clone();
    let team = kit.team;
    let side = content.plan.loadout.armbands.of(team);
    let salt = match team {
        Team::Player => 0x5ead_ba11,
        Team::Hostile => 0x0dd_ba11,
    };
    let mut dice = Rng::new(u64::from(world.seed ^ salt));
    let colour = dice.by_weight(side.items.iter().map(|id| (id.as_str(), 1.0)));
    let Some(def) = colour.and_then(|id| content.item_id(id)) else {
        return;
    };
    let limbs = dice.by_weight(side.limbs.iter().enumerate().map(|(n, (_, w))| (n, *w)));
    let limbs = limbs
        .and_then(|n| side.limbs.get(n))
        .map_or(&[][..], |(l, _)| l.as_slice());
    for part in limbs.iter().filter_map(|&r| items::ops::band_part(r)) {
        world
            .items
            .insert(Item::new(def, Place::worn(person, Wear::Band(part))));
    }
}

/// `item` stowed where it first fits on `person`; none if there is no room.
fn put_away(world: &mut World, person: PersonId, item: Item) {
    let id = world.items.insert(item);
    let content = world.content.clone();
    if !items::stow(&content, &mut world.items, person, id) {
        world.items.remove(id);
    }
}

/// The relative likelihood of a round of `load` in a gun of its cartridge
/// (a good kit's guns are as likely to be loaded with it as not).
fn load_weight(load: Load) -> f32 {
    match load {
        Load::Ball | Load::Buck => 3.0,
        Load::Slug | Load::Hollow => 1.0,
        Load::Ap | Load::Subsonic => 0.5,
    }
}

/// Gun `def` let fall at `person`'s feet as a fight leaves one: drawn like
/// the player's kit's (its parts, its feed full, a round chambered), its
/// spare feeds fallen beside it (loot for a headless run: `GIVE`).
pub fn lay_armed(world: &mut World, person: PersonId, def: DefId, seed: u32) -> Option<ItemId> {
    let content = world.content.clone();
    let kit = content.kit(&content.plan.loadout.player_kit)?;
    let mut dice = Rng::new(u64::from(seed));
    let tier = dice.between(kit.tier.0, kit.tier.1);
    let before: std::collections::HashSet<ItemId> = world.items.iter().map(|(id, _)| id).collect();
    let gun = arm(
        world,
        person,
        def,
        Place::Ground(glam::Vec3::ZERO),
        (kit, tier),
        &mut dice,
    )?;
    let mut spares: Vec<ItemId> = world
        .items
        .iter()
        .filter(|(id, i)| {
            !before.contains(id) && items::carrier(&world.items, i.place) == Some(person)
        })
        .map(|(id, _)| id)
        .collect();
    // Its spares found no room on `person`: one made to lie beside it, a
    // magazine like its own, or a load of its rounds.
    if spares.is_empty() {
        let fed = items::fed(&world.items, gun)
            .and_then(|m| world.items.get(m))
            .cloned();
        let round = fed.as_ref().map_or_else(
            || world.items.get(gun).and_then(|g| g.rounds.first().copied()),
            |m| m.rounds.first().copied(),
        );
        let spare = match (fed, round) {
            (Some(m), _) => Some(Item {
                place: Place::Ground(glam::Vec3::ZERO),
                ..m
            }),
            (None, Some(round)) => {
                let mut heap = Item::new(round, Place::Ground(glam::Vec3::ZERO));
                heap.count = content.item(def)?.weapon()?.internal_capacity.max(1);
                Some(heap)
            }
            (None, None) => None,
        };
        spares.extend(spare.map(|s| world.items.insert(s)));
    }
    for item in std::iter::once(gun).chain(spares) {
        items::ops::lay_loose(world, person, item);
    }
    Some(gun)
}

/// Places a fully assembled, chambered, magazine-fed firearm on the ground at `at`
/// with 1-2 matching spare magazines (or an ammo load for internal-feed weapons)
/// lying right beside it (for armory and military base loot).
pub fn lay_ground_gun(
    world: &mut World,
    def: DefId,
    at: glam::Vec2,
    tier: f32,
    dice: &mut Rng,
) -> Result<ItemId, String> {
    let content = world.content.clone();
    let weapon = content
        .item(def)
        .and_then(|d| d.weapon())
        .ok_or_else(|| "not a weapon".to_owned())?;
    let rounds: Vec<(DefId, &ItemDef)> = content
        .items()
        .filter(|(_, d)| d.ammo().is_some_and(|a| a.cartridge == weapon.cartridge))
        .collect();
    let by_load = |d: &ItemDef| d.ammo().map_or(0.0, |a| load_weight(a.load));
    let ammo = within(rounds, tier, dice, by_load).ok_or_else(|| "no matching ammo".to_owned())?;
    let magazine = feed_of(&content, weapon, tier, dice);
    let mut held = Item::new(def, Place::Ground(at.extend(0.12)));
    if weapon.magazine_family.is_none() {
        held.rounds = vec![ammo; weapon.internal_capacity as usize];
    } else {
        held.rounds.push(ammo);
    }
    let gun = world.items.insert(held);
    fit(world, gun, (&weapon.cartridge, tier), dice, 0);
    crate::weapon::reassemble(world, gun);
    let mut spares: Vec<ItemId> = Vec::new();
    match magazine.and_then(|m| Some((m, content.item(m)?.magazine()?.capacity as usize))) {
        Some((mag, capacity)) => {
            let mut seated = Item::new(mag, Place::Fed(gun));
            seated.rounds = vec![ammo; capacity];
            world.items.insert(seated);
            for k in 0..2u8 {
                let off = glam::Vec2::new(0.24 * (f32::from(k) + 1.0), 0.14 * if k == 0 { 1.0 } else { -1.0 });
                let mut spare = Item::new(mag, Place::Ground((at + off).extend(0.12)));
                spare.rounds = vec![ammo; capacity];
                spares.push(world.items.insert(spare));
            }
        }
        None => {
            let stack = content.item(ammo).and_then(|d| d.stack).unwrap_or(1).max(1);
            let count = (weapon.internal_capacity * 2).min(stack).max(1);
            let mut heap = Item::new(ammo, Place::Ground((at + glam::Vec2::new(0.24, 0.14)).extend(0.12)));
            heap.count = count;
            spares.push(world.items.insert(heap));
        }
    }
    items::ops::on_ground(world, gun)?;
    for spare in spares {
        let _ = items::ops::on_ground(world, spare);
    }
    Ok(gun)
}

/// Gun `def` made at `place`: its parts drawn, its feed full, a round
/// chambered, its spare feeds stowed; a hostile's selector at automatic.
fn arm(
    world: &mut World,
    person: PersonId,
    def: DefId,
    place: Place,
    (kit, tier): (&Kit, f32),
    dice: &mut Rng,
) -> Option<ItemId> {
    let content = world.content.clone();
    let weapon = content.item(def)?.weapon()?;
    let mut held = Item::new(def, place);
    if kit.team == Team::Hostile
        && let Some(auto) = weapon.fire_modes.iter().position(|m| *m == FireMode::Auto)
    {
        held.mode = u8::try_from(auto).unwrap_or(0);
    }
    // Rounds not above its tier (the lowest of its cartridge's if none is).
    let rounds: Vec<(DefId, &ItemDef)> = content
        .items()
        .filter(|(_, d)| d.ammo().is_some_and(|a| a.cartridge == weapon.cartridge))
        .collect();
    let by_load = |d: &ItemDef| d.ammo().map_or(0.0, |a| load_weight(a.load));
    let ammo = within(rounds, tier, dice, by_load)?;
    let spares = dice.count(kit.spare_feeds.unwrap_or(content.plan.loadout.spare_feeds));
    let magazine = feed_of(&content, weapon, tier, dice);
    if weapon.magazine_family.is_none() {
        held.rounds = vec![ammo; weapon.internal_capacity as usize];
    } else {
        held.rounds.push(ammo);
    }
    let gun = world.items.insert(held);
    fit(world, gun, (&weapon.cartridge, tier), dice, 0);
    crate::weapon::reassemble(world, gun);
    match magazine.and_then(|m| Some((m, content.item(m)?.magazine()?.capacity as usize))) {
        Some((mag, capacity)) => {
            let mut seated = Item::new(mag, Place::Fed(gun));
            seated.rounds = vec![ammo; capacity];
            world.items.insert(seated);
            for _ in 0..spares {
                let mut spare = Item::new(mag, Place::Ground(glam::Vec3::ZERO));
                spare.rounds = vec![ammo; capacity];
                put_away(world, person, spare);
            }
        }
        None => {
            let stack = content.item(ammo).and_then(|d| d.stack).unwrap_or(1).max(1);
            let mut loads = weapon.internal_capacity * u32::from(spares);
            while loads > 0 {
                let mut heap = Item::new(ammo, Place::Ground(glam::Vec3::ZERO));
                heap.count = stack.min(loads);
                loads -= heap.count;
                put_away(world, person, heap);
            }
        }
    }
    Some(gun)
}

/// A magazine that fits `weapon` not above `tier` (the lowest if none is),
/// a drum or big one less often.
fn feed_of(content: &Content, weapon: &WeaponDef, tier: f32, dice: &mut Rng) -> Option<DefId> {
    let family = weapon.magazine_family.as_deref()?;
    let fits: Vec<(DefId, &ItemDef)> = content
        .items()
        .filter(|(_, d)| {
            d.magazine()
                .is_some_and(|m| m.family == family && m.cartridge == weapon.cartridge)
        })
        .collect();
    within(fits, tier, dice, |d| {
        let drum = d
            .magazine()
            .is_some_and(|m| m.kind == crate::content::items::MagazineKind::Drum);
        if drum { 0.3 } else { 1.0 }
    })
}

/// What goes on each socket of `parent` (a gun, or a part on one): a
/// required socket's own part; on an open one, by chance rising with `tier`,
/// a part drawn from those that fit it. The sockets those give in turn too.
fn fit(
    world: &mut World,
    parent: ItemId,
    (cartridge, tier): (&str, f32),
    dice: &mut Rng,
    depth: u8,
) {
    if depth > 3 {
        return;
    }
    let content = world.content.clone();
    let Some(def) = world.items.get(parent).and_then(|i| content.item(i.def)) else {
        return;
    };
    let sockets: &[SocketDef] = match (def.weapon(), def.attachment()) {
        (Some(w), _) => &w.sockets,
        (_, Some(a)) => &a.provides,
        _ => return,
    };
    for (slot, socket) in (0u16..).zip(sockets) {
        let chance = (tier * 0.22).clamp(0.05, 0.85);
        let part = match socket.default.as_deref() {
            Some(n) if socket.required || dice.chance(0.8) => content.item_id(n),
            _ if dice.chance(chance) => draw_part(&content, socket, (cartridge, tier), dice),
            _ => None,
        };
        let Some(part) = part else { continue };
        let on = world
            .items
            .insert(Item::new(part, Place::Mounted { parent, slot }));
        fit(world, on, (cartridge, tier), dice, depth + 1);
    }
}

/// A part for `socket` of a gun of `cartridge`, not above `tier`, needing
/// no other part, an optic the likeliest.
fn draw_part(
    content: &Content,
    socket: &SocketDef,
    (cartridge, tier): (&str, f32),
    dice: &mut Rng,
) -> Option<DefId> {
    use crate::content::items::AttachmentCategory as Kind;
    dice.by_weight(content.items().filter_map(|(id, d)| {
        let a = d.attachment()?;
        let fits = a.mount == socket.interface
            && a.cartridge.as_deref().is_none_or(|c| c == cartridge)
            && a.requires.is_empty()
            && a.provides.is_empty()
            && d.tier <= tier;
        fits.then_some((
            id,
            match a.category {
                Kind::Optic => 3.0,
                Kind::Grip | Kind::Muzzle => 1.0,
                _ => 0.5,
            },
        ))
    }))
}
