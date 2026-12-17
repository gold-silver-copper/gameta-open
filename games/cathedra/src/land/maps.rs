//! Maps of the land for a person to judge it by: `LAND_MAPS=<dir> cargo
//! test -p cathedra land::maps -- --nocapture` writes, for three seeds, a
//! map of a region, a close map of a town and the profile of a road out
//! of it, as PNG, and `tables.md` with what was counted over more seeds.
//! Without `LAND_MAPS` the test does nothing. `LAND_COSTS=1` has
//! `costs_are_measured` print what the land costs to ask.

use super::tests::{Counts, count};
use super::*;
use glam::Vec2;
use std::fmt::Write as _;

/// A picture: rows of red, green, blue.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    data: Vec<u8>,
}

type Rgb = [u8; 3];

impl Canvas {
    pub fn new(w: usize, h: usize, fill: Rgb) -> Canvas {
        Canvas {
            w,
            h,
            data: fill.iter().copied().cycle().take(w * h * 3).collect(),
        }
    }

    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let at = (y as usize * self.w + x as usize) * 3;
            for (d, s) in self.data.iter_mut().skip(at).zip(c) {
                *d = s;
            }
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for j in y..y + h {
            for i in x..x + w {
                self.set(i, j, c);
            }
        }
    }

    pub fn disc(&mut self, x: i32, y: i32, r: i32, c: Rgb) {
        for j in -r..=r {
            for i in -r..=r {
                if i * i + j * j <= r * r {
                    self.set(x + i, y + j, c);
                }
            }
        }
    }

    pub fn line(&mut self, a: Vec2, b: Vec2, thick: i32, c: Rgb) {
        let n = a.distance(b).ceil().max(1.0) as i32;
        for k in 0..=n {
            let p = a.lerp(b, k as f32 / n as f32);
            if thick <= 1 {
                self.set(p.x.round() as i32, p.y.round() as i32, c);
            } else {
                self.disc(p.x.round() as i32, p.y.round() as i32, thick / 2, c);
            }
        }
    }

    /// A line in the engine's font ([`window::font`]), `scale` times.
    pub fn text(&mut self, x: i32, y: i32, scale: i32, text: &str, c: Rgb) {
        for (k, ch) in text.chars().enumerate() {
            let left = x + (k * window::font::ADVANCE) as i32 * scale;
            for (row, col, len) in window::font::runs(ch) {
                let (row, col, len) = (row as i32, col as i32, len as i32);
                self.rect(left + col * scale, y + row * scale, len * scale, scale, c);
            }
        }
    }

    /// The picture as a PNG file.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let rgba: Vec<u8> = self
            .data
            .chunks(3)
            .flat_map(|c| c.iter().copied().chain([255]))
            .collect();
        window::png::encode(self.w as u32, self.h as u32, &rgba)
    }
}

fn colour(cover: Cover) -> Rgb {
    match cover {
        Cover::Sea => [58, 92, 150],
        Cover::Lake => [66, 112, 172],
        Cover::River => [74, 124, 190],
        Cover::Marsh => [112, 142, 124],
        Cover::Sand => [226, 212, 164],
        Cover::Meadow => [152, 182, 112],
        Cover::Field => [208, 192, 116],
        Cover::Forest => [72, 116, 72],
        Cover::Heath => [164, 152, 112],
        Cover::Rock => [150, 150, 150],
        Cover::Snow => [236, 240, 246],
        Cover::Road => [96, 62, 40],
        Cover::Lane => [132, 98, 62],
        Cover::Yard => [196, 176, 156],
        Cover::Orchard => [122, 172, 92],
        Cover::Vineyard => [166, 152, 72],
    }
}

/// A site's sign on a map: a letter on a coloured square.
fn sign(place: Place) -> (char, Rgb, i32) {
    match place {
        Place::City => ('C', [200, 30, 30], 3),
        Place::Town => ('T', [200, 30, 30], 2),
        Place::Village => ('V', [230, 120, 30], 2),
        Place::Hamlet => ('H', [230, 160, 60], 1),
        Place::Farm => ('F', [250, 230, 140], 1),
        Place::Orchard => ('O', [150, 220, 110], 1),
        Place::Vineyard => ('Y', [200, 200, 60], 1),
        Place::Monastery => ('M', [150, 60, 200], 2),
        Place::Castle => ('K', [40, 40, 40], 2),
        Place::Watermill => ('W', [60, 160, 230], 1),
        Place::Windmill => ('N', [240, 240, 240], 1),
        Place::Bridge => ('B', [120, 120, 120], 1),
        Place::Ford => ('D', [140, 190, 220], 1),
        Place::Shrine => ('S', [250, 250, 250], 1),
        Place::Gallows => ('G', [20, 20, 20], 1),
        Place::Hermitage => ('E', [190, 140, 230], 1),
        Place::Quarry => ('Q', [170, 170, 170], 1),
        Place::Lighthouse => ('L', [255, 200, 60], 1),
        Place::Aqueduct => ('A', [150, 130, 110], 1),
        Place::StoneCircle => ('X', [130, 140, 120], 1),
        Place::Catacomb => ('U', [90, 80, 110], 1),
        Place::Ruin => ('R', [110, 90, 80], 1),
    }
}

fn mark(c: &mut Canvas, x: i32, y: i32, place: Place) {
    let (letter, fill, scale) = sign(place);
    let (w, h) = (
        window::font::W as i32 * scale + 4,
        window::font::H as i32 * scale + 4,
    );
    c.rect(x - w / 2 - 1, y - h / 2 - 1, w + 2, h + 2, [0, 0, 0]);
    c.rect(x - w / 2, y - h / 2, w, h, fill);
    let ink = if u32::from(fill[0]) + u32::from(fill[1]) + u32::from(fill[2]) > 380 {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    };
    c.text(
        x - w / 2 + 2,
        y - h / 2 + 2,
        scale,
        &letter.to_string(),
        ink,
    );
}

/// The land from `min`, `px` dots square of `scale` metres each, shaded
/// by its relief, with contours every `contour` metres when given.
fn ground(
    land: &Land,
    min: Vec2,
    px: usize,
    scale: f32,
    exact: bool,
    contour: Option<f32>,
) -> Canvas {
    let mut c = Canvas::new(px, px, [0, 0, 0]);
    let at = |x: usize, y: usize| min + (Vec2::new(x as f32, y as f32) + 0.5) * scale;
    let samples: Vec<Sample> = (0..px * px)
        .map(|k| {
            let p = at(k % px, k / px);
            let mut s = land.sample(p, None);
            if exact {
                s.h = land.height(p.x, p.y);
            }
            s
        })
        .collect();
    let h = |x: usize, y: usize| {
        samples
            .get(y.min(px - 1) * px + x.min(px - 1))
            .map_or(0.0, |s| s.h)
    };
    for y in 0..px {
        for x in 0..px {
            let Some(s) = samples.get(y * px + x) else {
                continue;
            };
            let p = at(x, y);
            let slope = Vec2::new(
                h(x + 1, y) - h(x.saturating_sub(1), y),
                h(x, y + 1) - h(x, y.saturating_sub(1)),
            ) / (2.0 * scale);
            let cover = cover::of(land, &land.works(tile_of(p)), p, s, slope.length());
            // Lit from the north-west; higher ground a little paler.
            let lit = if cover.wet() {
                1.0
            } else {
                (0.92 - 1.6 * (slope.x + slope.y) + s.h * 0.0012).clamp(0.45, 1.35)
            };
            let mut rgb = colour(cover).map(|v| (f32::from(v) * lit).min(255.0) as u8);
            if let Some(step) = contour
                && !cover.wet()
                && ((s.h / step).floor() != (h(x + 1, y) / step).floor()
                    || (s.h / step).floor() != (h(x, y + 1) / step).floor())
            {
                rgb = rgb.map(|v| (f32::from(v) * 0.72) as u8);
            }
            c.set(x as i32, y as i32, rgb);
        }
    }
    c
}

fn legend(c: &mut Canvas, x: i32, y: i32) {
    let (mut cx, mut cy) = (x, y);
    for &place in Place::ALL {
        mark(c, cx + 8, cy + 8, place);
        c.text(cx + 22, cy + 3, 2, place.name(), [0, 0, 0]);
        cx += 150;
        if cx + 150 > c.w as i32 {
            cx = x;
            cy += 24;
        }
    }
}

/// A region: three tiles by three round `tile`, 8 m a dot.
fn region(land: &Land, tile: Tile) -> Canvas {
    let scale = 8.0;
    let min = tile_min((tile.0 - 1, tile.1 - 1));
    let px = (3.0 * TILE / scale) as usize;
    let map = ground(land, min, px, scale, false, None);
    let mut c = Canvas::new(px, px + 96, [255, 255, 255]);
    c.data.iter_mut().zip(&map.data).for_each(|(d, s)| *d = *s);
    let dot = |p: Vec2| (p - min) / scale;
    for dj in -1..=1 {
        for di in -1..=1 {
            let t = (tile.0 + di, tile.1 + dj);
            // Brooks are narrower than a dot: every river is drawn over the ground.
            for r in &land.waters(t).reaches {
                if !r.lake && r.wa > SEA && tile_of((r.a + r.b) * 0.5) == t {
                    c.line(
                        dot(r.a),
                        dot(r.b),
                        if r.flow >= 12.0 { 3 } else { 1 },
                        [74, 124, 190],
                    );
                }
            }
        }
    }
    let works = land.works(tile);
    for r in works.roads() {
        let (ink, thick) = if r.lane {
            ([132, 98, 62], 1)
        } else {
            ([70, 40, 24], 2)
        };
        for (a, b) in r.pts.iter().zip(r.pts.iter().skip(1)) {
            c.line(dot(*a), dot(*b), thick, ink);
        }
    }
    for s in &works.sites {
        let d = dot(s.at);
        mark(&mut c, d.x as i32, d.y as i32, s.place);
    }
    // A kilometre.
    c.rect(20, px as i32 - 24, (1000.0 / scale) as i32, 5, [0, 0, 0]);
    c.text(20, px as i32 - 46, 2, "1 KM", [0, 0, 0]);
    c.rect(0, px as i32, px as i32, 96, [255, 255, 255]);
    legend(&mut c, 8, px as i32 + 8);
    c
}

/// A town and the land round it: 1280 m square, 1.6 m a dot, a contour every 2 m.
fn close(land: &Land, town: &Site) -> Canvas {
    let scale = 1.6;
    let px = 800usize;
    let min = town.at - Vec2::splat(px as f32 * scale * 0.5);
    let mut c = ground(land, min, px, scale, true, Some(2.0));
    let dot = |p: Vec2| (p - min) / scale;
    for s in &land.works(tile_of(town.at)).sites {
        let d = dot(s.at);
        if s.round {
            let n = 96;
            for k in 0..n {
                let ring = |k: i32| {
                    dot(s.at
                        + Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU) * s.half.x)
                };
                c.line(ring(k), ring(k + 1), 1, [200, 30, 30]);
            }
        } else {
            let (o, x, z) = s.frame();
            let corners = [
                o,
                o + x * s.half.x * 2.0,
                o + x * s.half.x * 2.0 + z * s.half.y * 2.0,
                o + z * s.half.y * 2.0,
            ];
            for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
                c.line(dot(*a), dot(*b), 1, [20, 20, 20]);
            }
        }
        mark(&mut c, d.x as i32, d.y as i32, s.place);
    }
    c.rect(20, px as i32 - 24, (100.0 / scale) as i32, 4, [0, 0, 0]);
    c.text(20, px as i32 - 46, 2, "100 M  CONTOURS 2 M", [0, 0, 0]);
    c
}

/// A road's profile: the unbuilt ground under it (grey), the road
/// (brown), water (blue), heights ten times as tall as lengths.
fn profile(land: &Land, road: &Road) -> Canvas {
    let (w, h) = (1200usize, 360usize);
    let mut c = Canvas::new(w, h, [255, 255, 255]);
    let total = road.length().max(1.0);
    let ground: Vec<f32> = road.pts.iter().map(|&p| land.ground0(p).0).collect();
    let lo = ground
        .iter()
        .chain(&road.level)
        .copied()
        .fold(f32::INFINITY, f32::min)
        - 2.0;
    let x_scale = (w as f32 - 40.0) / total;
    let y_scale = x_scale * 10.0;
    let dot = |s: f32, y: f32| Vec2::new(20.0 + s * x_scale, h as f32 - 30.0 - (y - lo) * y_scale);
    let mut run = 0.0;
    let mut before: Option<(f32, f32, f32)> = None;
    let mut steepest = 0.0f32;
    for ((&g, &l), d) in ground
        .iter()
        .zip(&road.level)
        .zip(std::iter::once(0.0).chain(road.spans()))
    {
        run += d;
        if let Some((s0, g0, l0)) = before {
            c.line(dot(s0, g0), dot(run, g), 1, [150, 150, 150]);
            c.line(dot(s0, l0), dot(run, l), 2, [120, 70, 30]);
            if d > 0.0 {
                steepest = steepest.max((l - l0).abs() / d);
            }
        }
        before = Some((run, g, l));
    }
    let runs: Vec<f32> = std::iter::once(0.0)
        .chain(road.spans())
        .scan(0.0, |s, d| {
            *s += d;
            Some(*s)
        })
        .collect();
    for x in &road.crossings {
        if let (Some(&a), Some(&b)) = (runs.get(x.from), runs.get(x.to)) {
            c.line(dot(a, x.level), dot(b, x.level), 3, [74, 124, 190]);
        }
    }
    for s in &road.sites {
        let Some((k, _)) = road
            .pts
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.distance(s.at).total_cmp(&b.1.distance(s.at)))
        else {
            continue;
        };
        if let (Some(&run), Some(&l)) = (runs.get(k), road.level.get(k)) {
            let d = dot(run, l);
            mark(&mut c, d.x as i32, d.y as i32 - 14, s.place);
        }
    }
    let note = format!(
        "ROAD {:.0} M  STEEPEST {:.1} %  HEIGHTS X10  WALK {:.0} MIN  RUN {:.0} MIN",
        total,
        steepest * 100.0,
        total / 3.6 / 60.0,
        total / 7.0 / 60.0
    );
    c.text(20, 8, 2, &note, [0, 0, 0]);
    c
}

#[test]
fn maps() -> Result<(), String> {
    let Ok(dir) = std::env::var("LAND_MAPS") else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let write =
        |name: &str, bytes: &[u8]| assert!(std::fs::write(dir.join(name), bytes).is_ok(), "{name}");
    let mut tables = String::new();

    for seed in [1u32, 2, 3] {
        let land = Land::new(seed);
        // The city nearest the middle, else the town.
        let tiles = || (-3..=3).flat_map(|j| (-3..=3).map(move |i| (i, j)));
        let towns: Vec<(Tile, Site)> = tiles().filter_map(|t| Some((t, land.town(t)?))).collect();
        let pick = towns
            .iter()
            .filter(|(t, _)| !land.roads_about(*t, 0).is_empty())
            .min_by_key(|(t, s)| (s.place != Place::City, t.0.abs() + t.1.abs()));
        let Some(&(tile, town)) = pick else { continue };
        let t0 = std::time::Instant::now();
        write(
            &format!("seed{seed}-region.png"),
            &region(&land, tile).png()?,
        );
        write(&format!("seed{seed}-town.png"), &close(&land, &town).png()?);
        if let Some(road) = land
            .roads_about(tile, 0)
            .into_iter()
            .max_by_key(|r| r.pts.len())
        {
            write(
                &format!("seed{seed}-road.png"),
                &profile(&land, &road).png()?,
            );
        }
        let _ = writeln!(
            tables,
            "- seed {seed}: the maps are round the {} of tile {tile:?} at x {:.0}, z {:.0} (drawn in {:.1} s)",
            town.place.name(),
            town.at.x,
            town.at.y,
            t0.elapsed().as_secs_f32()
        );
    }

    let mut all = Counts::default();
    let seeds = 10u32;
    for seed in 1..=seeds {
        count(&Land::new(seed), -2..=1, &mut all);
    }
    tables.push_str(&all.report(seeds));
    write("tables.md", tables.as_bytes());
    eprintln!("{tables}");
    Ok(())
}

/// `LAND_COSTS=1 cargo test -p cathedra land::maps::costs -- --nocapture`
/// prints what a height, a cell and a new tile cost on this machine
/// (the numbers quoted come from the quiet one).
#[test]
fn costs_are_measured() {
    if std::env::var("LAND_COSTS").is_ok() {
        eprintln!("{}", costs());
    }
}

/// What a height, a cell and a new tile cost, measured here.
fn costs() -> String {
    // Round the first town of a world: land, with roads and pads in it.
    let tiles = || (-3..=3).flat_map(|j| (-3..=3).map(move |i| (i, j)));
    let Some((tile, town)) = tiles().find_map(|t| Some((t, Land::new(7).town(t)?))) else {
        return String::new();
    };
    let land = Land::new(7);
    let t0 = std::time::Instant::now();
    let _ = land.sites(tile);
    let _ = land.works(tile);
    let first = t0.elapsed();
    let t0 = std::time::Instant::now();
    let _ = land.works((tile.0 + 1, tile.1));
    let next = t0.elapsed();
    let n = 200_000;
    let spot = |k: i32| {
        town.at - Vec2::splat(700.0) + Vec2::new((k % 500) as f32 * 2.8, (k / 500) as f32 * 3.5)
    };
    let t0 = std::time::Instant::now();
    let mut sum = 0.0;
    for k in 0..n {
        let p = spot(k);
        sum += land.height(p.x, p.y);
    }
    let height = t0.elapsed();
    let t0 = std::time::Instant::now();
    for k in 0..n {
        sum += land.sample(spot(k), None).h;
    }
    let smooth = t0.elapsed();
    let t0 = std::time::Instant::now();
    let mut tris = 0;
    let cell = (town.at / CELL).floor();
    for k in 0..64 {
        let m = land.mesh(cell.x as i32 + k % 8 - 4, cell.y as i32 + k / 8 - 4);
        tris += m.ground.indices.len() / 3 + m.water.indices.len() / 3;
    }
    let mesh = t0.elapsed();
    format!(
        "\n## Cost (one thread, this machine; optimised test build)\n\n\
         - `Land::height` (the mesh's own surface): {:.2} us a query; `Land::sample` (the smooth ground): {:.2} us (check {sum:.0})\n\
         - a 64 m cell's mesh: {:.2} ms ({} triangles a cell on average)\n\
         - the first question in a new world (its tile and the eight round it: water, towns, roads, sites, lanes): {:.0} ms; in the tile beside it: {:.0} ms\n",
        height.as_secs_f64() * 1e6 / n as f64,
        smooth.as_secs_f64() * 1e6 / n as f64,
        mesh.as_secs_f64() * 1e3 / 64.0,
        tris / 64,
        first.as_secs_f64() * 1e3,
        next.as_secs_f64() * 1e3,
    )
}
