//! Closed-piece builders for chapels, monasteries, palaces, castles, squares,
//! blocks of houses, gardens, bell towers, town halls and town houses,
//! composed from the town's own builders (`secular`, `cloister`, `keep`,
//! `works`) and `gothic::church::tower_alone`.

use super::compose::{self, Looks};
use super::secular::{self, Fabric, Front, Roof, Use};
use super::{Built, Door, Kind, Lot, Place, Room, RoomKind, works};
use crate::sets::cathedra::geom::{self, Builder, Layer, Light, Mesh, Vertex, mat};
use glam::{Vec2, Vec3};
use gothic::church::{self, Cap, Plan, West};
use gothic::room::RoomKind as GothicRoomKind;
use seed::Rng;
use std::f32::consts::FRAC_PI_2;

/// The ground a chapel, a monastery, a palace, a castle, a square, a block
/// of houses or a garden covers.
pub const PLOT: Vec2 = Vec2::splat(60.0);

const OPEN: f32 = 3.6;
const OVER: f32 = 1.5;
const GREAT_HALL: f32 = 7.5;
const STEPS: f32 = 6.0;
const SOIL: f32 = 0.3;

fn part(lot: &Lot, size: Vec2, k: u64) -> Lot {
    Lot {
        size,
        seed: seed::mix(lot.seed, k),
        district: lot.district,
    }
}

fn raised(
    kind: Kind,
    lot: &Lot,
    size: Vec2,
    k: u64,
    adjust: impl FnOnce(&mut secular::Spec),
) -> (Built, Vec2) {
    let need = kind.need();
    let at = part(lot, size.clamp(need.min, need.max), k);
    let mut spec = secular::spec(kind, &at);
    adjust(&mut spec);
    (secular::raise(&at, &spec), at.size)
}

fn ground(b: &mut Builder, kind: u8, tint: [u8; 3], lo: Vec2, hi: Vec2, top: f32) {
    b.of(kind).tinted(tint);
    b.block(Vec3::new(lo.x, -0.3, lo.y), Vec3::new(hi.x, top, hi.y));
}

fn slabs(b: &mut Builder, lo: Vec2, hi: Vec2, pits: &[(Vec2, Vec2)], y: (f32, f32)) {
    for (a, c) in super::ground(lo, hi, pits) {
        b.block(Vec3::new(a.x, y.0, a.y), Vec3::new(c.x, y.1, c.y));
    }
}

fn wall_round(b: &mut Builder, lo: Vec2, hi: Vec2, gate: f32, height: f32) {
    b.of(mat::STONE).tinted([176, 166, 146]);
    let t = 0.5;
    let mid = (lo.x + hi.x) * 0.5;
    for (a, c) in [(lo.x, mid - gate * 0.5), (mid + gate * 0.5, hi.x)] {
        b.block(Vec3::new(a, -0.3, lo.y), Vec3::new(c, height, lo.y + t));
    }
    b.block(
        Vec3::new(lo.x, -0.3, hi.y - t),
        Vec3::new(hi.x, height, hi.y),
    );
    for x in [lo.x, hi.x - t] {
        b.block(
            Vec3::new(x, -0.3, lo.y + t),
            Vec3::new(x + t, height, hi.y - t),
        );
    }
}

fn convert_mesh(m: gothic::stone::Mesh) -> Mesh {
    Mesh {
        vertices: m
            .vertices
            .into_iter()
            .map(|v| Vertex {
                pos: v.pos,
                normal: v.normal,
                uv: v.uv,
                mat: v.mat,
                tint: v.tint,
            })
            .collect(),
        indices: m.indices,
    }
}

fn convert_lights(lights: Vec<gothic::stone::Light>) -> Vec<Light> {
    lights
        .into_iter()
        .map(|l| Light {
            pos: l.pos,
            colour: l.colour,
            radius: l.radius,
        })
        .collect()
}

fn convert_gothic_builder(b: gothic::stone::Builder) -> Built {
    Built {
        stone: convert_mesh(b.stone),
        trim: convert_mesh(b.trim),
        glass: convert_mesh(b.glass),
        lights: convert_lights(b.lights),
        pieces: b.pieces,
        sheets: b.sheets,
        inside: Layer {
            stone: convert_mesh(b.inside.stone),
            trim: convert_mesh(b.inside.trim),
            glass: convert_mesh(b.inside.glass),
            lights: convert_lights(b.inside.lights),
            pieces: b.inside.pieces,
            sheets: b.inside.sheets,
        },
        ..Built::default()
    }
}

fn convert_room_kind(k: GothicRoomKind) -> RoomKind {
    match k {
        GothicRoomKind::Nave => RoomKind::Nave,
        GothicRoomKind::Aisle => RoomKind::Aisle,
        GothicRoomKind::Ambulatory => RoomKind::Ambulatory,
        GothicRoomKind::TowerChamber => RoomKind::TowerChamber,
        GothicRoomKind::Belfry => RoomKind::Belfry,
        GothicRoomKind::Walk => RoomKind::Walk,
        GothicRoomKind::Garth => RoomKind::Garth,
        GothicRoomKind::Chapel => RoomKind::Chapel,
        GothicRoomKind::Hall => RoomKind::Hall,
        GothicRoomKind::TowerStair => RoomKind::TowerStair,
        GothicRoomKind::Crypt => RoomKind::Crypt,
        GothicRoomKind::Hidden => RoomKind::Hidden,
        GothicRoomKind::Roof => RoomKind::Roof,
        GothicRoomKind::Yard => RoomKind::Yard,
        GothicRoomKind::Shop => RoomKind::Shop,
        GothicRoomKind::Kitchen => RoomKind::Kitchen,
        GothicRoomKind::Chamber => RoomKind::Chamber,
        GothicRoomKind::Taproom => RoomKind::Taproom,
        GothicRoomKind::Store => RoomKind::Store,
        GothicRoomKind::Workshop => RoomKind::Workshop,
        GothicRoomKind::Ward => RoomKind::Ward,
        GothicRoomKind::Bath => RoomKind::Bath,
        GothicRoomKind::Stable => RoomKind::Stable,
        GothicRoomKind::Cellar => RoomKind::Cellar,
    }
}

/// A town house: a merchant's house as wide as its lot, its gable to the
/// street (of the stone or the timber its district builds in).
pub fn town_house(lot: &Lot) -> Built {
    let mut spec = secular::spec(Kind::MerchantHouse, lot);
    spec.roof = Roof::Gable;
    secular::raise(lot, &spec)
}

/// A town hall: an arcaded market hall under the council's.
pub fn town_hall(lot: &Lot) -> Built {
    let mut spec = secular::spec(Kind::CouncilHouse, lot);
    spec.fabric = Fabric::Stone;
    spec.upper = GREAT_HALL;
    secular::raise(lot, &spec)
}

/// A bell tower: the tower of a parish church standing alone, its door to
/// the street behind its steps, in the middle of its lot.
pub fn bell_tower(lot: &Lot) -> Built {
    let (tower, size) = standing_tower(lot.seed, lot.size);
    tower.placed(Place::new(
        0.0,
        Vec3::new((lot.size.x - size.x) * 0.5, 0.0, 0.0),
    ))
}

fn standing_tower(seed: u64, room: Vec2) -> (Built, Vec2) {
    let over = |b: &Built, size: Vec2| {
        let (lo, _) = extent(b);
        (size.x - room.x).max(-lo.y).max(size.y - room.y).max(0.0)
    };
    let spire = |p: &Plan| {
        p.towers.first().is_some_and(|t| {
            matches!(t.cap, Cap::Stone | Cap::Openwork | Cap::Needle) && t.len >= t.top / 3.0
        })
    };
    let seed = seed::mix(seed, 0x70e2) as u32;
    let plans = || (seed..seed.saturating_add(1024)).map(Plan::parish);
    let mut best: Option<(f32, Built, Vec2)> = None;
    for p in plans()
        .filter(|p| p.west == West::Single && spire(p))
        .chain(plans().filter(|p| p.west == West::Single && !spire(p)))
    {
        let (b, size) = tower_alone(&p);
        let o = over(&b, size);
        if best.as_ref().is_none_or(|b| o < b.0) {
            best = Some((o, b, size));
        }
        if o == 0.0 {
            break;
        }
    }
    best.map_or_else(|| (Built::default(), Vec2::ZERO), |(_, b, size)| (b, size))
}

fn tower_alone(plan: &Plan) -> (Built, Vec2) {
    let turn = Place::new(FRAC_PI_2, Vec3::new(0.0, 0.0, STEPS));
    let mut b = gothic::stone::Builder::default();
    church::tower_alone(&mut b, plan);
    let mut built = convert_gothic_builder(b).placed(turn);
    let side = plan.towers.first().map_or(0.0, |t| t.side);
    let foot = |at: Vec3| (0.0..=side).contains(&at.x) && at.z.abs() <= side * 0.5;
    let doors: Vec<Door> = plan
        .doors()
        .into_iter()
        .filter(|d| foot(d.inside))
        .map(|d| Door {
            outside: d.outside,
            inside: d.inside,
        })
        .collect();
    let outside = doors.first().map(|d| d.outside);
    let tower = Built {
        rooms: plan
            .rooms()
            .into_iter()
            .filter(|r| {
                matches!(
                    r.kind,
                    GothicRoomKind::TowerChamber
                        | GothicRoomKind::Belfry
                        | GothicRoomKind::TowerStair
                )
            })
            .map(|r| {
                let mut way = r.way;
                if let (Some(first), Some(at)) = (way.first_mut(), outside) {
                    *first = at;
                }
                Room {
                    kind: convert_room_kind(r.kind),
                    name: r.name,
                    lo: r.lo,
                    hi: r.hi,
                    way,
                }
            })
            .collect(),
        doors,
        ..Built::default()
    }
    .placed(turn);
    built.doors = tower.doors;
    built.rooms = tower.rooms;
    let (lo, hi) = extent(&built);
    if lo.x > hi.x {
        return (built, Vec2::ZERO);
    }
    (
        built.placed(Place::new(0.0, Vec3::new(-lo.x, 0.0, 0.0))),
        Vec2::new(hi.x - lo.x, hi.y),
    )
}

fn extent(b: &Built) -> (Vec2, Vec2) {
    [&b.stone, &b.trim, &b.glass]
        .iter()
        .flat_map(|m| m.vertices.iter())
        .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), v| {
            let p = Vec2::new(v.pos[0], v.pos[2]);
            (lo.min(p), hi.max(p))
        })
}

/// A castle: its keep in a bailey inside a curtain wall.
pub fn castle(lot: &Lot) -> Built {
    super::keep::build(Kind::Castle, lot).0
}

/// A chapel in its churchyard.
pub fn chapel(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0xc4a9, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let size = Vec2::new(rng.range(8.0, 11.0), rng.range(15.0, 20.0));
    let (house, size) = raised(Kind::Almshouse, lot, size, 1, |s| {
        s.fabric = Fabric::Stone;
        s.front = Front::Door;
        s.roof = Roof::Gable;
        s.ground = 5.2;
        s.rooms = vec![(Use::Chapel, Use::Chapel)];
        s.cellar = None;
        s.pointed = true;
        s.bellcote = true;
        s.sign = false;
    });
    let at = Vec2::new((w - size.x) * 0.5, OPEN + 4.0);
    let mut built = compose::set(house, Looks::Front, at, size);
    let mut laid = vec![(at, at + size)];
    let yard = Vec2::new(w - 4.0, d - at.y - size.y - OPEN - 1.0);
    let need = Kind::Cemetery.need();
    if yard.cmpge(need.min).all() {
        let g0 = Vec2::new((w - yard.x) * 0.5, d - yard.y - 1.0);
        let graves = works::cemetery(&part(lot, yard, 2));
        compose::join(&mut built, compose::set(graves, Looks::Front, g0, yard));
    }
    let mut b = Builder::default();
    let mid = w * 0.5;
    let path = (Vec2::new(mid - 1.2, 0.5), Vec2::new(mid + 1.2, at.y));
    ground(&mut b, mat::DIRT, [196, 184, 156], path.0, path.1, 0.04);
    laid.push(path);
    let mut z = 2.0;
    while z < at.y - 1.5 {
        for x in [mid - 2.6, mid + 2.6] {
            cypress(&mut b, Vec3::new(x, 0.0, z), rng.range(6.0, 8.0));
        }
        z += 3.0;
    }
    b.of(mat::GRASS).tinted([96, 128, 70]);
    slabs(
        &mut b,
        Vec2::splat(0.5),
        lot.size - 0.5,
        &laid,
        (-0.3, 0.04),
    );
    wall_round(&mut b, Vec2::ZERO, lot.size, 3.6, 1.1);
    compose::join_builder(&mut built, b);
    built
}

/// A monastery: its church across the back, its cloister before it, the
/// brothers' range beside the cloister.
pub fn monastery(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0x3045, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let (tower, t) = standing_tower(lot.seed, Kind::BellTower.need().max);
    let back = d - OVER;
    let mut built = tower.placed(Place::new(0.0, Vec3::new(OVER, 0.0, back - t.y)));
    let nave = Vec2::new(w - 2.0 * OVER - t.x - 1.0, 12.0);
    let (church, nave) = raised(Kind::Dormitory, lot, nave, 4, |s| {
        s.fabric = Fabric::Stone;
        s.front = Front::Door;
        s.roof = Roof::Gable;
        s.ground = 6.5;
        s.rooms = vec![(Use::Chapel, Use::Chapel)];
        s.cellar = None;
        s.pointed = true;
        s.bellcote = false;
        s.sign = false;
        s.lantern = false;
    });
    compose::join(
        &mut built,
        compose::set(
            church,
            Looks::Front,
            Vec2::new(OVER + t.x + 1.0, back - nave.y),
            nave,
        ),
    );
    let deep = Kind::Dormitory.need().min.y;
    let near = back - t.y.max(nave.y) - OPEN;
    let room = (w - 2.0 * OVER - deep - OPEN).min(near - OPEN);
    let need = Kind::Cloister.need();
    let side = rng.range(need.min.x, room.clamp(need.min.x, need.max.x));
    let c = Vec2::new(OVER, near - side);
    let cloister = compose::set(
        super::cloister::build(&part(lot, Vec2::splat(side), 1)),
        Looks::Front,
        c,
        Vec2::splat(side),
    );
    garth(&mut built, lot, &cloister, rng);
    compose::join(&mut built, cloister);
    let (range, size) = raised(Kind::Dormitory, lot, Vec2::new(side, deep), 2, |s| {
        s.fabric = Fabric::Stone;
        s.pointed = true;
    });
    let ext = Looks::Left.extent(size);
    compose::join(
        &mut built,
        compose::set(range, Looks::Left, Vec2::new(w - ext.x - OVER, c.y), size),
    );
    built
}

fn garth(built: &mut Built, lot: &Lot, cloister: &Built, rng: &mut Rng) {
    let Some(g) = cloister.rooms.iter().find(|r| r.kind == RoomKind::Garth) else {
        return;
    };
    let (lo, hi) = (Vec2::new(g.lo.x, g.lo.z), Vec2::new(g.hi.x, g.hi.z));
    let end = g
        .way
        .last()
        .map_or((lo + hi) * 0.5, |p| Vec2::new(p.x, p.z));
    let n = Kind::Well.need().min;
    let mid = (lo + hi) * 0.5;
    let mut well = mid - n * 0.5;
    if (end.x - mid.x).abs() < n.x * 0.5 + 1.0 && (end.y - mid.y).abs() < n.y * 0.5 + 1.0 {
        well.x = (end.x + 1.5).min(hi.x - n.x - 3.0);
    }
    compose::join(
        built,
        compose::set(works::well(&part(lot, n, 98)), Looks::Front, well, n),
    );
    let path = 1.2;
    let mut b = Builder::default();
    let mut beds = Vec::new();
    let left = end.x.min(well.x) - path;
    let right = (well.x + n.x).max(end.x) + path;
    for (x0, x1) in [(lo.x + SOIL, left), (right, hi.x - SOIL)] {
        for (z0, z1) in [
            (lo.y + SOIL, well.y - path),
            (well.y + n.y + path, hi.y - SOIL),
        ] {
            if x1 - x0 < 2.0 || z1 - z0 < 2.0 {
                continue;
            }
            let (lo, hi) = (Vec2::new(x0, z0), Vec2::new(x1, z1));
            let tall = rng.range(5.0, 7.0);
            bed(&mut b, (lo, hi), (0.7, 0.4), ((lo + hi) * 0.5, tall), rng);
            beds.push((lo - SOIL, hi + SOIL));
        }
    }
    beds.push((well, well + n));
    b.of(mat::GRASS).tinted([96, 128, 70]);
    for (a, c) in super::ground(lo, hi, &beds) {
        b.block(Vec3::new(a.x, -0.3, a.y), Vec3::new(c.x, 0.04, c.y));
    }
    compose::join_builder(built, b);
}

/// A palace round a court.
pub fn palace(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0xba1a, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let deep = rng.range(11.5, 13.0);
    let roof = if rng.chance(0.5) {
        Roof::Hip
    } else {
        Roof::Eaves
    };
    let gap = OPEN + 1.0;
    let mut built = Built::default();
    let mut k = 0;
    let mut range = |built: &mut Built, looks: Looks, at: Vec2, long: f32, gate: bool| {
        let n = (long / Kind::Guildhall.need().max.x).ceil().max(1.0);
        let each = long / n;
        for i in 0..n as usize {
            k += 1;
            let middle = i == n as usize / 2;
            let (hall, size) = raised(Kind::Guildhall, lot, Vec2::new(each, deep), k, |s| {
                s.fabric = Fabric::Stone;
                s.roof = roof;
                s.front = if gate && middle {
                    Front::Gate
                } else {
                    Front::Door
                };
                s.rooms = vec![
                    (Use::Hall, Use::Kitchen),
                    (Use::Hall, Use::Chamber),
                    (Use::Chamber, Use::Bedroom),
                ];
                s.lantern = true;
                s.sign = false;
            });
            let along = i as f32 * each;
            let pos = match looks {
                Looks::Right | Looks::Left => at + Vec2::new(0.0, along),
                _ => at + Vec2::new(along, 0.0),
            };
            compose::join(built, compose::set(hall, looks, pos, size));
        }
    };
    let side = d - 2.0 * (OVER + deep + gap);
    range(
        &mut built,
        Looks::Front,
        Vec2::new(OVER, OVER),
        w - 2.0 * OVER,
        true,
    );
    range(
        &mut built,
        Looks::Front,
        Vec2::new(OVER, d - OVER - deep),
        w - 2.0 * OVER,
        false,
    );
    range(
        &mut built,
        Looks::Right,
        Vec2::new(OVER, OVER + deep + gap),
        side,
        false,
    );
    range(
        &mut built,
        Looks::Left,
        Vec2::new(w - OVER - deep, OVER + deep + gap),
        side,
        false,
    );
    let f = Kind::Fountain.need().max;
    compose::join(
        &mut built,
        compose::set(
            works::fountain(&part(lot, f, 99)),
            Looks::Front,
            (lot.size - f) * 0.5,
            f,
        ),
    );
    built
}

/// A block of houses round a court.
pub fn town_block(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0xb10c, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let mut built = Built::default();
    let passage = 3.2;
    let deep = rng.range(10.0, 12.0);
    for (row, looks, z) in [(0u64, Looks::Front, 0.0), (1, Looks::Back, d - deep - OVER)] {
        let mut x = 0.0;
        let mut k = 0u64;
        while x < w - 6.0 {
            if row == 0 && k == 2 {
                x += passage;
            }
            let wide = rng.range(7.0, 9.5).min(w - x);
            if wide < 6.5 {
                break;
            }
            let (house, size) = raised(
                Kind::House,
                lot,
                Vec2::new(wide, deep),
                row * 32 + k + 1,
                |s| {
                    s.roof = Roof::Gable;
                    s.fabric = Fabric::Timber;
                    s.jetty = if row == 0 && rng.chance(0.6) { 0.45 } else { 0.0 };
                },
            );
            compose::join(
                &mut built,
                compose::set(house, looks, Vec2::new(x, z), size),
            );
            x += size.x;
            k += 1;
        }
    }
    let n = Kind::Well.need().max;
    let mid = Vec2::new(w * 0.5, d * 0.5) - n * 0.5;
    compose::join(
        &mut built,
        compose::set(works::well(&part(lot, n, 99)), Looks::Front, mid, n),
    );
    built
}

/// A square: paved, a fountain in its middle, its bell tower at a back
/// corner, the town hall across its back, limes along its street.
pub fn piazza(lot: &Lot) -> Built {
    let (w, d) = (lot.size.x, lot.size.y);
    let mut built = Built::default();
    let hall_need = Kind::TownHall.need();
    let hall_size = Vec2::new(
        (w - Kind::BellTower.need().min.x - 2.0 * OVER).min(hall_need.max.x),
        hall_need.min.y,
    );
    let hall = town_hall(&part(lot, hall_size, 1));
    compose::join(
        &mut built,
        compose::set(
            hall,
            Looks::Front,
            Vec2::new(OVER, d - hall_size.y - OVER),
            hall_size,
        ),
    );
    let t = Kind::BellTower.need().min;
    let tower = bell_tower(&part(lot, t, 2));
    compose::join(
        &mut built,
        compose::set(tower, Looks::Front, Vec2::new(w - t.x, d - t.y), t),
    );
    let f = Kind::Fountain.need().max;
    let mid = Vec2::new(w * 0.5, (d - hall_size.y) * 0.5) - f * 0.5;
    compose::join(
        &mut built,
        compose::set(works::fountain(&part(lot, f, 3)), Looks::Front, mid, f),
    );
    let hall_lo = Vec2::new(OVER, d - hall_size.y - OVER);
    let covered = [
        (hall_lo, hall_lo + hall_size),
        (Vec2::new(w - t.x, d - t.y), Vec2::new(w, d)),
        (mid, mid + f),
    ];
    let mut b = Builder::default();
    b.of(mat::FLOOR).tinted([170, 160, 140]);
    slabs(&mut b, Vec2::ZERO, lot.size, &covered, (-0.3, 0.04));
    let rng = &mut Rng::stream(lot.seed, 0x91a2, 1);
    let n = ((w - 8.0) / 9.0).floor().max(1.0) as usize;
    for i in 0..n {
        let x = 4.0 + (i as f32 + 0.5) * (w - 8.0) / n as f32;
        lime(&mut b, Vec3::new(x, -0.3, 2.5), rng.range(6.5, 8.5));
    }
    compose::join_builder(&mut built, b);
    built
}

fn lime(b: &mut Builder, foot: Vec3, high: f32) {
    b.of(mat::WOOD).tinted([84, 66, 48]);
    b.column(foot, 0.2, high * 0.45, 6, 0.0);
    b.of(mat::LEAF).tinted([78, 116, 60]);
    let r = high * 0.28;
    let base = foot + Vec3::Y * high * 0.35;
    let belly = base + Vec3::Y * high * 0.25;
    b.taper(
        &geom::ring(base, r * 0.6, 10, 0.0),
        &geom::ring(belly, r, 10, 0.0),
    );
    b.cone(&geom::ring(belly, r, 10, 0.0), foot + Vec3::Y * high);
}

/// A formal garden.
pub fn garden(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0x9a4d, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let walk = rng.range(2.5, 3.5);
    let f = Kind::Fountain.need().max;
    let mid = lot.size * 0.5;
    let mut b = Builder::default();
    let (wx0, wx1) = (mid.x - walk * 0.5, mid.x + walk * 0.5);
    let (wz0, wz1) = (mid.y - walk * 0.5, mid.y + walk * 0.5);
    let (fl, fh) = (mid - f * 0.5, mid + f * 0.5);
    let edge = 0.5;
    let mut laid = vec![(fl, fh)];
    for (lo, hi) in [
        (Vec2::new(wx0, edge), Vec2::new(wx1, fl.y)),
        (Vec2::new(wx0, fh.y), Vec2::new(wx1, d - edge)),
        (Vec2::new(edge, wz0), Vec2::new(fl.x, wz1)),
        (Vec2::new(fh.x, wz0), Vec2::new(w - edge, wz1)),
    ] {
        ground(&mut b, mat::DIRT, [196, 184, 156], lo, hi, 0.04);
        laid.push((lo, hi));
    }
    let gap = 1.2;
    for (x0, x1) in [(edge + gap, wx0 - gap), (wx1 + gap, w - edge - gap)] {
        for (z0, z1) in [(edge + gap, wz0 - gap), (wz1 + gap, d - edge - gap)] {
            let corner = Vec2::new(
                if x1 < mid.x { x1 } else { x0 },
                if z1 < mid.y { z1 } else { z0 },
            );
            let inward = Vec2::new(
                if x1 < mid.x { -1.0 } else { 1.0 },
                if z1 < mid.y { -1.0 } else { 1.0 },
            );
            let h = rng.range(0.8, 1.2);
            let tall = rng.range(7.0, 10.0);
            bed(
                &mut b,
                (Vec2::new(x0, z0), Vec2::new(x1, z1)),
                (h, 0.6),
                (corner + inward * 2.0, tall),
                rng,
            );
            laid.push((Vec2::new(x0, z0) - SOIL, Vec2::new(x1, z1) + SOIL));
        }
    }
    b.of(mat::GRASS).tinted([96, 128, 70]);
    slabs(
        &mut b,
        Vec2::splat(edge),
        lot.size - edge,
        &laid,
        (-0.3, 0.04),
    );
    wall_round(&mut b, Vec2::ZERO, lot.size, walk, 1.6);
    let mut built = Built::from(b);
    compose::join(
        &mut built,
        compose::set(works::fountain(&part(lot, f, 1)), Looks::Front, fl, f),
    );
    built
}

fn bed(
    b: &mut Builder,
    (lo, hi): (Vec2, Vec2),
    (high, thick): (f32, f32),
    (tree, tall): (Vec2, f32),
    rng: &mut Rng,
) {
    let ((x0, z0), (x1, z1)) = (lo.into(), hi.into());
    b.of(mat::DIRT).tinted([104, 80, 58]);
    b.block(
        Vec3::new(x0 - SOIL, -0.3, z0 - SOIL),
        Vec3::new(x1 + SOIL, 0.06, z1 + SOIL),
    );
    b.of(mat::LEAF).tinted([70, 104, 58]);
    let t = thick;
    b.block(Vec3::new(x0, 0.0, z0), Vec3::new(x1, high, z0 + t));
    b.block(Vec3::new(x0, 0.0, z1 - t), Vec3::new(x1, high, z1));
    b.block(Vec3::new(x0, 0.0, z0 + t), Vec3::new(x0 + t, high, z1 - t));
    b.block(Vec3::new(x1 - t, 0.0, z0 + t), Vec3::new(x1, high, z1 - t));
    cypress(b, Vec3::new(tree.x, 0.0, tree.y), tall);
    const FLOWERS: [[u8; 3]; 4] = [
        [196, 60, 64],
        [214, 170, 60],
        [150, 84, 170],
        [226, 222, 210],
    ];
    let (fx0, fx1) = (x0 + t + 0.6, x1 - t - 0.6);
    let mut z = z0 + t + 0.6;
    let mut i = rng.below(FLOWERS.len());
    while z + 0.8 <= z1 - t - 0.6 {
        let tint = FLOWERS.get(i % FLOWERS.len()).copied().unwrap_or([200; 3]);
        b.of(mat::LEAF).tinted(tint);
        let near = (z + 0.4 - tree.y).abs() <= 1.6;
        let spans = if near {
            [(fx0, tree.x - 1.6), (tree.x + 1.6, fx1)]
        } else {
            [(fx0, fx1), (0.0, 0.0)]
        };
        for (xa, xb) in spans {
            if xb - xa > 0.5 {
                b.block(Vec3::new(xa, 0.0, z), Vec3::new(xb, 0.35, z + 0.8));
            }
        }
        z += 1.6;
        i += 1;
    }
}

fn cypress(b: &mut Builder, foot: Vec3, high: f32) {
    b.of(mat::WOOD).tinted([84, 60, 40]);
    b.column(foot, 0.18, high * 0.15, 6, 0.0);
    b.of(mat::LEAF).tinted([52, 82, 48]);
    let base = foot + Vec3::Y * high * 0.15;
    let r = high * 0.11;
    b.taper(
        &geom::ring(base, r * 0.7, 8, 0.0),
        &geom::ring(base + Vec3::Y * high * 0.35, r, 8, 0.0),
    );
    b.cone(
        &geom::ring(base + Vec3::Y * high * 0.35, r, 8, 0.0),
        foot + Vec3::Y * high,
    );
}
