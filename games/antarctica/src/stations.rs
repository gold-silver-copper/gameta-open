//! Research stations and field camps where the SCAR gazetteer puts them,
//! in generic forms only (no real station's buildings copied, no names or
//! marks on them): a few boxy modules (raised on stilts up on the high
//! ice, where snow would bury them), a mast, fuel tanks; a camp is a few
//! small huts. Each layout is seeded by the place's name, so a station is
//! the same every visit. They are built when the walker comes near.
//!
//! The buildings are solid: [`Built`] adds their roofs to the ground the
//! walker reads, so a wall is a slope too steep to walk up.

use crate::names::Names;
use crate::terrain::{Ground, Land, Sampler};
use std::collections::HashMap;

/// A box standing on the ground: its middle (map metres), its foot (metres
/// above sea level), size (metres across, deep, high), turn (radians on the
/// map) and colour (linear RGB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub x: f64,
    pub y: f64,
    pub foot: f32,
    pub w: f32,
    pub d: f32,
    pub h: f32,
    pub turn: f32,
    pub color: [f32; 3],
}

impl Block {
    /// Whether the map point `x`, `y` is under the box (`margin` metres wider).
    pub fn covers(&self, x: f64, y: f64, margin: f32) -> bool {
        let (dx, dy) = ((x - self.x) as f32, (y - self.y) as f32);
        let (s, c) = self.turn.sin_cos();
        let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
        u.abs() <= self.w / 2.0 + margin && v.abs() <= self.d / 2.0 + margin
    }

    fn extent(&self, along: glam::Vec2, axis: glam::Vec2) -> f32 {
        (along.dot(axis).abs() * self.w + along.perp_dot(axis).abs() * self.d) * 0.5
    }

    /// Test the whole boarding segment, including a corner that could fit
    /// between two samples. Its normal is the third separating axis.
    pub fn crosses(&self, from: glam::DVec2, to: glam::DVec2) -> bool {
        let d = (from.midpoint(to) - glam::dvec2(self.x, self.y)).as_vec2();
        let half = (to - from).as_vec2() * 0.5;
        let a = glam::Vec2::from_angle(self.turn);
        [a, a.perp(), half.perp()]
            .into_iter()
            .all(|axis| d.dot(axis).abs() <= self.extent(a, axis) + half.dot(axis).abs())
    }

    /// A seat-radius test can permit a truck to squeeze in where a
    /// neighbouring tractor then can't move. Separating axes on both
    /// rectangles make the result independent of which one is parked.
    fn overlaps(&self, other: &Self) -> bool {
        if self.top() < other.foot || other.top() < self.foot {
            return false;
        }
        let d = glam::vec2((self.x - other.x) as f32, (self.y - other.y) as f32);
        let a = glam::Vec2::from_angle(self.turn);
        let b = glam::Vec2::from_angle(other.turn);
        [a, a.perp(), b, b.perp()]
            .into_iter()
            .all(|axis| d.dot(axis).abs() <= self.extent(a, axis) + other.extent(b, axis))
    }

    pub fn top(&self) -> f32 {
        self.foot + self.h
    }

    /// The map point `u` metres along the box's width and `v` along its
    /// depth from its middle.
    fn corner(&self, u: f32, v: f32) -> (f64, f64) {
        let (s, c) = self.turn.sin_cos();
        (
            self.x + f64::from(u * c - v * s),
            self.y + f64::from(u * s + v * c),
        )
    }
}

/// A station or camp from the gazetteer.
#[derive(Clone, Debug)]
struct Site {
    name: String,
    camp: bool,
    x: f64,
    y: f64,
}

/// How near the walker a site is built, metres.
const BUILT_WITHIN: f64 = 40_000.0;

/// How far from its site's point a building reaches at most, metres.
const REACH: f32 = 270.0;

/// Gazetteer rows this near each other are one site (the gazetteer holds
/// one station under each country's name for it, or two stations side by
/// side); sites are then far enough apart that their buildings never meet.
const ONE_SITE: f64 = 700.0;

/// The last words of rows the gazetteer types a station that name a
/// landform beside one (a nunatak, a glacier, a lake), not a station.
const LANDFORMS: [&str; 4] = ["Nunatak", "Glacier", "Tarn", "Lake"];

#[derive(Default)]
pub struct Stations {
    pub port: Option<crate::port::Port>,
    /// Opaque to both boots and moving vehicles. Wings and rotor sweeps
    /// are separate so walkers can pass underneath to reach a door.
    pub parked: Vec<crate::yard::Hull>,
    sites: Vec<Site>,
    /// The blocks of each site built so far, by its index.
    built: HashMap<usize, Vec<Block>>,
}

/// Muted colours stations are painted in (linear): signal red, orange,
/// yellow, blue, green, off-white.
const PAINT: [[f32; 3]; 6] = [
    [0.45, 0.04, 0.03],
    [0.62, 0.17, 0.02],
    [0.62, 0.42, 0.04],
    [0.06, 0.14, 0.32],
    [0.07, 0.22, 0.10],
    [0.62, 0.62, 0.58],
];

impl Stations {
    /// Every place the gazetteer calls a station or a camp, but those it
    /// marks historical and landforms named for one; rows of one place are
    /// one site, at its first row, named by an ASCII name with "Station" in
    /// it where it has one.
    pub fn new(names: &Names) -> Stations {
        let mut sites: Vec<Site> = Vec::new();
        let rank = |name: &str| (!name.is_ascii(), !name.contains("Station"));
        let rows = names.all.iter().filter(|n| {
            (n.kind == "Station" || n.kind == "Camp")
                && !n.name.contains("(historical)")
                && !n
                    .name
                    .split_whitespace()
                    .last()
                    .is_some_and(|w| LANDFORMS.contains(&w))
        });
        for n in rows {
            match sites
                .iter_mut()
                .find(|s| (s.x - n.x).hypot(s.y - n.y) < ONE_SITE)
            {
                Some(s) => {
                    if rank(&n.name) < rank(&s.name) {
                        s.name = n.name.clone();
                    }
                    s.camp &= n.kind == "Camp";
                }
                None => sites.push(Site {
                    name: n.name.clone(),
                    camp: n.kind == "Camp",
                    x: n.x,
                    y: n.y,
                }),
            }
        }
        Stations {
            sites,
            ..Default::default()
        }
    }

    /// Builds the sites within reach of `x`, `y` not built yet.
    pub fn build_near(&mut self, s: &mut Sampler, x: f64, y: f64) {
        for (i, site) in self.sites.iter().enumerate() {
            if self.built.contains_key(&i) || (site.x - x).hypot(site.y - y) > BUILT_WITHIN {
                continue;
            }
            let blocks = layout(site, s);
            self.built.insert(i, blocks);
        }
    }

    /// Gazetteer buildings are the only objects drawn as generic boxes.
    fn buildings(&self, x: f64, y: f64, reach: f64) -> impl Iterator<Item = &Block> {
        self.built
            .iter()
            .filter(move |(i, _)| {
                self.sites
                    .get(**i)
                    .is_some_and(|s| (s.x - x).hypot(s.y - y) < reach + 1000.0)
            })
            .flat_map(|(_, b)| b.iter())
    }

    fn walls(&self, x: f64, y: f64, reach: f64) -> impl Iterator<Item = &Block> {
        self.buildings(x, y, reach).chain(
            self.port
                .iter()
                .filter(move |_| crate::port::near(x, y, reach + 120.))
                .flat_map(|p| &p.blocks),
        )
    }

    pub fn solids(&self, x: f64, y: f64, reach: f64) -> impl Iterator<Item = &Block> {
        self.walls(x, y, reach)
            .chain(self.parked.iter().flat_map(|h| h.low()))
    }

    /// The pier carries boots, not axles.
    pub fn fixed(&self, x: f64, y: f64, reach: f64) -> impl Iterator<Item = &Block> {
        self.walls(x, y, reach)
            .chain(self.port.iter().map(|p| &p.deck))
    }

    /// A field drop-off must clear all of these, including overhangs.
    pub fn near(&self, x: f64, y: f64, reach: f64) -> impl Iterator<Item = &Block> {
        self.fixed(x, y, reach)
            .chain(self.parked.iter().flat_map(|h| h.all()))
    }

    pub fn overlaps(
        &self,
        cab: crate::cockpit::Cab,
        x: f64,
        y: f64,
        yaw: f64,
        ground: f64,
    ) -> bool {
        if self.parked.is_empty() {
            return false;
        }
        let active = crate::yard::Berth {
            cab,
            at: glam::dvec2(x, y),
            yaw,
            h: ground,
        }
        .hull();
        self.parked
            .iter()
            .any(|parked| active.all().any(|a| parked.all().any(|b| a.overlaps(b))))
    }

    /// The highest roof over `x`, `y`, if a building stands there.
    pub fn roof(&self, x: f64, y: f64) -> Option<f32> {
        self.buildings(x, y, 0.0)
            .filter(|b| b.covers(x, y, 0.0))
            .map(Block::top)
            .reduce(f32::max)
    }

    /// The faces of the buildings within `reach` metres of the eye at `x`,
    /// `y`, `h` (map metres, metres above sea level), as triangles placed
    /// around it in drawing axes (x map east, y up, z map south; `k` ground
    /// metres per map metre).
    pub fn faces(
        &self,
        x: f64,
        y: f64,
        h: f64,
        k: f64,
        reach: f64,
    ) -> Vec<crate::render::ThingVertex> {
        let mut out = Vec::new();
        for b in self
            .buildings(x, y, reach)
            .filter(|b| (b.x - x).hypot(b.y - y) < reach)
        {
            let mut draw = |(corners, normal): Side, color| {
                for i in [0, 1, 2, 0, 2, 3] {
                    if let Some(&(u, v, up)) = corners.get(i) {
                        let (mx, my) = b.corner(u, v);
                        out.push(crate::render::ThingVertex {
                            pos: [
                                ((mx - x) * k) as f32,
                                (f64::from(up) - h) as f32,
                                (-(my - y) * k) as f32,
                            ],
                            normal,
                            color,
                            ..Default::default()
                        });
                    }
                }
            };
            // Only huts and living modules carry station paint. Leave the
            // tanks, aerial and piles plain, and all distant boxes cheap.
            let near = PAINT.contains(&b.color)
                && ((b.x - x).hypot(b.y - y) * k).hypot(f64::from(b.top()) - h) < 220.0;
            for side in sides(b) {
                if near && side.1[1] == 0.0 {
                    cladding(b, side, &mut draw);
                } else {
                    draw(side, b.color);
                }
            }
        }
        out
    }
}

/// A side of a box: its corners and outward normal, as [`sides`] gives them.
type Side = ([(f32, f32, f32); 4], [f32; 3]);

/// A box's six sides: each its corners (along its width, along its depth,
/// metres above sea level), counterclockwise seen from outside, and its
/// outward normal in drawing axes (x map east, y up, z map south).
fn sides(b: &Block) -> [Side; 6] {
    let (hw, hd) = (b.w / 2.0, b.d / 2.0);
    let (lo, hi) = (b.foot, b.top());
    let (s, c) = b.turn.sin_cos();
    // The box's width and depth axes in drawing axes.
    let (nu, nv) = ([c, 0.0, -s], [-s, 0.0, -c]);
    let neg = |n: [f32; 3]| n.map(|a| -a);
    [
        (
            [(-hw, -hd, hi), (hw, -hd, hi), (hw, hd, hi), (-hw, hd, hi)],
            [0.0, 1.0, 0.0],
        ),
        (
            [(-hw, -hd, lo), (-hw, hd, lo), (hw, hd, lo), (hw, -hd, lo)],
            [0.0, -1.0, 0.0],
        ),
        (
            [(hw, -hd, lo), (hw, hd, lo), (hw, hd, hi), (hw, -hd, hi)],
            nu,
        ),
        (
            [(-hw, hd, lo), (-hw, -hd, lo), (-hw, -hd, hi), (-hw, hd, hi)],
            neg(nu),
        ),
        (
            [(hw, hd, lo), (-hw, hd, lo), (-hw, hd, hi), (hw, hd, hi)],
            nv,
        ),
        (
            [(-hw, -hd, lo), (hw, -hd, lo), (hw, -hd, hi), (-hw, -hd, hi)],
            neg(nv),
        ),
    ]
}

/// Tile the wall itself, not decals in front of it: no depth fighting,
/// and the weather skin stays exactly on the solid the walker meets.
/// The first edge runs left to right from outside. Work down from the
/// eaves since a hillside can put the foot well below the snow.
fn cladding(b: &Block, (corners, normal): Side, mut draw: impl FnMut(Side, [f32; 3])) {
    let [(u, v, _), (end_u, end_v, _), ..] = corners;
    let (du, dv) = (end_u - u, end_v - v);
    let span = du.abs() + dv.abs();
    let point = |x: f32, down: f32| {
        let t = x / span;
        (u + t * du, v + t * dv, b.top() - down)
    };
    let mut panel = |l, r, top, bottom, color| {
        let quad = [
            point(l, bottom),
            point(r, bottom),
            point(r, top),
            point(l, top),
        ];
        draw((quad, normal), color);
    };

    let steel = [0.27, 0.31, 0.34];
    let enamel = [0.84, 0.79, 0.62];
    let seal = [0.024, 0.032, 0.045];
    let seam = b.color.map(|c| c * 0.55);
    let skirt = b.h - 0.19;
    panel(0.0, span, 0.0, 0.14, enamel);
    panel(0.0, span, 0.14, 0.21, seal);
    panel(0.0, span, skirt, b.h, seal);
    panel(0.0, 0.11, 0.21, skirt, steel);
    panel(span - 0.11, span, 0.21, skirt, steel);

    // One crated section per bay. On the ends a latched service hatch
    // replaces one light, well above the floor rather than a walk-in door.
    let bays = (span / 2.6).round().max(1.0) as usize;
    let pitch = (span - 0.22) / bays as f32;
    let head = (b.h * 0.34).min(1.7);
    for i in 0..bays {
        let l = 0.11 + i as f32 * pitch;
        let r = 0.11 + (i + 1) as f32 * pitch;
        let mid = (l + r) * 0.5;
        let hatch = du == 0.0 && i == bays / 2;
        let left = mid - 0.53;
        let right = mid + 0.53;
        let sill = head + if hatch { 0.94 } else { 0.62 };
        panel(l, l + 0.04, 0.21, skirt, seam);
        panel(l + 0.04, left, 0.21, skirt, b.color);
        panel(right, r, 0.21, skirt, b.color);
        panel(left, right, 0.21, head, b.color);
        panel(left, right, sill, skirt, b.color);
        panel(left, right, head, head + 0.08, seal);
        panel(left, right, sill - 0.08, sill, enamel);
        let (top, bottom) = (head + 0.08, sill - 0.08);
        panel(left, left + 0.08, top, bottom, seal);
        panel(right - 0.08, right, top, bottom, seal);
        let (a, z) = (left + 0.08, right - 0.08);
        if hatch {
            panel(a, z, top, top + 0.31, steel);
            panel(a, z - 0.19, top + 0.31, top + 0.4, enamel);
            panel(z - 0.19, z - 0.06, top + 0.31, top + 0.4, seal);
            panel(z - 0.06, z, top + 0.31, top + 0.4, steel);
            panel(a, z, top + 0.4, bottom, steel);
        } else {
            let glass = if i % 3 == 0 {
                [1.95, 0.91, 0.24]
            } else {
                [0.08, 0.17, 0.23]
            };
            panel(a, z, top, top + 0.07, [0.48, 0.61, 0.66]);
            panel(a, mid - 0.03, top + 0.07, bottom, glass);
            panel(mid - 0.03, mid + 0.03, top + 0.07, bottom, seal);
            panel(mid + 0.03, z, top + 0.07, bottom, glass);
        }
    }
}

/// A site's buildings, seeded by its name, each standing on the highest of
/// the ground under its corners; nothing where that ground is sea.
fn layout(site: &Site, s: &mut Sampler) -> Vec<Block> {
    let mut r = seed::Rng::new(seed::from_text(&site.name));
    let mut out = Vec::new();
    let ground = s.ground(site.x, site.y, crate::walker::FOOTING);
    // Up on the high ice a station stands on stilts, clear of the drifts.
    let stilts = if ground.h > 1500.0 && !site.camp {
        1.8
    } else {
        0.0
    };
    let main = r.pick(&PAINT).copied().unwrap_or([0.5; 3]);
    let turn = r.range(0.0, std::f32::consts::PI);
    let mut place = |r: &mut seed::Rng,
                     dist: f32,
                     w: f32,
                     d: f32,
                     h: f32,
                     lift: f32,
                     color: [f32; 3],
                     out: &mut Vec<Block>| {
        let a = r.range(0.0, std::f32::consts::TAU);
        // Within the site's reach, whatever its size.
        let dist = dist.min(REACH - 0.5 * w.hypot(d));
        let t = turn
            + if r.unit() < 0.5 {
                0.0
            } else {
                std::f32::consts::FRAC_PI_2
            };
        let mut block = Block {
            x: site.x + f64::from(dist * a.cos()),
            y: site.y + f64::from(dist * a.sin()),
            foot: 0.0,
            w,
            d,
            h,
            turn: t,
            color,
        };
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for (cu, cv) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
            let (cx, cy) = block.corner(cu * w, cv * d);
            let g = s.ground(cx, cy, crate::walker::FOOTING);
            if g.sea {
                return;
            }
            (low, high) = (low.min(g.h), high.max(g.h));
        }
        // The roof `h` over the highest corner; the walls (or the floor,
        // raised) down into the snow at the lowest, so none hangs in the air.
        (block.foot, block.h) = if lift > 0.0 {
            (high + lift, h)
        } else {
            (low - 0.3, high + h - (low - 0.3))
        };
        // No building inside another.
        if out
            .iter()
            .any(|b: &Block| b.covers(block.x, block.y, (w.max(d) + b.w.max(b.d)) * 0.5))
        {
            return;
        }
        out.push(block);
        // Raised modules stand on legs at their corners, each into the snow under it.
        if lift > 0.0 {
            for (cu, cv) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let (x, y) = block.corner(cu * (w / 2.0 - 0.6), cv * (d / 2.0 - 0.6));
                let under = s.ground(x, y, crate::walker::FOOTING).h - 0.5;
                out.push(Block {
                    x,
                    y,
                    foot: under,
                    w: 0.35,
                    d: 0.35,
                    h: block.foot - under,
                    turn: t,
                    color: [0.2, 0.2, 0.2],
                });
            }
        }
    };
    if site.camp {
        for _ in 0..(2.0 + r.unit() * 3.0) as usize {
            let (w, d, h, dist) = (
                r.range(2.5, 5.0),
                r.range(2.5, 4.0),
                r.range(2.2, 3.0),
                r.range(5.0, 40.0),
            );
            place(&mut r, dist, w, d, h, 0.0, main, &mut out);
        }
        return out;
    }
    for _ in 0..(4.0 + r.unit() * 8.0) as usize {
        let (w, d, h, dist) = (
            r.range(8.0, 30.0),
            r.range(5.0, 11.0),
            r.range(3.0, 6.0),
            r.range(0.0, 160.0),
        );
        place(&mut r, dist, w, d, h, stilts, main, &mut out);
    }
    // A mast, and a few fuel tanks a little apart.
    let (dist, h) = (r.range(40.0, 120.0), r.range(20.0, 40.0));
    place(&mut r, dist, 0.7, 0.7, h, 0.0, [0.5, 0.5, 0.5], &mut out);
    for _ in 0..(2.0 + r.unit() * 4.0) as usize {
        let (dist, h) = (r.range(150.0, 260.0), r.range(3.0, 5.0));
        place(&mut r, dist, 4.0, 4.0, h, 0.0, [0.55, 0.55, 0.52], &mut out);
    }
    out
}

/// The ground with the buildings on it: where a building stands, its roof.
pub struct Built<'a, 'b> {
    pub land: &'a mut Sampler<'b>,
    pub stations: &'a Stations,
}

impl Land for Built<'_, '_> {
    fn overlaps(&self, cab: crate::cockpit::Cab, x: f64, y: f64, yaw: f64, ground: f64) -> bool {
        self.stations.overlaps(cab, x, y, yaw, ground)
    }

    fn obstacle(&self, x: f64, y: f64, radius: f32) -> Option<f32> {
        let margin = radius / crate::chunks::scale_at(x, y) as f32;
        self.stations
            .fixed(x, y, margin.into())
            .chain(self.stations.port.iter().flat_map(|p| &p.above))
            .filter(|b| b.covers(x, y, margin))
            .map(Block::top)
            .reduce(f32::max)
    }

    fn blocked(&self, x: f64, y: f64) -> bool {
        self.stations.solids(x, y, 1.).any(|b| b.covers(x, y, 0.27))
    }

    fn ground(&mut self, x: f64, y: f64, spacing: f32) -> Ground {
        let mut g = self.land.ground(x, y, spacing);
        if let Some(port) = &self.stations.port
            && port.deck.covers(x, y, 0.)
        {
            g.h = g.h.max(port.deck.top());
            g.sea = false;
            g.rock = 1.;
        }
        if let Some(roof) = self.stations.roof(x, y) {
            g.h = g.h.max(roof);
            g.rock = 0.0;
        }
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Store;
    use crate::walker::{Intent, Walker};

    fn data() -> Result<(Store, Names), String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let names = Names::parse(
            &std::fs::read_to_string(dir.join("names.tsv")).map_err(|e| e.to_string())?,
        );
        Ok((Store::open(&dir)?, names))
    }

    #[test]
    fn a_station_stands_where_the_gazetteer_puts_it_and_is_the_same_each_time() -> Result<(), String>
    {
        let (store, names) = data()?;
        let n = names.named("Scott Base").ok_or("no Scott Base")?;
        let mut a = Stations::new(&names);
        let mut b = Stations::new(&names);
        a.build_near(&mut Sampler::new(&store), n.x, n.y);
        b.build_near(&mut Sampler::new(&store), n.x, n.y);
        let blocks: Vec<Block> = a.near(n.x, n.y, 500.0).copied().collect();
        assert!(blocks.len() >= 4, "{} buildings", blocks.len());
        assert!(blocks.iter().all(|k| (k.x - n.x).hypot(k.y - n.y) < 300.0));
        let mut again: Vec<Block> = b.near(n.x, n.y, 500.0).copied().collect();
        let mut first = blocks.clone();
        first.sort_by(|p, q| p.x.total_cmp(&q.x));
        again.sort_by(|p, q| p.x.total_cmp(&q.x));
        assert_eq!(first, again);
        Ok(())
    }

    #[test]
    fn a_station_is_painted_in_one_colour() -> Result<(), String> {
        // The Pole once stood in green and blue.
        let (store, names) = data()?;
        let mut st = Stations::new(&names);
        let mut s = Sampler::new(&store);
        for place in [
            "Amundsen Scott South Pole Station",
            "Scott Base",
            "McMurdo Station",
        ] {
            let n = names.named(place).ok_or(place)?;
            st.build_near(&mut s, n.x, n.y);
            let mut paints: Vec<[f32; 3]> = st
                .near(n.x, n.y, 500.0)
                .map(|b| b.color)
                .filter(|c| PAINT.contains(c))
                .collect();
            paints.dedup();
            assert_eq!(paints.len(), 1, "{place}: {paints:?}");
        }
        Ok(())
    }

    #[test]
    fn a_wall_stops_the_walker() -> Result<(), String> {
        let (store, names) = data()?;
        let n = names.named("Scott Base").ok_or("no Scott Base")?;
        let mut st = Stations::new(&names);
        let mut s = Sampler::new(&store);
        st.build_near(&mut s, n.x, n.y);
        // The biggest building, and the walker set down ten metres west of it, walking east.
        let b = st
            .near(n.x, n.y, 500.0)
            .filter(|b| b.h < 10.0)
            .max_by(|p, q| (p.w * p.d).total_cmp(&(q.w * q.d)))
            .copied()
            .ok_or("no building")?;
        let mut land = Built {
            land: &mut s,
            stations: &st,
        };
        let start = b.x - f64::from(b.w.max(b.d)) - 10.0;
        let mut w = Walker::set_down(&mut land, start, b.y, std::f32::consts::FRAC_PI_2)
            .ok_or("on the sea")?;
        let go = Intent {
            forward: 1.0,
            ..Intent::default()
        };
        // Never inside it on the way, and it reaches the wall.
        let mut nearest = f64::MAX;
        for _ in 0..3000 {
            w.step(&mut land, go, 0.01);
            assert!(
                !b.covers(w.x(), w.y(), -0.2),
                "walked into the building, at {} {}",
                w.x(),
                w.y()
            );
            nearest = nearest.min((w.x() - b.x).hypot(w.y() - b.y));
        }
        assert!(
            nearest < f64::from(b.w.max(b.d)),
            "never came to the wall: {nearest:.1} m from the middle"
        );
        Ok(())
    }

    #[test]
    fn every_face_winds_outward_as_its_normal_says() {
        // The things are drawn with back faces culled (counterclockwise in
        // front): a face wound the other way vanishes, as roofs once did.
        let plain = [0.0, 0.4, 1.9, 3.0].map(|turn| (turn, 12.0, 5.0, 4.0, [0.5; 3]));
        let painted = [
            (0.6, 2.5, 2.5, 2.5, PAINT[0]),
            (3.7, 30.0, 11.0, 6.0, PAINT[3]),
        ];
        for (turn, w, d, height, color) in plain.into_iter().chain(painted) {
            let b = Block {
                x: 1000.0,
                y: -2000.0,
                foot: 10.0,
                w,
                d,
                h: height,
                turn,
                color,
            };
            let st = Stations {
                sites: vec![Site {
                    name: "a".into(),
                    camp: false,
                    x: b.x,
                    y: b.y,
                }],
                built: HashMap::from([(0, vec![b])]),
                ..Default::default()
            };
            // Seen from 30 m south-west of it and 20 m up.
            let (ex, ey, eh, k) = (b.x - 30.0, b.y - 30.0, 30.0, 1.0);
            let v = st.faces(ex, ey, eh, k, 1000.0);
            if PAINT.contains(&color) {
                assert!(v.iter().any(|p| p.color != color));
                assert_eq!(st.faces(ex, ey, eh + 500.0, k, 1000.0).len(), 36);
            } else {
                assert_eq!(v.len(), 36, "six sides of two triangles");
            }
            let mut area = 0.0;
            let middle = [
                ((b.x - ex) * k) as f32,
                (f64::from(b.foot + b.h / 2.0) - eh) as f32,
                (-(b.y - ey) * k) as f32,
            ];
            let sub = |p: [f32; 3], q: [f32; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
            let dot = |p: [f32; 3], q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
            for [t0, t1, t2] in v.as_chunks::<3>().0 {
                let [a, b2, c] = [t0.pos, t1.pos, t2.pos];
                let (e1, e2) = (sub(b2, a), sub(c, a));
                let wound = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let n = t0.normal;
                let len = dot(wound, wound).sqrt();
                area += len * 0.5;
                // Even the trim sits on the collision envelope.
                for [x, y, z] in [a, b2, c] {
                    let (mx, my) = (ex + f64::from(x) / k, ey - f64::from(z) / k);
                    let up = y + eh as f32;
                    assert!(b.covers(mx, my, 0.001));
                    assert!((b.foot - 0.001..=b.top() + 0.001).contains(&up));
                    if n[1] == 0.0 {
                        assert!(!b.covers(mx, my, -0.001));
                    }
                }
                assert!(
                    dot(wound, n) > 0.99 * len,
                    "turn {turn}: wound {wound:?}, normal {n:?}"
                );
                let centre = [
                    (a[0] + b2[0] + c[0]) / 3.0,
                    (a[1] + b2[1] + c[1]) / 3.0,
                    (a[2] + b2[2] + c[2]) / 3.0,
                ];
                assert!(
                    dot(sub(centre, middle), n) > 0.0,
                    "turn {turn}: normal {n:?} points in"
                );
            }
            let surface = 2.0 * (w * d + height * (w + d));
            assert!((area - surface).abs() < surface * 0.0001);
        }
    }

    #[test]
    fn a_station_under_several_names_is_one_site_and_sites_never_meet() -> Result<(), String> {
        let (_, names) = data()?;
        let st = Stations::new(&names);
        let site_of = |name: &str| -> Result<usize, String> {
            let n = names.named(name).ok_or(format!("no {name}"))?;
            st.sites
                .iter()
                .position(|s| (s.x - n.x).hypot(s.y - n.y) < ONE_SITE)
                .ok_or(format!("{name} has no site"))
        };
        // The gazetteer's same station under two countries' names, or two
        // side by side: one site each, named in English.
        for (a, b, name) in [
            (
                "Great Wall Station",
                "Changcheng Zhan",
                "Great Wall Station",
            ),
            ("Zhongshan Station", "Zhongshan Zhan", "Zhongshan Station"),
            ("Aboa Station", "Wasa Station", "Wasa Station"),
            ("Law Base", "Progress 2 Station", "Progress 2 Station"),
        ] {
            let (i, j) = (site_of(a)?, site_of(b)?);
            assert_eq!(i, j, "{a} and {b}");
            assert_eq!(st.sites.get(i).map(|s| s.name.as_str()), Some(name));
        }
        // Not built: a place the gazetteer marks historical, landforms named for a station.
        for gone in [
            "Yamato Yukihara Camp Site (historical)",
            "Station Nunatak",
            "Española Glacier",
            "Station Tarn",
        ] {
            assert!(!st.sites.iter().any(|s| s.name == gone), "{gone} is built");
        }
        // Sites are far enough apart that one's buildings never reach another's.
        assert!(ONE_SITE >= 2.0 * f64::from(REACH));
        for (i, a) in st.sites.iter().enumerate() {
            for b in st.sites.iter().skip(i + 1) {
                let d = (a.x - b.x).hypot(a.y - b.y);
                assert!(d >= ONE_SITE, "{} and {} {d:.0} m apart", a.name, b.name);
            }
        }
        Ok(())
    }

    #[test]
    fn buildings_stand_in_the_snow_within_their_reach_on_a_slope_and_on_stilts()
    -> Result<(), String> {
        // Scott Base on its hillside; Kohnen up on the high ice, on stilts.
        let (store, names) = data()?;
        let mut st = Stations::new(&names);
        let mut s = Sampler::new(&store);
        for place in ["Scott Base", "Kohnen Station"] {
            let n = names.named(place).ok_or(place)?;
            st.build_near(&mut s, n.x, n.y);
            let blocks: Vec<Block> = st.near(n.x, n.y, 500.0).copied().collect();
            assert!(blocks.len() >= 4, "{place}: {} buildings", blocks.len());
            let mut legs = 0;
            for b in &blocks {
                let corners = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)]
                    .map(|(u, v)| b.corner(u * b.w, v * b.d));
                for (cx, cy) in corners {
                    assert!(
                        (cx - n.x).hypot(cy - n.y) <= f64::from(REACH) + 1.0,
                        "{place}: a corner out of reach"
                    );
                }
                let ground: Vec<f32> = corners
                    .iter()
                    .map(|&(cx, cy)| s.ground(cx, cy, crate::walker::FOOTING).h)
                    .collect();
                let low = ground.iter().copied().fold(f32::MAX, f32::min);
                if b.foot - low > 1.0 {
                    // A raised module: its legs stand under it.
                    continue;
                }
                legs += usize::from(b.w < 0.5);
                assert!(
                    b.foot <= low,
                    "{place}: a {:.0} m box hangs {:.2} m over the snow",
                    b.w,
                    b.foot - low
                );
            }
            if place == "Kohnen Station" {
                assert!(legs >= 4, "{place}: {legs} legs");
            }
        }
        Ok(())
    }
}
