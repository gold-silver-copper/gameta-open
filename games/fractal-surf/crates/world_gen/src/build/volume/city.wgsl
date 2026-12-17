// `city.rs` in WGSL: a grid of cells each holding its own piece, and the
// shapes the pieces are built of.
//
// `city::celled` is split as `volume::heads` is (`volume.wgsl`):
// `celled_in` finds the point's own cell and the one across its nearest
// face, the world works out its piece in each, and `celled_join` keeps
// what `celled` keeps:
//
//     let c = celled_in(r, 0u, p);
//     let own = my_piece(c.index, c.local);
//     let across = my_piece(c.next, c.across);
//     return celled_join(c, own, across);

// `city::roll`.
fn roll(index: vec3<i32>, salt: u32) -> f32 {
    return hash_cell(index, salt);
}

// The two cells `celled` asks of a point: its own and the one across its
// nearest face, each with the point in its frame, and the bound on every
// other cell.
struct Celled {
    index: vec3<i32>,
    local: vec3<f32>,
    next: vec3<i32>,
    across: vec3<f32>,
    half: vec3<f32>,
    others: f32,
}

// The cells of frame `k` of region `r` (its size the grid's) about `p`.
fn celled_in(r: u32, k: u32, p: vec3<f32>) -> Celled {
    let size = regions[r].frames[k].size.xyz;
    let half = size * 0.5;
    let c = cell_in(r, k, p);
    let gaps = half - abs(c.local);
    var axis = 2;
    if gaps.x <= gaps.y && gaps.x <= gaps.z {
        axis = 0;
    } else if gaps.y <= gaps.z {
        axis = 1;
    }
    var side = 1;
    if c.local[axis] < 0.0 {
        side = -1;
    }
    var next = c.index;
    next[axis] += side;
    var step = vec3<f32>(0.0);
    step[axis] = size[axis] * f32(side);
    var others = half[axis] + abs(c.local[axis]);
    for (var b = 0; b < 3; b++) {
        if b != axis {
            others = min(others, gaps[b]);
        }
    }
    return Celled(c.index, c.local, next, c.local - step, half, others);
}

// A piece's sample cut to its cell.
fn celled_clip(s: Sample, local: vec3<f32>, half: vec3<f32>) -> Sample {
    let faces = min3(half - abs(local));
    return Sample(max(s.d, -faces), s.tone, s.glow);
}

// What `celled` keeps of the two cells' pieces.
fn celled_join(c: Celled, own: Sample, across: Sample) -> Sample {
    let nearest = sample_or(celled_clip(own, c.local, c.half), celled_clip(across, c.across, c.half));
    return Sample(min(nearest.d, c.others), nearest.tone, nearest.glow);
}

// `city::block`: a box of half-extents `half` about `centre`.
fn city_block(p: vec3<f32>, centre: vec3<f32>, half: vec3<f32>) -> f32 {
    return cuboid(p - centre, half);
}

// `city::capsule`.
fn capsule(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    return segment(p, a, b) - r;
}

// `city::taper`: a round shaft along y from `y0` to `y1`.
fn city_taper(p: vec3<f32>, y0: f32, y1: f32, r0: f32, r1: f32) -> f32 {
    let h = max(y1 - y0, 1e-3);
    let t = clamp((p.y - y0) / h, 0.0, 1.0);
    let slope = (r0 - r1) / h;
    let across = (length(p.xz) - (r0 + (r1 - r0) * t)) / sqrt(1.0 + slope * slope);
    return max(across, max(y0 - p.y, p.y - y1));
}

// `city::wheel`: a wheel on edge, its axle along x.
fn wheel(p: vec3<f32>, big: f32, small: f32, width: f32, spokes: u32) -> f32 {
    let r = length(p.yz);
    let rim2 = vec2<f32>(abs(r - big) - small, abs(p.x) - width);
    let rim = length(max(rim2, vec2<f32>(0.0))) + min(max(rim2.x, rim2.y), 0.0);
    let wedge = TAU / f32(max(spokes, 1u));
    let angle = rem_euclid(atan2(p.z, p.y), wedge) - wedge * 0.5;
    let u = r * cos(angle);
    let v = abs(r * sin(angle));
    let spoke = cuboid(vec3<f32>(u - big * 0.5, p.x, v), vec3<f32>(big * 0.5, width * 0.6, small * 0.5));
    let hub = cylinder_y(vec3<f32>(p.y, p.x, p.z), small * 1.6, width * 1.4);
    return min(rim, min(spoke, hub));
}

// `city::turn_y`.
fn turn_y(p: vec3<f32>, angle: f32) -> vec3<f32> {
    return quat_rotate(quat_y(angle), p);
}

// `city::windows`: how much a storey's face glows in bands.
fn windows(p: vec3<f32>, height: f32, lit: f32) -> f32 {
    let floor_at = rem_euclid(p.y / height + 0.5, 1.0);
    let band = clamp(1.0 - abs(floor_at - 0.5) * 4.0, 0.0, 1.0);
    return band * lit;
}
