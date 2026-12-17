// Scene 11's Lenia on the GPU (sim/s11.rs): Orbium's rule on a 512x512
// torus. The state buffer `st` holds three fields of N cells: the field at
// 0 and N (stepped back and forth, one dispatch a step), at 2N the growth
// G(K*A) the last step applied to each cell (-1..1: where a creature grows,
// where it fades), and at 3N the offset of the newest field.

const N: i32 = 512;
const NN: i32 = 262144;
const R: i32 = 13;
const TS: i32 = 16;
const AP: i32 = 42; // TS + 2R
const MU: f32 = 0.15;
const SIGMA: f32 = 0.015;

@group(0) @binding(0) var<storage, read_write> st: array<f32>;
// The kernel's non-zero taps: (dx, dy, weight) each, `taps` of them.
@group(0) @binding(1) var<storage, read> taps: array<vec4<f32>>;
// dt, the number of taps, the source field's offset, the destination's.
@group(0) @binding(2) var<storage, read> prm: array<f32>;
var<workgroup> tile: array<f32, 1764>;

@compute @workgroup_size(16, 16)
fn step(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) li: vec3<u32>) {
    let src = i32(prm[2]);
    let dst = i32(prm[3]);
    let base = vec2<i32>(wg.xy) * TS - R;
    for (var i = i32(li.y * 16u + li.x); i < AP * AP; i += 256) {
        let q = (base + vec2<i32>(i % AP, i / AP) + N) % N;
        tile[i] = st[src + q.y * N + q.x];
    }
    workgroupBarrier();
    let c0 = vec2<i32>(li.xy) + R;
    var u = 0.0;
    let n = i32(prm[1]);
    for (var k = 0; k < n; k++) {
        let t = taps[k];
        let q = c0 + vec2<i32>(i32(t.x), i32(t.y));
        u += t.z * tile[q.y * AP + q.x];
    }
    let p = vec2<i32>(wg.xy) * TS + vec2<i32>(li.xy);
    let c = tile[c0.y * AP + c0.x];
    let d = u - MU;
    let g = 2.0 * exp(-d * d / (2.0 * SIGMA * SIGMA)) - 1.0;
    let i = p.y * N + p.x;
    st[dst + i] = clamp(c + prm[0] * g, 0.0, 1.0);
    st[2 * NN + i] = g;
    if (i == 0) { st[3 * NN] = f32(dst); }
}

// Partial sums: mass and change (|A - B|) over 1024 cells a workgroup.
// (Each entry point has bindings of its own numbers, so one module serves.)
@group(0) @binding(3) var<storage, read> fa: array<f32>;
@group(0) @binding(4) var<storage, read_write> part: array<f32>;
var<workgroup> s0: array<f32, 256>;
var<workgroup> s1: array<f32, 256>;
@compute @workgroup_size(256)
fn sum(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) li: vec3<u32>) {
    var m = 0.0;
    var c = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let i = (wg.x * 4u + k) * 256u + li.x;
        m += fa[i];
        c += abs(fa[i] - fa[u32(NN) + i]);
    }
    s0[li.x] = m;
    s1[li.x] = c;
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (li.x < s) { s0[li.x] += s0[li.x + s]; s1[li.x] += s1[li.x + s]; }
        workgroupBarrier();
    }
    if (li.x == 0u) { part[wg.x * 2u] = s0[0]; part[wg.x * 2u + 1u] = s1[0]; }
}

// The metrics: loss (the mean change a step, x100: how much still moves),
// accuracy (mass x4, capped), step, event, extra [mass, dt, 0, 0].
@group(0) @binding(5) var<storage, read> pr: array<f32>;
@group(0) @binding(6) var<storage, read_write> met: array<f32>;
@compute @workgroup_size(256)
fn fin(@builtin(local_invocation_id) li: vec3<u32>) {
    s0[li.x] = pr[li.x * 2u];
    s1[li.x] = pr[li.x * 2u + 1u];
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (li.x < s) { s0[li.x] += s0[li.x + s]; s1[li.x] += s1[li.x + s]; }
        workgroupBarrier();
    }
    if (li.x == 0u) {
        let mass = s0[0] / f32(NN);
        let change = s1[0] / f32(NN);
        met[0] = change * 100.0;
        met[1] = min(mass * 4.0, 1.0);
        met[2] = prm[4];
        met[3] = prm[5];
        met[4] = mass;
        met[5] = prm[0];
        met[6] = 0.0;
        met[7] = 0.0;
    }
}
