// Cells on a dish, as cultured cells seen from above: each a flat spread of
// cytoplasm with its nucleus on top. D(1) 0, the cell cycle: CU_COLS × CU_ROWS
// places, each a cell in its phase (D(16 + place): 0 none; 1 G1, a small cell
// with a blue nucleus; 2 S, larger, its nucleus speckled green as its DNA is
// copied; 3 G2, larger still, a gold nucleus; 4 M, rounded up and pinching in
// two, the condensed chromosomes red at its two poles). D(1) 1, a clone
// dividing: the latest generation's D(2) cells laid out so that each line is a
// block (place i at the Z-order of its index, siblings side by side), each
// cell's nucleus red where its line carries a miscopy (D(16 + i) 1), else blue.
// D(3) how far the clone is toward its next division, 0 to 1: over the last
// stretch every cell rounds up, its chromosomes condense at the two poles (in
// its nucleus's colour) with the spindle between them, and it pinches in two.

const CU_COLS: f32 = 16.0;
const CU_ROWS: f32 = 12.0;
const CU_GAP: f32 = 0.2;
const CL_GAP: f32 = 0.3;

// An ellipsoid's distance, near enough for a march.
fn cu_el(q: vec3<f32>, r: vec3<f32>) -> f32 {
    let k0 = length(q / r);
    let k1 = length(q / (r * r));
    return k0 * (k0 - 1.0) / max(k1, 1e-6);
}

// One cell in interphase, its spread `rc` and nucleus `rn`, the nucleus a
// little off the middle by the cell's own hash `h`; material `m` the nucleus's.
fn cu_spread(q: vec3<f32>, rc: f32, rn: f32, h: f32, m: f32) -> vec2<f32> {
    let a = rot2(h * TAU) * vec2<f32>(0.25 * rc, 0.0);
    let s = vec3<f32>(rc, 0.3 * rc, rc * (0.8 + 0.25 * h));
    let cyto = max(cu_el(q, s), -q.y);
    let nq = q - vec3<f32>(a.x, 0.15 * rc, a.y);
    let nuc = cu_el(nq, vec3<f32>(rn, 0.75 * rn, rn));
    return un(U2(cyto, 13.0), U2(nuc, m));
}

// A cell in M: rounded up, pinched in two along its own angle, the condensed
// chromosomes at the two poles.
fn cu_mitosis(q: vec3<f32>, h: f32) -> vec2<f32> {
    let a = rot2(h * TAU) * vec2<f32>(1.0, 0.0);
    let ax = vec3<f32>(a.x, 0.0, a.y);
    let side = vec3<f32>(-a.y, 0.0, a.x);
    let c = vec3<f32>(0.0, 0.034, 0.0);
    let d = smin(length(q - c - ax * 0.03) - 0.044, length(q - c + ax * 0.03) - 0.044, 0.012);
    var o = U2(max(d, -q.y), 13.0);
    for (var pole = -1.0; pole < 1.5; pole += 2.0) {
        let top = c + ax * (0.036 * pole) + vec3<f32>(0.0, 0.038, 0.0);
        for (var k = -1.0; k < 1.5; k += 1.0) {
            let at = top + side * (0.014 * k);
            let lean = ax * (0.007 * pole) + side * (0.004 * k);
            o = un(o, U2(sd_capsule(q, at - lean, at + lean + vec3<f32>(0.0, 0.008, 0.0), 0.0056), 20.0));
        }
    }
    return o;
}

// A cell of the clone dividing, `f` of the way from rounding up to two: its
// chromosomes material `m`.
fn cu_dividing(q: vec3<f32>, h: f32, f: f32, m: f32) -> vec2<f32> {
    let a = rot2(h * TAU) * vec2<f32>(1.0, 0.0);
    let ax = vec3<f32>(a.x, 0.0, a.y);
    let side = vec3<f32>(-a.y, 0.0, a.x);
    let c = vec3<f32>(0.0, 0.06, 0.0);
    let apart = 0.055 * f;
    let r = 0.085 - 0.012 * f;
    let d = smin(length(q - c - ax * apart) - r, length(q - c + ax * apart) - r, mix(0.06, 0.004, f));
    var o = U2(max(d, -q.y), 13.0);
    let pole = 0.02 + 0.045 * f;
    for (var s = -1.0; s < 1.5; s += 2.0) {
        let top = c + ax * (pole * s) + vec3<f32>(0.0, r - 0.006, 0.0);
        for (var k = -1.0; k < 1.5; k += 1.0) {
            let at = top + side * (0.016 * k);
            let lean = ax * (0.008 * s) + side * (0.004 * k);
            o = un(o, U2(sd_capsule(q, at - lean, at + lean + vec3<f32>(0.0, 0.01, 0.0), 0.0075), m));
        }
    }
    // The spindle: fibres from pole to pole over the cell's top.
    for (var k = -1.0; k < 1.5; k += 1.0) {
        let lift = c + vec3<f32>(0.0, r + 0.004 - 0.006 * abs(k), 0.0) + side * (0.012 * k);
        o = un(o, U2(sd_capsule(q, lift - ax * pole, lift + ax * pole, 0.0018), 13.0));
    }
    return o;
}

fn cu_cycle(p: vec3<f32>) -> vec2<f32> {
    let half = vec2<f32>((CU_COLS - 1.0) * 0.5, (CU_ROWS - 1.0) * 0.5);
    let c = clamp(round(p.xz / CU_GAP + half), vec2<f32>(0.0), vec2<f32>(CU_COLS - 1.0, CU_ROWS - 1.0));
    let kind = D(16 + i32(c.y * CU_COLS + c.x));
    var o = U2(1e3, 0.0);
    if (kind > 0.5) {
        let q = p - vec3<f32>((c.x - half.x) * CU_GAP, 0.0, (c.y - half.y) * CU_GAP);
        let h = hash(vec3<f32>(c, 2.0));
        if (kind < 1.5) {
            o = cu_spread(q, 0.058, 0.024, h, 19.0);
        } else if (kind < 2.5) {
            o = cu_spread(q, 0.071, 0.029, h, 14.0);
        } else if (kind < 3.5) {
            o = cu_spread(q, 0.084, 0.034, h, 2.0);
        } else {
            o = cu_mitosis(q, h);
        }
    }
    // Never step past the edge of this place into the next one's cell.
    let inner = abs(p.xz / CU_GAP + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * CU_GAP;
    if (abs(p.x) < half.x * CU_GAP + 0.1 && abs(p.z) < half.y * CU_GAP + 0.1) {
        o.x = min(o.x, max(edge, 0.0) + 0.02);
    }
    return o;
}

// The index whose Z-order place is (x, z): bits of x and z interleaved.
fn cl_index(x: u32, z: u32) -> u32 {
    var i = 0u;
    for (var b = 0u; b < 5u; b++) {
        i |= ((x >> b) & 1u) << (2u * b);
        i |= ((z >> b) & 1u) << (2u * b + 1u);
    }
    return i;
}

fn cu_clone(p: vec3<f32>) -> vec2<f32> {
    let n = max(D(2), 1.0);
    // The block the clone fills: 2^ceil(g/2) wide, 2^floor(g/2) deep.
    let g = round(log2(n));
    let w = exp2(ceil(g * 0.5));
    let h = exp2(floor(g * 0.5));
    let half = vec2<f32>((w - 1.0) * 0.5, (h - 1.0) * 0.5);
    let c = clamp(round(p.xz / CL_GAP + half), vec2<f32>(0.0), vec2<f32>(w - 1.0, h - 1.0));
    let i = cl_index(u32(c.x), u32(c.y));
    var o = U2(1e3, 0.0);
    if (f32(i) < n) {
        let q = p - vec3<f32>((c.x - half.x) * CL_GAP, 0.0, (c.y - half.y) * CL_GAP);
        let m = select(19.0, 20.0, D(16 + i32(i)) > 0.5);
        let f = smoothstep(0.7, 1.0, D(3));
        if (f > 0.01) {
            o = cu_dividing(q, hash(vec3<f32>(c, 5.0)), f, m);
        } else {
            o = cu_spread(q, 0.125, 0.05, hash(vec3<f32>(c, 5.0)), m);
        }
    }
    let inner = abs(p.xz / CL_GAP + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * CL_GAP;
    if (abs(p.x) < half.x * CL_GAP + 0.15 && abs(p.z) < half.y * CL_GAP + 0.15) {
        o.x = min(o.x, max(edge, 0.0) + 0.03);
    }
    return o;
}

fn map_culture(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    if (p.y > 0.2) { return un(o, U2(p.y - 0.15, 0.0)); }
    if (D(1) > 0.5) { return un(o, cu_clone(p)); }
    return un(o, cu_cycle(p));
}

fn vol_culture(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }

// The S phase's nucleus: green, speckled where the DNA is being copied.
fn paint_culture(p: vec3<f32>) -> vec3<f32> {
    let s = smoothstep(0.55, 0.9, hash(floor(p * 180.0)));
    return lin(INK_GREEN) * (0.5 + 1.4 * s);
}
