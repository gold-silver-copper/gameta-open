//! The churches measured as they stand: their size, and how unlike one
//! another they are, read from the built triangles and not from the
//! numbers they were built from.

use super::*;
use crate::sets::cathedra::church;
use std::collections::{HashMap, HashSet};

/// A church's lot of seed `seed` (a kind's largest).
fn lot(kind: Kind, seed: u64) -> Lot {
    Lot {
        size: kind.need().max,
        seed,
        district: District::Clerical,
    }
}

/// A picture of triangles in cells `cell` across: every cell a triangle
/// reaches, seen along one axis (`flat` gives the two that are left).
fn raster(
    tris: impl Iterator<Item = [Vec3; 3]>,
    cell: f32,
    flat: impl Fn(Vec3) -> Vec2,
) -> HashSet<(i32, i32)> {
    let mut cells = HashSet::new();
    for t in tris {
        let [a, b, c] = t.map(&flat);
        let n = ((b - a).length().max((c - a).length()) / (cell * 0.5))
            .ceil()
            .max(1.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let p = a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32);
                cells.insert(((p.x / cell).floor() as i32, (p.y / cell).floor() as i32));
            }
        }
    }
    cells
}

/// What is drawn of a building's shell: stone, trim and glass.
fn drawn(b: &Built) -> impl Iterator<Item = [Vec3; 3]> + '_ {
    b.stone
        .triangles()
        .chain(b.trim.triangles())
        .chain(b.glass.triangles())
}

/// A church's measures in metres, from its triangles. A lot's x runs
/// across the church, its z along it from the west front.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Size {
    /// From the floor to the nave vault's crown.
    pub vault: f32,
    /// From the west front to the east end.
    pub length: f32,
    /// Across nave and aisles, wall to wall (the middle one of every metre along the church).
    pub body: f32,
    /// Across at the widest: the transept where there is one.
    pub across: f32,
    /// Where the tallest tower's walls end and its spire begins.
    pub tower: f32,
    /// The highest point.
    pub tip: f32,
    pub shell: usize,
    pub inside: usize,
}

pub(super) fn size(b: &Built) -> Size {
    let count =
        |s: &Mesh, t: &Mesh, g: &Mesh| (s.indices.len() + t.indices.len() + g.indices.len()) / 3;
    let over = |y: f32| move |t: &[Vec3; 3]| t.iter().all(|p| p.y > y);
    // The plan above the steps: how wide each metre along the church is.
    let plan = raster(b.stone.triangles().filter(over(2.5)), 1.0, |p| {
        Vec2::new(p.z, p.x)
    });
    let (z0, z1) = plan.iter().fold((i32::MAX, i32::MIN), |(lo, hi), c| {
        (lo.min(c.0), hi.max(c.0))
    });
    let mut widths: Vec<i32> = (z0..=z1)
        .filter_map(|z| {
            let row = plan.iter().filter(|c| c.0 == z).map(|c| c.1);
            Some(row.clone().max()? - row.min()? + 1)
        })
        .collect();
    widths.sort_unstable();
    // The vault: the most headroom along the middle of any nave.
    let solid = crate::sets::cathedra::solid::of(b.stone.triangles());
    let mut vault = 0.0_f32;
    let naves = |k: RoomKind| b.rooms.iter().filter(move |r| r.kind == k);
    let rooms: Vec<&Room> = if naves(RoomKind::Nave).next().is_some() {
        naves(RoomKind::Nave).collect()
    } else {
        naves(RoomKind::Chapel).collect()
    };
    for r in rooms {
        let mid = (r.lo + r.hi) * 0.5;
        let along = if r.hi.z - r.lo.z > r.hi.x - r.lo.x {
            Vec3::Z * (r.hi.z - r.lo.z)
        } else {
            Vec3::X * (r.hi.x - r.lo.x)
        };
        for k in 1..10 {
            let at = (mid + along * (k as f32 / 10.0 - 0.5)).with_y(r.lo.y + 1.0);
            if let Some(h) = solid.headroom(at) {
                vault = vault.max(h + 1.0);
            }
        }
    }
    // The tallest tower from the west: down from its tip its outline
    // widens while it is spire and stops widening where it is wall.
    let west = raster(drawn(b), 0.5, |p| Vec2::new(p.x, p.y));
    let tip = west.iter().copied().max_by_key(|c| c.1).unwrap_or_default();
    let run = |y: i32| {
        let (mut lo, mut hi) = (tip.0, tip.0);
        if !west.contains(&(tip.0, y)) {
            return 0;
        }
        while west.contains(&(lo - 1, y)) {
            lo -= 1;
        }
        while west.contains(&(hi + 1, y)) {
            hi += 1;
        }
        hi - lo + 1
    };
    let tower = (0..tip.1)
        .rev()
        .find(|&y| run(y) >= 8 && run(y - 8) <= run(y) + 1 && run(y - 16) <= run(y) + 2)
        .unwrap_or(tip.1);
    Size {
        vault,
        length: (z1 - z0 + 1) as f32,
        body: widths.get(widths.len() / 2).copied().unwrap_or(0) as f32,
        across: widths.last().copied().unwrap_or(0) as f32,
        tower: tower as f32 * 0.5,
        tip: (tip.1 + 1) as f32 * 0.5,
        shell: count(&b.stone, &b.trim, &b.glass),
        inside: count(&b.inside.stone, &b.inside.trim, &b.inside.glass),
    }
}

/// The table of sizes (run with --nocapture to read it): each class of
/// church over fifty seeds, the least, the middle and the most of each
/// measure. A cathedral is in Cologne's league (its vault 43 m, its
/// spires 157 m, 144 m long, 86 m across its transept): its vault 40 m
/// or more, 140 m long or more, 70 to 90 m across its transept, its
/// spires (where it has spires) 140 to 160 m. A minster is clearly
/// smaller: its vault 28 to 36 m, 90 to 120 m long, its towers 70 to 110 m.
#[test]
fn the_churches_sizes_over_fifty_seeds() {
    let seeds: u64 = std::env::var("SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50);
    eprintln!(
        "| class | nave vault | length | across nave and aisles | across at the widest | tower top | highest point | triangles shell | inside |"
    );
    eprintln!("|---|---|---|---|---|---|---|---|---|");
    for kind in [
        Kind::Cathedral,
        Kind::Minster,
        Kind::ParishChurch,
        Kind::Chapel,
        Kind::Monastery,
    ] {
        let all: Vec<(Size, bool, bool)> = std::thread::scope(|s| {
            let crew: Vec<_> = (0..CREW)
                .map(|w| {
                    s.spawn(move || {
                        (1..=seeds)
                            .filter(|i| i % CREW == w)
                            .map(|i| {
                                let plan = super::church::plan(kind, i);
                                let spire = plan.as_ref().is_some_and(|p| p.classes().0.spire());
                                let transept = plan.is_some_and(|p| p.transept);
                                (size(&build(kind, &lot(kind, i))), spire, transept)
                            })
                            .collect::<Vec<(Size, bool, bool)>>()
                    })
                })
                .collect();
            crew.into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });
        let col = |f: fn(&Size) -> f32| {
            let mut v: Vec<f32> = all.iter().map(|s| f(&s.0)).collect();
            v.sort_by(f32::total_cmp);
            let at = |i: usize| v.get(i).copied().unwrap_or(0.0);
            format!(
                "{:.0} / {:.0} / {:.0}",
                at(0),
                at(v.len() / 2),
                at(v.len().saturating_sub(1))
            )
        };
        eprintln!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            kind.name(),
            col(|s| s.vault),
            col(|s| s.length),
            col(|s| s.body),
            col(|s| s.across),
            col(|s| s.tower),
            col(|s| s.tip),
            col(|s| s.shell as f32),
            col(|s| s.inside as f32),
        );
        assert!(all.iter().all(|s| s.0.tip > 3.0 && s.0.length > 3.0));
        for (s, spire, transept) in &all {
            match kind {
                Kind::Cathedral => {
                    assert!((40.0..=48.5).contains(&s.vault), "{s:?}");
                    assert!((140.0..=173.0).contains(&s.length), "{s:?}");
                    assert!(s.across <= 91.0, "{s:?}");
                    assert!(!transept || s.across >= 70.0, "{s:?}");
                    assert!((100.0..=162.0).contains(&s.tip), "{s:?}");
                    assert!(!spire || s.tip >= 139.0, "{s:?}");
                    assert!(s.shell < 190_000, "{s:?}");
                }
                Kind::Minster => {
                    assert!((28.0..=36.5).contains(&s.vault), "{s:?}");
                    assert!((90.0..=121.0).contains(&s.length), "{s:?}");
                    assert!(s.across <= 76.0, "{s:?}");
                    assert!((70.0..=111.0).contains(&s.tip), "{s:?}");
                    assert!(s.shell < 150_000, "{s:?}");
                }
                _ => {}
            }
        }
    }
}

/// What a church looks like from afar, read from its shell's triangles:
/// its outline from the west and from the south (each scaled to the
/// same height, 64 cells, and set on its middle), its plan (scaled to
/// the same length, 96 cells), how large it is, and what most of its
/// walls and of its roofs are made of.
pub(super) struct Look {
    west: HashSet<(i32, i32)>,
    south: HashSet<(i32, i32)>,
    plan: HashSet<(i32, i32)>,
    /// Height, width, length in metres.
    pub size: Vec3,
    /// The kind and colour of most of the walling, and of most of the roofing.
    pub wall: (u8, [u8; 4]),
    pub roof: (u8, [u8; 4]),
}

pub(super) fn look(b: &Built) -> Look {
    let (lo, hi) = drawn(b)
        .flatten()
        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let (mid, size) = ((lo + hi) * 0.5, hi - lo);
    let (up, along) = (size.y / 64.0, size.z / 96.0);
    // Most of the walls and of the roofs, by area.
    let mut areas: HashMap<(u8, [u8; 4]), f32> = HashMap::new();
    for t in b.stone.indices.as_chunks::<3>().0 {
        let v = t.map(|i| b.stone.vertices.get(i as usize).copied());
        let [Some(a), Some(c), Some(d)] = v else {
            continue;
        };
        let (pa, pc, pd) = (Vec3::from(a.pos), Vec3::from(c.pos), Vec3::from(d.pos));
        *areas.entry((a.mat[0], a.tint)).or_default() += (pc - pa).cross(pd - pa).length();
    }
    let most = |kinds: &[u8]| {
        areas
            .iter()
            .filter(|(k, _)| kinds.contains(&k.0))
            .max_by(|a, c| a.1.total_cmp(c.1).then(a.0.cmp(c.0)))
            .map_or((0, [0; 4]), |(k, _)| *k)
    };
    Look {
        west: raster(drawn(b), 1.0, |p| Vec2::new((p.x - mid.x) / up, p.y / up)),
        south: raster(drawn(b), 1.0, |p| Vec2::new((p.z - mid.z) / up, p.y / up)),
        plan: raster(drawn(b).filter(|t| t.iter().all(|p| p.y > 2.5)), 1.0, |p| {
            Vec2::new((p.z - mid.z) / along, (p.x - mid.x) / along)
        }),
        size: Vec3::new(size.y, size.x, size.z),
        wall: most(&[crate::sets::cathedra::geom::mat::STONE, crate::sets::cathedra::geom::mat::BRICK]),
        roof: most(&[crate::sets::cathedra::geom::mat::ROOF, crate::sets::cathedra::geom::mat::TILE]),
    }
}

/// How unlike two outlines are: the share of what either covers that
/// only one of them covers (0 the same, 1 nothing in common).
fn apart(a: &HashSet<(i32, i32)>, b: &HashSet<(i32, i32)>) -> f32 {
    let both = a.intersection(b).count() as f32;
    let either = (a.len() + b.len()) as f32 - both;
    1.0 - both / either.max(1.0)
}

impl Look {
    /// How unlike in form two churches are, whatever they are built of:
    /// the west outline counts most (it is what one walks up to), then
    /// the south outline and the plan, and how much taller one is.
    pub fn unlike(&self, o: &Look) -> f32 {
        let taller = (self.size.x / o.size.x).ln().abs().min(1.0);
        0.4 * apart(&self.west, &o.west)
            + 0.3 * apart(&self.south, &o.south)
            + 0.2 * apart(&self.plan, &o.plan)
            + 0.1 * taller
    }

    /// The parts of [`Look::unlike`]: west, south, plan.
    pub fn parts(&self, o: &Look) -> [f32; 3] {
        [
            apart(&self.west, &o.west),
            apart(&self.south, &o.south),
            apart(&self.plan, &o.plan),
        ]
    }

    /// The same stone on the walls.
    pub fn same_stone(&self, o: &Look) -> bool {
        self.wall == o.wall
    }
}

/// Two churches one could take for each other: of one stone, and less
/// unlike in form than this. When every cathedral was one design whose
/// measures alone varied (the game before the deck of designs), nine
/// pairs of ten of them came under it: as close as that is one design.
pub(super) const ALIKE: f32 = 0.15;

/// Threads a test here builds on (the test runner runs several tests at once).
const CREW: u64 = 3;

/// Builds each lot's church on its own thread and reads its look.
fn looks(lots: &[(Kind, Lot)]) -> Vec<Look> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut found: Vec<(usize, Look)> = std::thread::scope(|s| {
        let crew: Vec<_> = (0..CREW)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((kind, lot)) = lots.get(i) else {
                            break;
                        };
                        out.push((i, look(&build(*kind, lot))));
                    }
                    out
                })
            })
            .collect();
        crew.into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| f.1).collect()
}

fn spread(mut v: Vec<f32>) -> String {
    v.sort_by(f32::total_cmp);
    let at = |q: f32| {
        v.get(((v.len() as f32 - 1.0) * q) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    format!(
        "least {:.2}, a tenth under {:.2}, middle {:.2}, a tenth over {:.2}, most {:.2}",
        at(0.0),
        at(0.1),
        at(0.5),
        at(0.9),
        at(1.0)
    )
}

/// What a site's church is, in words.
fn sort(kind: Kind, seed: u64) -> String {
    match kind {
        Kind::Cathedral | Kind::Minster => super::church::sort(kind, seed),
        kind => format!("{} {seed}", kind.name()),
    }
}

/// Great churches differ in what is seen: over fifty seeds of ONE stone
/// (a region's churches share theirs, so form alone must tell them
/// apart), no two among any twelve in a row could be taken for each
/// other, cathedrals and minsters alike. Prints how unlike all pairs are
/// (--nocapture).
#[test]
fn great_churches_are_unlike_one_another() -> Result<(), String> {
    let mut wrong = Vec::new();
    let classes = [Kind::Cathedral, Kind::Minster]
        .into_iter()
        .flat_map(|k| (0..4u64).map(move |s| (k, s)));
    for (kind, stone) in classes {
        let lots: Vec<(Kind, Lot)> = (1..=50).map(|i| (kind, lot(kind, i * 4 + stone))).collect();
        let all = looks(&lots);
        let mut pairs = Vec::new();
        let mut within = Vec::new();
        for (i, a) in all.iter().enumerate() {
            for (j, c) in all.iter().enumerate().skip(i + 1) {
                let d = a.unlike(c);
                pairs.push(d);
                if j - i < 12 {
                    within.push(d);
                }
                if j - i < 12 && d < ALIKE {
                    let said = |k: usize| {
                        lots.get(k).map_or(String::new(), |l| {
                            format!("seed {}: {}", l.1.seed, sort(l.0, l.1.seed))
                        })
                    };
                    wrong.push(format!(
                        "{d:.3} apart {:.2?}: {} | {}",
                        a.parts(c),
                        said(i),
                        said(j)
                    ));
                }
            }
        }
        let under = within.iter().filter(|d| **d < 0.2).count();
        eprintln!(
            "{} stone {stone}: within twelve seeds, {} pairs, {under} under 0.2: {}",
            kind.name(),
            within.len(),
            spread(within)
        );
        if stone == 0 {
            eprintln!(
                "how unlike in form two great churches of one stone are, 1225 pairs of 50 seeds: {}",
                spread(pairs)
            );
            let near: Vec<f32> = all
                .iter()
                .zip(all.iter().skip(1))
                .map(|(a, c)| a.unlike(c))
                .collect();
            eprintln!("  one seed and the next: {}", spread(near));
            let sizes = |f: fn(&Look) -> f32| spread(all.iter().map(f).collect());
            eprintln!("  height {}", sizes(|l| l.size.x));
            eprintln!("  width {}", sizes(|l| l.size.y));
            eprintln!("  length {}", sizes(|l| l.size.z));
        }
    }
    // With the seeds as they come (the stone goes with the seed).
    let lots: Vec<(Kind, Lot)> = (1..=50)
        .map(|i| (Kind::Cathedral, lot(Kind::Cathedral, i)))
        .collect();
    let all = looks(&lots);
    let mut walls: HashMap<(u8, [u8; 4]), usize> = HashMap::new();
    let mut roofs: HashMap<(u8, [u8; 4]), usize> = HashMap::new();
    for l in &all {
        *walls.entry(l.wall).or_default() += 1;
        *roofs.entry(l.roof).or_default() += 1;
    }
    eprintln!("walls of 50 seeds (kind, colour: churches): {walls:?}");
    eprintln!("roofs of 50 seeds: {roofs:?}");
    let sorts: HashSet<String> = lots.iter().map(|l| sort(l.0, l.1.seed)).collect();
    eprintln!("sorts of great church in 50 seeds: {}", sorts.len());
    if wrong.is_empty() {
        Ok(())
    } else {
        for w in &wrong {
            eprintln!("{w}");
        }
        Err(format!(
            "{} pairs of great churches within twelve seeds of each other read alike",
            wrong.len()
        ))
    }
}

/// The cathedral of the city of `seed`: the one a walker starts before
/// (its kind and lot; the land decides only where it stands).
fn spawn_church(seed: u32) -> Option<(Kind, Lot)> {
    Some(crate::sets::cathedra::town::cathedral(seed))
}

/// The world a click on "a new town" gives after the world of `seed` (`World::next_seed`).
fn next_town(seed: u32) -> u32 {
    seed.wrapping_add(1)
}

/// What a walker sees first differs from town to town: along the chain
/// of towns the "new town" button walks (thirty from each of three
/// starts), no church before which one starts could be taken for the one
/// before it or the one after, and the thirty are of every sort of west
/// end, east end, period and stone. And the churches a tester once found
/// to be one and the same front (the spawn churches of towns 1, 2, 7 and
/// 3062761386, and town 1's second great church) all differ.
#[test]
fn every_new_town_starts_before_another_church() -> Result<(), String> {
    let mut wrong = Vec::new();
    for start in [1u32, 2, 3] {
        let mut seeds = vec![start];
        while seeds.len() < 30 {
            seeds.push(next_town(seeds.last().copied().unwrap_or(start)));
        }
        let sites: Vec<(Kind, Lot)> = seeds.iter().filter_map(|&s| spawn_church(s)).collect();
        if sites.len() != seeds.len() {
            return Err("a town without a great church to start before".into());
        }
        let lots: Vec<(Kind, Lot)> = sites.clone();
        let all = looks(&lots);
        for (i, (a, c)) in all.iter().zip(all.iter().skip(1)).enumerate() {
            let d = a.unlike(c);
            if d < ALIKE && a.same_stone(c) {
                wrong.push(format!(
                    "towns {:?} and {:?} start before churches {d:.3} apart: {} | {}",
                    seeds.get(i),
                    seeds.get(i + 1),
                    sites
                        .get(i)
                        .map(|s| sort(s.0, s.1.seed))
                        .unwrap_or_default(),
                    sites
                        .get(i + 1)
                        .map(|s| sort(s.0, s.1.seed))
                        .unwrap_or_default()
                ));
            }
        }
        // The owner's rule: each differs from the one before in at least
        // two of what ends its tallest tower, plan, west end and stone,
        // and no one of those classes takes more than half of the thirty.
        let plans: Vec<church::Plan> = sites
            .iter()
            .map(|s| church::Plan::cathedral(s.1.seed as u32))
            .collect();
        for (i, (a, c)) in plans.iter().zip(plans.iter().skip(1)).enumerate() {
            if !a.differs(c) {
                wrong.push(format!(
                    "towns {:?} and {:?} differ in fewer than two classes",
                    seeds.get(i),
                    seeds.get(i + 1)
                ));
            }
        }
        let most = |key: &dyn Fn(&church::Plan) -> String| {
            let mut n: HashMap<String, usize> = HashMap::new();
            for p in &plans {
                *n.entry(key(p)).or_default() += 1;
            }
            n.values().copied().max().unwrap_or(0)
        };
        let peaks = [
            most(&|p| format!("{:?}", p.classes().0)),
            most(&|p| format!("{:?}", p.classes().1)),
            most(&|p| format!("{:?}", p.classes().2)),
            most(&|p| format!("{:?}", p.classes().3)),
        ];
        eprintln!("from town {start}: the commonest of each class comes {peaks:?} times in 30");
        if peaks.iter().any(|&n| n > 15) {
            wrong.push(format!(
                "from town {start}: a class repeats too much: {peaks:?}"
            ));
        }
        // Every sort of west end, east end, period and stone is among the thirty.
        let words: Vec<Vec<String>> = sites
            .iter()
            .map(|s| {
                sort(s.0, s.1.seed)
                    .split(' ')
                    .map(String::from)
                    .collect::<Vec<String>>()
            })
            .collect();
        let count = |n: usize| {
            words
                .iter()
                .filter_map(|w| w.get(n))
                .collect::<HashSet<&String>>()
                .len()
        };
        // (The words of `church::sort`: period, stone, plan, west end, east end.)
        let (periods, stones, plans, wests, easts) =
            (count(0), count(1), count(2), count(3), count(4));
        let sorts = words.iter().collect::<HashSet<_>>().len();
        eprintln!(
            "from town {start}: {wests} west ends, {easts} east ends, {periods} periods, {stones} stones, {plans} plans, {sorts} sorts in 30 towns"
        );
        if start == 1 {
            for (seed, site) in seeds.iter().zip(&sites).take(13) {
                eprintln!("  town {seed}: {}", sort(site.0, site.1.seed));
            }
        }
        if wests < 4 || easts < 3 || periods < 3 || stones < 4 || plans < 3 || sorts < 24 {
            wrong.push(format!(
                "from town {start}: only {wests} west ends, {easts} east ends, {periods} periods, {stones} stones, {plans} plans, {sorts} sorts"
            ));
        }
    }
    // The ones the testers compared: the first churches of four towns,
    // and the minsters of towns 1 and 2 (the other great churches a
    // walker meets in a city; the testers' two were in the old plan of wards).
    let named: Vec<(String, (Kind, Lot))> = [1u32, 2, 7, 3_062_761_386]
        .into_iter()
        .filter_map(|s| Some((format!("town {s}'s first church"), spawn_church(s)?)))
        .chain([1u32, 2].map(|s| (format!("town {s}'s minster"), crate::sets::cathedra::town::minster(s))))
        .collect();
    if named.len() != 6 {
        return Err("the six named churches were not all found".into());
    }
    let lots: Vec<(Kind, Lot)> = named.iter().map(|n| n.1).collect();
    let all = looks(&lots);
    for (i, a) in all.iter().enumerate() {
        for (j, c) in all.iter().enumerate().skip(i + 1) {
            let d = a.unlike(c);
            let (Some(x), Some(y)) = (named.get(i), named.get(j)) else {
                continue;
            };
            eprintln!(
                "{} ({}) and {} ({}): {d:.3} apart in form {:.2?}, {}",
                x.0,
                sort(x.1.0, x.1.1.seed),
                y.0,
                sort(y.1.0, y.1.1.seed),
                a.parts(c),
                if a.same_stone(c) {
                    "one stone"
                } else {
                    "another stone"
                }
            );
            // What the testers saw and asked: the first churches of towns
            // differ, and one town's churches differ. (Two churches of two
            // towns, not both first ones, may be dealt one design.)
            let first = |n: &str| n.ends_with("first church");
            let town_of = |n: &str| n.split('\'').next().unwrap_or("").to_string();
            let compared = (first(&x.0) && first(&y.0)) || town_of(&x.0) == town_of(&y.0);
            if compared && d < ALIKE && a.same_stone(c) {
                wrong.push(format!("{} and {} are {d:.3} apart in form", x.0, y.0));
            }
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        for w in &wrong {
            eprintln!("{w}");
        }
        Err(format!("{} things wrong (listed above)", wrong.len()))
    }
}
