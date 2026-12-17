// A sooty tree trunk with the newest generation of moths resting on it, one a
// place (BK_COLS round its near side by BK_ROWS up): D(BK_SLOTS + place) 0
// empty, 1 dark (AA), 2 dark (Aa: one A is enough for the dark wings), 3 pale
// (aa). Those of them that did not live to breed lie on the ground before
// the trunk: D(BK_SLOTS + BK_COLS * BK_ROWS + place) 1 for each, on a grid of
// BK_GROUND places.

const BK_COLS: f32 = 16.0;
const BK_ROWS: f32 = 13.0;
const BK_SLOTS: i32 = 16;
const BK_R: f32 = 1.1;
const BK_SPAN: f32 = 2.4;
const BK_G: vec2<f32> = vec2<f32>(25.0, 4.0);

fn bk_moth(q0: vec3<f32>) -> f32 {
    let q = q0 / 0.65;
    // Body along y, two wings spread flat in xy (the surface's plane), z out of it.
    var d = sd_capsule(q, vec3<f32>(0.0, -0.05, 0.0), vec3<f32>(0.0, 0.05, 0.0), 0.012);
    let w = vec3<f32>(abs(q.x), q.y, q.z);
    let wing = sd_box(vec3<f32>(w.x - 0.05, w.y + 0.01 - w.x * 0.35, w.z), vec3<f32>(0.045, 0.035, 0.003));
    return min(d, wing - 0.004) * 0.65;
}

fn map_bark(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    // The trunk, its bark furrowed.
    let r = length(p.xz);
    let a = atan2(p.x, p.z);
    let furrow = 0.018 * sin(a * 26.0 + sin(p.y * 2.0) * 0.8) + 0.006 * sin(p.y * 31.0 + a * 7.0);
    o = un(o, U2((r - BK_R - furrow) * 0.7, 0.0));
    // The moths on it.
    if (r < BK_R + 0.12 && p.y > 0.2 && p.y < 3.25) {
        let ci = clamp(round((a / BK_SPAN + 0.5) * BK_COLS - 0.5), 0.0, BK_COLS - 1.0);
        let ri = clamp(round((p.y - 0.4) / 0.22), 0.0, BK_ROWS - 1.0);
        let kind = D(BK_SLOTS + i32(ri * BK_COLS + ci));
        if (kind > 0.5) {
            let jit = hash3(vec3<f32>(ci, ri, 4.0)) - 0.5;
            let ca = ((ci + 0.5) / BK_COLS - 0.5) * BK_SPAN + jit.x * 0.08;
            let cy = 0.4 + ri * 0.22 + jit.y * 0.1;
            // Into the moth's frame: x round the trunk, y up, z out of the bark.
            let n = vec3<f32>(sin(ca), 0.0, cos(ca));
            let t = vec3<f32>(cos(ca), 0.0, -sin(ca));
            let c = n * (BK_R + 0.03) + vec3<f32>(0.0, cy, 0.0);
            let rel = p - c;
            let tilt = rot2(jit.z * 1.2);
            let l = tilt * vec2<f32>(dot(rel, t), rel.y);
            let q = vec3<f32>(l.x, l.y, dot(rel, n));
            o = un(o, U2(bk_moth(q), select(21.0, 6.0, kind > 2.5)));
        }
        o.x = min(o.x, 0.06);
    }
    // Those that did not live to breed, on the ground before it.
    let gl = vec2<f32>(-1.5, 1.35);
    let gc = clamp(floor((p.xz - gl) / vec2<f32>(0.12, 0.2)), vec2<f32>(0.0), BK_G - 1.0);
    if (p.y < 0.1 && p.z > gl.y - 0.1) {
        let cell = gc.y * BK_G.x + gc.x;
        if (D(BK_SLOTS + i32(BK_COLS * BK_ROWS + cell)) > 0.5) {
            let c = vec3<f32>(gl.x + (gc.x + 0.5) * 0.12, 0.012, gl.y + (gc.y + 0.5) * 0.2);
            let rr = rot2(hash(vec3<f32>(gc, 6.0)) * TAU);
            let rel = p - c;
            let l = rr * rel.xz;
            o = un(o, U2(bk_moth(vec3<f32>(l.x, l.y, rel.y)), 6.0));
        }
        o.x = min(o.x, max(0.1 - p.y, 0.0) + 0.02);
    }
    return o;
}

fn vol_bark(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_bark(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
