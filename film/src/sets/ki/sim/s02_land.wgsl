// Scene 02 (gradient) on the GPU: the loss landscape of a 2-24-24-1 tanh
// MLP with weight decay on the plane θ0 + a dA + b dB (s02.rs), surveyed
// on a 512 x 512 grid; 12,288 optimisers (SGD, momentum, Adam from the
// same 4,096 starts) descending it with their real gradients in the plane
// (forward-mode derivatives along dA and dB on a minibatch of 16); their
// paths splatted into rivers on the ground, their heads into the picture;
// and the drone that films it, which knows the ground and the valley.

struct Cfg { t: f32, r0: f32, r1: f32, done: f32, n: f32, len: f32, p0: f32, p1: f32 };

@group(0) @binding(0) var<storage, read_write> cfg: Cfg;
// θ0, dA, dB (NP each), the data (x, y, target), the Gram of the decay
@group(0) @binding(1) var<storage, read_write> pl: array<f32>;
// a particle (PF floats): a, b, m (2), v (2), kind, steps, lagged a b, loss, alive
@group(0) @binding(2) var<storage, read_write> parts: array<f32>;
// this frame's splats, fixed point: three trails, the heads' picture (rgb)
@group(0) @binding(3) var<storage, read_write> acc: array<atomic<u32>>;
// heights, three trails, the glow, the heads' picture, the info block
@group(0) @binding(4) var<storage, read_write> state: array<f32>;
@group(0) @binding(5) var<storage, read_write> metrics: array<f32>;

const H: u32 = 24u;
const NP: u32 = 697u;
const OW1: u32 = 0u;
const OB1: u32 = 48u;
const OW2: u32 = 72u;
const OB2: u32 = 648u;
const OW3: u32 = 672u;
const OB3: u32 = 696u;
const DATA: u32 = 2091u;
const GRAM: u32 = 2283u;
const WS: u32 = 2283u;
const NDATA: u32 = 64u;
const BATCH: u32 = 16u;
const DECAY: f32 = 1e-4;
const GRID: u32 = 512u;
const CELLS: u32 = 262144u;
const LO: f32 = -1.75;
const SPAN: f32 = 4.5;
const N: u32 = 12288u;
const PF: u32 = 12u;
const SEEDS: u32 = 2048u;
const SEED_R: f32 = 0.18;
const LR_SGD: f32 = 0.05;
const LR_MOM: f32 = 0.02;
const MOM: f32 = 0.9;
const LR_ADAM: f32 = 0.02;
const CLIP: f32 = 0.25;
const FOUND: f32 = 0.05;
const RELEASE: f32 = 2.8;
const SURVEY: f32 = 2.4;
// The world: the plane is 2W wide; a height is KH ln(loss).
const W: f32 = 12.0;
const KH: f32 = 0.5;
const FLOOR: f32 = -3.2;
// The state's parts.
const TRL: u32 = 262144u;
const GLW: u32 = 1048576u;
const SCR: u32 = 1097728u;
const INFO: u32 = 1788928u;
const ASCR: u32 = 786432u;
// The heads' picture: SW x SH, y from -0.5 to 0.5 of the view (as the
// scene's uv), x as far as 16:9 reaches.
const SW: u32 = 640u;
const SH: u32 = 360u;
const SCREEN: u32 = 230400u;
// The share of all optimisers in a valley at which the confluence flares.
const CONV: f32 = 0.75;

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(a ^ pcg(b + 0x9e3779b9u))) / 4294967295.0; }

// The weights, the data and the Gram, shared by a workgroup.
var<workgroup> ws: array<f32, 2283>;
fn load(lid: u32) {
    for (var i = lid; i < WS; i += 64u) { ws[i] = pl[i]; }
    workgroupBarrier();
}
fn wt(i: u32, a: f32, b: f32) -> f32 { return ws[i] + a * ws[NP + i] + b * ws[2u * NP + i]; }

// The decay's part of the loss at (a, b), and its gradient in the plane.
fn decay(p: vec2<f32>) -> vec3<f32> {
    let t00 = pl[GRAM];
    let t0a = pl[GRAM + 1u];
    let t0b = pl[GRAM + 2u];
    let aa = pl[GRAM + 3u];
    let bb = pl[GRAM + 4u];
    let ab = pl[GRAM + 5u];
    let l = t00 + 2.0 * p.x * t0a + 2.0 * p.y * t0b + p.x * p.x * aa + p.y * p.y * bb + 2.0 * p.x * p.y * ab;
    let ga = t0a + p.x * aa + p.y * ab;
    let gb = t0b + p.x * ab + p.y * bb;
    return DECAY * vec3<f32>(l, 2.0 * ga, 2.0 * gb);
}

// The plane and the world.
fn world(p: vec2<f32>) -> vec2<f32> {
    let q = (p - LO) / SPAN * 2.0 * W;
    return vec2<f32>(q.x - W, W - q.y);
}
fn grid_of(xz: vec2<f32>) -> vec2<f32> {
    return vec2<f32>((xz.x + W), (W - xz.y)) / (2.0 * W) * f32(GRID) - 0.5;
}
fn hcell(x: i32, y: i32) -> f32 {
    return state[u32(clamp(y, 0, i32(GRID) - 1)) * GRID + u32(clamp(x, 0, i32(GRID) - 1))];
}
fn height(xz: vec2<f32>) -> f32 {
    let q = grid_of(xz);
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    return mix(mix(hcell(i.x, i.y), hcell(i.x + 1, i.y), f.x), mix(hcell(i.x, i.y + 1), hcell(i.x + 1, i.y + 1), f.x), f.y);
}

@compute @workgroup_size(64)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i < arrayLength(&state)) { state[i] = select(0.0, FLOOR, i < CELLS); }
    if (i < arrayLength(&acc)) { atomicStore(&acc[i], 0u); }
    if (i < PF * N) { parts[i] = 0.0; }
    if (i < 8u) { metrics[i] = 0.0; }
}

// The survey: the loss over all the data at the grid's cells, rows r0..r1.
@compute @workgroup_size(64)
fn land(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    load(lid);
    let cell = u32(cfg.r0) * GRID + id.x;
    if (cell >= u32(cfg.r1) * GRID) { return; }
    let a = LO + (f32(cell % GRID) + 0.5) / f32(GRID) * SPAN;
    let b = LO + (f32(cell / GRID) + 0.5) / f32(GRID) * SPAN;
    var w1: array<vec3<f32>, 24>;
    for (var j = 0u; j < H; j++) { w1[j] = vec3<f32>(wt(OW1 + 2u * j, a, b), wt(OW1 + 2u * j + 1u, a, b), wt(OB1 + j, a, b)); }
    var l = 0.0;
    for (var s = 0u; s < NDATA; s++) {
        let x = vec2<f32>(ws[DATA + 3u * s], ws[DATA + 3u * s + 1u]);
        var h1: array<f32, 24>;
        for (var j = 0u; j < H; j++) { h1[j] = tanh(w1[j].x * x.x + w1[j].y * x.y + w1[j].z); }
        var y = wt(OB3, a, b);
        for (var j = 0u; j < H; j++) {
            var z = wt(OB2 + j, a, b);
            for (var i = 0u; i < H; i++) { z += wt(OW2 + H * j + i, a, b) * h1[i]; }
            y += wt(OW3 + j, a, b) * tanh(z);
        }
        let e = tanh(y) - ws[DATA + 3u * s + 2u];
        l += e * e;
    }
    l = l / f32(NDATA) + decay(vec2<f32>(a, b)).x;
    state[cell] = KH * log(max(l, 1e-4));
}

// The survey's end: where the deepest valley lies, and the highest peak.
var<workgroup> best: array<vec4<f32>, 256>;
@compute @workgroup_size(256)
fn stats(@builtin(local_invocation_index) lid: u32) {
    var r = vec4<f32>(1e9, 0.0, -1e9, 0.0);
    for (var i = lid; i < CELLS; i += 256u) {
        let h = state[i];
        if (h < r.x) { r.x = h; r.y = f32(i); }
        r.z = max(r.z, h);
    }
    best[lid] = r;
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (lid < s) {
            let o = best[lid + s];
            var m = best[lid];
            if (o.x < m.x) { m.x = o.x; m.y = o.y; }
            m.z = max(m.z, o.z);
            best[lid] = m;
        }
        workgroupBarrier();
    }
    if (lid == 0u) {
        let m = best[0];
        let c = u32(m.y);
        let v = world(LO + (vec2<f32>(f32(c % GRID), f32(c / GRID)) + 0.5) / f32(GRID) * SPAN);
        state[INFO + 9u] = v.x;
        state[INFO + 10u] = v.y;
        state[INFO + 11u] = m.x;
        state[INFO + 12u] = m.z;
        state[INFO + 21u] = 1.0;
    }
}

// Release: the same 4,096 starts for each optimiser, half on the plateau
// round θ0, half on the high ground anywhere in the range.
@compute @workgroup_size(64)
fn pinit(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= N) { return; }
    let s = i / 3u;
    var p = vec2<f32>(0.0);
    if (s < SEEDS) {
        let r = SEED_R * sqrt(rnd(s, 11u));
        let a = rnd(s, 12u) * 6.2831853;
        p = vec2<f32>(cos(a), sin(a)) * r;
    } else {
        // on the high ground: the higher of two random spots
        let p1 = LO + 0.1 + vec2<f32>(rnd(s, 13u), rnd(s, 14u)) * (SPAN - 0.2);
        let p2 = LO + 0.1 + vec2<f32>(rnd(s, 15u), rnd(s, 16u)) * (SPAN - 0.2);
        p = select(p2, p1, height(world(p1)) >= height(world(p2)));
    }
    let o = PF * i;
    parts[o] = p.x;
    parts[o + 1u] = p.y;
    for (var k = 2u; k < 6u; k++) { parts[o + k] = 0.0; }
    parts[o + 6u] = f32(i % 3u);
    parts[o + 7u] = 0.0;
    parts[o + 8u] = p.x;
    parts[o + 9u] = p.y;
    parts[o + 10u] = exp(height(world(p)) / KH);
    parts[o + 11u] = 1.0;
    if (i == 0u) { state[INFO + 14u] = cfg.t; }
}

fn trail_cell(p: vec2<f32>) -> i32 {
    let g = (p - LO) / SPAN * f32(GRID);
    if (any(g < vec2<f32>(0.0)) || any(g >= vec2<f32>(f32(GRID)))) { return -1; }
    return i32(u32(g.y) * GRID + u32(g.x));
}

// One step of every optimiser: its gradient in the plane, by forward mode.
@compute @workgroup_size(64)
fn pstep(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    load(lid);
    let i = id.x;
    if (i >= N) { return; }
    let o = PF * i;
    let a = parts[o];
    let b = parts[o + 1u];
    let k = parts[o + 7u] + 1.0;
    var g = vec2<f32>(0.0);
    var lb = 0.0;
    var w1: array<vec3<f32>, 24>;
    for (var j = 0u; j < H; j++) { w1[j] = vec3<f32>(wt(OW1 + 2u * j, a, b), wt(OW1 + 2u * j + 1u, a, b), wt(OB1 + j, a, b)); }
    for (var s = 0u; s < BATCH; s++) {
        let d = pcg(u32(k) * 7919u + i * BATCH + s) % NDATA;
        let x = vec2<f32>(ws[DATA + 3u * d], ws[DATA + 3u * d + 1u]);
        // each value with its derivatives along dA and dB
        var h1: array<vec3<f32>, 24>;
        for (var j = 0u; j < H; j++) {
            let i0 = OW1 + 2u * j;
            let z = w1[j].x * x.x + w1[j].y * x.y + w1[j].z;
            let za = ws[NP + i0] * x.x + ws[NP + i0 + 1u] * x.y + ws[NP + OB1 + j];
            let zb = ws[2u * NP + i0] * x.x + ws[2u * NP + i0 + 1u] * x.y + ws[2u * NP + OB1 + j];
            let h = tanh(z);
            h1[j] = vec3<f32>(h, (1.0 - h * h) * za, (1.0 - h * h) * zb);
        }
        var y = vec3<f32>(wt(OB3, a, b), ws[NP + OB3], ws[2u * NP + OB3]);
        for (var j = 0u; j < H; j++) {
            var z = vec3<f32>(wt(OB2 + j, a, b), ws[NP + OB2 + j], ws[2u * NP + OB2 + j]);
            for (var q = 0u; q < H; q++) {
                let wi = OW2 + H * j + q;
                let w = wt(wi, a, b);
                let h = h1[q];
                z += vec3<f32>(w * h.x, ws[NP + wi] * h.x + w * h.y, ws[2u * NP + wi] * h.x + w * h.z);
            }
            let h = tanh(z.x);
            let h2 = vec3<f32>(h, (1.0 - h * h) * z.y, (1.0 - h * h) * z.z);
            let wi = OW3 + j;
            let w = wt(wi, a, b);
            y += vec3<f32>(w * h2.x, ws[NP + wi] * h2.x + w * h2.y, ws[2u * NP + wi] * h2.x + w * h2.z);
        }
        let out = tanh(y.x);
        let err = out - ws[DATA + 3u * d + 2u];
        lb += err * err;
        g += 2.0 * err * (1.0 - out * out) * y.yz;
    }
    let dc = decay(vec2<f32>(a, b));
    g = g / f32(BATCH) + dc.yz;
    lb = lb / f32(BATCH) + dc.x;
    let kind = u32(parts[o + 6u]);
    var m = vec2<f32>(parts[o + 2u], parts[o + 3u]);
    var v = vec2<f32>(parts[o + 4u], parts[o + 5u]);
    var step = vec2<f32>(0.0);
    if (kind == 0u) {
        step = -LR_SGD * g;
    } else if (kind == 1u) {
        m = MOM * m - LR_MOM * g;
        step = m;
    } else {
        m = 0.9 * m + 0.1 * g;
        v = 0.999 * v + 0.001 * g * g;
        let mh = m / (1.0 - pow(0.9, k));
        let vh = v / (1.0 - pow(0.999, k));
        step = -LR_ADAM * mh / (sqrt(vh) + 1e-8);
    }
    let p0 = vec2<f32>(a, b);
    let p1 = clamp(p0 + clamp(step, vec2<f32>(-CLIP), vec2<f32>(CLIP)), vec2<f32>(LO - 1.0), vec2<f32>(LO + SPAN + 1.0));
    parts[o] = p1.x;
    parts[o + 1u] = p1.y;
    parts[o + 2u] = m.x;
    parts[o + 3u] = m.y;
    parts[o + 4u] = v.x;
    parts[o + 5u] = v.y;
    parts[o + 7u] = k;
    // the loss it measured, smoothed over a few steps (its minibatches differ)
    parts[o + 10u] = mix(parts[o + 10u], lb, 0.15);
    // the path splatted into its trail: each cell it crossed
    let dcell = length(p1 - p0) / SPAN * f32(GRID);
    let n = u32(clamp(ceil(dcell * 1.3), 1.0, 40.0));
    // a river is what flows: one standing still leaves little of a trail
    let add = u32(256.0 * clamp(dcell, 0.1, 1.0) / sqrt(f32(n)));
    for (var q = 0u; q < n; q++) {
        let c = trail_cell(mix(p0, p1, (f32(q) + 0.5) / f32(n)));
        if (c >= 0) { atomicAdd(&acc[kind * CELLS + u32(c)], add); }
    }
}

// Once a frame: this frame's paths into the trails, which fade slowly.
@compute @workgroup_size(64)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = id.x;
    if (c >= CELLS) { return; }
    for (var k = 0u; k < 3u; k++) {
        let add = f32(atomicExchange(&acc[k * CELLS + c], 0u)) / 256.0;
        let o = TRL + k * CELLS + c;
        state[o] = state[o] * 0.994 + add;
    }
}

// The rivers' light on the ground round them: the trails summed over 4 x 4
// cells (128 x 128, rgb).
@compute @workgroup_size(64)
fn glow(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = id.x;
    if (c >= 16384u) { return; }
    let x0 = (c % 128u) * 4u;
    let y0 = (c / 128u) * 4u;
    var s = vec3<f32>(0.0);
    for (var y = 0u; y < 4u; y++) {
        for (var x = 0u; x < 4u; x++) {
            let i = (y0 + y) * GRID + x0 + x;
            s += vec3<f32>(state[TRL + i], state[TRL + CELLS + i], state[TRL + 2u * CELLS + i]);
        }
    }
    state[GLW + 3u * c] = s.x / 16.0;
    state[GLW + 3u * c + 1u] = s.y / 16.0;
    state[GLW + 3u * c + 2u] = s.z / 16.0;
}

// ---------- the drone ----------

fn cr(p0: vec3<f32>, p1: vec3<f32>, p2: vec3<f32>, p3: vec3<f32>, f: f32) -> vec3<f32> {
    let f2 = f * f;
    let f3 = f2 * f;
    return 0.5 * (2.0 * p1 + (p2 - p0) * f + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * f3);
}

// The path: seven keys of eye, target, and (fov, focus blur, focus on the
// valley 0..1), a spline through them.
fn key(k: i32, o: vec2<f32>, v: vec2<f32>) -> array<vec3<f32>, 3> {
    let d = normalize(v - o);
    let s = vec2<f32>(-d.y, d.x);
    let m = mix(o, v, 0.5);
    var e = vec2<f32>(0.0);
    var y = 0.0;
    var at = vec3<f32>(0.0);
    var lens = vec3<f32>(1.0, 0.0, 0.0);
    switch k {
        case 0: { e = o - d * 10.3 + s * 10.3; y = 7.5; at = vec3<f32>(o.x + (d.x - s.x) * 2.7, -1.2, o.y + (d.y - s.y) * 2.7); lens = vec3<f32>(1.0, 0.0, 0.0); }
        case 1: { e = o - d * 4.8 + s * 4.8; y = 4.0; at = vec3<f32>(o.x, -0.3, o.y); lens = vec3<f32>(0.9, 0.35, 0.0); }
        case 2: { e = o - d * 0.8 + s * 5.0; y = 4.4; at = vec3<f32>(v.x - d.x * 1.6, -1.8, v.y - d.y * 1.6); lens = vec3<f32>(0.8, 0.35, 0.4); }
        case 3: { e = v - d * 1.2 + s * 5.2; y = 3.2; at = vec3<f32>(v.x, -2.5, v.y); lens = vec3<f32>(0.7, 0.55, 1.0); }
        case 4: { e = v + d * 5.8 - s * 1.2; y = 0.0; at = vec3<f32>(mix(v.x, o.x, 0.55), -1.0, mix(v.y, o.y, 0.55)); lens = vec3<f32>(0.95, 0.85, 1.0); }
        case 5: { e = v + d * 4.4 - s * 3.8; y = 0.6; at = vec3<f32>(mix(v.x, o.x, 0.5), -1.2, mix(v.y, o.y, 0.5)); lens = vec3<f32>(0.9, 0.65, 1.0); }
        default: { e = v + d * 7.0 - s * 6.0; y = 5.0; at = vec3<f32>(o.x + d.x * 1.6 - s.x * 0.8, -1.3, o.y + d.y * 1.6 - s.y * 0.8); lens = vec3<f32>(1.0, 0.35, 1.0); }
    }
    return array<vec3<f32>, 3>(vec3<f32>(e.x, y, e.y), at, lens);
}

@compute @workgroup_size(1)
fn cam() {
    let t = cfg.t;
    let u = clamp(t / cfg.len, 0.0, 1.0);
    let o = world(vec2<f32>(0.0));
    // the valley: where the deepest cell lies once surveyed (until then the
    // solution the plane was drawn through)
    let v0 = world(vec2<f32>(1.0, 0.0));
    let v = mix(v0, vec2<f32>(state[INFO + 9u], state[INFO + 10u]), state[INFO + 21u] * smoothstep(SURVEY, SURVEY + 1.5, t));
    // the keys' times: the survey and the release keep their seconds, the
    // rest spreads over the shot
    let r = clamp(RELEASE / cfg.len, 0.05, 0.3);
    var ku = array<f32, 7>(0.0, r, r + 0.17, 0.48, 0.66, 0.82, 1.0);
    var seg = 0;
    for (var k = 0; k < 6; k++) { if (u >= ku[k]) { seg = k; } }
    let f = clamp((u - ku[seg]) / max(ku[seg + 1] - ku[seg], 1e-3), 0.0, 1.0);
    let fs = f * f * (3.0 - 2.0 * f) * 0.35 + f * 0.65;
    let k0 = key(max(seg - 1, 0), o, v);
    let k1 = key(seg, o, v);
    let k2 = key(seg + 1, o, v);
    let k3 = key(min(seg + 2, 6), o, v);
    var eye = cr(k0[0], k1[0], k2[0], k3[0], fs);
    let at = cr(k0[1], k1[1], k2[1], k3[1], fs);
    let lens = cr(k0[2], k1[2], k2[2], k3[2], fs);
    // the drone keeps clear of the ground under and ahead of it
    let fw = normalize(vec2<f32>(at.x - eye.x, at.z - eye.z) + vec2<f32>(1e-4));
    var ground = -9.0;
    for (var q = 0; q < 6; q++) {
        ground = max(ground, height(eye.xz + fw * f32(q) * 0.45) - f32(q) * 0.08);
    }
    let clear_y = ground + 0.55;
    eye.y = max(eye.y, clear_y) + 0.25 * exp(-max(eye.y - clear_y, 0.0) * 4.0);
    let fv = vec3<f32>(v.x, state[INFO + 11u], v.y);
    let fo = vec3<f32>(o.x, height(o), o.y);
    state[INFO] = eye.x;
    state[INFO + 1u] = eye.y;
    state[INFO + 2u] = eye.z;
    state[INFO + 3u] = at.x;
    state[INFO + 4u] = at.y;
    state[INFO + 5u] = at.z;
    state[INFO + 6u] = lens.x;
    state[INFO + 7u] = length(mix(fo, fv, clamp(lens.z, 0.0, 1.0)) - eye);
    state[INFO + 8u] = clamp(lens.y, 0.0, 1.0);
    state[INFO + 13u] = cfg.r1;
}

// ---------- the heads in the picture ----------

fn basis(eye: vec3<f32>, at: vec3<f32>) -> mat3x3<f32> {
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    return mat3x3<f32>(rt, cross(rt, fw), fw);
}

// Where a point falls in the heads' picture (pixels; z: its distance, <0 behind).
fn project(p: vec3<f32>, eye: vec3<f32>, b: mat3x3<f32>, f: f32) -> vec3<f32> {
    let d = p - eye;
    let z = dot(d, b[2]);
    let uv = vec2<f32>(dot(d, b[0]), dot(d, b[1])) * f / max(z, 1e-3);
    return vec3<f32>(uv.x * f32(SH) + f32(SW) * 0.5, -uv.y * f32(SH) + f32(SH) * 0.5, z);
}

fn splat(px: vec2<f32>, c: vec3<f32>) {
    let q = px - 0.5;
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    let wts = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    for (var k = 0; k < 4; k++) {
        let x = i.x + (k & 1);
        let y = i.y + (k >> 1);
        if (x < 0 || y < 0 || x >= i32(SW) || y >= i32(SH)) { continue; }
        let o = ASCR + 3u * (u32(y) * SW + u32(x));
        let v = c * wts[k] * 1024.0;
        atomicAdd(&acc[o], u32(v.x));
        atomicAdd(&acc[o + 1u], u32(v.y));
        atomicAdd(&acc[o + 2u], u32(v.z));
    }
}

fn kind_col(k: u32) -> vec3<f32> {
    if (k == 0u) { return vec3<f32>(1.0, 0.42, 0.1); }
    if (k == 1u) { return vec3<f32>(0.3, 1.0, 0.42); }
    return vec3<f32>(0.32, 0.58, 1.0);
}

@compute @workgroup_size(64)
fn proj(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= N) { return; }
    let o = PF * i;
    if (parts[o + 11u] < 0.5) { return; }
    let eye = vec3<f32>(state[INFO], state[INFO + 1u], state[INFO + 2u]);
    let at = vec3<f32>(state[INFO + 3u], state[INFO + 4u], state[INFO + 5u]);
    let b = basis(eye, at);
    let f = 0.5 / tan(state[INFO + 6u] * 0.5);
    let p = vec2<f32>(parts[o], parts[o + 1u]);
    let lag = vec2<f32>(parts[o + 8u], parts[o + 9u]);
    parts[o + 8u] = mix(lag.x, p.x, 0.3);
    parts[o + 9u] = mix(lag.y, p.y, 0.3);
    let xz = world(p);
    let wp = vec3<f32>(xz.x, height(xz) + 0.03, xz.y);
    // hidden behind a hill: the ground between it and the eye stands higher
    let to = eye - wp;
    let dist = length(to);
    for (var q = 1; q <= 20; q++) {
        let s = wp + to * (f32(q) / 20.0) * min(1.0, 7.0 / dist);
        if (height(s.xz) > s.y + 0.02) { return; }
    }
    let lxz = world(lag);
    let wl = vec3<f32>(lxz.x, height(lxz) + 0.03, lxz.y);
    let a = project(wp, eye, b, f);
    let c = project(wl, eye, b, f);
    if (a.z < 0.05 || c.z < 0.05) { return; }
    let kind = u32(parts[o + 6u]);
    let fresh = exp(-max(cfg.t - state[INFO + 14u], 0.0) * 2.5);
    let bright = kind_col(kind) * (0.18 + 0.4 * fresh) / (1.0 + a.z * 0.04);
    // a comet: the head and a tail back to where it was a few frames ago
    let len = length(a.xy - c.xy);
    let n = u32(clamp(ceil(len), 1.0, 24.0));
    splat(a.xy, bright);
    for (var q = 1u; q < n; q++) {
        let s = f32(q) / f32(n);
        splat(mix(a.xy, c.xy, s), bright * (1.0 - s) * 0.6 * min(1.0, 3.0 / f32(n)) * 2.0);
    }
}

@compute @workgroup_size(64)
fn present(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= SCREEN) { return; }
    for (var c = 0u; c < 3u; c++) {
        state[SCR + 3u * i + c] = f32(atomicExchange(&acc[ASCR + 3u * i + c], 0u)) / 1024.0;
    }
}

// ---------- the metrics ----------

// The particles' mean measured loss, the share that found a valley, steps,
// a pulse on the beat; extra: the survey's progress, the mean loss of SGD,
// momentum, Adam. The waterlines (the height of each kind's mean loss) and
// the moment the most found a valley go to the info block.
var<workgroup> sums: array<vec4<f32>, 256>;
var<workgroup> found: array<f32, 256>;
@compute @workgroup_size(256)
fn frame(@builtin(local_invocation_index) lid: u32) {
    var s = vec4<f32>(0.0);
    var fd = 0.0;
    for (var i = lid; i < N; i += 256u) {
        let l = parts[PF * i + 10u];
        let k = i % 3u;
        if (k == 0u) { s.x += l; } else if (k == 1u) { s.y += l; } else { s.z += l; }
        if (l < FOUND) { fd += 1.0; }
    }
    sums[lid] = s;
    found[lid] = fd;
    workgroupBarrier();
    for (var st = 128u; st > 0u; st >>= 1u) {
        if (lid < st) {
            sums[lid] += sums[lid + st];
            found[lid] += found[lid + st];
        }
        workgroupBarrier();
    }
    if (lid == 0u) {
        let live = parts[11u] > 0.5;
        let per = sums[0].xyz / f32(N / 3u);
        let share = found[0] / f32(N);
        metrics[0] = select(1.0, (per.x + per.y + per.z) / 3.0, live);
        metrics[1] = select(0.0, share, live);
        metrics[2] = cfg.done + cfg.n;
        metrics[3] = select(0.0, exp(-fract(cfg.t * 2.0) * 6.0), live);
        metrics[4] = cfg.r1 / f32(GRID);
        metrics[5] = select(1.0, per.x, live);
        metrics[6] = select(1.0, per.y, live);
        metrics[7] = select(1.0, per.z, live);
        let wl = KH * log(max(per, vec3<f32>(1e-4)));
        state[INFO + 15u] = select(9.0, wl.x, live);
        state[INFO + 16u] = select(9.0, wl.y, live);
        state[INFO + 17u] = select(9.0, wl.z, live);
        if (live && share >= CONV && state[INFO + 18u] == 0.0) { state[INFO + 18u] = cfg.t; }
        state[INFO + 19u] = select(0.0, share, live);
        state[INFO + 20u] = select(0.0, 1.0, live);
    }
}
