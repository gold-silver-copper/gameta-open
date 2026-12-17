//! What stands in a room and says what the room is: hearths, tables,
//! beds, barrels, counters, anvils, ovens, vats, looms, altars. Each is
//! built of closed pieces on the floor, in a [`Spot`] against a wall.

use super::secular::Use;
use crate::sets::cathedra::church::FLAME;
use crate::sets::cathedra::geom::{Builder, mat, ring};
use glam::{Vec2, Vec3};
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
    /// `u` along the wall, `out` from it, `y` above the floor.
    fn at(&self, u: f32, out: f32, y: f32) -> Vec3 {
        if self.back {
            return Vec3::new(self.lo.x + u, self.floor + y, self.hi.y - out);
        }
        let x = if self.toward > 0.0 {
            self.lo.x + out
        } else {
            self.hi.x - out
        };
        Vec3::new(x, self.floor + y, self.lo.y + u)
    }

    fn len(&self) -> f32 {
        if self.back {
            self.hi.x - self.lo.x
        } else {
            self.hi.y - self.lo.y
        }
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
}

impl Thing {
    /// A fire's flue: how high over the floor its chimney's breast
    /// starts (in the hood over a hearth or a forge, in an oven's dome).
    fn flue(self) -> Option<f32> {
        match self {
            Thing::Hearth => Some(1.9),
            Thing::Oven => Some(1.4),
            Thing::Forge => Some(2.1),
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
        let Some(&thing) = thing else {
            continue;
        };
        if empty {
            continue;
        }
        if place(b, thing, s, wood, light && lit == 0) {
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
        b.of(mat::WOOD).tinted(wood);
        b.block(
            Vec3::new(lo.x, y + 0.72, lo.y),
            Vec3::new(hi.x, y + 0.8, hi.y),
        );
        for z in [lo.y + 0.3, hi.y - 0.4] {
            b.block(
                Vec3::new(mid - 0.3, y, z),
                Vec3::new(mid + 0.3, y + 0.72, z + 0.1),
            );
        }
    }
    b.tinted([255; 3]);
    (lit, fires)
}

/// A box in a spot: along the wall, out from it, above the floor.
fn bx(b: &mut Builder, s: &Spot, u: (f32, f32), out: (f32, f32), y: (f32, f32)) {
    b.block(s.at(u.0, out.0, y.0), s.at(u.1, out.1, y.1));
}

fn col(b: &mut Builder, at: Vec3, r: f32, h: f32, n: usize) {
    b.column(at, r, h, n, 0.3);
}

fn fire(
    b: &mut Builder,
    s: &Spot,
    u: (f32, f32),
    out: (f32, f32),
    y: (f32, f32),
    light: bool,
) -> bool {
    b.of(mat::GLOW).tinted([255; 3]);
    b.fine(|b| bx(b, s, u, out, y));
    if light {
        b.light(
            s.at((u.0 + u.1) * 0.5, out.1 + 0.25, y.1 + 0.3),
            FLAME * 1.4,
            9.0,
        );
    }
    light
}

/// Builds `thing` in `s`. Whether it lit a light.
fn place(b: &mut Builder, thing: Thing, s: &Spot, wood: [u8; 3], light: bool) -> bool {
    let l = s.len();
    let stone = [176, 168, 152];
    let cloth = [196, 180, 150];
    match thing {
        Thing::Hearth => {
            b.of(mat::STONE).tinted(stone);
            bx(b, s, (0.1, 0.32), (0.0, 0.6), (0.0, 1.3));
            bx(b, s, (l - 0.32, l - 0.1), (0.0, 0.6), (0.0, 1.3));
            bx(b, s, (0.1, l - 0.1), (0.0, 0.6), (1.3, 2.0));
            b.of(mat::WOOD).tinted([40, 30, 24]);
            let m = (l * 0.33).min(0.5);
            bx(b, s, (m - 0.05, l - m + 0.05), (0.1, 0.45), (0.0, 0.12));
            return fire(b, s, (m, l - m), (0.15, 0.4), (0.12, 0.36), light);
        }
        Thing::Oven => {
            b.of(mat::BRICK).tinted([170, 100, 70]);
            bx(b, s, (0.05, l - 0.05), (0.0, 0.85), (0.0, 0.8));
            b.taper(
                &[
                    s.at(0.05, 0.0, 0.8),
                    s.at(l - 0.05, 0.0, 0.8),
                    s.at(l - 0.05, 0.85, 0.8),
                    s.at(0.05, 0.85, 0.8),
                ],
                &[
                    s.at(0.35, 0.2, 1.5),
                    s.at(l - 0.35, 0.2, 1.5),
                    s.at(l - 0.35, 0.65, 1.5),
                    s.at(0.35, 0.65, 1.5),
                ],
            );
            let m = (l * 0.33).min(0.5);
            return fire(b, s, (m, l - m), (0.8, 0.9), (0.85, 1.15), light);
        }
        Thing::Forge => {
            b.of(mat::STONE).tinted(stone);
            bx(b, s, (0.1, l - 0.1), (0.0, 0.8), (0.0, 0.85));
            bx(b, s, (0.1, l - 0.1), (0.0, 0.15), (0.85, 2.1));
            // The hood that gathers the smoke into the chimney.
            bx(b, s, (0.1, l - 0.1), (0.0, 0.8), (1.95, 2.2));
            return fire(b, s, (0.4, l - 0.4), (0.2, 0.65), (0.85, 0.95), light);
        }
        Thing::Anvil => {
            b.of(mat::WOOD).tinted(wood);
            col(b, s.at(l * 0.5, 0.5, 0.0), 0.24, 0.55, 8);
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
            col(b, s.at(0.4, 0.42, 0.0), 0.34, 0.9, 8);
            col(b, s.at(l - 0.4, 0.42, 0.0), 0.34, 0.9, 8);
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
                    &[
                        s.at(u, 0.08, 0.0),
                        s.at(u + 0.42, 0.08, 0.0),
                        s.at(u + 0.42, 0.6, 0.0),
                        s.at(u, 0.6, 0.0),
                    ],
                    &[
                        s.at(u + 0.1, 0.2, 0.7),
                        s.at(u + 0.32, 0.2, 0.7),
                        s.at(u + 0.32, 0.48, 0.7),
                        s.at(u + 0.1, 0.48, 0.7),
                    ],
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
                    s.at(0.3, 0.1, 0.75),
                    s.at(l - 0.3, 0.1, 0.75),
                    s.at(l - 0.3, 0.7, 0.75),
                    s.at(0.3, 0.7, 0.75),
                ],
                &[
                    s.at(0.3, 0.1, 1.0),
                    s.at(l - 0.3, 0.1, 1.0),
                    s.at(l - 0.3, 0.3, 0.92),
                    s.at(0.3, 0.3, 0.92),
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
            col(b, s.at(l * 0.5, 0.66, 0.0), r, h, 10);
            b.of(mat::WATER).tinted(if thing == Thing::Vat {
                [90, 70, 50]
            } else {
                [80, 110, 130]
            });
            b.fine(|b| col(b, s.at(l * 0.5, 0.66, h), r - 0.07, 0.02, 10));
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
                &[
                    s.at(0.0, 0.0, 0.0),
                    s.at(l, 0.0, 0.0),
                    s.at(l, 0.92, 0.0),
                    s.at(0.0, 0.92, 0.0),
                ],
                &[
                    s.at(0.25, 0.0, 0.95),
                    s.at(l - 0.25, 0.0, 0.95),
                    s.at(l - 0.25, 0.5, 0.95),
                    s.at(0.25, 0.5, 0.95),
                ],
            );
        }
        Thing::Millstones => {
            b.of(mat::WOOD).tinted(wood);
            bx(b, s, (0.05, l - 0.05), (0.03, 0.92), (0.0, 0.5));
            b.of(mat::STONE).tinted([150, 146, 138]);
            col(b, s.at(l * 0.5, 0.48, 0.5), 0.42, 0.26, 12);
            col(b, s.at(l * 0.5, 0.48, 0.76), 0.4, 0.24, 12);
            b.of(mat::WOOD).tinted(wood);
            col(b, s.at(l * 0.5, 0.48, 1.0), 0.07, 1.4, 6);
        }
        Thing::Altar => {
            b.of(mat::STONE).tinted([200, 194, 180]);
            bx(b, s, (0.15, l - 0.15), (0.05, 0.7), (0.0, 1.0));
            b.of(mat::CLOTH).tinted([230, 226, 214]);
            bx(b, s, (0.1, l - 0.1), (0.03, 0.72), (1.0, 1.04));
            b.of(mat::WAX).tinted([240, 232, 210]);
            b.fine(|b| {
                for u in [0.3, l - 0.3] {
                    b.column(s.at(u, 0.3, 1.04), 0.035, 0.3, 5, 0.0);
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
