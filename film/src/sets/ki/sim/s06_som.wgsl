// Scene 06's two self-organising maps on one 128x128 net (sim/s06.rs):
// positions learning points on the bust, colours learning colours. Each
// iteration S samples find their best matching node in each map, then every
// node moves towards the samples whose best node is near it on the net.

@group(0) @binding(0) var<storage, read_write> pos: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> col: array<vec4<f32>>;
// samples: [pos, colour, (best pos node, best colour node, pos error, colour error), (second pos node, topographic miss, 0, 0)]
@group(0) @binding(2) var<storage, read_write> smp: array<vec4<f32>>;
// par: [iteration, iterations of the decay, sigma pos from, to, sigma colour from, to, rate from, to, warm-up, the colours' wait]
@group(0) @binding(3) var<storage, read_write> par: array<f32>;
@group(0) @binding(4) var<storage, read_write> mt: array<f32>;
fn touch() { _ = pos[0]; _ = col[0]; _ = smp[0]; _ = par[0]; _ = mt[0]; }

const N: u32 = 128u;
const NN: u32 = 16384u;
const S: u32 = SAMPLESu;

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }

// sigma for positions, sigma for colours, the rate for positions, for
// colours (s06.rs's schedule): the colour map waits par[9] of the decay,
// then runs its own clock over the rest.
fn sched() -> vec4<f32> {
    let it = par[0];
    let d = max(par[1], 1.0);
    let f = clamp(it / d, 0.0, 1.0);
    let ic = it - par[9] * d;
    let g = clamp(ic / ((1.0 - par[9]) * d), 0.0, 1.0);
    let sp = par[2] * pow(par[3] / par[2], f);
    let sc = par[4] * pow(par[5] / par[4], g);
    let warm = max(par[8], 1.0);
    let lp = par[6] * pow(par[7] / par[6], f) * smoothstep(0.0, warm, it);
    let lc = par[6] * pow(par[7] / par[6], g) * smoothstep(0.0, warm, ic);
    return vec4<f32>(sp, sc, lp, lc);
}

// The net starts as a flat square of grey noise hung in front of the bust.
@compute @workgroup_size(64)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NN) { return; }
    let x = f32(i % N) / f32(N - 1u);
    let y = f32(i / N) / f32(N - 1u);
    let z = 0.95 - 0.3 * (x - 0.5) * (x - 0.5) + 0.012 * sin(x * 23.0 + y * 5.0) * sin(y * 17.0);
    pos[i] = vec4<f32>(mix(-0.85, 0.85, x), mix(1.22, -0.95, y), z, 0.0);
    let g = 0.3 + 0.22 * rnd(i, 3u);
    col[i] = vec4<f32>(g + 0.08 * (rnd(i, 4u) - 0.5), g + 0.08 * (rnd(i, 5u) - 0.5), g + 0.08 * (rnd(i, 6u) - 0.5), 0.0);
}

fn grad(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.002, 0.0);
    return normalize(vec3<f32>(
        k06_bust(p + e.xyy) - k06_bust(p - e.xyy),
        k06_bust(p + e.yxy) - k06_bust(p - e.yxy),
        k06_bust(p + e.yyx) - k06_bust(p - e.yyx)) + vec3<f32>(0.0, 0.0, 1e-6));
}

// This iteration's samples: a point on the face, neck or top of the chest (drawn
// near the surface, facing forward, then put on it a veil's thickness
// out), and a colour of any hue, fairly saturated.
@compute @workgroup_size(64)
fn sample(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let j = id.x;
    if (j >= S) { return; }
    let k = u32(par[0]) * S + j;
    var p = vec3<f32>(0.0, 0.6, 0.4);
    for (var n = 0u; n < 32u; n++) {
        let c = vec3<f32>(mix(-0.5, 0.5, rnd(k, n * 3u + 11u)), mix(-0.42, 1.06, rnd(k, n * 3u + 12u)), mix(-0.3, 0.62, rnd(k, n * 3u + 13u)));
        if (abs(k06_bust(c)) < 0.05) {
            if (grad(c).z > -0.35) { p = c; break; }
        }
    }
    for (var n = 0; n < 5; n++) {
        p -= grad(p) * (k06_bust(p) - 0.025);
    }
    let h = rnd(k, 7u);
    let s = 0.7 + 0.3 * rnd(k, 8u);
    let v = 0.62 + 0.38 * rnd(k, 9u);
    let hue = clamp(abs(fract(h + vec3<f32>(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
    smp[j * 4u] = vec4<f32>(p, 0.0);
    smp[j * 4u + 1u] = vec4<f32>(v * mix(vec3<f32>(1.0), hue, s), 0.0);
}

var<workgroup> w1: array<f32, 256>;
var<workgroup> i1: array<u32, 256>;
var<workgroup> w2: array<f32, 256>;
var<workgroup> i2: array<u32, 256>;
var<workgroup> wc: array<f32, 256>;
var<workgroup> ic: array<u32, 256>;

// Each sample's best (and for positions second best) node: a workgroup a sample.
@compute @workgroup_size(256)
fn bmu(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    let j = wg.x;
    let x = smp[j * 4u].xyz;
    let c = smp[j * 4u + 1u].xyz;
    var d1 = 1e30;
    var b1 = 0u;
    var d2 = 1e30;
    var b2 = 0u;
    var dc = 1e30;
    var bc = 0u;
    for (var n = li; n < NN; n += 256u) {
        let v = pos[n].xyz - x;
        let d = dot(v, v);
        if (d < d1) { d2 = d1; b2 = b1; d1 = d; b1 = n; } else if (d < d2) { d2 = d; b2 = n; }
        let e = col[n].xyz - c;
        let ee = dot(e, e);
        if (ee < dc) { dc = ee; bc = n; }
    }
    w1[li] = d1; i1[li] = b1; w2[li] = d2; i2[li] = b2; wc[li] = dc; ic[li] = bc;
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (li < s) {
            let o = li + s;
            if (w1[o] < w1[li]) {
                if (w1[li] < w2[o]) { w2[li] = w1[li]; i2[li] = i1[li]; } else { w2[li] = w2[o]; i2[li] = i2[o]; }
                w1[li] = w1[o];
                i1[li] = i1[o];
            } else if (w1[o] < w2[li]) {
                w2[li] = w1[o];
                i2[li] = i1[o];
            }
            if (wc[o] < wc[li]) { wc[li] = wc[o]; ic[li] = ic[o]; }
        }
        workgroupBarrier();
    }
    if (li == 0u) {
        let a = vec2<i32>(i32(i1[0] % N), i32(i1[0] / N));
        let b = vec2<i32>(i32(i2[0] % N), i32(i2[0] / N));
        let far = max(abs(a.x - b.x), abs(a.y - b.y)) > 1;
        smp[j * 4u + 2u] = vec4<f32>(f32(i1[0]), f32(ic[0]), sqrt(w1[0]), sqrt(wc[0]));
        smp[j * 4u + 3u] = vec4<f32>(f32(i2[0]), select(0.0, 1.0, far), 0.0, 0.0);
    }
}

var<workgroup> sp: array<vec4<f32>, 64>;
var<workgroup> sc: array<vec4<f32>, 64>;

// Every node towards the samples whose best node is near it on the net
// (a Gaussian over net distance), by the rate: the batch's mean pull.
@compute @workgroup_size(64)
fn update(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    let i = id.x;
    let sch = sched();
    let g = vec2<f32>(f32(i % N), f32(i / N));
    let w = pos[i].xyz;
    let wcl = col[i].xyz;
    let kp = -0.5 / (sch.x * sch.x);
    let kc = -0.5 / (sch.y * sch.y);
    var dp = vec3<f32>(0.0);
    var hp = 0.0;
    var dcl = vec3<f32>(0.0);
    var hc = 0.0;
    for (var c0 = 0u; c0 < S; c0 += 64u) {
        workgroupBarrier();
        let at = (c0 + li) * 4u;
        let b = smp[at + 2u];
        sp[li] = vec4<f32>(smp[at].xyz, b.x);
        sc[li] = vec4<f32>(smp[at + 1u].xyz, b.y);
        workgroupBarrier();
        for (var j = 0u; j < 64u; j++) {
            let bp = u32(sp[j].w);
            let d1 = g - vec2<f32>(f32(bp % N), f32(bp / N));
            let h1 = exp(dot(d1, d1) * kp);
            dp += h1 * (sp[j].xyz - w);
            hp += h1;
            let bq = u32(sc[j].w);
            let d2 = g - vec2<f32>(f32(bq % N), f32(bq / N));
            let h2 = exp(dot(d2, d2) * kc);
            dcl += h2 * (sc[j].xyz - wcl);
            hc += h2;
        }
    }
    if (i >= NN) { return; }
    pos[i] = vec4<f32>(w + sch.z * dp / max(hp, 1.0), 0.0);
    col[i] = vec4<f32>(wcl + sch.w * dcl / max(hc, 1.0), 0.0);
    if (i == 0u) {
        var q = 0.0;
        var te = 0.0;
        var qc = 0.0;
        for (var j = 0u; j < S; j++) {
            q += smp[j * 4u + 2u].z;
            qc += smp[j * 4u + 2u].w;
            te += smp[j * 4u + 3u].y;
        }
        mt[0] = q / f32(S);
        mt[1] = 1.0 - te / f32(S);
        mt[7] = qc / f32(S);
    }
}

@compute @workgroup_size(1)
fn tick() {
    touch();
    par[0] = par[0] + 1.0;
}
