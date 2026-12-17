//! What stands in a room and says what the room is: hearths, tables,
//! beds, barrels, counters, anvils, ovens, vats, looms, altars. Each is
//! built of closed pieces on the floor, in a [`Spot`] against a wall.

use super::secular::Use;
use glam::{Vec2, Vec3};
use gothic::church::FLAME;
use gothic::stone::{Builder, mat, ring};
use seed::Rng;

/// A place for one thing: a strip of floor along a side wall (x across,
/// z along). `toward` is +1 when the wall is at its low x, -1 at its high.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub lo: Vec2,
    pub hi: Vec2,
    pub floor: f32,
    pub toward: f32,
    /// Against the room's back wall (x along, z out), not a side wall.
    pub back: bool,
    /// Where a chimney's breast can rise from a fire here, on the ground
    /// (its low and high corners): clear of the stairs above and well
    /// seated in the roof. None: no fire is laid in this spot.
    pub flue: Option<(Vec2, Vec2)>,
}

impl Spot {
    /// The spot as a stretch of wall.
    fn bay(&self) -> Bay {
        let (at, along, out, len) = if self.back {
            (
                Vec3::new(self.lo.x, self.floor, self.hi.y),
                Vec3::X,
                -Vec3::Z,
                self.hi.x - self.lo.x,
            )
        } else if self.toward > 0.0 {
            (
                Vec3::new(self.lo.x, self.floor, self.lo.y),
                Vec3::Z,
                Vec3::X,
                self.hi.y - self.lo.y,
            )
        } else {
            (
                Vec3::new(self.hi.x, self.floor, self.lo.y),
                Vec3::Z,
                -Vec3::X,
                self.hi.y - self.lo.y,
            )
        };
        Bay {
            at,
            along,
            out,
            len,
            deep: if self.back {
                self.hi.y - self.lo.y
            } else {
                self.hi.x - self.lo.x
            },
        }
    }
}

/// A stretch of wall to stand things against, whichever way it faces (or
/// a line on open floor that things stand along): from `at`, on the floor
/// at the wall's face, `len` along `along`, the room `deep` out from it
/// along `out`. Both ways are level and along the axes (things are boxes):
/// `along` and `out` must each be a unit axis, square to the other, or
/// what stands in it is neither `len` long nor within `deep`.
#[derive(Clone, Copy, Debug)]
pub struct Bay {
    pub at: Vec3,
    pub along: Vec3,
    pub out: Vec3,
    pub len: f32,
    pub deep: f32,
}

impl Bay {
    /// `u` along the wall, `out` from it, `y` above the floor.
    fn point(&self, u: f32, out: f32, y: f32) -> Vec3 {
        self.at + self.along * u + self.out * out + Vec3::Y * y
    }

    /// The corners of a level rectangle: `u` along the wall, `out` from
    /// it, `y` above the floor.
    fn rect(&self, u: (f32, f32), out: (f32, f32), y: f32) -> [Vec3; 4] {
        [
            self.point(u.0, out.0, y),
            self.point(u.1, out.0, y),
            self.point(u.1, out.1, y),
            self.point(u.0, out.1, y),
        ]
    }

    /// The part of it from `u0` to `u1` along the wall.
    pub fn part(&self, u0: f32, u1: f32) -> Bay {
        Bay {
            at: self.point(u0, 0.0, 0.0),
            len: u1 - u0,
            ..*self
        }
    }

    /// The same, `by` further out from the wall.
    pub fn out_by(&self, by: f32) -> Bay {
        Bay {
            at: self.point(0.0, by, 0.0),
            deep: self.deep - by,
            ..*self
        }
    }

    /// Its middle, `most` long at most.
    fn middle(&self, most: f32) -> Bay {
        let len = self.len.min(most);
        let from = (self.len - len) * 0.5;
        self.part(from, from + len)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    Hearth,
    Oven,
    Forge,
    Anvil,
    Table,
    Bench,
    Bed,
    Chest,
    Barrels,
    Crates,
    Sacks,
    Shelf,
    Counter,
    Desk,
    Loom,
    Vat,
    Rack,
    Tub,
    Stall,
    Hay,
    Millstones,
    Altar,
    Bones,
    /// A rack of spears and a shield.
    Arms,
}

/// How long a hall's table is, at least, to have a candlestick at its foot.
const TABLE_LAMP: f32 = 2.4;
/// A hearth's lintel over its fire, from and to (over the floor).
const LINTEL: (f32, f32) = (1.3, 2.0);
/// A forge's hood over its fire, from and to (over the floor).
const HOOD: (f32, f32) = (1.95, 2.2);

impl Thing {
    /// A fire's flue: how high over the floor its chimney's breast
    /// starts (on the lintel over a hearth or the hood over a forge, whose
    /// ends lie in the breast's sides: a breast begun lower would share
    /// their faces; in an oven's dome).
    fn flue(self) -> Option<f32> {
        match self {
            Thing::Hearth => Some(LINTEL.1),
            Thing::Oven => Some(1.4),
            Thing::Forge => Some(HOOD.1),
            _ => None,
        }
    }
}

/// Whether a room used for `what` is first of all for a fire.
pub fn for_a_fire(what: Use) -> bool {
    things(what).first().is_some_and(|t| t.flue().is_some())
}

/// A fire that was laid: the spot it is in, and how high over the floor
/// its chimney's breast starts.
#[derive(Clone, Copy, Debug)]
pub struct Fire {
    pub spot: Spot,
    pub from: f32,
}

fn things(what: Use) -> &'static [Thing] {
    use Thing::*;
    match what {
        Use::Hall => &[Hearth, Table, Bench, Chest, Shelf],
        Use::Kitchen => &[Hearth, Table, Barrels, Shelf, Sacks],
        Use::Chamber => &[Bed, Chest, Table, Shelf],
        Use::Bedroom => &[Bed, Chest, Bed, Shelf],
        Use::Dormitory => &[Bed, Bed, Bed, Chest],
        Use::Shop => &[Counter, Shelf, Crates, Shelf, Barrels],
        Use::Counting => &[Desk, Chest, Shelf, Chest],
        Use::Taproom => &[Barrels, Table, Bench, Hearth, Table, Bench],
        Use::Store => &[Crates, Barrels, Sacks, Shelf],
        Use::Granary => &[Sacks, Sacks, Crates, Sacks],
        Use::Smithy => &[Forge, Anvil, Vat, Shelf, Crates],
        Use::Bakery => &[Oven, Table, Sacks, Shelf],
        Use::Tannery => &[Vat, Rack, Vat, Rack, Barrels],
        Use::Weaving => &[Loom, Shelf, Loom, Chest],
        Use::Mill => &[Millstones, Sacks, Crates, Sacks],
        Use::Market => &[Table, Crates, Table, Barrels, Sacks],
        Use::Ward => &[Bed, Bed, Bed, Chest],
        Use::Chapel => &[Altar, Bench, Bench, Bench],
        Use::School => &[Desk, Bench, Bench, Shelf],
        Use::Bath => &[Tub, Bench, Tub, Hearth],
        Use::Stable => &[Stall, Stall, Hay, Stall],
        Use::Barn => &[Hay, Hay, Sacks, Crates],
        Use::Loft => &[Crates, Chest, Sacks, Hay],
        Use::Guild => &[Bench, Chest, Shelf, Bench],
        Use::Council => &[Bench, Desk, Bench, Chest],
        Use::Guard => &[Bed, Shelf, Table, Chest],
        Use::Ossuary => &[Bones, Bones, Bones, Altar],
        Use::Refectory => &[Table, Bench, Table, Bench],
        Use::Cellar => &[Barrels, Barrels, Crates, Shelf],
    }
}

/// Furnishes a room used for `what`: a thing in each of `spots`, a long
/// table down the `middle` of a hall that has room. A fire (a hearth, an
/// oven, a forge) is laid only in a spot a chimney can rise from. Returns
/// how many lights it lit (one at most, none unless `light`) and the fires
/// it laid: their chimneys are the caller's to build.
pub fn furnish(
    b: &mut Builder,
    what: Use,
    spots: &[Spot],
    middle: Option<Spot>,
    wood: [u8; 3],
    rng: &mut Rng,
    light: bool,
) -> (usize, Vec<Fire>) {
    let list = things(what);
    let mut fires = Vec::new();
    let mut lit = 0;
    let skip = rng.below(list.len().max(1));
    let rest = list.len().saturating_sub(1).max(1);
    // The first thing is what the room is for: in the first spot, or, a
    // fire, in the first a chimney can rise from (in none when there is none).
    let head = if for_a_fire(what) {
        spots.iter().position(|s| s.flue.is_some())
    } else {
        Some(0)
    };
    // A room whose first thing brings no flame (and with no table to set
    // a candlestick by) may need a sconce on its wall: its last spot is
    // kept clear under it, so the light falls on open floor.
    // (Only its first thing, what the room is for, is sure to be set.)
    let flames = list
        .first()
        .is_some_and(|t| matches!(t, Thing::Hearth | Thing::Oven | Thing::Forge | Thing::Altar));
    // (A table has a candlestick at its foot only when it is long enough.)
    let table = middle.is_some_and(|m| m.hi.y - m.lo.y > TABLE_LAMP)
        && matches!(
            what,
            Use::Hall | Use::Guild | Use::Refectory | Use::Taproom | Use::Council
        );
    // (A room whose fire finds no spot a chimney can rise from lays none.)
    let lit_by_head = flames && head.is_some();
    // (In a room of one spot the sconce takes it: hung over the thing the
    // room is for, a bed, the thing shades the sconce's own pool, and no
    // other wall of the room is known here.)
    let clear = (light && !lit_by_head && !table).then(|| spots.len().saturating_sub(1));
    for (i, s) in spots.iter().enumerate() {
        // The rest go round the other spots.
        let turn = if head.is_some_and(|h| i > h) {
            i - 1
        } else {
            i
        };
        let thing = if head == Some(i) {
            list.first()
        } else {
            list.get(1 + (turn + skip) % rest)
                .filter(|t| t.flue().is_none() || s.flue.is_some())
                .or_else(|| list.get(1 + (turn + skip + 1) % rest))
                .filter(|t| t.flue().is_none() || s.flue.is_some())
        };
        // Leave a spot empty now and then, so rooms differ.
        let empty = head != Some(i) && rng.chance(0.15);
        if clear == Some(i) {
            continue;
        }
        let Some(&thing) = thing else {
            continue;
        };
        if empty {
            continue;
        }
        if place(b, thing, &s.bay(), wood, light && lit == 0) {
            lit += 1;
        }
        if let Some(from) = thing.flue() {
            fires.push(Fire { spot: *s, from });
        }
    }
    if let (Some(m), Use::Hall | Use::Guild | Use::Refectory | Use::Taproom | Use::Council) =
        (middle, what)
    {
        let (lo, hi) = (m.lo, m.hi);
        let (y, mid) = (m.floor, (lo.x + hi.x) * 0.5);
        // Those who sit at it at night sit by a candlestick at its foot
        // (standing on the floor, so its light falls round it there).
        let lamp = light && lit == 0 && hi.y - lo.y > TABLE_LAMP;
        let end = if lamp { hi.y - 0.6 } else { hi.y };
        if lamp {
            candlestick(b, Vec3::new(mid, y, hi.y - 0.3));
            lit += 1;
        }
        b.of(mat::WOOD).tinted(wood);
        b.block(
            Vec3::new(lo.x, y + 0.72, lo.y),
            Vec3::new(hi.x, y + 0.8, end),
        );
        for z in [lo.y + 0.3, end - 0.4] {
            b.block(
                Vec3::new(mid - 0.3, y, z),
                Vec3::new(mid + 0.3, y + 0.72, z + 0.1),
            );
        }
    }
    // A room whose things brought no flame has a sconce on its wall, over
    // the spot kept clear for it.
    if light
        && lit == 0
        && let Some(s) = clear.and_then(|i| spots.get(i))
    {
        lantern(b, &s.bay(), 13.0);
        lit += 1;
    }
    b.tinted([255; 3]);
    (lit, fires)
}

/// A sconce on the wall of `s`, over its middle (`gothic::church::sconce`).
fn lantern(b: &mut Builder, s: &Bay, radius: f32) {
    let wall = s.point(s.len * 0.5, 0.0, 0.0);
    gothic::church::sconce(b, wall, s.out, wall.y, radius);
}

/// A box in a spot: along the wall, out from it, above the floor.
fn bx(b: &mut Builder, s: &Bay, u: (f32, f32), out: (f32, f32), y: (f32, f32)) {
    b.block(s.point(u.0, out.0, y.0), s.point(u.1, out.1, y.1));
}

fn col(b: &mut Builder, at: Vec3, r: f32, h: f32, n: usize) {
    b.column(at, r, h, n, 0.3);
}

/// An iron candlestick on the floor at `at`, its candle lit: the candle
/// stands up out of its pan, so the flame is seen past the pan's rim.
fn candlestick(b: &mut Builder, at: Vec3) {
    b.of(mat::IRON).tinted([70, 70, 76]);
    b.column(at, 0.18, 0.05, 6, 0.0);
    b.column(at, 0.03, 1.2, 4, 0.0);
    // (The pan and the candle are drawn either side of the flame, so the
    // flame is its own piece of glow, not run on into a fire's.)
    b.fine(|b| b.column(at + Vec3::Y * 1.2, 0.08, 0.03, 6, 0.0));
    let foot = at + Vec3::Y * 1.23;
    let top = foot + Vec3::Y * 0.26;
    b.of(mat::GLOW).tinted([255; 3]);
    b.fine(|b| {
        b.cone(
            &gothic::stone::ring(top, 0.025, 4, 0.0),
            top + Vec3::Y * 0.07,
        )
    });
    b.of(mat::WAX).tinted([240, 232, 210]);
    b.fine(|b| b.column(foot, 0.035, 0.26, 5, 0.0));
    b.light(top + Vec3::Y * 0.05, FLAME, 8.0);
}

fn fire(
    b: &mut Builder,
    s: &Bay,
    u: (f32, f32),
    out: (f32, f32),
    y: (f32, f32),
    light: bool,
) -> bool {
    b.of(mat::GLOW).tinted([255; 3]);
    b.fine(|b| bx(b, s, u, out, y));
    if light {
        b.light(
            s.point((u.0 + u.1) * 0.5, out.1 + 0.25, y.1 + 0.3),
            FLAME * 1.4,
            9.0,
        );
    }
    light
}

/// Builds `thing` in `s`. Whether it lit a light.
fn place(b: &mut Builder, thing: Thing, s: &Bay, wood: [u8; 3], light: bool) -> bool {
    let l = s.len;
    let stone = [176, 168, 152];
    let cloth = [196, 180, 150];
    match thing {
        Thing::Hearth => {
            b.of(mat::STONE).tinted(stone);
            bx(b, s, (0.1, 0.32), (0.0, 0.6), (0.0, 1.3));
            bx(b, s, (l - 0.32, l - 0.1), (0.0, 0.6), (0.0, 1.3));
            bx(b, s, (0.1, l - 0.1), (0.0, 0.6), LINTEL);
            b.of(mat::WOOD).tinted([40, 30, 24]);
            let m = (l * 0.33).min(0.5);
            bx(b, s, (m - 0.05, l - m + 0.05), (0.1, 0.45), (0.0, 0.12));
            return fire(b, s, (m, l - m), (0.15, 0.4), (0.12, 0.36), light);
        }
        Thing::Oven => {
            b.of(mat::BRICK).tinted([170, 100, 70]);
            bx(b, s, (0.05, l - 0.05), (0.0, 0.85), (0.0, 0.8));
            b.taper(
                &s.rect((0.05, l - 0.05), (0.0, 0.85), 0.8),
                &s.rect((0.35, l - 0.35), (0.2, 0.65), 1.5),
            );
            let m = (l * 0.33).min(0.5);
            return fire(b, s, (m, l - m), (0.8, 0.9), (0.85, 1.15), light);
        }
        Thing::Forge => {
            b.of(mat::STONE).tinted(stone);
            bx(b, s, (0.1, l - 0.1), (0.0, 0.8), (0.0, 0.85));
            bx(b, s, (0.1, l - 0.1), (0.0, 0.15), (0.85, 2.1));
            // The hood that gathers the smoke into the chimney.
            bx(b, s, (0.1, l - 0.1), (0.0, 0.8), HOOD);
            return fire(b, s, (0.4, l - 0.4), (0.2, 0.65), (0.85, 0.95), light);
        }
        Thing::Anvil => {
            b.of(mat::WOOD).tinted(wood);
            col(b, s.point(l * 0.5, 0.5, 0.0), 0.24, 0.55, 8);
            b.of(mat::IRON).tinted([70, 70, 76]);
            bx(
                b,
                s,
                (l * 0.5 - 0.3, l * 0.5 + 0.3),
                (0.4, 0.6),
                (0.55, 0.8),
            );
        }
        Thing::Table => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.1, l - 0.1), (0.08, 0.8), (0.7, 0.78));
            bx(b, s, (0.2, 0.3), (0.14, 0.74), (0.0, 0.7));
            bx(b, s, (l - 0.3, l - 0.2), (0.14, 0.74), (0.0, 0.7));
        }
        Thing::Bench => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.1, l - 0.1), (0.06, 0.42), (0.4, 0.46));
            bx(b, s, (0.2, 0.28), (0.08, 0.4), (0.0, 0.4));
            bx(b, s, (l - 0.28, l - 0.2), (0.08, 0.4), (0.0, 0.4));
        }
        Thing::Bed => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.02, l - 0.02), (0.04, 0.9), (0.0, 0.4));
            bx(b, s, (0.02, 0.1), (0.04, 0.9), (0.4, 1.0));
            b.of(mat::CLOTH).tinted(cloth);
            bx(b, s, (0.1, l - 0.06), (0.08, 0.86), (0.4, 0.54));
        }
        Thing::Chest => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.3, l - 0.3), (0.05, 0.55), (0.0, 0.5));
            b.of(mat::IRON).tinted([60, 56, 52]);
            b.fine(|b| {
                bx(
                    b,
                    s,
                    (l * 0.5 - 0.05, l * 0.5 + 0.05),
                    (0.04, 0.57),
                    (0.0, 0.52),
                )
            });
        }
        Thing::Barrels => {
            b.of(mat::WOOD).tinted(wood);
            col(b, s.point(0.4, 0.42, 0.0), 0.34, 0.9, 8);
            col(b, s.point(l - 0.4, 0.42, 0.0), 0.34, 0.9, 8);
        }
        Thing::Crates => {
            b.of(mat::WOOD).tinted([120, 94, 60]);
            bx(b, s, (0.08, 0.7), (0.06, 0.68), (0.0, 0.6));
            bx(b, s, (0.78, l - 0.08), (0.06, 0.68), (0.0, 0.55));
            bx(b, s, (0.25, 0.75), (0.12, 0.62), (0.6, 1.05));
        }
        Thing::Sacks => {
            b.of(mat::CLOTH).tinted([170, 150, 110]);
            for u in [0.1, 0.55, 1.0] {
                if u + 0.42 > l {
                    continue;
                }
                b.taper(
                    &s.rect((u, u + 0.42), (0.08, 0.6), 0.0),
                    &s.rect((u + 0.1, u + 0.32), (0.2, 0.48), 0.7),
                );
            }
        }
        Thing::Shelf => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.08, 0.14), (0.0, 0.32), (0.0, 1.8));
            bx(b, s, (l - 0.14, l - 0.08), (0.0, 0.32), (0.0, 1.8));
            for y in [0.5, 1.0, 1.5] {
                bx(b, s, (0.08, l - 0.08), (0.0, 0.32), (y, y + 0.05));
            }
            // Jars and bundles on the shelves.
            b.of(mat::CLOTH).tinted([150, 120, 90]);
            b.fine(|b| {
                for (u, y) in [
                    (0.3, 0.55),
                    (0.8, 0.55),
                    (0.5, 1.05),
                    (1.0, 1.05),
                    (0.35, 1.55),
                ] {
                    if u + 0.2 < l {
                        bx(b, s, (u, u + 0.2), (0.06, 0.26), (y, y + 0.22));
                    }
                }
            });
        }
        Thing::Counter => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.0, l), (0.35, 0.85), (0.0, 0.95));
            bx(b, s, (0.0, l), (0.3, 0.9), (0.95, 1.0));
        }
        Thing::Desk => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.3, l - 0.3), (0.1, 0.7), (0.0, 0.75));
            b.taper(
                &[
                    s.point(0.3, 0.1, 0.75),
                    s.point(l - 0.3, 0.1, 0.75),
                    s.point(l - 0.3, 0.7, 0.75),
                    s.point(0.3, 0.7, 0.75),
                ],
                &[
                    s.point(0.3, 0.1, 1.0),
                    s.point(l - 0.3, 0.1, 1.0),
                    s.point(l - 0.3, 0.3, 0.92),
                    s.point(0.3, 0.3, 0.92),
                ],
            );
        }
        Thing::Loom => {
            b.of(mat::WOOD).tinted(wood);
            for u in [0.1, l - 0.2] {
                bx(b, s, (u, u + 0.1), (0.1, 0.2), (0.0, 1.7));
                bx(b, s, (u, u + 0.1), (0.7, 0.8), (0.0, 1.1));
                bx(b, s, (u, u + 0.1), (0.1, 0.8), (0.95, 1.05));
            }
            bx(b, s, (0.1, l - 0.1), (0.1, 0.2), (1.6, 1.7));
            bx(b, s, (0.1, l - 0.1), (0.7, 0.8), (1.0, 1.1));
            b.of(mat::CLOTH).tinted([150, 60, 50]);
            b.fine(|b| bx(b, s, (0.22, l - 0.22), (0.14, 0.16), (0.5, 1.6)));
        }
        Thing::Vat | Thing::Tub => {
            let (r, h) = if thing == Thing::Vat {
                (0.5, 0.8)
            } else {
                (0.62, 0.6)
            };
            b.of(mat::WOOD).tinted(wood);
            col(b, s.point(l * 0.5, 0.66, 0.0), r, h, 10);
            b.of(mat::WATER).tinted(if thing == Thing::Vat {
                [90, 70, 50]
            } else {
                [80, 110, 130]
            });
            b.fine(|b| col(b, s.point(l * 0.5, 0.66, h), r - 0.07, 0.02, 10));
        }
        Thing::Rack => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.1, 0.2), (0.25, 0.35), (0.0, 1.9));
            bx(b, s, (l - 0.2, l - 0.1), (0.25, 0.35), (0.0, 1.9));
            bx(b, s, (0.1, l - 0.1), (0.25, 0.35), (1.8, 1.9));
            b.of(mat::CLOTH).tinted([140, 100, 70]);
            b.fine(|b| bx(b, s, (0.3, l - 0.3), (0.29, 0.31), (0.6, 1.8)));
        }
        Thing::Stall => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.0, 0.1), (0.0, 0.95), (0.0, 1.3));
            bx(b, s, (0.2, l - 0.1), (0.0, 0.4), (0.0, 0.8));
            b.of(mat::DIRT).tinted([200, 170, 90]);
            b.fine(|b| bx(b, s, (0.25, l - 0.15), (0.05, 0.35), (0.8, 0.86)));
        }
        Thing::Hay => {
            b.of(mat::DIRT).tinted([200, 170, 90]);
            b.taper(
                &s.rect((0.0, l), (0.0, 0.92), 0.0),
                &s.rect((0.25, l - 0.25), (0.0, 0.5), 0.95),
            );
        }
        Thing::Millstones => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.05, l - 0.05), (0.03, 0.92), (0.0, 0.5));
            b.of(mat::STONE).tinted([150, 146, 138]);
            col(b, s.point(l * 0.5, 0.48, 0.5), 0.42, 0.26, 12);
            col(b, s.point(l * 0.5, 0.48, 0.76), 0.4, 0.24, 12);
            b.of(mat::WOOD).tinted(wood);
            col(b, s.point(l * 0.5, 0.48, 1.0), 0.07, 1.4, 6);
        }
        Thing::Altar => {
            b.of(mat::STONE).tinted([200, 194, 180]);
            bx(b, s, (0.15, l - 0.15), (0.05, 0.7), (0.0, 1.0));
            b.of(mat::CLOTH).tinted([230, 226, 214]);
            bx(b, s, (0.1, l - 0.1), (0.03, 0.72), (1.0, 1.04));
            b.of(mat::WAX).tinted([240, 232, 210]);
            b.fine(|b| {
                for u in [0.3, l - 0.3] {
                    b.column(s.point(u, 0.3, 1.04), 0.035, 0.3, 5, 0.0);
                }
            });
            return fire(
                b,
                s,
                (l * 0.5 - 0.04, l * 0.5 + 0.04),
                (0.26, 0.34),
                (1.34, 1.42),
                light,
            );
        }
        Thing::Arms => {
            // Two posts and two rails; spears stood against them, a shield
            // hung on the spears' shafts (its back on their fronts: one
            // shaft at least stands behind it, as they are nearer each
            // other than it is wide).
            b.of(mat::WOOD).tinted(wood);
            for u in [0.1, l - 0.18] {
                bx(b, s, (u, u + 0.08), (0.04, 0.14), (0.0, 1.7));
            }
            for y in [0.45, 1.35] {
                bx(b, s, (0.1, l - 0.1), (0.14, 0.2), (y, y + 0.08));
            }
            let n = ((l - 0.5) / 0.3).floor().max(1.0) as usize;
            for i in 0..n {
                let u = 0.28 + i as f32 * (l - 0.56) / n as f32;
                b.of(mat::WOOD).tinted([120, 94, 60]);
                bx(b, s, (u, u + 0.04), (0.2, 0.24), (0.0, 1.85));
                b.of(mat::IRON).tinted([96, 98, 108]);
                b.cone(
                    &[
                        s.point(u - 0.02, 0.18, 1.85),
                        s.point(u + 0.06, 0.18, 1.85),
                        s.point(u + 0.06, 0.26, 1.85),
                        s.point(u - 0.02, 0.26, 1.85),
                    ],
                    s.point(u + 0.02, 0.22, 2.1),
                );
            }
            b.of(mat::IRON).tinted([70, 70, 76]);
            bx(
                b,
                s,
                (l * 0.5 - 0.25, l * 0.5 + 0.25),
                (0.24, 0.29),
                (0.6, 1.25),
            );
        }
        Thing::Bones => {
            b.of(mat::STONE).tinted(stone);
            bx(b, s, (0.0, l), (0.0, 0.5), (0.0, 0.5));
            bx(b, s, (0.0, l), (0.0, 0.3), (0.5, 1.7));
            // Skulls in rows on the ledge and the shelves above.
            b.of(mat::WAX).tinted([226, 218, 196]);
            b.fine(|b| {
                let n = (l / 0.3).floor() as usize;
                for i in 0..n {
                    let u = 0.06 + i as f32 * 0.3;
                    bx(b, s, (u, u + 0.2), (0.3, 0.48), (0.5, 0.7));
                    bx(b, s, (u + 0.05, u + 0.23), (0.3, 0.44), (0.7, 0.88));
                }
            });
        }
    }
    false
}

/// How a furnished room is fitted out: its timber's colour, its cloth's
/// (a banner's field, a bed's cover), how high it is from its floor to
/// its ceiling, and whether its fire is lit (a light).
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub wood: [u8; 3],
    pub cloth: [u8; 3],
    pub high: f32,
    pub light: bool,
}

/// How long a bay a thing needs, and the most it takes.
fn room_for(thing: Thing) -> (f32, f32) {
    match thing {
        Thing::Hearth => (1.6, 2.4),
        Thing::Bed => (1.9, 2.1),
        Thing::Table => (1.2, 2.2),
        Thing::Bench => (1.0, 2.0),
        Thing::Chest => (1.1, 1.5),
        Thing::Desk => (1.2, 1.6),
        Thing::Shelf => (1.0, 1.6),
        Thing::Barrels => (1.5, 1.7),
        Thing::Crates => (1.5, 1.7),
        Thing::Arms => (1.2, 1.8),
        _ => (1.2, 2.0),
    }
}

/// How far out from its wall a thing stands, and how high: what
/// [`place`] builds of it (a hearth with its breast: a ceiling's height
/// over its lintel at least).
fn reach_of(thing: Thing) -> (f32, f32) {
    match thing {
        Thing::Hearth => (0.6, LINTEL.1 + 0.1),
        Thing::Bed => (0.9, 1.0),
        Thing::Table => (0.8, 0.78),
        Thing::Bench => (0.42, 0.46),
        Thing::Chest => (0.57, 0.52),
        Thing::Desk => (0.7, 1.0),
        Thing::Shelf => (0.32, 1.8),
        Thing::Barrels => (0.76, 0.9),
        Thing::Crates => (0.68, 1.05),
        Thing::Arms => (0.29, 2.1),
        Thing::Altar => (0.72, 1.42),
        // (The deepest and the tallest of the rest: a stall, millstones.)
        _ => (0.95, 2.4),
    }
}

/// Whether `thing` stands in `bay` under the ceiling of `fit` whole: as
/// long as it needs, and neither out past the bay's depth (into an aisle)
/// nor up into the floor above.
fn fits(thing: Thing, bay: &Bay, fit: &Fit) -> bool {
    let (deep, high) = reach_of(thing);
    room_for(thing).0 <= bay.len && deep <= bay.deep && high <= fit.high
}

/// The first of `left` that fits in `bay` ([`fits`]), taken from it and
/// stood in the bay's middle. None when none fits: nothing stands there.
fn stand_one(b: &mut Builder, bay: &Bay, left: &mut Vec<Thing>, fit: &Fit) -> Option<(Thing, Bay)> {
    let at = left.iter().position(|t| fits(*t, bay, fit))?;
    let thing = left.remove(at);
    let s = bay.middle(room_for(thing).1);
    place(b, thing, &s, fit.wood, false);
    Some((thing, s))
}

/// Stands the first of `things` that fits in `bay` ([`fits`]) in its
/// middle, without a light. Whether one stood.
fn stand(b: &mut Builder, bay: &Bay, things: &[Thing], fit: &Fit) -> bool {
    stand_one(b, bay, &mut things.to_vec(), fit).is_some()
}

/// A hearth in `bay` with its breast up to the ceiling, when it fits
/// ([`fits`]). Whether it lit a light.
fn hearth(b: &mut Builder, bay: &Bay, fit: &Fit) -> bool {
    if !fits(Thing::Hearth, bay, fit) {
        return false;
    }
    let s = bay.middle(room_for(Thing::Hearth).1);
    let lit = place(b, Thing::Hearth, &s, fit.wood, fit.light);
    b.of(mat::STONE).tinted([176, 168, 152]);
    bx(b, &s, (0.3, s.len - 0.3), (0.0, 0.5), (LINTEL.1, fit.high));
    lit
}

/// A banner on the wall of `bay`, in its middle: a field of the room's
/// cloth with a charge of gold on it, hung from a rod, flat on the wall
/// and well over a head.
fn banner(b: &mut Builder, bay: &Bay, fit: &Fit) {
    let wide = (bay.len - 0.1).min(0.9);
    const FOOT: f32 = 1.85;
    let top = (fit.high - 0.2).min(3.1);
    if wide < 0.5 || top < FOOT + 0.6 {
        return;
    }
    let s = bay.middle(wide);
    b.of(mat::CLOTH).tinted(fit.cloth);
    bx(b, &s, (0.0, wide), (0.0, 0.04), (FOOT, top));
    b.of(mat::CLOTH).tinted([212, 170, 60]);
    let mid = (FOOT + top) * 0.5;
    bx(
        b,
        &s,
        (wide * 0.5 - 0.15, wide * 0.5 + 0.15),
        (0.04, 0.055),
        (mid - 0.2, mid + 0.2),
    );
    b.of(mat::WOOD).tinted(fit.wood);
    bx(b, &s, (-0.06, wide + 0.06), (0.0, 0.07), (top, top + 0.05));
}

/// A great hall: a banquet table down `table` (a stretch of open floor,
/// `len` long and `deep` wide) with a bench either side, and at its far
/// end, where the floor is long enough, a dais with the high table across
/// it and a bench behind; a hearth in `hearth` with its breast (its fire
/// the hall's light); a banner on each of `hangings` (stretches of plain
/// wall); a bench or a chest in each of `seats`. Returns how many lights it lit.
///
/// Like every `furnish_*` here, it builds into the builder as it is set:
/// the caller must have set `b.inner(true)`, so that the things and their
/// lights are of the inside. Nothing stands in a bay it does not fit
/// whole ([`fits`]).
pub fn furnish_great_hall(
    b: &mut Builder,
    table: &Bay,
    hearth_in: Option<&Bay>,
    hangings: &[Bay],
    seats: &[Bay],
    fit: &Fit,
) -> usize {
    let lit = hearth_in.is_some_and(|bay| hearth(b, bay, fit));
    for bay in hangings {
        banner(b, bay, fit);
    }
    for (i, bay) in seats.iter().enumerate() {
        let things: &[Thing] = if i % 2 == 0 {
            &[Thing::Bench, Thing::Chest]
        } else {
            &[Thing::Chest, Thing::Bench]
        };
        stand(b, bay, things, fit);
    }
    // The dais, when the floor is long enough for it and a table before it.
    const DAIS: f32 = 1.5;
    let dais = table.len >= DAIS + 2.5 && table.deep >= 2.0 && fit.high >= 0.94;
    let long = if dais {
        table.len - DAIS - 0.7
    } else {
        table.len
    };
    if dais {
        let from = table.len - DAIS;
        b.of(mat::WOOD).tinted(fit.wood.map(|c| c / 4 * 3));
        bx(b, table, (from, table.len), (0.0, table.deep), (0.0, 0.14));
        // (Across the hall: its bench at the far end, the table before it.)
        let across = |back: f32| Bay {
            at: table.point(table.len - back, 0.2, 0.14),
            along: table.out,
            out: -table.along,
            len: table.deep - 0.4,
            deep: DAIS,
        };
        place(b, Thing::Bench, &across(0.1).middle(3.0), fit.wood, false);
        place(b, Thing::Table, &across(0.65).middle(3.0), fit.wood, false);
    }
    if long >= 1.6 && table.deep >= 0.9 && fit.high >= 0.8 {
        let mid = table.deep * 0.5;
        b.of(mat::WOOD).tinted(fit.wood);
        bx(b, table, (0.0, long), (mid - 0.45, mid + 0.45), (0.72, 0.8));
        for u in [0.3, long - 0.4] {
            bx(b, table, (u, u + 0.1), (mid - 0.3, mid + 0.3), (0.0, 0.72));
        }
        if table.deep >= 1.9 {
            for side in [-1.0, 1.0] {
                let at = mid + side * 0.77;
                bx(
                    b,
                    table,
                    (0.1, long - 0.1),
                    (at - 0.18, at + 0.18),
                    (0.4, 0.46),
                );
                for u in [0.3, long - 0.38] {
                    bx(b, table, (u, u + 0.08), (at - 0.16, at + 0.16), (0.0, 0.4));
                }
            }
        }
    }
    b.tinted([255; 3]);
    usize::from(lit)
}

/// A chamber to live in: a stone hearth with its breast in `hearth` (its
/// fire the chamber's light), and in `bays`, in turn, a bed, a chest, a
/// lectern and a bookshelf (in each the first of those left that it has
/// room for). Returns how many lights it lit. The caller must have set
/// `b.inner(true)`.
pub fn furnish_chamber(b: &mut Builder, hearth_in: Option<&Bay>, bays: &[Bay], fit: &Fit) -> usize {
    let lit = hearth_in.is_some_and(|bay| hearth(b, bay, fit));
    let mut left = vec![Thing::Bed, Thing::Chest, Thing::Desk, Thing::Shelf];
    // (A bed's cover is the chamber's cloth.)
    for bay in bays {
        if let Some((Thing::Bed, s)) = stand_one(b, bay, &mut left, fit) {
            b.of(mat::CLOTH).tinted(fit.cloth);
            bx(b, &s, (0.7, s.len - 0.06), (0.06, 0.88), (0.54, 0.58));
        }
    }
    b.tinted([255; 3]);
    usize::from(lit)
}

/// A guardroom: in `bays`, in turn, a rack of arms, a sturdy table, a
/// bench, barrels and crates (in each the first of those left that it has
/// room for). The caller must have set `b.inner(true)`.
pub fn furnish_guardroom(b: &mut Builder, bays: &[Bay], fit: &Fit) {
    let mut left = vec![
        Thing::Arms,
        Thing::Table,
        Thing::Barrels,
        Thing::Crates,
        Thing::Bench,
    ];
    for bay in bays {
        stand_one(b, bay, &mut left, fit);
    }
    b.tinted([255; 3]);
}

/// A dungeon: `cell` (a stretch of wall, `deep` of floor before it) shut
/// off by an iron grate along its front, and along each of its ends that
/// `ends` names (an end at a wall needs none), a bench and chains inside
/// it; barrels, crates and a bench in `bays`. With `fit.light`, the last
/// of `bays` is kept clear under a dim sconce. Returns how many lights it
/// lit. The caller must have set `b.inner(true)`.
pub fn furnish_dungeon(
    b: &mut Builder,
    cell: Option<(&Bay, [bool; 2])>,
    bays: &[Bay],
    fit: &Fit,
) -> usize {
    if let Some((cell, ends)) = cell {
        let high = (fit.high - 0.1).min(2.0);
        b.of(mat::IRON).tinted([60, 58, 62]);
        // The bars, a hand apart, and the rails that hold them.
        let n = (cell.len / 0.16).floor().max(1.0) as usize;
        for i in 0..n {
            let u = (i as f32 + 0.5) * cell.len / n as f32;
            bx(
                b,
                cell,
                (u - 0.02, u + 0.02),
                (cell.deep - 0.04, cell.deep),
                (0.0, high),
            );
        }
        for y in [0.9, high - 0.06] {
            bx(
                b,
                cell,
                (0.0, cell.len),
                (cell.deep - 0.05, cell.deep + 0.01),
                (y, y + 0.06),
            );
        }
        let [first, last] = ends;
        for (u, shut) in [(0.0, first), (cell.len - 0.04, last)] {
            if !shut {
                continue;
            }
            let m = ((cell.deep - 0.1) / 0.16).floor().max(1.0) as usize;
            for i in 0..m {
                let out = (i as f32 + 0.5) * (cell.deep - 0.1) / m as f32;
                bx(
                    b,
                    cell,
                    (u, u + 0.04),
                    (out - 0.02, out + 0.02),
                    (0.0, high),
                );
            }
            for y in [0.9, high - 0.06] {
                bx(
                    b,
                    cell,
                    (u - 0.01, u + 0.05),
                    (0.0, cell.deep - 0.05),
                    (y, y + 0.06),
                );
            }
        }
        // A bench against the wall, and chains over it.
        let inside = cell.middle(cell.len - 0.6);
        stand(b, &inside, &[Thing::Bench], fit);
        b.of(mat::IRON).tinted([70, 70, 76]);
        b.fine(|b| {
            for u in [cell.len * 0.5 - 0.5, cell.len * 0.5 + 0.5] {
                bx(b, cell, (u - 0.06, u + 0.06), (0.0, 0.03), (1.3, 1.42));
                bx(b, cell, (u - 0.02, u + 0.02), (0.0, 0.03), (1.0, 1.3));
            }
        });
    }
    let lamp = if fit.light {
        bays.len().checked_sub(1)
    } else {
        None
    };
    let mut left = vec![Thing::Barrels, Thing::Crates, Thing::Bench, Thing::Barrels];
    for (i, bay) in bays.iter().enumerate() {
        if lamp == Some(i) {
            lantern(b, bay, 7.0);
            continue;
        }
        stand_one(b, bay, &mut left, fit);
    }
    b.tinted([255; 3]);
    usize::from(lamp.is_some())
}

/// A chapel: a stone altar under its cloth in `altar` (its candles the
/// chapel's light), and a bench in each of `pews` (a line on the open
/// floor each: a row either side of the aisle). Returns how many lights
/// it lit. The caller must have set `b.inner(true)`.
pub fn furnish_chapel(b: &mut Builder, altar: &Bay, pews: &[Bay], fit: &Fit) -> usize {
    let lit = fits(Thing::Altar, altar, fit) && {
        let s = altar.middle(room_for(Thing::Altar).1);
        place(b, Thing::Altar, &s, fit.wood, fit.light)
    };
    for bay in pews {
        stand(b, bay, &[Thing::Bench], fit);
    }
    b.tinted([255; 3]);
    usize::from(lit)
}

/// An ossuary: a rack of bones in each of `bays` that has room for one.
/// Returns how many stood. The caller must have set `b.inner(true)`.
pub fn furnish_ossuary(b: &mut Builder, bays: &[Bay], fit: &Fit) -> usize {
    let stood = bays
        .iter()
        .filter(|bay| stand(b, bay, &[Thing::Bones], fit))
        .count();
    b.tinted([255; 3]);
    stood
}

/// A regular ring of posts round `centre` (a well's wall, a fountain's basin).
pub fn ring_wall(b: &mut Builder, centre: Vec3, r: f32, thick: f32, h: f32, n: usize) {
    let (outer, inner) = (ring(centre, r, n, 0.0), ring(centre, r - thick, n, 0.0));
    for i in 0..n {
        let j = (i + 1) % n;
        let (Some(&a), Some(&c), Some(&ia), Some(&ic)) =
            (outer.get(i), outer.get(j), inner.get(i), inner.get(j))
        else {
            continue;
        };
        b.prism(&[a, c, ic, ia], Vec3::Y * h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hall whose fire finds no flue and whose table is too short for a
    /// candlestick still has a flame: its sconce.
    #[test]
    fn a_hall_with_a_short_table_is_lit() {
        let spot = |x: f32| Spot {
            lo: Vec2::new(x, 0.0),
            hi: Vec2::new(x + 2.0, 0.8),
            floor: 0.15,
            toward: 1.0,
            back: true,
            flue: None,
        };
        let spots = [spot(0.0), spot(2.5), spot(5.0)];
        let middle = Spot {
            lo: Vec2::new(2.0, 2.0),
            hi: Vec2::new(3.0, 4.0),
            ..spot(0.0)
        };
        let mut b = Builder::default();
        let rng = &mut Rng::stream(1, 2, 3);
        let (lit, _) = furnish(
            &mut b,
            Use::Hall,
            &spots,
            Some(middle),
            [90, 64, 40],
            rng,
            true,
        );
        assert!(lit > 0, "a hall with a 2 m table and no flue has no flame");
    }

    /// A bay too shallow or a ceiling too low for a thing is left empty:
    /// nothing pokes out past the bay into an aisle or up into a floor.
    /// What does stand in a bay stays within it, and the arms rack's
    /// shield is hung on its spears, not before them.
    #[test]
    fn a_thing_stands_whole_in_its_bay_or_not_at_all() {
        let bay = |deep: f32| Bay {
            at: Vec3::new(1.0, 0.5, 2.0),
            along: Vec3::X,
            out: Vec3::Z,
            len: 2.0,
            deep,
        };
        let fit = |high: f32| Fit {
            wood: [90, 64, 40],
            cloth: [150, 40, 36],
            high,
            light: true,
        };
        // Narrow: no bed, no hearth, no light.
        let mut b = Builder::default();
        let lit = furnish_chamber(&mut b, Some(&bay(0.2)), &[bay(0.2)], &fit(3.0));
        assert_eq!(lit, 0, "a hearth lit in a bay 0.2 m deep");
        assert!(b.stone.vertices.is_empty(), "a thing in a bay 0.2 m deep");
        assert!(!stand(&mut b, &bay(0.2), &[Thing::Bed], &fit(3.0)));
        // Low: no hearth under a ceiling lower than its lintel, and no hall table under 0.8 m.
        assert!(!hearth(&mut b, &bay(1.0), &fit(LINTEL.1 - 0.2)));
        assert_eq!(
            furnish_great_hall(&mut b, &bay(1.0), None, &[], &[], &fit(0.6)),
            0
        );
        assert!(b.stone.vertices.is_empty(), "furniture under a low ceiling");
        // Room enough: each thing the fort's rooms stand is within its
        // bay's length and depth and under its ceiling.
        for thing in [
            Thing::Hearth,
            Thing::Bed,
            Thing::Table,
            Thing::Bench,
            Thing::Chest,
            Thing::Desk,
            Thing::Shelf,
            Thing::Barrels,
            Thing::Crates,
            Thing::Arms,
        ] {
            let (deep, high) = reach_of(thing);
            let (within, under) = (bay(deep), fit(high));
            assert!(fits(thing, &within, &under), "{thing:?} in its own room");
            assert!(!fits(thing, &bay(deep - 0.05), &under), "{thing:?} narrow");
            assert!(!fits(thing, &within, &fit(high - 0.05)), "{thing:?} low");
            let mut b = Builder::default();
            if thing == Thing::Hearth {
                hearth(&mut b, &within, &under);
            } else {
                assert!(stand(&mut b, &within, &[thing], &under), "{thing:?}");
            }
            assert!(!b.stone.vertices.is_empty(), "{thing:?}: nothing stood");
            for v in &b.stone.vertices {
                let p = Vec3::from(v.pos) - within.at;
                assert!(
                    (-1e-3..=within.len + 1e-3).contains(&p.x)
                        && (-1e-3..=deep + 1e-3).contains(&p.z)
                        && (-1e-3..=high + 1e-3).contains(&p.y),
                    "{thing:?} reaches {p} out of its bay"
                );
            }
        }
        // The rack's shield: its back is on the front of a spear's shaft.
        let mut b = Builder::default();
        let rack = bay(1.0).middle(room_for(Thing::Arms).1);
        place(&mut b, Thing::Arms, &rack, [90, 64, 40], false);
        let all: Vec<Vec3> = b
            .stone
            .vertices
            .iter()
            .map(|v| Vec3::from(v.pos) - rack.at)
            .collect();
        let shield = (rack.len * 0.5 - 0.25, rack.len * 0.5 + 0.25);
        let back = all
            .iter()
            .filter(|p| (p.y - 0.6).abs() < 1e-3)
            .map(|p| p.z)
            .fold(f32::MAX, f32::min);
        let behind = all
            .iter()
            .any(|p| p.y > 1.8 && p.x > shield.0 && p.x < shield.1 && (p.z - back).abs() < 1e-3);
        assert!(behind, "the shield's back at {back} touches no shaft");
    }
}
