//! What must hold of the country's dressing, asked of the cells of
//! worlds as they are generated and of what is really built (the
//! corners of the meshes, not what a builder meant): each thing in the
//! country that is its own, nothing solid in a walker's way or in the
//! water, nothing afloat, each thing in the one cell its middle is in,
//! a camp's fire a light that sees out of its clearing, a chimney's
//! smoke over its pot, and the same cell the same however often and in
//! whatever order it is asked for.

use super::trees::{self, Species};
use super::*;
use crate::country::Country;
use crate::kinds;
use crate::land::{Cover, Place, Surface};
use crate::world::{Key, cell_of, cell_rect, dressed, lots_about, raise, steps_about};
use gothic::stone::{Vertex, mat};
use seed::Rng;
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

/// The covers a sample of cells is taken from, and how many of each.
const COVERS: [(Cover, usize); 8] = [
    (Cover::Forest, 70),
    (Cover::Meadow, 50),
    (Cover::Field, 30),
    (Cover::Heath, 60),
    (Cover::Marsh, 20),
    (Cover::Rock, 12),
    (Cover::Orchard, 12),
    (Cover::Vineyard, 12),
];

/// Cells of the square of `2 * reach + 1` cells about `mid`, by the
/// cover at their middle: as many of each as [`COVERS`] says, taken
/// evenly over the square, added to `into`.
fn cells_about(land: &Land, mid: Vec2, reach: i32, into: &mut Vec<(i32, i32)>) {
    let (ci, cj) = cell_of(mid);
    let mut by: HashMap<Cover, Vec<(i32, i32)>> = HashMap::new();
    for dj in -reach..=reach {
        for di in -reach..=reach {
            let cell = (ci + di, cj + dj);
            let cover = land.cover(cell_rect(cell.0, cell.1).centre());
            by.entry(cover).or_default().push(cell);
        }
    }
    for (cover, most) in COVERS {
        let found = by.get(&cover).map_or(&[][..], Vec::as_slice);
        let step = found.len().div_ceil(most).max(1);
        for &cell in found.iter().step_by(step) {
            if !into.contains(&cell) {
                into.push(cell);
            }
        }
    }
}

/// A sample of the cells of world `seed`: of every cover about where
/// its walk starts, the cells of the vineyards and orchards near, and
/// (where the world has a mountain near its middle) the cells up the
/// flank of that mountain.
fn sample(country: &Country) -> Vec<(i32, i32)> {
    let land = &country.land;
    let start = country.start().0;
    let start = Vec2::new(start.x, start.z);
    let mut cells = Vec::new();
    cells_about(land, start, 22, &mut cells);
    for site in &land.works(land::tile_of(start)).sites {
        if matches!(site.place, Place::Vineyard | Place::Orchard)
            && site.at.distance(start) < 2500.0
        {
            let cell = cell_of(site.at);
            if !cells.contains(&cell) {
                cells.push(cell);
            }
        }
    }
    if let Some((at, peak)) = land.vantage(land::VANTAGE_REACH) {
        let peak = Vec2::new(peak.x, peak.z);
        for t in [0.0, 0.35, 0.7] {
            cells_about(land, at.lerp(peak, t), 7, &mut cells);
        }
    }
    cells
}

/// The worlds looked at: two of settled country, one with a mountain.
const WORLDS: [u32; 3] = [1, 4, 2];

/// What is in a walker's way within `r` of `p`, if anything: a road, a
/// lane or a pad of the land (asked of the ground itself, at `p` and
/// round it), a lot, the steps before a door, or water at `p`.
fn in_the_way(country: &Country, p: Vec2, r: f32) -> Option<String> {
    let land = &country.land;
    let (i, j) = cell_of(p);
    if !land.sample(p, None).dry() {
        return Some("in the water".into());
    }
    let rings = std::iter::once(p)
        .chain((0..8).map(|k| p + Vec2::from_angle(k as f32 * TAU / 8.0) * r * 0.5))
        .chain((0..16).map(|k| p + Vec2::from_angle(k as f32 * TAU / 16.0) * r));
    for q in rings {
        let surface = land.sample(q, None).surface;
        if surface != Surface::Land {
            return Some(format!("over {surface:?} at {q}"));
        }
    }
    if let Some(s) = lots_about(country, i, j, MARGIN)
        .iter()
        .find(|s| s.holds(p, r))
    {
        return Some(format!("on the {} lot at {}", s.kind.name(), s.centre()));
    }
    let on_steps = steps_about(country, i, j, MARGIN).iter().any(|st| {
        ::world::plane::inside(p, st)
            || (0..4).any(|k| match (st.get(k), st.get((k + 1) % 4)) {
                (Some(&a), Some(&b)) => ::world::plane::near(p, a, b).0 < r,
                _ => false,
            })
    });
    on_steps.then(|| "on the steps before a door".into())
}

/// Where the foot of something solid, reaching `r` from `p`, is in the
/// water (sea, lake or river), if anywhere: asked at its middle, at
/// eight points half way out and at sixteen round its rim.
fn wet_under(land: &Land, p: Vec2, r: f32) -> Option<Vec2> {
    std::iter::once(p)
        .chain((0..8).map(|k| p + Vec2::from_angle(k as f32 * TAU / 8.0) * r * 0.5))
        .chain((0..16).map(|k| p + Vec2::from_angle(k as f32 * TAU / 16.0) * r))
        .find(|&q| land.water(q).is_some())
}

/// The corners of the solid mesh `stone` that are under the water there.
fn drowned(land: &Land, stone: &Mesh) -> Vec<Vec3> {
    stone
        .vertices
        .iter()
        .map(|v| Vec3::from(v.pos))
        .filter(|p| {
            land.water(Vec2::new(p.x, p.z))
                .is_some_and(|(_, level)| p.y < level)
        })
        .collect()
}

/// The trees of a cell.
fn trees_of(country: &Country, i: i32, j: i32) -> Vec<trees::Tree> {
    let lots = lots_about(country, i, j, MARGIN);
    let steps = steps_about(country, i, j, MARGIN);
    trees::standing(&country.land, i, j, &lots, &steps)
}

/// Each kind of tree grows where its kind does, and none where a walker
/// goes. Over the sampled cells of the worlds: a pine only in a wood on
/// the uplands; a willow only by the water or in a marsh; an orchard's
/// tree only in an orchard; a bent or a dead tree only on the heath; a
/// cypress only in open country, by a road or a place they are planted
/// round; none on snow or in the water; every one clear of roads,
/// lanes, pads, lots and steps by its crown's whole reach. And all nine
/// kinds are met, in more than a dozen colours.
#[test]
fn each_kind_of_tree_grows_in_its_own_country_out_of_a_walkers_way() {
    let mut met: HashMap<Species, usize> = HashMap::new();
    let mut colours: HashSet<[u8; 3]> = HashSet::new();
    let mut wrong: Vec<String> = Vec::new();
    for seed in WORLDS {
        let country = Country::new(seed);
        let land = &country.land;
        for (i, j) in sample(&country) {
            for t in trees_of(&country, i, j) {
                *met.entry(t.species).or_default() += 1;
                colours.insert(t.colours().1);
                let (cover, s) = land.growth(t.at);
                let open = matches!(cover, Cover::Meadow | Cover::Field);
                let at_home = match t.species {
                    Species::Pine => cover == Cover::Forest && s.h > 45.0,
                    Species::Willow => cover == Cover::Marsh || s.wet.edge < 22.0,
                    Species::Fruit => cover == Cover::Orchard,
                    Species::Gnarled | Species::Snag => cover == Cover::Heath,
                    Species::Cypress => open,
                    Species::Oak | Species::Birch | Species::Beech => {
                        open || cover == Cover::Forest
                    }
                };
                if !at_home {
                    wrong.push(format!(
                        "world {seed}: a {:?} at {} in {cover:?}, {:.0} m up, {:.0} m from water",
                        t.species, t.at, s.h, s.wet.edge
                    ));
                }
                if let Some(what) = in_the_way(&country, t.at, t.reach()) {
                    wrong.push(format!(
                        "world {seed}: a {:?} at {} {what}",
                        t.species, t.at
                    ));
                }
                // (Its trunk's foot, as wide as any is.)
                if let Some(q) = wet_under(land, t.at, 0.6) {
                    wrong.push(format!(
                        "world {seed}: a {:?} at {} has its foot in the water at {q}",
                        t.species, t.at
                    ));
                }
            }
        }
    }
    println!("trees met: {met:?}; {} colours", colours.len());
    for w in wrong.iter().take(30) {
        println!("  {w}");
    }
    assert!(wrong.is_empty(), "{} trees wrong (above)", wrong.len());
    for species in [
        Species::Oak,
        Species::Pine,
        Species::Birch,
        Species::Beech,
        Species::Willow,
        Species::Cypress,
        Species::Fruit,
        Species::Gnarled,
        Species::Snag,
    ] {
        assert!(met.contains_key(&species), "no {species:?} met: {met:?}");
    }
    assert!(colours.len() >= 12, "{} colours of leaf", colours.len());
}

/// Whether a thing of kind `what` belongs at `p`.
fn at_home(country: &Country, what: What, p: Vec2) -> bool {
    let land = &country.land;
    let (cover, s) = land.growth(p);
    let high = s.h > 170.0;
    let by_a_way = || {
        let (i, j) = cell_of(p);
        Ground::new(land, i, j, &[], &[]).gap(p) < 5.0
    };
    match what {
        What::Bush => matches!(cover, Cover::Forest | Cover::Heath | Cover::Meadow),
        What::Fern | What::Log | What::Stump | What::Camp => cover == Cover::Forest,
        What::Heather => cover == Cover::Heath || (cover == Cover::Meadow && high),
        What::Boulder => matches!(
            cover,
            Cover::Forest | Cover::Heath | Cover::Rock | Cover::Meadow
        ),
        What::Reeds => cover == Cover::Marsh || s.wet.edge < 12.0,
        What::Crop => cover == Cover::Field,
        What::Haystack | What::Wall | What::Fence | What::Rail => {
            matches!(cover, Cover::Field | Cover::Meadow)
        }
        What::Vine => cover == Cover::Vineyard,
        What::Milestone | What::Hedge => by_a_way(),
        What::Cairn => cover == Cover::Heath || (cover == Cover::Meadow && high),
        What::Sheepfold => matches!(cover, Cover::Meadow | Cover::Heath),
    }
}

/// The pieces of `meshes` that float: a piece is what is joined through
/// shared corners; it stands if its lowest corner is under the ground
/// there, or if its box meets the box of a piece that stands (a crown
/// on its trunk, a rail on its posts).
fn afloat(land: &Land, meshes: &[&Mesh]) -> Vec<Vec3> {
    let mut corners: Vec<Vec3> = Vec::new();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut welded: HashMap<[i32; 3], usize> = HashMap::new();
    for mesh in meshes {
        for tri in mesh.triangles() {
            tris.push(tri.map(|p| {
                let key = (p * 500.0).round().to_array().map(|v| v as i32);
                *welded.entry(key).or_insert_with(|| {
                    corners.push(p);
                    corners.len() - 1
                })
            }));
        }
    }
    let mut parent: Vec<usize> = (0..corners.len()).collect();
    fn find(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k {
            parent[k] = parent[parent[k]];
            k = parent[k];
        }
        k
    }
    for [a, b, c] in &tris {
        let (ra, rb, rc) = (
            find(&mut parent, *a),
            find(&mut parent, *b),
            find(&mut parent, *c),
        );
        parent[rb] = ra;
        parent[rc] = ra;
    }
    // Each piece's box and its lowest corner.
    let mut pieces: HashMap<usize, (Vec3, Vec3, Vec3)> = HashMap::new();
    for (k, &p) in corners.iter().enumerate() {
        let root = find(&mut parent, k);
        let e = pieces.entry(root).or_insert((p, p, p));
        e.0 = e.0.min(p);
        e.1 = e.1.max(p);
        if p.y < e.2.y {
            e.2 = p;
        }
    }
    let mut pieces: Vec<(Vec3, Vec3, Vec3, bool)> = pieces
        .into_values()
        .map(|(lo, hi, low)| (lo, hi, low, low.y <= land.height(low.x, low.z) + 0.02))
        .collect();
    pieces.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    loop {
        let stands: Vec<(Vec3, Vec3)> = pieces
            .iter()
            .filter(|p| p.3)
            .map(|p| (p.0 - 0.08, p.1 + 0.08))
            .collect();
        let mut more = false;
        for p in pieces.iter_mut().filter(|p| !p.3) {
            if stands
                .iter()
                .any(|(lo, hi)| p.0.cmple(*hi).all() && p.1.cmpge(*lo).all())
            {
                p.3 = true;
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    pieces.iter().filter(|p| !p.3).map(|p| p.2).collect()
}

/// The dressing grows in its own country, out of a walker's way, on the
/// ground. Over the sampled cells of the worlds: each thing set down is
/// where its kind belongs (a fern in a wood, heather on the heath or a
/// mountain's foot, reeds in a marsh or by the water, corn in a field,
/// a vine in a vineyard, a milestone by a road ...); everything solid is
/// clear, by its reach and half a metre, of every road, lane, pad, lot
/// and flight of steps, and its whole foot (its middle, half way out
/// and all round its rim) is out of the water; no piece of any mesh
/// floats; every one of the kinds is met; and no cell's dressing is more
/// than a few times its ground's triangles.
#[test]
fn the_dressing_grows_in_its_own_country_out_of_a_walkers_way_on_the_ground() {
    let mut met: HashMap<What, usize> = HashMap::new();
    let mut wrong: Vec<String> = Vec::new();
    let (mut cells, mut triangles, mut most) = (0, 0, 0);
    let mut spent = std::time::Duration::ZERO;
    for seed in WORLDS {
        let country = Country::new(seed);
        let land = &country.land;
        for (n, (i, j)) in sample(&country).into_iter().enumerate() {
            let started = std::time::Instant::now();
            let d = dressed(&country, i, j);
            spent += started.elapsed();
            let count = (d.stone.indices.len() + d.trim.indices.len()) / 3;
            cells += 1;
            triangles += count;
            most = most.max(count);
            for v in d.stone.vertices.iter().chain(&d.trim.vertices) {
                if !v.pos.iter().all(|x| x.is_finite()) {
                    wrong.push(format!("world {seed}: cell {i},{j} has a corner nowhere"));
                }
            }
            for prop in &d.list {
                *met.entry(prop.what).or_default() += 1;
                // (In its cell, or on its very edge.)
                if !cell_rect(i, j).grown(1e-3).contains(prop.at) {
                    wrong.push(format!(
                        "world {seed}: a {:?} of cell {i},{j} at {}",
                        prop.what, prop.at
                    ));
                }
                if !at_home(&country, prop.what, prop.at) {
                    wrong.push(format!(
                        "world {seed}: a {:?} at {} in {:?}",
                        prop.what,
                        prop.at,
                        land.cover(prop.at)
                    ));
                }
                if prop.solid
                    && let Some(what) = in_the_way(&country, prop.at, prop.reach + 0.5)
                {
                    wrong.push(format!(
                        "world {seed}: a {:?} at {} {what}",
                        prop.what, prop.at
                    ));
                }
                if prop.solid
                    && let Some(q) = wet_under(land, prop.at, prop.reach)
                {
                    wrong.push(format!(
                        "world {seed}: a {:?} at {} has its foot in the water at {q}",
                        prop.what, prop.at
                    ));
                }
            }
            // (Every third cell: each piece asks the land its height.)
            if n % 3 == 0 {
                for p in afloat(land, &[&d.stone, &d.trim]) {
                    wrong.push(format!(
                        "world {seed}: cell {i},{j} has a piece afloat, its lowest corner at {p}, {:.2} m over the ground",
                        p.y - land.height(p.x, p.z)
                    ));
                }
            }
        }
    }
    println!(
        "{cells} cells dressed in {:.2} ms a cell: {} triangles a cell, {most} at most; met: {met:?}",
        spent.as_secs_f64() * 1000.0 / cells.max(1) as f64,
        triangles / cells.max(1)
    );
    for w in wrong.iter().take(40) {
        println!("  {w}");
    }
    assert!(wrong.is_empty(), "{} wrong (above)", wrong.len());
    for what in [
        What::Bush,
        What::Fern,
        What::Heather,
        What::Log,
        What::Stump,
        What::Boulder,
        What::Reeds,
        What::Crop,
        What::Haystack,
        What::Vine,
        What::Wall,
        What::Fence,
        What::Rail,
        What::Milestone,
        What::Hedge,
        What::Cairn,
        What::Sheepfold,
        What::Camp,
    ] {
        assert!(met.contains_key(&what), "no {what:?} met: {met:?}");
    }
    // (A cell's ground is 2048 triangles.)
    assert!(most < 14_000, "a cell dressed in {most} triangles");
    assert!(triangles / cells.max(1) < 6_000);
}

/// The cells about `mid`, `reach` cells each way, that the water's edge
/// crosses: of the points every 8 m along a cell's sides some are in
/// the water and some out of it.
fn shores(land: &Land, mid: (i32, i32), reach: i32, into: &mut Vec<(i32, i32)>) {
    for dj in -reach..=reach {
        for di in -reach..=reach {
            let (i, j) = (mid.0 + di, mid.1 + dj);
            let r = cell_rect(i, j);
            let wet = (0..8)
                .flat_map(|k| {
                    let t = k as f32 * 8.0;
                    [
                        r.lo + Vec2::X * t,
                        r.lo + Vec2::Y * t,
                        r.hi - Vec2::X * t,
                        r.hi - Vec2::Y * t,
                    ]
                })
                .filter(|&q| land.water(q).is_some())
                .count();
            if (1..32).contains(&wet) && !into.contains(&(i, j)) {
                into.push((i, j));
            }
        }
    }
}

/// Nothing solid stands in the water where a shore crosses a cell, a
/// cell's edge or a tile's edge. Over the shore cells about where the
/// worlds start and along both sides of the edges of the tile each
/// starts in (where a point's water is its own tile's to say): every
/// solid thing set down has its whole foot out of the water, every tree
/// its trunk's, and no corner of the solid mesh as it is built is under
/// the water there. Shores are met by the dozen, some across a tile's
/// edge, with solid things standing by them.
#[test]
fn nothing_solid_stands_in_the_water_where_a_shore_crosses_a_cell() {
    let mut wrong: Vec<String> = Vec::new();
    let (mut by_shore, mut by_edge, mut solid) = (0, 0, 0);
    for seed in WORLDS {
        let country = Country::new(seed);
        let land = &country.land;
        let start = country.start().0;
        let start = Vec2::new(start.x, start.z);
        let mut near = Vec::new();
        shores(land, cell_of(start), 14, &mut near);
        // Along the four edges of the start's tile, a cell each side.
        let per = (land::TILE / land::CELL) as i32;
        let (ti, tj) = land::tile_of(start);
        let mut edge = Vec::new();
        for k in 0..per {
            for (i, j) in [
                (ti * per, tj * per + k),
                ((ti + 1) * per, tj * per + k),
                (ti * per + k, tj * per),
                (ti * per + k, (tj + 1) * per),
            ] {
                shores(land, (i, j), 0, &mut edge);
                shores(land, (i - 1, j), 0, &mut edge);
                shores(land, (i, j - 1), 0, &mut edge);
            }
        }
        by_shore += near.len().min(40);
        by_edge += edge.len().min(24);
        let cells = near.into_iter().take(40).chain(edge.into_iter().take(24));
        for (i, j) in cells {
            let d = dressed(&country, i, j);
            for prop in d.list.iter().filter(|p| p.solid) {
                solid += 1;
                if let Some(q) = wet_under(land, prop.at, prop.reach) {
                    wrong.push(format!(
                        "world {seed}, cell {i},{j}: a {:?} at {} in the water at {q}",
                        prop.what, prop.at
                    ));
                }
            }
            for t in trees_of(&country, i, j) {
                solid += 1;
                if let Some(q) = wet_under(land, t.at, 0.6) {
                    wrong.push(format!(
                        "world {seed}, cell {i},{j}: a {:?} at {} in the water at {q}",
                        t.species, t.at
                    ));
                }
            }
            for p in drowned(land, &d.stone) {
                wrong.push(format!(
                    "world {seed}, cell {i},{j}: a solid corner under the water at {p}"
                ));
            }
        }
    }
    println!(
        "{by_shore} shore cells, {by_edge} more at a tile's edge, {solid} solid things by them"
    );
    for w in wrong.iter().take(40) {
        println!("  {w}");
    }
    assert!(wrong.is_empty(), "{} wrong (above)", wrong.len());
    assert!(by_shore >= 24 && by_edge >= 4 && solid >= 200);
}

/// How steep the ground is across the circle of `r` round `p`: its
/// highest over its lowest at sixteen points of the rim, by the width.
fn steepness(land: &Land, p: Vec2, r: f32) -> f32 {
    let (lo, hi) = (0..16)
        .map(|k| p + Vec2::from_angle(k as f32 * TAU / 16.0) * r)
        .map(|q| land.height(q.x, q.y))
        .fold((f32::MAX, f32::MIN), |(lo, hi), h| (lo.min(h), hi.max(h)));
    (hi - lo) / (2.0 * r)
}

/// What is set down keeps to its foot and stands in the ground. A
/// boulder, a stump, a rick, a cairn and a milestone are each built, with
/// draws of their own, at points all over the sampled cells of world 2
/// (its mountain's flank with them), twenty times as many on its scree,
/// and about every point found about its mountain's summit where the
/// ground rises 0.9 in 1 and more over a metre and a half; of each one
/// built, as its mesh is: no corner is further from its middle than the
/// foot it says it has (a boulder's lean and a rick's eaves with it),
/// that whole foot is out of the water, and every corner of its lowest
/// ring is under the ground as the land is at that very corner, none
/// showing, on the scree as on the flat. Thousands of each are built,
/// boulders by the dozen where the ground under their whole foot rises
/// 0.7 in 1 and more (the grade from which the land is scree; it rises
/// no more than 0.75 under a boulder anywhere here but at a cliff's
/// edge, where none is set down).
#[test]
fn what_is_set_down_keeps_to_its_foot_and_stands_in_the_ground() {
    let country = Country::new(2);
    let land = &country.land;
    let mut built: HashMap<What, usize> = HashMap::new();
    let (mut steep, mut steepest, mut asked) = (0, 0.0f32, 0);
    // The steep ground about the mountain's summit: of a point every
    // 8 m, those where the ground rises 0.9 in 1 and more.
    let mut cliffs: HashMap<(i32, i32), Vec<Vec2>> = HashMap::new();
    if let Some((_, peak)) = land.vantage(land::VANTAGE_REACH) {
        let peak = Vec2::new(peak.x, peak.z);
        let rise = |p: Vec2, d: Vec2| land.height(p.x + d.x, p.y + d.y) - land.height(p.x, p.y);
        for (dx, dz) in (-80..80).flat_map(|dz| (-80..80).map(move |dx| (dx, dz))) {
            let p = peak + Vec2::new(dx as f32, dz as f32) * 8.0;
            let grade = Vec2::new(rise(p, Vec2::X * 1.5), rise(p, Vec2::Y * 1.5)).length() / 1.5;
            let found = cliffs.entry(cell_of(p)).or_default();
            if grade >= 0.9 && found.len() < 12 {
                found.push(p);
            }
        }
    }
    let mut cells = sample(&country);
    cells.extend(
        cliffs
            .keys()
            .filter(|c| !cells.contains(c))
            .copied()
            .collect::<Vec<_>>(),
    );
    cells.sort_unstable();
    for (i, j) in cells {
        let g = Ground::new(land, i, j, &[], &[]);
        let mut dice = Rng::new(seed::cell(7, 0xf007, i, j));
        let scree = land.cover(g.cell.centre()) == Cover::Rock;
        let mut points: Vec<Vec2> = (0..if scree { 120 } else { 6 })
            .map(|_| g.cell.lo + Vec2::new(dice.unit(), dice.unit()) * land::CELL)
            .collect();
        for &p in cliffs.get(&(i, j)).into_iter().flatten() {
            points.extend((0..4).map(|_| p + Vec2::new(dice.unit(), dice.unit()) - 0.5));
        }
        points.retain(|&p| g.cell.contains(p));
        for p in points {
            for kind in 0..5 {
                let mut props = Props::default();
                match kind {
                    0 => {
                        let r = dice.range(0.45, 1.9);
                        scrub::boulder(&g, &mut props, p, r, false, &mut dice);
                    }
                    1 => scrub::stump(&g, &mut props, p, &mut dice),
                    2 => scrub::haystack(&g, &mut props, p, &mut dice),
                    3 => sites::cairn(&g, &mut props, p, &mut dice),
                    _ => farm::milestone(&g, &mut props, p, Vec2::X, &mut dice),
                }
                asked += 1;
                let at: Vec<Vec3> = props
                    .solid
                    .stone
                    .vertices
                    .iter()
                    .map(|v| v.pos.into())
                    .collect();
                let [prop] = props.list.as_slice() else {
                    assert!(at.is_empty() && props.list.is_empty());
                    continue;
                };
                assert!(prop.solid && prop.at == p && at.len() >= 8);
                assert!(props.soft.stone.vertices.is_empty());
                *built.entry(prop.what).or_default() += 1;
                for v in &at {
                    let far = Vec2::new(v.x, v.z).distance(p);
                    assert!(
                        far <= prop.reach + 1e-3,
                        "a {:?} at {p} of foot {} has a corner {far} m out",
                        prop.what,
                        prop.reach
                    );
                }
                assert!(
                    wet_under(land, p, prop.reach).is_none(),
                    "a {:?} at {p} in the water",
                    prop.what
                );
                let low = at.iter().map(|v| v.y).fold(f32::MAX, f32::min);
                let foot: Vec<&Vec3> = at.iter().filter(|v| v.y < low + 1e-3).collect();
                assert!(foot.len() >= 4);
                for v in foot {
                    let ground = land.height(v.x, v.z);
                    assert!(
                        v.y < ground,
                        "a {:?} at {p}: its foot's corner at {v} shows, the ground at {ground}",
                        prop.what
                    );
                }
                // (Its top is over the ground it stands in.)
                let high = at.iter().map(|v| v.y).fold(f32::MIN, f32::max);
                assert!(high > land.height(p.x, p.y) + 0.2, "{:?} at {p}", prop.what);
                if prop.what == What::Boulder {
                    let s = steepness(land, p, prop.reach);
                    steepest = steepest.max(s);
                    steep += usize::from(s >= 0.7);
                }
            }
        }
    }
    println!(
        "{asked} asked for, built: {built:?}; {steep} boulders on slopes of 0.7 and more, the steepest {steepest:.2}"
    );
    for what in [
        What::Boulder,
        What::Stump,
        What::Haystack,
        What::Cairn,
        What::Milestone,
    ] {
        let n = built.get(&what).copied().unwrap_or(0);
        assert!(n >= 300, "{n} of {what:?} built");
    }
    assert!(steep >= 24, "{steep} boulders on scree");
}

/// A spanned piece lies in the ground all its length. Walls of 4 to
/// 12 m are laid every way from points all over the sampled cells of world 2 (as
/// `Ground::span` roots them); of each one laid, as its mesh is: each of
/// its four lowest corners is under the ground at that very corner, and
/// along its underside, every quarter metre at its middle and both its
/// edges, it is under the ground there, none showing; its top is over
/// the ground at both ends. Hundreds are laid, dozens of them over a dip
/// (the ground between the ends 0.3 m and more under the line from end
/// to end), and where a wall is refused the ground does fall away.
#[test]
fn a_spanned_piece_lies_in_the_ground_all_its_length() {
    let country = Country::new(2);
    let land = &country.land;
    let (half, top) = (0.25, 0.9);
    let (mut laid, mut dips, mut refused) = (0, 0, 0);
    for (i, j) in sample(&country) {
        let g = Ground::new(land, i, j, &[], &[]);
        let mut dice = Rng::new(seed::cell(11, 0x5ba9, i, j));
        for _ in 0..16 {
            let a = g.cell.lo + Vec2::new(dice.unit(), dice.unit()) * land::CELL;
            let c = a + Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(4.0, 12.0);
            let ground = |q: Vec2| land.height(q.x, q.y);
            // (A point every quarter metre along it.)
            let n = (a.distance(c) * 4.0).ceil() as usize;
            // How far the ground between falls under the line from end to end.
            let dip = (1..n)
                .map(|k| k as f32 / n as f32)
                .map(|t| ground(a) + (ground(c) - ground(a)) * t - ground(a.lerp(c, t)))
                .fold(0.0, f32::max);
            let Some((ra, rc)) = g.span(a, c, 0.3) else {
                refused += 1;
                let fall = (0..=n)
                    .map(|k| ground(a.lerp(c, k as f32 / n as f32)))
                    .fold((f32::MAX, f32::MIN), |(lo, hi), h| (lo.min(h), hi.max(h)));
                assert!(
                    fall.1 - fall.0 > 0.3
                        || steepness(land, a, 0.3) > 0.5
                        || steepness(land, c, 0.3) > 0.5,
                    "a wall from {a} to {c} refused on gentle ground"
                );
                continue;
            };
            let mut b = Builder::default();
            shapes::wall(
                &mut b,
                ra.base,
                rc.base,
                (ra.up + top, rc.up + top),
                2.0 * half,
            );
            let at: Vec<Vec3> = b.stone.vertices.iter().map(|v| v.pos.into()).collect();
            let low = |end: Vec3| {
                at.iter()
                    .filter(|v| Vec2::new(v.x - end.x, v.z - end.z).length() < half + 0.01)
                    .map(|v| v.y)
                    .fold(f32::MAX, f32::min)
            };
            let across = (c - a).perp().normalize() * half;
            let mut under = 0;
            for v in &at {
                let end = if Vec2::new(v.x, v.z).distance(a) < 1.0 {
                    ra
                } else {
                    rc
                };
                if v.y < end.base.y + 1e-3 {
                    under += 1;
                    assert!(v.y < land.height(v.x, v.z), "a wall's foot at {v} shows");
                } else {
                    assert!(
                        v.y > land.height(end.base.x, end.base.z) + 0.5,
                        "a wall's top at {v}"
                    );
                }
            }
            assert!(under >= 4, "{under} corners of a wall's foot");
            let (ya, yc) = (low(ra.base), low(rc.base));
            for k in 0..=n {
                let t = k as f32 / n as f32;
                for side in [-1.0, 0.0, 1.0] {
                    let q = a.lerp(c, t) + across * side;
                    let y = ya + (yc - ya) * t;
                    assert!(
                        y < ground(q),
                        "a wall from {a} to {c}: its underside at {q} is {} m over the ground",
                        y - ground(q)
                    );
                }
            }
            laid += 1;
            dips += usize::from(dip >= 0.3);
        }
    }
    println!("{laid} walls laid, {dips} over a dip, {refused} refused");
    assert!(
        laid >= 2_000 && dips >= 24,
        "{laid} laid, {dips} over a dip"
    );
}

/// A fence's rails end at posts. Over the field and meadow cells sampled
/// of worlds 1 and 4, each with the four cells beside it: every length
/// of rails has a post at both its ends (its own cell's or the next's),
/// and every post has rails coming to it or leaving it.
#[test]
fn a_fences_rails_end_at_posts() {
    let (mut rails, mut posts) = (0, 0);
    for seed in [1, 4] {
        let country = Country::new(seed);
        let land = &country.land;
        let mut seen: HashMap<(i32, i32), Vec<Prop>> = HashMap::new();
        let mut of = |i: i32, j: i32| -> Vec<Prop> {
            seen.entry((i, j))
                .or_insert_with(|| dressed(&country, i, j).list)
                .clone()
        };
        for (i, j) in sample(&country) {
            if !matches!(
                land.cover(cell_rect(i, j).centre()),
                Cover::Field | Cover::Meadow
            ) {
                continue;
            }
            let own = of(i, j);
            if !own
                .iter()
                .any(|p| matches!(p.what, What::Fence | What::Rail))
            {
                continue;
            }
            let about: Vec<Prop> = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .flat_map(|(di, dj)| of(i + di, j + dj))
                .collect();
            let has = |what: What, at: Vec2| {
                about
                    .iter()
                    .any(|p| p.what == what && p.at.distance(at) < 0.05)
            };
            for p in &own {
                match p.what {
                    What::Rail => {
                        rails += 1;
                        let ended = [Vec2::X, Vec2::Y].into_iter().any(|way| {
                            has(What::Fence, p.at - way * p.reach)
                                && has(What::Fence, p.at + way * p.reach)
                        });
                        assert!(
                            ended,
                            "world {seed}: the rails about {} end in the air",
                            p.at
                        );
                    }
                    What::Fence => {
                        posts += 1;
                        let railed = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
                            .into_iter()
                            .any(|way| has(What::Rail, p.at + way * 2.0));
                        assert!(railed, "world {seed}: a post at {} with no rails", p.at);
                    }
                    _ => {}
                }
            }
        }
    }
    println!("{rails} lengths of rails, {posts} posts");
    assert!(rails >= 40 && posts > rails, "{rails} rails, {posts} posts");
}

/// Each tree and each spot of undergrowth is in one cell: the one its
/// point is in. Across the seams of cells on both sides of the world's
/// middle (cells -1 and 0, far cells on the low side, far cells on the
/// high side), both ways, in worlds 1 and 2: every tree and every spot a
/// cell has is in that cell's square (its low edges in, its high edges
/// out); and the two cells at a seam have between them, once each, the
/// very trees and spots that the scatters' cells about them (three
/// further out each way than a cell asks) have in those two squares:
/// none twice, none left out.
#[test]
fn each_tree_and_each_spot_is_in_the_one_cell_its_point_is_in() {
    let key = |p: Vec2| [p.x.to_bits(), p.y.to_bits()];
    let (mut trees_met, mut spots_met) = (0, 0);
    for seed in [1, 2] {
        let land = Land::new(seed);
        let mut seams: Vec<[(i32, i32); 2]> = Vec::new();
        for at in [-1, -23, 17] {
            for k in -4..4 {
                seams.push([(at, k), (at + 1, k)]);
                seams.push([(k, at), (k, at + 1)]);
            }
        }
        for pair in seams {
            let lo = (pair[0].0.min(pair[1].0), pair[0].1.min(pair[1].1));
            let hi = (pair[0].0.max(pair[1].0), pair[0].1.max(pair[1].1));
            // The trees.
            let mut had: Vec<[u32; 2]> = Vec::new();
            for (i, j) in pair {
                for t in trees::sown(&land, i, j) {
                    assert!(
                        cell_rect(i, j).contains(t.at) && cell_of(t.at) == (i, j),
                        "world {seed}: a tree of cell {i},{j} at {}",
                        t.at
                    );
                    had.push(key(t.at));
                }
            }
            let n = (land::CELL / trees::GROVE) as i32;
            let mut all: Vec<[u32; 2]> = Vec::new();
            for qj in lo.1 * n - 3..(hi.1 + 1) * n + 3 {
                for qi in lo.0 * n - 3..(hi.0 + 1) * n + 3 {
                    if let Some(t) = trees::seedling(&land, qi, qj)
                        && pair.contains(&cell_of(t.at))
                    {
                        all.push(key(t.at));
                    }
                }
            }
            trees_met += had.len();
            had.sort_unstable();
            all.sort_unstable();
            assert!(
                had.windows(2).all(|w| w[0] != w[1]),
                "a tree twice at {pair:?}"
            );
            assert!(
                had == all,
                "world {seed}: {} trees for {} at {pair:?}",
                had.len(),
                all.len()
            );
            // The spots of the undergrowth.
            let mut had: Vec<[u32; 2]> = Vec::new();
            for (i, j) in pair {
                for spot in scrub::spots(land.seed, i, j) {
                    assert!(
                        cell_rect(i, j).contains(spot.at) && cell_of(spot.at) == (i, j),
                        "world {seed}: a spot of cell {i},{j} at {}",
                        spot.at
                    );
                    had.push(key(spot.at));
                }
            }
            let n = (land::CELL / scrub::PATCH) as i32;
            let patches = scrub::patches(land.seed);
            let mut all: Vec<[u32; 2]> = Vec::new();
            for qj in lo.1 * n - 3..(hi.1 + 1) * n + 3 {
                for qi in lo.0 * n - 3..(hi.0 + 1) * n + 3 {
                    let at = patches.spot(qi, qj).at;
                    if pair.contains(&cell_of(at)) {
                        all.push(key(at));
                    }
                }
            }
            spots_met += had.len();
            had.sort_unstable();
            all.sort_unstable();
            assert!(
                had.windows(2).all(|w| w[0] != w[1]),
                "a spot twice at {pair:?}"
            );
            assert!(
                had == all,
                "world {seed}: {} spots for {} at {pair:?}",
                had.len(),
                all.len()
            );
        }
    }
    println!("{trees_met} trees and {spots_met} spots at the seams");
    assert!(trees_met >= 1_000 && spots_met >= 20_000);
}

/// Where the ray from `from` along the unit `way` first meets a
/// triangle of `tris`, within `far` of its start: how far along it.
fn struck(tris: &[[Vec3; 3]], from: Vec3, way: Vec3, far: f32) -> Option<f32> {
    tris.iter()
        .filter_map(|&[a, b, c]| {
            let (ab, ac) = (b - a, c - a);
            let p = way.cross(ac);
            let det = ab.dot(p);
            if det.abs() < 1e-9 {
                return None;
            }
            let s = from - a;
            let u = s.dot(p) / det;
            let q = s.cross(ab);
            let v = way.dot(q) / det;
            let t = ac.dot(q) / det;
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < far).then_some(t)
        })
        .reduce(f32::min)
}

/// A woodcutters' camp's fire is a warm light in its own cell that sees
/// out of its clearing. Over the sampled wood cells of the worlds every
/// camp has one light and no cell has a light without a camp; each
/// light is a number, warm (more red than green, more green than blue),
/// of a reach of some metres, in its cell, over its camp's fire and a
/// hand to a metre over the ground there, its flame drawn where it
/// burns, glowing and not solid. And of everything set down in its cell
/// and the eight round it, as the meshes are (solid and drawn, but the
/// flame): nothing has a corner in the clearing beyond the camp itself,
/// from whichever cell (no trunk, crown, boulder, bush or log reaches
/// in); nothing is within a metre of the light any way it looks; it
/// sees out level to the clearing's edge more than half the ways round
/// (the camp's own lean-to and firewood stand in the others), up at
/// 45 degrees to over the clearing's edge every way round, and straight
/// up as far as it shines.
#[test]
fn a_camps_fire_is_a_warm_light_that_sees_out_of_its_clearing() {
    let mut camps = 0;
    for seed in WORLDS {
        let country = Country::new(seed);
        let land = &country.land;
        for (i, j) in sample(&country) {
            if land.cover(cell_rect(i, j).centre()) != Cover::Forest {
                continue;
            }
            let d = dressed(&country, i, j);
            let fires: Vec<Vec2> = d
                .list
                .iter()
                .filter(|p| p.what == What::Camp)
                .map(|p| p.at)
                .collect();
            assert_eq!(d.lights.len(), fires.len(), "world {seed}, cell {i},{j}");
            if fires.is_empty() {
                continue;
            }
            camps += fires.len();
            // All that is set down in the cell and round it, but the flame.
            let mut tris: Vec<[Vec3; 3]> = Vec::new();
            for (di, dj) in (-1..=1).flat_map(|dj| (-1..=1).map(move |di| (di, dj))) {
                let near = dressed(&country, i + di, j + dj);
                for mesh in [&near.stone, &near.trim] {
                    for t in mesh.indices.as_chunks::<3>().0 {
                        let corner = |k: u32| mesh.vertices[k as usize];
                        if corner(t[0]).mat[0] != mat::GLOW {
                            tris.push(t.map(|k| corner(k).pos.into()));
                        }
                    }
                }
            }
            for l in &d.lights {
                let at = Vec2::new(l.pos.x, l.pos.z);
                assert!(l.pos.is_finite() && l.colour.is_finite() && l.radius.is_finite());
                assert!(
                    l.colour.x > l.colour.y && l.colour.y > l.colour.z && l.colour.z > 0.0,
                    "a fire of colour {}",
                    l.colour
                );
                assert!((6.0..20.0).contains(&l.radius), "{}", l.radius);
                assert!(cell_rect(i, j).contains(at), "{at} of cell {i},{j}");
                assert!(fires.iter().any(|f| f.distance(at) < 0.01));
                let over = l.pos.y - land.height(at.x, at.y);
                assert!(
                    (0.1..1.0).contains(&over),
                    "a fire {over} m over the ground"
                );
                // Its flame is drawn where it burns: glowing, not solid.
                let glows = d
                    .trim
                    .vertices
                    .iter()
                    .any(|v| v.mat[0] == mat::GLOW && Vec3::from(v.pos).distance(l.pos) < 1.0);
                assert!(glows && d.stone.vertices.iter().all(|v| v.mat[0] != mat::GLOW));
                // Nothing reaches into the clearing beyond the camp.
                for p in tris.iter().flatten() {
                    let out = Vec2::new(p.x, p.z).distance(at);
                    assert!(
                        !(5.6..CLEARING).contains(&out),
                        "world {seed}: {p} is {out} m from the fire at {at}, in its clearing"
                    );
                }
                // The light sees out.
                let ray = |turn: f32, rise: f32| {
                    let (sin, cos) = rise.to_radians().sin_cos();
                    let way = Vec2::from_angle(turn) * cos;
                    Vec3::new(way.x, sin, way.y)
                };
                let turns = || (0..16).map(|k| k as f32 * TAU / 16.0);
                let level: Vec<Option<f32>> = turns()
                    .map(|turn| struck(&tris, l.pos, ray(turn, 0.0), CLEARING))
                    .collect();
                let nearest = level.iter().flatten().copied().fold(f32::MAX, f32::min);
                let out = level.iter().filter(|hit| hit.is_none()).count();
                assert!(
                    nearest > 1.0 && out >= 9,
                    "world {seed}: the fire at {at} sees out {out} ways of 16, the nearest thing {nearest} m off"
                );
                for turn in turns() {
                    let hit = struck(&tris, l.pos, ray(turn, 45.0), CLEARING * 1.4);
                    assert!(
                        hit.is_none(),
                        "world {seed}: the fire at {at} is roofed {hit:?} m off"
                    );
                }
                let hit = struck(&tris, l.pos, Vec3::Y, l.radius);
                assert!(
                    hit.is_none(),
                    "world {seed}: over the fire at {at}, {hit:?} m up"
                );
            }
        }
    }
    assert!(camps >= 2, "{camps} camps met");
}

#[derive(PartialEq, Eq)]
struct DressBytes {
    stone_v: Vec<u8>,
    stone_i: Vec<u32>,
    trim_v: Vec<u8>,
    trim_i: Vec<u32>,
    lights: Vec<[u32; 7]>,
}

fn bytes(d: &Dressing) -> DressBytes {
    let stone_v = bytemuck::cast_slice::<Vertex, u8>(&d.stone.vertices).to_vec();
    let stone_i = d.stone.indices.clone();
    let trim_v = bytemuck::cast_slice::<Vertex, u8>(&d.trim.vertices).to_vec();
    let trim_i = d.trim.indices.clone();
    let lights = d
        .lights
        .iter()
        .map(|l| {
            let [x, y, z] = l.pos.to_array().map(f32::to_bits);
            let [r, g, b] = l.colour.to_array().map(f32::to_bits);
            [x, y, z, r, g, b, l.radius.to_bits()]
        })
        .collect();
    DressBytes {
        stone_v,
        stone_i,
        trim_v,
        trim_i,
        lights,
    }
}

/// A cell is dressed the same every time: asked twice of one country,
/// and of another country of the same world that was asked for other
/// cells first, in the other order, its meshes and its lights are the
/// same bit for bit. And where two cells meet nothing is set down
/// twice: everything a cell sets down is in that cell.
#[test]
fn a_cell_is_dressed_the_same_however_often_and_in_whatever_order() {
    for seed in [1, 2] {
        let country = Country::new(seed);
        let cells = sample(&country);
        let some: Vec<(i32, i32)> = cells.iter().copied().step_by(12).collect();
        let first: Vec<_> = some
            .iter()
            .map(|&(i, j)| bytes(&dressed(&country, i, j)))
            .collect();
        assert!(
            first
                .iter()
                .filter(|b| !b.stone_i.is_empty() || !b.trim_i.is_empty())
                .count()
                > 10
        );
        let fresh = Country::new(seed);
        for (&(i, j), was) in some.iter().zip(&first).rev() {
            assert!(
                bytes(&dressed(&country, i, j)) == *was,
                "cell {i},{j} again"
            );
            assert!(
                bytes(&dressed(&fresh, i, j)) == *was,
                "cell {i},{j} of a fresh country, in another order"
            );
        }
    }
}

/// Smoke rises from a pot and never under it: a plume's every corner is
/// a number and over its pot, it rises 6 to 10 m, it leans down the
/// wind and never against it, further the higher, and it reaches no
/// further than a little way from its chimney.
#[test]
fn smoke_rises_from_its_pot_and_leans_down_the_wind() {
    for k in 0..=10 {
        let draw = k as f32 / 10.0;
        let top = Vec3::new(40.0 + draw, 9.0, -17.0);
        let mut b = Builder::default();
        smoke::plume(&mut b, top, draw);
        assert!(b.trim.vertices.is_empty() && b.glass.vertices.is_empty());
        let at: Vec<Vec3> = b.stone.vertices.iter().map(|v| v.pos.into()).collect();
        assert!(at.len() > 30 && at.iter().all(|p| p.is_finite()));
        let high = at.iter().map(|p| p.y).fold(f32::MIN, f32::max) - top.y;
        let low = at.iter().map(|p| p.y).fold(f32::MAX, f32::min) - top.y;
        assert!(
            low >= 0.0 && (6.0..=10.9).contains(&high),
            "{low} to {high}"
        );
        let wind = Vec3::new(WIND.x, 0.0, WIND.y);
        let lean = |p: &Vec3| (*p - top).dot(wind);
        assert!(at.iter().all(|p| lean(p) > -0.9 && lean(p) < 6.0));
        let (lower, upper): (Vec<&Vec3>, Vec<&Vec3>) =
            at.iter().partition(|p| p.y - top.y < high * 0.5);
        let mean = |of: &[&Vec3]| of.iter().map(|p| lean(p)).sum::<f32>() / of.len() as f32;
        assert!(mean(&upper) > mean(&lower) + 0.5);
        assert!(b.stone.vertices.iter().all(|v| v.mat[0] == mat::PLASTER
            && v.tint == [smoke::SMOKE[0], smoke::SMOKE[1], smoke::SMOKE[2], 255]));
    }
}

/// Over the chimneys of a town the smoke of the fires lit is drawn and
/// is not solid. Over the cells about where worlds 1 and 4 start: the
/// cells' buildings have chimneys, about half of them lit; every corner
/// of every lit chimney's plume is among what the cell draws and over
/// its pot; and no solid triangle of the cell has a corner of a plume.
#[test]
fn smoke_is_drawn_over_the_chimneys_of_the_fires_lit_and_is_not_solid() {
    let (mut pots, mut lit) = (0, 0);
    for seed in [1, 4] {
        let country = Country::new(seed);
        let land = &country.land;
        let start = country.start().0;
        let (ci, cj) = cell_of(Vec2::new(start.x, start.z));
        for (di, dj) in (-2..=2).flat_map(|dj| (-2..=2).map(move |di| (di, dj))) {
            let (i, j) = (ci + di, cj + dj);
            let tops: Vec<Vec3> = country
                .stands_in(i, j)
                .iter()
                .flat_map(|s| {
                    let level = crate::country::level_of(land, s);
                    kinds::build(s.kind, &s.lot).placed(s.place(level)).chimneys
                })
                .collect();
            pots += tops.len();
            let key = |p: Vec3| p.to_array().map(f32::to_bits);
            let raised = raise(&country, Key::Cell(i, j));
            let drawn: HashSet<[u32; 3]> = raised
                .drawn
                .vertices
                .iter()
                .map(|v| key(v.pos.into()))
                .collect();
            let mut plumes: HashSet<[u32; 3]> = HashSet::new();
            for &top in tops.iter().filter(|t| smoke::lit(land.seed, **t)) {
                lit += 1;
                let plume = smoke::plumes(land.seed, [top]).stone;
                assert!(!plume.vertices.is_empty());
                for v in &plume.vertices {
                    assert!(v.pos[1] >= top.y, "smoke under its pot at {top}");
                    assert!(
                        drawn.contains(&key(v.pos.into())),
                        "the smoke of the pot at {top} is not drawn"
                    );
                    plumes.insert(key(v.pos.into()));
                }
            }
            let solid = raised
                .solid
                .triangles()
                .iter()
                .any(|t| t.v.iter().any(|p| plumes.contains(&key(*p))));
            assert!(!solid, "world {seed}, cell {i},{j}: smoke is solid");
        }
    }
    assert!(
        pots >= 8 && 4 * lit >= pots && 4 * lit <= 3 * pots,
        "{lit} of {pots} chimneys lit"
    );
}

/// A fence arriving at a block transition where the next piece is a wall
/// (whether that wall is built or refused for water/slope) still emits its
/// end post so no rail ends unsupported, including at a cell seam.
#[test]
fn fence_to_wall_transition_always_emits_an_end_post() {
    let land = Land::new(1);
    let g = Ground::new(&land, 0, 0, &[], &[]);
    let root_at = |p: Vec2| Root {
        base: Vec3::new(p.x, land.height(p.x, p.y) - SUNK, p.y),
        up: SUNK,
    };
    let a = Vec2::new(64.0, 0.0); // cell seam x = 64.0
    let prev = Vec2::new(60.0, 0.0);
    let next = Vec2::new(68.0, 0.0);
    let incoming = Some((root_at(prev), root_at(a)));

    // Case 1: fence arrives at `a`, outgoing piece is a wall (dry, built or refused).
    let mut out_built = Props::default();
    farm::emit_boundary_slot(
        &g,
        &mut out_built,
        a,
        next,
        incoming,
        None,
        Some((1, 0, 0, 0)),
    );
    assert!(
        out_built
            .list
            .iter()
            .any(|p| p.what == What::Fence && p.at.distance(a) < 1e-4),
        "fence arriving at a wall must emit its end post at {a}"
    );

    // Case 2: fence arrives at `a`, outgoing wall is forced to be refused (huge dip/water).
    // Even if we pass a water coordinate for `next` (sea far out), the post at `a` still stands.
    let wet_next = Vec2::new(a.x, a.y + 4.0);
    let mut out_refused = Props::default();
    farm::emit_boundary_slot(
        &g,
        &mut out_refused,
        a,
        wet_next,
        incoming,
        None,
        Some((1, 0, 1, 0)),
    );
    assert!(
        out_refused
            .list
            .iter()
            .any(|p| p.what == What::Fence && p.at.distance(a) < 1e-4),
        "fence arriving at a refused wall must still emit its end post at {a}"
    );
}

/// Disk and span dryness reject interior wet patches even when endpoints
/// and outer compass points are dry.
#[test]
fn dry_disk_and_span_reject_interior_wet_patches() {
    // Wet puddle strictly inside a 5.6 m camp disk between octant samples.
    let camp_puddle = |q: Vec2| q.distance(Vec2::new(2.1, 0.8)) < 0.6;
    assert!(!camp_puddle(Vec2::ZERO));
    assert!(
        !dry_disk_with(Vec2::ZERO, 5.6, camp_puddle),
        "interior puddle inside disk must be rejected"
    );
    assert!(dry_disk_with(Vec2::ZERO, 5.6, |_| false));

    // Wet inlet strictly under the midpoint of a 4 m wall whose endpoints are dry.
    let a = Vec2::new(0.0, 0.0);
    let c = Vec2::new(4.0, 0.0);
    let mid_inlet = |q: Vec2| q.distance(Vec2::new(2.0, 0.0)) < 0.5;
    assert!(!mid_inlet(a) && !mid_inlet(c));
    assert!(
        !dry_span_with(a, c, 0.3, mid_inlet),
        "wet midpoint under a 4 m wall with dry ends must be rejected"
    );
    assert!(dry_span_with(a, c, 0.3, |_| false));
}

/// A turned tree trunk checks its actual emitted foot corners against the
/// terrain, catching a crag corner drop that misses all 8 compass samples.
#[test]
fn turned_tree_trunk_foot_catches_crag_corner_drop() {
    let foot_r = 0.561; // size-1.25 oak base radius
    let turn = std::f32::consts::FRAC_PI_6; // 30 deg -> corner near (0.486, 0.281)
    let stem = Turn::of(4, turn).top(shapes::Top::Open);
    let crag_drop = |q: Vec2| if q.x > 0.43 && q.y > 0.15 { -3.0 } else { 0.0 };
    // Verify the drop misses the centre and all 8 compass/octant samples at FOOT = 0.6.
    assert!(crag_drop(Vec2::ZERO) == 0.0);
    assert!(rim(Vec2::ZERO, 0.6).all(|q| crag_drop(q) == 0.0));
    // Seating on the actual turned foot corners must catch the drop and reject it.
    let seated = sunk_with(
        Vec2::ZERO,
        foot_r,
        rim(Vec2::ZERO, foot_r).chain(stem.foot(Vec2::ZERO, foot_r)),
        crag_drop,
    );
    assert!(
        seated.is_none(),
        "turned trunk corner overhanging a 3 m crag drop must be rejected"
    );
    // On a mild slope, every emitted bottom corner is buried below terrain.
    let slope = |q: Vec2| -0.4 * q.x;
    let ok = sunk_with(
        Vec2::ZERO,
        foot_r,
        rim(Vec2::ZERO, foot_r).chain(stem.foot(Vec2::ZERO, foot_r)),
        slope,
    )
    .expect("gentle slope must seat");
    for corner in stem.foot(Vec2::ZERO, foot_r) {
        assert!(
            ok.base.y <= slope(corner) - UNDER + 1e-4,
            "corner {corner} exposed above terrain"
        );
    }
}

/// A fallen log beds along its whole span over a mild dip and is rejected
/// over a deep dip or steep drop so it never bridges a hollow in mid-air.
#[test]
fn fallen_log_span_beds_over_mild_dip_and_rejects_deep_dip() {
    let a = Vec2::new(0.0, 0.0);
    let c = Vec2::new(3.6, 0.0);
    let r = 0.22;
    // Mild dip (0.12 m) in the middle between two level ends at y = 0.
    let mild = |q: Vec2| -0.12 * (1.0 - ((q.x - 1.8).abs() / 1.0).min(1.0));
    let (ea, ec) = log_span_with(a, c, r, mild).expect("mild dip should seat");
    let mid_bottom = 0.5 * (ea.y + ec.y) - r;
    assert!(
        mid_bottom <= mild(Vec2::new(1.8, 0.0)) + 1e-4,
        "log underside ({mid_bottom}) floats above mild dip ({})",
        mild(Vec2::new(1.8, 0.0))
    );
    // Deep dip (0.8 m) in the middle between two level ends must be rejected.
    let deep = |q: Vec2| -0.8 * (1.0 - ((q.x - 1.8).abs() / 1.0).min(1.0));
    assert!(
        log_span_with(a, c, r, deep).is_none(),
        "deep hollow under a fallen log must be rejected"
    );
}
