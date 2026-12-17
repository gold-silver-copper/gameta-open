// QUANTEN's GPU wave engine (scenes 04 and 05): the 2D time-dependent
// Schrodinger equation i dpsi/dt = -1/2 lap psi + V psi (hbar = m = 1, the
// lattice spacing 1) on an N x N grid, by Visscher's staggered explicit
// scheme: R = Re psi lives at whole steps, I = Im psi at half steps,
//   R(t + dt) = R(t) + dt H I(t + dt/2)
//   I(t + 3dt/2) = I(t + dt/2) - dt H R(t + dt),
// stable for dt < 2 / (4 + Vmax) and conserving R(t)^2 + I(t+dt/2) I(t-dt/2)
// exactly. A thin sponge at the edges swallows what reaches them.
// The scene's piece (prepended) defines N, DT, SPONGE and
//   z_v(x, y) the potential, z_psi0(x, y) the start (normalised),
//   z_zone(x, y) 0..3 a region to integrate, z_height(v, rho) world height,
//   z_col(re, im, v, rho) the surface colour and glow (0..1), z_finish(a, par) the metrics.
// state (f32): header 0..64 (camera 0..8 by the CPU; 8 hmin, 9 hmax,
// 10 world size, 11 n, 12.. the scene's numbers), height at HB, colour
// (pack4x8unorm) at CB, the coarse max (8 x 8 cells) at MB, then R, I, V.

const HB: u32 = 64u;
const CB: u32 = HB + N * N;
const MB: u32 = CB + N * N;
const M: u32 = N / 8u;
const RB: u32 = MB + M * M;
const IB: u32 = RB + N * N;
const VB: u32 = IB + N * N;

@group(0) @binding(0) var<storage, read_write> st: array<f32>;
@group(0) @binding(1) var<storage, read_write> acc: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> mt: array<f32>;
@group(0) @binding(3) var<storage, read> par: array<f32>;
fn touch() { _ = st[0]; _ = atomicLoad(&acc[0]); _ = mt[0]; _ = par[0]; }

fn cell(x: i32, y: i32) -> u32 { return u32(y) * N + u32(x); }
fn inside(x: i32, y: i32) -> bool { return x >= 0 && y >= 0 && x < i32(N) && y < i32(N); }
fn rd(b: u32, x: i32, y: i32) -> f32 {
    if (!inside(x, y)) { return 0.0; }
    return st[b + cell(x, y)];
}
// H f at (x, y) for the field at base b.
fn hf(b: u32, x: i32, y: i32) -> f32 {
    let c = rd(b, x, y);
    let lap = rd(b, x - 1, y) + rd(b, x + 1, y) + rd(b, x, y - 1) + rd(b, x, y + 1) - 4.0 * c;
    return -0.5 * lap + st[VB + cell(x, y)] * c;
}
// The sponge: 1 inside, falling to e^-0.04 a step at the very edge.
fn damp(x: i32, y: i32) -> f32 {
    let e = f32(min(min(x, y), min(i32(N) - 1 - x, i32(N) - 1 - y)));
    let s = clamp(1.0 - e / SPONGE, 0.0, 1.0);
    return exp(-0.04 * s * s);
}

@compute @workgroup_size(16, 16)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N || id.y >= N) { return; }
    let x = f32(id.x);
    let y = f32(id.y);
    let i = id.y * N + id.x;
    let p = z_psi0(x, y);
    st[VB + i] = z_v(x, y);
    st[RB + i] = p.x;
    st[IB + i] = p.y;
}

// I from t = 0 to t = dt/2 (once, after init).
@compute @workgroup_size(16, 16)
fn half(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N || id.y >= N) { return; }
    let x = i32(id.x);
    let y = i32(id.y);
    st[IB + cell(x, y)] -= 0.5 * DT * hf(RB, x, y);
}

@compute @workgroup_size(16, 16)
fn stepr(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N || id.y >= N) { return; }
    let x = i32(id.x);
    let y = i32(id.y);
    let i = cell(x, y);
    st[RB + i] = (st[RB + i] + DT * hf(IB, x, y)) * damp(x, y);
}

@compute @workgroup_size(16, 16)
fn stepi(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N || id.y >= N) { return; }
    let x = i32(id.x);
    let y = i32(id.y);
    let i = cell(x, y);
    st[IB + i] = (st[IB + i] - DT * hf(RB, x, y)) * damp(x, y);
}

var<workgroup> red: array<array<f32, 8>, 256>;

// The density, its height and colour, and its integrals: zones 0..3 (acc 0..3,
// over 1e9), <x>/N and <y>/N (4, 5), <r^2>/N^2 from the centre (6), the
// highest surface (7, f32 bits), <V> (8).
@compute @workgroup_size(16, 16)
fn measure(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    var v8 = array<f32, 8>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    var h = 0.0;
    if (id.x < N && id.y < N) {
        let i = id.y * N + id.x;
        let re = st[RB + i];
        let im = st[IB + i];
        let rho = re * re + im * im;
        let v = st[VB + i];
        h = z_height(v, rho);
        st[HB + i] = h;
        st[CB + i] = bitcast<f32>(pack4x8unorm(clamp(z_col(re, im, v, rho), vec4<f32>(0.0), vec4<f32>(1.0))));
        let x = f32(id.x);
        let y = f32(id.y);
        let z = z_zone(x, y);
        if (z < 4u) { v8[z] = rho; }
        let fx = x / f32(N);
        let fy = y / f32(N);
        v8[4] = rho * fx;
        v8[5] = rho * fy;
        v8[6] = rho * ((fx - 0.5) * (fx - 0.5) + (fy - 0.5) * (fy - 0.5));
        v8[7] = rho * v;
    }
    red[li] = v8;
    workgroupBarrier();
    var s = 128u;
    while (s > 0u) {
        if (li < s) {
            for (var k = 0; k < 8; k++) { red[li][k] += red[li + s][k]; }
        }
        workgroupBarrier();
        s = s / 2u;
    }
    if (li == 0u) {
        for (var k = 0u; k < 4u; k++) { atomicAdd(&acc[k], u32(red[0][k] * 1e9)); }
        atomicAdd(&acc[4], u32(red[0][4] * 1e9));
        atomicAdd(&acc[5], u32(red[0][5] * 1e9));
        atomicAdd(&acc[6], u32(red[0][6] * 4e9));
        atomicAdd(&acc[8], u32(max(red[0][7], 0.0) * 1e9));
    }
    atomicMax(&acc[7], bitcast<u32>(max(h, 0.0)));
}

// The coarse max over 8 x 8 cells and their neighbours: where a ray can
// skip a whole tile.
@compute @workgroup_size(8, 8)
fn mip(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= M || id.y >= M) { return; }
    var m = -1e9;
    let x0 = i32(id.x * 8u) - 1;
    let y0 = i32(id.y * 8u) - 1;
    for (var y = y0; y < y0 + 10; y++) {
        for (var x = x0; x < x0 + 10; x++) {
            if (inside(x, y)) { m = max(m, st[HB + cell(x, y)]); }
        }
    }
    st[MB + id.y * M + id.x] = m;
}

@compute @workgroup_size(1)
fn finish() {
    touch();
    var a = array<f32, 9>();
    let top = bitcast<f32>(atomicLoad(&acc[7]));
    for (var k = 0u; k < 9u; k++) {
        a[k] = f32(atomicLoad(&acc[k])) / 1e9;
        atomicStore(&acc[k], 0u);
    }
    a[6] = a[6] / 4.0;
    a[7] = top;
    st[8] = -0.02;
    st[9] = a[7] + 0.02;
    z_finish(a);
}
