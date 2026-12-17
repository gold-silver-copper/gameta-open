// Scene 08 (ringe): Saturn's rings, 262,144 ring particles on the GPU
// (Saturn's radius and GM are 1; the rings in the xz plane). Each particle
// orbits Saturn (with its J2 oblateness) and feels five moons on their
// own circular orbits, directly and through Saturn's reflex: Mimas (its
// 2:1 inner Lindblad resonance at 1.94 is the Cassini division's inner
// edge), Janus (whose 7:6 resonance holds the A ring's edge), Pan in the
// Encke gap and the F ring's shepherds Prometheus and Pandora. The moons'
// masses are raised (Mimas x2400, the small ones far more) so their work
// shows in a few dozen orbits. Collisions are a 256 x 512 polar grid:
// each particle relaxes towards its cell's mean velocity, which is what
// lets a resonance's forcing take angular momentum away and open a gap.
// The rings start smooth: no Cassini division, no Encke gap.
// A: position (xz, y the small vertical oscillation), w = albedo;
// V: velocity, w = vertical phase. W: the grid [n, vx, vz] per cell, the
// radial profile from PROF. X: the clock, counters.

const N: u32 = 262144u;
const NRG: i32 = 256;
const NAG: i32 = 512;
const R0: f32 = 1.2;
const R1: f32 = 2.45;
const PROF: u32 = 393216u;
const NPR: u32 = 256u;
const J2: f32 = 0.0163;
const MOMS: f32 = 1024.0;
// the picture's extra: the radial optical depth profile, NPR floats
const EXO: u32 = 2073664u;

struct Moon { a: f32, m: f32, ph: f32 };
fn moon(k: u32) -> Moon {
    switch k {
        case 0u: { return Moon(3.08, 1.6e-4, 0.3); }
        case 1u: { return Moon(2.51, 1.2e-5, 2.1); }
        case 2u: { return Moon(2.218, 1.5e-6, 4.0); }
        case 3u: { return Moon(2.31, 6.0e-7, 1.0); }
        default: { return Moon(2.35, 6.0e-7, 5.2); }
    }
}
fn mpos(k: u32, t: f32) -> vec2<f32> {
    let m = moon(k);
    let n = sqrt((1.0 + 1.5 * J2 / (m.a * m.a)) / (m.a * m.a * m.a));
    let a = m.ph + n * t;
    return vec2<f32>(cos(a), sin(a)) * m.a;
}
fn gcell(p: vec2<f32>) -> i32 {
    let r = length(p);
    let ir = i32(floor((r - R0) / (R1 - R0) * f32(NRG)));
    if (ir < 0 || ir >= NRG) { return -1; }
    let ia = i32(floor((atan2(p.y, p.x) / KTAU + 0.5) * f32(NAG))) % NAG;
    return (ir * NAG + clamp(ia, 0, NAG - 1)) * 3;
}

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    // C ring 1.24-1.53 (thin), B ring 1.53-2.03 (dense), A ring 2.03-2.27,
    // the F ring a thin strand at 2.33: no gaps yet
    let u = rnd(i, 1u);
    var r = 0.0;
    var alb = 0.0;
    if (u < 0.12) { r = mix(1.24, 1.53, rnd(i, 2u)); alb = 0.45; }
    else if (u < 0.70) { r = mix(1.53, 2.03, rnd(i, 2u)); alb = 1.0; }
    else if (u < 0.985) { r = mix(2.03, 2.27, rnd(i, 2u)); alb = 0.8; }
    else { r = 2.33 + gss(i, 3u) * 0.004; alb = 0.9; }
    let a = rnd(i, 4u) * KTAU;
    let vk = sqrt((1.0 + 1.5 * J2 / (r * r)) / r);
    let p = vec2<f32>(cos(a), sin(a)) * r;
    let v = vec2<f32>(-sin(a), cos(a)) * vk * (1.0 + gss(i, 5u) * 0.0004);
    A[i] = vec4<f32>(p.x, gss(i, 6u) * 0.004, p.y, alb * (0.8 + 0.4 * rnd(i, 7u)));
    V[i] = vec4<f32>(v.x, 0.0, v.y, rnd(i, 8u) * KTAU);
}

@compute @workgroup_size(256)
fn grid(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let a = A[i];
    let c = gcell(a.xz);
    let r = length(a.xz);
    let pb = u32(clamp((r - R0) / (R1 - R0), 0.0, 0.9999) * f32(NPR));
    atomicAdd(&W[PROF + pb], 1);
    if (c < 0) { return; }
    // the velocity relative to the local circular orbit
    let v = V[i].xz;
    let k = u32(c);
    atomicAdd(&W[k], 1);
    atomicAdd(&W[k + 1u], i32(clamp(v.x, -2.0, 2.0) * MOMS * 64.0));
    atomicAdd(&W[k + 2u], i32(clamp(v.y, -2.0, 2.0) * MOMS * 64.0));
}

@compute @workgroup_size(256)
fn orbit(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    var a = A[i];
    var vv = V[i];
    var p = a.xz;
    var v = vv.xz;
    let dt = P[9];
    let ns = u32(P[10]);
    let t0 = X[0];
    // collisions: towards the cell's mean motion
    let c = gcell(p);
    if (c >= 0) {
        let k = u32(c);
        let n = f32(atomicLoad(&W[k]));
        if (n > 1.5) {
            let vm = vec2<f32>(f32(atomicLoad(&W[k + 1u])), f32(atomicLoad(&W[k + 2u]))) / (n * MOMS * 64.0);
            v += (vm - v) * min(0.05, 0.004 * n);
        }
    }
    for (var s = 0u; s < 8u; s++) {
        if (s >= ns) { break; }
        let t = t0 + f32(s) * dt;
        let r2 = dot(p, p);
        let r = sqrt(r2);
        var acc = -p / (r2 * r) * (1.0 + 1.5 * J2 / r2);
        for (var k = 0u; k < 5u; k++) {
            let m = moon(k);
            let q = mpos(k, t);
            let d = q - p;
            let d2 = dot(d, d);
            acc += m.m * (d / pow(d2 + 2.0e-5, 1.5) - q / (m.a * m.a * m.a));
        }
        v += acc * dt;
        p += v * dt;
    }
    // a particle that fell into Saturn or was flung out starts again in the
    // C ring (the rings' slow rain onto the planet, made up again)
    let r = length(p);
    if (r < 1.1 || r > 3.2) {
        let an = rnd(i, u32(t0 * 10.0)) * KTAU;
        let rr = mix(1.24, 1.53, rnd(i, u32(t0 * 10.0) + 1u));
        p = vec2<f32>(cos(an), sin(an)) * rr;
        v = vec2<f32>(-sin(an), cos(an)) * sqrt(1.0 / rr);
        a.w = 0.45;
    }
    // the vertical oscillation, a few metres of a ring km thick
    vv.w += dt * f32(ns) * pow(max(r, 1.0), -1.5) * 1.02;
    A[i] = vec4<f32>(p.x, sin(vv.w) * 0.004 * rnd(i, 9u), p.y, a.w);
    V[i] = vec4<f32>(v.x, 0.0, v.y, vv.w);
}

@compute @workgroup_size(256)
fn prof(@builtin(local_invocation_id) lid: vec3<u32>) {
    touch();
    let b = lid.x;
    if (b < NPR) {
        let n = f32(atomicLoad(&W[PROF + b]));
        let r = R0 + (f32(b) + 0.5) / f32(NPR) * (R1 - R0);
        let area = KTAU * r * (R1 - R0) / f32(NPR);
        // optical depth: the B ring's ~1.5 at its mean density
        let tau = n / area / (0.58 * f32(N) / (KTAU * 1.78 * 0.5)) * 1.5;
        hput(EXO + b, tau);
    }
    if (b == 0u) {
        let dt = P[9] * P[10];
        X[0] += dt;
        // the Cassini division: how empty 1.95..2.01 is against the B ring
        var cas = 0.0;
        var bri = 0.0;
        var enc = 0.0;
        var anr = 0.0;
        for (var k = 0u; k < NPR; k++) {
            let r = R0 + (f32(k) + 0.5) / f32(NPR) * (R1 - R0);
            let n = f32(atomicLoad(&W[PROF + k])) / r;
            if (r > 1.955 && r < 2.0) { cas += n; }
            if (r > 1.7 && r < 1.9) { bri += n; }
            if (r > 2.205 && r < 2.23) { enc += n; }
            if (r > 2.1 && r < 2.18) { anr += n; }
        }
        let open = 1.0 - (cas / 10.0) / max(bri / 46.0, 1e-3);
        let eopen = 1.0 - (enc / 6.0) / max(anr / 19.0, 1e-3);
        if (open > 0.6 && X[1] <= 0.0) { X[1] = P[8]; }
        let since = select(99.0, P[8] - X[1], X[1] > 0.0);
        for (var k = 0u; k < 5u; k++) {
            let q = mpos(k, X[0]);
            hput(16u + k * 4u, q.x);
            hput(17u + k * 4u, 0.0);
            hput(18u + k * 4u, q.y);
        }
        hput(8u, since);
        hput(9u, clamp(open, 0.0, 1.0));
        MT[0] = clamp(1.0 - open, 0.0, 1.0);
        MT[1] = clamp(open, 0.0, 1.0);
        MT[2] = X[0];
        MT[3] = exp(-since * 1.5);
        MT[4] = clamp(open, 0.0, 1.0);
        MT[5] = clamp(eopen, 0.0, 1.0);
        MT[6] = X[0] / 17.8;
        MT[7] = since;
    }
}

@compute @workgroup_size(256)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let a = A[i];
    let c = cam();
    let p = a.xyz;
    let sun = normalize(vec3<f32>(P[12], P[13], P[14]));
    // hidden behind Saturn (an oblate ball) from the eye?
    let sq = vec3<f32>(1.0, 1.0 / 0.902, 1.0);
    let o = c.eye * sq;
    let dl = (p - c.eye) * sq;
    let dd = length(dl);
    let rd = dl / dd;
    let b = dot(o, rd);
    let h = b * b - dot(o, o) + 1.0;
    if (h > 0.0 && -b - sqrt(h) > 0.0 && -b - sqrt(h) < dd) { return; }
    // in Saturn's shadow?
    let along = dot(p, sun);
    let off = length(p - sun * along);
    let lit = select(1.0, smoothstep(0.97, 1.03, off), along < 0.0);
    // icy, a little warm in the B ring, darker grey-brown in the C ring;
    // the unlit face sees the sunlight through the ring (lower), seen
    // from the dark side
    let side = select(0.45, 1.0, sign(c.eye.y) == sign(sun.y));
    let r = length(p.xz);
    let tint = mix(vec3<f32>(0.62, 0.55, 0.48), vec3<f32>(1.0, 0.92, 0.8), smoothstep(1.45, 1.6, r));
    let col = tint * a.w * lit * side * 0.016;
    splat(c, p, col, 0.025, 0.011);
}
