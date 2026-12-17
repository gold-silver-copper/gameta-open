// Scene 11 (finale): a pull-back across every scale, each layer a real
// computation on the GPU, drawn at its own scale 10^(Z - zoom):
//  - the pulsar (scene 10's, drawn in the fragment shader);
//  - its galaxy: 131,072 stars orbiting in a flattened logarithmic halo
//    (flat rotation curve), stirred by a two-armed spiral density wave
//    turning at its own pattern speed: the arms are where orbits crowd;
//  - the cosmic web: 64^3 = 262,144 particles moved by the Zel'dovich
//    approximation x = q - D(t) grad Phi(q), Phi a Gaussian random field
//    (96 plane waves, scale-invariant with a CDM-like turnover); density
//    is 1 / |det(I - D Hessian Phi)|, so sheets, filaments and knots
//    light up as they form;
//  - the last scattering surface (fragment shader): the same Phi seen on a
//    sphere round us, its temperature dT/T = -Phi/3 (Sachs-Wolfe): the
//    seeds of the web, on the sky.
// A, V: the stars (pos, vel), then the web's lattice points q and grad
//   Phi at q. X: the waves [kx, ky, kz, phase] x NW, amplitude [AMP..].

const NG: u32 = 131072u;
const NW3: u32 = 262144u;
const NW: u32 = 96u;
const AMP: u32 = 384u;
const HES: u32 = 512u;
// the picture's extra: the waves for the CMB [kx, ky, kz, phase*] x NW
const EXO: u32 = 2073664u;

fn kscale(z: f32, zl: f32) -> f32 { return pow(10.0, zl - z); }

fn spiral(p: vec3<f32>, t: f32) -> f32 {
    let R = length(p.xz) + 1e-3;
    let ph = atan2(p.z, p.x);
    let env = R * R / (R * R + 0.04) * exp(-R * 0.8);
    return -0.05 * env * cos(2.0 * (ph - 0.55 * t) + log(R) / tan(0.32));
}
fn gacc(p: vec3<f32>, t: f32) -> vec3<f32> {
    let q2 = 0.12;
    let d = p.x * p.x + p.y * p.y / q2 + p.z * p.z + 0.0025;
    var a = -vec3<f32>(p.x, p.y / q2, p.z) / d;
    let e = 0.004;
    let s0 = spiral(p, t);
    a -= vec3<f32>(spiral(p + vec3<f32>(e, 0.0, 0.0), t) - s0, 0.0, spiral(p + vec3<f32>(0.0, 0.0, e), t) - s0) / e;
    return a;
}

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i == 0u) {
        for (var w = 0u; w < NW; w++) {
            let dir = normalize(vec3<f32>(gss(w, 1u), gss(w, 2u), gss(w, 3u)) + vec3<f32>(1e-4));
            let k = KPI * pow(10.0, rnd(w, 4u) * 0.9);
            let ph = rnd(w, 5u) * KTAU;
            let amp = 0.022 * gss(w, 6u) / (1.0 + pow(k / (3.0 * KPI), 2.0));
            X[w * 4u] = dir.x * k;
            X[w * 4u + 1u] = dir.y * k;
            X[w * 4u + 2u] = dir.z * k;
            X[w * 4u + 3u] = ph;
            X[AMP + w] = amp;
            hput(EXO + w * 4u, dir.x * k);
            hput(EXO + w * 4u + 1u, dir.y * k);
            hput(EXO + w * 4u + 2u, dir.z * k);
            hput(EXO + w * 4u + 3u, ph);
            hput(EXO + 384u + w, amp);
        }
    }
    if (i < NG) {
        // an exponential disc (scale 0.28) on circular orbits, a bulge
        var p = vec3<f32>(0.0);
        var v = vec3<f32>(0.0);
        if (rnd(i, 10u) < 0.14) {
            p = vec3<f32>(gss(i, 11u), gss(i, 12u) * 0.6, gss(i, 13u)) * 0.07;
            v = vec3<f32>(gss(i, 14u), gss(i, 15u), gss(i, 16u)) * 0.45;
        } else {
            let R = -0.28 * log(max(rnd(i, 17u) * rnd(i, 18u), 1e-6)) + 0.03;
            let a = rnd(i, 19u) * KTAU;
            p = vec3<f32>(R * cos(a), gss(i, 20u) * 0.012, R * sin(a));
            let vc = R / sqrt(R * R + 0.0025);
            v = vec3<f32>(-sin(a), 0.0, cos(a)) * vc + vec3<f32>(gss(i, 21u), gss(i, 22u) * 0.3, gss(i, 23u)) * 0.06;
        }
        A[i] = vec4<f32>(p, rnd(i, 24u));
        V[i] = vec4<f32>(v, 0.0);
    }
}

// The web's lattice: q, and grad Phi at q, kept (the Zel'dovich move is
// then a line in D).
@compute @workgroup_size(256)
fn lattice(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NW3) { return; }
    let q = (vec3<f32>(f32(i % 64u), f32((i / 64u) % 64u), f32(i / 4096u)) + 0.5) / 32.0 - 1.0;
    var g = vec3<f32>(0.0);
    for (var w = 0u; w < NW; w++) {
        let k = vec3<f32>(X[w * 4u], X[w * 4u + 1u], X[w * 4u + 2u]);
        g -= k * X[AMP + w] * sin(dot(k, q) + X[w * 4u + 3u]);
    }
    var h = array<f32, 6>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (var w = 0u; w < NW; w++) {
        let kk = vec3<f32>(X[w * 4u], X[w * 4u + 1u], X[w * 4u + 2u]);
        let c = -X[AMP + w] * cos(dot(kk, q) + X[w * 4u + 3u]);
        h[0] += kk.x * kk.x * c;
        h[1] += kk.y * kk.y * c;
        h[2] += kk.z * kk.z * c;
        h[3] += kk.x * kk.y * c;
        h[4] += kk.x * kk.z * c;
        h[5] += kk.y * kk.z * c;
    }
    for (var j = 0u; j < 6u; j++) { X[HES + i * 6u + j] = h[j]; }
    A[NG + i] = vec4<f32>(q, 0.0);
    V[NG + i] = vec4<f32>(g, 0.0);
}

@compute @workgroup_size(256)
fn galaxy(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NG) { return; }
    let z = P[11];
    let k = kscale(z, 16.5);
    let dt = P[9];
    let tg = P[13];
    var p = A[i].xyz;
    var v = V[i].xyz;
    for (var s = 0u; s < 3u; s++) {
        v += gacc(p, tg + f32(s) * dt / 3.0) * dt / 3.0;
        p += v * dt / 3.0;
    }
    A[i] = vec4<f32>(p, A[i].w);
    V[i] = vec4<f32>(v, 0.0);
    if (k > 3000.0 || k < 0.002) { return; }
    // where the pulsar is: the galaxy slides from it to its own middle
    let g0 = vec3<f32>(0.42, 0.0, 0.18);
    let anchor = g0 * (1.0 - smoothstep(13.5, 16.3, z));
    let wp = (p - anchor) * k;
    let c = cam();
    // in the arms (the spiral's trough) stars are young: blue-white, with
    // pink HII; elsewhere old and gold
    let arm = smoothstep(0.0, -0.025, spiral(p, tg)) * step(0.08, length(p.xz));
    let w = A[i].w;
    var col = mix(vec3<f32>(1.0, 0.78, 0.5), vec3<f32>(0.6, 0.75, 1.0), arm * step(0.5, w));
    if (arm > 0.5 && w < 0.06) { col = vec3<f32>(1.0, 0.35, 0.55) * 2.0; }
    let bright = (0.012 + 0.02 * arm) * min(1.0, 2.5 / max(k, 0.3)) * smoothstep(0.002, 0.03, k) * P[14];
    splat(c, wp, col * bright, 0.0, 0.004 * k);
}

@compute @workgroup_size(256)
fn web(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NW3) { return; }
    let z = P[11];
    let k = kscale(z, 20.6);
    if (k > 400.0 || k < 0.003) { return; }
    let D = P[12];
    let q = A[NG + i].xyz;
    let g = V[NG + i].xyz;
    var x = q - D * g;
    // the density: 1 / |det(I - D H)|, H the Hessian of Phi at q
    let b = HES + i * 6u;
    let h = mat3x3<f32>(vec3<f32>(X[b], X[b + 3u], X[b + 4u]), vec3<f32>(X[b + 3u], X[b + 1u], X[b + 5u]), vec3<f32>(X[b + 4u], X[b + 5u], X[b + 2u]));
    let m = mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0)) - h * D;
    let rho = 1.0 / max(abs(determinant(m)), 0.05);
    let c = cam();
    let wp = x * k;
    let hot = smoothstep(1.5, 12.0, rho);
    let col = mix(vec3<f32>(0.25, 0.35, 0.9), vec3<f32>(1.0, 0.75, 0.55), hot) * (0.016 + 0.15 * min(rho, 12.0) / 12.0);
    let fade = smoothstep(0.003, 0.05, k) * smoothstep(400.0, 20.0, k) * P[15];
    splat(c, wp, col * fade, 0.0, 0.006 * k);
}
