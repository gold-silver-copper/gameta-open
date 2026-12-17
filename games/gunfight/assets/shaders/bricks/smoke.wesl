import package::shaders::bricks::data::{SMOKE_HEAD, smoke, view};
// ---- the smoke: the simulation's air, cell by cell ----
//
// The simulation's air (`sim::air::Extinction`): cells a quarter metre a
// side in blocks of `SMOKE_SIDE`³, each cell's code a byte (four to a
// word): 0 none, else how much light it takes, the faintest the air keeps
// times 2 to the (code − 1) / `SMOKE_STEPS` (read off a float's bits, as
// the simulation reads it). Its header (`SMOKE_HEAD` words): the least
// block of its box, its blocks across, along and up, the faintest (per
// m), and where the codes begin (words); then each block's slot over the
// box (0 none, else 1 + its slot); then each column of blocks' heights it
// holds anything between (`column_held`).

// The cell's side (m): the simulation's (`air::CELL_M`), in mm.
const SMOKE_CELL_M: f32 = f32(constants::SMOKE_CELL_MM) / 1000.0;
const SMOKE_SIDE: u32 = constants::SMOKE_SIDE;
const SMOKE_STEPS: f32 = f32(constants::SMOKE_STEPS);

fn air_lo() -> vec3<i32> {
    return vec3<i32>(bitcast<i32>(smoke[0]), bitcast<i32>(smoke[1]), bitcast<i32>(smoke[2]));
}

fn air_n() -> vec3<u32> {
    return vec3<u32>(smoke[3], smoke[4], smoke[5]);
}

// Block `block`'s slot (0 none held there).
fn smoke_slot(block: vec3<i32>) -> u32 {
    return slot_in(block, air_lo(), air_n());
}

// Block `block`'s slot in the box from block `lo`, `n` a side.
fn slot_in(block: vec3<i32>, lo: vec3<i32>, n: vec3<u32>) -> u32 {
    let r = block - lo;
    if any(r < vec3<i32>(0)) || any(vec3<u32>(r) >= n) {
        return 0u;
    }
    return smoke[SMOKE_HEAD + (u32(r.z) * n.y + u32(r.y)) * n.x + u32(r.x)];
}

// The block a cell (in cells from the world's corner) is in.
fn block_of(c: vec3<i32>) -> vec3<i32> {
    return vec3<i32>(floor(vec3<f32>(c) / f32(SMOKE_SIDE)));
}

// How much light the air takes per metre in cell `c` (in cells from the
// world's corner) of the block in `slot` (`block`; not 0).
fn cell_sigma(slot: u32, block: vec3<i32>, c: vec3<i32>) -> f32 {
    let l = vec3<u32>(c - block * i32(SMOKE_SIDE));
    let i = (slot - 1u) * SMOKE_SIDE * SMOKE_SIDE * SMOKE_SIDE + (l.z * SMOKE_SIDE + l.y) * SMOKE_SIDE + l.x;
    let code = (smoke[smoke[7] + i / 4u] >> ((i % 4u) * 8u)) & 255u;
    if code == 0u {
        return 0.0;
    }
    let octaves = f32(code - 1u) / SMOKE_STEPS;
    return bitcast<f32>(smoke[6]) * bitcast<f32>(u32(max((octaves + 127.0) * 8388608.0, 0.0)));
}

// How much light the air takes per metre at `p` (m): its cell's.
fn smoke_sigma(p: vec3<f32>) -> f32 {
    if view.n_clouds == 0u {
        return 0.0;
    }
    let c = vec3<i32>(floor(p / SMOKE_CELL_M));
    let block = block_of(c);
    let slot = smoke_slot(block);
    if slot == 0u {
        return 0.0;
    }
    return cell_sigma(slot, block, c);
}

// A walk over the columns of the air's blocks a line crosses, across and
// along (from the box's corner): the column it is in, which way it steps
// along each, where (in the line's own measure) it next crosses into the
// next column along each, and how far apart those are.
struct Columns {
    c: vec2<i32>,
    step: vec2<i32>,
    next: vec2<f32>,
    inv: vec2<f32>,
}

// The walk over the columns the line from `a` along `d` (m) crosses, from
// `t0` on.
fn columns_from(a: vec2<f32>, d: vec2<f32>, t0: f32) -> Columns {
    let block_m = SMOKE_CELL_M * f32(SMOKE_SIDE);
    let p = (a + d * t0) / block_m - vec2<f32>(air_lo().xy);
    let way = d / block_m;
    let step = vec2<i32>(select(-1, 1, way.x > 0.0), select(-1, 1, way.y > 0.0));
    let c = vec2<i32>(floor(p));
    let bound = vec2<f32>(c + max(step, vec2<i32>(0)));
    let flat = way == vec2<f32>(0.0);
    let next = select(t0 + (bound - p) / way, vec2<f32>(3.4e38), flat);
    let inv = select(1.0 / abs(way), vec2<f32>(3.4e38), flat);
    return Columns(c, step, next, inv);
}

// On to the next column; where the line leaves the one it was in.
fn columns_next(w: ptr<function, Columns>) -> f32 {
    let t = min((*w).next.x, (*w).next.y);
    if (*w).next.x < (*w).next.y {
        (*w).c.x += (*w).step.x;
        (*w).next.x += (*w).inv.x;
    } else {
        (*w).c.y += (*w).step.y;
        (*w).next.y += (*w).inv.y;
    }
    return t;
}

// The heights (m) column `c` (from the corner of the box: `lo`, `n`
// blocks) holds anything between: x not under y, none.
fn column_held(c: vec2<i32>, lo: vec3<i32>, n: vec3<u32>) -> vec2<f32> {
    if any(c < vec2<i32>(0)) || any(vec2<u32>(c) >= n.xy) {
        return vec2<f32>(0.0);
    }
    let word = smoke[SMOKE_HEAD + n.x * n.y * n.z + u32(c.y) * n.x + u32(c.x)];
    let ground = f32(lo.z * i32(SMOKE_SIDE));
    return (ground + vec2<f32>(f32(word & 0xffffu), f32(word >> 16u))) * SMOKE_CELL_M;
}

// How much light comes through the air from `a` to `b` (m, 0 to 1): its
// box crossed half a cell at a time, sampled only where the line crosses
// a column of blocks within the heights it holds anything at (as
// `air::Extinction::depth`).
fn transmit(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let d = b - a;
    let len = length(d);
    if len < 1e-6 || view.n_clouds == 0u {
        return 1.0;
    }
    let block_m = SMOKE_CELL_M * f32(SMOKE_SIDE);
    let lo_b = air_lo();
    let lo = vec3<f32>(lo_b) * block_m;
    let n = air_n();
    let hi = lo + vec3<f32>(n) * block_m;
    let inv = 1.0 / select(d, vec3<f32>(1e-9), abs(d) < vec3<f32>(1e-9));
    let u = (lo - a) * inv;
    let v = (hi - a) * inv;
    let t0 = max(max(min(u.x, v.x), min(u.y, v.y)), max(min(u.z, v.z), 0.0));
    let t1 = min(min(max(u.x, v.x), max(u.y, v.y)), min(max(u.z, v.z), 1.0));
    if t0 >= t1 {
        return 1.0;
    }
    let steps = max(u32(ceil((t1 - t0) * len / (SMOKE_CELL_M * 0.5))), 1u);
    let dt = (t1 - t0) / f32(steps);
    var sum = 0.0;
    var w = columns_from(a.xy, d.xy, t0);
    for (var k = 0u; k < n.x + n.y + 2u; k++) {
        let c = w.c;
        let out = columns_next(&w);
        let held = column_held(c, lo_b, n);
        if held.x < held.y {
            let foot = vec2<f32>(lo_b.xy + c) * block_m;
            let cu = (vec3<f32>(foot, held.x) - a) * inv;
            let cv = (vec3<f32>(foot + block_m, held.y) - a) * inv;
            let u0 = max(max(max(min(cu.x, cv.x), min(cu.y, cv.y)), min(cu.z, cv.z)), t0);
            let u1 = min(min(min(max(cu.x, cv.x), max(cu.y, cv.y)), max(cu.z, cv.z)), t1);
            if u0 <= u1 {
                // (A sample either side too: which column a sample at an
                // edge is in is its own to say.)
                let first = u32(max(ceil((u0 - t0) / dt - 0.5) - 1.0, 0.0));
                let last = min(u32(max(floor((u1 - t0) / dt - 0.5) + 1.0, 0.0)), steps - 1u);
                // (Each block's slot looked up once.)
                var at = vec3<i32>(0);
                var slot = 0u;
                for (var s = first; s <= last; s++) {
                    let cell = vec3<i32>(floor((a + d * (t0 + (f32(s) + 0.5) * dt)) / SMOKE_CELL_M));
                    let block = block_of(cell);
                    if any(block.xy - lo_b.xy != c) {
                        continue;
                    }
                    if s == first || any(block != at) {
                        at = block;
                        slot = slot_in(block, lo_b, n);
                    }
                    if slot != 0u {
                        sum += cell_sigma(slot, block, cell);
                    }
                }
            }
        }
        if out >= t1 {
            break;
        }
    }
    return exp(-sum * dt * len);
}

// Where along the segment from `a` to `b` (m, 0 to 1) it is within the
// air's box: from x to y (none, x not under y).
fn smoke_span(a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    if view.n_clouds == 0u {
        return vec2<f32>(1.0, 0.0);
    }
    let block_m = SMOKE_CELL_M * f32(SMOKE_SIDE);
    let lo = vec3<f32>(air_lo()) * block_m;
    let hi = lo + vec3<f32>(air_n()) * block_m;
    let d = b - a;
    let inv = 1.0 / select(d, vec3<f32>(1e-9), abs(d) < vec3<f32>(1e-9));
    let u = (lo - a) * inv;
    let v = (hi - a) * inv;
    let t0 = max(max(min(u.x, v.x), min(u.y, v.y)), max(min(u.z, v.z), 0.0));
    let t1 = min(min(max(u.x, v.x), max(u.y, v.y)), min(max(u.z, v.z), 1.0));
    return vec2<f32>(t0, t1);
}

// The air's top (m; 0 none): over it there is none.
fn clouds_top() -> f32 {
    if view.n_clouds == 0u {
        return 0.0;
    }
    return f32(air_lo().z + i32(air_n().z)) * SMOKE_CELL_M * f32(SMOKE_SIDE);
}
