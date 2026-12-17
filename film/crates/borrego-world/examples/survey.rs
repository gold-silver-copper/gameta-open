//! Writes maps of a world as PNG images, so the desert can be checked without
//! the game:
//!
//! ```sh
//! cargo run --release -p borrego-world --example survey -- --seed 7 --bake world-7.bin --out survey
//! ```
//!
//! `height.png`, `moisture.png`, `materials.png` and `plants.png` show the
//! whole map, one pixel per bake cell. Each `detail-*.png` shows a patch of
//! the full-detail ground at one metre a pixel, shaded by its normals and
//! coloured by what lies there, at a spot named on the command line as
//! `--spot name,x,z` (any number of them) or, by default, the spots that seed
//! 7's desert was checked at. `--time` also times single `height`, `normal`
//! and `ground` calls. The town is founded near the lookout (or `--town x,z`)
//! and `town.png` maps it at a metre a pixel, its buildings dark and its
//! street furniture red.

use borrego_world::{BAKE_SIZE, CELL, Form, Prop, WORLD_SIZE, World};
use glam::{Vec2, Vec3};
use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Seed 7's desert: lookout, dry lake, wash, dunes, badlands, palm oasis.
const SPOTS: [(&str, f32, f32); 6] = [
    ("lookout", 20_775.0, 1_875.0),
    ("dry-lake", 23_000.0, 300.0),
    ("wash", 15_872.0, -2_560.0),
    ("dunes", 10_000.0, 6_200.0),
    ("badlands", 13_000.0, 2_300.0),
    ("oasis", 11_600.0, 9_020.0),
];
/// A detail patch's edge, metres and pixels.
const PATCH: usize = 512;

struct Image {
    width: usize,
    pixels: Vec<u8>,
}

impl Image {
    fn new(width: usize) -> Self {
        Self {
            width,
            pixels: vec![0; width * width * 3],
        }
    }

    /// Sets a pixel from a linear colour.
    fn put(&mut self, x: usize, y: usize, linear: Vec3) {
        let at = (y * self.width + x) * 3;
        if let Some(pixel) = self.pixels.get_mut(at..at + 3) {
            for (byte, c) in pixel.iter_mut().zip(linear.to_array()) {
                let c = c.clamp(0.0, 1.0);
                let srgb = if c <= 0.003_130_8 {
                    12.92 * c
                } else {
                    1.055 * c.powf(1.0 / 2.4) - 0.055
                };
                *byte = (srgb * 255.0).round() as u8;
            }
        }
    }

    fn save(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let side = u32::try_from(self.width)?;
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), side, side);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.pixels)?;
        println!("wrote {}", path.display());
        Ok(())
    }
}

/// Light from the north-west and above, as maps are shaded.
fn shade(normal: Vec3) -> f32 {
    let sun = Vec3::new(-1.0, 1.4, -1.0).normalize();
    0.25 + 0.75 * normal.dot(sun).max(0.0)
}

const SEA: Vec3 = Vec3::new(0.02, 0.06, 0.16);
const LAKE: Vec3 = Vec3::new(0.03, 0.12, 0.25);

/// Height as a colour: green lowlands through brown hills to grey and white
/// peaks.
fn hypsometric(h: f32) -> Vec3 {
    let stops = [
        (0.0, Vec3::new(0.08, 0.18, 0.06)),
        (300.0, Vec3::new(0.25, 0.30, 0.10)),
        (800.0, Vec3::new(0.40, 0.28, 0.14)),
        (1_400.0, Vec3::new(0.35, 0.33, 0.32)),
        (2_200.0, Vec3::new(0.9, 0.9, 0.92)),
    ];
    let mut colour = Vec3::new(0.08, 0.18, 0.06);
    for pair in stops.windows(2) {
        if let [(h0, c0), (h1, c1)] = pair
            && h >= *h0
        {
            colour = c0.lerp(*c1, ((h - h0) / (h1 - h0)).min(1.0));
        }
    }
    colour
}

/// A false colour per plant form, so stands can be told apart.
fn form_colour(form: Form) -> Vec3 {
    match form {
        Form::Evergreen => Vec3::new(0.02, 0.20, 0.03),
        Form::Beech => Vec3::new(0.10, 0.35, 0.05),
        Form::Pine => Vec3::new(0.05, 0.25, 0.15),
        Form::Spruce => Vec3::new(0.01, 0.10, 0.08),
        Form::Cypress => Vec3::new(0.15, 0.25, 0.02),
        Form::Palm => Vec3::new(1.0, 0.0, 0.8),
        Form::SmokeTree => Vec3::new(0.0, 0.8, 1.0),
        Form::PaloVerde => Vec3::new(0.3, 1.0, 0.3),
        Form::Ocotillo => Vec3::new(1.0, 0.3, 0.0),
        Form::Cholla => Vec3::new(1.0, 1.0, 0.0),
        Form::Shrub => Vec3::new(0.25, 0.30, 0.10),
        Form::Bursage => Vec3::new(0.6, 0.65, 0.5),
        Form::Grass => Vec3::new(0.85, 0.8, 0.5),
        Form::Barrel => Vec3::new(0.9, 0.2, 0.2),
        Form::Creosote => Vec3::new(0.45, 0.50, 0.15),
    }
}

/// The centre of bake cell `(x, z)`.
fn centre(x: usize, z: usize) -> Vec2 {
    (Vec2::new(x as f32, z as f32) + 0.5) * CELL - WORLD_SIZE * 0.5
}

fn overview(world: &World, out: &Path) -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    let n = BAKE_SIZE;
    let mut images = [(); 4].map(|_| Image::new(n));
    let [height, moisture, materials, plants] = &mut images;
    for z in 0..n {
        for x in 0..n {
            let p = centre(x, z);
            let light = shade(world.normal_at(p.x, p.y, CELL));
            let ground = world.height(p.x, p.y);
            let water = world.water(p.x, p.y).filter(|w| *w > ground);
            let wet = |dry: Vec3| match water {
                Some(_) if ground < 0.0 => SEA,
                Some(_) => LAKE,
                None => dry,
            };
            height.put(x, z, wet(hypsometric(ground) * light));
            let m = world.moisture(p.x, p.y);
            let rain = Vec3::new(0.55, 0.40, 0.20).lerp(Vec3::new(0.05, 0.35, 0.10), m);
            moisture.put(x, z, wet(rain * (0.5 + 0.5 * light)));
            let on = world.ground(p.x, p.y);
            materials.put(x, z, wet(on.surface.colour * light * 1.6));
            let stand = world
                .plants_near(p, CELL * 0.5)
                .map(|plant| form_colour(plant.form))
                .next()
                .unwrap_or(Vec3::splat(0.35 * light));
            plants.put(x, z, wet(stand));
        }
    }
    for (image, name) in images
        .iter()
        .zip(["height", "moisture", "materials", "plants"])
    {
        image.save(&out.join(format!("{name}.png")))?;
    }
    println!("overview maps in {:.1} s", started.elapsed().as_secs_f32());
    Ok(())
}

/// A patch of the full-detail ground around `(cx, cz)`, one metre a pixel,
/// with its plants as dots.
fn detail(world: &World, name: &str, cx: f32, cz: f32, out: &Path) -> Result<(), Box<dyn Error>> {
    let mut image = Image::new(PATCH);
    let corner = Vec2::new(cx, cz) - PATCH as f32 * 0.5;
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for y in 0..PATCH {
        for x in 0..PATCH {
            let p = corner + Vec2::new(x as f32, y as f32);
            let ground = world.height(p.x, p.y);
            low = low.min(ground);
            high = high.max(ground);
            let colour = match world.water(p.x, p.y) {
                Some(w) if w > ground => LAKE,
                _ => world.ground(p.x, p.y).surface.colour * 1.6,
            };
            // A low sun, so relief a few metres high shows.
            let sun = Vec3::new(-1.0, 0.8, -0.4).normalize();
            let light = 0.1 + 0.9 * world.normal(p.x, p.y).dot(sun).max(0.0);
            image.put(x, y, colour * light * 1.3);
        }
    }
    let middle = Vec2::new(cx, cz);
    for plant in world.plants_near(middle, PATCH as f32 * 0.7) {
        let at = Vec2::new(plant.at.x, plant.at.z) - corner;
        let r = plant.crown.max(1.0) as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                let (px, py) = (at.x as i32 + dx, at.y as i32 + dy);
                if dx * dx + dy * dy <= r * r
                    && let (Ok(px), Ok(py)) = (usize::try_from(px), usize::try_from(py))
                    && px < PATCH
                    && py < PATCH
                {
                    image.put(px, py, form_colour(plant.form));
                }
            }
        }
    }
    image.save(&out.join(format!("detail-{name}.png")))?;
    println!("  {name}: ground from {low:.1} to {high:.1} m");
    Ok(())
}

/// The town and the land round it, a metre a pixel: ground as `detail` draws
/// it, every solid of every building dark, props red, power poles yellow.
fn town_map(world: &World, out: &Path) -> Result<(), Box<dyn Error>> {
    let Some(town) = world.town() else {
        println!("no town");
        return Ok(());
    };
    let size = 1_800;
    let mut image = Image::new(size);
    let corner = town.centre() - size as f32 * 0.5;
    let sun = Vec3::new(-1.0, 0.8, -0.4).normalize();
    for y in 0..size {
        for x in 0..size {
            let p = corner + Vec2::new(x as f32, y as f32);
            let ground = world.height(p.x, p.y);
            let colour = match world.water(p.x, p.y) {
                Some(w) if w > ground => LAKE,
                _ => world.ground(p.x, p.y).surface.colour * 1.6,
            };
            let light = 0.1 + 0.9 * world.normal(p.x, p.y).dot(sun).max(0.0);
            image.put(x, y, colour * light * 1.3);
        }
    }
    let mut dot = |at: Vec2, r: i32, colour: Vec3| {
        let at = at - corner;
        for dy in -r..=r {
            for dx in -r..=r {
                if let (Ok(px), Ok(py)) = (
                    usize::try_from(at.x as i32 + dx),
                    usize::try_from(at.y as i32 + dy),
                ) && px < size
                    && py < size
                {
                    image.put(px, py, colour);
                }
            }
        }
    };
    for b in town.buildings() {
        for block in &b.blocks {
            let c = Vec2::new(block.centre.x, block.centre.z);
            let (r, f) = (block.right, block.right.perp());
            let (w, d) = (block.half.x as i32, block.half.z as i32);
            for i in -w..=w {
                for j in -d..=d {
                    dot(c + r * i as f32 + f * j as f32, 0, Vec3::splat(0.05));
                }
            }
        }
    }
    for prop in town.props() {
        match prop {
            Prop::Fence { posts, .. } => posts
                .iter()
                .for_each(|p| dot(Vec2::new(p.x, p.z), 0, Vec3::new(0.8, 0.0, 0.0))),
            Prop::Wall { joints, .. } => joints
                .iter()
                .for_each(|p| dot(Vec2::new(p.x, p.z), 0, Vec3::new(0.6, 0.3, 0.3))),
            Prop::Pole { at, .. } => dot(Vec2::new(at.x, at.z), 1, Vec3::new(1.0, 1.0, 0.0)),
            Prop::Sign { at, .. }
            | Prop::Mailbox { at, .. }
            | Prop::Barrel { at }
            | Prop::Barrier { at, .. } => dot(Vec2::new(at.x, at.z), 0, Vec3::new(1.0, 0.1, 0.1)),
        }
    }
    for plant in world.plants_near(town.centre(), size as f32 * 0.7) {
        dot(
            Vec2::new(plant.at.x, plant.at.z),
            1,
            form_colour(plant.form),
        );
    }
    for gate in town.run() {
        dot(*gate, 3, Vec3::new(0.0, 0.4, 1.0));
    }
    image.save(&out.join("town.png"))?;
    // A power pole standing by a fence, to aim a crash at.
    let poles = town.props().iter().filter_map(|p| match p {
        Prop::Pole { at, .. } => Some(*at),
        _ => None,
    });
    let by_fence = poles.into_iter().find(|pole| {
        town.props().iter().any(|p| match p {
            Prop::Fence { posts, .. } => posts.iter().any(|q| q.distance(*pole) < 3.0),
            _ => false,
        })
    });
    // The fence of each kind nearest the circle, and the wall.
    for want in [
        borrego_world::Fence::Chain,
        borrego_world::Fence::Wood,
        borrego_world::Fence::Wire,
    ] {
        let nearest = town
            .props()
            .iter()
            .filter_map(|p| match p {
                Prop::Fence { kind, posts, .. } if *kind == want => Some(posts),
                _ => None,
            })
            .min_by(|a, b| {
                let d = |p: &&Vec<Vec3>| {
                    p.first()
                        .map_or(f32::MAX, |q| Vec2::new(q.x, q.z).distance(town.centre()))
                };
                d(a).total_cmp(&d(b))
            });
        if let Some(posts) = nearest
            && let (Some(a), Some(b)) = (posts.first(), posts.last())
        {
            println!(
                "  {want:?} fence from ({:.1}, {:.1}) to ({:.1}, {:.1})",
                a.x, a.z, b.x, b.z
            );
        }
    }
    if let Some(p) = by_fence {
        println!("  a pole by a fence at ({:.1}, {:.1})", p.x, p.z);
        for prop in town.props() {
            if let Prop::Fence { kind, posts, .. } = prop
                && posts.iter().any(|q| q.distance(p) < 3.0)
                && let (Some(a), Some(b)) = (posts.first(), posts.last())
            {
                println!(
                    "    {kind:?} fence from ({:.1}, {:.1}) to ({:.1}, {:.1})",
                    a.x, a.z, b.x, b.z
                );
            }
        }
    }
    println!(
        "  town at {} along {}: {} buildings, {} props, {} wires",
        town.centre(),
        town.along(),
        town.buildings().len(),
        town.props().len(),
        town.spans().len()
    );
    Ok(())
}

/// How long one `height`, `normal` and `ground` call takes, on one thread,
/// over the desert east of the main range.
fn timing(world: &World) {
    let points: Vec<Vec2> = (0..1_000_000u32)
        .map(|i| {
            let (a, b) = ((i % 1000) as f32, (i / 1000) as f32);
            Vec2::new(12_000.0 + a * 2.003, 1_000.0 + b * 1.997)
        })
        .collect();
    let time = |name: &str, f: &dyn Fn(Vec2) -> f32| {
        let started = Instant::now();
        let sum: f32 = points.iter().map(|p| f(*p)).sum();
        let each = started.elapsed().as_secs_f64() * 1e9 / points.len() as f64;
        println!("{name}: {each:.0} ns a call (checksum {sum:.0})");
    };
    time("height", &|p| world.height(p.x, p.y));
    if let Some(town) = world.town() {
        let c = town.centre();
        let points: Vec<Vec2> = (0..1_000_000u32)
            .map(|i| {
                c + Vec2::new(
                    (i % 1000) as f32 * 1.3 - 650.0,
                    (i / 1000) as f32 * 0.9 - 450.0,
                )
            })
            .collect();
        let started = Instant::now();
        let sum: f32 = points.iter().map(|p| world.height(p.x, p.y)).sum();
        let each = started.elapsed().as_secs_f64() * 1e9 / points.len() as f64;
        println!("height in town: {each:.0} ns a call (checksum {sum:.0})");
    }
    time("normal", &|p| world.normal(p.x, p.y).y);
    time("ground", &|p| world.ground(p.x, p.y).surface.grip);
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut seed = 7;
    let mut bake: Option<PathBuf> = None;
    let mut out = PathBuf::from("survey");
    let mut spots: Vec<(String, f32, f32)> = Vec::new();
    let mut timed = false;
    let mut near = Vec2::new(SPOTS[0].1, SPOTS[0].2);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--time" {
            timed = true;
            continue;
        }
        let value = args.next().ok_or(format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--seed" => seed = value.parse()?,
            "--bake" => bake = Some(value.into()),
            "--out" => out = value.into(),
            "--town" => {
                let parts: Vec<f32> = value.split(',').map(str::parse).collect::<Result<_, _>>()?;
                let [x, z] = parts.as_slice() else {
                    return Err(format!("--town wants x,z, not {value}").into());
                };
                near = Vec2::new(*x, *z);
            }
            "--spot" => {
                let parts: Vec<&str> = value.split(',').collect();
                let [name, x, z] = parts.as_slice() else {
                    return Err(format!("--spot wants name,x,z, not {value}").into());
                };
                spots.push((name.to_string(), x.parse()?, z.parse()?));
            }
            _ => return Err(format!("unknown option {flag}").into()),
        }
    }
    if spots.is_empty() {
        spots = SPOTS.map(|(name, x, z)| (name.to_string(), x, z)).to_vec();
    }
    std::fs::create_dir_all(&out)?;
    let started = Instant::now();
    let world = match &bake {
        Some(path) => World::open(path, seed)?,
        None => World::bake(seed),
    };
    println!(
        "world {seed} ready in {:.1} s",
        started.elapsed().as_secs_f32()
    );
    let started = Instant::now();
    let world = world.with_town(near);
    println!("town founded in {:.2} s", started.elapsed().as_secs_f32());
    if timed {
        timing(&world);
    }
    town_map(&world, &out)?;
    overview(&world, &out)?;
    for (name, x, z) in &spots {
        detail(&world, name, *x, *z, &out)?;
    }
    Ok(())
}
