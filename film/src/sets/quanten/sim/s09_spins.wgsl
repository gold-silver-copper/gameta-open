// Scene 09 (qubit): 262,144 qubits on one Bloch sphere: a Hahn spin echo.
// Each qubit's Bloch vector turns under its own Hamiltonian in the frame
// rotating with the drive, H = (delta_i sigma_z + Omega(t) sigma_x) / 2 (an
// exact rotation about (Omega, 0, delta_i) by |.| dt each segment), delta_i
// Gaussian (an inhomogeneous field), plus phase noise (random kicks about
// z, variance 2 dt / T2: true decoherence, which no echo undoes). A
// measurement in z: each qubit to |0> with probability (1 + z) / 2.
//
// spins: (x, y, z, delta). state (gstate): [0..8) the camera (eye, fov,
// at, 0); [8..12) the mean Bloch vector M (x, y, z, |M|); from HIST 256
// samples of |M_xy| over the shot; from IMG the picture, 3 u32 a pixel.
// par: [segments, step, measure (1 on the frame it happens), 0, cam[8],
// then (dt, Omega) x 16].

const N: u32 = 262144u;
const HIST: u32 = 16u;
const IMG: u32 = 512u;
const PW: u32 = 960u;
const PH: u32 = 540u;

@group(0) @binding(0) var<storage, read_write> sp: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> par: array<f32>;
@group(0) @binding(2) var<storage, read_write> part: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> mt: array<f32>;
@group(0) @binding(4) var<storage, read_write> st: array<atomic<u32>>;
fn touch() { _ = sp[0]; _ = par[0]; _ = part[0]; _ = mt[0]; _ = atomicLoad(&st[0]); }

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }
fn gau(a: u32, b: u32) -> f32 {
    let u1 = max(rnd(a, b), 1e-7);
    let u2 = rnd(a, b + 7919u);
    return sqrt(-2.0 * log(u1)) * cos(6.2831853 * u2);
}
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }

const SIGMA: f32 = 1.06;
const T2: f32 = 60.0;

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    sp[i] = vec4<f32>(0.0, 0.0, 1.0, SIGMA * gau(i, 1u));
}

fn rot(v: vec3<f32>, n: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return v * c + cross(n, v) * s + n * dot(n, v) * (1.0 - c);
}

@compute @workgroup_size(256)
fn evolve(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    var s = sp[i];
    var v = s.xyz;
    let segs = u32(par[0]);
    let step = u32(par[1]);
    for (var k = 0u; k < min(segs, 16u); k++) {
        let dt = par[12u + 2u * k];
        let om = par[13u + 2u * k];
        let w = vec3<f32>(om, 0.0, s.w);
        let lw = length(w);
        if (lw > 1e-6) { v = rot(v, w / lw, lw * dt); }
        // decoherence: a random kick of the phase
        let kick = gau(i, step * 16u + k + 99u) * sqrt(2.0 * dt / T2);
        v = rot(v, vec3<f32>(0.0, 0.0, 1.0), kick);
    }
    // the measurement: Born's rule
    if (par[2] > 0.5) {
        let p0 = 0.5 * (1.0 + v.z);
        v = select(vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 0.0, 1.0), rnd(i, 7777u) < p0);
    }
    sp[i] = vec4<f32>(normalize(v), s.w);
}

var<workgroup> ws: array<vec4<f32>, 256>;

@compute @workgroup_size(256)
fn sum(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    var a = vec4<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        a += vec4<f32>(sp[wg.x * 1024u + k * 256u + li].xyz, select(0.0, 1.0, sp[wg.x * 1024u + k * 256u + li].z < 0.0));
    }
    ws[li] = a;
    workgroupBarrier();
    for (var h = 128u; h > 0u; h >>= 1u) {
        if (li < h) { ws[li] += ws[li + h]; }
        workgroupBarrier();
    }
    if (li == 0u) { part[wg.x] = ws[0]; }
}

@compute @workgroup_size(256)
fn total(@builtin(local_invocation_index) li: u32) {
    touch();
    ws[li] = part[li];
    workgroupBarrier();
    for (var h = 128u; h > 0u; h >>= 1u) {
        if (li < h) { ws[li] += ws[li + h]; }
        workgroupBarrier();
    }
    if (li == 0u) {
        let m = ws[0].xyz / f32(N);
        let lm = length(m);
        let mxy = length(m.xy);
        atomicStore(&st[8u], bitcast<u32>(m.x));
        atomicStore(&st[9u], bitcast<u32>(m.y));
        atomicStore(&st[10u], bitcast<u32>(m.z));
        atomicStore(&st[11u], bitcast<u32>(lm));
        let slot = u32(clamp(par[3], 0.0, 255.0));
        atomicStore(&st[HIST + slot], bitcast<u32>(mxy));
        mt[0] = 1.0 - lm;
        mt[1] = lm;
        mt[4] = mxy;
        mt[5] = m.z;
        mt[7] = ws[0].w / f32(N);
    }
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) { atomicStore(&st[IMG + i], 0u); }
    // the camera, from the parameters
    if (i < 8u) { atomicStore(&st[i], bitcast<u32>(par[4u + i])); }
}

fn putpx(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 3u;
    let q = vec3<u32>(min(c * 65536.0, vec3<f32>(1e7)));
    if (q.x + q.y + q.z == 0u) { return; }
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}

fn hue(h: f32) -> vec3<f32> {
    return clamp(abs(fract(h + vec3<f32>(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Every qubit into the picture the camera sees, a point on the sphere of
// radius R round CEN, coloured by its detuning.
const R: f32 = 2.4;
const CEN: vec3<f32> = vec3<f32>(0.0, 2.7, 0.0);

var<workgroup> wbase: atomic<i32>;
var<workgroup> wacc: array<atomic<u32>, 12>;

// Every qubit into the picture the camera sees, a point on the sphere of
// radius R round CEN, coloured by its detuning. Points sharing the
// workgroup leader's pixels (the pole, the echo: all of them) are summed in
// workgroup memory first, so a quarter million don't queue on one address.
@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    let i = id.x;
    if (li == 0u) { atomicStore(&wbase, -1); }
    if (li < 12u) { atomicStore(&wacc[li], 0u); }
    workgroupBarrier();
    var key = -2;
    var col = vec3<f32>(0.0);
    var fr = vec2<f32>(0.0);
    var x = 0;
    var y = 0;
    if (i < N) {
        let eye = vec3<f32>(par[4], par[5], par[6]);
        let at = vec3<f32>(par[8], par[9], par[10]);
        let fw = normalize(at - eye);
        let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
        let up = cross(rt, fw);
        let f = 0.5 / tan(par[7] * 0.5);
        let s = sp[i];
        // Bloch (x, y, z) -> world (x, z up, -y): z is up
        let w = CEN + vec3<f32>(s.x, s.z, -s.y) * R;
        let p = w - eye;
        let z = dot(p, fw);
        let uv = vec2<f32>(dot(p, rt), dot(p, up)) * f / max(z, 1e-3);
        let px = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH));
        if (z > 0.1 && px.x > -2.0 && px.y > -2.0 && px.x < f32(PW) + 2.0 && px.y < f32(PH) + 2.0) {
            // behind the sphere's middle (as the camera sees it): through glass, dimmer
            let behind = dot(w - CEN, normalize(eye - CEN));
            let dim = mix(0.45, 1.0, smoothstep(-0.6, 0.3, behind / R));
            let h = clamp(0.5 + s.w / (SIGMA * 2.6), 0.0, 1.0);
            col = mix(hue(0.0 + h * 0.78), vec3<f32>(1.0), 0.12) * 0.012 * dim;
            let fl = floor(px - 0.5);
            fr = px - 0.5 - fl;
            x = i32(fl.x);
            y = i32(fl.y);
            key = (y + 4) * 2048 + x + 4;
        }
    }
    if (li == 0u) { atomicStore(&wbase, key); }
    workgroupBarrier();
    let lead = atomicLoad(&wbase);
    let wts = vec4<f32>((1.0 - fr.x) * (1.0 - fr.y), fr.x * (1.0 - fr.y), (1.0 - fr.x) * fr.y, fr.x * fr.y);
    if (key >= 0 && key == lead) {
        for (var k = 0u; k < 4u; k++) {
            let q = vec3<u32>(min(col * wts[k] * 65536.0, vec3<f32>(1e7)));
            atomicAdd(&wacc[k * 3u], q.x);
            atomicAdd(&wacc[k * 3u + 1u], q.y);
            atomicAdd(&wacc[k * 3u + 2u], q.z);
        }
    } else if (key >= 0) {
        putpx(x, y, col * wts.x);
        putpx(x + 1, y, col * wts.y);
        putpx(x, y + 1, col * wts.z);
        putpx(x + 1, y + 1, col * wts.w);
    }
    workgroupBarrier();
    if (li < 4u && lead >= 0) {
        let lx = lead % 2048 - 4 + i32(li & 1u);
        let ly = lead / 2048 - 4 + i32(li >> 1u);
        if (lx >= 0 && ly >= 0 && lx < i32(PW) && ly < i32(PH)) {
            let at = IMG + (u32(ly) * PW + u32(lx)) * 3u;
            for (var c = 0u; c < 3u; c++) {
                let v = atomicLoad(&wacc[li * 3u + c]);
                if (v > 0u) { atomicAdd(&st[at + c], v); }
            }
        }
    }
}
