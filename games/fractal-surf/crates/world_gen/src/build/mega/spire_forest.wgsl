// Spire Forest's field (`spire_forest.rs`): a spire to each cell of a
// grid, ringed by spires, each ringed again, bridges strung between.

// The deepest a spire's rings go here (at least `MOST` and the generations
// a forest grown three times larger takes past it).
const SPIRE_DEPTH: u32 = 8u;

// A kit's ring, its girth the cell's (`spire_forest::Ring`).
struct SpireRing {
    shape: u32,
    girth: f32,
    count: u32,
    out: f32,
    size: f32,
    rise: f32,
}

// `Ring::reach`.
fn spire_reach(ring: SpireRing) -> f32 {
    return max(ring.out * ring.girth / (1.0 - ring.size), ring.girth * 1.41421356237309505);
}

// `Ring::spire`: one spire, foot at the origin, tip at `y = 1`.
fn spire_one(ring: SpireRing, q: vec3<f32>, least: f32) -> f32 {
    let w = max(ring.girth, least);
    if ring.shape == 0u {
        return city_taper(q, 0.0, 1.0, w, least);
    }
    if ring.shape == 1u {
        let h = w * 0.7;
        let shaft = city_block(q, vec3<f32>(0.0, 0.4, 0.0), vec3<f32>(h, 0.4, h));
        // The cap: a pyramid from the shaft's top to the tip.
        let slope = h / 0.2;
        let face = (max(abs(q.x), abs(q.z)) + slope * (q.y - 0.8) - h) / sqrt(1.0 + slope * slope);
        return min(shaft, max(face, 0.8 - q.y));
    }
    let body = city_block(q, vec3<f32>(0.0, 0.3, 0.0), vec3<f32>(w * 0.8, 0.3, w * 0.8));
    let setback = city_block(q, vec3<f32>(0.0, 0.7, 0.0), vec3<f32>(w * 0.5, 0.1, w * 0.5));
    let needle = city_taper(q, 0.8, 1.0, w * 0.3, least);
    return min(min(body, setback), needle);
}

// `spire_forest::spire` without recursion: the same walk, depth first, the
// same order, on a stack. (d, generation).
fn spire_rings(ring: SpireRing, q0: vec3<f32>, generations: u32, scale0: f32, least: f32) -> vec2<f32> {
    let reach = ring.size * spire_reach(ring);
    let half = ring.size * 0.5;
    let sector = TAU / f32(max(ring.count, 1u));
    var qs: array<vec3<f32>, SPIRE_DEPTH>;
    var scales: array<f32, SPIRE_DEPTH>;
    var next: array<u32, SPIRE_DEPTH>;
    var best = vec2<f32>(INF, 0.0);
    var depth = 0u;
    qs[0] = q0;
    scales[0] = scale0;
    var entering = true;
    for (var guard = 0u; guard < 100000u; guard++) {
        if entering {
            let d = spire_one(ring, qs[depth], least / scales[depth]) * scales[depth];
            if d < best.x {
                best = vec2<f32>(d, f32(depth));
            }
            next[depth] = 0u;
            if depth + 1u >= generations {
                next[depth] = ring.count;
            }
            entering = false;
        }
        if next[depth] >= ring.count {
            if depth == 0u {
                break;
            }
            depth -= 1u;
            continue;
        }
        let k = next[depth];
        next[depth] = k + 1u;
        let turn = sector * 0.5 * f32(depth % 2u);
        let a = sector * f32(k) + turn;
        let foot = vec3<f32>(cos(a), 0.0, sin(a)) * ring.out * ring.girth + vec3<f32>(0.0, ring.rise, 0.0);
        let local = qs[depth] - foot;
        let bound = cylinder_y(local - vec3<f32>(0.0, half, 0.0), reach, half);
        if bound * scales[depth] >= best.x {
            continue;
        }
        qs[depth + 1u] = local / ring.size;
        scales[depth + 1u] = scales[depth] * ring.size;
        depth += 1u;
        entering = true;
    }
    return best;
}

// The spire and bridges in one cell.
fn spire_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, generations: u32, least: f32) -> Sample {
    let salt = spire_forest_salt(r);
    let tips = spire_forest_tips(r);
    let size_y = regions[r].frames[SPIRE_FOREST_STANDS].size.y;
    let rr = roll(index, salt ^ 0x1u);
    // Each stretch its own height in its cell, and its own width.
    let height = size_y * (0.75 + 0.25 * roll(index, salt ^ 0x2u));
    var ring = SpireRing(spire_forest_shape(r), spire_forest_girth(r), spire_forest_count(r), spire_forest_out(r), spire_forest_size(r), spire_forest_rise(r));
    let width = min(half.x * 0.95 / (spire_reach(ring) * height), 1.0);
    let unit = height;
    ring.girth = ring.girth * width;
    let foot = vec3<f32>(0.0, -half.y, 0.0);
    let best = spire_rings(ring, (local - foot) / unit, generations, unit, least);
    let generation = best.y / f32(max(generations, 2u) - 1u);
    let lit = windows(local, 30.0, select(0.0, 1.0, rr < 0.3)) * 0.2 * (1.0 - generation);
    var tip = 0.0;
    if tips && u32(best.y) + 1u == generations {
        tip = 0.5;
    }
    var nearest = Sample(best.x, 0.25 + 0.35 * rr + 0.35 * generation, max(lit, tip));
    // A bridge to the next spire along x, now and then.
    for (var side = -1; side <= 1; side += 2) {
        var edge = index.x;
        if side > 0 {
            edge = index.x + 1;
        }
        let span = vec3<i32>(edge, index.y, index.z);
        if roll(span, salt ^ 0xB1Du) > 0.12 {
            continue;
        }
        let centre = vec3<f32>(f32(side) * half.x * 0.6, (roll(span, salt ^ 0x41u) - 0.5) * size_y * 0.6, 0.0);
        let bridge = city_block(local, centre, vec3<f32>(half.x * 0.4, max(5.0, least), max(8.0, least)));
        nearest = sample_or(nearest, Sample(bridge, 0.6, 0.2));
    }
    return nearest;
}

fn spire_forest_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let girth = spire_forest_girth(r);
    let size = spire_forest_size(r);
    // A forest grown larger as many more generations as bring its finest
    // spires back to their authored size.
    let most = min(spire_forest_most(r) + grown_levels(spire_forest_grow(r), 1.0 / size), SPIRE_DEPTH);
    let least = cell * 1.1;
    var generations = 1u;
    var thick = regions[r].frames[SPIRE_FOREST_STANDS].size.y * girth;
    while generations < most && thick * size > cell * 1.2 {
        generations += 1u;
        thick *= size;
    }
    let c = celled_in(r, SPIRE_FOREST_STANDS, p);
    let own = spire_piece(r, c.index, c.local, c.half, generations, least);
    let across = spire_piece(r, c.next, c.across, c.half, generations, least);
    return celled_join(c, own, across);
}
