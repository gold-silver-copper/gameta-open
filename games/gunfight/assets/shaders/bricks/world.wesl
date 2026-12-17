import package::shaders::bricks::data::{KE, NONE, R_BRICKS, R_BTOP, R_CHUNKS, R_HEAD, R_IDX, R_PAL, R_VTOP, d_slots, pool, s_slots, tables, view};
// ---- a record ----

fn pbyte(b: u32, off: u32, c: u32) -> u32 {
    return (pool[b + off + c / 4u] >> ((c % 4u) * 8u)) & 255u;
}

fn c_top(b: u32) -> u32 {
    return pool[b + R_HEAD] & 255u;
}

fn c_nchunks(b: u32) -> u32 {
    return (pool[b + R_HEAD] >> 16u) & 255u;
}

fn c_vtop(b: u32, c: u32) -> u32 {
    return pbyte(b, R_VTOP, c);
}

// The static chunk column `(cx, cy)`'s record (NONE: not built).
fn s_col(cx: i32, cy: i32) -> u32 {
    let px = cx - view.sg_x;
    let py = cy - view.sg_y;
    if px < 0 || py < 0 || u32(px) >= view.sg_w || u32(py) >= view.sg_h {
        return NONE;
    }
    let v = s_slots[u32(py) * view.sg_w + u32(px)];
    return select(v - 1u, NONE, v == 0u);
}

fn d_col(cx: i32, cy: i32) -> u32 {
    let px = cx - view.dg_x;
    let py = cy - view.dg_y;
    if px < 0 || py < 0 || u32(px) >= view.dg_w || u32(py) >= view.dg_h {
        return NONE;
    }
    let v = d_slots[u32(py) * view.dg_w + u32(px)];
    return select(v - 1u, NONE, v == 0u);
}

// Bits `lo..=hi` of a nibble.
fn window(lo: i32, hi: i32) -> u32 {
    if hi < lo || hi < 0 {
        return 0u;
    }
    let l = u32(max(lo, 0));
    return ((2u << u32(hi)) - 1u) & ~((1u << l) - 1u);
}

fn nibble(lo: u32, hi: u32, at: u32) -> u32 {
    if at < 32u {
        return (lo >> at) & 15u;
    }
    return (hi >> (at - 32u)) & 15u;
}

fn ones_below(lo: u32, hi: u32, b: u32) -> u32 {
    if b < 32u {
        return countOneBits(lo & ((1u << b) - 1u));
    }
    return countOneBits(lo) + countOneBits(hi & ((1u << (b - 32u)) - 1u));
}

fn index_bits(n: u32) -> u32 {
    if n <= 1u {
        return 0u;
    }
    if n == 2u {
        return 1u;
    }
    if n <= 4u {
        return 2u;
    }
    return 4u;
}

fn chunk_at(b: u32, zc: u32) -> u32 {
    return b + pool[b + R_CHUNKS] + 3u * zc;
}

fn brick_at(b: u32, n: u32) -> u32 {
    return b + pool[b + R_BRICKS] + 4u * n;
}

// The entry of voxel `v` of brick record `r` of column `b`.
fn entry(b: u32, r: u32, v: u32) -> u32 {
    let info = pool[r + 2u];
    let pal_start = info & 0xffffffu;
    let pal_len = (info >> 24u) & 0x7fu;
    let palb = b + pool[b + R_PAL] + pal_start;
    let bits = index_bits(pal_len);
    if bits == 0u {
        return pool[palb];
    }
    let at = v * bits;
    let w = at / 64u;
    let sh = at % 64u;
    let idx = b + pool[b + R_IDX] + 2u * (pool[r + 3u] + w);
    var word = 0u;
    if sh < 32u {
        word = pool[idx] >> sh;
    } else {
        word = pool[idx + 1u] >> (sh - 32u);
    }
    return pool[palb + (word & ((1u << bits) - 1u))];
}

// The highest solid voxel of voxel column `(x, y)` (0..16) of record `b`
// from `lo0` to `hi0` (already clamped to `c_vtop(b, x + 16*y) - 1`).
fn c_highest_to(b: u32, x: i32, y: i32, lo0: i32, hi: i32) -> KE {
    let lo = max(lo0, 0);
    if hi < lo {
        return KE(-1, 0u);
    }
    let bcol = u32(4 * ((x >> 2u) + 4 * (y >> 2u)));
    let vcol = u32(4 * ((x & 3) + 4 * (y & 3)));
    let n = i32(c_nchunks(b));
    for (var zc = min(hi >> 4u, n - 1); zc >= (lo >> 4u); zc--) {
        let ch = chunk_at(b, u32(zc));
        let mlo = pool[ch];
        let mhi = pool[ch + 1u];
        let base = zc * 4;
        let w = window(max(lo >> 2u, base) - base, min(hi >> 2u, base + 3) - base);
        var nib = nibble(mlo, mhi, bcol) & w;
        while nib != 0u {
            let bz = 31 - i32(countLeadingZeros(nib));
            nib = nib & ~(1u << u32(bz));
            let bb = bcol + u32(bz);
            let r = brick_at(b, pool[ch + 2u] + ones_below(mlo, mhi, bb));
            let vbase = (base + bz) * 4;
            let vw = window(max(lo, vbase) - vbase, min(hi, vbase + 3) - vbase);
            let vn = nibble(pool[r], pool[r + 1u], vcol) & vw;
            if vn != 0u {
                let vz = 31 - i32(countLeadingZeros(vn));
                return KE(vbase + vz, entry(b, r, vcol + u32(vz)));
            }
        }
    }
    return KE(-1, 0u);
}

// The highest solid voxel of voxel column `(x, y)` (0..16) of record `b`
// from `lo` to `hi` (map.rs `highest`).
fn c_highest(b: u32, x: i32, y: i32, lo0: i32, hi0: i32) -> KE {
    let hi = min(hi0, i32(c_vtop(b, u32(x + 16 * y))) - 1);
    return c_highest_to(b, x, y, lo0, hi);
}

// Whether voxel column `(x, y)` (0..16) of record `b` holds any solid voxel
// from `lo0` to `hi0` (no palette or entry decode: for shadow rays).
fn c_col_any(b: u32, x: i32, y: i32, lo0: i32, hi0: i32) -> bool {
    let hi = min(hi0, i32(c_vtop(b, u32(x + 16 * y))) - 1);
    let lo = max(lo0, 0);
    if hi < lo {
        return false;
    }
    let bcol = u32(4 * ((x >> 2u) + 4 * (y >> 2u)));
    let vcol = u32(4 * ((x & 3) + 4 * (y & 3)));
    let n = i32(c_nchunks(b));
    for (var zc = lo >> 4u; zc <= min(hi >> 4u, n - 1); zc++) {
        let ch = chunk_at(b, u32(zc));
        let mlo = pool[ch];
        let mhi = pool[ch + 1u];
        let base = zc * 4;
        let w = window(max(lo >> 2u, base) - base, min(hi >> 2u, base + 3) - base);
        var nib = nibble(mlo, mhi, bcol) & w;
        while nib != 0u {
            let bz = i32(firstTrailingBit(nib));
            nib = nib & ~(1u << u32(bz));
            let bb = bcol + u32(bz);
            let r = brick_at(b, pool[ch + 2u] + ones_below(mlo, mhi, bb));
            let vbase = (base + bz) * 4;
            let vw = window(max(lo, vbase) - vbase, min(hi, vbase + 3) - vbase);
            if (nibble(pool[r], pool[r + 1u], vcol) & vw) != 0u {
                return true;
            }
        }
    }
    return false;
}

fn c_btop(b: u32, bx: i32, by: i32) -> u32 {
    return pbyte(b, R_BTOP, u32(bx + 4 * by));
}

// Whether brick column `(bx, by)` holds a voxel from `lo` to `hi`.
fn c_any(b: u32, bx: i32, by: i32, lo0: i32, hi0: i32) -> bool {
    let hi = min(hi0, i32(pbyte(b, R_BTOP, u32(bx + 4 * by))) - 1);
    let lo = max(lo0, 0);
    if hi < lo {
        return false;
    }
    let bcol = u32(4 * (bx + 4 * by));
    let n = i32(c_nchunks(b));
    for (var zc = lo >> 4u; zc <= min(hi >> 4u, n - 1); zc++) {
        let ch = chunk_at(b, u32(zc));
        let base = zc * 4;
        let w = window(max(lo >> 2u, base) - base, min(hi >> 2u, base + 3) - base);
        if (nibble(pool[ch], pool[ch + 1u], bcol) & w) != 0u {
            return true;
        }
    }
    return false;
}

// ---- the ground (recipes.rs `ground`, scene.rs `Grounds::at`) ----

fn tf(i: u32) -> f32 {
    return bitcast<f32>(tables[i]);
}

// ---- the traversal (trace.rs) ----

fn face_normal(f: u32) -> vec2<f32> {
    switch f {
        case 1u: {
            return vec2<f32>(1.0, 0.0);
        }
        case 2u: {
            return vec2<f32>(-1.0, 0.0);
        }
        case 3u: {
            return vec2<f32>(0.0, 1.0);
        }
        case 4u: {
            return vec2<f32>(0.0, -1.0);
        }
        default: {
            return vec2<f32>(0.0, 0.0);
        }
    }
}

// ---- a tile (render.rs `Tile`) ----

fn eye() -> vec2<f32> {
    return vec2<f32>(view.eye_x, view.eye_y);
}
