// The world on the GPU (`explore/gpu.rs`, `docs/gpu-fields.md`): the
// regions round the camera, each with its world's numbers, and the field
// they make together (`world_at`): the one field the chunks are meshed
// from, the colliders probed against and the far world marched.
//
// Every point here is local to the floating origin. Whatever needs more
// than `f32` holds far out -- which region cell, which lattice cell -- is
// worked out from integers and small offsets the CPU found in `f64`.

// A lattice a field hashes cells on, seen from the origin (`GpuFrame`):
// its cells' size, the origin's cell, and where in it the origin falls.
struct Frame {
    size: vec4<f32>,
    index: vec4<i32>,
    offset: vec4<f32>,
}

// One region of the map (`explore::gpu::record_of`), its world's block
// seen from its anchor (`Region::anchor`).
struct Region {
    // x: its material's albedo; y: its palette's stops; z: its anchor's
    // height, metres; w: how open its world is cut (`Region::open`).
    look: vec4<f32>,
    // Its palette: each stop's place (x) and colour (yzw).
    palette: array<vec4<f32>, 16>,
    // Its creatures' life (`build::Life::words`): tightness, speed,
    // skittishness and size; body, glow, hue and the drifters' body.
    life: array<vec4<f32>, 2>,
    // Its world's block (`GpuParams`).
    floats: array<vec4<f32>, 12>,
    words: array<vec4<u32>, 4>,
    frames: array<Frame, 12>,
}

// The map's and the hollows' numbers (`explore::gpu::world_uniform`).
struct World {
    // xy: the column cell holding the origin; zw: the table's least column.
    home: vec4<i32>,
    // x: the layer-high band of heights holding the origin (its height over
    // a layer, floored); y: the table's least layer; z: the table's layers;
    // w: its columns a side.
    layers: vec4<i32>,
    // xy: where the origin falls in its column cell, metres; z: the
    // origin's height over its band (`layers.x`), metres.
    within: vec4<f32>,
    // The columns' spacing, the layers' height, how far a region reaches
    // past its frontier, and the waver's stretch.
    spacing: vec4<f32>,
    // xyz: the waver's noise point at the origin (`WorldMap::waver`).
    waver: vec4<f32>,
    // Where the origin falls in its root of the chunks' octree (xyz,
    // `chunks::root_side`): the chunks' lattice, for `chunk_cell`.
    chunks: vec4<f32>,
    // x: the waver noise's seed; y: the world's seed; z: the regions that
    // may stand at a point (`map::NEAR`), from the uniform so no compiler
    // unrolls the loop over them (`regions_at`); w: course slot + 1 or zero.
    seeds: vec4<u32>,
    // Per scale of hollows (`explore::structure::SCALES`): its cell, its
    // least and most middle axis, and its most stretch; the share of cells
    // holding one, its longest half-axis, its jitter, and how far a region
    // of openness 1 grows it; where the origin falls in its cell; and the
    // origin's cell (xyz) and the scale's salt (w).
    hollow_shape: array<vec4<f32>, 4>,
    hollow_rule: array<vec4<f32>, 4>,
    hollow_origin: array<vec4<f32>, 4>,
    hollow_index: array<vec4<i32>, 4>,
    // x: the least openness (`structure::OPENNESS`); y: the most a region
    // grows a hollow (`structure::GROWTH_MOST`); z: the roof's height,
    // local (`structure::ROOF`).
    open: vec4<f32>,
}

@group(1) @binding(0) var<uniform> world: World;
@group(1) @binding(1) var<storage, read> regions: array<Region>;
// The table's columns, row by row along x: each its centre, local (xy),
// where its layers start, a share of a layer (z), and which way its
// frontier wavers (w).
@group(1) @binding(2) var<storage, read> columns: array<vec4<f32>>;
// Each region slot's head: the origin less its region's anchor (xyz, a
// float's bits), and its world (w; NO_WORLD for a slot holding none).
// Words, not floats: a small world id read as a float is a denormal, which
// the GPU flushes to zero -- every region would be world 0.
@group(1) @binding(3) var<storage, read> region_heads: array<vec4<u32>>;

// The world a region's GPU field is.
fn region_world(slot: u32) -> u32 {
    return region_heads[slot].w;
}

// The origin less region `slot`'s anchor: what a point seen from the
// origin is moved by to be seen from the anchor its block was packed from.
fn region_head(slot: u32) -> vec3<f32> {
    return bitcast<vec3<f32>>(region_heads[slot].xyz);
}

const NO_WORLD: u32 = 0xFFFFFFFFu;

// --- What a world's field reads -------------------------------------------

// Float slot `i` of region `r`'s block.
fn param(r: u32, i: u32) -> f32 {
    return regions[r].floats[i >> 2u][i & 3u];
}

// Floats `i..i + 4` (`i` a multiple of four).
fn param4(r: u32, i: u32) -> vec4<f32> {
    return regions[r].floats[i >> 2u];
}

// Word slot `i`.
fn word(r: u32, i: u32) -> u32 {
    return regions[r].words[i >> 2u][i & 3u];
}

// A point's cell and its offset from the cell's centre.
struct Cell {
    index: vec3<i32>,
    local: vec3<f32>,
}

// `sdf::cell_in` on frame `k` of region `r`, for a point seen from its
// anchor.
fn cell_in(r: u32, k: u32, p: vec3<f32>) -> Cell {
    let f = regions[r].frames[k];
    let q = f.offset.xyz + p;
    let i = floor(q / f.size.xyz);
    return Cell(f.index.xyz + vec3<i32>(i), q - (i + 0.5) * f.size.xyz);
}

// `sdf::mirrored` on frame `k`.
fn mirrored(r: u32, k: u32, p: vec3<f32>) -> vec3<f32> {
    let c = cell_in(r, k, p);
    let odd = (c.index & vec3<i32>(1)) == vec3<i32>(1);
    return select(c.local, -c.local, odd);
}

// The world height of a height seen from region `r`'s anchor, metres.
fn world_y(r: u32, y: f32) -> f32 {
    return regions[r].look.z + y;
}

// `Palette::at` of region `r`'s palette.
fn palette_at(r: u32, t0: f32) -> vec3<f32> {
    let t = clamp(t0, 0.0, 1.0);
    let n = u32(regions[r].look.y);
    if n == 0u {
        return vec3<f32>(0.5);
    }
    let first = regions[r].palette[0];
    if t <= first.x {
        return first.yzw;
    }
    for (var i = 0u; i + 1u < n; i++) {
        let a = regions[r].palette[i];
        let b = regions[r].palette[i + 1u];
        if t <= b.x {
            var f = 1.0;
            if b.x > a.x {
                f = (t - a.x) / (b.x - a.x);
            }
            return a.yzw + (b.yzw - a.yzw) * f;
        }
    }
    return regions[r].palette[n - 1u].yzw;
}

// --- The map --------------------------------------------------------------

// `world_art::field::Noise`, bit for bit in its hashes.
fn noise_hash(i: vec3<i32>, seed: u32) -> f32 {
    var h = (bitcast<u32>(i.x) * 0x8da6b343u) ^ (bitcast<u32>(i.y) * 0x6c8e9cf5u)
        ^ (bitcast<u32>(i.z) * 0xd8163841u) ^ (seed * 0x9e3779b9u);
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    h *= 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h & 0x00ffffffu) / 16777215.0;
}

fn noise_value(p: vec3<f32>, seed: u32, tile: i32) -> f32 {
    let cell = floor(p);
    let local = p - cell;
    let w = local * local * (vec3<f32>(3.0) - 2.0 * local);
    let i = vec3<i32>(cell);
    let period = max(tile, 1);
    var planes: array<f32, 2>;
    for (var dy = 0; dy < 2; dy++) {
        var corners: array<f32, 4>;
        for (var k = 0; k < 4; k++) {
            let at = i + vec3<i32>(k & 1, dy, k >> 1u);
            let wrapped = vec3<i32>(
                rem_euclid_i32(at.x, period),
                rem_euclid_i32(at.y, period),
                rem_euclid_i32(at.z, period),
            );
            corners[k] = noise_hash(wrapped, seed);
        }
        let near = corners[0] + (corners[1] - corners[0]) * w.x;
        let far = corners[2] + (corners[3] - corners[2]) * w.x;
        planes[dy] = near + (far - near) * w.z;
    }
    return planes[0] + (planes[1] - planes[0]) * w.y;
}

fn noise_fbm(p: vec3<f32>, octaves: u32, lacunarity: i32, gain: f32, seed: u32, tile: i32) -> f32 {
    var sum = 0.0;
    var amplitude = 0.5;
    var frequency = 1;
    var norm = 0.0;
    for (var octave = 0u; octave < octaves; octave++) {
        let shifted = seed + octave * 0x51ed270bu;
        sum += (noise_value(p * f32(frequency), shifted, tile * frequency) * 2.0 - 1.0) * amplitude;
        norm += amplitude;
        amplitude *= gain;
        frequency *= lacunarity;
    }
    return sum / max(norm, 1e-6);
}

// How far the frontiers waver at a point, metres (`WorldMap::waver`).
fn waver(p: vec3<f32>) -> f32 {
    let tile = f32(WAVER_TILE);
    let q = rem_euclid3(world.waver.xyz + p / WAVER_SPAN, tile);
    return noise_fbm(q, WAVER_OCTAVES, WAVER_LACUNARITY, WAVER_GAIN, world.seeds.x, WAVER_TILE) * WAVER;
}

// The table's slot of the column cell `id`, or NO_WORLD past the table.
fn column_slot(id: vec2<i32>) -> u32 {
    let at = id - world.home.zw;
    let width = world.layers.w;
    if any(at < vec2<i32>(0)) || any(at >= vec2<i32>(width)) {
        return NO_WORLD;
    }
    return u32(at.x + at.y * width);
}

// The table's slot of region `id` (its column's cell, x and z, and its
// layer, y), or NO_WORLD past the table (`explore::gpu::Table::slot`).
fn region_slot(id: vec3<i32>) -> u32 {
    let width = world.layers.w;
    let at = id - vec3<i32>(world.home.z, world.layers.y, world.home.w);
    if any(at < vec3<i32>(0)) || any(at >= vec3<i32>(width, world.layers.z, width)) {
        return NO_WORLD;
    }
    let x = rem_euclid_i32(id.x, width);
    let z = rem_euclid_i32(id.z, width);
    let y = rem_euclid_i32(id.y, world.layers.z);
    return u32(x + width * (z + width * y));
}

fn rem_euclid_i32(a: i32, b: i32) -> i32 {
    let r = rem_i32(a, b);
    return select(r, r + b, r < 0);
}

// The regions that may stand at a point, each with its mask: a signed
// bound on the distance to where it stands (`WorldMap::near_among`), and
// the one the point is most inside (`first`).
struct Near {
    slot: array<u32, 6>,
    mask: array<f32, 6>,
    first: u32,
}

fn near(p: vec3<f32>) -> Near {
    let spacing = world.spacing.x;
    let home = world.home.xy + vec2<i32>(floor((world.within.xy + p.xz) / spacing));
    // The four nearest columns, by distance: the three that may stand, and
    // the rival of the third.
    var best_d = array<f32, 4>(INF, INF, INF, INF);
    var best_slot = array<u32, 4>(NO_WORLD, NO_WORLD, NO_WORLD, NO_WORLD);
    for (var dx = -1; dx <= 1; dx++) {
        for (var dz = -1; dz <= 1; dz++) {
            let slot = column_slot(home + vec2<i32>(dx, dz));
            if slot == NO_WORLD {
                continue;
            }
            var d = distance(columns[slot].xy, p.xz);
            if d >= best_d[3] {
                continue;
            }
            // Into its place among the four, nearer ones before it.
            var s = slot;
            for (var k = 0; k < 4; k++) {
                if d < best_d[k] {
                    let held_d = best_d[k];
                    let held_s = best_slot[k];
                    best_d[k] = d;
                    best_slot[k] = s;
                    d = held_d;
                    s = held_s;
                }
            }
        }
    }
    let w = waver(p);
    let layer_height = world.spacing.y;
    let reach = world.spacing.z;
    let stretch = world.spacing.w;
    // The height over the origin's band.
    let y = world.within.z + p.y;
    var out: Near;
    var least = INF;
    out.first = NO_WORLD;
    for (var k = 0; k < 6; k++) {
        out.slot[k] = NO_WORLD;
        out.mask[k] = INF;
    }
    let width = u32(world.layers.w);
    for (var rank = 0; rank < 3; rank++) {
        var rival = best_d[0];
        if rank == 0 {
            rival = best_d[1];
        }
        let c = best_slot[rank];
        if c == NO_WORLD || rival >= INF {
            continue;
        }
        let column = columns[c];
        let inside = (rival - best_d[rank]) * 0.5;
        let side = -(inside + reach + column.w * w) / stretch;
        let id = world.home.zw + vec2<i32>(i32(c % width), i32(c / width));
        let along = y / layer_height - column.z;
        let band = floor(along);
        let up = along - band;
        let layer = world.layers.x + i32(band);
        var other = layer - 1;
        if up >= 0.5 {
            other = layer + 1;
        }
        for (var j = 0; j < 2; j++) {
            var l = layer;
            if j == 1 {
                l = other;
            }
            let slot = region_slot(vec3<i32>(id.x, l, id.y));
            if slot == NO_WORLD {
                continue;
            }
            let floor_y = (f32(l - world.layers.x) + column.z) * layer_height;
            let inside_v = min(y - floor_y, floor_y + layer_height - y);
            var sign = 1.0;
            if (l & 1) != 0 {
                sign = -1.0;
            }
            let mask = max(side, -(inside_v + reach + sign * w) / stretch);
            let at = rank * 2 + j;
            out.slot[at] = slot;
            out.mask[at] = mask;
            if mask < least {
                least = mask;
                out.first = slot;
            }
        }
    }
    return out;
}

// --- The hollows ----------------------------------------------------------
//
// Where the hollows are and how they are shaped is `structure`'s, on the
// CPU too (the spawn asks it), from the same hashes. Their distances live
// only here.

// A cell's hash for the hollows (`structure::cell_bits`), bit for bit.
fn cell_bits(c: vec3<i32>, salt: u32) -> u32 {
    var h = ((bitcast<u32>(c.x) * 0x9E3779B1u) + (bitcast<u32>(c.y) * 0x85EBCA77u)
        + (bitcast<u32>(c.z) * 0xC2B2AE3Du)) ^ (salt * 0x27D4EB2Fu);
    h ^= h >> 16u;
    h *= 0x85EBCA6Bu;
    h ^= h >> 13u;
    h *= 0xC2B2AE35u;
    return h ^ (h >> 16u);
}

// A byte of a hash, as a roll in `(0, 1)` (`structure::byte`).
fn hash_byte(bits: u32, k: u32) -> f32 {
    return (f32((bits >> (8u * k)) & 0xFFu) + 0.5) / 256.0;
}

// A hollow: its half-axes, its long axis and its middle axis.
struct Hollow {
    axes: vec3<f32>,
    long: vec3<f32>,
    middle: vec3<f32>,
}

// Whether a scale's `cell` holds a hollow (w, 1 or 0), and its middle from
// the cell's middle (xyz) (`Hollows::centre`).
fn hollow_centre(scale: u32, cell: vec3<i32>) -> vec4<f32> {
    let bits = cell_bits(cell, world.seeds.y ^ bitcast<u32>(world.hollow_index[scale].w));
    if hash_byte(bits, 0u) >= world.hollow_rule[scale].x {
        return vec4<f32>(0.0);
    }
    let at = vec3<f32>(hash_byte(bits, 1u), hash_byte(bits, 2u), hash_byte(bits, 3u));
    return vec4<f32>((at - 0.5) * (world.hollow_shape[scale].x * 2.0 * world.hollow_rule[scale].z), 1.0);
}

// The hollow of a scale's `cell` (`Hollows::shaped`).
fn hollow_shaped(scale: u32, cell: vec3<i32>) -> Hollow {
    let salt = world.seeds.y ^ bitcast<u32>(world.hollow_index[scale].w);
    let a = cell_bits(cell, salt ^ 1u);
    let b = cell_bits(cell, salt ^ 2u);
    let c = cell_bits(cell, salt ^ 3u);
    let shape = world.hollow_shape[scale];
    let r = hash_byte(a, 0u);
    let middle = shape.y + (shape.z - shape.y) * r * r;
    let long = min(middle * (1.0 + (shape.w - 1.0) * hash_byte(a, 1u)), world.hollow_rule[scale].y);
    let short = middle * (0.55 + 0.45 * hash_byte(a, 2u));
    let axis = normalize_or(
        vec3<f32>(hash_byte(a, 3u), hash_byte(b, 0u), hash_byte(b, 1u)) - 0.5,
        vec3<f32>(0.0, 1.0, 0.0),
    );
    let across = vec3<f32>(hash_byte(b, 2u), hash_byte(b, 3u), hash_byte(c, 0u)) - 0.5;
    var out: Hollow;
    out.axes = vec3<f32>(long, min(middle, long), min(min(short, middle), long));
    out.long = axis;
    out.middle = normalize_or(cross(axis, across), vec3<f32>(1.0, 0.0, 0.0));
    return out;
}

// A bound on the distance from `q` (from a hollow's middle) to its wall.
fn hollow_d(h: Hollow, q: vec3<f32>) -> f32 {
    let short = cross(h.long, h.middle);
    let local = vec3<f32>(dot(q, h.long), dot(q, h.middle), dot(q, short));
    return (length(local / h.axes) - 1.0) * min3(h.axes);
}

// A bound on the distance to a scale's hollows: the eight cells nearest
// `p`, each holding at most one.
fn hollows_of(scale: u32, p: vec3<f32>) -> f32 {
    let shape = world.hollow_shape[scale];
    let size = shape.x;
    let q = world.hollow_origin[scale].xyz + p;
    let at = floor(q / size);
    let local = q - (at + 0.5) * size;
    let home = world.hollow_index[scale].xyz + vec3<i32>(at);
    let toward = select(vec3<i32>(1), vec3<i32>(-1), local < vec3<f32>(0.0));
    let reach = min(shape.z * shape.w, world.hollow_rule[scale].y);
    var d = min3(abs(local)) + world.open.y;
    for (var k = 0; k < 8; k++) {
        let offset = vec3<i32>(k & 1, (k >> 1u) & 1, (k >> 2u) & 1) * toward;
        let cell = home + offset;
        let centre = hollow_centre(scale, cell);
        if centre.w == 0.0 {
            continue;
        }
        let to = local - (vec3<f32>(offset) * size + centre.xyz);
        if length(to) - reach >= d {
            continue;
        }
        d = min(d, hollow_d(hollow_shaped(scale, cell), to));
    }
    return d;
}

// The open air's bounds: each scale's hollows, then the sky over the roof.
fn hollows(p: vec3<f32>) -> array<f32, 5> {
    var h: array<f32, 5>;
    for (var k = 0u; k < 4u; k++) {
        h[k] = hollows_of(k, p);
    }
    h[4] = world.open.z - p.y;
    return h;
}

// How far into the open air a point is, as a region of openness `open`
// cuts its hollows: the roof stays.
fn open_air(h: array<f32, 5>, open: f32) -> f32 {
    var a = -INF;
    for (var k = 0u; k < 4u; k++) {
        a = max(a, world.hollow_rule[k].w * open - h[k]);
    }
    return max(a, 0.0 - h[4]);
}

// --- The field ------------------------------------------------------------

// The world at a point: its sample; the region painting it, the one whose
// world made it, the next nearest world's region (`other`), and how much
// of its paint shows there (`share`, up to a half where the two melt into
// one); how far into the carved air it is as the most closed region cuts it
// (`air`); and the regions that may stand there and their masks, as `near`
// found them (NO_WORLD where the hollows alone answered).
struct WorldSample {
    s: Sample,
    region: u32,
    other: u32,
    share: f32,
    air: f32,
    near: Near,
}

// How far into a hollow a point is, at a resolution of `cell`, before the
// hollow's own bound is the field (`world_at`'s early way out): a few
// cells, so the samples round a wall are the field's own.
fn hollow_reach(cell: f32) -> f32 {
    return cell * 4.0;
}

// A smooth maximum of two bounds within `k` of each other: still a bound,
// never nearer than the farther of the two.
fn smax(a: f32, b: f32, k: f32) -> f32 {
    return -smin(-a, -b, k);
}

// A region's world `f` as it ends toward the edge of its reach, where its
// `mask` nears zero. Over the last `FADE` of the mask the field grows by
// `FADE_SLOPE` a metre (`g`), so the world's bodies thin out and end in
// their own shapes; what is left the mask cuts, its edges rounded `ROUND`
// round. A bound still: `f + g` is no steeper than `1 + FADE_SLOPE`, so
// that over it is one; outside, `f` itself is one too where it is positive
// (`f + g` is more), and where it is negative within the way to where `g`
// starts.
fn fading(f: f32, mask: f32) -> f32 {
    let g = FADE_SLOPE * max(mask + FADE, 0.0);
    let d = f + g;
    let steep = 1.0 + FADE_SLOPE;
    var faded = max(f, d / steep);
    if d <= 0.0 {
        faded = -max(-d / steep, min(-f, -FADE - mask));
    }
    return smax(faded, mask, ROUND);
}

// The smooth union of two samples within `MELT` of each other, their paint
// blended as their distances are.
fn melt(a: Sample, b: Sample) -> Sample {
    let h = clamp(0.5 + 0.5 * (b.d - a.d) / MELT, 0.0, 1.0);
    return Sample(
        mix(b.d, a.d, h) - MELT * h * (1.0 - h),
        mix(b.tone, a.tone, h),
        mix(b.glow, a.glow, h),
    );
}

// The regions' worlds at a point, as `regions_at` melts them: the sample,
// the region whose world is nearest and the next, and how much of the
// next's paint shows.
struct Met {
    s: Sample,
    region: u32,
    other: u32,
    share: f32,
}

// The regions' worlds at an origin-local point, resolved to `cell`, each
// faded and cut by its mask (`fading`) and by the hollows `h` as its own
// openness cuts them, and melted into one another (`melt`) -- of the worlds
// this library draws (`world_drawn`). A region's field is asked at the
// point seen from its anchor. The cut keeps a world whole up to the
// hollow's wall: inside, wherever its field is, it is; and where every
// region standing there has a hollow, the melt fills none of it.
fn regions_at(p: vec3<f32>, cell: f32, h: array<f32, 5>, n: Near) -> Met {
    var s = AIR;
    var first = INF;
    var second = INF;
    var out = Met(AIR, NO_WORLD, NO_WORLD, 0.0);
    // How far into a hollow every region standing here has is.
    var carved = INF;
    // One call of `world_field`, which inlines every world: a loop the
    // compiler cannot unroll keeps it so.
    for (var k = 0u; k < min(world.seeds.z, 6u); k++) {
        let mask = n.mask[k];
        let slot = n.slot[k];
        if slot == NO_WORLD {
            continue;
        }
        let air = open_air(h, regions[slot].look.w);
        if mask <= 0.0 {
            carved = min(carved, air);
        }
        // A region cut by its mask is no nearer than its mask says, and
        // melts into none farther than `MELT` from the nearest.
        if mask >= first + MELT || !world_drawn(region_world(slot)) {
            continue;
        }
        let own = world_field(slot, p + region_head(slot), cell);
        if world.seeds.w != 0u {
            return Met(own, slot, NO_WORLD, 0.0);
        }
        let t = Sample(max(fading(own.d, mask), air), own.tone, own.glow);
        if t.d < first {
            second = first;
            out.other = out.region;
            first = t.d;
            out.region = slot;
        } else if t.d < second {
            second = t.d;
            out.other = slot;
        }
        s = melt(s, t);
    }
    if carved < INF {
        s.d = max(s.d, carved);
    }
    out.s = s;
    out.share = clamp(0.5 - 0.5 * (second - first) / MELT, 0.0, 0.5);
    return out;
}

// The world at an origin-local point, resolved to `cell`.
fn world_at(p: vec3<f32>, cell: f32) -> WorldSample {
    var n: Near;
    var h: array<f32, 5>;
    var air = -INF;
    if world.seeds.w == 0u {
        h = hollows(p);
        air = open_air(h, world.open.x);
    }
    if world.seeds.w != 0u || air > hollow_reach(cell) {
        for (var k = 0; k < 6; k++) {
            n.slot[k] = NO_WORLD;
            n.mask[k] = INF;
        }
        if world.seeds.w == 0u {
            n.first = NO_WORLD;
            return WorldSample(Sample(air, 0.5, 0.0), NO_WORLD, NO_WORLD, 0.0, air, n);
        }
        n.first = world.seeds.w - 1u;
        n.slot[0] = n.first;
        n.mask[0] = -INF;
    } else {
        n = near(p);
    }
    let met = regions_at(p, cell, h, n);
    return WorldSample(met.s, met.region, met.other, met.share, air, n);
}

// A surface's colour (`surface`) where two regions' worlds melt into one:
// region `r`'s paint and `share` of `other`'s.
fn surface_between(s: Sample, ao: f32, r: u32, other: u32, share: f32) -> vec4<f32> {
    let own = surface(s, ao, r);
    if other == NO_WORLD || share <= 0.0 {
        return own;
    }
    return mix(own, surface(s, ao, other), share);
}

// --- The chunks -----------------------------------------------------------

// The cell of the chunk standing at `p` among those built round `focus`,
// both origin-local (`chunks::cell_at`, the rule this is): the coarsest
// chunk holding `p` that is not nearer the focus than `CHUNK_REFINE` of its
// side. Past the chunks, the coarsest built, as at their edge. Whatever
// must meet the surface the chunks draw asks the field at it: the hook's
// trace, the creatures, and the far march where it meets the chunks.
fn chunk_cell(p: vec3<f32>, focus: vec3<f32>) -> f32 {
    let lattice = world.chunks.xyz;
    for (var cell = COARSEST_CELL; cell > FINEST_CELL; cell *= 0.5) {
        let side = cell * CHUNK_CELLS;
        let least = floor((lattice + p) / side) * side - lattice;
        let gap = length(max(max(least - focus, focus - least - side), vec3<f32>(0.0)));
        if gap >= CHUNK_REFINE * side {
            return cell;
        }
    }
    return FINEST_CELL;
}
