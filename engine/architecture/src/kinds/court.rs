//! The kinds the old face grammar built, now of closed pieces like every
//! other kind: chapels in their graveyards, monasteries round a cloister,
//! palaces and blocks of houses round a court, castles, squares, gardens,
//! bell towers, town halls and town houses. Each is put together from what
//! the town already builds with: the town's own builder (`secular`), the
//! cloister, the keep, a church's tower, the works (a well, a fountain, a
//! graveyard).

use super::compose::{self, Looks};
use super::secular::{self, Fabric, Front, Roof, Use};
use super::{Built, Kind, Lot, Place, works};
use glam::{Vec2, Vec3};
use gothic::church::{self, Cap, Plan, West};
use gothic::room::RoomKind;
use gothic::stone::{Builder, mat};
use seed::Rng;
use std::f32::consts::FRAC_PI_2;

/// The ground a chapel, a monastery, a palace, a castle, a square, a block
/// of houses or a garden covers.
pub const PLOT: Vec2 = Vec2::splat(60.0);

/// How far a building's windowed front stands from what is before it: a
/// window looks onto 3.6 m of open ground at least.
const OPEN: f32 = 3.6;
/// How far eaves and jetties stand out over a building's walls.
const OVER: f32 = 1.5;
/// How high a great hall rises to its ceiling: a town hall's council
/// chamber over its market.
const GREAT_HALL: f32 = 7.5;

/// A lot of `size` for one part of a court, of the court's seed `k` and district.
fn part(lot: &Lot, size: Vec2, k: u64) -> Lot {
    Lot {
        size,
        seed: seed::mix(lot.seed, k),
        district: lot.district,
    }
}

/// A building of the town's own builder of `kind` on a lot of `size`
/// (inside what `kind` needs), changed by `adjust`, with the size it took.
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

/// Ground of `kind` over the rectangle from `lo` to `hi`, its top at `top`.
fn ground(b: &mut Builder, kind: u8, tint: [u8; 3], lo: Vec2, hi: Vec2, top: f32) {
    b.of(kind).tinted(tint);
    b.block(Vec3::new(lo.x, -0.3, lo.y), Vec3::new(hi.x, top, hi.y));
}

/// A low wall round the lot from `lo` to `hi`, a gate of `gate` in the
/// middle of its front.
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
    // The town's own hall: stone, its windows' glass stained, its council
    // chamber over the market a great hall (as high as a church's aisle),
    // so its windows are tall lancets.
    spec.fabric = Fabric::Stone;
    spec.stained = true;
    spec.upper = GREAT_HALL;
    secular::raise(lot, &spec)
}

/// How far in front of a bell tower's door its steps reach.
const STEPS: f32 = 6.0;

/// A bell tower: the tower of a parish church standing alone, its door to
/// the street behind its steps, in the middle of its lot.
pub fn bell_tower(lot: &Lot) -> Built {
    let (tower, size) = standing_tower(lot.seed, lot.size);
    tower.placed(Place::new(
        0.0,
        Vec3::new((lot.size.x - size.x) * 0.5, 0.0, 0.0),
    ))
}

/// The west tower of a parish church, standing alone with its steps
/// before its door: the first church from `seed` on whose single tower is spired and,
/// with its steps, fits `room`. Its steps begin at z 0 and its door looks
/// to -z; its left side is at x 0. With how much ground it takes.
fn standing_tower(seed: u64, room: Vec2) -> (Built, Vec2) {
    // How far a tower reaches past `room` (0: it fits).
    let over = |b: &Built, size: Vec2| {
        let (lo, _) = extent(b);
        (size.x - room.x).max(-lo.y).max(size.y - room.y).max(0.0)
    };
    // A real spire: a spire's cap, and one at least a third as tall as
    // the tower under it (a stub on a tall tower reads as none).
    let spire = |p: &Plan| {
        p.towers.first().is_some_and(|t| {
            matches!(t.cap, Cap::Stone | Cap::Openwork | Cap::Needle) && t.len >= t.top / 3.0
        })
    };
    // The first church from the seed's own place among the plans (lots
    // whose seeds are one apart get towers unlike one another) with one
    // west tower under a real spire (a tower standing alone is a
    // landmark) that fits; else the first single west tower that fits;
    // else (none fitting in all those tried) the one reaching least past.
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

/// The west tower of `plan` (one with [`West::Single`]) standing alone,
/// with its own door and rooms: its steps begin at z 0 and its door looks
/// to -z; its left side is at x 0. With how much ground it takes.
pub(super) fn tower_alone(plan: &Plan) -> (Built, Vec2) {
    // The church lies along its own x, its front facing -x, so a quarter
    // turn brings the front to -z, behind its steps.
    let turn = Place::new(FRAC_PI_2, Vec3::new(0.0, 0.0, STEPS));
    let mut b = Builder::default();
    church::tower_alone(&mut b, plan);
    let mut built = Built::from(b).placed(turn);
    let side = plan.towers.first().map_or(0.0, |t| t.side);
    // Its own door and rooms, with the ways its church gives them: a
    // single west tower's stair is climbed from its own foot, through its
    // west door, never through the nave.
    let foot = |at: Vec3| (0.0..=side).contains(&at.x) && at.z.abs() <= side * 0.5;
    let doors: Vec<_> = plan
        .doors()
        .into_iter()
        .filter(|d| foot(d.inside))
        .collect();
    // (Each way begins at its own door's outside, before its steps: what
    // its church's way crosses further out is the church's square.)
    let outside = doors.first().map(|d| d.outside);
    let tower = Built {
        rooms: plan
            .rooms()
            .into_iter()
            .filter(|r| {
                matches!(
                    r.kind,
                    RoomKind::TowerChamber | RoomKind::Belfry | RoomKind::TowerStair
                )
            })
            .map(|mut r| {
                if let (Some(first), Some(at)) = (r.way.first_mut(), outside) {
                    *first = at;
                }
                r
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
        // (Nothing was built: no single west tower.)
        return (built, Vec2::ZERO);
    }
    (
        built.placed(Place::new(0.0, Vec3::new(-lo.x, 0.0, 0.0))),
        Vec2::new(hi.x - lo.x, hi.y),
    )
}

/// The ground a building's stone, trim and glass cover, from its least
/// corner to its greatest.
fn extent(b: &Built) -> (Vec2, Vec2) {
    [&b.stone, &b.trim, &b.glass]
        .iter()
        .flat_map(|m| m.vertices.iter())
        .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), v| {
            let p = Vec2::new(v.pos[0], v.pos[2]);
            (lo.min(p), hi.max(p))
        })
}

/// A castle: its keep in a bailey inside a curtain of round towers, each
/// with a roofed turret, its gate between two roofed drums, a spire over
/// its keep (`keep::raise` for a castle, not a keep).
pub fn castle(lot: &Lot) -> Built {
    super::keep::raise(Kind::Castle, lot, None).0
}

/// A chapel in its churchyard: an aisleless stone chapel with stained
/// pointed windows under a flèche, set back from the street, a path to its
/// door between cypresses, the graveyard filling the ground behind it,
/// lawn over all, a low wall round all with a gate.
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
        s.stained = true;
        // A chapel's bell hangs under a flèche: its landmark.
        s.bellcote = true;
        s.spire = true;
        s.sign = false;
    });
    let at = Vec2::new((w - size.x) * 0.5, OPEN + 4.0);
    let mut built = compose::set(house, Looks::Front, at, size);
    // The graveyard fills the ground behind it.
    let mut laid = vec![(at, at + size)];
    let yard = Vec2::new(w - 4.0, d - at.y - size.y - OPEN - 1.0);
    let need = Kind::Cemetery.need();
    if yard.cmpge(need.min).all() {
        let g0 = Vec2::new((w - yard.x) * 0.5, d - yard.y - 1.0);
        let graves = works::cemetery(&part(lot, yard, 2));
        compose::join(&mut built, compose::set(graves, Looks::Front, g0, yard));
    }
    // A path from the gate to the door between two rows of cypresses,
    // lawn over the rest of the churchyard and the graveyard.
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
    super::slabs(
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

/// A monastery: its church across the back (a spired west tower and a
/// nave of stained glass), its cloister before it with a well and beds in
/// the garth, the brothers' range beside the cloister.
pub fn monastery(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0x3045, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    // Across the back, the church: its west tower on the left, its steps
    // to the cloister, and the nave beside it, its door to the cloister.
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
        s.stained = true;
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
    // Before it, the cloister, and the range beside the cloister, each
    // clear of the other's eaves by a window's open ground.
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

/// The garth of `cloister` (placed): a well in its middle (beside the end
/// of the way into it, if that is there), four planted beds round it,
/// each in a low hedge with a tree, lawn over the rest.
fn garth(built: &mut Built, lot: &Lot, cloister: &Built, rng: &mut Rng) {
    // The cloister's garth, and where its way in ends.
    let Some(g) = cloister.rooms.iter().find(|r| r.kind == RoomKind::Garth) else {
        return;
    };
    let (lo, hi) = (Vec2::new(g.lo.x, g.lo.z), Vec2::new(g.hi.x, g.hi.z));
    let end = g
        .way
        .last()
        .map_or((lo + hi) * 0.5, |p| Vec2::new(p.x, p.z));
    // The well in the middle, or beside the way's end when that is there.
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
    // The beds clear of the way in (across the garth to its end) and of
    // the well.
    let mut beds = Vec::new();
    let left = end.x.min(well.x) - path;
    let right = (well.x + n.x).max(end.x) + path;
    // (A bed's soil is a step wider than it: the beds stand that step in
    // from the garth's arcades.)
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
    // Lawn over the rest of the garth, round the well and the beds.
    beds.push((well, well + n));
    b.of(mat::GRASS).tinted([96, 128, 70]);
    for (a, c) in super::ground(lo, hi, &beds) {
        b.block(Vec3::new(a.x, -0.3, a.y), Vec3::new(c.x, 0.04, c.y));
    }
    compose::join_builder(built, b);
}

/// A palace round a court: four ranges of three storeys, of one stone and
/// one roof, the gate into the court through the front range, a fountain
/// in the court.
pub fn palace(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0xba1a, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    // Four ranges of three storeys round a court, of one stone and one
    // roof, each range as long as its side allows in halls no longer than
    // a hall may be; the front's middle hall has the gate into the court.
    // The corners stand open by a window's ground, so no range's end wall
    // stands before another's windows.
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
                // A palace's rooms: its halls, a kitchen, the family's
                // chambers above.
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
    // A fountain in the middle of the court.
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

/// A block of houses round a court: a row of houses along the street with
/// a passage through, another along the back, the court between them
/// with a well.
pub fn town_block(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0xb10c, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let mut built = Built::default();
    let passage = 3.2;
    let deep = rng.range(10.0, 12.0);
    // Two rows, each split into houses, a passage in the front row.
    // (The back row's fronts look onto the lot's back, their eaves over it.)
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
            // A town's street of timber-framed houses, gables to the
            // street, the street row's upper storeys jettied over it.
            let (house, size) = raised(
                Kind::House,
                lot,
                Vec2::new(wide, deep),
                row * 32 + k + 1,
                |s| {
                    s.roof = Roof::Gable;
                    s.fabric = Fabric::Timber;
                    s.jetty = 0.0;
                    if row == 0 {
                        secular::jettied(s, rng);
                    }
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
    // The square paved round what stands on it (each has its own floor or
    // basin), a row of limes along its street.
    let hall_lo = Vec2::new(OVER, d - hall_size.y - OVER);
    let covered = [
        (hall_lo, hall_lo + hall_size),
        (Vec2::new(w - t.x, d - t.y), Vec2::new(w, d)),
        (mid, mid + f),
    ];
    let mut b = Builder::default();
    b.of(mat::FLOOR).tinted([170, 160, 140]);
    super::slabs(&mut b, Vec2::ZERO, lot.size, &covered, (-0.3, 0.04));
    let rng = &mut Rng::stream(lot.seed, 0x91a2, 1);
    let n = ((w - 8.0) / 9.0).floor().max(1.0) as usize;
    for i in 0..n {
        let x = 4.0 + (i as f32 + 0.5) * (w - 8.0) / n as f32;
        lime(&mut b, Vec3::new(x, -0.3, 2.5), rng.range(6.5, 8.5));
    }
    compose::join_builder(&mut built, b);
    built
}

/// A lime tree, its foot at `foot` and `high` tall: a trunk, and a round
/// crown from a third of the way up.
fn lime(b: &mut Builder, foot: Vec3, high: f32) {
    b.of(mat::WOOD).tinted([84, 66, 48]);
    b.column(foot, 0.2, high * 0.45, 6, 0.0);
    b.of(mat::LEAF).tinted([78, 116, 60]);
    let r = high * 0.28;
    let base = foot + Vec3::Y * high * 0.35;
    let belly = base + Vec3::Y * high * 0.25;
    b.taper(
        &gothic::stone::ring(base, r * 0.6, 10, 0.0),
        &gothic::stone::ring(belly, r, 10, 0.0),
    );
    b.cone(
        &gothic::stone::ring(belly, r, 10, 0.0),
        foot + Vec3::Y * high,
    );
}

/// A garden: a wall round it, gravel walks crossing at a fountain,
/// hedged beds in the four quarters, a cypress at each corner of the
/// crossing.
pub fn garden(lot: &Lot) -> Built {
    let rng = &mut Rng::stream(lot.seed, 0x9a4d, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let walk = rng.range(2.5, 3.5);
    let f = Kind::Fountain.need().max;
    let mid = lot.size * 0.5;
    let mut b = Builder::default();
    // The walks, kept off one another and off the fountain's ground.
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
    // A low hedge round each quarter's bed, a cypress at its inner corner.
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
    // Lawn over the rest, round the walks, the beds and the fountain.
    b.of(mat::GRASS).tinted([96, 128, 70]);
    super::slabs(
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

/// A cypress standing at `foot`, `high` tall: a short trunk under a
/// slender crown.
/// How much wider than its bed a bed's soil is.
const SOIL: f32 = 0.3;

/// A planted bed from `lo` to `hi`: its soil `SOIL` wider than it, a
/// hedge `(high, thick)` round its edge, a cypress `(at, tall)` in it,
/// and rows of flowers, a colour a row, stopping short of the tree.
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
        // Round the tree: the row is cut where it passes it.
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
        &gothic::stone::ring(base, r * 0.7, 8, 0.0),
        &gothic::stone::ring(base + Vec3::Y * high * 0.35, r, 8, 0.0),
    );
    b.cone(
        &gothic::stone::ring(base + Vec3::Y * high * 0.35, r, 8, 0.0),
        foot + Vec3::Y * high,
    );
}
