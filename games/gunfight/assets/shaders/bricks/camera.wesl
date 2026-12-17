import package::shaders::bricks::data::{AX_NONE, AX_X, AX_Y, F_TOP, F_XNEG, F_XPOS, F_YNEG, F_YPOS, Met, NONE, Pass, Ray, Seen, W_NONE, Who};
import package::shaders::bricks::ground::{f_btop, f_highest, f_highest_primary, f_top};
import package::shaders::bricks::world::{d_col, s_col};

fn face_in(axis: u32, r: Ray) -> u32 {
    if axis == AX_X {
        return select(F_XPOS, F_XNEG, r.dx < 0);
    }
    if axis == AX_Y {
        return select(F_YPOS, F_YNEG, r.dy < 0);
    }
    return F_TOP;
}

// Whether a camera's ray stays in its own pixel's column down from `g`.
fn stays_in_column(r: Ray, g: i32) -> bool {
    let lx = 2 * r.dx * g;
    let ly = 2 * r.dy * g;
    return lx >= -r.h && lx < r.h && ly >= -r.h && ly < r.h;
}

// The camera's ray to world pixel `r`, coming down from `z0`, through what it
// passes (`through`): flat float-z DDA with 16x16 chunk and 4x4 brick skipping
// and zero per-step divisions.
fn camera_ray(r: Ray, z0: i32, through: Pass) -> Seen {
    let plane = Seen(r.i, r.j, -1, F_TOP, Who(W_NONE, 0u), 0.0);
    if z0 <= 0 {
        return plane;
    }
    let primary = !through.moving && !through.still && through.slot == 0u && through.holder == 0u && !through.glow;
    if stays_in_column(r, z0) {
        let bs = s_col(r.i >> 4u, r.j >> 4u);
        let bd = d_col(r.i >> 4u, r.j >> 4u);
        var m: Met;
        if primary {
            m = f_highest_primary(bs, bd, r.i, r.j, 0, z0 - 1);
        } else {
            m = f_highest(0u, bs, bd, r.i, r.j, 0, z0 - 1, through);
        }
        if m.k >= 0 {
            return Seen(r.i, r.j, m.k, F_TOP, m.who, f32(m.k + 1));
        }
        return plane;
    }
    let hf = f32(r.h);
    let ox = f32(r.i) + 0.5;
    let oy = f32(r.j) + 0.5;
    let sx = f32(r.dx) / hf;
    let sy = f32(r.dy) / hf;
    let has_x = r.dx != 0;
    let has_y = r.dy != 0;
    let inv_sx = select(0.0, hf / f32(r.dx), has_x);
    let inv_sy = select(0.0, hf / f32(r.dy), has_y);
    let step_x = select(1, -1, r.dx > 0);
    let step_y = select(1, -1, r.dy > 0);
    let delta_vx = abs(inv_sx);
    let delta_vy = abs(inv_sy);

    var z = f32(z0);
    var vx = i32(floor(ox + sx * z));
    var vy = i32(floor(oy + sy * z));
    var axis = AX_NONE;

    var cur_cx = 0x7fffffff;
    var cur_cy = 0x7fffffff;
    var bs = NONE;
    var bd = NONE;
    var ctop = 0u;

    var cur_bx = 0x7fffffff;
    var cur_by = 0x7fffffff;
    var btop = 0u;
    var brick_ok = false;

    var zx = select(-1.0, (f32(select(vx + 1, vx, r.dx > 0)) - ox) * inv_sx, has_x);
    var zy = select(-1.0, (f32(select(vy + 1, vy, r.dy > 0)) - oy) * inv_sy, has_y);

    for (var iter = 0; iter < 128; iter++) {
        if z <= 0.0 {
            break;
        }
        let cx = vx >> 4u;
        let cy = vy >> 4u;
        if cx != cur_cx || cy != cur_cy {
            cur_cx = cx;
            cur_cy = cy;
            bs = s_col(cx, cy);
            bd = d_col(cx, cy);
            ctop = f_top(0u, bs, bd, through);
            cur_bx = 0x7fffffff;
            let ex_c = f32(select((cx + 1) * 16, cx * 16, r.dx > 0));
            let ey_c = f32(select((cy + 1) * 16, cy * 16, r.dy > 0));
            let zx_c = select(-1.0, (ex_c - ox) * inv_sx, has_x);
            let zy_c = select(-1.0, (ey_c - oy) * inv_sy, has_y);
            let z_cout = max(max(zx_c, zy_c), 0.0);
            if ctop == 0u || z_cout >= f32(ctop) {
                if z_cout <= 0.0 {
                    break;
                }
                if zx_c >= zy_c {
                    z = zx_c;
                    vx = select((cx + 1) * 16, cx * 16 - 1, r.dx > 0);
                    vy = clamp(i32(floor(oy + sy * z)), cy * 16, cy * 16 + 15);
                    axis = AX_X;
                } else {
                    z = zy_c;
                    vy = select((cy + 1) * 16, cy * 16 - 1, r.dy > 0);
                    vx = clamp(i32(floor(ox + sx * z)), cx * 16, cx * 16 + 15);
                    axis = AX_Y;
                }
                zx = select(-1.0, (f32(select(vx + 1, vx, r.dx > 0)) - ox) * inv_sx, has_x);
                zy = select(-1.0, (f32(select(vy + 1, vy, r.dy > 0)) - oy) * inv_sy, has_y);
                continue;
            }
            if z > f32(ctop) {
                z = f32(ctop);
                vx = clamp(i32(floor(ox + sx * z)), cx * 16, cx * 16 + 15);
                vy = clamp(i32(floor(oy + sy * z)), cy * 16, cy * 16 + 15);
                axis = AX_NONE;
                zx = select(-1.0, (f32(select(vx + 1, vx, r.dx > 0)) - ox) * inv_sx, has_x);
                zy = select(-1.0, (f32(select(vy + 1, vy, r.dy > 0)) - oy) * inv_sy, has_y);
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
            let ex_b = f32(select((bwx + 1) * 4, bwx * 4, r.dx > 0));
            let ey_b = f32(select((bwy + 1) * 4, bwy * 4, r.dy > 0));
            let zx_b = select(-1.0, (ex_b - ox) * inv_sx, has_x);
            let zy_b = select(-1.0, (ey_b - oy) * inv_sy, has_y);
            let z_bout = max(max(zx_b, zy_b), 0.0);
            brick_ok = btop > 0u && z_bout < f32(btop);
            if !brick_ok {
                if z_bout <= 0.0 {
                    break;
                }
                if zx_b >= zy_b {
                    z = zx_b;
                    vx = select((bwx + 1) * 4, bwx * 4 - 1, r.dx > 0);
                    vy = clamp(i32(floor(oy + sy * z)), bwy * 4, bwy * 4 + 3);
                    axis = AX_X;
                } else {
                    z = zy_b;
                    vy = select((bwy + 1) * 4, bwy * 4 - 1, r.dy > 0);
                    vx = clamp(i32(floor(ox + sx * z)), bwx * 4, bwx * 4 + 3);
                    axis = AX_Y;
                }
                zx = select(-1.0, (f32(select(vx + 1, vx, r.dx > 0)) - ox) * inv_sx, has_x);
                zy = select(-1.0, (f32(select(vy + 1, vy, r.dy > 0)) - oy) * inv_sy, has_y);
                continue;
            }
            if z > f32(btop) {
                z = f32(btop);
                vx = clamp(i32(floor(ox + sx * z)), bwx * 4, bwx * 4 + 3);
                vy = clamp(i32(floor(oy + sy * z)), bwy * 4, bwy * 4 + 3);
                axis = AX_NONE;
                zx = select(-1.0, (f32(select(vx + 1, vx, r.dx > 0)) - ox) * inv_sx, has_x);
                zy = select(-1.0, (f32(select(vy + 1, vy, r.dy > 0)) - oy) * inv_sy, has_y);
            }
        }
        let zout = max(max(zx, zy), 0.0);
        let lo = i32(floor(zout));
        let hi = min(i32(ceil(z)) - 1, i32(btop) - 1);
        if hi >= lo {
            var m: Met;
            if primary {
                m = f_highest_primary(bs, bd, vx, vy, lo, hi);
            } else {
                m = f_highest(0u, bs, bd, vx, vy, lo, hi, through);
            }
            if m.k >= 0 {
                let side = axis != AX_NONE && z <= f32(m.k + 1) + 1e-4;
                if side {
                    return Seen(vx, vy, m.k, face_in(axis, r), m.who, z);
                }
                return Seen(vx, vy, m.k, F_TOP, m.who, f32(m.k + 1));
            }
        }
        if zout <= 0.0 {
            break;
        }
        if zx >= zy {
            vx += step_x;
            z = zx;
            zx -= delta_vx;
            axis = AX_X;
        } else {
            vy += step_y;
            z = zy;
            zy -= delta_vy;
            axis = AX_Y;
        }
    }
    return plane;
}
