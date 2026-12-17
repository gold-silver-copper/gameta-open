// A sealed glass vial of a radioactive solution standing on a lead block, its nuclei one
// bead a cell of a lattice filling it from the bottom: D(0) nuclei, in layers D(3) of
// D(4) cells each, the cells D(2) a side; each layer's cells in D(1) rows across z, row j
// starting at cell D(VIAL_ROWS + 2j) of the layer and running D(VIAL_ROWS + 2j + 1) cells
// either side of the axis. Nucleus i's kind at D(16 + 2i) (1 the parent, 2 the daughter it
// became, 3 that daughter decayed too) and D(17 + 2i) how far through the flash of its last
// decay it is (0 just now, 1 and more: over).

const VIAL_AT: i32 = 16;
const VIAL_ROWS: i32 = 3016;
const VIAL_R: f32 = 0.74;
const VIAL_LATTICE: f32 = 0.62;
const VIAL_FOOT: f32 = 0.06;
const VIAL_TOP: f32 = 2.2;

// Nucleus index at a cell (column from the axis, row, layer), or -1.
fn vial_index(cell: vec3<f32>) -> i32 {
    let rows = D(1);
    if (cell.y < 0.0 || cell.y >= D(3) || cell.z < 0.0 || cell.z >= rows) { return -1; }
    let j = i32(cell.z);
    let start = D(VIAL_ROWS + 2 * j);
    let half = D(VIAL_ROWS + 2 * j + 1);
    if (cell.x < -half || cell.x >= half) { return -1; }
    let i = i32(cell.y * D(4) + start + cell.x + half);
    if (i >= i32(D(0))) { return -1; }
    return i;
}

fn vial_fill() -> f32 { return VIAL_FOOT + ceil(D(0) / max(D(4), 1.0)) * D(2); }

fn map_vial(p: vec3<f32>) -> vec2<f32> {
    let g = D(2);
    // The bench, the lead block under the vial, the vial's cap.
    var o = U2(sd_box(p - vec3<f32>(0.0, -0.32, 0.0), vec3<f32>(2.6, 0.02, 1.8)), 0.0);
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, -0.15, 0.0), vec3<f32>(VIAL_R + 0.3, 0.16, VIAL_R + 0.3), 0.03), 13.0));
    o = un(o, U2(sd_cyl(p - vec3<f32>(0.0, VIAL_TOP + 0.1, 0.0), VIAL_R + 0.05, 0.12) - 0.02, 22.0));
    o = un(o, U2(sd_cyl(p - vec3<f32>(0.0, VIAL_FOOT - 0.03, 0.0), VIAL_R, 0.02), 13.0));
    // The nuclei.
    let rows = D(1);
    let half = rows * g * 0.5;
    if (length(p.xz) < VIAL_LATTICE + g * 1.5 && p.y > VIAL_FOOT - g && p.y < VIAL_FOOT + (D(3) + 1.0) * g) {
        let q = vec3<f32>(p.x / g, (p.y - VIAL_FOOT) / g, (p.z + half) / g);
        let cell = floor(q);
        let local = q - cell - 0.5;
        let edge = (0.5 - max(abs(local.x), max(abs(local.y), abs(local.z)))) * g;
        let i = vial_index(cell);
        if (i >= 0) {
            let k = D(VIAL_AT + 2 * i);
            let flash = D(VIAL_AT + 2 * i + 1) < 1.0;
            let c = vec3<f32>((cell.x + 0.5) * g, VIAL_FOOT + (cell.y + 0.5) * g, (cell.z + 0.5) * g - half);
            var r = g * 0.24;
            var m = 9.0;
            if (k > 1.5 && k < 2.5) { m = select(18.0, 8.0, flash); r = select(g * 0.24, g * 0.32, flash); }
            if (k > 2.5) { m = select(21.0, 15.0, flash); r = select(g * 0.13, g * 0.3, flash); }
            o = un(o, U2(min(sd_sphere(p - c, r), max(edge, 0.0) + 0.01), m));
        } else {
            o = un(o, U2(max(edge, 0.0) + 0.01, 0.0));
        }
    }
    return o;
}

fn paint_vial(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

// The ray's entry and exit of the vial's inside (an upright cylinder from the foot to `top`).
fn vial_span(ro: vec3<f32>, rd: vec3<f32>, r: f32, top: f32) -> vec2<f32> {
    let a = dot(rd.xz, rd.xz);
    if (a < 1e-6) { return vec2<f32>(1.0, -1.0); }
    let b = dot(ro.xz, rd.xz);
    let c = dot(ro.xz, ro.xz) - r * r;
    let h = b * b - a * c;
    if (h < 0.0) { return vec2<f32>(1.0, -1.0); }
    let s = sqrt(h);
    var t0 = (-b - s) / a;
    var t1 = (-b + s) / a;
    // Clip to the foot and the top.
    let ya = (VIAL_FOOT - ro.y) / rd.y;
    let yb = (top - ro.y) / rd.y;
    t0 = max(t0, min(ya, yb));
    t1 = min(t1, max(ya, yb));
    return vec2<f32>(t0, t1);
}

// The glass, bright where the ray grazes it, and the solution faintly lit inside.
fn vol_vial(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let a = dot(rd.xz, rd.xz);
    let b = dot(ro.xz, rd.xz);
    let cc = dot(ro.xz, ro.xz) - VIAL_R * VIAL_R;
    let h = b * b - a * cc;
    if (a > 1e-6 && h > 0.0) {
        let s = sqrt(h);
        for (var k = 0; k < 2; k++) {
            let t = select((-b + s) / a, (-b - s) / a, k == 0);
            let w = ro + rd * t;
            if (t <= 0.0 || t >= tmax || w.y < VIAL_FOOT - 0.05 || w.y > VIAL_TOP) { continue; }
            let n = normalize(vec3<f32>(w.x, 0.0, w.z));
            let graze = 1.0 - abs(dot(n, rd));
            c += vec3<f32>(0.5, 0.6, 0.75) * (0.02 + 0.3 * pow(graze, 4.0));
        }
    }
    let l = vial_span(ro, rd, VIAL_R - 0.02, vial_fill());
    let t1 = min(l.y, tmax);
    if (t1 > l.x) {
        c += vec3<f32>(0.25, 0.4, 0.3) * (t1 - max(l.x, 0.0)) * 0.035;
    }
    return vec4<f32>(c, 0.0);
}
