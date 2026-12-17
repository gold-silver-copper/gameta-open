// Scene 03 (backprop) on the GPU: a neural field. A coordinate MLP with
// Fourier features, 128 -> 128 -> 128 -> 128 -> 3 (49 923 weights), learns
// by backpropagation and Adam to paint the picture `goal` draws. Each step
// a batch of BT random points of the picture goes forward, the error goes
// back, and every weight gets its gradient summed over the batch. The
// matrix products are tiled (s03.rs writes them, `gemm`); the rest is here.
//
// A curriculum, coarse to fine: the 24 low frequencies of the encoding are
// open from the start, the 40 high ones shut, until the picture the coarse
// net paints is good enough (the smoothed PSNR passes GATE dB, after a
// third of the shot at the soonest) or the shot is half over. Then the high bands open in a second, one after another,
// and what was a soft likeness has edges to learn: the snap.
//
// Once a frame SHOW points of the picture's 256 x 256 grid are passed
// forward and land in the state the scene draws.

struct Cfg { t: f32, len: f32, steps: f32, total: f32 };

@group(0) @binding(0) var<storage, read_write> cfg: Cfg;
// 0 step, 1 the grid chunk shown next, 2 the loss (smoothed), 3 when the
// high bands opened (s), 4 whether they have
@group(0) @binding(1) var<storage, read_write> ctl: array<f32>;
// the weights, then Adam's first and second moments
@group(0) @binding(2) var<storage, read_write> net: array<f32>;
@group(0) @binding(3) var<storage, read_write> act: array<f32>;
@group(0) @binding(4) var<storage, read_write> del: array<f32>;
// split-K partial sums of the three big weight gradients
@group(0) @binding(5) var<storage, read_write> part: array<f32>;
@group(0) @binding(6) var<storage, read_write> state: array<f32>;
@group(0) @binding(7) var<storage, read_write> metrics: array<f32>;

const NF: u32 = 128u;
const H: u32 = 128u;
const OW0: u32 = 0u;
const OB0: u32 = 16384u;
const OW1: u32 = 16512u;
const OB1: u32 = 32896u;
const OW2: u32 = 33024u;
const OB2: u32 = 49408u;
const OWO: u32 = 49536u;
const OBO: u32 = 49920u;
const NP: u32 = 49923u;
const BT: u32 = 1024u;
const SHOW: u32 = 2048u;
const NB: u32 = 4096u;
const IMG: u32 = 256u;
const SPLIT: u32 = 8u;
const GATE: f32 = 19.5;
// the bands open from the start
const LOW: u32 = 24u;
// where `sums` leaves its sums in `part`
const RED: u32 = 393216u;
// activations: A0 the features, A1..A3 the hidden layers, AY the output
const LA: u32 = 524288u; // NB * H
const AY: u32 = 2097152u;
// deltas: G1..G3 of the hidden layers, DO at the output, DE the errors
const LG: u32 = 131072u; // BT * H
const DO: u32 = 393216u;
const DE: u32 = 396288u;
// the state: the picture, the weights, their gradients, the probe
const SIMG: u32 = 0u;
const SW: u32 = 196608u;
const SG: u32 = 246531u;
const SA: u32 = 296454u;   // the probe's a0, a1, a2, a3, y
const SD: u32 = 296969u;   // the probe's g1, g2, g3, dy
const SP: u32 = 297356u;   // probe x, y; snap time, open (0..1), psnr, step

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(a ^ pcg(b + 0x9e3779b9u))) / 4294967295.0; }

// Frequency f of 64 (cycles per unit): golden-angle directions, radii
// from 0.35 to 16 over the picture's half width, low to high.
fn freq(f: u32) -> vec2<f32> {
    let a = f32(f) * 2.39996;
    return vec2<f32>(cos(a), sin(a)) * 0.35 * pow(1.0625, f32(f));
}

// How open band f is now: the low 24 always, the high 40 from the snap
// on, one after another over 1.2 seconds.
fn band(f: u32) -> f32 {
    if (f < LOW) { return 1.0; }
    if (ctl[4] < 0.5) { return 0.0; }
    return clamp((cfg.t - ctl[3]) / 1.2 * 2.0 - f32(f - LOW) / 40.0, 0.0, 1.0);
}

// The probe: training point 0 wanders slowly over the picture.
fn probe() -> vec2<f32> {
    return vec2<f32>(0.62 * sin(cfg.t * 0.41 + 0.3), 0.62 * sin(cfg.t * 0.29 + 1.9));
}

fn coord_t(s: u32) -> vec2<f32> {
    if (s == 0u) { return probe(); }
    let k = u32(ctl[0]);
    return vec2<f32>(rnd(s, k * 2u + 1u), rnd(s, k * 2u + 2u)) * 2.0 - 1.0;
}
fn coord_s(s: u32) -> vec2<f32> {
    let pix = u32(ctl[1]) * SHOW + s;
    return vec2<f32>((f32(pix % IMG) + 0.5) / f32(IMG) * 2.0 - 1.0, 1.0 - (f32(pix / IMG) + 0.5) / f32(IMG) * 2.0);
}

// ---------- the picture to learn ----------
// A face in the manner of a deco poster: a sunburst behind, a gold halo,
// a head split into light and shadow, almond eyes, red lips, finger-waved
// hair, a collar of triangles. Hard edges everywhere, for the snap.

fn ell(p: vec2<f32>, c: vec2<f32>, r: vec2<f32>) -> f32 { return length((p - c) / r) - 1.0; }

fn goal(p0: vec2<f32>) -> vec3<f32> {
    let p = p0;
    let ax = abs(p.x);
    let hc = vec2<f32>(0.0, 0.12);
    let q = p - hc;
    let r = length(q);
    let a = atan2(q.y, q.x);
    // the sunburst: 18 rays in two blues, darker to the corners
    let fade = 1.0 - 0.45 * smoothstep(0.6, 1.4, r);
    var c = select(vec3<f32>(0.05, 0.09, 0.26), vec3<f32>(0.12, 0.22, 0.5), fract(a / 6.2831853 * 18.0) < 0.5) * fade;
    // the halo: a gold ring with notches, an inner red ring
    if (r < 0.9 && r > 0.8) {
        c = select(vec3<f32>(0.98, 0.72, 0.18), vec3<f32>(0.7, 0.42, 0.08), fract(a / 6.2831853 * 40.0) < 0.25);
    }
    if (abs(r - 0.76) < 0.018) { c = vec3<f32>(0.85, 0.12, 0.1); }
    // shoulders and the collar
    let sh = p.y < -0.62 && ax < 0.95 - (p.y + 1.0) * 0.6;
    if (sh) {
        c = vec3<f32>(0.08, 0.1, 0.12);
        let tri = fract((p.x + 1.0) * 6.0);
        if (p.y < -0.62 && p.y > -0.8 && abs(tri - 0.5) * 0.36 < (p.y + 0.8)) {
            c = select(vec3<f32>(0.85, 0.12, 0.1), vec3<f32>(0.98, 0.72, 0.18), fract((p.x + 1.0) * 3.0) < 0.5);
        }
    }
    // the neck
    if (ax < 0.13 && p.y < -0.25 && p.y > -0.7) { c = select(vec3<f32>(0.93, 0.78, 0.62), vec3<f32>(0.42, 0.5, 0.55), p.x > 0.0); }
    // the face: an oval, lit on its left, in shadow on its right
    let face = ell(p, vec2<f32>(0.0, 0.0), vec2<f32>(0.36, 0.5));
    if (face < 0.0) {
        c = select(vec3<f32>(0.96, 0.83, 0.68), vec3<f32>(0.45, 0.55, 0.6), p.x > 0.0);
        // a rose cheek on the lit side
        if (length(p - vec2<f32>(-0.2, -0.12)) < 0.07) { c = vec3<f32>(0.95, 0.55, 0.5); }
        // the nose: a long shadow on the right, a dark tip
        if (p.x > 0.0 && p.x < 0.05 - (p.y - 0.1) * 0.1 && p.y < 0.1 && p.y > -0.12) { c = vec3<f32>(0.3, 0.36, 0.42); }
        if (ell(p, vec2<f32>(0.0, -0.13), vec2<f32>(0.06, 0.025)) < 0.0) { c = select(vec3<f32>(0.8, 0.6, 0.5), vec3<f32>(0.28, 0.32, 0.38), p.x > 0.0); }
        // the lips: a cupid's bow over a full lower lip
        let lip = vec2<f32>(p.x, p.y + 0.27);
        let upper = ell(lip, vec2<f32>(0.0, 0.0), vec2<f32>(0.13, 0.045)) < 0.0 && lip.y > 0.0 && lip.y < 0.045 - 0.025 * smoothstep(0.03, 0.0, abs(p.x));
        let lower = ell(lip, vec2<f32>(0.0, 0.0), vec2<f32>(0.11, 0.06)) < 0.0 && lip.y <= 0.0;
        if (upper || lower) { c = select(vec3<f32>(0.85, 0.08, 0.12), vec3<f32>(0.55, 0.04, 0.1), lip.y > 0.0); }
        // the brows: arcs of dark
        let bc = vec2<f32>(ax - 0.15, p.y - 0.06);
        if (abs(length(bc) - 0.13) < 0.016 && bc.y > 0.07) { c = vec3<f32>(0.12, 0.06, 0.05); }
        // the eyes: almonds (two circles' meet), blue irises, pupils, a glint
        let e = vec2<f32>(ax - 0.15, p.y - 0.06);
        if (length(e - vec2<f32>(0.0, -0.07)) < 0.105 && length(e - vec2<f32>(0.0, 0.07)) < 0.105) {
            c = vec3<f32>(0.97, 0.96, 0.92);
            if (length(e) < 0.042) { c = vec3<f32>(0.1, 0.45, 0.85); }
            if (length(e) < 0.018) { c = vec3<f32>(0.02, 0.02, 0.04); }
            if (length(e - vec2<f32>(-0.012, 0.012)) < 0.008) { c = vec3<f32>(1.0); }
        }
        // the lid's line
        if (abs(length(e - vec2<f32>(0.0, -0.07)) - 0.105) < 0.008 && e.y > 0.0 && abs(e.x) < 0.1) { c = vec3<f32>(0.08, 0.04, 0.04); }
    }
    // the hair: a cap over the brow, in finger waves, and a gold band
    let hair = ell(p, vec2<f32>(0.0, 0.08), vec2<f32>(0.42, 0.56));
    let hairline = 0.17 + 0.13 * (1.0 - (ax / 0.36) * (ax / 0.36));
    if (hair < 0.0 && (p.y > hairline || (face >= 0.0 && p.y > -0.15))) {
        c = select(vec3<f32>(0.1, 0.04, 0.03), vec3<f32>(0.36, 0.13, 0.06), fract(p.y * 9.0 + 0.6 * sin(p.x * 14.0)) < 0.5);
    }
    if (hair < 0.0 && abs(p.y - 0.36 - 0.04 * cos(p.x * 7.0)) < 0.022) { c = vec3<f32>(0.98, 0.72, 0.18); }
    // earrings
    if (abs(length(p - vec2<f32>(-0.38, -0.16)) - 0.04) < 0.012 || abs(length(p - vec2<f32>(0.38, -0.16)) - 0.04) < 0.012) { c = vec3<f32>(0.98, 0.72, 0.18); }
    return c;
}

fn sig(z: f32) -> f32 { return 1.0 / (1.0 + exp(-z)); }

@compute @workgroup_size(64)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.x;
    if (p < NP) {
        var w = (rnd(p, 77u) * 2.0 - 1.0) * sqrt(6.0 / 128.0);
        // the high bands' weights start at nought: opening them adds no noise
        if (p < OB0 && p % NF >= 2u * LOW) { w = 0.0; }
        if (p >= OWO) { w *= 0.1; }
        if ((p >= OB0 && p < OW1) || (p >= OB1 && p < OW2) || (p >= OB2 && p < OWO) || p >= OBO) { w = 0.0; }
        net[p] = w;
        net[NP + p] = 0.0;
        net[2u * NP + p] = 0.0;
        state[SW + p] = w;
        state[SG + p] = 0.0;
    }
    if (p < IMG * IMG * 3u) { state[SIMG + p] = 0.5; }
    if (p < 8u) { ctl[p] = 0.0; metrics[p] = 0.0; state[SP + p] = 0.0; }
}

fn feat(i: u32, n: u32, xy: vec2<f32>) {
    let k = i % NF;
    let f = k / 2u;
    let ph = 6.2831853 * dot(freq(f), xy);
    act[i] = select(cos(ph), sin(ph), k % 2u == 0u) * band(f);
}

@compute @workgroup_size(64)
fn feat_t(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= BT * NF) { return; }
    feat(id.x, BT, coord_t(id.x / NF));
}
@compute @workgroup_size(64)
fn feat_s(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= SHOW * NF) { return; }
    feat(id.x, SHOW, coord_s(id.x / NF));
}

fn out3(s: u32) -> vec3<f32> {
    var z = vec3<f32>(net[OBO], net[OBO + 1u], net[OBO + 2u]);
    for (var j = 0u; j < H; j++) {
        z += vec3<f32>(net[OWO + j], net[OWO + H + j], net[OWO + 2u * H + j]) * act[3u * LA + s * H + j];
    }
    return vec3<f32>(sig(z.x), sig(z.y), sig(z.z));
}

// The output, its error, the delta at the output's sum, and back through
// the output layer to the last hidden one.
@compute @workgroup_size(64)
fn out_t(@builtin(global_invocation_id) id: vec3<u32>) {
    let s = id.x;
    if (s >= BT) { return; }
    let y = out3(s);
    let e = y - goal(coord_t(s));
    let d = 2.0 * e * y * (1.0 - y) / f32(BT * 3u);
    del[DO + 3u * s] = d.x;
    del[DO + 3u * s + 1u] = d.y;
    del[DO + 3u * s + 2u] = d.z;
    del[DE + s] = dot(e, e) / 3.0;
    act[AY + 3u * s] = y.x;
    act[AY + 3u * s + 1u] = y.y;
    act[AY + 3u * s + 2u] = y.z;
    for (var j = 0u; j < H; j++) {
        var g = 0.0;
        if (act[3u * LA + s * H + j] > 0.0) {
            g = net[OWO + j] * d.x + net[OWO + H + j] * d.y + net[OWO + 2u * H + j] * d.z;
        }
        del[2u * LG + s * H + j] = g;
    }
}

@compute @workgroup_size(64)
fn out_s(@builtin(global_invocation_id) id: vec3<u32>) {
    let s = id.x;
    if (s >= SHOW) { return; }
    let y = out3(s);
    let pix = u32(ctl[1]) * SHOW + s;
    state[SIMG + pix * 3u] = y.x;
    state[SIMG + pix * 3u + 1u] = y.y;
    state[SIMG + pix * 3u + 2u] = y.z;
}

// Each weight's step. The three big matrices' gradients are the split
// sums; the biases and the output layer's are summed here. Then Adam, and
// the weight and its gradient into the state for the slabs; and the
// probe's numbers.
@compute @workgroup_size(64)
fn update(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.x;
    if (p < 1024u) {
        // the probe (training point 0): its activations and deltas
        if (p < 512u) {
            state[SA + p] = act[(p / H) * LA + p % H];
        } else if (p < 515u) {
            state[SA + p] = act[AY + p - 512u];
        } else if (p < 899u) {
            let q = p - 515u;
            state[SD + q] = del[(q / H) * LG + q % H];
        } else if (p < 902u) {
            state[SD + p - 515u] = del[DO + p - 899u];
        } else if (p < 904u) {
            state[SP + p - 902u] = probe()[p - 902u];
        }
    }
    if (p >= NP) { return; }
    var g = 0.0;
    var m = 3u;
    var idx = 0u;
    if (p < OB0) { m = 0u; idx = p; }
    else if (p >= OW1 && p < OB1) { m = 1u; idx = p - OW1; }
    else if (p >= OW2 && p < OB2) { m = 2u; idx = p - OW2; }
    if (m < 3u) {
        for (var z = 0u; z < SPLIT; z++) { g += part[(z * 3u + m) * 16384u + idx]; }
    } else if (p < OW1) {
        g = part[RED + p - OB0];
    } else if (p < OW2) {
        g = part[RED + 128u + p - OB1];
    } else if (p < OWO) {
        g = part[RED + 256u + p - OB2];
    } else {
        g = part[RED + 384u + p - OWO];
    }
    let k = ctl[0] + 1.0;
    let mm = 0.9 * net[NP + p] + 0.1 * g;
    let v = 0.999 * net[2u * NP + p] + 0.001 * g * g;
    net[NP + p] = mm;
    net[2u * NP + p] = v;
    // the rate: 2e-3, down a half cosine to nearly nothing at the shot's end
    let u = clamp(ctl[0] / max(cfg.total, 1.0), 0.0, 1.0);
    let lr = 2.0e-3 * (0.5 + 0.5 * cos(3.14159265 * u)) + 1.5e-5;
    // Adam's step in units of the rate, clipped to one (a weight just
    // woken, with no history, would otherwise leap): what the panes show
    let dir = clamp((mm / (1.0 - pow(0.9, k))) / (sqrt(v / (1.0 - pow(0.999, k))) + 1e-8), -1.0, 1.0);
    let w = net[p] - lr * dir;
    net[p] = w;
    state[SW + p] = w;
    state[SG + p] = dir;
}

// The sums over the batch, a workgroup each: the hidden layers' bias
// gradients (384), the output layer's weight and bias gradients (387),
// and the error (1).
var<workgroup> rsum: array<f32, 256>;
@compute @workgroup_size(256)
fn sums(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) li: vec3<u32>) {
    let t = wg.x;
    var g = 0.0;
    for (var s = li.x; s < BT; s += 256u) {
        if (t < 384u) {
            g += del[(t / H) * LG + s * H + t % H];
        } else if (t < 768u) {
            g += del[DO + 3u * s + (t - 384u) / H] * act[3u * LA + s * H + t % H];
        } else if (t < 771u) {
            g += del[DO + 3u * s + t - 768u];
        } else {
            g += del[DE + s];
        }
    }
    rsum[li.x] = g;
    workgroupBarrier();
    for (var w = 128u; w > 0u; w >>= 1u) {
        if (li.x < w) { rsum[li.x] += rsum[li.x + w]; }
        workgroupBarrier();
    }
    if (li.x == 0u) { part[RED + t] = rsum[0]; }
}

// After a step: count it, smooth the loss, and open the high bands once
// the coarse picture is good enough (or the shot half over).
@compute @workgroup_size(1)
fn tick() {
    let e = part[RED + 771u] / f32(BT);
    ctl[2] = select(mix(ctl[2], e, 0.08), e, ctl[0] < 0.5);
    ctl[0] += 1.0;
    let psnr = -10.0 * log(max(ctl[2], 1e-7)) / log(10.0);
    if (ctl[4] < 0.5 && ((psnr > GATE && cfg.t > cfg.len * 0.3) || cfg.t > cfg.len * 0.5)) {
        ctl[3] = cfg.t;
        ctl[4] = 1.0;
    }
}

// Once a frame: the next chunk, and the metrics: loss (MSE), accuracy
// (PSNR 10..30 dB as 0..1), step, event (a pulse on each beat), extra:
// PSNR, progress, chunk, how open the high bands are (0..1).
@compute @workgroup_size(1)
fn frame() {
    let mse = max(ctl[2], 1e-7);
    let psnr = -10.0 * log(mse) / log(10.0);
    let beat = fract(cfg.t * 2.0);
    let open = select(0.0, clamp((cfg.t - ctl[3]) / 1.2, 0.0, 1.0), ctl[4] > 0.5);
    metrics[0] = mse;
    metrics[1] = clamp((psnr - 10.0) / 20.0, 0.0, 1.0);
    metrics[2] = ctl[0];
    metrics[3] = select(exp(-beat * 6.0), 0.0, ctl[0] < 0.5);
    metrics[4] = psnr;
    metrics[5] = ctl[0] / max(cfg.total, 1.0);
    metrics[6] = ctl[1];
    metrics[7] = open;
    state[SP + 2u] = select(-100.0, ctl[3], ctl[4] > 0.5);
    state[SP + 3u] = open;
    state[SP + 4u] = psnr;
    state[SP + 5u] = ctl[0];
    ctl[1] = f32((u32(ctl[1]) + 1u) % (IMG * IMG / SHOW));
}
