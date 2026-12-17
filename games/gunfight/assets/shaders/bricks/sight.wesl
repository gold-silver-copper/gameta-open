import package::shaders::bricks::arith::{div_euclid};
import package::shaders::bricks::data::{F_UNDER, F_XNEG, F_XPOS, F_YNEG, F_YPOS, MATERIAL_WORDS, NONE, TAU, THING, T_MATERIALS, paints, pool, sight, sight_cols, tables, view};
import package::shaders::bricks::smoke::{clouds_top};
import package::shaders::bricks::world::{brick_at, c_nchunks, c_vtop, chunk_at, d_col, entry, nibble, ones_below, s_col};
// ---- what the player's eyes see: a volume, in 3D ----
//
// The player's eyes see by the rule every pair of eyes sees by
// (`sim::sight`, last-bevy:docs/one-truth.md §4.3.2): a point is seen as much as it
// lies within the view (`view_share`, the bots' `View::share`), if the
// straight line from the eyes to it meets no matter first, times how lit
// it is for how far off, times the light through the air; nothing under
// the least contrast (`pixel.wesl`'s `seen_share`). The simulation asks it
// of a body's few points on the CPU; here it is asked of every face the
// picture shows, and the line of sight is answered for all of them at once:
//
// Each frame, from the eyes, which cells of air over the frame are in
// their line of sight: for each cell the sight pass looks over (a column
// `sight_cell` voxel columns a side: two at the play zoom), a bit for each band of height (`sight_band` voxels,
// `SIGHT_BANDS` of them from the ground up), set where the straight line
// from the eyes to the middle of that cell of air meets nothing on the way.
// What each cell holds is laid out first (`sight_col`); then a ray goes
// from the eyes to each cell round the region's edge, walking the cells it
// crosses outward, a workgroup a ray and a thread a stretch of it. Each
// keeps which ways up and down it is already stopped (`SLOPE_BINS` bins of
// the slope, height over distance, finer as it goes further out); at each
// cell it first marks the bands still open there as in sight, then stops
// the slopes the cell's solid voxels span: every matter's (the standing
// world's, things', bodies' living and dead, what they hold and wear, the
// items on the floor) but the player's own and what light passes (what is
// clear, and the effects drawn that are no matter: flashes, tracers,
// flying bits, drops). Nothing is a heightfield: a hole shot through a
// wall at some height, a doorway's lintel, the gap under a table leave
// their slopes open. A face is seen where the air it looks into is
// (`sight_air`), so the front of a wall is seen whole, its top too, and
// what lies low (a body on the ground) is not hidden by its own nearer
// parts.

const SIGHT_BANDS: u32 = 12u;

// The bins of slope (height over distance) a ray keeps stopped or open:
// spread evenly over the slopes the bands can still be seen at from where
// the ray is (from `−reach / d0` to `reach / d0`, `reach` the furthest a
// band is above or below the eyes): each time the ray goes twice as far
// out, those slopes are half as steep, and the bins the middle half of
// what they were, each split in two. So a bin is never more than some
// three voxels of height where it is looked at (`2 reach / 128` at `d0`,
// twice that at `2 d0`).
const SLOPE_BINS: i32 = 128;

// The eyes (voxels), snapped to quarters of a voxel (`gpu/mod.rs`).
fn eye_v() -> vec3<f32> {
    return vec3<f32>(view.sight_x, view.sight_y, view.sight_z);
}

// The eyes in the sight's cells across and along (`sight_cell` voxel
// columns a side: the drawing's pixel, so sight is as fine as the picture
// shows), their height in voxels.
fn eye_c() -> vec3<f32> {
    return vec3<f32>(view.sight_x / f32(view.sight_cell), view.sight_y / f32(view.sight_cell), view.sight_z);
}

// Where cell `(x, y)` keeps its bands, if within the sight's region.
fn sight_index(x: i32, y: i32) -> i32 {
    let px = x - view.sr_x;
    let py = y - view.sr_y;
    if px < 0 || py < 0 || u32(px) >= view.sr_w || u32(py) >= view.sr_h {
        return -1;
    }
    return py * i32(view.sr_w) + px;
}

// Whether light goes through moving voxel entry `e`: owner `skip`'s (its
// number + 1; 0 none: the player's own body hides nothing from its eyes),
// an effect's (drawn, no matter: its solid's mark, `pack.rs`), a thing's
// voxel of what is clear (its material's: glass).
fn sight_passes(e: u32, skip: u32) -> bool {
    if (e & THING) == 0u {
        let n = (e >> 1u) - 1u;
        if n >= view.n_paints {
            return false;
        }
        let p = paints[n];
        return (skip != 0u && p.owner == skip) || p.passes != 0u;
    }
    let w = e & ~THING;
    let slot = ((w >> 16u) & 0x7fffu) - 1u;
    let m = (w >> 8u) & 255u;
    return tables[T_MATERIALS + m * MATERIAL_WORDS + 13u] != 0u;
}

// Whether light goes through still voxel entry `e`: what is clear (its
// material's: a pane), as through a thing's (`sight_passes`).
fn still_passes(e: u32) -> bool {
    let m = (e >> 8u) & 255u;
    return tables[T_MATERIALS + m * MATERIAL_WORDS + 13u] != 0u;
}

// The solid voxels of column `(x, y)` of record `b` from the ground up, a
// bit each (the first 96); of what moves (`moving`), not owner `skip`'s
// (its number + 1; 0 none), nor what light goes through (`sight_passes`;
// the still map's, in a brick marked as holding a pane: `still_passes`).
fn column_bits(b: u32, x: i32, y: i32, moving: bool, skip: u32) -> Column {
    var bits = vec3<u32>(0u);
    var matter = false;
    let bcol = u32(4 * ((x >> 2u) + 4 * (y >> 2u)));
    let vcol = u32(4 * ((x & 3) + 4 * (y & 3)));
    let n = min(c_nchunks(b), 6u);
    for (var zc = 0u; zc < n; zc++) {
        let ch = chunk_at(b, zc);
        let mlo = pool[ch];
        let mhi = pool[ch + 1u];
        var nib = nibble(mlo, mhi, bcol);
        while nib != 0u {
            let bz = firstTrailingBit(nib);
            nib = nib & ~(1u << bz);
            let r = brick_at(b, pool[ch + 2u] + ones_below(mlo, mhi, bcol + bz));
            var vn = nibble(pool[r], pool[r + 1u], vcol);
            let vbase = (zc * 4u + bz) * 4u;
            if moving {
                var kept = 0u;
                for (var v = 0u; v < 4u; v++) {
                    let e = entry(b, r, vcol + v);
                    if ((vn >> v) & 1u) == 1u && !sight_passes(e, skip) {
                        kept |= 1u << v;
                        matter = matter || !a_body(e);
                    }
                }
                vn = kept;
            } else if (pool[r + 2u] >> 31u) == 1u {
                var kept = 0u;
                for (var v = 0u; v < 4u; v++) {
                    if ((vn >> v) & 1u) == 1u && !still_passes(entry(b, r, vcol + v)) {
                        kept |= 1u << v;
                    }
                }
                vn = kept;
            }
            if vn != 0u && vbase < 96u {
                bits[vbase / 32u] |= vn << (vbase % 32u);
                matter = matter || !moving;
            }
        }
    }
    return Column(bits, matter);
}

// A column's solid voxels, and whether any is more than a person's body.
struct Column {
    bits: vec3<u32>,
    matter: bool,
}

// Whether moving voxel entry `e` is a person's body (a painted voxel of an
// owner's), living or dead: what hides who stands behind it, but not the
// ground and walls there (`fog.behind`).
fn a_body(e: u32) -> bool {
    if (e & THING) != 0u {
        return false;
    }
    let n = (e >> 1u) - 1u;
    return n < view.n_paints && paints[n].owner != 0u;
}

// The bits of bins `lo` to `hi` (inclusive, clamped to the mask) in word
// `w` of a mask.
fn bins_in(w: u32, lo: i32, hi: i32) -> u32 {
    let a = max(lo, i32(w) * 32);
    let b = min(hi, i32(w) * 32 + 31);
    if a > b {
        return 0u;
    }
    let n = u32(b - a + 1);
    return select((1u << n) - 1u, 0xffffffffu, n == 32u) << u32(a - i32(w) * 32);
}

// Whether bin `bin` (0 to `SLOPE_BINS` − 1) is set in `m`.
fn bin_set(m: vec4<u32>, bin: i32) -> bool {
    let w = bin >> 5u;
    let word = select(select(m.x, m.y, w == 1), select(m.z, m.w, w == 3), w >= 2);
    return ((word >> u32(bin & 31)) & 1u) == 1u;
}

// The bins `lo` to `hi` (inclusive, clamped) of a mask.
fn bins(lo: i32, hi: i32) -> vec4<u32> {
    return vec4<u32>(bins_in(0u, lo, hi), bins_in(1u, lo, hi), bins_in(2u, lo, hi), bins_in(3u, lo, hi));
}

// Each bit of `x`'s low 16 twice, side by side.
fn doubled(x: u32) -> u32 {
    var v = x & 0xffffu;
    v = (v | (v << 8u)) & 0x00ff00ffu;
    v = (v | (v << 4u)) & 0x0f0f0f0fu;
    v = (v | (v << 2u)) & 0x33333333u;
    v = (v | (v << 1u)) & 0x55555555u;
    return v | (v << 1u);
}

// Solid voxels across the 2x2 sub-columns at even `(lx, ly)` in still
// chunk column `b`: all four sub-columns share one 4x4 brick and one 32-bit
// half of its occupancy word.
fn column_bits_still_2x2(b: u32, lx: i32, ly: i32) -> vec3<u32> {
    var bits = vec3<u32>(0u);
    let bcol = u32(4 * ((lx >> 2u) + 4 * (ly >> 2u)));
    let v0 = u32(4 * ((lx & 3) + 4 * (ly & 3)));
    let in_lo = v0 < 32u;
    let sh = v0 & 31u;
    let n = min(c_nchunks(b), 6u);
    for (var zc = 0u; zc < n; zc++) {
        let ch = chunk_at(b, zc);
        let mlo = pool[ch];
        let mhi = pool[ch + 1u];
        var nib = nibble(mlo, mhi, bcol);
        while nib != 0u {
            let bz = firstTrailingBit(nib);
            nib = nib & ~(1u << bz);
            let r = brick_at(b, pool[ch + 2u] + ones_below(mlo, mhi, bcol + bz));
            let word = select(pool[r + 1u], pool[r], in_lo);
            var vn = ((word >> sh) | (word >> (sh + 4u)) | (word >> (sh + 16u)) | (word >> (sh + 20u))) & 15u;
            if vn == 0u {
                continue;
            }
            if (pool[r + 2u] >> 31u) == 1u {
                var kept = 0u;
                let subs = array<u32, 4>(0u, 4u, 16u, 20u);
                for (var s = 0u; s < 4u; s++) {
                    let vc = v0 + subs[s];
                    let sn = (word >> (sh + subs[s])) & 15u;
                    if sn == 0u {
                        continue;
                    }
                    for (var v = 0u; v < 4u; v++) {
                        if ((sn >> v) & 1u) == 1u && !still_passes(entry(b, r, vc + v)) {
                            kept |= 1u << v;
                        }
                    }
                }
                vn = kept;
            }
            let vbase = (zc * 4u + bz) * 4u;
            if vn != 0u && vbase < 96u {
                bits[vbase / 32u] |= vn << (vbase % 32u);
            }
        }
    }
    return bits;
}

// The words of "anything stands here" bits a workgroup of the sight's
// first half makes.
var<workgroup> standing: array<atomic<u32>, 2>;

// The sight pass's first half: column `n` of the sight's region (its rows
// laid out a whole number of words long), thread `lid` of its workgroup:
// its solid voxels (the standing world's and every body's but the
// player's own) laid out for the rays, whether there are any (a bit, made
// into words by the workgroup), and its bands emptied.
fn sight_col(n: u32, lid: u32) {
    if lid < 2u {
        atomicStore(&standing[lid], 0u);
    }
    workgroupBarrier();
    let row = row_words() * 32u;
    let py = n / row;
    let px = n % row;
    if py < view.sr_h && px < view.sr_w {
        let at = py * view.sr_w + px;
        atomicStore(&sight[at], 0u);
        // Its voxel columns' solid voxels, all of them.
        let cs = i32(view.sight_cell);
        var bits = vec3<u32>(0u);
        var matter = false;
        if cs == 2 {
            let x0 = (view.sr_x + i32(px)) * 2;
            let y0 = (view.sr_y + i32(py)) * 2;
            let cx = x0 >> 4u;
            let cy = y0 >> 4u;
            let lx = x0 & 15;
            let ly = y0 & 15;
            let bs = s_col(cx, cy);
            if bs != NONE {
                let r0 = u32(lx + 16 * ly);
                let any_s = (c_vtop(bs, r0) | c_vtop(bs, r0 + 1u) | c_vtop(bs, r0 + 16u) | c_vtop(bs, r0 + 17u)) > 0u;
                if any_s {
                    let sb = column_bits_still_2x2(bs, lx, ly);
                    if any(sb != vec3<u32>(0u)) {
                        bits |= sb;
                        matter = true;
                    }
                }
            }
            let bd = d_col(cx, cy);
            if bd != NONE {
                let r0 = u32(lx + 16 * ly);
                let t0 = c_vtop(bd, r0);
                let t1 = c_vtop(bd, r0 + 1u);
                let t2 = c_vtop(bd, r0 + 16u);
                let t3 = c_vtop(bd, r0 + 17u);
                if (t0 | t1 | t2 | t3) > 0u {
                    if t0 > 0u {
                        let c = column_bits(bd, lx, ly, true, view.player_owner);
                        bits |= c.bits;
                        matter = matter || c.matter;
                    }
                    if t1 > 0u {
                        let c = column_bits(bd, lx + 1, ly, true, view.player_owner);
                        bits |= c.bits;
                        matter = matter || c.matter;
                    }
                    if t2 > 0u {
                        let c = column_bits(bd, lx, ly + 1, true, view.player_owner);
                        bits |= c.bits;
                        matter = matter || c.matter;
                    }
                    if t3 > 0u {
                        let c = column_bits(bd, lx + 1, ly + 1, true, view.player_owner);
                        bits |= c.bits;
                        matter = matter || c.matter;
                    }
                }
            }
        } else {
            for (var v = 0; v < cs * cs; v++) {
                let x = (view.sr_x + i32(px)) * cs + v % cs;
                let y = (view.sr_y + i32(py)) * cs + v / cs;
                let cx = x >> 4u;
                let cy = y >> 4u;
                let lx = x & 15;
                let ly = y & 15;
                let bs = s_col(cx, cy);
                if bs != NONE && c_vtop(bs, u32(lx + 16 * ly)) > 0u {
                    let c = column_bits(bs, lx, ly, false, 0u);
                    bits |= c.bits;
                    matter = matter || c.matter;
                }
                let bd = d_col(cx, cy);
                if bd != NONE && c_vtop(bd, u32(lx + 16 * ly)) > 0u {
                    let c = column_bits(bd, lx, ly, true, view.player_owner);
                    bits |= c.bits;
                    matter = matter || c.matter;
                }
            }
        }
        if any(bits != vec3<u32>(0u)) {
            let w = cols_base() + 4u * at;
            sight_cols[w] = bits.x;
            sight_cols[w + 1u] = bits.y;
            sight_cols[w + 2u] = bits.z;
            // Only people's bodies stand here: they hide who is behind
            // them, not the world (`fog.behind`).
            sight_cols[w + 3u] = select(1u, 0u, matter);
            atomicOr(&standing[lid / 32u], 1u << (lid % 32u));
        }
    }
    workgroupBarrier();
    if lid % 32u == 0u && py < view.sr_h {
        sight_cols[n / 32u] = atomicLoad(&standing[lid / 32u]);
    }
}

// The words of a row of the sight's region's "anything stands here" bits.
fn row_words() -> u32 {
    return (view.sr_w + 31u) / 32u;
}

// Where the columns' solid voxels begin (words), after those bits.
fn cols_base() -> u32 {
    return (row_words() * view.sr_h + 3u) / 4u * 4u;
}

// What column `n` of the sight's region holds, if anything stands in it
// (`word`, its bit's: read ahead): its solid voxels, and 1 if they are
// only people's bodies.
fn held_at(n: u32, word: u32, bit: u32) -> vec4<u32> {
    if ((word >> bit) & 1u) == 0u {
        return vec4<u32>(0u);
    }
    let at = cols_base() + 4u * n;
    return vec4<u32>(sight_cols[at], sight_cols[at + 1u], sight_cols[at + 2u], sight_cols[at + 3u]);
}

// The column of the sight's region at the middle of its edge's `g`th cell
// (counted round from its least corner).
fn edge_cell(g: u32) -> vec2<f32> {
    let w = view.sr_w;
    let h = view.sr_h;
    var c = vec2<f32>(0.5);
    if g < w {
        c = vec2<f32>(f32(g) + 0.5, 0.5);
    } else if g < w + h {
        c = vec2<f32>(f32(w) - 0.5, f32(g - w) + 0.5);
    } else if g < 2u * w + h {
        c = vec2<f32>(f32(g - w - h) + 0.5, f32(h) - 0.5);
    } else {
        c = vec2<f32>(0.5, f32(g - 2u * w - h) + 0.5);
    }
    return vec2<f32>(f32(view.sr_x), f32(view.sr_y)) + c;
}

// The threads a ray is walked by, each a stretch of it.
const STRETCHES: u32 = 32u;

// A ray's workgroup: what each stretch's columns stop (made from nothing,
// then what was stopped on coming into it), and the octaves of distance
// its bins were for at its start and its end (`d0 = 0.5 · 2^o`).
var<workgroup> stretch_stops: array<vec4<u32>, STRETCHES>;
// The same, by the world alone (no person's body).
var<workgroup> stretch_stops_m: array<vec4<u32>, STRETCHES>;
var<workgroup> stretch_octaves: array<vec2<u32>, STRETCHES>;

// The bins' octave at `t` along a ray: `d0 = 0.5 · 2^o` with
// `d0 <= t < 2 d0` (`d0` at least half a voxel).
fn octave(t: f32) -> u32 {
    return u32(max(floor(log2(max(t, 0.5) / 0.5)), 0.0));
}

// What is stopped, `m` for octave `o0`, for octave `o1` (`o1 >= o0`):
// each octave out, the middle half of the bins, each split in two.
fn to_octave(m: vec4<u32>, o0: u32, o1: u32) -> vec4<u32> {
    var r = m;
    for (var o = o0; o < o1; o++) {
        if all(r == vec4<u32>(0u)) {
            break;
        }
        r = vec4<u32>(doubled(r.y), doubled(r.y >> 16u), doubled(r.z), doubled(r.z >> 16u));
    }
    return r;
}

// A ray as its stretch's thread sees it.
struct Ray3 {
    e: vec3<f32>,
    dir: vec2<f32>,
    step: vec2<i32>,
    inv: vec2<f32>,
    // How far it runs before leaving the sight's region, and how far it is
    // to the cell round the edge it goes to.
    length: f32,
    reach_m: f32,
    // How far above or below the eyes a band can be (voxels).
    reach: f32,
    // A cell's side (voxels): across and along the ray goes in cells.
    cell: f32,
}

// The sight pass's ray `g` (a workgroup), its stretch `lid` (a thread):
// from the eyes to the `g`th cell round the edge of the sight's region (so
// neighbours end a voxel apart, and none is further apart before; a
// voxel's column, at least a voxel across from any side, is crossed by
// one). Each stretch first gathers what its own columns stop; then, what
// was stopped coming into each stretch is the stops of all before it
// (thread 0 goes through them); then each walks its stretch again from
// there, marking what it sees. Near the eyes, where the rays crowd, only
// every so many mark what they see (as many as keep them a voxel apart
// there).
fn sight_ray(g: u32, lid: u32) {
    if view.has_eye == 0u || g >= view.sight_rays {
        return;
    }
    let e = eye_c();
    let to = edge_cell(g) - e.xy;
    let reach_m = length(to);
    if reach_m < 1e-3 {
        return;
    }
    let dir = to / reach_m;
    let step = vec2<i32>(select(-1, 1, dir.x > 0.0), select(-1, 1, dir.y > 0.0));
    let inv = 1.0 / max(abs(dir), vec2<f32>(1e-9));
    let lo = vec2<f32>(f32(view.sr_x), f32(view.sr_y));
    let hi = lo + vec2<f32>(f32(view.sr_w), f32(view.sr_h));
    let out = (select(lo, hi, dir > vec2<f32>(0.0)) - e.xy) * vec2<f32>(step) * inv;
    var ray_len = min(out.x, out.y);
    if view.air_n == 0u {
        // Conservative upper bound on distance where `view_share(dir * r) > 0`.
        let face = vec2<f32>(view.face_x, view.face_y);
        let off = abs(atan2(face.x * dir.y - face.y * dir.x, dot(face, dir))) - view.v_half;
        let inv_edge = 1.0 / max(1.0 - view.v_edge, 0.01);
        let near_r = max(view.v_near + view.v_fade + 0.25 * view.v_join, (view.v_near + 0.25 * view.v_join) * inv_edge);
        var max_r_m = max(view.v_range + view.v_fade, view.v_range * inv_edge);
        if off > 0.0 {
            let s_eff = select(1.0, sin(off), off < 0.25 * TAU);
            if s_eff > view.v_edge {
                let cone_r = max((view.v_fade + 0.25 * view.v_join) / s_eff, (0.25 * view.v_join) / (s_eff - view.v_edge));
                max_r_m = min(max_r_m, max(near_r, cone_r));
            }
        }
        ray_len = min(ray_len, max_r_m * view.d / f32(view.sight_cell) + 2.0);
    }
    let band = view.sight_band;
    let top = f32(SIGHT_BANDS) * band;
    let ray = Ray3(e, dir, step, inv, ray_len, reach_m, max(e.z, top - e.z) + band, f32(view.sight_cell));
    // This thread's stretch: the columns entered along it.
    let each = ceil(ray.length / f32(STRETCHES));
    let t0 = f32(lid) * each;
    let t1 = min(t0 + each, ray.length);
    let none = vec4<u32>(0u);
    let own = stretch_walk(ray, t0, t1, Stops(none, none), g, false);
    stretch_stops[lid] = own.stops.all;
    stretch_stops_m[lid] = own.stops.world;
    stretch_octaves[lid] = vec2<u32>(octave(t0 * ray.cell), own.octave);
    workgroupBarrier();
    if lid == 0u {
        var m = none;
        var mw = none;
        var o = 0u;
        for (var i = 0u; i < STRETCHES; i++) {
            let oct = stretch_octaves[i];
            m = to_octave(m, o, oct.x);
            mw = to_octave(mw, o, oct.x);
            let stops = stretch_stops[i];
            let stops_m = stretch_stops_m[i];
            stretch_stops[i] = m;
            stretch_stops_m[i] = mw;
            m = to_octave(m, oct.x, oct.y) | stops;
            mw = to_octave(mw, oct.x, oct.y) | stops_m;
            o = oct.y;
        }
    }
    workgroupBarrier();
    if t0 < ray.length {
        stretch_walk(ray, t0, t1, Stops(stretch_stops[lid], stretch_stops_m[lid]), g, true);
    }
}

// What a stretch's walk stopped by its end, for the octave there.
struct Walked {
    stops: Stops,
    octave: u32,
}

// The slopes stopped: by anything (`all`), and by the world alone, no
// person's body (`world`): what a body alone hides is marked apart, so the
// world behind a person is drawn lighter than the world behind a wall,
// who stands there still hidden (`fog.behind`).
struct Stops {
    all: vec4<u32>,
    world: vec4<u32>,
}

// `m` one octave out: the middle half of the bins, each split in two.
fn octave_out(m: vec4<u32>) -> vec4<u32> {
    return vec4<u32>(doubled(m.y), doubled(m.y >> 16u), doubled(m.z), doubled(m.z >> 16u));
}

// A ray's walk over the cells it enters from `t0` to `t1` (in cells; a hair
// before, so none falls between two stretches), `stopped` stopped coming
// in (for `t0`'s octave); marking what each column's bands see (`mark`),
// or only gathering what they stop.
fn stretch_walk(ray: Ray3, t0: f32, t1: f32, coming: Stops, g: u32, mark: bool) -> Walked {
    let e = ray.e;
    let band = view.sight_band;
    let all_bands = (1u << SIGHT_BANDS) - 1u;
    // The highest anything stands (a voxel, the world's or a body's; a
    // cloud of smoke): over it there is only air, and once every way to
    // the bands up to it (and to level) is stopped, nothing further on
    // can be seen.
    let tallest = max(f32(max(view.tallest_s, view.tallest_d)), clouds_top() * view.d);
    let held_top = (min(floor(tallest / band), f32(SIGHT_BANDS - 1u)) + 0.5) * band;
    let mid = f32(SLOPE_BINS / 2);
    var oct = octave(t0 * ray.cell);
    var d0 = 0.5 * exp2(f32(oct));
    // The bins: a slope's is `SLOPE_BINS / 2 + slope · d · k`.
    var k = f32(SLOPE_BINS) * d0 / (2.0 * ray.reach);
    var stopped = coming.all;
    var stopped_w = coming.world;
    // Which of the rays mark what they see, this far out: every so many
    // (a power of two), as many as keep them a voxel apart.
    var every = u32(exp2(floor(log2(max(ray.reach_m * ray.cell / (2.0 * d0), 1.0)))));
    var seen = all_bands;
    var again = true;
    var again_at = 3.4e38;
    // Early exit on pass 2 when the incoming world stops already occlude all
    // bands up to `held_top` at the start of this stretch.
    if mark && any(stopped_w != vec4<u32>(0u)) {
        let dh0 = max(t0 * ray.cell, 0.5);
        let b_lo = i32(floor(mid + (band * 0.5 - e.z) * k / dh0));
        let b_hi = i32(floor(mid + max(held_top - e.z, 0.0) * k / dh0));
        let span = bins(b_lo, b_hi);
        if all((stopped_w & span) == span) {
            return Walked(Stops(stopped, stopped_w), oct);
        }
    }
    let rw = row_words();
    var cell = vec2<i32>(floor(e.xy + ray.dir * t0));
    var next = (vec2<f32>(cell + max(ray.step, vec2<i32>(0))) - e.xy) * vec2<f32>(ray.step) * ray.inv;
    loop {
        let t = min(next.x, next.y);
        if t > t1 {
            break;
        }
        if next.x < next.y {
            cell.x += ray.step.x;
            next.x += ray.inv.x;
        } else {
            cell.y += ray.step.y;
            next.y += ray.inv.y;
        }
        if t <= t0 - 1e-3 {
            continue;
        }
        let at = sight_index(cell.x, cell.y);
        if at < 0 {
            break;
        }
        // Twice as far out: the middle half of the bins, each split.
        while t * ray.cell >= 2.0 * d0 {
            oct++;
            d0 *= 2.0;
            k *= 2.0;
            every = max(every / 2u, 1u);
            stopped = octave_out(stopped);
            stopped_w = octave_out(stopped_w);
            again = true;
        }
        let px = u32(cell.x - view.sr_x);
        let word = sight_cols[u32(cell.y - view.sr_y) * rw + (px >> 5u)];
        let non_empty = ((word >> (px & 31u)) & 1u) != 0u;
        var dh = 0.0;
        if mark {
            let need_dh = again || again_at < 1.0e30;
            if need_dh {
                dh = max(distance(vec2<f32>(cell) + 0.5, e.xy), 0.5) * ray.cell;
            }
            if again || (need_dh && dh >= again_at) {
                // What is stopped changed, or the bins did, or a band's
                // slope (nearing level as the ray goes out) moved to
                // another bin: every band looked at again; unless none
                // is in sight here up to the highest anything stands in
                // (and level), and so none further out either: done.
                again = false;
                if any(stopped_w != vec4<u32>(0u)) {
                    let b_lo = i32(floor(mid + (band * 0.5 - e.z) * k / dh));
                    let b_hi = i32(floor(mid + max(held_top - e.z, 0.0) * k / dh));
                    let span = bins(b_lo, b_hi);
                    if all((stopped_w & span) == span) {
                        break;
                    }
                }
                let look = bands_look(stopped, k, dh);
                seen = look.seen;
                again_at = look.again_at;
                // The bands a body alone hides, a bit each 16 up.
                if any(stopped_w != stopped) {
                    let world = bands_look(stopped_w, k, dh);
                    seen |= (world.seen & ~look.seen) << 16u;
                    again_at = min(again_at, world.again_at);
                }
            }
            if seen != 0u && (g & (every - 1u)) == 0u {
                atomicOr(&sight[at], seen);
            }
        }
        if !non_empty {
            continue;
        }
        if dh == 0.0 {
            dh = max(distance(vec2<f32>(cell) + 0.5, e.xy), 0.5) * ray.cell;
        }
        // Then what it holds stops the slopes it spans.
        let held = held_at(u32(at), word, px & 31u);
        let was = stopped;
        let was_w = stopped_w;
        for (var w = 0u; w < 3u; w++) {
            var bits = held[w];
            while bits != 0u {
                // A run of solid voxels: from its lowest to its highest.
                let run_lo = firstTrailingBit(bits);
                let above = ~(bits >> run_lo);
                var len = 32u - run_lo;
                if above != 0u {
                    len = min(firstTrailingBit(above), 32u - run_lo);
                }
                let run_hi = run_lo + len - 1u;
                let b0 = i32(floor(mid + (f32(w * 32u + run_lo) - e.z) * k / dh));
                let b1 = i32(floor(mid + (f32(w * 32u + run_hi + 1u) - e.z) * k / dh));
                let run = bins(b0, b1);
                stopped |= run;
                if held.w == 0u {
                    stopped_w |= run;
                }
                if run_hi >= 31u {
                    bits = 0u;
                } else {
                    bits = bits & ~((2u << run_hi) - 1u);
                }
            }
        }
        again = again || any(stopped != was) || any(stopped_w != was_w);
    }
    return Walked(Stops(stopped, stopped_w), oct);
}

// What a ray's bands see at a column: a bit each, and how far out the
// first of them next moves to another bin (its slope nearing level).
struct BandsLook {
    seen: u32,
    again_at: f32,
}

// The bands' look at `d` (the bins' `k`), `stopped` stopped: each open
// where its slope's bin is.
fn bands_look(stopped: vec4<u32>, k: f32, d: f32) -> BandsLook {
    let mid = f32(SLOPE_BINS / 2);
    let e = eye_v();
    var look = BandsLook((1u << SIGHT_BANDS) - 1u, 3.4e38);
    if all(stopped == vec4<u32>(0u)) {
        return look;
    }
    look.seen = 0u;
    for (var b = 0u; b < SIGHT_BANDS; b++) {
        let c = ((f32(b) + 0.5) * view.sight_band - e.z) * k;
        let v = floor(mid + c / d);
        if !bin_set(stopped, clamp(i32(v), 0, SLOPE_BINS - 1)) {
            look.seen |= 1u << b;
        }
        if c > 0.0 && v > mid {
            look.again_at = min(look.again_at, c / (v - mid));
        } else if c < 0.0 && v + 1.0 < mid {
            look.again_at = min(look.again_at, c / (v + 1.0 - mid));
        }
    }
    return look;
}

// Whether the cell of air at column `(x, y)`, `z` voxels up, is in the
// eyes' line of sight (the eyes' own column is).
fn in_sight(x: i32, y: i32, z: f32) -> bool {
    return sight_bit(x, y, z, 0u);
}

// Returns both band-0 sight bits for ground pixel `(x, y)` in one load:
// bit 0 = directly in sight, bit 1 = hidden only by a person's body.
fn sight_ground_bits(x: i32, y: i32) -> u32 {
    if view.has_eye == 0u {
        return 1u;
    }
    let cs = i32(view.sight_cell);
    let cx = select(div_euclid(x, cs), x >> 1u, cs == 2);
    let cy = select(div_euclid(y, cs), y >> 1u, cs == 2);
    let e = eye_c();
    if cx == i32(floor(e.x)) && cy == i32(floor(e.y)) {
        return 1u;
    }
    let at = sight_index(cx, cy);
    if at < 0 {
        return 0u;
    }
    let w = atomicLoad(&sight[at]);
    return (w & 1u) | (((w >> 16u) & 1u) << 1u);
}

// The same of the bands' bits `shift` up: 0, in sight; 16, hidden only by
// a person's body.
fn sight_bit(x: i32, y: i32, z: f32, shift: u32) -> bool {
    if view.has_eye == 0u {
        return shift == 0u;
    }
    let cs = i32(view.sight_cell);
    let cx = select(div_euclid(x, cs), x >> 1u, cs == 2);
    let cy = select(div_euclid(y, cs), y >> 1u, cs == 2);
    let e = eye_c();
    if cx == i32(floor(e.x)) && cy == i32(floor(e.y)) {
        return shift == 0u;
    }
    let at = sight_index(cx, cy);
    if at < 0 {
        return false;
    }
    let k = u32(clamp(floor(z / view.sight_band), 0.0, f32(SIGHT_BANDS - 1u)));
    return ((atomicLoad(&sight[at]) >> (k + shift)) & 1u) == 1u;
}

// Where the air face `face` of the voxel at column `(x, y)`, layer `k`
// (−1: the floor) looks into is (voxels), and whether the eyes' line of
// sight reaches it (`w`: 1): the floor's, over it; a standing voxel's,
// beside the face, at its band's middle or the next band up's, so what
// lies low, a body on the ground, is not hidden by its own nearer parts.
// With `shift` 16: whether only a person's body hides it.
fn sight_air(x: i32, y: i32, k: i32, face: u32, shift: u32) -> vec4<f32> {
    var air = vec3<i32>(x, y, k);
    switch face {
        case F_XPOS: { air.x += 1; }
        case F_XNEG: { air.x -= 1; }
        case F_YPOS: { air.y += 1; }
        case F_YNEG: { air.y -= 1; }
        case F_UNDER: { air.z -= 1; }
        default: { air.z += 1; }
    }
    if k < 0 {
        air = vec3<i32>(x, y, 0);
    }
    let z = f32(max(air.z, 0)) + 0.5;
    let up = select(view.sight_band, 0.0, k < 0);
    let open = sight_bit(air.x, air.y, z, shift) || (k >= 0 && sight_bit(air.x, air.y, z + up, shift));
    return vec4<f32>(f32(air.x) + 0.5, f32(air.y) + 0.5, z, select(0.0, 1.0, open));
}

// How far a point `to` (m, from the eyes, across the ground) lies outside
// the view's edge (inside, less than 0): the near circle's distance and the
// cone's (its sides', out to the reach), the nearer, smoothly within
// `v_join` of both (`sim::sight::View::outside`).
fn view_outside(to: vec2<f32>) -> f32 {
    let r = length(to);
    let face = vec2<f32>(view.face_x, view.face_y);
    let off = abs(atan2(face.x * to.y - face.y * to.x, dot(face, to))) - view.v_half;
    var side = r;
    if off < 0.25 * TAU {
        side = r * sin(off);
    }
    let cone = max(side, r - view.v_range);
    let circle = r - view.v_near;
    let h = max(view.v_join - abs(circle - cone), 0.0) / view.v_join;
    return min(circle, cone) - h * h * view.v_join * 0.25;
}

// How much of a point `to` (m, from the eyes, across the ground) lies
// within the view: all of it within the shape, falling off past its edge
// over the soft margin (`v_fade`, or `v_edge` of its distance if wider:
// `sim::sight::View::share`).
fn view_share(to: vec2<f32>) -> f32 {
    let r = length(to);
    if r < 1e-3 {
        return 1.0;
    }
    let soft = max(view.v_fade, r * view.v_edge);
    return clamp(1.0 - view_outside(to) / soft, 0.0, 1.0);
}
