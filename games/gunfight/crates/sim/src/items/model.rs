//! An item's matter from its data (after `last-bevy`'s `items::profile`
//! and `items::model`): its shape's pieces (a gun assembled, with what is
//! mounted on it and its seated magazine; any other item its own profile,
//! or a box of its size where it has none) laid as voxels, each piece of
//! its own material, as thick as its part is, narrowing as it tapers.
//! Each voxel's tone says whose it is in an assembly and which of that
//! item's colours it shows (`whose`, `colour`): the drawing paints each
//! part in its own colours.
//!
//! A piece is in the profile's frame (m): x along the item from the middle
//! of its own length toward its front, y its profile's across (a gun's up
//! from the bore). Where a mounted part goes follows what it is:
//! - a muzzle device threads onto the muzzle, past the gun's own tip;
//! - a barrel ends as far past the gun's front as it lengthens the gun,
//!   and what sits on the barrel ahead of the receiver (a front sight, the
//!   muzzle) goes with its end;
//! - a stock ends as far behind the gun's rear as it lengthens it;
//! - a handguard runs forward from the receiver (its largest body piece);
//! - an optic or a mount sits on the top rail (the receiver, without one),
//!   or on the mount it is on; one mounted behind another optic sits just
//!   behind it;
//! - a grip hangs under the handguard (or what it is on), a light or a
//!   laser under its front;
//! - what sits on the gun stays within its length.
//!
//! A seated magazine is fitted into the well (the weapon's first
//! `Magazine` piece; a handgun's is its grip): as wide as the well, and as
//! long as the well is for the longest magazine of its family.

use glam::{IVec3, Vec2, Vec3};
use voxphys::matter::{MaterialId, Materials, Object, Voxel};

use super::Item;
use crate::{
    content::{
        Content,
        items::{AttachmentCategory, ItemDef, MagazineKind, PartKind, ProfilePart},
    },
    ids::{Arena, DefId, ItemId},
};

/// An item's voxel (m): the world's, the drawing's pixel (a barrel a voxel
/// across, a receiver two). Finer draws no finer (the drawing samples
/// at the world's) and costs the engine more: at half of it a room's
/// fight stepped its physics in 0.46 ms (median) for 0.28 at this (desk,
/// seed 6, room 1).
pub const VOXEL_M: f32 = crate::map::VOXEL_M;

/// Whose a seated magazine's voxels are (`whose`).
pub const MAGAZINE: u8 = 15;

/// A seated magazine's matter's share of its material: next to none (its
/// mass is laid on the gun as a load: `weapon::grip`).
const MAGAZINE_FILL: f32 = 0.001;

/// One piece of an item's shape: what part it is, its middle and half
/// size (m, the profile's frame), its material (by name), which of its
/// item's colours it shows (0 its own, 1 its accent), drawn round or
/// tapering, and whose it is in an assembly (`whose`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece<'a> {
    pub part: PartKind,
    pub centre: Vec2,
    pub half: Vec2,
    pub material: &'a str,
    pub fill: f32,
    pub shade: u8,
    pub round: bool,
    pub taper: f32,
    pub whose: u8,
}

/// A box in the profile's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounds {
    min: Vec2,
    max: Vec2,
}

impl Bounds {
    const EMPTY: Self = Self {
        min: Vec2::splat(f32::MAX),
        max: Vec2::splat(f32::MIN),
    };

    fn of(pieces: &[Piece]) -> Self {
        pieces.iter().fold(Self::EMPTY, |b, p| b.with(p))
    }

    fn with(self, p: &Piece) -> Self {
        Self {
            min: self.min.min(p.centre - p.half),
            max: self.max.max(p.centre + p.half),
        }
    }

    fn centre(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    fn size(&self) -> Vec2 {
        self.max - self.min
    }

    fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }
}

/// `def`'s piece `p`, whose `whose` is.
fn own<'a>(def: &'a ItemDef, p: &'a ProfilePart, whose: u8) -> Piece<'a> {
    Piece {
        part: p.part,
        centre: Vec2::new(p.at_m.0, p.at_m.1),
        half: Vec2::new(p.size_m.0, p.size_m.1) * 0.5,
        material: p.material.as_deref().unwrap_or(&def.look.material),
        fill: def.look.fill.unwrap_or(1.0),
        shade: u8::from(p.accent),
        round: p.round,
        taper: p.taper,
        whose,
    }
}

/// An item's own shape's pieces: its profile's, or a box of its size.
pub fn item(def: &ItemDef, whose: u8) -> Vec<Piece<'_>> {
    let profile = def.profile();
    if profile.is_empty() {
        return vec![Piece {
            part: PartKind::Body,
            centre: Vec2::ZERO,
            half: Vec2::new(def.size_m.0, def.size_m.1) * 0.5,
            material: &def.look.material,
            fill: def.look.fill.unwrap_or(1.0),
            shade: 0,
            round: false,
            taper: 0.0,
            whose,
        }];
    }
    profile.iter().map(|p| own(def, p, whose)).collect()
}

/// What is mounted on `root`, each part after what it is mounted on, a
/// part's own in the order of its sockets (the same shape however the
/// parts came to be mounted), with the part (by its place in the list) it
/// is mounted on (none: the root).
pub fn parts(items: &Arena<Item>, root: ItemId) -> Vec<(ItemId, Option<usize>)> {
    let mut out: Vec<(ItemId, Option<usize>)> = Vec::new();
    let mut next = vec![(root, None)];
    // A tree is never deeper than its items.
    for _ in 0..=items.len() {
        let Some((parent, at)) = next.pop() else {
            break;
        };
        let mut on: Vec<(u16, ItemId)> = super::mounted(items, parent)
            .map(|(slot, id, _)| (slot, id))
            .collect();
        on.sort_unstable_by_key(|(slot, _)| *slot);
        let first = out.len();
        out.extend(on.iter().map(|(_, id)| (*id, at)));
        next.extend(
            (first..out.len())
                .rev()
                .filter_map(|i| Some((out.get(i)?.0, Some(i)))),
        );
    }
    out
}

/// Whose the `i`th mounted part's voxels are (`parts`' order): 1 + i, up
/// to the magazine's.
fn whose_mounted(i: usize) -> u8 {
    (1 + i).min(usize::from(MAGAZINE) - 1) as u8
}

/// The definition of whose (`whose`) voxels in `item`'s assembly are.
pub fn def_of(items: &Arena<Item>, item: ItemId, whose: u8) -> Option<DefId> {
    let id = match whose {
        0 => item,
        MAGAZINE => super::fed(items, item)?,
        w => parts(items, item).get(usize::from(w) - 1)?.0,
    };
    Some(items.get(id)?.def)
}

/// The colour (sRGB, 0 to 1) the item a voxel of `tone` in `item`'s matter
/// is of shows there: its own, or its accent; none where its data gives
/// none.
pub fn colour(content: &Content, items: &Arena<Item>, item: ItemId, tone: u8) -> Option<Vec3> {
    let def = content.item(def_of(items, item, tone >> 4)?)?;
    let own = def.look.color;
    let c = if tone & 15 == 1 {
        def.look.accent.or(own)
    } else {
        own
    };
    c.map(|(r, g, b)| Vec3::new(r, g, b))
}

/// How far a gun's parts reach behind its own rear (its stocks: m) and
/// past its own front (its barrels).
pub fn reach(content: &Content, items: &Arena<Item>, gun: ItemId) -> (f32, f32) {
    let mut out = (0.0, 0.0);
    for (id, _) in parts(items, gun) {
        let Some(a) = items
            .get(id)
            .and_then(|i| content.item(i.def))
            .and_then(|d| d.attachment())
        else {
            continue;
        };
        match a.category {
            AttachmentCategory::Stock => out.0 += a.effects.length_m,
            AttachmentCategory::Barrel => out.1 += a.effects.length_m,
            _ => {}
        }
    }
    out
}

/// `item`'s pieces as it is now: a gun assembled with its parts and its
/// seated magazine, anything else its own shape.
pub fn pieces<'a>(content: &'a Content, items: &Arena<Item>, item: ItemId) -> Vec<Piece<'a>> {
    let Some(def) = items.get(item).and_then(|i| content.item(i.def)) else {
        return Vec::new();
    };
    let Some(w) = def.weapon() else {
        return self::item(def, 0);
    };
    let mounts: Vec<(&ItemDef, Option<usize>)> = parts(items, item)
        .into_iter()
        .filter_map(|(id, on)| Some((content.item(items.get(id)?.def)?, on)))
        .collect();
    let magazine = super::fed(items, item).and_then(|m| {
        let i = items.get(m)?;
        Some((content.item(i.def)?, !i.rounds.is_empty()))
    });
    let longest = |family: &str| {
        content
            .items()
            .filter_map(|(_, d)| {
                d.magazine()
                    .filter(|m| m.family == family)
                    .map(|_| d.size_m.0)
            })
            .fold(0.0, f32::max)
    };
    let longest_m = w.magazine_family.as_deref().map_or(0.0, longest);
    let (stocks, barrels) = reach(content, items, item);
    let half = w.length_m * 0.5;
    let detachable = w.magazine_family.is_some();
    let mut out: Vec<Piece> = Vec::new();
    let mut well: Option<Bounds> = None;
    for p in &w.profile {
        let piece = own(def, p, 0);
        if p.part == PartKind::Magazine && detachable {
            well = well.or_else(|| Some(Bounds::EMPTY.with(&piece)));
            continue;
        }
        out.push(piece);
    }
    let receiver = out
        .iter()
        .filter(|p| p.part == PartKind::Body)
        .max_by(|a, b| (a.half.x * a.half.y).total_cmp(&(b.half.x * b.half.y)))
        .map_or_else(|| Bounds::of(&out), |p| Bounds::EMPTY.with(p));
    // What lies wholly ahead of the receiver on the barrel (a front sight,
    // the muzzle) goes where a mounted barrel ends.
    for p in &mut out {
        let ahead = p.centre.x - p.half.x >= receiver.max.x - 1e-5;
        if p.part == PartKind::Muzzle || (ahead && p.part != PartKind::Handguard) {
            p.centre.x += barrels;
        }
    }
    let box_of = |out: &[Piece], part: PartKind| {
        let b = out
            .iter()
            .filter(|p| p.part == part)
            .fold(Bounds::EMPTY, |b, p| b.with(p));
        (!b.is_empty()).then_some(b)
    };
    let anchors = Anchors {
        half,
        barrels,
        tip: w.tip_length_m,
        rear: -half - stocks,
        receiver,
        rail: box_of(&out, PartKind::Rail).unwrap_or(receiver),
        handguard: box_of(&out, PartKind::Handguard).unwrap_or(receiver),
    };
    mounted(&mounts, &anchors, &mut out);
    if detachable {
        let grip = box_of(&out, PartKind::Grip);
        fit_magazine((def, magazine, longest_m), well, grip, &mut out);
    }
    out
}

/// Where the weapon's own pieces put things: half its own length, how far
/// its barrels lengthen it, its own tip, the rear of its stock, its
/// receiver, its top rail and its handguard.
struct Anchors {
    half: f32,
    barrels: f32,
    tip: f32,
    rear: f32,
    receiver: Bounds,
    rail: Bounds,
    handguard: Bounds,
}

/// Each mounted part's pieces, where it goes (see the module's notes).
fn mounted<'a>(mounts: &[(&'a ItemDef, Option<usize>)], a: &Anchors, out: &mut Vec<Piece<'a>>) {
    use AttachmentCategory as C;
    let mut placed: Vec<Option<(C, Bounds)>> = Vec::new();
    for (i, (def, on)) in mounts.iter().enumerate() {
        let Some(att) = def.attachment() else {
            placed.push(None);
            continue;
        };
        let local: Vec<Piece> = att
            .profile
            .iter()
            .map(|p| own(def, p, whose_mounted(i)))
            .collect();
        let own_box = Bounds::of(&local);
        let parent = on.and_then(|j| placed.get(j).copied().flatten());
        let front = a.half + a.barrels;
        let shift = match att.category {
            C::Part => None,
            C::Muzzle => Some(Vec2::new(front + a.tip - own_box.min.x, 0.0)),
            C::Barrel => Some(Vec2::new(
                a.half + att.effects.length_m - own_box.max.x,
                0.0,
            )),
            C::Stock => Some(Vec2::new(
                -a.half - att.effects.length_m - own_box.min.x,
                0.0,
            )),
            C::Handguard => Some(Vec2::new(a.receiver.max.x - own_box.min.x, 0.0)),
            C::Optic | C::Mount => Some(match parent {
                Some((C::Optic, behind)) => {
                    Vec2::new(behind.min.x - own_box.max.x, behind.min.y - own_box.min.y)
                }
                Some((_, base)) => on_top(own_box, base),
                None => on_top(own_box, a.rail),
            }),
            C::Grip => {
                let base = parent.map_or(a.handguard, |(_, b)| b);
                let x = base.min.x + base.size().x * 0.3;
                Some(Vec2::new(
                    x - own_box.centre().x,
                    base.min.y - own_box.max.y,
                ))
            }
            C::Utility => {
                let base = parent.map_or(a.handguard, |(_, b)| b);
                Some(Vec2::new(
                    base.max.x - 0.01 - own_box.max.x,
                    base.min.y - own_box.max.y,
                ))
            }
        };
        let Some(mut shift) = shift else {
            placed.push(None);
            continue;
        };
        // What sits on the gun stays within its length (a long scope on a
        // short gun sits forward).
        if matches!(att.category, C::Optic | C::Mount | C::Grip | C::Utility) {
            let front = a.half + a.barrels + a.tip;
            let over_rear = (a.rear - (own_box.min.x + shift.x)).max(0.0);
            let over_front = ((own_box.max.x + shift.x) - front).max(0.0);
            shift.x += over_rear - over_front;
        }
        let moved: Vec<Piece> = local
            .into_iter()
            .map(|p| Piece {
                centre: p.centre + shift,
                ..p
            })
            .collect();
        placed.push(Some((att.category, Bounds::of(&moved))));
        out.extend(moved);
    }
}

/// Centred on `base`, sitting on its top.
fn on_top(own: Bounds, base: Bounds) -> Vec2 {
    Vec2::new(base.centre().x - own.centre().x, base.max.y - own.min.y)
}

/// The seated magazine (its definition, whether it has rounds, and the
/// longest of its family, m) fitted into the well, or the empty well; the
/// belt while it has rounds.
fn fit_magazine<'a>(
    (gun, magazine, longest_m): (&'a ItemDef, Option<(&'a ItemDef, bool)>, f32),
    well: Option<Bounds>,
    grip: Option<Bounds>,
    out: &mut Vec<Piece<'a>>,
) {
    // A handgun's well is its grip: the magazine's base shows below it.
    let (well, handgun) = match (well, grip) {
        (Some(well), _) => (well, false),
        (None, Some(g)) => {
            let drop = g.size().y * 0.12;
            (
                Bounds {
                    min: g.min - Vec2::Y * drop,
                    max: g.max - Vec2::Y * drop,
                },
                true,
            )
        }
        (None, None) => return,
    };
    let size = well.size();
    let Some((def, rounds)) = magazine else {
        let depth = if handgun { 0.2 } else { 0.3 };
        let top = if handgun {
            well.min.y + size.y * (0.12 + depth)
        } else {
            well.max.y
        };
        out.push(Piece {
            part: PartKind::Magazine,
            centre: Vec2::new(well.centre().x, top - size.y * depth * 0.5),
            half: Vec2::new(size.x * 0.35, size.y * depth * 0.5),
            material: &gun.look.material,
            fill: gun.look.fill.unwrap_or(1.0),
            shade: 0,
            round: false,
            taper: 0.0,
            whose: 0,
        });
        return;
    };
    let mag = item(def, MAGAZINE);
    let own_box = Bounds::of(&mag);
    // Its width fits the well along the gun; its length hangs from the
    // well's top, as long as the well is for the family's longest.
    let sx = size.x / def.size_m.1.max(1e-3);
    let sy = size.y / longest_m.max(1e-3);
    for p in mag {
        let x = well.centre().x + p.centre.y * sx;
        let y = well.max.y - (own_box.max.x - p.centre.x) * sy;
        out.push(Piece {
            centre: Vec2::new(x, y),
            half: Vec2::new(p.half.y * sx, p.half.x * sy),
            fill: MAGAZINE_FILL,
            ..p
        });
    }
    let belt = def.magazine().is_some_and(|m| m.kind == MagazineKind::Belt);
    if belt && rounds {
        out.push(Piece {
            part: PartKind::Belt,
            centre: Vec2::new(well.centre().x + size.x * 0.15, well.max.y * 0.5),
            half: Vec2::new(size.x * 0.3, well.max.y.abs() * 0.5),
            material: &def.look.material,
            fill: MAGAZINE_FILL,
            shade: 0,
            round: false,
            taper: 0.0,
            whose: MAGAZINE,
        });
    }
}

/// A piece's half thickness (m): a gun's part its own share of the gun's
/// width (`width_m`), anything else's a share of its least size.
fn half_thickness(p: &Piece, width_m: Option<f32>) -> f32 {
    let Some(width) = width_m else {
        return (p.half.y * 0.6).clamp(0.0075, 0.05);
    };
    let w = width * 0.5;
    match p.part {
        PartKind::Barrel | PartKind::Muzzle => p.half.y.min(w * 0.45),
        PartKind::Sight | PartKind::Control => w * 0.3,
        PartKind::Rail => w * 0.4,
        PartKind::Magazine => w * 0.6,
        PartKind::Stock | PartKind::Grip => w * 0.55,
        PartKind::Handguard => w * 0.8,
        _ => w,
    }
}

/// The share of its material a piece of `fill` is made at: `fill` scaled
/// by `scale`, rounded down to a step of a half power of two (so the
/// engine keeps few rows of each material, whatever the items).
fn stepped(fill: f32, scale: f32) -> f32 {
    let f = (fill * scale).clamp(1e-3, 1.0);
    let steps = (-2.0 * f.log2()).ceil();
    2f32.powf(-steps * 0.5).max(MAGAZINE_FILL)
}

/// `pieces`' matter at `VOXEL_M`, each of its material (by name in
/// `content`'s table) as much as it fills (`share`'s row of it) scaled by
/// `scale`; a gun's (of `width_m`) stood up (its profile's across up, its
/// thickness across: the frame a held gun's `Hold` is in, its pieces moved
/// along by `shift`), anything else lying (its thickness up). Each voxel's
/// tone is whose it is and the colour it shows (`colour`).
pub fn object(
    (content, materials): (&Content, &mut Materials),
    pieces: &[Piece],
    (width_m, shift, scale): (Option<f32>, f32, f32),
) -> Option<Object> {
    let s = VOXEL_M;
    let mut o = Object::new(s);
    let upright = width_m.is_some();
    for p in pieces {
        let id = content.materials.id(p.material)?;
        let fill = if p.fill <= MAGAZINE_FILL {
            MAGAZINE_FILL
        } else {
            stepped(p.fill, scale)
        };
        let id: MaterialId = materials.share(id, fill)?;
        let tone = p.whose << 4 | p.shade.min(15);
        let half = p.half.max(Vec2::splat(0.5 * s));
        let centre = p.centre + Vec2::X * shift;
        let thick = ((2.0 * half_thickness(p, width_m)) / s).round().max(1.0) as i32;
        let (lo, hi) = (((centre - half) / s).floor(), ((centre + half) / s).ceil());
        // Whether the voxel column at (x, y) is in the piece, narrower
        // toward one end as it tapers.
        let inside = |x: i32, y: i32| {
            let q = (Vec2::new(x as f32, y as f32) + 0.5) * s - centre;
            let u = (q.x / half.x).clamp(-1.0, 1.0);
            let toward = if p.taper > 0.0 {
                (u + 1.0) * 0.5
            } else {
                (1.0 - u) * 0.5
            };
            let narrow = 1.0 - p.taper.abs().min(0.9) * toward;
            if p.round {
                (q / half).length_squared() <= 1.0
            } else {
                q.x.abs() <= half.x && q.y.abs() <= half.y * narrow
            }
        };
        for y in lo.y as i32..hi.y as i32 {
            for x in lo.x as i32..hi.x as i32 {
                if !inside(x, y) {
                    continue;
                }
                // What is laid before keeps its voxels: a part laid over
                // another (a handguard over its barrel) is round it.
                for t in -(thick / 2)..thick - thick / 2 {
                    let v = if upright {
                        IVec3::new(x, t, y)
                    } else {
                        IVec3::new(x, y, t)
                    };
                    if o.get(v).is_none() {
                        o.set(v, Some(Voxel::new(id, tone)));
                    }
                }
            }
        }
    }
    o.forget_edits();
    let any = o.voxels().next().is_some();
    any.then_some(o)
}

/// `item`'s matter as it is now (`pieces`, `object`), no heavier than
/// `kg` (its pieces' shares scaled down to it where they would weigh
/// more), stood up if it is a gun, its whole length's middle (as its
/// `Hold` has it) at the frame's.
pub fn made(
    (content, materials): (&Content, &mut Materials),
    items: &Arena<Item>,
    item: ItemId,
    kg: f32,
) -> Option<Object> {
    let def = items.get(item).and_then(|i| content.item(i.def))?;
    let pieces = pieces(content, items, item);
    let (width_m, shift) = match def.weapon() {
        Some(w) => {
            let (stocks, barrels) = reach(content, items, item);
            (Some(w.width_m), (stocks - barrels) * 0.5)
        }
        None => (None, 0.0),
    };
    let full = object((content, materials), &pieces, (width_m, shift, 1.0))?;
    let full_kg = full.mass(materials).kg;
    if full_kg <= kg || full_kg <= 0.0 {
        return Some(full);
    }
    object(
        (content, materials),
        &pieces,
        (width_m, shift, kg / full_kg),
    )
}
