// The world image, drawn on the GPU from the simulation's one voxel world
// (`sim::voxels`): its chunk columns go up as records in one pool of words
// (chunk masks, bricks' `u64` occupancy, palettes, indices, voxel column
// heights), each voxel naming its owner and part; the moving things' chunk
// columns are the same records, made each frame. A thread a world pixel
// walks its camera ray down through the bricks from a camera over the
// player's eye (perspective: walls lean out from it), and what it meets is
// toned by its owner's recipe and lit.

import package::shaders::bricks::air::{air_cell, air_over, seen_through};
import package::shaders::bricks::arith::{div_euclid};
import package::shaders::bricks::data::{NONE, Pass, Pixel, R_BTOP, args, ground_air, ground_smoke, lists, out_image, tile_lights, tile_sun_roof, tiles, view, work};
import package::shaders::bricks::fog::{tile_index};
import package::shaders::bricks::ground::{f_top};
import package::shaders::bricks::light::{light_reach, sky_smoke, sun_smoke};
import package::shaders::bricks::pixel::{daylight, draw_ground, draw_pixel, shrink};
import package::shaders::bricks::sight::{eye_v, sight_col, sight_ray, view_share};
import package::shaders::bricks::smoke::{transmit};
import package::shaders::bricks::world::{c_top, d_col, pbyte, s_col};
import package::shaders::bricks::first::{first_pixel};

@compute @workgroup_size(8, 8, 1)
fn first_pass(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x < view.size_x && gid.y < view.size_y {
        textureStore(out_image, vec2<i32>(gid.xy), vec4<f32>(first_pixel(gid.xy), 1.0));
    }
}

// 0. What the player's eyes see, all the way round, in 3D (sight.wesl):
// what each column holds, then the rays.
@compute @workgroup_size(64, 1, 1)
fn sight_cols_pass(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    sight_col(flat(gid, nw), lid);
}

@compute @workgroup_size(32, 1, 1)
fn sight_pass(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    sight_ray(wid.x, lid);
}

// 0. The air's cells: their smoke and the light on them (air.wesl).
@compute @workgroup_size(64, 1, 1)
fn air_pass(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    air_cell(flat(gid, nw));
}

// A thread's place in a pass of 64-thread workgroups laid out in rows (no
// more than 65535 workgroups a row: `render::rows`).
fn flat(gid: vec3<u32>, nw: vec3<u32>) -> u32 {
    return gid.y * nw.x * 64u + gid.x;
}

// ---- a tile ----

// The tile's maxima, gathered by all its threads, and their result as
// thread 0 publishes it (read uniformly by all).
var<workgroup> wg_top: atomic<u32>;

var<workgroup> wg_val: u32;

// This thread's share of the highest voxel over the chunk columns of the
// footprint of a tile's rays (`lo..hi` world pixels) from
// height `z` (render.rs `tile_start`'s first question).
fn chunk_maxes(lo: vec2<f32>, hi: vec2<f32>, z: f32, li: u32) {
    let a = min(lo, shrink(lo, z)) - 1.0;
    let b = max(hi, shrink(hi, z)) + 1.0;
    let c0 = vec2<i32>(floor(a / 16.0));
    let c1 = vec2<i32>(floor(b / 16.0));
    let w = u32(c1.x - c0.x + 1);
    let n = w * u32(c1.y - c0.y + 1);
    for (var k = li; k < n; k += 64u) {
        let cx = c0.x + i32(k % w);
        let cy = c0.y + i32(k / w);
        let t = f_top(0u, s_col(cx, cy), d_col(cx, cy), Pass(false, false, 0u, 0u, false, false));
        atomicMax(&wg_top, t);
    }
}

// The same over the footprint's brick columns (render.rs `brick_tops`).
fn brick_maxes(lo: vec2<f32>, hi: vec2<f32>, z: f32, li: u32) {
    let a = min(lo, shrink(lo, z)) - 1.0;
    let b = max(hi, shrink(hi, z)) + 1.0;
    let b0 = vec2<i32>(floor(a / 4.0));
    let b1 = vec2<i32>(floor(b / 4.0));
    let w = u32(b1.x - b0.x + 1);
    let n = w * u32(b1.y - b0.y + 1);
    for (var k = li; k < n; k += 64u) {
        let bc = b0 + vec2<i32>(i32(k % w), i32(k / w));
        let bs = s_col(bc.x >> 2u, bc.y >> 2u);
        let bd = d_col(bc.x >> 2u, bc.y >> 2u);
        if (bs == NONE || c_top(bs) == 0u) && bd == NONE {
            continue;
        }
        let kk = u32((bc.x & 3) + 4 * (bc.y & 3));
        if bs != NONE {
            atomicMax(&wg_top, pbyte(bs, R_BTOP, kk));
        }
        if bd != NONE {
            atomicMax(&wg_top, pbyte(bd, R_BTOP, kk));
        }
    }
}

// The maxima gathered, published by thread 0 and read by all.
fn gathered_maxes(li: u32) -> u32 {
    workgroupBarrier();
    if li == 0u {
        wg_val = atomicLoad(&wg_top);
        atomicStore(&wg_top, 0u);
    }
    return workgroupUniformLoad(&wg_val);
}

fn put_pixel(x: i32, y: i32, p: Pixel) {
    textureStore(out_image, vec2<i32>(x, y), vec4<f32>(p.rgb, 1.0));
}

// The interval `[tmin, tmax]` of sun-climb `t` in `[0, tallest]` for which
// some point in `[fa, fb]` translated by `t * c` intersects `[blo, bhi]`.
fn sun_slab(fa: vec2<f32>, fb: vec2<f32>, blo: vec2<f32>, bhi: vec2<f32>, c: vec2<f32>, tallest: f32) -> vec2<f32> {
    var tmin = 0.0;
    var tmax = tallest;
    if abs(c.x) > 1e-6 {
        let a = (blo.x - fb.x) / c.x;
        let b = (bhi.x - fa.x) / c.x;
        tmin = max(tmin, min(a, b));
        tmax = min(tmax, max(a, b));
    } else if bhi.x < fa.x || blo.x > fb.x {
        return vec2<f32>(1.0, 0.0);
    }
    if abs(c.y) > 1e-6 {
        let a = (blo.y - fb.y) / c.y;
        let b = (bhi.y - fa.y) / c.y;
        tmin = max(tmin, min(a, b));
        tmax = min(tmax, max(a, b));
    } else if bhi.y < fa.y || blo.y > fb.y {
        return vec2<f32>(1.0, 0.0);
    }
    return vec2<f32>(tmin, tmax);
}

// Conservative height bound below which a sun ray from ground tile `[fa, fb]`
// (`most == 0`) can hit matter: single chunk-level workgroup pass along the
// sun's climb (a handful of chunks across 64 threads, ~1 iteration).
fn tile_sun_bound_ground(fa: vec2<f32>, fb: vec2<f32>, li: u32) -> u32 {
    let tallest_u = max(view.tallest_s, view.tallest_d);
    if view.sun <= 0.0 || view.sun_z <= 0.0 || tallest_u == 0u {
        return 0u;
    }
    let tallest = f32(tallest_u);
    let c = vec2<f32>(view.climb_x, view.climb_y);
    let sa = min(fa, fa + c * tallest);
    let sb = max(fb, fb + c * tallest);
    let c0 = vec2<i32>(floor(sa / 16.0));
    let c1 = vec2<i32>(floor(sb / 16.0));
    let cw = u32(c1.x - c0.x + 1);
    let cn = cw * u32(c1.y - c0.y + 1);
    for (var k = li; k < cn; k += 64u) {
        let cx = c0.x + i32(k % cw);
        let cy = c0.y + i32(k / cw);
        let clo = vec2<f32>(f32(cx * 16), f32(cy * 16));
        let cslab = sun_slab(fa, fb, clo, clo + 16.0, c, tallest);
        if cslab.x > cslab.y {
            continue;
        }
        let bs = s_col(cx, cy);
        let bd = d_col(cx, cy);
        let ct = max(select(0u, c_top(bs), bs != NONE), select(0u, c_top(bd), bd != NONE));
        if i32(ct) > i32(floor(cslab.x)) {
            atomicStore(&wg_top, 255u);
            break;
        }
    }
    return gathered_maxes(li);
}

// The most lights a tile is lit by (the strongest there).
const TILE_LIGHTS: u32 = 6u;

// 1. Where each tile's rays start (render.rs `tile_start`): the highest
// brick voxel over its rays' footprint, twice at the chunk
// columns' heights, then twice at the brick columns', shared out among a
// workgroup's threads.
@compute @workgroup_size(8, 8, 1)
fn tiles_pass(@builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let w = i32(view.size_x);
    let h = i32(view.size_y);
    let x0 = i32(wid.x) * 8;
    let y0 = i32(wid.y) * 8;
    let x1 = min(x0 + 8, w);
    let y1 = min(y0 + 8, h);
    // The world voxels its rays come down to (every `stride`th).
    let st = f32(view.stride);
    let lo = vec2<f32>(f32(view.origin_x + x0), f32(view.origin_y + h - 1 - (y1 - 1))) * st;
    let hi = vec2<f32>(f32(view.origin_x + x1 - 1), f32(view.origin_y + h - 1 - y0)) * st + 1.0;
    if li == 0u {
        atomicStore(&wg_top, 0u);
    }
    workgroupBarrier();
    var z = view.zcap;
    var most = 0u;
    for (var n = 0; n < 2; n++) {
        chunk_maxes(lo, hi, z, li);
        most = gathered_maxes(li);
        if most == 0u {
            break;
        }
        z = f32(most);
    }
    if most != 0u {
        for (var n = 0; n < 2; n++) {
            brick_maxes(lo, hi, z, li);
            most = gathered_maxes(li);
            if most == 0u {
                break;
            }
            z = f32(most);
        }
    }
    var sun_roof = 255u;
    if most == 0u {
        sun_roof = tile_sun_bound_ground(lo - 2.0, hi + 2.0, li);
    }
    if li == 0u && x0 < w && y0 < h {
        let a = min(lo, shrink(lo, z)) - 1.0;
        let b = max(hi, shrink(hi, z)) + 1.0;
        let t = tile_index(x0, y0);
        tiles[2u * t] = (most & 255u) | ((sun_roof & 255u) << 8u);
        // The lights whose reach meets the ground its rays come down to,
        // the `TILE_LIGHTS` that give the nearest of it the most if more.
        var best_k: array<u32, TILE_LIGHTS>;
        var best_e: array<f32, TILE_LIGHTS>;
        var kept = 0u;
        let ga = a / view.d;
        let gb = b / view.d;
        let n = view.n_lamps + view.n_flashes + view.n_streaks;
        for (var k = 0u; k < n; k++) {
            let reach = light_reach(k);
            let r = reach.r;
            if !(all(reach.box_lo <= gb) && all(reach.box_hi >= ga)) {
                continue;
            }
            // Its intensity (as its reach squared) over the square of how
            // near it comes to the ground (no nearer than `s_near`).
            let gap = max(max(ga - reach.hi, reach.lo - gb), vec2<f32>(0.0));
            let e = r * r / max(dot(gap, gap), view.s_near * view.s_near);
            if kept < TILE_LIGHTS {
                best_k[kept] = k;
                best_e[kept] = e;
                kept += 1u;
                continue;
            }
            var weakest = 0u;
            for (var j = 1u; j < TILE_LIGHTS; j++) {
                if best_e[j] < best_e[weakest] {
                    weakest = j;
                }
            }
            if e > best_e[weakest] {
                best_k[weakest] = k;
                best_e[weakest] = e;
            }
        }
        var mask = 0u;
        for (var j = 0u; j < kept; j++) {
            mask |= 1u << min(best_k[j], 31u);
        }
        tiles[2u * t + 1u] = mask;
        // A tile something stands over goes to the ray pass.
        if most > 0u {
            let n = atomicAdd(&work[0], 1u);
            lists[n] = t;
        }
    }
}

// 2. The air over the tiles nothing stands over, and the smoke's share of
// the light on the ground there: it changes over a cell (a quarter metre),
// not a pixel, so it is reckoned at every fourth pixel each way, those a
// tile of the ground's pixels lie between, in a pass of its own (the
// ground's kernel stays light).
@compute @workgroup_size(16, 16, 1)
fn ground_air_pass(@builtin(global_invocation_id) gid: vec3<u32>) {
    let w = ground_air_w();
    if gid.x >= w || gid.y >= (view.size_y + 3u) / 4u + 1u || (view.air_n == 0u && view.n_clouds == 0u) {
        return;
    }
    let x = 4 * i32(gid.x);
    let y = 4 * i32(gid.y);
    var wanted = false;
    for (var n = 0; n < 4; n++) {
        let px = clamp(x - (n & 1), 0, i32(view.size_x) - 1);
        let py = clamp(y - (n >> 1), 0, i32(view.size_y) - 1);
        wanted = wanted || (tiles[2u * tile_index(px, py)] & 255u) == 0u;
    }
    if !wanted {
        return;
    }
    let at = world_px(x, y);
    let k = 2u * (gid.y * w + gid.x);
    ground_air[k] = air_over(at.x, at.y, 0.0);
    // The ground's face (light.wesl `face_of`) and where the eyes look at
    // it (pixel.wesl `seen_share`); with no smoke, nothing to reckon.
    if view.n_clouds == 0u {
        return;
    }
    let face = vec3<f32>(f32(at.x) + 0.5, f32(at.y) + 0.5, 0.001);
    var smoke = vec4<f32>(1.0, sky_smoke(face), sun_smoke(face), 1.0);
    // (Only within the view: past its edge the eyes see none of it.)
    let eye = eye_v() / view.d;
    let seen = vec3<f32>(face.xy, 0.5) / view.d;
    if view.has_eye != 0u && view_share(seen.xy - eye.xy) > 0.0 {
        smoke.x = transmit(eye, seen);
    }
    ground_air[k + 1u] = smoke;
}

// 3. The pixels of the tiles nothing stands over (most of a frame): the
// ground under them, in a light kernel, so the GPU keeps many in flight;
// the smoke's share of the light on it and the air over it, the four
// reckoned about each pixel weighed by how near (its own, if one). (Nor
// is the air reckoned in dry weather with no smoke.)
@compute @workgroup_size(8, 8, 1)
fn ground_pass(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x);
    let y = i32(gid.y);
    if x >= i32(view.size_x) || y >= i32(view.size_y) {
        return;
    }
    let ti = tile_index(x, y);
    let t = tiles[2u * ti];
    if (t & 255u) != 0u {
        return;
    }
    tile_sun_roof = (t >> 8u) & 255u;
    tile_lights = tiles[2u * ti + 1u];
    let w = ground_air_w();
    let k = (gid.y / 4u) * w + gid.x / 4u;
    let f = vec2<f32>(gid.xy % 4u) * 0.25;
    if view.n_clouds > 0u {
        ground_smoke = vec4<f32>(near_air(k, w, f, 1u).xyz, 1.0);
    }
    let at = world_px(x, y);
    var rgb = draw_ground(at.x, at.y);
    if view.air_n > 0u {
        rgb = seen_through(rgb, near_air(k, w, f, 0u));
    }
    rgb = daylight(rgb);
    textureStore(out_image, vec2<i32>(x, y), vec4<f32>(rgb, 1.0));
}

// Word `n` of the four reckoned pixels from `k` (rows of `w`), weighed by
// how near (`f`, 0 to three quarters each way).
fn near_air(k: u32, w: u32, f: vec2<f32>, n: u32) -> vec4<f32> {
    let a = ground_air[2u * k + n];
    let b = ground_air[2u * (k + 1u) + n];
    let c = ground_air[2u * (k + w) + n];
    let d = ground_air[2u * (k + w + 1u) + n];
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// The air over the ground's row of reckoned pixels (`ground_air`): the
// image's every fourth pixel and the far edge's.
fn ground_air_w() -> u32 {
    return (view.size_x + 3u) / 4u + 1u;
}

// The world pixel drawn at image pixel `(x, y)`.
fn world_px(x: i32, y: i32) -> vec2<i32> {
    return vec2<i32>(view.origin_x + x, view.origin_y + i32(view.size_y) - 1 - y) * view.stride;
}

// The ray pass's workgroups from the count of tiles something stands over.
@compute @workgroup_size(1, 1, 1)
fn ray_args() {
    args[0] = atomicLoad(&work[0]);
    args[1] = 1u;
    args[2] = 1u;
}

// 4. The pixels of the tiles something stands over: each ray walked
// through the bricks from the tile's start.
@compute @workgroup_size(64, 1, 1)
fn ray_pass(@builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let tile = lists[wid.x];
    let across = (view.size_x + 7u) >> 3u;
    let x = i32((tile % across) * 8u + (li & 7u));
    let y = i32((tile / across) * 8u + (li >> 3u));
    if x >= i32(view.size_x) || y >= i32(view.size_y) {
        return;
    }
    let ti = tile_index(x, y);
    let t = tiles[2u * ti];
    tile_sun_roof = (t >> 8u) & 255u;
    tile_lights = tiles[2u * ti + 1u];
    let i = (view.origin_x + x) * view.stride;
    let j = (view.origin_y + i32(view.size_y) - 1 - y) * view.stride;
    put_pixel(x, y, draw_pixel(t & 255u, i, j));
}
