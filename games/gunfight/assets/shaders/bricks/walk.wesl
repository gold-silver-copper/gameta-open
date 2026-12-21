import package::shaders::bricks::data::{ANY_HI, ANY_LO, F_TOP, F_UNDER, F_XNEG, F_XPOS, F_YNEG, F_YPOS, LStep, LWalk, Met, NEVER, NONE, Pass, W_NONE, Who, tile_sun_roof, view};
import package::shaders::bricks::ground::{f_brick_any, f_btop, f_highest, f_top};
import package::shaders::bricks::world::{c_col_any, c_vtop, d_col, s_col};
// ---- the one walk in floats (last-bevy:docs/history/ray-tracing-revival-prompt.md, stage 2) ----

// The walk of the ray from `p` along `d` over cells `size` a side, from
// `ts.x` along it to `ts.y`.
fn lwalk(p: vec3<f32>, d: vec3<f32>, ts: vec2<f32>, size: i32, lo: vec2<i32>, hi: vec2<i32>) -> LWalk {
    let s = f32(size);
    let at = p.xy + d.xy * ts.x;
    let cell = clamp(vec2<i32>(floor(at / s)), lo, hi);
    let step = vec2<i32>(select(-1, 1, d.x > 0.0), select(-1, 1, d.y > 0.0));
    var next = vec2<f32>(NEVER, NEVER);
    var delta = vec2<f32>(NEVER, NEVER);
    if d.x != 0.0 {
        let edge = f32(select(cell.x, cell.x + 1, d.x > 0.0)) * s;
        next.x = (edge - p.x) / d.x;
        delta.x = s / abs(d.x);
    }
    if d.y != 0.0 {
        let edge = f32(select(cell.y, cell.y + 1, d.y > 0.0)) * s;
        next.y = (edge - p.y) / d.y;
        delta.y = s / abs(d.y);
    }
    return LWalk(cell, step, next, delta, ts.x, ts.y, lo, hi);
}

fn lwalk_next(w: ptr<function, LWalk>) -> LStep {
    let c = (*w).cell;
    let tin = (*w).t;
    if tin >= (*w).end || any(c < (*w).lo) || any(c > (*w).hi) {
        return LStep(false, c, tin, tin);
    }
    var out: f32;
    if (*w).next.x < (*w).next.y {
        out = (*w).next.x;
        (*w).next.x += (*w).delta.x;
        (*w).cell.x += (*w).step.x;
    } else {
        out = (*w).next.y;
        (*w).next.y += (*w).delta.y;
        (*w).cell.y += (*w).step.y;
    }
    let tout = clamp(out, tin, (*w).end);
    (*w).t = tout;
    return LStep(true, c, tin, tout);
}

// The voxels the ray from height `z` rising `dz` is among from `tin` to
// `tout` along it.
fn among(z: f32, dz: f32, tin: f32, tout: f32) -> vec2<i32> {
    let a = z + dz * tin;
    let b = z + dz * tout;
    let lo = i32(floor(min(a, b)));
    return vec2<i32>(lo, max(lo, i32(ceil(max(a, b))) - 1));
}

// What the ray from `p` along `d` meets first, up to `end` along it (k −1:
// nothing), but what it passes (`through`): the one walk in floats, over the
// chunk columns, their brick columns and their voxel columns (the camera's
// own walk stays exact, for the picture's grid: camera.wesl).
fn world_ray(p: vec3<f32>, d: vec3<f32>, end: f32, through: Pass) -> Met {
    return clipped_ray(p, d, end, through, 0.0);
}

// Only the viewer's own shoulder and stock are clipped. Walls and other
// actors at the same depth must still stop the ray, even while leaning.
fn clipped_ray(p: vec3<f32>, d: vec3<f32>, end: f32, through: Pass, near: f32) -> Met {
    let none = Met(-1, Who(W_NONE, 0u), 0, 0, F_TOP);
    var chunks = lwalk(p, d, vec2<f32>(0.0, end), 16, ANY_LO, ANY_HI);
    loop {
        let c = lwalk_next(&chunks);
        if !c.ok {
            break;
        }
        let bs = s_col(c.cell.x, c.cell.y);
        let bd = d_col(c.cell.x, c.cell.y);
        let top = f_top(0u, bs, bd, through);
        let kc = among(p.z, d.z, c.tin, c.tout);
        if kc.x >= i32(top) {
            continue;
        }
        var bricks = lwalk(p, d, vec2<f32>(c.tin, c.tout), 4, c.cell * 4, c.cell * 4 + vec2<i32>(3));
        loop {
            let br = lwalk_next(&bricks);
            if !br.ok {
                break;
            }
            let k = among(p.z, d.z, br.tin, br.tout);
            let a = f_brick_any(0u, bs, bd, br.cell.x - c.cell.x * 4, br.cell.y - c.cell.y * 4, k.x, k.y, through);
            if !a {
                continue;
            }
            var voxels = lwalk(p, d, vec2<f32>(br.tin, br.tout), 1, br.cell * 4, br.cell * 4 + vec2<i32>(3));
            loop {
                let v = lwalk_next(&voxels);
                if !v.ok {
                    break;
                }
                // Split the column that straddles the clip distance. Dropping
                // the whole column cuts long spikes out of sleeves on steep rays.
                if v.tin < near {
                    var close = through;
                    close.holder = view.player_owner;
                    let front = among(p.z, d.z, v.tin, min(near, v.tout));
                    var other = f_highest(2u, bs, bd, v.cell.x, v.cell.y, front.x, front.y, close);
                    if other.k >= 0 {
                        other.face = entered(p, d, v.tin, other.k);
                        return other;
                    }
                    if v.tout <= near {
                        continue;
                    }
                }
                let kv = among(p.z, d.z, max(v.tin, near), v.tout);
                var m = f_highest(2u, bs, bd, v.cell.x, v.cell.y, kv.x, kv.y, through);
                if m.k >= 0 {
                    m.face = entered(p, d, v.tin, m.k);
                    return m;
                }
            }
        }
    }
    return none;
}

// Whether a sun shadow ray from `p` (voxels) up along the sun's climb is
// blocked by any voxel: flat single-loop float-z DDA with 16x16 chunk and
// 4x4 brick skipping, checking occupancy bitmasks directly without decoding
// palettes or faces.
fn sun_occluded(p: vec3<f32>, open: bool) -> bool {
    if p.z >= f32(tile_sun_roof) {
        return false;
    }
    let tallest = f32(max(view.tallest_s, view.tallest_d));
    if p.z >= tallest {
        return false;
    }
    let sx = view.climb_x;
    let sy = view.climb_y;
    let has_x = abs(sx) > 1e-6;
    let has_y = abs(sy) > 1e-6;
    let inv_sx = select(0.0, 1.0 / sx, has_x);
    let inv_sy = select(0.0, 1.0 / sy, has_y);
    let step_x = select(-1, 1, sx > 0.0);
    let step_y = select(-1, 1, sy > 0.0);
    let delta_vx = abs(inv_sx);
    let delta_vy = abs(inv_sy);
    let fast_dyn = !open && (view.flags & 2u) == 0u;
    let through = Pass(open, false, 0u, 0u, false, true);

    var z = p.z;
    var vx = i32(floor(p.x));
    var vy = i32(floor(p.y));
    var zx = select(NEVER, p.z + (f32(select(vx, vx + 1, sx > 0.0)) - p.x) * inv_sx, has_x);
    var zy = select(NEVER, p.z + (f32(select(vy, vy + 1, sy > 0.0)) - p.y) * inv_sy, has_y);

    var cur_cx = 0x7fffffff;
    var cur_cy = 0x7fffffff;
    var bs = NONE;
    var bd = NONE;
    var ctop = 0u;

    var cur_bx = 0x7fffffff;
    var cur_by = 0x7fffffff;
    var btop = 0u;

    for (var iter = 0; iter < 256; iter++) {
        if z >= tallest {
            break;
        }
        let cx = vx >> 4u;
        let cy = vy >> 4u;
        if cx != cur_cx || cy != cur_cy {
            cur_cx = cx;
            cur_cy = cy;
            bs = s_col(cx, cy);
            bd = select(NONE, d_col(cx, cy), view.tallest_d > 0u && z < f32(view.tallest_d));
            ctop = f_top(0u, bs, bd, through);
            cur_bx = 0x7fffffff;
            if z >= f32(ctop) {
                let ex_c = f32(select(cx * 16, (cx + 1) * 16, sx > 0.0));
                let ey_c = f32(select(cy * 16, (cy + 1) * 16, sy > 0.0));
                let zx_c = select(NEVER, p.z + (ex_c - p.x) * inv_sx, has_x);
                let zy_c = select(NEVER, p.z + (ey_c - p.y) * inv_sy, has_y);
                let z_cout = min(zx_c, zy_c);
                if z_cout >= tallest {
                    break;
                }
                if zx_c <= zy_c {
                    z = zx_c;
                    vx = select(cx * 16 - 1, (cx + 1) * 16, sx > 0.0);
                    vy = clamp(i32(floor(p.y + sy * (z - p.z))), cy * 16, cy * 16 + 15);
                } else {
                    z = zy_c;
                    vy = select(cy * 16 - 1, (cy + 1) * 16, sy > 0.0);
                    vx = clamp(i32(floor(p.x + sx * (z - p.z))), cx * 16, cx * 16 + 15);
                }
                zx = select(NEVER, p.z + (f32(select(vx, vx + 1, sx > 0.0)) - p.x) * inv_sx, has_x);
                zy = select(NEVER, p.z + (f32(select(vy, vy + 1, sy > 0.0)) - p.y) * inv_sy, has_y);
                continue;
            }
        }
        let bwx = vx >> 2u;
        let bwy = vy >> 2u;
        if bwx != cur_bx || bwy != cur_by {
            cur_bx = bwx;
            cur_by = bwy;
            let bx = bwx & 3;
            let by = bwy & 3;
            btop = f_btop(bs, bd, bx, by);
            let ex_b = f32(select(bwx * 4, (bwx + 1) * 4, sx > 0.0));
            let ey_b = f32(select(bwy * 4, (bwy + 1) * 4, sy > 0.0));
            let zx_b = select(NEVER, p.z + (ex_b - p.x) * inv_sx, has_x);
            let zy_b = select(NEVER, p.z + (ey_b - p.y) * inv_sy, has_y);
            let z_bout = min(min(zx_b, zy_b), tallest);
            let b_lo = i32(floor(z));
            if b_lo >= i32(btop) {
                if z_bout >= tallest {
                    break;
                }
                if zx_b <= zy_b {
                    z = zx_b;
                    vx = select(bwx * 4 - 1, (bwx + 1) * 4, sx > 0.0);
                    vy = clamp(i32(floor(p.y + sy * (z - p.z))), bwy * 4, bwy * 4 + 3);
                } else {
                    z = zy_b;
                    vy = select(bwy * 4 - 1, (bwy + 1) * 4, sy > 0.0);
                    vx = clamp(i32(floor(p.x + sx * (z - p.z))), bwx * 4, bwx * 4 + 3);
                }
                zx = select(NEVER, p.z + (f32(select(vx, vx + 1, sx > 0.0)) - p.x) * inv_sx, has_x);
                zy = select(NEVER, p.z + (f32(select(vy, vy + 1, sy > 0.0)) - p.y) * inv_sy, has_y);
                continue;
            }
        }
        let zout = min(min(zx, zy), tallest);
        let lo = i32(floor(z));
        let hi = max(lo, i32(ceil(zout)) - 1);
        let lx = vx & 15;
        let ly = vy & 15;
        if bs != NONE && c_col_any(bs, lx, ly, lo, hi) {
            return true;
        }
        if bd != NONE {
            if fast_dyn {
                if c_col_any(bd, lx, ly, lo, hi) {
                    return true;
                }
            } else if lo < i32(c_vtop(bd, u32(lx + 16 * ly)))
                && f_highest(1u, NONE, bd, vx, vy, lo, hi, through).k >= 0 {
                return true;
            }
        }
        if zout >= tallest {
            break;
        }
        if zx <= zy {
            vx += step_x;
            z = zx;
            zx += delta_vx;
        } else {
            vy += step_y;
            z = zy;
            zy += delta_vy;
        }
    }
    return false;
}

// The face of voxel layer `k` the ray from `p` along `d` came in by,
// entering its column at `tin`: a side if it came in at the voxel's height
// (the side it crossed into the column by), else its top coming down or
// its underside going up.
fn entered(p: vec3<f32>, d: vec3<f32>, tin: f32, k: i32) -> u32 {
    let z = p.z + d.z * tin;
    if tin > 0.0 && z >= f32(k) && z <= f32(k + 1) {
        let at = p.xy + d.xy * tin;
        let off = abs(at - round(at));
        if off.x < off.y {
            return select(F_XPOS, F_XNEG, d.x > 0.0);
        }
        return select(F_YPOS, F_YNEG, d.y > 0.0);
    }
    return select(F_UNDER, F_TOP, d.z < 0.0);
}
