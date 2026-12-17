// `hosted.rs` in WGSL: the containers of the worlds of bodies in open
// space -- belts, sky islands, sea stacks, tethers, rim walls.
//
// A container on a body-centred lattice takes two frames of its region
// (`GpuFrame::bcc` of its period, from `k`); one on columns over the
// ground takes one (`GpuFrame::columns` of its period). Heights in the
// world, where a container reads them, come from `world_y`.

// `hosted::jitter`.
fn hosted_jitter(id: vec3<i32>, salt: u32, most: f32) -> vec3<f32> {
    return vec3<f32>(
        hash_cell(id, salt ^ 0x71u) - 0.5,
        hash_cell(id, salt ^ 0x72u) - 0.5,
        hash_cell(id, salt ^ 0x73u) - 0.5,
    ) * (most * 2.0);
}

// `hosted::wrap`: into one period about 0.
fn hosted_wrap(v: f32, period: f32) -> f32 {
    return v - period * floor(v / period + 0.5);
}

// `hosted::noise`: smooth lumps, -1 to 1.
fn hosted_noise(q: vec3<f32>, wave: f32, seed: f32) -> f32 {
    let k = TAU / wave;
    let a = sin(q.x * k + seed) * sin(q.y * k + seed * 1.7) * sin(q.z * k + seed * 2.3);
    let k2 = k * 2.3;
    let b = sin(q.x * k2 - seed) * sin(q.y * k2 + seed * 0.6) * sin(q.z * k2 - seed * 1.1);
    return clamp(a * 0.7 + b * 0.3, -1.0, 1.0);
}

// `hosted::noise_slope`.
fn hosted_noise_slope(wave: f32) -> f32 {
    let k = TAU / wave;
    return sqrt(3.0) * k * (0.7 + 0.3 * 2.3);
}

// `hosted::rock`.
fn rock(q: vec3<f32>, radius: f32, rough: f32, wave: f32, squash: vec3<f32>, seed: f32) -> f32 {
    let s = q / squash;
    let d = length(s) - radius + rough * hosted_noise(s, wave, seed);
    return d / (1.0 + rough * hosted_noise_slope(wave)) * min3(squash);
}

// `hosted::taper`: a cone round a segment.
fn hosted_taper(q: vec3<f32>, a: vec3<f32>, b: vec3<f32>, ra: f32, rb: f32) -> f32 {
    let ab = b - a;
    let len = max(length(ab), 1e-4);
    let t = clamp(dot(q - a, ab) / (len * len), 0.0, 1.0);
    let rr = ra + (rb - ra) * t;
    let slant = abs((rb - ra) / len);
    return (length(q - (a + ab * t)) - rr) / sqrt(1.0 + slant * slant);
}

// `hosted::belt`'s rock in one head.
fn belt_head(h: Head, period: f32, share: f32, veins: f32, cell: f32, salt: u32) -> Sample {
    if hash_cell(h.id, salt ^ 0x5Au) > share {
        return AIR;
    }
    let reach = period * 0.46;
    let shift = period * 0.07;
    let local = h.local - hosted_jitter(h.id, salt, shift);
    let size = 0.6 + 0.4 * hash_cell(h.id, salt ^ 0x51u);
    let radius = (reach - shift * 1.8) * 0.85 * size;
    let squash = vec3<f32>(
        0.5 + 0.5 * hash_cell(h.id, salt ^ 0x1u),
        0.4 + 0.6 * hash_cell(h.id, salt ^ 0x2u),
        0.6 + 0.4 * hash_cell(h.id, salt ^ 0x3u),
    );
    let seed = hash_cell(h.id, salt ^ 0x4u) * 40.0;
    let wave = max(radius * 2.2, cell * 4.0);
    var d = rock(local, radius, radius * 0.35, wave, squash, seed);
    d = max(d, length(local) - (reach - shift * 1.8));
    var glow = 0.0;
    if hash_cell(h.id, salt ^ 0x6u) < 0.35 {
        let vein = hosted_noise(local + vec3<f32>(seed), max(radius * 1.2, cell * 6.0), seed);
        glow = clamp(1.0 - abs(vein) / 0.04, 0.0, 1.0) * veins;
    }
    return Sample(d, 0.2 + 0.4 * size, glow);
}

// `hosted::belt`, on frames `k` and `k + 1`.
fn belt(r: u32, k: u32, p: vec3<f32>, period: f32, share: f32, veins: f32, cell: f32, salt: u32) -> Sample {
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, k, grid, p, period, salt, true, period * 0.46);
        nearest = head_join(nearest, belt_head(h, period, share, veins, cell, salt), h);
    }
    return nearest;
}

// `hosted::islands`' island in one head.
fn sky_island_head(h: Head, period: f32, share: f32, cell: f32, salt: u32) -> Sample {
    if hash_cell(h.id, salt ^ 0x5Au) > share {
        return AIR;
    }
    let shift = period * 0.08;
    let local = h.local - hosted_jitter(h.id, salt, shift);
    let reach = period * 0.46 - shift * 1.8;
    let size = 0.6 + 0.4 * hash_cell(h.id, salt ^ 0x51u);
    let across = reach * 0.72 * size;
    let top = across * 0.2;
    let seed = hash_cell(h.id, salt ^ 0x4u) * 40.0;
    let wave = max(across * 0.7, cell * 4.0);
    let body = max(rock(local, across, across * 0.12, wave, vec3<f32>(1.0, 0.6, 1.0), seed), local.y - top);
    let spire = hosted_taper(
        local,
        vec3<f32>(0.0, -across * 0.2, 0.0),
        vec3<f32>(0.0, -reach * 0.9, 0.0),
        across * 0.6,
        cell * 0.6,
    );
    let d = max(min(body, spire), length(local) - reach);
    var grass = 0.25;
    if local.y > top - max(cell * 2.0, 6.0) {
        grass = 0.6;
    }
    return sample_new(d, grass);
}

// `hosted::islands`, on frames `k` and `k + 1`.
fn sky_islands(r: u32, k: u32, p: vec3<f32>, period: f32, share: f32, cell: f32, salt: u32) -> Sample {
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, k, grid, p, period, salt, false, period * 0.46);
        nearest = head_join(nearest, sky_island_head(h, period, share, cell, salt), h);
    }
    return nearest;
}

// The columns about a point (`hosted::columns`): its column's cell on frame
// `k` (`GpuFrame::columns`) and the point local to its axis.
struct Columns {
    index: vec3<i32>,
    local: vec3<f32>,
}

fn columns_in(r: u32, k: u32, p: vec3<f32>) -> Columns {
    let c = cell_in(r, k, vec3<f32>(p.x, 0.0, p.z));
    return Columns(vec3<i32>(c.index.x, 0, c.index.z), vec3<f32>(c.local.x, world_y(r, p.y), c.local.z));
}

// What `hosted::columns` starts from: nothing nearer than the ring of
// columns' edge.
fn columns_start(c: Columns, period: f32) -> Sample {
    return sample_new(period * 1.5 - max(abs(c.local.x), abs(c.local.z)), 0.5);
}

// `hosted::stacks`' piece in one column.
fn stack_piece(column: vec3<i32>, local: vec3<f32>, period: f32, share: f32, wrecks: f32, cell: f32, salt: u32) -> Sample {
    let rolled = hash_cell(column, salt ^ 0x5Au);
    if rolled > share + wrecks {
        return AIR;
    }
    let reach = period * 0.42;
    let centre = vec3<f32>(
        (hash_cell(column, salt ^ 0x1u) - 0.5) * (period - reach * 2.0),
        0.0,
        (hash_cell(column, salt ^ 0x2u) - 0.5) * (period - reach * 2.0),
    );
    let q = local - centre;
    let seed = hash_cell(column, salt ^ 0x4u) * 40.0;
    var d: f32;
    if rolled > share {
        let lean = quat_mul(
            quat_y(hash_cell(column, salt ^ 0x7u) * 6.3),
            quat_x(0.06 + 0.08 * hash_cell(column, salt ^ 0x8u)),
        );
        let half = vec3<f32>(reach * 0.3, 1400.0, reach * 0.14);
        let h = hash_cell(column, salt ^ 0x9u) * 1200.0 - 600.0;
        d = cuboid(quat_rotate(quat_inverse(lean), q - vec3<f32>(0.0, h - half.y, 0.0)), half);
    } else {
        let radius = reach * (0.25 + 0.55 * hash_cell(column, salt ^ 0x3u));
        let thin = 1.0 / (1.0 + max(q.y / 2400.0, 0.0));
        let rr = max(radius * thin, cell * 0.6);
        let wave = max(radius * 1.4, cell * 4.0);
        let rough = rr * 0.15;
        let slope = 0.1;
        d = (length(q.xz) - rr + rough * hosted_noise(q, wave, seed))
            / (1.0 + rough * hosted_noise_slope(wave) + slope);
    }
    var lamp = 0.0;
    if rolled <= share && hash_cell(column, salt ^ 0xBu) < 0.2 {
        let height = (hash_cell(column, salt ^ 0xCu) - 0.5) * 900.0;
        lamp = clamp(1.0 - abs(q.y - height) / (cell * 3.0), 0.0, 1.0);
    }
    return Sample(d, 0.15 + 0.3 * hash_cell(column, salt ^ 0xDu), lamp);
}

// `hosted::stacks`, its columns on frame `k`.
fn stacks(r: u32, k: u32, p: vec3<f32>, period: f32, share: f32, wrecks: f32, cell: f32, salt: u32) -> Sample {
    let c = columns_in(r, k, p);
    var nearest = columns_start(c, period);
    for (var dx = -1; dx <= 1; dx++) {
        for (var dz = -1; dz <= 1; dz++) {
            let column = vec3<i32>(c.index.x + dx, 0, c.index.z + dz);
            let at = vec3<f32>(c.local.x - f32(dx) * period, c.local.y, c.local.z - f32(dz) * period);
            nearest = sample_or(nearest, stack_piece(column, at, period, share, wrecks, cell, salt));
        }
    }
    return nearest;
}

// `hosted::Tethers`.
struct Tethers {
    period: f32,
    radius: f32,
    rings: f32,
    climbers: bool,
    decks: f32,
    broken: bool,
    trusses: f32,
}

// `hosted::tethers`' piece in one column.
fn tether_piece(column: vec3<i32>, local: vec3<f32>, how: Tethers, cell: f32, salt: u32) -> Sample {
    let reach = how.period * 0.45;
    let len = how.rings * 4.0;
    var q = local;
    var index = column;
    var ends = INF;
    if how.broken {
        let step = floor(q.y / len);
        index.y = i32(step);
        q.y -= (step + 0.5) * len;
        ends = len * 0.5 - abs(q.y) + len * 0.08;
        let lean = quat_mul(
            quat_z((hash_cell(index, salt ^ 0x1u) - 0.5) * 0.3),
            quat_x((hash_cell(index, salt ^ 0x2u) - 0.5) * 0.3),
        );
        q = quat_rotate(lean, q);
    }
    let rr = how.radius;
    if rr < cell * 0.6 {
        return AIR;
    }
    var half = 1.0e9;
    if how.broken {
        half = len * 0.38;
    }
    let cable = cylinder_y(q, rr, half);
    let y = hosted_wrap(q.y, how.rings);
    let ring = max(torus_y(vec3<f32>(q.x, y, q.z), rr * 2.4, max(rr * 0.45, cell * 0.6)), abs(q.y) - half);
    var d = min(cable, ring);
    if how.climbers {
        let every = how.rings * 3.0;
        let cy = hosted_wrap(q.y + how.rings * 1.3, every);
        let turn = hash_cell(index, salt ^ 0x3u) * 6.3;
        let side = vec3<f32>(cos(turn), 0.0, sin(turn)) * (rr * 1.5);
        let car = cuboid(vec3<f32>(q.x, cy, q.z) - side, vec3<f32>(rr * 0.5, rr * 1.1, rr * 0.5));
        d = min(d, car);
    }
    if how.decks > 0.0 {
        let dy = hosted_wrap(q.y + how.decks * 0.37, how.decks);
        let inner = rr * 3.0;
        let outer = reach * 0.85;
        let flat = length(q.xz);
        let thick = max(8.0, cell * 0.6);
        let a2 = vec2<f32>(abs(flat - (outer + inner) * 0.5) - (outer - inner) * 0.5, abs(dy) - thick);
        let deck = length(max(a2, vec2<f32>(0.0))) + min(max(a2.x, a2.y), 0.0);
        let slot = TAU / 8.0;
        let a = round_away(atan2(q.z, q.x) / slot) * slot;
        let w = quat_rotate(quat_y(a), vec3<f32>(q.x, dy, q.z));
        let tall = 120.0;
        let tower = cuboid(w - vec3<f32>(outer * 0.6, thick + tall * 0.5, 0.0), vec3<f32>(22.0, tall * 0.5, 22.0));
        d = min(d, min(deck, tower));
    }
    var lit = 0.0;
    if ring < cell * 1.5 {
        lit = clamp(1.0 - abs(y) / (rr * 0.5), 0.0, 1.0) * 0.9;
    }
    return Sample(min(d, ends), 0.45, lit);
}

// `hosted::tethers`, its columns on frame `k`.
fn tethers(r: u32, k: u32, p: vec3<f32>, how: Tethers, cell: f32, salt: u32) -> Sample {
    let c = columns_in(r, k, p);
    var field = columns_start(c, how.period);
    for (var dx = -1; dx <= 1; dx++) {
        for (var dz = -1; dz <= 1; dz++) {
            let column = vec3<i32>(c.index.x + dx, 0, c.index.z + dz);
            let at = vec3<f32>(c.local.x - f32(dx) * how.period, c.local.y, c.local.z - f32(dz) * how.period);
            field = sample_or(field, tether_piece(column, at, how, cell, salt));
        }
    }
    if how.trusses > 0.0 {
        let y = hosted_wrap(c.local.y, how.trusses);
        let rr = max(how.radius * 0.4, cell * 0.6);
        let along_x = length(vec2<f32>(c.local.z, y)) - rr;
        let along_z = length(vec2<f32>(c.local.x, y)) - rr;
        field = sample_or(field, sample_new(min(along_x, along_z), 0.35));
    }
    return field;
}

// `hosted::walls`, across the columns of frame `k`.
fn walls(r: u32, k: u32, p: vec3<f32>, period: f32, thick: f32, arch: f32, cell: f32) -> Sample {
    let c = columns_in(r, k, p);
    let x = c.local.x;
    let y = c.local.y;
    let z = c.local.z;
    let step = 400.0;
    let tier = floor(y / step);
    var wall = INF;
    for (var n = -1; n <= 1; n++) {
        let t = tier + f32(n);
        let width = max(thick * (1.0 - 0.18 * rem_euclid(t, 4.0)), cell * 1.2);
        let slab = vec2<f32>(abs(x) - width * 0.5, abs(y - (t + 0.5) * step) - step * 0.5);
        wall = min(wall, length(max(slab, vec2<f32>(0.0))) + min(max(slab.x, slab.y), 0.0));
    }
    let ay = hosted_wrap(y + 800.0, 1600.0);
    let tunnel = length(vec2<f32>(z, ay)) - arch * 0.5;
    let d = max(wall, -tunnel);
    let crest = abs(y - (tier + 1.0) * step);
    var glow = 0.0;
    if d < cell * 2.0 {
        glow = clamp(1.0 - crest / (cell * 2.0), 0.0, 1.0) * 0.6;
    }
    let others = period - abs(x) - thick * 0.5;
    return Sample(min(d, others), 0.3 + 0.1 * rem_euclid(tier, 3.0), glow);
}
