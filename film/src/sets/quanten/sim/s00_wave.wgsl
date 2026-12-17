// QUANTEN's GPU Schrodinger engine (s00.rs drives it): psi on an NX x NY
// grid (hbar = m = dx = 1), advanced by the split-step Fourier method:
// each step the kinetic factor exp(-i k^2 h / 2) in momentum space, then
// the potential exp(-i V dt) and the walls / absorbers (a mask) in real
// space. Every FFT is one workgroup's, in shared memory: a row pass takes a
// row from (kx, y) to (x, y), applies V and the mask, measures, shows and
// goes back; a column pass takes a column of (kx, y) through ky and back.
// psi is kept between passes in the (kx, y) domain.
// The scene's part (prefixed, before this) defines NX NY LX LY and:
//   fn zpsi0(x, y) -> vec2   the state at the start (real space)
//   fn zvm(x, y) -> vec2     (V dt, mask) of a cell
//   fn zref(x, y) -> vec2    a state to overlap with (rows slot 5, 6)
//   fn zcell(x, y, before, after) -> after   anything else a cell does on a step
//   fn zshow(x, y, p) -> vec2       what is drawn: (density, phase)
//   fn zmeasure(tot: array<f32, 8>) the metrics, from the sums of all rows
// and may add entries of its own on the same bindings.

const HDR: u32 = 64u;
@group(0) @binding(0) var<storage, read_write> psi: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> vm: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read_write> rf: array<vec2<f32>>;
@group(0) @binding(3) var<storage, read_write> st: array<f32>;
@group(0) @binding(4) var<storage, read_write> mt: array<f32>;
@group(0) @binding(5) var<storage, read_write> prm: array<f32>;
@group(0) @binding(6) var<storage, read_write> aux: array<atomic<u32>>;
@group(0) @binding(7) var<storage, read_write> rows: array<f32>;
fn touch() { _ = psi[0]; _ = vm[0]; _ = rf[0]; _ = st[0]; _ = mt[0]; _ = prm[0]; _ = atomicLoad(&aux[0]); _ = rows[0]; }

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
fn cexpi(a: f32) -> vec2<f32> { return vec2<f32>(cos(a), sin(a)); }
fn conj(a: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x, -a.y); }
fn brev(i: u32, bits: u32) -> u32 { return reverseBits(i) >> (32u - bits); }
fn kbin(m: u32, n: u32) -> f32 {
    var mm = f32(m);
    if (m >= n / 2u) { mm = f32(m) - f32(n); }
    return 6.2831853 * mm / f32(n);
}
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }

var<workgroup> sh: array<vec2<f32>, 512>;
var<workgroup> red0: array<vec4<f32>, 256>;
var<workgroup> red1: array<vec4<f32>, 256>;

// A radix-2 FFT of sh[0..NX) (loaded bit-reversed), sign -1 forward.
fn fft_x(lid: u32, sgn: f32) {
    for (var s = 1u; s <= LX; s++) {
        let half = 1u << (s - 1u);
        if (lid < NX / 2u) {
            let g = lid / half;
            let k = lid % half;
            let i0 = g * half * 2u + k;
            let i1 = i0 + half;
            let w = cexpi(sgn * 3.14159265 * f32(k) / f32(half));
            let t = cmul(w, sh[i1]);
            let u = sh[i0];
            sh[i0] = u + t;
            sh[i1] = u - t;
        }
        workgroupBarrier();
    }
}
fn fft_y(lid: u32, sgn: f32) {
    for (var s = 1u; s <= LY; s++) {
        let half = 1u << (s - 1u);
        if (lid < NY / 2u) {
            let g = lid / half;
            let k = lid % half;
            let i0 = g * half * 2u + k;
            let i1 = i0 + half;
            let w = cexpi(sgn * 3.14159265 * f32(k) / f32(half));
            let t = cmul(w, sh[i1]);
            let u = sh[i0];
            sh[i0] = u + t;
            sh[i1] = u - t;
        }
        workgroupBarrier();
    }
}

// The start: psi, the potential and mask, the reference cleared.
@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NX * NY) { return; }
    let x = i % NX;
    let y = i / NX;
    psi[i] = zpsi0(x, y);
    vm[i] = zvm(x, y);
    rf[i] = vec2<f32>(0.0);
}

// Real space to (kx, y), once at the start.
@compute @workgroup_size(256)
fn rowfwd(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    touch();
    let y = wid.x;
    for (var x = lid; x < NX; x += 256u) { sh[brev(x, LX)] = psi[y * NX + x]; }
    workgroupBarrier();
    fft_x(lid, -1.0);
    for (var x = lid; x < NX; x += 256u) { psi[y * NX + x] = sh[x]; }
}

// The reference keeps psi as it is now (the title's spectrum).
@compute @workgroup_size(256)
fn keep(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < NX * NY) { rf[i] = psi[i]; }
}

fn row_body(y: u32, lid: u32, step: bool) {
    for (var x = lid; x < NX; x += 256u) { sh[brev(x, LX)] = psi[y * NX + x]; }
    workgroupBarrier();
    fft_x(lid, 1.0);
    var a0 = vec4<f32>(0.0);
    var a1 = vec4<f32>(0.0);
    var keep0 = vec2<f32>(0.0);
    var keep1 = vec2<f32>(0.0);
    for (var q = 0u; q < 2u; q++) {
        let x = lid + q * 256u;
        if (x < NX) {
            let b = sh[x] / f32(NX);
            var a = b;
            if (step) {
                let v = vm[y * NX + x];
                a = cmul(b, cexpi(-v.x)) * v.y;
                a = zcell(x, y, b, a);
            }
            if (q == 0u) { keep0 = a; } else { keep1 = a; }
            let d = zshow(x, y, a);
            let at = HDR + 2u * (y * NX + x);
            st[at] = d.x;
            st[at + 1u] = d.y;
            let n = dot(a, a);
            let fx = f32(x);
            let fy = f32(y);
            let c = cmul(conj(zref(x, y)), a);
            a0 += vec4<f32>(n, n * fx, n * fy, n * fx * fx);
            a1 += vec4<f32>(n * fy * fy, c.x, c.y, d.x);
        }
    }
    red0[lid] = a0;
    red1[lid] = a1;
    workgroupBarrier();
    if (lid < NX) { sh[brev(lid, LX)] = keep0; }
    if (lid + 256u < NX) { sh[brev(lid + 256u, LX)] = keep1; }
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (lid < s) {
            red0[lid] += red0[lid + s];
            red1[lid] += red1[lid + s];
        }
        workgroupBarrier();
    }
    if (lid == 0u) {
        let r0 = red0[0];
        let r1 = red1[0];
        rows[y * 8u] = r0.x; rows[y * 8u + 1u] = r0.y; rows[y * 8u + 2u] = r0.z; rows[y * 8u + 3u] = r0.w;
        rows[y * 8u + 4u] = r1.x; rows[y * 8u + 5u] = r1.y; rows[y * 8u + 6u] = r1.z; rows[y * 8u + 7u] = r1.w;
    }
    fft_x(lid, -1.0);
    if (step) {
        for (var x = lid; x < NX; x += 256u) { psi[y * NX + x] = sh[x]; }
    }
}

// One real-space half of a step: V, the mask, the measures, the picture.
@compute @workgroup_size(256)
fn row(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    touch();
    row_body(wid.x, lid, true);
}
// Only shows and measures (the title).
@compute @workgroup_size(256)
fn rowshow(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    touch();
    row_body(wid.x, lid, false);
}

fn col_body(x: u32, lid: u32, fromref: bool) {
    for (var y = lid; y < NY; y += 256u) {
        var v = psi[y * NX + x];
        if (fromref) { v = rf[y * NX + x]; }
        sh[brev(y, LY)] = v;
    }
    workgroupBarrier();
    fft_y(lid, -1.0);
    let h = prm[2];
    let kx = kbin(x, NX);
    var k0 = vec2<f32>(0.0);
    var k1 = vec2<f32>(0.0);
    if (lid < NY) {
        let ky = kbin(lid, NY);
        k0 = cmul(sh[lid], cexpi(-0.5 * (kx * kx + ky * ky) * h));
    }
    if (lid + 256u < NY) {
        let ky = kbin(lid + 256u, NY);
        k1 = cmul(sh[lid + 256u], cexpi(-0.5 * (kx * kx + ky * ky) * h));
    }
    workgroupBarrier();
    if (lid < NY) { sh[brev(lid, LY)] = k0; }
    if (lid + 256u < NY) { sh[brev(lid + 256u, LY)] = k1; }
    workgroupBarrier();
    fft_y(lid, 1.0);
    for (var y = lid; y < NY; y += 256u) { psi[y * NX + x] = sh[y] / f32(NY); }
}

// The kinetic part of a step (h = dt), a column at a time.
@compute @workgroup_size(256)
fn col(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    touch();
    col_body(wid.x, lid, false);
}
// psi = the reference evolved freely for h (the title's exact evolution).
@compute @workgroup_size(256)
fn colref(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    touch();
    col_body(wid.x, lid, true);
}

var<workgroup> tot8: array<f32, 8>;
// The sums of all rows, then the scene's metrics.
@compute @workgroup_size(256)
fn measure(@builtin(local_invocation_index) lid: u32) {
    touch();
    if (lid < 8u) {
        var s = 0.0;
        for (var y = 0u; y < NY; y++) { s += rows[y * 8u + lid]; }
        tot8[lid] = s;
        st[lid] = s;
    }
    workgroupBarrier();
    if (lid == 0u) {
        var t: array<f32, 8>;
        for (var k = 0u; k < 8u; k++) { t[k] = tot8[k]; }
        zmeasure(t);
    }
}
