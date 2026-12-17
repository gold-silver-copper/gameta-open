import package::shaders::bricks::arith::{hash_3d, noise, rem_euclid, rround};
import package::shaders::bricks::data::{F_TOP, MATERIAL_WORDS, Met, NONE, OWNER_WORDS, Pass, THING, T_GROUND, T_GROUNDS, T_MATERIALS, W_DYNAMIC, W_NONE, W_STATIC, Who, owners, paints, tables, view};
import package::shaders::bricks::palette::{tone};
import package::shaders::bricks::world::{c_any, c_btop, c_highest, c_highest_to, c_top, c_vtop, tf};
// ---- the ground (the simulation's ground matter, tables.rs `ground_words`) ----

// The material of the ground's matter under world pixel `(x, y)` (its
// top voxel's: tables.rs `ground_map`): a word for each half-metre cell
// over the map, its material + 1, or (its high bit) where its columns'
// differ, which of the records of their materials (a byte each, its 8 x 8
// columns at 16 a metre); past the map, the field's.
fn ground_material(x: i32, y: i32) -> u32 {
    let m = (vec2<f32>(f32(x), f32(y)) + 0.5) / view.d;
    let c = vec2<i32>(floor(m * 2.0)) - vec2<i32>(bitcast<i32>(tables[T_GROUND]), bitcast<i32>(tables[T_GROUND + 1u]));
    let w = tables[T_GROUND + 2u];
    let h = tables[T_GROUND + 3u];
    if c.x < 0 || c.y < 0 || u32(c.x) >= w || u32(c.y) >= h {
        return tables[T_GROUND + 4u];
    }
    let word = tables[T_GROUND + 5u + u32(c.y) * w + u32(c.x)];
    if (word & 0x80000000u) == 0u {
        return word;
    }
    let col = vec2<i32>(floor(m * 16.0)) & vec2<i32>(7);
    let n = u32(col.x + col.y * 8);
    let at = T_GROUND + 5u + w * h + (word & 0x7fffffffu) * 16u + n / 4u;
    return (tables[at] >> ((n % 4u) * 8u)) & 255u;
}

// The ground's look under world pixel `(x, y)`: its material's ground
// recipe + 1 (0: it has none, drawn in its material's first tone).
fn ground_kind(x: i32, y: i32) -> u32 {
    let m = ground_material(x, y);
    return tables[T_MATERIALS + m * MATERIAL_WORDS + 14u];
}

// The ground's tone at world pixel `(x, y)`: its material's look drawn
// flat on its matter (voxels.ron's `grounds`: its steps in clusters fixed
// to the world, mostly its first, a second colour patched through it, and
// what its top looks like below a voxel: blades, stones, slabs' joints,
// litter); a material with no ground look, its first tone.
fn ground_tone(x: i32, y: i32) -> u32 {
    let mat = ground_material(x, y);
    let kind = tables[T_MATERIALS + mat * MATERIAL_WORDS + 14u];
    if kind == 0u {
        return tables[T_MATERIALS + mat * MATERIAL_WORDS] & 255u;
    }
    let g = T_GROUNDS + (kind - 1u) * 16u;
    let ramp = tables[g];
    let detail_kind = tables[g + 9u];
    if detail_kind != 0u {
        let share = tf(g + 10u);
        let list = max(tables[g + 12u], 1u);
        switch detail_kind {
            case 1u: {
                if hash_3d(x, y, 1) < share {
                    return tables[g + 12u];
                }
            }
            case 2u: {
                if hash_3d(x, y, 1) < share {
                    return tone(ramp, tables[g + 13u + min(u32(hash_3d(x, y, 4) * f32(list)), list - 1u)]);
                }
            }
            case 3u: {
                let px = i32(max(rround(tf(g + 11u) * view.d), 2.0));
                if rem_euclid(x, px) == 0 || rem_euclid(y, px) == 0 {
                    return tables[g + 12u];
                }
            }
            case 5u: {
                if hash_3d(x, y, 1) < share {
                    return tables[g + 13u + min(u32(hash_3d(x, y, 6) * f32(list)), list - 1u)];
                }
            }
            default: {}
        }
    }
    let m = (vec2<f32>(f32(x), f32(y)) + 0.5) / view.d;
    if tables[g + 5u] == 1u {
        let inv_size = 1.0 / tf(g + 8u);
        if noise(m * inv_size, 9) * 0.8 + noise(m * (inv_size * 4.0), 10) * 0.2 < tf(g + 7u) {
            return tables[g + 6u];
        }
    }
    let count = max(tables[g + 1u], 1u);
    var pick = 0u;
    if count > 1u {
        let n = noise(m * 1.4285715, 2) * 0.7 + noise(m * 5.5555553, 4) * 0.3;
        if n > 0.72 {
            pick = 2u;
        } else if n > 0.58 {
            pick = 1u;
        }
    }
    return tone(ramp, tables[g + 2u + min(pick, count - 1u)]);
}

// Whether moving voxel entry `e` is owner `holder`'s (its number + 1; 0
// none: no one's).
fn held_by(e: u32, holder: u32) -> bool {
    let n = (e >> 1u) - 1u;
    return holder != 0u && n < view.n_paints && paints[n].owner == holder;
}

// Whether static voxel entry `e`'s owner moves (a door, the gate, the
// moving cover).
fn owner_moves(e: u32) -> bool {
    let slot = ((e >> 16u) & 0x7fffu) - 1u;
    return slot < view.n_owners && (owners[slot * OWNER_WORDS] & 256u) != 0u;
}

// Whether the walk passes static voxel entry `e`.
fn passes_static(e: u32, through: Pass) -> bool {
    return (through.slot != 0u && ((e >> 16u) & 0x7fffu) == through.slot) || (through.still && owner_moves(e));
}

// Whether the walk passes moving voxel entry `e`: a thing's as a static
// voxel of its owner's, else a moving thing's.
fn passes_moving(e: u32, through: Pass) -> bool {
    if (e & THING) != 0u {
        return passes_static(e & ~THING, through);
    }
    return through.moving || held_by(e, through.holder) || (through.glow && glowing(e));
}

// Whether moving voxel entry `e` (not a thing's) glows: its paint's say.
fn glowing(e: u32) -> bool {
    let n = (e >> 1u) - 1u;
    return n < view.n_paints && paints[n].glow != 0u;
}

// Fast primary-ray column query when `through` passes nothing
// (`!moving && !still && slot == 0 && holder == 0 && !glow`): checks `c_vtop`
// first, tests the taller of `(bs, bd)` first, and shrinks the second's lower
// bound to `best.k + 1`.
fn f_highest_primary(bs: u32, bd: u32, x: i32, y: i32, lo: i32, hi: i32) -> Met {
    let lx = x & 15;
    let ly = y & 15;
    let col = u32(lx + 16 * ly);
    let ts = select(0, i32(c_vtop(bs, col)), bs != NONE);
    let td = select(0, i32(c_vtop(bd, col)), bd != NONE);
    if max(ts, td) <= lo {
        return Met(-1, Who(W_NONE, 0u), x, y, F_TOP);
    }
    var best = Met(-1, Who(W_NONE, 0u), x, y, F_TOP);
    if td > ts {
        if td > lo {
            let h = c_highest_to(bd, lx, ly, lo, min(hi, td - 1));
            if h.k >= 0 {
                if (h.e & THING) != 0u {
                    best = Met(h.k, Who(W_STATIC, h.e & ~THING), x, y, F_TOP);
                } else {
                    best = Met(h.k, Who(W_DYNAMIC, h.e), x, y, F_TOP);
                }
            }
        }
        let lo_s = max(lo, best.k + 1);
        if ts > lo_s {
            let s = c_highest_to(bs, lx, ly, lo_s, min(hi, ts - 1));
            if s.k >= 0 {
                best = Met(s.k, Who(W_STATIC, s.e), x, y, F_TOP);
            }
        }
    } else {
        if ts > lo {
            let s = c_highest_to(bs, lx, ly, lo, min(hi, ts - 1));
            if s.k >= 0 {
                best = Met(s.k, Who(W_STATIC, s.e), x, y, F_TOP);
            }
        }
        let lo_d = max(lo, best.k + 1);
        if td > lo_d {
            let h = c_highest_to(bd, lx, ly, lo_d, min(hi, td - 1));
            if h.k >= 0 {
                if (h.e & THING) != 0u {
                    best = Met(h.k, Who(W_STATIC, h.e & ~THING), x, y, F_TOP);
                } else {
                    best = Met(h.k, Who(W_DYNAMIC, h.e), x, y, F_TOP);
                }
            }
        }
    }
    return best;
}

// The highest voxel of world column `(x, y)` from `lo` to `hi`: a moving
// thing's or a static one's (mode 1: moving things only), but what the
// walk passes (`through`).
fn f_highest(mode: u32, bs0: u32, bd0: u32, x: i32, y: i32, lo: i32, hi: i32, through: Pass) -> Met {
    let lx = x & 15;
    let ly = y & 15;
    let bd = bd0;
    let bs = bs0;
    var best = Met(-1, Who(W_NONE, 0u), x, y, F_TOP);
    if bd != NONE {
        var h = c_highest(bd, lx, ly, lo, hi);
        while h.k >= 0 && passes_moving(h.e, through) {
            h = c_highest(bd, lx, ly, lo, h.k - 1);
        }
        if h.k >= 0 {
            // A thing's voxel is met as its owner's static voxel.
            if (h.e & THING) != 0u {
                best = Met(h.k, Who(W_STATIC, h.e & ~THING), x, y, F_TOP);
            } else {
                best = Met(h.k, Who(W_DYNAMIC, h.e), x, y, F_TOP);
            }
        }
    }
    if mode == 1u {
        return best;
    }
    if bs != NONE {
        var s = c_highest(bs, lx, ly, lo, hi);
        while s.k >= 0 && passes_static(s.e, through) {
            s = c_highest(bs, lx, ly, lo, s.k - 1);
        }
        if s.k >= 0 && (best.k < 0 || s.k > best.k) {
            best = Met(s.k, Who(W_STATIC, s.e), x, y, F_TOP);
        }
    }
    return best;
}

// A chunk column's highest voxel + 1, what moves left out if the walk
// passes it.
fn f_top(mode: u32, bs: u32, bd: u32, through: Pass) -> u32 {
    var st = 0u;
    if mode == 0u && bs != NONE {
        st = c_top(bs);
    }
    // (A walk that passes moving things still meets the things in them.)
    if bd != NONE {
        st = max(st, c_top(bd));
    }
    return st;
}

// The highest voxel + 1 of brick column `(bx, by)`.
fn f_btop(bs: u32, bd: u32, bx: i32, by: i32) -> u32 {
    var top = 0u;
    if bs != NONE {
        top = c_btop(bs, bx, by);
    }
    if bd != NONE {
        top = max(top, c_btop(bd, bx, by));
    }
    return top;
}

// Whether brick column `(bx, by)` holds a voxel in `lo..=hi`.
fn f_brick_any(mode: u32, bs: u32, bd: u32, bx: i32, by: i32, lo: i32, hi: i32, through: Pass) -> bool {
    var any = false;
    if mode == 0u && bs != NONE {
        any = c_any(bs, bx, by, lo, hi);
    }
    if !any && bd != NONE {
        any = c_any(bd, bx, by, lo, hi);
    }
    return any;
}
