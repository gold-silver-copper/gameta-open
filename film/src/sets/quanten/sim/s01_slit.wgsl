// Scene 01 (doppelspalt) on the GPU engine (s00_wave.wgsl): one particle's
// wave, a steady beam (wavelength 8 cells, driven by a monochromatic
// line source: each particle in the same state), through two slits in a
// wall (a mask: psi is zero inside it), on to an absorbing screen. What the
// screen absorbs, column by column, is where the particle can be found
// there (the flux into it); single detections are drawn
// from it (Born's rule) and land on the screen one by one.
// aux: [0, 512) absorbed per column (fixed point FIX), 512 hits so far,
// from 1024 the screen's hit counts 512 (x) x 128 (height).
// gstate extra: hit counts as floats, the absorbed curve (peak 1) at
// 65536, the last 16 hits (x, height, index, 0) at 66048.

const FIX: f32 = 4.0e4;
const Y0: f32 = 70.0;
const SY: f32 = 26.0;
const SX: f32 = 48.0;
const K0: f32 = 0.785398;
const WALL0: u32 = 164u;
const WALL1: u32 = 172u;
const SLIT: f32 = 26.0;
const SW: f32 = 5.0;
const SCREEN: u32 = 420u;

fn zpsi0(x: u32, y: u32) -> vec2<f32> {
    let dx = f32(x) - 256.0;
    let dy = f32(y) - Y0;
    return vec2<f32>(0.0);
}
fn zvm(x: u32, y: u32) -> vec2<f32> {
    var m = 1.0;
    let fx = f32(x);
    let fy = f32(y);
    if (y >= WALL0 && y < WALL1) {
        let d = min(abs(fx - 256.0 - SLIT), abs(fx - 256.0 + SLIT));
        if (d > SW) { m = 0.0; }
    }
    // absorbers: the screen ahead, the back, the sides
    let s = clamp((fy - f32(SCREEN)) / 30.0, 0.0, 1.0);
    let b = clamp((24.0 - fy) / 24.0, 0.0, 1.0);
    let e = clamp((abs(fx - 256.0) - 220.0) / 36.0, 0.0, 1.0);
    m *= (1.0 - 0.35 * s * s) * (1.0 - 0.06 * b * b) * (1.0 - 0.06 * e * e);
    return vec2<f32>(0.0, m);
}
fn zref(x: u32, y: u32) -> vec2<f32> { return vec2<f32>(0.0); }
fn zcell(x: u32, y: u32, b: vec2<f32>, a: vec2<f32>) -> vec2<f32> {
    let n = atomicLoad(&aux[513]);
    if (y >= SCREEN) {
        let d = max(dot(b, b) - dot(a, a), 0.0) * FIX;
        let q = u32(floor(d + rnd(y * NX + x, n + 17u)));
        if (q > 0u) { atomicAdd(&aux[x], q); }
    }
    // the source: a line across the beam, driven at E = k0^2 / 2 (it sends
    // the same wave forward and back; the back one dies in the absorber)
    let dy = f32(y) - Y0;
    if (abs(dy) < 12.0) {
        let tau = f32(n) * prm[2];
        let dx = f32(x) - 256.0;
        let on = smoothstep(0.0, 60.0, tau);
        let g = exp(-dx * dx / (2.0 * SX * SX) - dy * dy / (2.0 * 9.0)) * on * prm[2] * 0.1;
        return a + cexpi(-0.5 * K0 * K0 * tau - 1.5707963) * g;
    }
    return a;
}
fn zshow(x: u32, y: u32, p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(p, p) * prm[7], atan2(p.y, p.x));
}
fn zmeasure(t: array<f32, 8>) {
    var abs_ = 0.0;
    for (var x = 0u; x < 512u; x++) { abs_ += f32(atomicLoad(&aux[x])); }
    let hits = f32(atomicLoad(&aux[512]));
    mt[0] = t[0];
    mt[1] = abs_ / FIX;
    mt[2] = hits;
    mt[3] = prm[8];
    mt[4] = hits / 1000.0;
    let k = (u32(max(hits, 1.0)) - 1u) % 16u;
    mt[5] = (st[EXTRA + 66048u + k * 4u] - 256.0) / 16.0;
    mt[6] = st[EXTRA + 66049u + k * 4u];
    mt[7] = abs_ / FIX;
}

var<workgroup> cdf: array<f32, 512>;
var<workgroup> wpeak: f32;

// New detections up to prm[6], each drawn from the absorbed distribution.
@compute @workgroup_size(256)
fn hits(@builtin(local_invocation_index) lid: u32) {
    touch();
    cdf[lid] = f32(atomicLoad(&aux[lid]));
    cdf[lid + 256u] = f32(atomicLoad(&aux[lid + 256u]));
    workgroupBarrier();
    if (lid == 0u) {
        var s = 0.0;
        var pk = 1.0;
        for (var x = 0u; x < 512u; x++) {
            pk = max(pk, cdf[x]);
            s += cdf[x];
            cdf[x] = s;
        }
        wpeak = pk;
    }
    workgroupBarrier();
    let total = cdf[511];
    let have = atomicLoad(&aux[512]);
    let want = min(u32(max(prm[6], 0.0)), have + 8192u);
    if (total > FIX * 0.5) {
        for (var k = have + lid; k < want; k += 256u) {
            let u = rnd(k, 11u) * total;
            var lo = 0u;
            var hi = 511u;
            for (var it = 0; it < 10; it++) {
                if (lo >= hi) { break; }
                let mid = (lo + hi) / 2u;
                if (cdf[mid] > u) { hi = mid; } else { lo = mid + 1u; }
            }
            let fx = f32(lo) + rnd(k, 12u);
            // the height on the screen: the beam's own profile (the slits are long)
            let g = sqrt(-2.0 * log(max(rnd(k, 13u), 1e-6))) * cos(6.2831853 * rnd(k, 14u));
            let h = clamp(0.5 + 0.17 * g, 0.01, 0.99);
            let cy = min(u32(h * 128.0), 127u);
            atomicAdd(&aux[1024u + cy * 512u + lo], 1u);
            if (k + 16u >= want) {
                let at = EXTRA + 66048u + (k % 16u) * 4u;
                st[at] = fx;
                st[at + 1u] = h;
                st[at + 2u] = f32(k);
            }
        }
    }
    workgroupBarrier();
    if (lid == 0u && total > FIX * 0.5) { atomicStore(&aux[512], max(want, have)); }
    let pk = wpeak;
    for (var x = lid; x < 512u; x += 256u) {
        var v = cdf[x];
        if (x > 0u) { v -= cdf[x - 1u]; }
        st[EXTRA + 65536u + x] = v / pk;
    }
    if (lid == 0u) { st[8] = f32(atomicLoad(&aux[512])); }
}

// The screen's counts into the picture.
@compute @workgroup_size(256)
fn cells(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < 65536u) { st[EXTRA + i] = f32(atomicLoad(&aux[1024u + i])); }
}

// The clock: one tick a step.
@compute @workgroup_size(1)
fn tick() {
    touch();
    atomicAdd(&aux[513], 1u);
}
