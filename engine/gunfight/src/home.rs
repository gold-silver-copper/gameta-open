//! Furniture: things of a home that stand on the floor, are pushed about
//! by hand and rested on (`items/domestic.ron`, `ItemKind::Furniture`).
//!
//! A piece is an ordinary `Item` lying in the world (`Place::Ground`) with
//! one body in the engine; where it is, is that body's pose, saved with
//! the physics and the items like any dropped thing. Nothing here keeps a
//! table of its own: who is at a piece is read from where people stand.
//! The same piece does the same wherever it is: a stool carried to another
//! street by a later map is still a stool.
//!
//! Depends on: `items::ops::on_ground` (its matter made, through
//! `object`), `nav` (open floor, built before `furnish`), `sight::clear`
//! (no reaching through a wall), `doors` (doorways kept free) and
//! `needs::act` (the rest itself: its rules, interruptions and clock are
//! the needs stage's, so no tick hook is needed here).

use glam::{IVec3, Vec2, Vec3};
use voxphys::BodyId;
use voxphys_matter::{Materials, Object, Pose, Voxel};

use crate::{
    body::Condition,
    content::{
        Content, ItemDef,
        items::{Furniture, Rest},
    },
    ids::{ItemId, PersonId},
    items::{self, Item, Place},
    map::VOXEL_M,
    nav::Cell,
    needs,
    world::World,
};

/// How far one push moves a piece (m): one cell of the walking grid.
pub const PUSH_M: f32 = 0.5;
/// How near a piece someone standing still counts as at it (m).
const AT_M: f32 = 0.6;
/// The room kept between a piece and a door's leaf (m).
const DOOR_M: f32 = 0.45;
/// How many of the first places are homes (the rest: the shop).
const HOMES: usize = 6;
/// What a home and any other place are furnished with.
const HOME: [&str; 2] = ["furniture.bed", "furniture.stool"];
const OTHER: [&str; 1] = ["furniture.stool"];
/// How far from a place's middle a spot is looked for, in half metres.
const RINGS: i32 = 16;

/// A piece's matter: a top (a seat, or a frame under bedding in the
/// item's accent) on four legs, its plan the item's size, its middle on
/// the frame's z axis and its feet at z = 0; thinned to the item's mass.
pub fn object((content, materials): (&Content, &mut Materials), def: &ItemDef) -> Option<Object> {
    let f = def.furniture()?;
    let solid = content.materials.id(&def.look.material)?;
    let full = shape(def, f, Voxel::new(solid, 0), Voxel::new(solid, 1))?;
    let kg = full.mass(materials).kg;
    if kg <= def.mass_kg || kg <= 0.0 || def.mass_kg <= 0.0 {
        return Some(full);
    }
    // A half power of two, so the engine keeps few rows of the material.
    let share = (def.mass_kg / kg).clamp(1e-3, 1.0);
    let share = 2f32.powf(-(-2.0 * share.log2()).ceil() * 0.5);
    let thin = materials.share(solid, share)?;
    shape(def, f, Voxel::new(thin, 0), Voxel::new(thin, 1))
}

fn shape(def: &ItemDef, f: Furniture, frame: Voxel, bedding: Voxel) -> Option<Object> {
    let cells = |m: f32| (m / VOXEL_M).round().clamp(4.0, 96.0) as i32;
    let (nx, ny, nz) = (cells(def.size_m.0), cells(def.size_m.1), cells(f.height_m));
    let (leg, top, soft) = match f.rest {
        Rest::Seat => (2, 2, 0),
        Rest::Bed => (3, 8, 5),
    };
    let mut o = Object::new(VOXEL_M);
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let corner = (x < leg || x >= nx - leg) && (y < leg || y >= ny - leg);
                if z < nz - top && !corner {
                    continue;
                }
                let voxel = if z >= nz - soft { bedding } else { frame };
                o.set(IVec3::new(x - nx / 2, y - ny / 2, z), Some(voxel));
            }
        }
    }
    o.forget_edits();
    o.voxels().next()?;
    Some(o)
}

/// A piece as it stands: its plan on the floor.
#[derive(Debug, Clone, Copy)]
struct Piece {
    item: ItemId,
    body: BodyId,
    rest: Rest,
    /// Its matter's middle (m).
    at: Vec3,
    plan: Plan,
}

/// A rectangle on the floor: its middle, the unit way its length runs,
/// its half length and half width (m).
#[derive(Debug, Clone, Copy)]
struct Plan {
    c: Vec2,
    along: Vec2,
    hl: f32,
    hw: f32,
}

impl Plan {
    fn of(def: &ItemDef, c: Vec2, along: Vec2) -> Self {
        Self {
            c,
            along,
            hl: def.size_m.0 * 0.5,
            hw: def.size_m.1 * 0.5,
        }
    }

    /// Its middle, corners and sides' middles.
    fn points(&self) -> impl Iterator<Item = Vec2> + '_ {
        let (l, w) = (self.along * self.hl, self.along.perp() * self.hw);
        [-1.0f32, 0.0, 1.0]
            .into_iter()
            .flat_map(move |a| [-1.0f32, 0.0, 1.0].into_iter().map(move |b| (a, b)))
            .map(move |(a, b)| self.c + l * a + w * b)
    }

    /// Whether `p` is in it, grown by `pad` (m).
    fn holds(&self, p: Vec2, pad: f32) -> bool {
        let d = p - self.c;
        d.dot(self.along).abs() <= self.hl + pad && d.dot(self.along.perp()).abs() <= self.hw + pad
    }

    fn meets(&self, other: &Plan) -> bool {
        self.points().any(|p| other.holds(p, 0.0)) || other.points().any(|p| self.holds(p, 0.0))
    }
}

fn piece(world: &World, item: ItemId, i: &Item) -> Option<Piece> {
    let def = world.content.item(i.def)?;
    let f = def.furniture()?;
    if !matches!(i.place, Place::Ground(_)) {
        return None;
    }
    let body = i.body?;
    let b = world.physics.body(body)?;
    let along = (b.pose().rot * Vec3::X).truncate().normalize_or(Vec2::X);
    let at = b.middle();
    Some(Piece {
        item,
        body,
        rest: f.rest,
        at,
        plan: Plan::of(def, at.truncate(), along),
    })
}

fn pieces(world: &World) -> impl Iterator<Item = Piece> + '_ {
    world.items.iter().filter_map(|(id, i)| piece(world, id, i))
}

fn name(world: &World, item: ItemId) -> &str {
    world.def(item).map_or("furniture", |d| d.name.as_str())
}

/// The piece `who` can lay hands on: the nearest within reach that no
/// wall, door or other matter stands before.
fn near(world: &World, who: PersonId) -> Option<Piece> {
    let me = world.people.get(who)?;
    let (feet, chest) = (me.at.truncate(), me.at + Vec3::Z * 0.9);
    let own = crate::sight::matter(world, who);
    let seen = |p: &Piece| {
        let skip: Vec<BodyId> = own.iter().copied().chain([p.body]).collect();
        crate::sight::clear(world, (chest, p.at), &skip)
    };
    pieces(world)
        .map(|p| (p.at.truncate().distance(feet), p))
        .filter(|(d, _)| *d <= items::ops::REACH_M)
        .filter(|(_, p)| seen(p))
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.item.cmp(&b.1.item)))
        .map(|(_, p)| p)
}

/// Whether someone other than `who` is at `piece`: on their feet,
/// standing still beside or on it.
fn in_use(world: &World, piece: &Piece, who: PersonId) -> bool {
    world.people.iter().any(|(id, p)| {
        id != who
            && p.condition() == Condition::Up
            && p.velocity.length_squared() < 0.01
            && piece.plan.holds(p.at.truncate(), AT_M)
    })
}

/// Whether a piece of `plan` may stand there: on open floor all over, off
/// every doorway, clear of the other pieces (but `moving`) and of anyone
/// standing where it would be (but `who`).
fn stands(
    world: &World,
    plan: &Plan,
    moving: Option<ItemId>,
    who: Option<PersonId>,
) -> Result<(), &'static str> {
    if !plan.c.is_finite() || plan.points().any(|p| world.nav.cell(p) != Cell::Open) {
        return Err("No floor for it there");
    }
    let doorway = world.doors.iter().any(|d| {
        (0..=4).any(|n| plan.holds(d.hinge + d.shut * d.length * (n as f32 * 0.25), DOOR_M))
    });
    if doorway {
        return Err("It would block a doorway");
    }
    if pieces(world).any(|p| Some(p.item) != moving && p.plan.meets(plan)) {
        return Err("Other furniture is in the way");
    }
    let stood_on = world.people.iter().any(|(id, p)| {
        Some(id) != who && p.condition() == Condition::Up && plan.holds(p.at.truncate(), 0.2)
    });
    if stood_on {
        return Err("Someone is in the way");
    }
    Ok(())
}

/// A free spot for a piece of `def` about `middle`, nearest first: one it
/// may stand on, clear of what already lies and stands there, with a side
/// someone can walk to.
fn spot(world: &World, def: &ItemDef, middle: Vec2, reachable: &[bool]) -> Option<Vec2> {
    let walkable = |p: Vec2| {
        world.nav.cell(p) == Cell::Open
            && reachable.get(world.nav.index(p)).copied().unwrap_or(false)
    };
    let free = |c: Vec2| {
        let plan = Plan::of(def, c, Vec2::X);
        let lying = world.items.iter().any(|(id, i)| {
            matches!(i.place, Place::Ground(_))
                && items::ops::position(world, id).is_some_and(|p| plan.holds(p.truncate(), 0.4))
        });
        let people = world
            .people
            .iter()
            .any(|(_, p)| plan.holds(p.at.truncate(), 0.8));
        let sides = [
            Vec2::X * (plan.hl + 0.5),
            Vec2::X * -(plan.hl + 0.5),
            Vec2::Y * (plan.hw + 0.5),
            Vec2::Y * -(plan.hw + 0.5),
        ];
        !lying
            && !people
            && walkable(c)
            && stands(world, &plan, None, None).is_ok()
            && sides.into_iter().any(|s| walkable(c + s))
    };
    (0..=RINGS)
        .flat_map(|r| {
            (-r..=r)
                .flat_map(move |x| (-r..=r).map(move |y| (x, y)))
                .filter(move |(x, y)| x.abs() == r || y.abs() == r)
        })
        .map(|(x, y)| middle + Vec2::new(x as f32, y as f32) * 0.5)
        .find(|c| free(*c))
}

/// Furnishes every place of the settlement: a bed and a stool to a home, a
/// stool to anything else. Call once, after the walking grid is built and
/// the supplies laid. A world that already has furniture (a loaded one, a
/// second call) is left as it is; a place with no room for a piece goes
/// without it, and only a street that could take none at all is refused.
pub fn furnish(world: &mut World) -> Result<(), String> {
    if pieces(world).next().is_some() || world.settlement.places.is_empty() {
        return Ok(());
    }
    let reachable = world.nav.reachable(world.settlement.arrival);
    let places: Vec<Vec2> = world.settlement.places.iter().map(|(c, _)| *c).collect();
    let mut placed = 0;
    for (n, middle) in places.into_iter().enumerate() {
        let names: &[&str] = if n % (HOMES + 1) < HOMES {
            &HOME
        } else {
            &OTHER
        };
        for id in names {
            let def_id = world
                .content
                .item_id(id)
                .ok_or_else(|| format!("{id}: no such item"))?;
            let content = world.content.clone();
            let def = content
                .item(def_id)
                .filter(|d| d.furniture().is_some())
                .ok_or_else(|| format!("{id}: not furniture"))?;
            let Some(at) = spot(world, def, middle, &reachable) else {
                continue;
            };
            let item = world
                .items
                .insert(Item::new(def_id, Place::Ground(at.extend(0.0))));
            if let Err(why) = items::ops::on_ground(world, item) {
                if let Some(body) = world.items.remove(item).and_then(|i| i.body) {
                    world.physics.remove(body);
                }
                return Err(format!("{id}: {why}"));
            }
            placed += 1;
        }
    }
    if placed == 0 {
        return Err("no room for any furniture on the street".into());
    }
    Ok(())
}

/// `who` pushes the piece in reach `PUSH_M` the way it faces: the same
/// item and body set down there, or nothing changed and the reason why.
pub fn act(world: &mut World, who: PersonId) -> Result<String, String> {
    let me = world.people.get(who).ok_or("Missing person")?;
    if me.condition() != Condition::Up {
        return Err("Unable to act".into());
    }
    if crate::tasks::busy(world, who) {
        return Err("Hands busy".into());
    }
    if world.player == Some(who) && needs::sleeping(world) {
        return Err("Get up first".into());
    }
    let piece = near(world, who).ok_or("No furniture in reach")?;
    let what = name(world, piece.item).to_owned();
    let way = Vec2::from_angle(me.facing);
    let from = piece.at.truncate();
    if (from - me.at.truncate()).dot(way) <= 0.0 {
        return Err(format!("Face the {what} to push it"));
    }
    if in_use(world, &piece, who) {
        return Err(format!("{what} is in use"));
    }
    let to = from + way * PUSH_M;
    let plan = Plan {
        c: to,
        ..piece.plan
    };
    stands(world, &plan, Some(piece.item), Some(who))?;
    // No wall, door or body between where it is and where it goes.
    let level = |p: Vec2| p.extend(piece.at.z);
    let mut skip = crate::sight::matter(world, who);
    skip.push(piece.body);
    if !world.nav.line_clear(from, to)
        || !crate::sight::clear(world, (level(from), level(to)), &skip)
    {
        return Err("Something is in the way".into());
    }
    let pose = world
        .physics
        .body(piece.body)
        .map(|b| b.pose())
        .ok_or("Missing furniture")?;
    let at = pose.at + (to - from).extend(0.0);
    world.physics.set_pose(piece.body, Pose::new(at, pose.rot));
    world
        .physics
        .set_velocity(piece.body, Vec3::ZERO, Vec3::ZERO);
    items::put(&mut world.items, piece.item, Place::Ground(to.extend(0.0)));
    Ok(format!("Moved {what}"))
}

/// `who` rests on the piece in reach (the needs stage's rest: repeating
/// it gets up), if nobody else is at it.
pub fn rest(world: &mut World, who: PersonId) -> Result<String, String> {
    if !world.people.contains(who) {
        return Err("Missing person".into());
    }
    let piece = near(world, who).ok_or("No furniture in reach")?;
    let what = name(world, piece.item).to_owned();
    let resting = world.player == Some(who) && needs::sleeping(world);
    if !resting && in_use(world, &piece, who) {
        return Err(format!("{what} is in use"));
    }
    needs::act(world, who, needs::Action::Rest)?;
    Ok(match (resting, piece.rest) {
        (true, _) => format!("Got up from {what}"),
        (false, Rest::Seat) => format!("Resting on {what} - U to get up"),
        (false, Rest::Bed) => format!("Sleeping in {what} - U to get up"),
    })
}

/// The keys for the piece the player can lay hands on, while there is one.
pub fn hint(world: &World) -> Option<String> {
    let who = world.player?;
    if !world.up(who) {
        return None;
    }
    let piece = near(world, who)?;
    Some(format!("{}: Y move / U use", name(world, piece.item)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::Arc};

    fn street() -> World {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).unwrap());
        let mut world = crate::map::neighborhood(content, 14).unwrap();
        furnish(&mut world).unwrap();
        world
    }

    /// The player stood `back` metres from `piece`, facing it along `way`.
    fn stand(world: &mut World, piece: &Piece, way: Vec2, back: f32) -> PersonId {
        let who = world.player.unwrap();
        let p = world.people.get_mut(who).unwrap();
        p.at = (piece.at.truncate() - way * back).extend(0.0);
        p.facing = way.y.atan2(way.x);
        p.velocity = Vec2::ZERO;
        who
    }

    fn ways() -> impl Iterator<Item = Vec2> {
        (0..8).map(|n| Vec2::from_angle(n as f32 * std::f32::consts::FRAC_PI_4))
    }

    #[test]
    fn every_piece_is_one_body_on_open_floor_and_furnishing_twice_adds_none() {
        let mut world = street();
        let all: Vec<Piece> = pieces(&world).collect();
        assert!(all.iter().any(|p| p.rest == Rest::Bed));
        assert!(all.iter().any(|p| p.rest == Rest::Seat));
        for (n, p) in all.iter().enumerate() {
            assert!(p.at.is_finite());
            assert!(stands(&world, &p.plan, Some(p.item), None).is_ok());
            assert!(all.iter().skip(n + 1).all(|q| q.body != p.body));
        }
        let (items, bodies) = (world.items.len(), world.physics.bodies().count());
        furnish(&mut world).unwrap();
        assert_eq!(world.items.len(), items);
        assert_eq!(world.physics.bodies().count(), bodies);
    }

    #[test]
    fn a_push_moves_the_same_item_and_body_and_never_copies_it() {
        let mut world = street();
        let all: Vec<Piece> = pieces(&world).collect();
        let (items, bodies) = (world.items.len(), world.physics.bodies().count());
        let mut pushed = 0;
        for piece in &all {
            for way in ways() {
                let before =
                    super::piece(&world, piece.item, world.items.get(piece.item).unwrap()).unwrap();
                let who = stand(&mut world, &before, way, 1.2);
                // Approaching one piece can put another closer. Check the
                // actual selection rather than assuming a particular layout.
                let Some(before) = near(&world, who) else {
                    continue;
                };
                let result = act(&mut world, who);
                let after =
                    super::piece(&world, before.item, world.items.get(before.item).unwrap())
                        .unwrap();
                assert_eq!(after.body, before.body);
                let moved = after.at.truncate() - before.at.truncate();
                match result {
                    Ok(_) => {
                        pushed += 1;
                        assert!((moved - way * PUSH_M).length() < 0.05);
                        assert!(stands(&world, &after.plan, Some(after.item), None).is_ok());
                    }
                    Err(_) => assert!(moved.length() < 1e-4),
                }
            }
        }
        assert!(pushed > 0);
        assert_eq!(world.items.len(), items);
        assert_eq!(world.physics.bodies().count(), bodies);
    }

    #[test]
    fn furniture_is_used_only_within_reach_and_never_carried() {
        let mut world = street();
        let bed = pieces(&world).find(|p| p.rest == Rest::Bed).unwrap();
        let who = stand(&mut world, &bed, Vec2::X, 30.0);
        assert!(near(&world, who).is_none_or(|p| p.item != bed.item));
        let far = world.items.get(bed.item).unwrap().place;
        let take = items::Move {
            item: bed.item,
            to: items::To::Hands,
        };
        // Beside it: still not something the hands or a bag take.
        let reached = ways().any(|way| {
            let who = stand(&mut world, &bed, way, 1.2);
            near(&world, who).is_some_and(|p| p.item == bed.item)
        });
        assert!(reached);
        assert!(items::plan(&world, who, take).is_err());
        assert!(!items::reach(&world, who).ground.contains(&bed.item));
        assert_eq!(world.items.get(bed.item).unwrap().place, far);
        assert_eq!(hint(&world).is_some(), near(&world, who).is_some());
    }

    #[test]
    fn resting_at_a_bed_is_the_needs_rest_and_a_second_person_finds_it_in_use() {
        let mut world = street();
        let bed = pieces(&world).find(|p| p.rest == Rest::Bed).unwrap();
        let way = ways()
            .find(|way| {
                let who = stand(&mut world, &bed, *way, 1.2);
                near(&world, who).is_some_and(|p| p.item == bed.item)
            })
            .unwrap();
        let who = stand(&mut world, &bed, way, 1.2);
        let other = world.people.insert(crate::body::Person {
            at: (bed.at.truncate() + way * 0.2).extend(0.0),
            ..Default::default()
        });
        assert!(rest(&mut world, who).is_err());
        assert!(!needs::sleeping(&world));
        world.people.get_mut(other).unwrap().at = Vec3::new(0.0, 0.0, 0.0);
        if near(&world, who).is_some_and(|p| !in_use(&world, &p, who)) {
            rest(&mut world, who).unwrap();
            assert!(needs::sleeping(&world));
            assert!(act(&mut world, who).is_err());
            world.people.get_mut(other).unwrap().at = (bed.at.truncate() + way * 0.2).extend(0.0);
            rest(&mut world, who).unwrap();
            assert!(!needs::sleeping(&world));
        }
    }
}
