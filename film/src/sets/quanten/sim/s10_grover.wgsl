// Scene 10 (quantencomputer): Grover's search over 2^20 = 1,048,576 entries,
// the exact state vector of 20 qubits (complex f32 amplitudes) on the GPU.
// H gates one qubit at a time (each played as its fractional power
// H^f = (1 + e^{i pi f})/2 I + (1 - e^{i pi f})/2 H, the true unitary path),
// then oracle (the marked entry's sign flips) and diffusion (inversion
// about the mean, which is H^n (2|0><0| - I) H^n exactly), 804 times.
//
// base: the register after the gates done. state (gstate): the register as
// shown now (base with the gate in progress applied) from 0, re/im
// interleaved; display mips of N |a|^2 from MIP1 (512^2), MIP2 (256^2),
// MIP3 (128^2), MIP4..6 (64^2, 32^2, 16^2). Cell (x, y) of the 1024^2 sea holds the index whose even
// bits are x and odd bits y.
// par: [qubit of the gate in progress (-1 none), its progress f, marked,
// collapse to (-1 none), qubit of the gate to do in place, ...].
// metrics: [loss, accuracy, step, event, P(marked), norm, gates, 0].

const N: u32 = 1048576u;
const S: u32 = 1024u;
const MIP1: u32 = 2097152u;
const MIP2: u32 = 2359296u;
const MIP3: u32 = 2424832u;
const MIP4: u32 = 2441216u;
const MIP5: u32 = 2445312u;
const MIP6: u32 = 2446336u;

@group(0) @binding(0) var<storage, read_write> base: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> st: array<f32>;
@group(0) @binding(2) var<storage, read_write> par: array<f32>;
@group(0) @binding(3) var<storage, read_write> part: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read_write> mt: array<f32>;
fn touch() { _ = base[0]; _ = st[0]; _ = par[0]; _ = part[0]; _ = mt[0]; }

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let c = i32(par[3]);
    // |0...0>, or (a measurement) the one outcome
    var w = 0u;
    if (c >= 0) { w = u32(c); }
    base[i] = select(vec2<f32>(0.0), vec2<f32>(1.0, 0.0), i == w);
}

// H^f on qubit q of base, written to the state shown (f = 1 and in place:
// the gate done).
fn hf(i: u32, q: u32, f: f32, done: bool) {
    let lo = i & ((1u << q) - 1u);
    let i0 = ((i >> q) << (q + 1u)) | lo;
    let i1 = i0 | (1u << q);
    let a0 = base[i0];
    let a1 = base[i1];
    let e = vec2<f32>(cos(3.14159265 * f), sin(3.14159265 * f));
    let c0 = (vec2<f32>(1.0, 0.0) + e) * 0.5;
    let c1 = (vec2<f32>(1.0, 0.0) - e) * 0.5;
    let r = 0.70710678;
    let n0 = cmul(c0, a0) + cmul(c1, (a0 + a1) * r);
    let n1 = cmul(c0, a1) + cmul(c1, (a0 - a1) * r);
    if (done) {
        base[i0] = n0;
        base[i1] = n1;
    } else {
        st[2u * i0] = n0.x; st[2u * i0 + 1u] = n0.y;
        st[2u * i1] = n1.x; st[2u * i1 + 1u] = n1.y;
    }
}

@compute @workgroup_size(256)
fn gate(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N / 2u) { return; }
    hf(id.x, u32(par[4]), 1.0, true);
}

// The state shown: base with the gate in progress (if any) applied part way.
@compute @workgroup_size(256)
fn show(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let q = i32(par[0]);
    if (q >= 0) {
        if (id.x >= N / 2u) { return; }
        hf(id.x, u32(q), par[1], false);
    } else {
        if (id.x >= N) { return; }
        let a = base[id.x];
        st[2u * id.x] = a.x;
        st[2u * id.x + 1u] = a.y;
    }
}

var<workgroup> ws: array<vec2<f32>, 256>;

// Diffusion, first half: the oracle's sign flip on the marked entry, and
// the register's sum, 4096 entries a workgroup.
@compute @workgroup_size(256)
fn oracle_sum(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    let m = u32(par[2]);
    var s = vec2<f32>(0.0);
    for (var k = 0u; k < 16u; k++) {
        let i = wg.x * 4096u + k * 256u + li;
        var a = base[i];
        if (i == m) { a = -a; base[i] = a; }
        s += a;
    }
    ws[li] = s;
    workgroupBarrier();
    for (var h = 128u; h > 0u; h >>= 1u) {
        if (li < h) { ws[li] += ws[li + h]; }
        workgroupBarrier();
    }
    if (li == 0u) { part[wg.x] = ws[0]; }
}

// ... the mean, from the 256 sums ...
@compute @workgroup_size(256)
fn mean(@builtin(local_invocation_index) li: u32) {
    touch();
    ws[li] = part[li];
    workgroupBarrier();
    for (var h = 128u; h > 0u; h >>= 1u) {
        if (li < h) { ws[li] += ws[li + h]; }
        workgroupBarrier();
    }
    if (li == 0u) { part[256] = ws[0] / f32(N); }
}

// ... and every amplitude reflected about it: a -> 2 <a> - a.
@compute @workgroup_size(256)
fn invert(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N) { return; }
    base[id.x] = 2.0 * part[256] - base[id.x];
}

// The sea's display mips: N |a|^2, averaged over 2x2, 4x4, 8x8 cells.
fn cell(x: u32, y: u32) -> u32 {
    var i = 0u;
    for (var b = 0u; b < 10u; b++) {
        i |= ((x >> b) & 1u) << (2u * b);
        i |= ((y >> b) & 1u) << (2u * b + 1u);
    }
    return i;
}
fn inten(x: u32, y: u32) -> f32 {
    let i = cell(x, y);
    let a = vec2<f32>(st[2u * i], st[2u * i + 1u]);
    return dot(a, a) * f32(N);
}
@compute @workgroup_size(256)
fn mip1(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= 262144u) { return; }
    let x = (i % 512u) * 2u;
    let y = (i / 512u) * 2u;
    st[MIP1 + i] = 0.25 * (inten(x, y) + inten(x + 1u, y) + inten(x, y + 1u) + inten(x + 1u, y + 1u));
}
@compute @workgroup_size(256)
fn mip2(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= 65536u) { return; }
    let x = (i % 256u) * 2u;
    let y = (i / 256u) * 2u;
    st[MIP2 + i] = 0.25 * (st[MIP1 + y * 512u + x] + st[MIP1 + y * 512u + x + 1u] + st[MIP1 + (y + 1u) * 512u + x] + st[MIP1 + (y + 1u) * 512u + x + 1u]);
}
@compute @workgroup_size(256)
fn mip3(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= 16384u) { return; }
    let x = (i % 128u) * 2u;
    let y = (i / 128u) * 2u;
    st[MIP3 + i] = 0.25 * (st[MIP2 + y * 256u + x] + st[MIP2 + y * 256u + x + 1u] + st[MIP2 + (y + 1u) * 256u + x] + st[MIP2 + (y + 1u) * 256u + x + 1u]);
}

fn down(i: u32, src: u32, dst: u32, w: u32) {
    if (i >= w * w) { return; }
    let x = (i % w) * 2u;
    let y = (i / w) * 2u;
    let sw = w * 2u;
    st[dst + i] = 0.25 * (st[src + y * sw + x] + st[src + y * sw + x + 1u] + st[src + (y + 1u) * sw + x] + st[src + (y + 1u) * sw + x + 1u]);
}
@compute @workgroup_size(256)
fn mip4(@builtin(global_invocation_id) id: vec3<u32>) { touch(); down(id.x, MIP3, MIP4, 64u); }
@compute @workgroup_size(256)
fn mip5(@builtin(global_invocation_id) id: vec3<u32>) { touch(); down(id.x, MIP4, MIP5, 32u); }
@compute @workgroup_size(256)
fn mip6(@builtin(global_invocation_id) id: vec3<u32>) { touch(); down(id.x, MIP5, MIP6, 16u); }

// P(marked) (and the norm, the mean of N |a|^2 over the sea: 1, unused).
@compute @workgroup_size(256)
fn stat(@builtin(local_invocation_index) li: u32) {
    touch();
    var s = 0.0;
    for (var k = li; k < 16384u; k += 256u) { s += st[MIP3 + k]; }
    ws[li] = vec2<f32>(s, 0.0);
    workgroupBarrier();
    for (var h = 128u; h > 0u; h >>= 1u) {
        if (li < h) { ws[li] += ws[li + h]; }
        workgroupBarrier();
    }
    if (li == 0u) {
        let m = u32(par[2]);
        let a = vec2<f32>(st[2u * m], st[2u * m + 1u]);
        let p = dot(a, a);
        mt[0] = 1.0 - p;
        mt[1] = p;
        mt[4] = p;
    }
}
