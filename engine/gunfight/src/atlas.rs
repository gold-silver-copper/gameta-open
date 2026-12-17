//! Paper maps. A map is an ordinary item (`ItemKind::Map`); what has been
//! pencilled on one sheet lives on that item and nowhere else, so it goes
//! where the sheet goes: into a pack, onto the floor, to whoever finds it.
//!
//! Phones carry a second kind of map: the last locations sent before the
//! network went down. These pins are immutable, even if the items move.
//! Both media require a reader carrying the item or standing over it.

use glam::{Vec2, Vec3};

use crate::{
    body::Condition,
    ids::{ItemId, PersonId},
    items::{self, Item, Place},
    world::World,
};

/// The sheet a new arrival is given.
pub const SHEET: &str = "atlas.street_map";
/// How many marks one sheet has room for.
pub const MOST_MARKS: usize = 48;
/// No mark lies further than this from the world's middle (m).
const FIELD_M: f32 = 4096.0;
/// How far out, and how coarsely, the printed area is looked for (m).
const SURVEY_M: f32 = 384.0;
const SURVEY_STEP_M: f32 = 2.0;

/// What a pencilled mark says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Sign {
    #[default]
    Cross,
    Ring,
    Warning,
    Query,
    Text {
        parcel: u8,
        report: Report,
    },
}

/// What the sender saw, never a live link back to the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Report {
    Supply,
    Water,
    Bandages,
    FirstAid,
    Pack,
    Phone,
}

impl Report {
    pub fn message(self) -> &'static str {
        match self {
            Self::Supply => "Leave the tins for Mum.",
            Self::Water => "Saved you a bottle. No taps.",
            Self::Bandages => "Clean dressings here. Hurry.",
            Self::FirstAid => "Found a first aid kit.",
            Self::Pack => "Big pack. Take what fits.",
            Self::Phone => "Last ping. No answer since.",
        }
    }
}

impl Sign {
    pub const PENCIL: [Sign; 4] = [Sign::Cross, Sign::Ring, Sign::Warning, Sign::Query];

    /// The letter it is drawn as.
    pub fn glyph(self) -> &'static str {
        match self {
            Sign::Cross => "X",
            Sign::Ring => "O",
            Sign::Warning => "!",
            Sign::Query => "?",
            Sign::Text { report, .. } => match report {
                Report::Supply => "F",
                Report::Water => "W",
                Report::Bandages | Report::FirstAid => "+",
                Report::Pack => "B",
                Report::Phone => "P",
            },
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Sign::Cross => "cross",
            Sign::Ring => "ring",
            Sign::Warning => "danger",
            Sign::Query => "unsure",
            Sign::Text { report, .. } => match report {
                Report::Supply => "tins",
                Report::Water => "water",
                Report::Bandages => "bandages",
                Report::FirstAid => "first aid kit",
                Report::Pack => "pack",
                Report::Phone => "phone",
            },
        }
    }
}

/// One mark on one sheet: where on the ground it points (m), and the step
/// it was made at (a dated observation, not a live reading).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    pub at: Vec2,
    pub sign: Sign,
    pub step: u64,
}

/// The day and time of `step`, as the HUD's clock counts them.
pub fn dated(step: u64) -> String {
    let minutes = step / 60 + 8 * 60;
    format!(
        "day {} {:02}:{:02}",
        minutes / 1440 + 1,
        (minutes / 60) % 24,
        minutes % 60
    )
}

pub fn is_sheet(world: &World, item: ItemId) -> bool {
    world.def(item).is_some_and(|d| d.is_map())
}

/// Surviving messages by handset. Travel clears local data; an empty
/// handset is then ordinary salvage and doesn't clutter the map list.
pub(crate) fn capacity(id: &str) -> Option<usize> {
    match id {
        "salvage.phone.low" => Some(2),
        "salvage.phone.half" => Some(3),
        "salvage.phone.full" => Some(4),
        _ => None,
    }
}

pub fn has_texts(world: &World, item: ItemId) -> bool {
    matches!(
        marks(world, item).first().map(|m| m.sign),
        Some(Sign::Text { .. })
    )
}

pub(crate) fn valid_marks(world: &World, item: ItemId) -> bool {
    let pins = marks(world, item);
    if pins.is_empty() {
        return true;
    }
    if is_sheet(world, item) {
        return pins.len() <= MOST_MARKS && pins.iter().all(|m| Sign::PENCIL.contains(&m.sign));
    }
    let limit = world.def(item).and_then(|d| capacity(&d.id)).unwrap_or(0);
    pins.len() <= limit && pins.iter().all(|m| {
        matches!(m.sign, Sign::Text { parcel, .. } if usize::from(parcel) < world.settlement.places.len())
    })
}

/// One fresh, unmarked sheet for `who`: into the first room in what they
/// wear, else at their feet, where it can still be read and picked up.
pub fn issue(world: &mut World, who: PersonId) -> Result<(), String> {
    let at = world.people.get(who).ok_or("Missing map recipient")?.at;
    if !at.is_finite() {
        return Err("Invalid map location".into());
    }
    let def = world
        .content
        .item_id(SHEET)
        .filter(|d| world.content.item(*d).is_some_and(|d| d.is_map()))
        .ok_or_else(|| format!("Invalid map: {SHEET}"))?;
    let item = world
        .items
        .insert(Item::new(def, Place::Ground(at - Vec3::X * 0.2)));
    if items::stow(&world.content, &mut world.items, who, item) {
        return Ok(());
    }
    if let Err(why) = items::ops::on_ground(world, item) {
        if let Some(body) = world.items.remove(item).and_then(|i| i.body) {
            world.physics.remove(body);
        }
        return Err(why);
    }
    Ok(())
}

/// Whether `who` can read `sheet`, and whether it is carried: on them or
/// in their hands (however deep in a bag), or lying within arm's reach
/// with nothing between. Never from another person's kit.
fn held(world: &World, who: PersonId, sheet: ItemId) -> Option<bool> {
    let me = world.people.get(who)?;
    let root = items::root(&world.items, sheet);
    let base = world.items.get(root)?;
    match base.place {
        Place::Worn { person, .. } | Place::Hands(person) if person == who => Some(true),
        Place::Ground(_) => {
            let at = items::ops::position(world, root)?;
            if me.at.distance(at) > items::ops::REACH_M {
                return None;
            }
            let (from, to) = (me.at + Vec3::Z * 0.9, at + Vec3::Z * 0.06);
            crate::sight::clear(world, (from, to), base.body.as_slice()).then_some(false)
        }
        _ => None,
    }
}

/// The maps `who` can read now. A newly encountered handset first, then
/// carried maps and finally loose paper.
pub fn readable(world: &World, who: PersonId) -> Vec<ItemId> {
    if !world
        .people
        .get(who)
        .is_some_and(|p| p.condition() == Condition::Up)
    {
        return Vec::new();
    }
    let mut found: Vec<(u8, ItemId)> = world
        .items
        .iter()
        .filter_map(|(id, _)| {
            let phone = has_texts(world, id);
            if !phone && !is_sheet(world, id) {
                return None;
            }
            let order = match (held(world, who, id)?, phone) {
                (false, true) => 0,
                (true, false) => 1,
                (true, true) => 2,
                (false, false) => 3,
            };
            Some((order, id))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, id)| id).collect()
}

/// What is pencilled on `sheet`, the oldest first.
pub fn marks(world: &World, sheet: ItemId) -> &[Mark] {
    world
        .items
        .get(sheet)
        .map(|i| i.marks.as_slice())
        .unwrap_or_default()
}

fn sheet_of(world: &mut World, who: PersonId, sheet: ItemId) -> Result<&mut Item, String> {
    if !is_sheet(world, sheet) || !readable(world, who).contains(&sheet) {
        return Err("Map out of reach".into());
    }
    world
        .items
        .get_mut(sheet)
        .ok_or_else(|| "Map gone".to_owned())
}

/// `who` pencils `sign` on `sheet` at ground point `at` (m).
pub fn mark(
    world: &mut World,
    who: PersonId,
    sheet: ItemId,
    at: Vec2,
    sign: Sign,
) -> Result<(), String> {
    if !at.is_finite() || at.abs().max_element() > FIELD_M {
        return Err("Off the map".into());
    }
    if !Sign::PENCIL.contains(&sign) {
        return Err("Not a pencil sign".into());
    }
    let step = world.steps;
    let item = sheet_of(world, who, sheet)?;
    if item.marks.len() >= MOST_MARKS {
        return Err("No room left on this map - rub something out".into());
    }
    item.marks.push(Mark { at, sign, step });
    Ok(())
}

/// `who` rubs out the mark on `sheet` nearest `at`, if one lies within
/// `within_m` of it. Whether one did.
pub fn erase(
    world: &mut World,
    who: PersonId,
    sheet: ItemId,
    at: Vec2,
    within_m: f32,
) -> Result<bool, String> {
    let item = sheet_of(world, who, sheet)?;
    let nearest = item
        .marks
        .iter()
        .enumerate()
        .map(|(i, m)| (m.at.distance(at), i))
        .filter(|(d, _)| *d <= within_m)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i);
    let Some(gone) = nearest else {
        return Ok(false);
    };
    let mut n = 0;
    item.marks.retain(|_| {
        n += 1;
        n - 1 != gone
    });
    Ok(true)
}

/// The ground a sheet prints (m, least and most corner): everywhere a
/// body may stand, with the named places and the arrival, and a margin.
/// The place itself, never who is in it.
pub fn extent(world: &World) -> (Vec2, Vec2) {
    let mut points: Vec<Vec2> = vec![world.settlement.arrival];
    points.extend(world.settlement.places.iter().map(|(at, _)| *at));
    // A world with no walking grid calls everywhere open: nothing to survey.
    if !world.nav.open(Vec2::splat(4.0 * FIELD_M)) {
        let n = (SURVEY_M / SURVEY_STEP_M) as i32;
        for y in -n..=n {
            let row = (-n..=n)
                .map(|x| Vec2::new(x as f32, y as f32) * SURVEY_STEP_M)
                .filter(|p| world.nav.open(*p));
            let mut ends: Option<(Vec2, Vec2)> = None;
            for p in row {
                ends = Some((ends.map_or(p, |e| e.0), p));
            }
            points.extend(ends.into_iter().flat_map(|(a, b)| [a, b]));
        }
    }
    let finite = || points.iter().copied().filter(|p| p.is_finite());
    let lo = finite().reduce(Vec2::min).unwrap_or(Vec2::ZERO);
    let hi = finite().reduce(Vec2::max).unwrap_or(Vec2::ZERO);
    let margin = Vec2::splat(4.0);
    // Never thinner than a street's width, however small the place.
    let thin = (Vec2::splat(24.0) - (hi - lo)).max(Vec2::ZERO) * 0.5;
    (lo - margin - thin, hi + margin + thin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{body::Person, items::Wear};
    use std::{path::Path, sync::Arc};

    fn content() -> Arc<crate::Content> {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets/data");
        Arc::new(crate::Content::load(&data).unwrap())
    }

    fn setup() -> (World, PersonId) {
        let content = content();
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (
                voxphys::Owner::Still,
                voxphys_matter::Object::new(crate::map::VOXEL_M),
            ),
        );
        let mut world = World::new(content, physics);
        let who = world.people.insert(Person::default());
        world.player = Some(who);
        (world, who)
    }

    fn sheets(world: &World) -> Vec<ItemId> {
        let all = world.items.iter().map(|(id, _)| id);
        all.filter(|id| is_sheet(world, *id)).collect()
    }

    #[test]
    fn each_arrival_gets_its_own_sheet_and_marks_stay_on_it() {
        let (mut world, who) = setup();
        let pack = world.content.item_id("pack.small").unwrap();
        let worn = Place::worn(who, Wear::Dressed);
        world.items.insert(Item::new(pack, worn));
        issue(&mut world, who).unwrap();
        issue(&mut world, who).unwrap();
        let found = sheets(&world);
        assert_eq!(found.len(), 2);
        assert_eq!(readable(&world, who), found);
        for id in &found {
            let place = world.items.get(*id).unwrap().place;
            assert_eq!(items::carrier(&world.items, place), Some(who));
        }
        world.steps = 777;
        mark(
            &mut world,
            who,
            found[0],
            Vec2::new(3.0, -2.0),
            Sign::Warning,
        )
        .unwrap();
        assert_eq!(marks(&world, found[0]).len(), 1);
        assert_eq!(marks(&world, found[0])[0].step, 777);
        assert!(marks(&world, found[1]).is_empty());
        assert!(mark(&mut world, who, found[0], Vec2::NAN, Sign::Cross).is_err());
        for _ in 1..MOST_MARKS {
            mark(&mut world, who, found[0], Vec2::ONE, Sign::Cross).unwrap();
        }
        assert!(mark(&mut world, who, found[0], Vec2::ONE, Sign::Cross).is_err());
        assert!(!erase(&mut world, who, found[0], Vec2::new(90.0, 0.0), 2.0).unwrap());
        assert!(erase(&mut world, who, found[0], Vec2::new(3.2, -2.0), 2.0).unwrap());
        assert_eq!(marks(&world, found[0]).len(), MOST_MARKS - 1);
        assert!(
            marks(&world, found[0])
                .iter()
                .all(|m| m.sign == Sign::Cross)
        );
    }

    #[test]
    fn a_sheet_left_behind_keeps_its_marks_for_whoever_reaches_it() {
        let (mut world, first) = setup();
        // Nothing worn to hold it: the sheet lies at the feet, still usable.
        issue(&mut world, first).unwrap();
        let sheet = sheets(&world)[0];
        assert!(matches!(
            world.items.get(sheet).unwrap().place,
            Place::Ground(_)
        ));
        mark(&mut world, first, sheet, Vec2::new(5.0, 5.0), Sign::Ring).unwrap();

        let far = world.people.insert(Person {
            at: Vec3::X * 30.0,
            ..Person::default()
        });
        assert!(readable(&world, far).is_empty());
        assert!(mark(&mut world, far, sheet, Vec2::ZERO, Sign::Cross).is_err());
        assert!(erase(&mut world, far, sheet, Vec2::new(5.0, 5.0), 1.0).is_err());
        assert_eq!(marks(&world, sheet).len(), 1);

        // The successor gets a blank sheet and none of the old knowledge,
        // until they walk to where the old one lies.
        issue(&mut world, far).unwrap();
        let own = readable(&world, far);
        assert_eq!(own.len(), 1);
        assert!(marks(&world, own[0]).is_empty());
        world.people.get_mut(far).unwrap().at = Vec3::ZERO;
        assert!(readable(&world, far).contains(&sheet));
        assert_eq!(marks(&world, sheet)[0].sign, Sign::Ring);
    }

    #[test]
    fn marks_survive_a_checkpoint_and_the_print_covers_the_street() {
        let content = content();
        let mut world = crate::map::neighborhood(content.clone(), 19).unwrap();
        let who = world.player.unwrap();
        if sheets(&world).is_empty() {
            issue(&mut world, who).unwrap();
        }
        let sheet = *readable(&world, who).first().unwrap();
        let (lo, hi) = extent(&world);
        assert!(lo.is_finite() && hi.is_finite());
        let on_print = |p: Vec2| p.cmpge(lo).all() && p.cmple(hi).all();
        assert!(on_print(world.settlement.arrival));
        assert!(world.settlement.places.iter().all(|(at, _)| on_print(*at)));
        assert_eq!(extent(&world), (lo, hi));
        let arrival = world.settlement.arrival;
        mark(&mut world, who, sheet, arrival, Sign::Query).unwrap();
        let mut bytes = Vec::new();
        crate::checkpoint::write(&world, &mut bytes).unwrap();
        let loaded = crate::checkpoint::read(content, &bytes[..]).unwrap();
        assert_eq!(marks(&loaded, sheet), marks(&world, sheet));
        assert_eq!(readable(&loaded, who), readable(&world, who));
    }
}
