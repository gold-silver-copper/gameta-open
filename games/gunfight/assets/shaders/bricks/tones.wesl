import package::shaders::bricks::data::{MATERIAL_WORDS, OWNER_WORDS, Seen, T_MATERIALS, W_DYNAMIC, W_STATIC, marks, owners, paints, tables, view};
import package::shaders::bricks::ground::{ground_tone};
import package::shaders::bricks::paint::{paint_at};
import package::shaders::bricks::palette::{shift, tone};
// ---- the world's voxels' tones (each its material's, materials.ron) ----

// Material `m`'s tone `t` (its place in its row's tones; past its last,
// its first): its palette code (tables.rs `material_words`).
fn material_tone(m: u32, t: u32) -> u32 {
    let b = T_MATERIALS + m * MATERIAL_WORDS;
    let i = select(0u, t, t < tables[b + 12u]);
    return (tables[b + i / 4u] >> ((i % 4u) * 8u)) & 255u;
}

// Owner `slot`'s word `w` (as a float: `ow_f`; tables.rs `owner_words`).
fn ow(slot: u32, w: u32) -> u32 {
    return owners[slot * OWNER_WORDS + w];
}

fn ow_f(slot: u32, w: u32) -> f32 {
    return bitcast<f32>(owners[slot * OWNER_WORDS + w]);
}

// World pixel `(i, j)`'s centre in owner `slot`'s own frame (m).
fn owner_local(slot: u32, i: i32, j: i32) -> vec2<f32> {
    let p = (vec2<f32>(f32(i), f32(j)) + 0.5) / view.d;
    let dv = p - vec2<f32>(ow_f(slot, 1u), ow_f(slot, 2u));
    let c = ow_f(slot, 3u);
    let s = ow_f(slot, 4u);
    return vec2<f32>(c * dv.x + s * dv.y, -s * dv.x + c * dv.y);
}

// Where a mark's key starts its probe in the table (marks.rs `mark_hash`).
fn mark_hash(a: u32, b: u32) -> u32 {
    var h = (a * 0x9e3779b1u) ^ (b * 0x85ebca77u);
    h = h ^ (h >> 15u);
    h = h * 0x2c1b3c6du;
    return h ^ (h >> 12u);
}

// What lies on owner `slot`'s voxel `(i, j, k)` (its column in its own
// grid, and that voxel up), as the marks' table has it (marks.rs): the
// material + 1 of what coats it in its low byte, and whether it is
// cracked (bit 8); 0 nothing.
fn marked(slot: u32, i: i32, j: i32, k: i32) -> u32 {
    if view.n_marks == 0u || k < 0 {
        return 0u;
    }
    let half = vec2<f32>(ow_f(slot, 5u), ow_f(slot, 6u));
    let q = (owner_local(slot, i, j) + half) / ow_f(slot, 8u);
    if q.x < 0.0 || q.y < 0.0 {
        return 0u;
    }
    let nx = ow(slot, 7u);
    if u32(q.x) >= nx {
        return 0u;
    }
    let a = slot + 1u;
    let b = ((u32(q.y) * nx + u32(q.x)) << 8u) | u32(min(k, 255));
    var at = mark_hash(a, b) & (view.n_marks - 1u);
    for (var n = 0u; n < view.n_marks; n++) {
        let w = marks[at * 3u];
        if w == 0u {
            return 0u;
        }
        if w == a && marks[at * 3u + 1u] == b {
            return marks[at * 3u + 2u];
        }
        at = (at + 1u) & (view.n_marks - 1u);
    }
    return 0u;
}

// A voxel of the world's: its material's tone, a step darker where it is
// cracked; what coats it, its coat's material's tone.
fn static_tone(i: i32, j: i32, k: i32, e: u32) -> u32 {
    let t = bare_tone(i, j, k, e);
    let slot = ((e >> 16u) & 0x7fffu) - 1u;
    if slot >= view.n_owners {
        return t;
    }
    let m = marked(slot, i, j, k);
    if (m & 255u) > 0u {
        return material_tone((m & 255u) - 1u, 0u);
    }
    if (m & 512u) != 0u {
        return shift(t, -2);
    }
    if (m & 256u) != 0u {
        return shift(t, -1);
    }
    return t;
}

// A static voxel's own tone, without the marks laid on it since: its
// material's tone (`e`'s low bytes: its material and tone).
fn bare_tone(i: i32, j: i32, k: i32, e: u32) -> u32 {
    let m = (e >> 8u) & 255u;
    let t = e & 255u;
    return material_tone(m, t);
}

// The ground's tone at world `(x, y)` as the weather leaves it: a step
// darker wet (the rain on it), what it is otherwise.
fn ground_as_is(t: u32, x: i32, y: i32) -> u32 {
    if wet() {
        return shift(t, -1);
    }
    return t;
}

// Whether what a ray met glows: a moving thing's voxel whose paint says so
// (a flash, a tracer, a blast's fire, a spark), drawn in its own tone, no
// light traced.
fn glows(s: Seen) -> bool {
    if s.who.kind != W_DYNAMIC {
        return false;
    }
    let n = (s.who.e >> 1u) - 1u;
    return n < view.n_paints && paints[n].glow != 0u;
}

fn tone_of(s: Seen) -> u32 {
    switch s.who.kind {
        case 0u: {
            // What coats the ground there (overlay.rs): a tone's code + 1.
            let p = paint_at(s.x, s.y).x;
            if p > 0u {
                return ground_as_is(p - 1u, s.x, s.y);
            }
            return ground_as_is(ground_tone(s.x, s.y), s.x, s.y);
        }
        case 2u: {
            return static_tone(s.x, s.y, s.k, s.who.e);
        }
        default: {
            let n = (s.who.e >> 1u) - 1u;
            if n >= view.n_paints {
                return tone(0u, 2u);
            }
            return paints[n].tone & 255u;
        }
    }
}

// ---- the weather and the veil ----

// The ground wet (the rain's).
fn wet() -> bool {
    return (view.flags & 1u) != 0u;
}

// ---- how a face reflects (stage 7) ----

// Face `s`'s gloss: its roughness and how much it reflects at its normal
// (its material's look; 0 matte): a voxel of the world's by its material.
fn gloss_of(s: Seen) -> vec2<f32> {
    if s.who.kind == W_STATIC {
        var m = (s.who.e >> 8u) & 255u;
        let slot = ((s.who.e >> 16u) & 0x7fffu) - 1u;
        if slot < view.n_owners {
            let mk = marked(slot, s.x, s.y, s.k);
            if (mk & 255u) > 0u {
                m = (mk & 255u) - 1u;
            }
        }
        return gloss_word(tables[T_MATERIALS + m * MATERIAL_WORDS + 15u]);
    }
    return vec2<f32>(0.0);
}

fn gloss_word(w: u32) -> vec2<f32> {
    return vec2<f32>(f32(w & 0xffffu), f32(w >> 16u)) / 65535.0;
}

// Whether a moving voxel is lit flat (its paint's tone's bit 12, a person
// or what it holds: `people::Group::Model`).
fn flat_lit(s: Seen) -> bool {
    if s.who.kind != W_DYNAMIC || view.far_m > 0.0 {
        return false;
    }
    let n = (s.who.e >> 1u) - 1u;
    return n < view.n_paints && ((paints[n].tone >> 12u) & 1u) != 0u;
}
