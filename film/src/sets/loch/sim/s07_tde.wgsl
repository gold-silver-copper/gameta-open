// Scene 07's star: 49152 particles of a self-gravitating Plummer sphere
// (mass MS in units of the hole's) on a parabolic orbit about a
// Schwarzschild hole. Each step: the star's monopole self-gravity from a
// radial histogram of the particles about its centre (so it fades by
// itself as the star is pulled apart), the hole's pull with the exact
// Schwarzschild orbit term (a = -x/r^3 (1 + 3h^2/r^2), the apsidal
// precession that makes the returning stream cross itself), capture inside
// r = 4. A particle counts its pericentre passages (v.w); back at
// pericentre a second time it runs into the stream and the ring already
// there: the shock drags it towards the circular orbit where it is (at a
// rate of a third of the orbital frequency, a few orbits to circularise,
// and a little slower than circular, so the ring drifts in and feeds the
// hole). The kinetic energy that drag takes away, and the binding energy
// of ring gas the hole swallows, is the luminosity: the flare. Each frame
// the particles go into a density grid (all, and a colour code: 0 unbound,
// 0.5 the intact star, 1 bound debris, 1.5 the shocked ring) with a coarse
// occupancy grid the renderer skips empty space with.

@group(0) @binding(0) var<storage, read_write> ps: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> acc: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> st: array<f32>;
@group(0) @binding(3) var<storage, read_write> mt: array<f32>;
@group(0) @binding(4) var<storage, read_write> par: array<f32>;

const N: u32 = 49152u;
const MS: f32 = 0.01;
const RP: f32 = 11.0;
const NX: u32 = 192u;
const NY: u32 = 24u;
const NZ: u32 = 192u;
const CELLS: u32 = 884736u;
const EXT: vec3<f32> = vec3<f32>(56.0, 7.0, 56.0);
const CX: u32 = 24u;
const CY: u32 = 3u;
const CZ: u32 = 24u;
const CC: u32 = 1728u;
const GOFF: u32 = 96u;
const HIST: u32 = 1771200u;
const CNT: u32 = 1771264u;
const BINS: u32 = 64u;
// luminosity, fixed point: units of 1e-9 (a particle's share of the hole's mass)
const LUM: f32 = 1e9;

fn touch() { _ = ps[0]; _ = atomicLoad(&acc[0]); _ = st[0]; _ = mt[0]; _ = par[0]; }

fn bin(d: f32) -> u32 {
    return u32(clamp(log(max(d, 0.02) / 0.02) / log(4000.0) * f32(BINS), 0.0, f32(BINS - 1u)));
}

fn hole(x: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let r2 = max(dot(x, x), 1.0);
    let r = sqrt(r2);
    let h = cross(x, v);
    return -x / (r2 * r) * (1.0 + 3.0 * dot(h, h) / r2);
}

// The radial histogram about the star's centre.
@compute @workgroup_size(256)
fn hist(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let p = ps[2u * i];
    if (p.w < 0.5) { return; }
    let c = vec3<f32>(st[0], st[1], st[2]);
    atomicAdd(&acc[HIST + bin(length(p.xyz - c))], 1u);
}

// The enclosed mass of each shell, and the centre moved on (a test mass on
// the same orbit).
@compute @workgroup_size(64)
fn prefix(@builtin(local_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x == 0u) {
        var run = 0.0;
        for (var k = 0u; k < BINS; k++) {
            let n = f32(atomicLoad(&acc[HIST + k]));
            st[16u + k] = (run + 0.5 * n) * MS / f32(N);
            run += n;
            atomicStore(&acc[HIST + k], 0u);
        }
        let dt = par[0];
        var c = vec3<f32>(st[0], st[1], st[2]);
        var v = vec3<f32>(st[3], st[4], st[5]);
        v += dt * hole(c, v);
        c += dt * v;
        st[0] = c.x; st[1] = c.y; st[2] = c.z;
        st[3] = v.x; st[4] = v.y; st[5] = v.z;
    }
}

// Kick and drift: the hole and the star's own gravity.
@compute @workgroup_size(256)
fn kick(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    var p = ps[2u * i];
    if (p.w < 0.5) { return; }
    var v = ps[2u * i + 1u];
    let dt = par[0];
    let c = vec3<f32>(st[0], st[1], st[2]);
    let dc = p.xyz - c;
    let d = length(dc);
    let me = st[16u + bin(d)];
    let selfg = -me * dc / (d * d * d + 0.08);
    let r0 = length(p.xyz);
    let vr0 = dot(p.xyz, v.xyz);
    v = vec4<f32>(v.xyz + dt * (hole(p.xyz, v.xyz) + selfg), v.w);
    var heat = 0.0;
    if (v.w >= 2.0) {
        // the shock: towards the (slightly sub-)circular orbit at r0, in
        // the particle's own orbital plane
        let hn = normalize(cross(p.xyz, v.xyz));
        let vc = 0.97 * sqrt(1.0 / max(r0 - 3.0, 0.5));
        let goal = cross(hn, p.xyz / r0) * vc;
        let f = min(0.33 * sqrt(1.0 / (r0 * r0 * r0)) * dt, 0.5);
        let e0 = dot(v.xyz, v.xyz);
        v = vec4<f32>(mix(v.xyz, goal, f), v.w);
        heat += max(0.5 * (e0 - dot(v.xyz, v.xyz)), 0.0);
    }
    p = vec4<f32>(p.xyz + dt * v.xyz, p.w);
    let r1 = length(p.xyz);
    // a pericentre: falling in turned to flying out
    if (vr0 < 0.0 && dot(p.xyz, v.xyz) >= 0.0 && r1 < 3.0 * RP) {
        v.w = min(v.w + 1.0, 3.0);
        if (v.w == 2.0) { atomicAdd(&acc[CNT], 1u); }
    }
    if (r1 < 4.0) {
        p.w = 0.0;
        atomicAdd(&acc[CNT + 1u], 1u);
        // ring gas at the hole's last stable orbit gives up its binding
        if (v.w >= 2.0) { heat += 0.057; }
    }
    if (heat > 0.0) {
        let jit = fract(sin(f32(i) * 12.9898 + par[1] * 78.233) * 43758.5453);
        atomicAdd(&acc[CNT + 4u], u32(heat * LUM / f32(N) + jit));
    }
    ps[2u * i] = p;
    ps[2u * i + 1u] = v;
}

fn cell(q: vec3<f32>, n: vec3<u32>) -> i32 {
    let f = (q + EXT) / (2.0 * EXT) * vec3<f32>(n);
    if (any(f < vec3<f32>(0.0)) || f.x >= f32(n.x) || f.y >= f32(n.y) || f.z >= f32(n.z)) { return -1; }
    return i32((u32(f.z) * n.y + u32(f.y)) * n.x + u32(f.x));
}

@compute @workgroup_size(256)
fn deposit(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let p = ps[2u * i];
    if (p.w < 0.5) { return; }
    let v = ps[2u * i + 1u];
    let r = length(p.xyz);
    let eps = dot(v.xyz, v.xyz) * 0.5 - 1.0 / r;
    var code = 0.5;
    if (v.w >= 1.0) { code = select(0.0, 1.0, eps < 0.0); }
    if (v.w >= 2.0) { code = 1.5; }
    if (v.w >= 1.0 && eps < 0.0) {
        atomicAdd(&acc[CNT + 2u], 1u);
        atomicAdd(&acc[CNT + 5u], u32(min(r, 4000.0) * 16.0));
    }
    if (v.w >= 1.0 && eps >= 0.0) { atomicAdd(&acc[CNT + 3u], 1u); }
    // cloud in cell: the particle shared among its eight nearest cells
    let q = (p.xyz + EXT) / (2.0 * EXT) * vec3<f32>(f32(NX), f32(NY), f32(NZ)) - 0.5;
    let b = floor(q);
    let f = q - b;
    for (var j = 0u; j < 8u; j++) {
        let o = vec3<f32>(f32(j & 1u), f32((j >> 1u) & 1u), f32((j >> 2u) & 1u));
        let c = b + o;
        if (any(c < vec3<f32>(0.0)) || c.x >= f32(NX) || c.y >= f32(NY) || c.z >= f32(NZ)) { continue; }
        let w = mix(1.0 - f, f, o);
        let ww = w.x * w.y * w.z;
        let k = (u32(c.z) * NY + u32(c.y)) * NX + u32(c.x);
        atomicAdd(&acc[k], u32(ww * 256.0));
        atomicAdd(&acc[CELLS + k], u32(ww * code * 256.0));
    }
    let kc = cell(p.xyz, vec3<u32>(CX, CY, CZ));
    if (kc >= 0) { atomicAdd(&acc[2u * CELLS + u32(kc)], 256u); }
}

@compute @workgroup_size(256)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < 2u * CELLS + CC) {
        st[GOFF + i] = f32(atomicLoad(&acc[i])) / 256.0;
        atomicStore(&acc[i], 0u);
    }
    if (i == 0u) {
        // the flare: the luminosity, smoothed over 15 M
        let back = f32(atomicLoad(&acc[CNT])) / f32(N);
        let lum = f32(atomicLoad(&acc[CNT + 4u])) / LUM;
        let gone = f32(atomicLoad(&acc[CNT + 1u])) / f32(N);
        let bound = f32(atomicLoad(&acc[CNT + 2u])) / f32(N);
        let free = f32(atomicLoad(&acc[CNT + 3u])) / f32(N);
        let k = exp(-par[1] / 15.0);
        st[8] = st[8] * k + lum;
        st[9] += gone;
        st[10] += back;
        // the star's distance; once it is torn apart, the bound debris's
        // mean distance (the centre is then only a test mass running off)
        let rc = length(vec3<f32>(st[0], st[1], st[2]));
        let nb = atomicLoad(&acc[CNT + 2u]);
        mt[0] = select(rc, f32(atomicLoad(&acc[CNT + 5u])) / 16.0 / f32(max(nb, 1u)), nb > 0u);
        mt[1] = bound;
        mt[3] = clamp(st[8] * 3500.0, 0.0, 1.0);
        mt[4] = st[8];
        mt[5] = st[9];
        mt[6] = free;
        atomicStore(&acc[CNT], 0u);
        atomicStore(&acc[CNT + 1u], 0u);
        atomicStore(&acc[CNT + 2u], 0u);
        atomicStore(&acc[CNT + 3u], 0u);
        atomicStore(&acc[CNT + 4u], 0u);
        atomicStore(&acc[CNT + 5u], 0u);
    }
}
