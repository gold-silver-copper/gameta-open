// Scene 03 (kasten) on the GPU engine (s00_wave.wgsl): a particle in a
// stadium (Bunimovich's billiard: two half circles joined by straight
// walls, hard walls, classically chaotic), a packet launched along the
// long axis. Only some energies are allowed: the autocorrelation
// C(tau) = <psi(0)|psi(tau)> is Fourier transformed as it runs (the
// spectral method of Feit, Fleck and Steiger), and its lines sharpen as
// time goes on. Then the strongest line is picked and the motion is
// filtered at its energy, psi_E = sum psi(tau) e^{i E tau}: the stationary
// state crystallises out of the chaos.
// aux: 513 the step clock. gstate header: 20 picked, 21 E*, 22 its step,
// 13 the shown density's running scale. extra: [0, 1024) S(E) (re, im),
// [1024, 1536) |S| (peak 1).

const CX: f32 = 256.0;
const CY: f32 = 128.0;
const SA: f32 = 70.0;
const SR: f32 = 60.0;
const X0: f32 = 206.0;
const SIG: f32 = 22.0;
const K0: f32 = 0.32;
const E0: f32 = 0.0512;
const EW: f32 = 0.016;
const NB: u32 = 512u;

fn zin(x: f32, y: f32) -> f32 {
    let q = vec2<f32>(max(abs(x - CX) - SA, 0.0), y - CY);
    return length(q) - SR;
}
fn zpsi0(x: u32, y: u32) -> vec2<f32> {
    let dx = f32(x) - X0;
    let dy = f32(y) - CY - 6.0;
    let a = inverseSqrt(6.2831853 * SIG * SIG) * exp(-(dx * dx + dy * dy) / (4.0 * SIG * SIG));
    let m = select(0.0, 1.0, zin(f32(x), f32(y)) < 0.0);
    return cexpi(K0 * dx) * a * m;
}
fn zvm(x: u32, y: u32) -> vec2<f32> {
    return vec2<f32>(0.0, select(0.0, 1.0, zin(f32(x), f32(y)) < 0.0));
}
fn zref(x: u32, y: u32) -> vec2<f32> { return zpsi0(x, y); }
fn zcell(x: u32, y: u32, b: vec2<f32>, a: vec2<f32>) -> vec2<f32> {
    if (st[20] > 0.5) {
        let n = f32(atomicLoad(&aux[513]));
        let i = y * NX + x;
        rf[i] += cmul(a, cexpi(st[21] * n * prm[2]));
    }
    return a;
}
fn zshow(x: u32, y: u32, p: vec2<f32>) -> vec2<f32> {
    let f = prm[9];
    let r = rf[y * NX + x];
    let n = max(f32(atomicLoad(&aux[513])) - st[22], 1.0);
    let rho = mix(dot(p, p), dot(r, r) / (n * n) * prm[10], f);
    let ph = select(atan2(p.y, p.x), atan2(r.y, r.x), f > 0.5);
    return vec2<f32>(rho / max(st[13], 1e-30) * prm[7], ph);
}
fn zmeasure(t: array<f32, 8>) {
    // the shown density's scale: its mean over the stadium kept near 1
    let area = 4.0 * SA * SR + 3.14159265 * SR * SR;
    var s = st[13];
    if (s <= 0.0) { s = 1.0 / area; }
    st[13] = s * clamp(t[7] / (area * prm[7]), 0.2, 5.0);
    let c = vec2<f32>(t[5], t[6]);
    mt[0] = 1.0 - dot(c, c) / max(t[0] * t[0], 1e-20);
    mt[1] = st[23];
    mt[2] = f32(atomicLoad(&aux[513]));
    mt[3] = prm[11];
    mt[4] = st[20];
    mt[5] = st[21];
    mt[6] = t[0];
    mt[7] = dot(c, c);
}

var<workgroup> cs2: array<vec2<f32>, 256>;
// After each step: C(tau) from the rows, into the running spectrum.
@compute @workgroup_size(256)
fn corr(@builtin(local_invocation_index) lid: u32) {
    touch();
    var c = vec2<f32>(0.0);
    for (var y = lid; y < NY; y += 256u) { c += vec2<f32>(rows[y * 8u + 5u], rows[y * 8u + 6u]); }
    cs2[lid] = c;
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (lid < s) { cs2[lid] += cs2[lid + s]; }
        workgroupBarrier();
    }
    let cc = cs2[0];
    let n = atomicLoad(&aux[513]);
    let tau = f32(n) * prm[2];
    for (var j = lid; j < NB; j += 256u) {
        let e = E0 - EW + 2.0 * EW * (f32(j) + 0.5) / f32(NB);
        let z = cmul(cc, cexpi(e * tau));
        st[EXTRA + 2u * j] += z.x;
        st[EXTRA + 2u * j + 1u] += z.y;
    }
    workgroupBarrier();
    if (lid == 0u) { atomicAdd(&aux[513], 1u); }
}

var<workgroup> pk: array<vec2<f32>, 256>;
// After each frame: |S| for the picture, and the strongest line picked.
@compute @workgroup_size(256)
fn spec(@builtin(local_invocation_index) lid: u32) {
    touch();
    var best = vec2<f32>(0.0, 0.0);
    for (var j = lid; j < NB; j += 256u) {
        let v = length(vec2<f32>(st[EXTRA + 2u * j], st[EXTRA + 2u * j + 1u]));
        if (v > best.x) { best = vec2<f32>(v, f32(j)); }
    }
    pk[lid] = best;
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (lid < s && pk[lid + s].x > pk[lid].x) { pk[lid] = pk[lid + s]; }
        workgroupBarrier();
    }
    let top = max(pk[0].x, 1e-20);
    for (var j = lid; j < NB; j += 256u) {
        let v = length(vec2<f32>(st[EXTRA + 2u * j], st[EXTRA + 2u * j + 1u]));
        st[EXTRA + 1024u + j] = v / top;
    }
    if (lid == 0u) {
        if (prm[8] > 0.5 && st[20] < 0.5) {
            st[20] = 1.0;
            st[21] = E0 - EW + 2.0 * EW * (pk[0].y + 0.5) / f32(NB);
            st[22] = f32(atomicLoad(&aux[513]));
            st[24] = pk[0].y;
        }
        // how sharp the spectrum is: the share of bins above half the peak
        var wide = 0.0;
        for (var j = 0u; j < NB; j++) { wide += select(0.0, 1.0, st[EXTRA + 1024u + j] > 0.5); }
        st[23] = 1.0 - wide / f32(NB);
    }
}
