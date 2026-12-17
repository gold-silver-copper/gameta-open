// Scene 11 (finale): the damped Gross-Pitaevskii equation of a Bose-Einstein
// condensate in a rotating, slightly elliptic harmonic trap, in the trap's
// rotating frame, on a 256 x 256 grid (x, y in -L..L; hbar = m = omega = 1):
//   (i - gamma) d psi/dt = [ -1/2 lap + V + g |psi|^2 - Omega L_z - mu ] psi
// with V = 1/2 ((1 + eps) x^2 + (1 - eps) y^2). It is split exactly as
//   1/2 (kx + Omega y)^2  +  1/2 (ky - Omega x)^2  +  V - 1/2 Omega^2 r^2 + g|psi|^2 - mu
// (the first two diagonal after a 1D FFT along x, resp. y, for each row,
// resp. column), each factor applied as exp(-(gamma + i) h dt / (1 + gamma^2)):
// a Strang-free first-order split step, unconditionally stable.
//
// state (gstate): psi re, im interleaved, row major, 2 * 65536 floats from
// 0; from PSI_END: the vortex map (winding of each plaquette, -1, 0, 1).
// par: [dt, omega, gamma, mu, eps, g, L, step, ...].
// metrics: [loss, accuracy, step, event, vortices, antivortices, norm, Lz].

const N: u32 = 256u;
const LOGN: u32 = 8u;
const TAU: f32 = 6.2831853;
const VMAP: u32 = 131072u;

@group(0) @binding(0) var<storage, read_write> psi: array<f32>;
@group(0) @binding(1) var<storage, read_write> par: array<f32>;
@group(0) @binding(2) var<storage, read_write> red: array<atomic<i32>>;
@group(0) @binding(3) var<storage, read_write> mt: array<f32>;
fn touch() { _ = psi[0]; _ = par[0]; _ = atomicLoad(&red[0]); _ = mt[0]; }

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
fn coord(i: u32) -> f32 { let l = par[6]; return -l + (f32(i) + 0.5) * 2.0 * l / f32(N); }
fn wave(j: u32) -> f32 {
    let l = par[6];
    let jj = select(f32(j), f32(j) - f32(N), j >= N / 2u);
    return jj * TAU / (2.0 * l);
}
// exp(-(gamma + i) h dt'), dt' = dt / (1 + gamma^2)
fn prop(h: f32) -> vec2<f32> {
    let g = par[2];
    let dt = par[0] / (1.0 + g * g);
    let m = exp(-g * h * dt);
    return vec2<f32>(cos(h * dt), -sin(h * dt)) * m;
}
fn ld(i: u32) -> vec2<f32> { return vec2<f32>(psi[2u * i], psi[2u * i + 1u]); }
fn sv(i: u32, v: vec2<f32>) { psi[2u * i] = v.x; psi[2u * i + 1u] = v.y; }

// The Thomas-Fermi ground state of the still trap, and a whisper of noise
// (the thermal cloud's seed: without it, symmetry would keep vortices out).
@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N * N) { return; }
    let x = coord(i % N);
    let y = coord(i / N);
    let mu = par[3];
    let n = max(mu - 0.5 * (x * x + y * y), 0.0) / par[5];
    let a = sqrt(n + 0.002) * (1.0 + 0.04 * (rnd(i, 3u) - 0.5));
    let ph = 0.3 * (rnd(i, 5u) - 0.5);
    sv(i, vec2<f32>(cos(ph), sin(ph)) * a);
    psi[VMAP + i] = 0.0;
    if (i < 16u) { atomicStore(&red[i], 0); }
    if (i < 8u) { mt[i] = 0.0; }
}

fn brev(i: u32) -> u32 { return reverseBits(i) >> (32u - LOGN); }

var<workgroup> sh: array<vec2<f32>, 256>;

// A 256-point radix-2 FFT of sh (in bit-reversed order, out natural), by 128 threads.
fn fft(li: u32, dir: f32) {
    workgroupBarrier();
    for (var s = 1u; s <= LOGN; s++) {
        let m = 1u << s;
        let half = m >> 1u;
        let j = li % half;
        let i0 = (li / half) * m + j;
        let i1 = i0 + half;
        let ang = -dir * TAU * f32(j) / f32(m);
        let w = vec2<f32>(cos(ang), sin(ang));
        let a = sh[i0];
        let b = cmul(sh[i1], w);
        sh[i0] = a + b;
        sh[i1] = a - b;
        workgroupBarrier();
    }
}

// One line (a row when ax = 0, a column when 1): FFT, the kinetic factor
// with the rotation's shift, back.
fn line(li: u32, l: u32, ax: u32) {
    let om = par[1];
    var idx0 = l * N + li;
    var idx1 = l * N + li + 128u;
    if (ax == 1u) { idx0 = li * N + l; idx1 = (li + 128u) * N + l; }
    sh[brev(li)] = ld(idx0);
    sh[brev(li + 128u)] = ld(idx1);
    fft(li, 1.0);
    // the other coordinate of this line: y for a row, x for a column
    let c = coord(l);
    let shift = select(om * c, -om * c, ax == 1u);
    let k0 = wave(li) + shift;
    let k1 = wave(li + 128u) + shift;
    let a = cmul(sh[li], prop(0.5 * k0 * k0));
    let b = cmul(sh[li + 128u], prop(0.5 * k1 * k1));
    workgroupBarrier();
    sh[brev(li)] = a / f32(N);
    sh[brev(li + 128u)] = b / f32(N);
    fft(li, -1.0);
    sv(idx0, sh[li]);
    sv(idx1, sh[li + 128u]);
}

@compute @workgroup_size(128)
fn kinx(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    line(li, wg.x, 0u);
}

@compute @workgroup_size(128)
fn kiny(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    line(li, wg.x, 1u);
}

// The trap (less the centrifugal part the kinetic factors carry), the
// atoms' own repulsion and the reservoir's chemical potential.
@compute @workgroup_size(256)
fn pot(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N * N) { return; }
    let x = coord(i % N);
    let y = coord(i / N);
    let om = par[1];
    let e = par[4];
    let v = 0.5 * ((1.0 + e) * x * x + (1.0 - e) * y * y) - 0.5 * om * om * (x * x + y * y);
    let p = ld(i);
    let h = v + par[5] * dot(p, p) - par[3];
    var q = cmul(p, prop(h));
    // the box's edge absorbs (where the cloud never reaches)
    let r = max(abs(x), abs(y)) / par[6];
    q *= 1.0 - 0.2 * smoothstep(0.85, 1.0, r);
    sv(i, q);
}

// The vortices: each plaquette's phase winding; and the atoms, their
// angular momentum, counted.
@compute @workgroup_size(256)
fn count(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N * N) { return; }
    let ix = i % N;
    let iy = i / N;
    var w = 0.0;
    if (ix + 1u < N && iy + 1u < N) {
        let a = ld(i);
        let b = ld(i + 1u);
        let c = ld(i + 1u + N);
        let d = ld(i + N);
        let mu = par[3];
        let rho = 0.25 * (dot(a, a) + dot(b, b) + dot(c, c) + dot(d, d)) * par[5];
        // around the plaquette: the sum of the phase steps, each in -pi..pi
        let s = atan2(a.x * b.y - a.y * b.x, dot(a, b)) + atan2(b.x * c.y - b.y * c.x, dot(b, c)) + atan2(c.x * d.y - c.y * d.x, dot(c, d)) + atan2(d.x * a.y - d.y * a.x, dot(d, a));
        w = round(s / TAU);
        // only inside the cloud (the edge's ghosts don't count)
        let x = coord(ix);
        let y = coord(iy);
        let om = par[1];
        let e = par[4];
        let vtf = 0.5 * ((1.0 + e - om * om) * x * x + (1.0 - e - om * om) * y * y);
        if (vtf > 0.8 * mu) { w = 0.0; }
        if (w > 0.5) { atomicAdd(&red[0], 1); }
        if (w < -0.5) { atomicAdd(&red[1], 1); }
        let dx = 2.0 * par[6] / f32(N);
        atomicAdd(&red[2], i32(dot(a, a) * dx * dx * 100000.0));
        // L_z = x p_y - y p_x, from the current density j = Im(psi* grad psi)
        let jx = (a.x * (b.y - a.y) - a.y * (b.x - a.x)) / dx;
        let jy = (a.x * (d.y - a.y) - a.y * (d.x - a.x)) / dx;
        atomicAdd(&red[3], i32((x * jy - y * jx) * dx * dx * 1000.0));
        _ = rho;
    }
    psi[VMAP + i] = w;
}

@compute @workgroup_size(1)
fn finish() {
    touch();
    let nv = f32(atomicLoad(&red[0]));
    let na = f32(atomicLoad(&red[1]));
    let norm = f32(atomicLoad(&red[2])) / 100000.0;
    let lz = f32(atomicLoad(&red[3])) / 1000.0;
    let target_v = par[8];
    mt[0] = abs(target_v - nv) / max(target_v, 1.0);
    mt[1] = clamp(nv / max(target_v, 1.0), 0.0, 1.0);
    mt[4] = nv;
    mt[5] = na;
    mt[6] = norm;
    mt[7] = lz / max(norm, 1e-3);
    // a pulse when another vortex has come in
    let before = f32(atomicLoad(&red[8]));
    mt[3] = select(mt[3] * 0.9, 1.0, nv > before);
    atomicStore(&red[8], i32(nv));
    for (var j = 0u; j < 4u; j++) { atomicStore(&red[j], 0); }
}
