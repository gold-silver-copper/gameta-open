//! The farm and what is built like a farm's buildings: a farmstead round
//! its yard, a hermit's cell and chapel, a row of houses burnt out.

use super::compose::{self, Looks};
use super::secular::{self, Fabric, Front, Roof, Spec, Use};
use super::{Built, DOOR_OUT, District, Door, Kind, Lot, Room, RoomKind, works};
use glam::{Vec2, Vec3};
use gothic::stone::{Builder, Layer, mat};
use seed::Rng;

/// A building of the town's own builder on a lot of `size` (inside what
/// `kind` needs), and what it is.
fn raised(kind: Kind, size: Vec2, seed: u64, district: District) -> (Built, Vec2, Spec) {
    let need = kind.need();
    let lot = Lot {
        size: size.clamp(need.min, need.max),
        seed,
        district,
    };
    let spec = secular::spec(kind, &lot);
    (secular::raise(&lot, &spec), lot.size, spec)
}

fn fabric(f: Fabric) -> &'static str {
    match f {
        Fabric::Timber => "timber",
        Fabric::Stone => "stone",
        Fabric::Brick => "brick",
    }
}

/// How far a building's windowed front stands from what is before it: a
/// window looks onto 3 m of open ground at least.
const OPEN: f32 = 3.6;
/// How far the eaves and jetties of a front may stand out over its yard.
const OVER: f32 = 1.5;

/// A farmstead round its yard: the farmhouse across the back looking at
/// the road, a barn down one side and a byre down the other looking into
/// the yard, a low wall or a fence along the road with a gate, a yard of
/// trodden earth, sometimes a well in it.
pub(super) fn farmstead(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xfa53, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    // The front wall's depth and the room before the side buildings.
    let front = 1.6;
    // The barn on the left (its front looks right, into the yard), the byre on the right.
    let barn_deep = rng.range(11.0, 13.0);
    let byre_deep = rng.range(10.0, 11.5);
    let yard = (barn_deep, w - byre_deep);
    let house_kind = if lot.district == District::Poor || rng.chance(0.3) {
        Kind::Cottage
    } else {
        Kind::House
    };
    let hn = house_kind.need();
    let house_deep = rng
        .range(hn.min.y, hn.max.y)
        .min(d - front - OVER - 0.1 - Kind::Barn.need().min.x);
    let house_wide = (yard.1 - yard.0 - 1.0).clamp(hn.min.x, hn.max.x);
    let (house, house_size, house_spec) = raised(
        house_kind,
        Vec2::new(house_wide, house_deep),
        seed::mix(lot.seed, 1),
        lot.district,
    );
    let house_x = (yard.0 + yard.1 - house_size.x) * 0.5;
    let house_z = d - house_size.y;
    let mut built = compose::set(house, Looks::Front, Vec2::new(house_x, house_z), house_size);
    // Where the house's door opens on the yard, across from the road.
    let door_x = built
        .doors
        .first()
        .map_or(house_x + house_size.x * 0.5, |d| d.outside.x);
    // The side buildings stop short of the house's front, out of the way of its eaves.
    let long = house_z - front - OVER - 0.1;
    let (barn, barn_size, barn_spec) = raised(
        Kind::Barn,
        Vec2::new(long.min(rng.range(12.0, 20.0)), barn_deep),
        seed::mix(lot.seed, 2),
        lot.district,
    );
    compose::join(
        &mut built,
        compose::set(barn, Looks::Right, Vec2::new(0.0, front), barn_size),
    );
    let (byre, byre_size, byre_spec) = raised(
        Kind::Stable,
        Vec2::new(long.min(rng.range(9.0, 14.0)), byre_deep),
        seed::mix(lot.seed, 3),
        lot.district,
    );
    compose::join(
        &mut built,
        compose::set(
            byre,
            Looks::Left,
            Vec2::new(w - byre_size.y, front),
            byre_size,
        ),
    );
    let (y0, y1) = (barn_size.y, w - byre_size.y);
    let mut b = Builder::default();
    // The yard's trodden earth.
    b.of(mat::DIRT).tinted([150, 132, 104]);
    b.block(Vec3::new(y0, -0.3, 0.6), Vec3::new(y1, 0.02, house_z));
    // Along the road: a low stone wall or a fence, with a gate to the
    // yard across from the house's door, so the way in from the road runs
    // straight over the yard to it (inside the yard's frontage).
    let gate = rng.range(3.2, 4.2);
    let mid = door_x.min(y1 - gate * 0.5).max(y0 + gate * 0.5);
    let walled = rng.chance(0.55);
    for (a, c) in [(0.0, mid - gate * 0.5), (mid + gate * 0.5, w)] {
        if walled {
            b.of(mat::STONE).tinted([176, 166, 146]);
            b.block(
                Vec3::new(a, -0.3, 0.0),
                Vec3::new(c, rng.range(1.0, 1.3), 0.5),
            );
        } else {
            b.of(mat::WOOD).tinted([84, 60, 40]);
            let n = ((c - a) / 2.0).ceil().max(1.0) as usize;
            for i in 0..=n {
                let x = (a + (c - a) * i as f32 / n as f32).clamp(a + 0.08, c - 0.08);
                b.block(
                    Vec3::new(x - 0.08, -0.3, 0.17),
                    Vec3::new(x + 0.08, 1.2, 0.33),
                );
            }
            for y in [0.45, 0.95] {
                b.block(Vec3::new(a, y, 0.2), Vec3::new(c, y + 0.12, 0.3));
            }
        }
    }
    compose::join_builder(&mut built, b);
    // The gate is a way in from outside as a door is: where the lot's
    // floor stands over the land before it, steps go down to the land
    // (its inside half a metre onto the yard's earth).
    built.doors.push(Door {
        outside: Vec3::new(mid, 0.0, -DOOR_OUT),
        inside: Vec3::new(mid, 0.0, 0.6 + 0.5),
    });
    // A well beside the way from the gate to the house's door, on the
    // side with more room, where the yard is wide enough to keep it clear
    // of that way and of the windows.
    let well = 4.0;
    let (left, right) = (mid - gate * 0.5 - y0 - OPEN, y1 - OPEN - mid - gate * 0.5);
    let fits = left.max(right) >= well && house_z - 0.6 - OPEN - OVER >= well + 1.0;
    let has_well = fits && rng.chance(0.6);
    if has_well {
        let sub = Lot {
            size: Vec2::splat(well),
            seed: seed::mix(lot.seed, 4),
            district: lot.district,
        };
        let x = if left >= right {
            y0 + OPEN + (left - well) * 0.5
        } else {
            mid + gate * 0.5 + (right - well) * 0.5
        };
        let at = Vec2::new(x, house_z - OVER - OPEN - well);
        compose::join(
            &mut built,
            compose::set(works::well(&sub), Looks::Front, at, sub.size),
        );
    }
    built.rooms.push(Room {
        kind: RoomKind::Yard,
        name: "the farmyard",
        lo: Vec3::new(y0, 0.0, 0.6),
        hi: Vec3::new(y1, 3.0, house_z),
        way: Vec::new(),
    });
    let said = format!(
        "{} of {} storeys in {}, a {} barn, a {} byre, {}{}",
        house_kind.name(),
        house_spec.rooms.len(),
        fabric(house_spec.fabric),
        fabric(barn_spec.fabric),
        fabric(byre_spec.fabric),
        if walled { "a wall" } else { "a fence" },
        if has_well { ", a well" } else { "" },
    );
    (built, said)
}

/// A hermit's cell and chapel under one roof: a little building of stone
/// (now and then of timber) with pointed windows, one room the chapel and
/// the other the hermit's, where a fire is kept; a bell on the ridge of some.
pub(super) fn hermitage(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0x4e43, 1);
    let rooms = *rng
        .pick(&[
            (Use::Chapel, Use::Hall),
            (Use::Chapel, Use::Chamber),
            (Use::Hall, Use::Chapel),
            (Use::Chamber, Use::Chapel),
        ])
        .unwrap_or(&(Use::Chapel, Use::Hall));
    let fabric_of = if rng.chance(0.8) {
        Fabric::Stone
    } else {
        Fabric::Timber
    };
    let roof = if lot.size.x < 8.0 || rng.chance(0.5) {
        Roof::Gable
    } else if rng.chance(0.4) {
        Roof::Hip
    } else {
        Roof::Eaves
    };
    let spec = Spec {
        fabric: fabric_of,
        ground: rng.range(2.8, 3.5),
        upper: 2.7,
        jetty: 0.0,
        front: Front::Door,
        roof,
        rooms: vec![rooms],
        cellar: None,
        pointed: fabric_of == Fabric::Stone || rng.chance(0.5),
        stained: false,
        footing: 0.3,
        sign: false,
        lantern: rng.chance(0.3),
        bellcote: rng.chance(0.5),
        spire: false,
        wheel: false,
    };
    let built = secular::raise(lot, &spec);
    let said = format!(
        "{} then {}, {}",
        rooms.0.name(),
        rooms.1.name(),
        spec.fingerprint(lot)
    );
    (
        built,
        if spec.bellcote {
            said + ", a bell"
        } else {
            said
        },
    )
}

/// A row of two to four houses side by side, burnt out: no roof, no
/// floors over the ground, no glass; their walls broken off, here at the
/// first floor, there standing to the gable; the stone black with soot.
pub(super) fn burnt_row(lot: &Lot) -> (Built, String) {
    burnt_row_in(lot, (1.6, 3.4), (5.5, 9.0))
}

/// As `burnt_row`, with caller-chosen low and high wall-height ranges.
pub fn burnt_row_heights(lot: &Lot, lows: (f32, f32), highs: (f32, f32)) -> Built {
    burnt_row_in(lot, lows, highs).0
}

fn burnt_row_in(lot: &Lot, lows: (f32, f32), highs: (f32, f32)) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xb042, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let n = ((w / 7.5).round() as usize).clamp(2, 4);
    let each = w / n as f32;
    let mut row = Built::default();
    let mut fabrics = Vec::new();
    for i in 0..n {
        let kind = if d <= Kind::Cottage.need().max.y && rng.chance(0.5) {
            Kind::Cottage
        } else {
            Kind::House
        };
        let need = kind.need();
        let sub = Lot {
            size: Vec2::new(each, d).clamp(need.min, need.max),
            seed: seed::mix(lot.seed, i as u64 + 1),
            district: lot.district,
        };
        let mut spec = secular::spec(kind, &sub);
        spec.cellar = None;
        spec.bellcote = false;
        fabrics.push(fabric(spec.fabric));
        let mut house = secular::raise(&sub, &spec);
        // Burnt out: what was inside is gone.
        house.inside = Layer::default();
        let at = Vec2::new(i as f32 * each + (each - sub.size.x) * 0.5, 0.0);
        compose::join(&mut row, compose::set(house, Looks::Front, at, sub.size));
    }
    // How high the walls still stand along the row.
    let seed = seed::mix(lot.seed, 0xb11);
    let low = rng.range(lows.0, lows.1);
    let high = rng.range(highs.0, highs.1);
    let line = move |x: f32| low + (high - low) * compose::wave(seed, x, 4.5);
    let row = compose::strip(
        row,
        |p| {
            !(p.has(mat::ROOF) || p.has(mat::TILE) || p.has(mat::GLASS))
                && p.lo.y <= line((p.lo.x + p.hi.x) * 0.5)
        },
        |_| false,
        |_| false,
    );
    let mut row = compose::grounded(row);
    // Soot: the higher, the blacker.
    for v in &mut row.stone.vertices {
        let k = (0.62 - v.pos[1] * 0.04).clamp(0.3, 0.62);
        for c in v.tint.iter_mut().take(3) {
            *c = (f32::from(*c) * k) as u8;
        }
    }
    row.rooms.retain(|r| r.lo.y < 1.0);
    for r in &mut row.rooms {
        r.kind = RoomKind::Yard;
        r.name = "a burnt-out house";
    }
    let said = format!(
        "{n} houses ({}), broken off at {:.0} to {:.0} m",
        fabrics.join(", "),
        low,
        (high / 2.0).round() * 2.0
    );
    (row, said)
}
