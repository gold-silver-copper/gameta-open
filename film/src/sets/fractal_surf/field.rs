//! The fractal world: one signed distance bound for all of space, used for
//! both the picture (its WGSL twin, `field.wgsl`, raymarched on the GPU) and
//! the body's collision here on the CPU, so what you see is what you touch.
//!
//! Space is a fractal mass. The plane is cut into regions (jittered
//! Voronoi cells in x/z, about a kilometre across); each fills space with
//! its own fractal (a Menger lattice, upright or tilted; Sierpinski
//! octahedra on a lattice; the heart of a Mandelbox, mirrored cell to cell)
//! with numbers rolled from its cell, and near a frontier two worlds thin
//! toward it and melt together by a smooth union. The mass ends under a
//! rolling roof with the sky over it.
//!
//! Where you can ride is designed in, not hoped for: a network of
//! galleries is cut through the mass everywhere, V-shaped, open to the sky:
//! a floor to hop along the bottom and walls at 54 deg to surf, and
//! galleries a third and a ninth the size cut into the mass between them,
//! so wherever you stand a floor and a surf line are within half a gallery
//! spacing. Every gallery surface is backed by a solid shell, so a ride
//! never falls through the fractal; above and between them the fractal
//! itself stands open.
//!
//! The field is in Source units, as the body is; the game sees it in
//! metres at its edge: [`Spot`] and [`cell_of`] here, `look::at`, and the
//! march (`march.wgsl` takes the eye in metres and gives its distance in
//! metres).

use glam::{Vec2, Vec3, vec2, vec3};

/// Region cell size (u).
pub const REGION: f32 = 40_000.0;
/// How far past its own cell a world reaches, thinning (u).
pub const BAND: f32 = 3_000.0;
/// The smooth union's reach (u).
pub const MELT: f32 = 600.0;
/// How much a world grows (thins) per unit outside its own side.
const FADE_SLOPE: f32 = 0.5;
/// March and trace step factor: the fractals' distance estimates run a
/// little long and the fade grows the field, so steps are scaled down.
pub const SAFETY: f32 = 0.6;
/// A world's field never claims more than this much room (u).
pub const CAP: f32 = 3000.0;

/// The gallery levels: spacing, floor height, floor half-width (u), turn.
pub const GALLERIES: [(f32, f32, f32, f32); 3] = [
    (12_000.0, 0.0, 520.0, 0.35),
    (4_000.0, 1_500.0, 240.0, 1.13),
    (1_333.0, 2_250.0, 100.0, 0.71),
];
/// How high above each level's floor its shell backs the walls (the ride
/// band); above it the fractal stands open, cut by the gallery.
pub const RIDE: [f32; 3] = [1_000.0, 520.0, 230.0];
/// Gallery walls rise at this angle from level (a surf).
pub const WALL_DEG: f32 = 54.0;
/// The solid behind every gallery surface (u).
pub const SHELL: f32 = 160.0;
/// The roof's mean height and swell (u).
pub const ROOF: f32 = 2_900.0;
const SWELL: f32 = 650.0;
/// Bedrock: nothing falls below this (u).
pub const BEDROCK: f32 = -4_000.0;

pub const KINDS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub centre: Vec2,
    /// 0 Menger lattice, 1 Sierpinski octahedra, 2 Mandelbox halls.
    pub kind: u32,
    /// The kind's cell size (u).
    pub size: f32,
    /// Turn about y (radians).
    pub turn: f32,
    /// Tilt about the region's x axis (radians).
    pub tilt: f32,
    /// Palette phase 0..1.
    pub hue: f32,
    /// Time of day 0..1: 0 dawn, 0.25 noon, 0.5 golden, 0.75 dusk, 1 blue hour.
    pub day: f32,
}

/// Region cell (x, z)'s number `k`, 0 up to 1.
fn unit(x: i32, z: i32, k: u32) -> f32 {
    seed::unit(seed::cell(0, u64::from(k), x, z))
}

/// The centre of cell (x, z)'s region.
fn centre(x: i32, z: i32) -> Vec2 {
    vec2(
        (x as f32 + 0.2 + 0.6 * unit(x, z, 1)) * REGION,
        (z as f32 + 0.2 + 0.6 * unit(x, z, 2)) * REGION,
    )
}

/// The region of cell (x, z).
pub fn region(x: i32, z: i32) -> Region {
    let centre = centre(x, z);
    let kind = if x == 0 && z == 0 {
        0
    } else {
        (unit(x, z, 3) * KINDS as f32) as u32 % KINDS
    };
    let pick = |k: u32, v: &[f32]| {
        v.get((unit(x, z, k) * v.len() as f32) as usize % v.len().max(1))
            .copied()
            .unwrap_or(1.0)
    };
    let size = match kind {
        0 => pick(4, &[13_122.0, 19_683.0]),
        1 => pick(4, &[3_000.0, 4_500.0, 6_000.0]),
        _ => pick(4, &[5_000.0, 7_000.0]),
    };
    let tilt = if kind == 0 && unit(x, z, 5) < 0.5 {
        50f32.to_radians()
    } else {
        0.0
    };
    let home = x == 0 && z == 0;
    Region {
        centre,
        kind,
        size,
        turn: unit(x, z, 6) * std::f32::consts::TAU,
        tilt,
        // Home is a Menger lattice in jade in the afternoon, the sun across
        // its canyon: the first place shows the game at its best.
        hue: if home { 0.17 } else { unit(x, z, 7) },
        day: if home { 2.5 / 6.0 } else { unit(x, z, 8) },
    }
}

/// The nearest region to `p` (x/z).
pub fn home(p: Vec2) -> Region {
    nearest3(p)[0]
}

/// The three regions whose centres are nearest `q`, nearest first.
pub fn nearest3(q: Vec2) -> [Region; 3] {
    let cx = (q.x / REGION).floor() as i32;
    let cz = (q.y / REGION).floor() as i32;
    // Order by centre (two hashes each); roll only the three kept whole.
    let mut best = [(f32::MAX, (cx, cz)); 3];
    for dz in -1..=1 {
        for dx in -1..=1 {
            let c = (cx + dx, cz + dz);
            let d = (centre(c.0, c.1) - q).length_squared();
            if d < best[0].0 {
                best = [(d, c), best[0], best[1]];
            } else if d < best[1].0 {
                best = [best[0], (d, c), best[1]];
            } else if d < best[2].0 {
                best[2] = (d, c);
            }
        }
    }
    best.map(|(_, (x, z))| region(x, z))
}

fn octa(p: Vec3, h: f32) -> f32 {
    (p.x.abs() + p.y.abs() + p.z.abs() - h) * 0.577_350_3
}

/// Mirrored repetition into [-period/2, period/2]: every other cell is a
/// mirror image, so the field stays continuous across cell edges whatever
/// the shape inside.
fn wrap(x: f32, period: f32) -> f32 {
    let t = modulo(x + period * 0.5, 2.0 * period);
    if t < period {
        t - period * 0.5
    } else {
        period * 1.5 - t
    }
}

/// `x` mod `m` into [0, m), by floor (libm's fmod is slow).
fn modulo(x: f32, m: f32) -> f32 {
    x - m * (x / m).floor()
}

fn wrap3(p: Vec3, period: f32) -> Vec3 {
    vec3(wrap(p.x, period), wrap(p.y, period), wrap(p.z, period))
}

/// A field value and an orbit number 0..1 for the paint (and the glow,
/// above 0.9).
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub d: f32,
    pub trap: f32,
}

/// An endless Menger sponge of cell `s`: tunnels in tunnels, halls opening
/// into smaller halls. `levels` from the cell down.
fn menger_lattice(p: Vec3, s: f32, levels: u32) -> Sample {
    let q = p / (s * 0.5);
    let mut d = -1e9f32;
    let mut k = 1.0f32;
    let mut trap = 0.0;
    for i in 0..levels {
        let a = vec3(
            modulo(q.x * k, 2.0) - 1.0,
            modulo(q.y * k, 2.0) - 1.0,
            modulo(q.z * k, 2.0) - 1.0,
        );
        k *= 3.0;
        let r = (Vec3::ONE - a.abs() * 3.0).abs();
        let c = (r.x.max(r.y).min(r.y.max(r.z)).min(r.z.max(r.x)) - 1.0) / k;
        if c > d {
            d = c;
            trap = i as f32 / levels.max(1) as f32;
        }
    }
    Sample {
        d: d * s * 0.5,
        trap,
    }
}

/// Sierpinski octahedra on a lattice: every face 54.74 deg, at every scale.
fn octa_lattice(p: Vec3, h0: f32, finest: f32) -> Sample {
    let mut q = wrap3(p, 2.0 * h0);
    let mut h = h0;
    let mut i = 0.0f32;
    while h > finest * 2.0 {
        q = q.abs();
        if q.y > q.x {
            q = vec3(q.y, q.x, q.z);
        }
        if q.z > q.x {
            q = vec3(q.z, q.y, q.x);
        }
        q.x -= h * 0.5;
        h *= 0.5;
        i += 1.0;
    }
    Sample {
        d: octa(q, h),
        trap: (i * 0.13).fract(),
    }
}

/// The heart of a scale-2 Mandelbox, mirrored cell to cell: halls walled by
/// pierced slabs.
fn mandelbox_halls(p: Vec3, cell: f32) -> Sample {
    let unit = cell / 8.0;
    let c = wrap3(p, cell) / unit;
    let mut z = c;
    let mut dr = 1.0f32;
    let mut trap = 1e9f32;
    for _ in 0..9 {
        z = z.clamp(Vec3::splat(-1.0), Vec3::splat(1.0)) * 2.0 - z;
        let r2 = z.length_squared();
        if r2 < 0.25 {
            z *= 4.0;
            dr *= 4.0;
        } else if r2 < 1.0 {
            z /= r2;
            dr /= r2;
        }
        trap = trap.min(r2);
        z = z * 2.0 + c;
        dr = dr * 2.0 + 1.0;
    }
    Sample {
        d: (z.length() / dr.abs()) * unit * 0.45,
        trap: (trap.sqrt() * 0.6).fract(),
    }
}

/// A spire's smallest piece, in cells of the asked resolution: coarser
/// than the lattices, so from afar a spire is solid pieces, not a haze of
/// specks a ray threads through.
const SPIRE_PIECE: f32 = 6.0;

/// Each region's one huge form: a Sierpinski octahedron stood on its
/// vertex at the region's centre, its lower half in the mass, rising far
/// over the roof. Every face is 54.74 deg: a surf kilometres long.
pub fn spire_size(r: &Region) -> f32 {
    SPIRE_LOW + SPIRE_SPAN * (r.hue * 13.0).fract()
}

/// The spires' sizes: from SPIRE_LOW to SPIRE_LOW + SPIRE_SPAN (u, half
/// the height).
const SPIRE_LOW: f32 = 10_000.0;
const SPIRE_SPAN: f32 = 5_000.0;
/// Nothing stands higher than this (u): the tallest spire, and a margin.
pub const TOP: f32 = SPIRE_LOW + SPIRE_SPAN + 500.0;
/// The roof's lowest height: a gallery's air ends no lower than this.
pub const ROOF_LOW: f32 = ROOF - SWELL;

/// The field's numbers for field.wgsl, which reads them from here (one
/// source for the picture and the collision); `table` is the side of the
/// region table the renderer fills.
pub fn wgsl_consts(table: i32) -> String {
    let f = |name: &str, v: f32| format!("const {name}: f32 = {v:?};\n");
    let (rs, rc) = RAMP.to_radians().sin_cos();
    let mut s = String::from("// Made by field.rs (wgsl_consts): edit the numbers there.\n");
    for (name, v) in [
        ("U2M", crate::sets::fractal_surf::body::U2M),
        ("REGION", REGION),
        ("SPIRE_REACH", SPIRE_REACH),
        ("SHORTCUT", SHORTCUT),
        ("BAND", BAND),
        ("MELT", MELT),
        ("FADE_SLOPE", FADE_SLOPE),
        ("CAP", CAP),
        ("WALL_DEG", WALL_DEG),
        ("SHELL", SHELL),
        ("ROOF", ROOF),
        ("SWELL", SWELL),
        ("BEDROCK", BEDROCK),
        ("ROOF_LOW", ROOF_LOW),
        ("TOP", TOP),
        ("SPIRE_LOW", SPIRE_LOW),
        ("SPIRE_SPAN", SPIRE_SPAN),
        ("SPIRE_PIECE", SPIRE_PIECE),
        ("POOL", POOL),
        ("RAMP_SIN", rs),
        ("RAMP_COS", rc),
        ("HOP_SIN", HOP_RAMP.to_radians().sin()),
        ("HOP_COS", HOP_RAMP.to_radians().cos()),
        ("HOP_DEPTH", HOP_DEPTH),
        ("RAMP_WIDE", RAMP_WIDE),
        ("PAD", PAD),
        ("SKIN_DEPTH", SKIN_DEPTH),
        ("FLOOR_SKIN_DEPTH", FLOOR_SKIN_DEPTH),
    ] {
        s.push_str(&f(name, v));
    }
    s.push_str(&format!(
        "const TABLE: i32 = {table};\nconst ENTRIES: u32 = {}u;\n",
        table * table * 2
    ));
    // The galleries: spacing, floor, half width, turn; and each one's ride.
    let rows: Vec<String> = GALLERIES
        .iter()
        .zip(RIDE)
        .map(|(&(a, b, c, d), ride)| {
            format!("vec4<f32>({a:?}, {b:?}, {c:?}, {d:?}), vec4<f32>({ride:?}, 0.0, 0.0, 0.0)")
        })
        .collect();
    s.push_str(&format!(
        "var<private> GAL: array<vec4<f32>, {}> = array<vec4<f32>, {}>({});\n",
        rows.len() * 2,
        rows.len() * 2,
        rows.join(", ")
    ));
    s
}

fn spire(r: &Region, p: Vec3, finest: f32) -> Sample {
    let local = p - vec3(r.centre.x, 0.0, r.centre.y);
    let mut h = spire_size(r);
    // Far off, the double cone round every turn bounds it.
    let around = (local.y.abs() + Vec2::new(local.x, local.z).length() - h)
        * std::f32::consts::FRAC_1_SQRT_2;
    if around > h * 0.5 {
        return Sample {
            d: around,
            trap: 0.0,
        };
    }
    let (s, c) = r.turn.sin_cos();
    let mut q = vec3(
        c * local.x + s * local.z,
        local.y,
        -s * local.x + c * local.z,
    );
    // Far off, the whole octahedron bounds it.
    let whole = octa(q, h);
    if whole > h * 0.5 {
        return Sample {
            d: whole,
            trap: 0.0,
        };
    }
    let mut i = 0.0f32;
    while h > finest * SPIRE_PIECE {
        q = q.abs();
        if q.y > q.x {
            q = vec3(q.y, q.x, q.z);
        }
        if q.z > q.x {
            q = vec3(q.z, q.y, q.x);
        }
        q.x -= h * 0.5;
        h *= 0.5;
        i += 1.0;
    }
    // Never under the cone: what calls this skips a spire by its cone.
    Sample {
        d: octa(q, h).max(around),
        trap: (i * 0.17).fract(),
    }
}

/// The spires round `p`, bounded from below.
pub fn spires_bound(p: Vec3) -> f32 {
    let (cells, mut d) = spire_cells(p);
    for (x, z) in cells {
        d = d.min(cone(&spire_of(x, z), p));
    }
    d
}

/// The spires at `p`: every spire that can reach it, not only the nearest
/// regions' (a spire reaches into its neighbours' cells). All nine cells
/// round it, so the field stays continuous; a spire is only asked where its
/// cone comes nearer than the best so far.
fn spires(p: Vec3, finest: f32) -> Sample {
    let (cx, cz) = ((p.x / REGION).floor() as i32, (p.z / REGION).floor() as i32);
    let mut best = Sample {
        d: f32::MAX,
        trap: 0.0,
    };
    for (x, z) in (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (cx + dx, cz + dz))) {
        if cone(&spire_of(x, z), p) < best.d {
            let t = spire(&region(x, z), p, finest);
            if t.d < best.d {
                best = t;
            }
        }
    }
    best
}

/// The cells whose spires can reach `p`, and a bound for all the others.
/// A spire reaches at most SPIRE_REACH into a neighbour's cell: deeper in,
/// only the cell's own counts, and the way to that reach bounds the rest.
fn spire_cells(p: Vec3) -> (impl Iterator<Item = (i32, i32)>, f32) {
    let cx = (p.x / REGION).floor() as i32;
    let cz = (p.z / REGION).floor() as i32;
    let (fx, fz) = (modulo(p.x / REGION, 1.0), modulo(p.z / REGION, 1.0));
    let inner = fx.min(1.0 - fx).min(fz.min(1.0 - fz)) * REGION - SPIRE_REACH;
    // Only where that way is long: a bound that shrinks to nothing on an
    // empty line would make rays crawl along it.
    let far = inner * std::f32::consts::FRAC_1_SQRT_2;
    let (reach, d) = if far > SHORTCUT {
        (0, far)
    } else {
        (1, f32::MAX)
    };
    (
        (-reach..=reach).flat_map(move |dz| (-reach..=reach).map(move |dx| (cx + dx, cz + dz))),
        d,
    )
}

/// A spire turned any way about y lies in the double cone |y| + r <= h:
/// the cone's distance bounds it for every turn.
fn cone(r: &Region, p: Vec3) -> f32 {
    let q = p - vec3(r.centre.x, 0.0, r.centre.y);
    (q.y.abs() + Vec2::new(q.x, q.z).length() - spire_size(r)) * std::f32::consts::FRAC_1_SQRT_2
}

/// Only what the spires' bound needs of a region: its centre and hue
/// (three hashes, not a whole region).
fn spire_of(x: i32, z: i32) -> Region {
    let centre = centre(x, z);
    let hue = if x == 0 && z == 0 {
        0.17
    } else {
        unit(x, z, 7)
    };
    Region {
        centre,
        kind: 0,
        size: 0.0,
        turn: 0.0,
        tilt: 0.0,
        hue,
        day: 0.0,
    }
}

/// How far a spire reaches past its cell: the largest (15000 u) from a
/// centre at least 0.2 of a cell in from the edge.
const SPIRE_REACH: f32 = 15_000.0 - 0.2 * REGION;
/// The neighbours' spires are bounded by the way to their reach only where
/// that is at least this long (u).
const SHORTCUT: f32 = 2_000.0;

/// One region's world at `p`, resolved to `finest` u.
fn world(r: &Region, p: Vec3, finest: f32) -> Sample {
    let local = p - vec3(r.centre.x, 0.0, r.centre.y);
    let (s, c) = r.turn.sin_cos();
    let q = vec3(
        c * local.x + s * local.z,
        local.y,
        -s * local.x + c * local.z,
    );
    match r.kind {
        0 => {
            let (ts, tc) = r.tilt.sin_cos();
            let q = vec3(q.x, tc * q.y - ts * q.z, ts * q.y + tc * q.z);
            // A level only while its holes are 3 cells of the asked
            // resolution across: finer, a grazing face aliases to salt.
            let levels = ((r.size / (3.0 * finest)).log(3.0).floor() as u32).clamp(3, 5);
            menger_lattice(q, r.size, levels)
        }
        1 => octa_lattice(q, r.size, finest),
        _ => mandelbox_halls(q, r.size),
    }
}

/// What the galleries are at a point.
#[derive(Clone, Copy, Debug)]
pub struct Gallery {
    /// Their air (negative inside).
    pub air: f32,
    /// The shell behind each level's floor and the foot of its walls.
    pub shell: f32,
    /// The pools carved into the floors (negative inside).
    pub pool: f32,
    /// The nearest gallery surface is a floor (not a wall).
    pub floor: bool,
}

/// Each pool is carved this much deeper than the floor it is cut into:
/// shallow, so the deepest (the trough and two pools) stays under a jump's
/// height and a hop out clears the rim instead of clipping it.
pub const POOL: f32 = 12.0;

/// How much of each hop-line cell is pad, either side of its middle.
const PAD: f32 = 0.17;

/// The pools' ramps (deg, walkable), on pools at least RAMP_WIDE u across
/// from the middle.
pub const RAMP: f32 = 10.0;
/// The hop line's ramps (deg) and how deep its troughs are (u): gentle and
/// one walk-up step, because landing on an up-slope clips the speed (by the
/// square of its cosine), and the hop line is where speed is built.
const HOP_RAMP: f32 = 8.0;
const HOP_DEPTH: f32 = 18.0;
const RAMP_WIDE: f32 = 80.0;

/// The floor's carving: a channel down its middle, and a Sierpinski carpet
/// laid along the gallery, the
/// middle square of every cell (cells 4.2, 1.4 and 0.47 floor half-widths
/// across) carved one step deeper than what it is cut into, so nested
/// squares make stepped basins; kept inside the floor, off the walls.
/// Negative inside the carved air.
fn pools(across: f32, along: f32, y: f32, half: f32) -> f32 {
    // A channel down the middle of the floor, its edges two ridgelines to
    // hop along. Its floor is the hop line: pads at the floor's level and
    // troughs one step down, joined by RAMP deg ramps, a pad every carpet
    // cell (1.4 half-widths: about a hop at speed), the cell's pool in each
    // trough; the carpet's pools step down inside it.
    let channel = across.abs() - half * 0.45;
    let (s, c) = RAMP.to_radians().sin_cos();
    let period = half * 1.4;
    let x = along - period * (along / period).floor() - period * 0.5;
    // The trough slopes up to the floor at its ends (to the pads) and at
    // its sides (to the floor beside the channel): no kerb to clip at speed.
    let (hs, hc) = HOP_RAMP.to_radians().sin_cos();
    let ends = (x.abs() - period * PAD).max(0.0);
    let sides = (-channel).max(0.0);
    let low = -(HOP_DEPTH.min(ends.min(sides) * hs / hc));
    let mut d = (low - y) * hc;
    let mut depth = HOP_DEPTH;
    let mut cell = half * 4.2;
    for _ in 0..3 {
        let x = across - cell * ((across + cell * 0.5) / cell).floor();
        let z = along - cell * ((along + cell * 0.5) / cell).floor();
        // Only pools wide enough for ramps: a narrower one would be a pit
        // with straight sides a run falls into and stops dead against (the
        // floor's engraving carries the finer scales).
        if cell / 6.0 < RAMP_WIDE {
            break;
        }
        let square = box2(x, z, cell / 6.0, cell / 6.0).max(channel);
        let inside = square < 0.0;
        depth += POOL;
        // Each keeps a floor with ramps down into it (RAMP deg, walkable).
        let side = square * s - (y + depth - POOL) * c;
        d = d.min(side.max(-depth - y));
        if !inside {
            depth -= POOL;
        }
        cell /= 3.0;
    }
    d
}

fn box2(x: f32, z: f32, bx: f32, bz: f32) -> f32 {
    let q = vec2(x.abs() - bx, z.abs() - bz);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

/// The galleries cut through the mass: each level a lattice of V-troughs
/// along two crossing directions; the shell backing each level's ride
/// band; and the pools carved down into the floors, a third of each length
/// of floor and a third of that again, with ledges left along the walls.
pub fn galleries(p: Vec3) -> Gallery {
    let (sw, cw) = WALL_DEG.to_radians().sin_cos();
    let mut g = Gallery {
        air: f32::MAX,
        shell: f32::MAX,
        pool: f32::MAX,
        floor: false,
    };
    for ((spacing, floor, half, turn), ride) in GALLERIES.into_iter().zip(RIDE) {
        let (s, c) = turn.sin_cos();
        let u = c * p.x + s * p.z + spacing * 0.31;
        let v = -s * p.x + c * p.z + spacing * 0.17;
        let y = p.y - floor;
        let mut level = f32::MAX;
        let mut on_floor = false;
        for (across, along) in [(wrap(u, spacing), v), (wrap(v, spacing), u)] {
            let d = across.abs();
            let floor_term = -y;
            let wall_term = -(y * cw - (d - half) * sw);
            let trough = floor_term.max(wall_term);
            if trough < level {
                level = trough;
                on_floor = floor_term > wall_term;
            }
            // The pools are only asked on the floor band. Off it, the band's
            // edge bounds them; high over it the gallery is air already and
            // leaving the carving out only answers short.
            if d >= half || y < -150.0 {
                // The pools lie in the column over the floor band, no
                // deeper than three steps: its distance bounds them.
                g.pool = g.pool.min((d - half * 0.92).max(-4.0 * POOL - y));
            } else if y < 150.0 {
                g.pool = g.pool.min(pools(across, along, y, half));
            }
        }
        if level < g.air {
            g.air = level;
            g.floor = on_floor;
        }
        g.shell = g.shell.min((-level).max(level - SHELL).max(y - ride));
    }
    g
}

/// The roof's height over (x, z).
pub fn roof(x: f32, z: f32) -> f32 {
    ROOF + SWELL * ((x * 0.000_11 + 0.7).sin() * (z * 0.000_09 + 1.9).sin())
}

/// The world at `p` (distance and paint), resolved to `finest` u.
#[cfg(test)]
pub fn sample(p: Vec3, finest: f32) -> Sample {
    sample_with(p, finest, galleries(p))
}

/// [`sample`] with the galleries at `p` already known.
fn sample_with(p: Vec3, finest: f32, gal: Gallery) -> Sample {
    let q = vec2(p.x, p.z);
    let [a, b, c] = nearest3(q);
    let past = |j: &Region, k: &Region| {
        let n = (k.centre - j.centre).normalize_or_zero();
        (q - (j.centre + k.centre) * 0.5).dot(n)
    };
    let mut d = CAP;
    let mut trap = 0.0f32;
    for (j, k, l) in [(&a, &b, &c), (&b, &a, &c), (&c, &a, &b)] {
        let sj = past(j, k).max(past(j, l));
        let cut = sj - BAND;
        if cut >= d + MELT {
            continue;
        }
        let w = world(j, p, finest);
        let t = (w.d + (BAND + sj).max(0.0) * FADE_SLOPE * 0.5).max(cut);
        let h = (0.5 + 0.5 * (d - t) / MELT).clamp(0.0, 1.0);
        trap = trap + (w.trap - trap) * h;
        d = smin(d, t, MELT);
    }
    // The mass: the fractal and the gallery shells, under the roof, over
    // the bedrock, with the galleries' air cut out.
    let (air, shell) = (gal.air, gal.shell);
    let mass = d.min(shell);
    let rooft = p.y - roof(p.x, p.z);
    let under_roof = mass.max(rooft * 0.99);
    // The spires stand over the roof whole; under it the galleries cut
    // gates through their feet (the galleries' air, ended at the roof).
    let tower = spires(p, finest);
    let spires = tower.d.max(-(air.max(rooft)));
    if spires <= under_roof.max(-air) {
        trap = tower.trap;
    }
    let cut = under_roof.max(-air).min(spires);
    let mut dd = cut.min(p.y - BEDROCK);
    let on_shell = shell < d;
    // A face the gallery cut through the mass is as plain as the shell.
    let on_cut = -air > under_roof - 1.0;
    // The galleries' skin: the region's fractal engraved into the face, at
    // most SKIN_DEPTH deep, only removing. Band-limited like everything
    // else: asked at a cell coarser than its parts (the collision asks at
    // FINEST), it fades out, so the ride is on the clean face.
    let fine = ((16.0 - finest) / 8.0).clamp(0.0, 1.0);
    // The floors take it too, shallower.
    if (on_cut || on_shell) && fine > 0.0 && dd < 60.0 {
        let m = skin(a.kind, p);
        let depth = if gal.floor {
            FLOOR_SKIN_DEPTH
        } else {
            SKIN_DEPTH
        };
        dd = dd.max(m.min(dd + depth * fine));
    }
    // The floors' pools, carved into the shell.
    dd = dd.max(-gal.pool);
    let paint = if on_shell { 0.95 * trap + 0.02 } else { trap };
    Sample { d: dd, trap: paint }
}

/// How deep the skin is engraved (u): into walls, and into floors.
pub const SKIN_DEPTH: f32 = 24.0;
const FLOOR_SKIN_DEPTH: f32 = 12.0;

/// The skin's pattern: positive in its holes.
fn skin(kind: u32, p: Vec3) -> f32 {
    match kind {
        0 => menger_lattice(p, 243.0, 3).d,
        1 => -octa_lattice(p, 160.0, 10.0).d,
        // The halls' own field engraves soft blobs: a lattice turned 45 deg
        // about y carves them as crisply as home.
        _ => {
            let h = std::f32::consts::FRAC_1_SQRT_2;
            menger_lattice(vec3((p.x + p.z) * h, p.y, (p.z - p.x) * h), 360.0, 3).d
        }
    }
}

/// Under this the field is sampled whole, not bounded (u).
const BOUND_NEAR: f32 = 120.0;

pub fn field(p: Vec3, finest: f32) -> f32 {
    // Solid is the mass (only outside the galleries' air and under the
    // roof) and the spires: the nearer of those two bounds answers until
    // the surface is close (a gallery's floor and walls are exactly its
    // air's planes; the pools and the skin only take solid away).
    let gal = galleries(p);
    let mass = (-gal.air).max((p.y - roof(p.x, p.z)) * 0.99);
    if mass > BOUND_NEAR && p.y > BEDROCK + mass {
        let lb = mass.min(spires_bound(p));
        if lb > BOUND_NEAR {
            return lb;
        }
    }
    sample_with(p, finest, gal).d
}

/// Polynomial smooth minimum (iq).
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

/// The cell the collision asks the field at (u): the galleries' skin is
/// finer and fades out, so the ride is on the clean face.
pub const FINEST: f32 = 48.0;

/// The outward normal at `p` (tetrahedral differences, `e` u apart).
pub fn normal(p: Vec3, e: f32) -> Vec3 {
    let k = [
        vec3(1.0, -1.0, -1.0),
        vec3(-1.0, -1.0, 1.0),
        vec3(-1.0, 1.0, -1.0),
        vec3(1.0, 1.0, 1.0),
    ];
    let mut n = Vec3::ZERO;
    for v in k {
        n += v * field(p + v * e, FINEST);
    }
    n.normalize_or(Vec3::Y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over the roof every spire stands whole: a point inside any of them
    /// is inside the field, also in a neighbouring region's cell (a spire
    /// reaches past its own), so nothing passes through one.
    #[test]
    fn every_spire_that_reaches_a_point_is_in_the_field() {
        let mut draws = seed::Rng::new(0x2545_f491);
        let mut rnd = || draws.unit();
        let mut inside = 0;
        for _ in 0..200_000 {
            let p = vec3(
                (rnd() - 0.5) * 6.0 * REGION,
                ROOF + SWELL + 10.0 + rnd() * 9_000.0,
                (rnd() - 0.5) * 6.0 * REGION,
            );
            let (cx, cz) = ((p.x / REGION).floor() as i32, (p.z / REGION).floor() as i32);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if spire(&region(cx + dx, cz + dz), p, FINEST).d < 0.0 {
                        inside += 1;
                        let d = sample(p, FINEST).d;
                        assert!(
                            d < 0.0,
                            "{p:?}: in the spire of ({}, {}) but the field says {d}",
                            cx + dx,
                            cz + dz
                        );
                    }
                }
            }
        }
        assert!(inside > 100, "only {inside} points fell in a spire");
    }

    #[test]
    fn the_field_is_finite_everywhere_and_nothing_falls_through_the_bedrock() {
        for i in 0..2000 {
            let t = i as f32;
            let p = vec3(
                (t * 7919.0).sin() * 2e5,
                (t * 104.7).sin() * 8000.0,
                (t * 6007.0).cos() * 2e5,
            );
            let d = field(p, FINEST);
            assert!(d.is_finite(), "{p:?}");
            if p.y < BEDROCK - 1.0 {
                assert!(d < 0.0, "under the bedrock at {p:?}: {d}");
            }
        }
    }

    /// Sample the field along random segments: it never claims more room
    /// than the segment shows, after the safety factor.
    #[test]
    fn the_field_is_a_bound_after_the_safety_factor() {
        let mut worst = 0.0f32;
        for i in 0..20_000 {
            let t = i as f32;
            let a = vec3(
                (t * 12.9898).sin() * 1e5,
                (t * 78.233).sin() * 4500.0,
                (t * 37.719).cos() * 1e5,
            );
            let dir = vec3((t * 3.1).sin(), (t * 1.7).cos(), (t * 2.3).sin()).normalize_or(Vec3::X);
            let b = a + dir * 40.0;
            let (fa, fb) = (sample(a, FINEST).d, sample(b, FINEST).d);
            let l = (fa - fb).abs() / 40.0;
            if l * SAFETY > 1.01 {
                eprintln!(
                    "jump {l:.2} at {a:?}: {fa} {fb} kind {}",
                    home(vec2(a.x, a.z)).kind
                );
            }
            worst = worst.max(l);
        }
        assert!(worst * SAFETY <= 1.01, "Lipschitz {worst}");
    }

    /// Wherever you stand, a floor to hop and a wall to surf are near: the
    /// big galleries' floor and walls are within half a spacing of any
    /// point, and solid.
    #[test]
    fn a_floor_and_a_surf_are_near_everywhere() {
        let (spacing, floor, _, turn) = GALLERIES[0];
        let (s, c) = turn.sin_cos();
        for i in 0..400 {
            let t = i as f32;
            let p = vec2((t * 911.0).sin() * 1e5, (t * 577.0).cos() * 1e5);
            // Walk one spacing across the big galleries, both ways and on
            // the diagonals (at a crossing the walls are diagonal), at their
            // floor and at mid-wall height.
            let mut floor_hits = 0;
            let mut wall_hits = 0;
            let diag = std::f32::consts::FRAC_1_SQRT_2;
            for dir in [
                vec2(c, s),
                vec2(-s, c),
                vec2(c - s, s + c) * diag,
                vec2(c + s, s - c) * diag,
            ] {
                for k in -40..=40 {
                    let x = k as f32 * (spacing / 80.0);
                    let q = p + dir * x;
                    let f = vec3(q.x, floor + 1.0, q.y);
                    if field(f, FINEST) < 2.0 && normal(f, 2.0).y > 0.95 {
                        floor_hits += 1;
                    }
                    let w = vec3(q.x, floor + 700.0, q.y);
                    let d = field(w, FINEST);
                    if d.abs() < 120.0 {
                        let n = normal(w, 2.0).y;
                        if (0.5..0.7).contains(&n) {
                            wall_hits += 1;
                        }
                    }
                }
            }
            assert!(floor_hits > 0, "no floor across {p:?}");
            assert!(wall_hits > 0, "no surf wall across {p:?}");
        }
    }
}

/// Where the body can be put, by click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// On a big gallery's floor, looking along it.
    Start,
    /// Over a big gallery's wall: you land on the 54 deg face.
    Surf,
    /// On the roof, over the galleries.
    Top,
}

impl Spot {
    pub const ALL: [Spot; 3] = [Spot::Start, Spot::Surf, Spot::Top];

    pub fn name(self) -> &'static str {
        match self {
            Spot::Start => "floor",
            Spot::Surf => "wall",
            Spot::Top => "roof",
        }
    }

    /// Feet (metres) and yaw (`view::Eye`'s), in the home region.
    pub fn at(self) -> (Vec3, f32) {
        self.at_in((0, 0))
    }

    /// Feet (metres) and yaw (`view::Eye`'s) in the region of cell
    /// `(x, z)`.
    pub fn at_in(self, cell: (i32, i32)) -> (Vec3, f32) {
        let (p, along) = self.units_in(cell);
        (
            crate::sets::fractal_surf::body::metres(p),
            view::Eye::looking(Vec3::ZERO, along).yaw,
        )
    }

    /// Feet (the field's units) and the level way it looks, in the region
    /// of cell `(x, z)`.
    pub fn units_in(self, (x, z): (i32, i32)) -> (Vec3, Vec3) {
        let (spacing, floor, half, turn) = GALLERIES[0];
        let (s, c) = turn.sin_cos();
        // The big galleries' centre line nearest the region's centre (u a
        // whole number of spacings after its offset), halfway between two
        // crossings.
        let home = region(x, z).centre;
        let uh = c * home.x + s * home.y;
        let vh = -s * home.x + c * home.y;
        let u0 = ((uh + 0.31 * spacing) / spacing).round() * spacing - 0.31 * spacing;
        // Well before the region's spire (half a minute of open canyon at
        // 1000 u/s), looking along the gallery at it.
        let v0 = ((vh - spire_size(&region(x, z)) - 30_000.0 + 0.17 * spacing) / spacing).round()
            * spacing
            - 0.17 * spacing
            + 0.5 * spacing;
        // On the hop line's nearest pad (pads sit half a cell along).
        let period = half * 1.4;
        let v0 = ((v0 + 0.17 * spacing - period * 0.5) / period).round() * period + period * 0.5
            - 0.17 * spacing;
        let at = |u: f32, v: f32, y: f32| vec3(c * u - s * v, y, s * u + c * v);
        let along = vec3(-s, 0.0, c);
        let tan = WALL_DEG.to_radians().tan();
        let (p, yaw) = match self {
            Spot::Start => (at(u0, v0, floor), along),
            Spot::Surf => (
                at(u0 + half + 420.0, v0, floor + 420.0 * tan + 160.0),
                along,
            ),
            Spot::Top => {
                let p = at(u0 + spacing * 0.5, v0, 0.0);
                (vec3(p.x, roof(p.x, p.z) + 600.0, p.z), along)
            }
        };
        (open_above(p), yaw)
    }
}

/// The cell of the region a point of the game's (metres) is in.
pub fn cell_of(p: Vec3) -> (i32, i32) {
    let p = crate::sets::fractal_surf::body::units(p);
    let c = home(vec2(p.x, p.z)).centre;
    ((c.x / REGION).floor() as i32, (c.y / REGION).floor() as i32)
}

/// The lowest clear place at or above `p` (stepping up 32 u at a time).
fn open_above(mut p: Vec3) -> Vec3 {
    for _ in 0..2000 {
        if hull(p).0 > -0.01 {
            return p;
        }
        p.y += 32.0;
    }
    p
}

/// A hull's reach into the field, for choosing spots: three spheres of
/// 16 u stacked from the feet (centres 16, 36 and 56 u up).
const R: f32 = 16.0;
const CENTRES: [f32; 3] = [16.0, 36.0, 56.0];

/// How far the hull at `feet` is from the world, and the centre of the
/// sphere that is nearest.
pub fn hull(feet: Vec3) -> (f32, Vec3) {
    let mut best = (f32::MAX, feet);
    for c in CENTRES {
        let centre = feet + Vec3::Y * c;
        let d = field(centre, FINEST) - R;
        if d < best.0 {
            best = (d, centre);
        }
    }
    best
}

/// The world the body collides with: the field at the collision's cell,
/// meshed where the hull goes.
pub type World = crate::sets::fractal_surf::mesh::Mesh<fn(Vec3) -> f32>;

fn collide(p: Vec3) -> f32 {
    field(p, FINEST)
}

pub fn meshed() -> World {
    crate::sets::fractal_surf::mesh::Mesh::new(collide as fn(Vec3) -> f32, SAFETY)
}

/// What the surface is made of, from samples in a shell round it: the
/// share of surface (structures only, and with the ground) that is a surf
/// (45.6-65 deg), standable (under 45.6 deg), steeper, or overhang.
pub fn survey(samples: u32) -> String {
    let mut n = [0u32; 4];
    let mut with_ground = [0u32; 4];
    let mut draws = seed::Rng::new(0x9e37_79b9);
    let mut rnd = || draws.unit();
    let mut found = 0;
    let mut tries = 0u64;
    while found < samples && tries < 400_000_000 {
        tries += 1;
        let p = vec3(
            (rnd() - 0.5) * 4e5,
            BEDROCK + rnd() * (ROOF + SWELL - BEDROCK),
            (rnd() - 0.5) * 4e5,
        );
        let d = field(p, FINEST);
        if d.abs() > 16.0 {
            continue;
        }
        found += 1;
        let nrm = normal(p, 2.0);
        let deg = nrm.y.clamp(-1.0, 1.0).acos().to_degrees();
        let k = if deg < 45.57 {
            0
        } else if deg <= 65.0 {
            1
        } else if deg <= 90.0 {
            2
        } else {
            3
        };
        let ground = galleries(p).air.abs() < 20.0;
        if let Some(c) = with_ground.get_mut(k) {
            *c += 1;
        }
        if !ground && let Some(c) = n.get_mut(k) {
            *c += 1;
        }
    }
    let pc = |v: [u32; 4], i: usize| {
        100.0 * v.get(i).copied().unwrap_or(0) as f32 / v.iter().sum::<u32>().max(1) as f32
    };
    format!(
        "surface survey ({found} samples within 16 u of the surface, 400 x 400 km): off the galleries (the fractal): standable {:.0}%, surf 45.6-65 deg {:.0}%, steeper {:.0}%, overhang {:.0}%; everything: standable {:.0}%, surf {:.0}%, steeper {:.0}%, overhang {:.0}%",
        pc(n, 0),
        pc(n, 1),
        pc(n, 2),
        pc(n, 3),
        pc(with_ground, 0),
        pc(with_ground, 1),
        pc(with_ground, 2),
        pc(with_ground, 3)
    )
}
