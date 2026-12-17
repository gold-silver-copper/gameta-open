// A disc sawn from an old log lying on the bench, its top face at y = 0 showing the tree's
// rings, bark round its edge; the carbon-14 atoms in it, one bead a cell of a lattice in
// rows across the face: D(0) atoms, D(1) rows, D(2) the cells' size; row j starts at atom
// D(DAT_ROWS + 2j) and runs D(DAT_ROWS + 2j + 1) cells either side of the middle. Atom i's
// kind at D(16 + 2i) (1 still carbon-14, 3 decayed) and D(17 + 2i) how far through the flash
// of its decay it is (0 just now, 1 and more: over). Beside it a dial standing up, its needle
// at the share left, D(3) (0 to 1).

const DAT_AT: i32 = 16;
const DAT_ROWS: i32 = 3216;
const DAT_R: f32 = 1.55;
const DAT_LATTICE: f32 = 1.3;
const DAT_DIAL: vec3<f32> = vec3<f32>(2.3, 0.62, 0.1);

// Atom index at a cell (column from the middle, row), or -1.
fn dat_index(cell: vec2<f32>) -> i32 {
    let rows = D(1);
    if (cell.y < 0.0 || cell.y >= rows) { return -1; }
    let j = i32(cell.y);
    let start = D(DAT_ROWS + 2 * j);
    let half = D(DAT_ROWS + 2 * j + 1);
    if (cell.x < -half || cell.x >= half) { return -1; }
    let i = i32(start + cell.x + half);
    if (i >= i32(D(0))) { return -1; }
    return i;
}

fn dat_cell(x: f32, z: f32) -> vec2<f32> {
    let g = D(2);
    return vec2<f32>(floor(x / g), floor((z + D(1) * g * 0.5) / g));
}

// The dial's angle for a share left: 1 at the lower left, 0 at the lower right.
fn dat_angle(s: f32) -> f32 { return mix(-0.52, 3.66, clamp(s, 0.0, 1.0)); }

fn map_dating(p: vec3<f32>) -> vec2<f32> {
    let g = D(2);
    // The bench.
    var o = U2(sd_box(p - vec3<f32>(0.6, -0.34, 0.0), vec3<f32>(3.4, 0.02, 2.2)), 0.0);
    // The disc of wood.
    o = un(o, U2(sd_cyl(p - vec3<f32>(0.0, -0.16, 0.0), DAT_R, 0.16) + 0.0, 14.0));
    // The atoms on its face.
    let half = D(1) * g * 0.5;
    if (abs(p.x) < DAT_LATTICE + g && abs(p.z) < half + g && p.y > -0.05
        && length(p.xz) < DAT_LATTICE + g * 1.5) {
        let cell = dat_cell(p.x, p.z);
        let local = vec2<f32>(p.x / g - cell.x - 0.5, (p.z + half) / g - cell.y - 0.5);
        let edge = (0.5 - max(abs(local.x), abs(local.y))) * g;
        let i = dat_index(cell);
        if (i >= 0) {
            let k = D(DAT_AT + 2 * i);
            let c = vec3<f32>((cell.x + 0.5) * g, g * 0.3, (cell.y + 0.5) * g - half);
            let there = k < 2.5;
            let r = select(g * 0.17, g * 0.32, there);
            let m = select(19.0, 9.0, there);
            o = un(o, U2(min(sd_sphere(p - c, r), max(edge, 0.0) + 0.01), m));
        } else {
            o = un(o, U2(max(max(edge, 0.0) + 0.01, p.y - g), 14.0));
        }
    }
    // The dial: a face on a post, a rim, the needle at the share left.
    let q = p - DAT_DIAL;
    let qz = vec3<f32>(q.x, q.z, q.y);
    o = un(o, U2(sd_cyl(qz + vec3<f32>(0.0, 0.03, 0.0), 0.6, 0.035), 14.0));
    o = un(o, U2(sd_torus(qz, 0.6, 0.035), 22.0));
    o = un(o, U2(sd_capsule(p, DAT_DIAL - vec3<f32>(0.0, 0.6, 0.06), vec3<f32>(DAT_DIAL.x, -0.32, DAT_DIAL.z - 0.06), 0.04), 13.0));
    o = un(o, U2(sd_cyl(p - vec3<f32>(DAT_DIAL.x, -0.3, DAT_DIAL.z - 0.06), 0.25, 0.03), 13.0));
    let a = dat_angle(D(3));
    let tip = vec3<f32>(cos(a), sin(a), 0.0) * 0.5;
    o = un(o, U2(sd_capsule(q - vec3<f32>(0.0, 0.0, 0.03), -tip * 0.15, tip, 0.016), 9.0));
    o = un(o, U2(sd_sphere(q - vec3<f32>(0.0, 0.0, 0.03), 0.045), 22.0));
    return o;
}

// The dial's face: dark, ticks at each halving, the share left lit as an arc.
fn dat_face(q: vec3<f32>) -> vec3<f32> {
    let r = length(q.xy);
    var a = atan2(q.y, q.x);
    if (a < -1.5708) { a += 6.2832; }
    var c = vec3<f32>(0.012, 0.014, 0.02);
    let lo = dat_angle(0.0);
    let hi = dat_angle(D(3));
    if (r > 0.47 && r < 0.53 && a >= lo && a <= hi) { c = lin(INK_GREEN) * 0.9; }
    if (r > 0.47 && r < 0.53 && a > hi && a <= dat_angle(1.0)) { c = vec3<f32>(0.03, 0.035, 0.045); }
    var s = 1.0;
    for (var k = 0; k < 5; k++) {
        let d = abs(a - dat_angle(s)) * r;
        if (d < 0.008 && r > 0.4 && r < 0.56) { c = vec3<f32>(0.75); }
        s = s * 0.5;
    }
    let z = abs(a - dat_angle(0.0)) * r;
    if (z < 0.008 && r > 0.4 && r < 0.56) { c = vec3<f32>(0.75); }
    return c;
}

// The wood, lit by the key light: early and late wood in rings round the pith, bark outside.
fn paint_dating(p: vec3<f32>) -> vec3<f32> {
    let q = p - DAT_DIAL;
    if (abs(q.x) < 0.7 && abs(q.y) < 0.7 && abs(q.z) < 0.1) { return dat_face(q); }
    let n = calc_normal(p);
    let light = max(dot(n, KEY), 0.0) * 0.9 + 0.12 + 0.1 * n.y;
    let r = length(p.xz);
    let a = atan2(p.z, p.x);
    if (p.y < -0.01 || r > DAT_R - 0.08) {
        let f = a * 11.0 + 0.25 * sin(a * 37.0) + 0.12 * sin(p.y * 21.0 + a * 5.0);
        let ridge = 0.45 + 0.55 * smoothstep(0.05, 0.35, abs(fract(f) - 0.5)) * (0.8 + 0.2 * hash(vec3<f32>(floor(f), 0.0, 0.0)));
        return vec3<f32>(0.09, 0.055, 0.03) * ridge * light;
    }
    let rr = r + 0.012 * sin(a * 5.0 + r * 9.0) + 0.006 * sin(a * 13.0);
    let ring = fract(rr * 7.5);
    let late = smoothstep(0.72, 0.86, ring) * (1.0 - smoothstep(0.92, 1.0, ring));
    var wood = mix(vec3<f32>(0.5, 0.32, 0.17), vec3<f32>(0.24, 0.13, 0.06), late);
    wood *= 0.92 + 0.08 * hash(floor(vec3<f32>(a * 60.0, r * 90.0, 0.0)));
    wood = mix(vec3<f32>(0.2, 0.11, 0.05), wood, smoothstep(0.03, 0.09, r));
    // A crack from the pith, as old wood dries.
    let crack = abs(sin(a - 0.8)) * r;
    if (crack < 0.006 && cos(a - 0.8) > 0.0 && r < 0.7) { wood *= 0.3; }
    return wood * light;
}

// Each decay as it happens: a white flash on its atom and a ring going out from it.
fn vol_dating(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let g = D(2);
    let half = D(1) * g * 0.5;
    if (abs(rd.y) < 1e-4) { return vec4<f32>(0.0); }
    let t = (g * 0.3 - ro.y) / rd.y;
    if (t <= 0.0 || t > tmax + g) { return vec4<f32>(0.0); }
    let w = ro + rd * t;
    if (abs(w.x) > DAT_LATTICE + g * 2.0 || abs(w.z) > half + g * 2.0) { return vec4<f32>(0.0); }
    let cell = dat_cell(w.x, w.z);
    let q = vec2<f32>(w.x / g, (w.z + half) / g);
    var c = vec3<f32>(0.0);
    for (var dy = -2; dy <= 2; dy++) {
        for (var dx = -2; dx <= 2; dx++) {
            let n = cell + vec2<f32>(f32(dx), f32(dy));
            let i = dat_index(n);
            if (i < 0) { continue; }
            let f = D(DAT_AT + 2 * i + 1);
            if (f >= 1.0) { continue; }
            let r = length(q - vec2<f32>(n.x + 0.5, n.y + 0.5));
            let fade = 1.0 - f;
            c += vec3<f32>(1.6, 1.5, 1.3) * exp(-r * r * 6.0) * fade * fade * 2.0;
            let ring = abs(r - f * 2.4);
            c += vec3<f32>(0.6, 0.8, 1.0) * exp(-ring * ring * 30.0) * fade * 0.8;
        }
    }
    return vec4<f32>(c, 0.0);
}
