// Scene 07 (planeten): a protoplanetary disc round a young sun (G = M = 1,
// the disc in the xz plane). 131,072 dust grains orbit in a gas disc that
// is not drawn but felt: each grain is dragged towards the gas, which
// turns a little slower than Kepler (it is held up by its pressure, eta),
// so grains settle to the midplane (the gas does not move vertically) and
// drift inwards, the faster the nearer their Stokes number is to one.
// Grains coagulate: their Stokes number grows with the dust surface
// density round them. 48 embryos sweep grains within their pebble
// accretion radius (the Hill radius, smaller for small grains), grow, pull
// on the dust and on each other, and merge when they touch: gaps open
// where they have eaten and scattered their feeding zones.
// Rates are hurried: the dust is ten times a minimum-mass disc's.
// A: grain position, w = Stokes number (-1 eaten); V: velocity, w = tint.
// W: radial counts [0, NR), eaten by each embryo [EAT, EAT+NE).
// X: embryos [pos, mass, vel, accretion] x NE from 0, surface density
//    [HIST, HIST+NR), the clock and counters from CLK.

const N: u32 = 131072u;
const NE: u32 = 48u;
const NR: u32 = 192u;
const RIN: f32 = 0.3;
const ROUT: f32 = 3.4;
const EAT: u32 = 200u;
const HIST: u32 = 400u;
const CLK: u32 = 600u;
const RHO: u32 = 540u;
const MD: f32 = 1.5e-6;
// the picture's extra: embryos [x, y, z, mass, accretion, 0, 0, 0] x NE
const EXO: u32 = 2073664u;

fn rbin(r: f32) -> u32 { return min(u32(clamp((r - RIN) / (ROUT - RIN), 0.0, 0.9999) * f32(NR)), NR - 1u); }
fn epos(e: u32) -> vec3<f32> { return vec3<f32>(X[e * 8u], X[e * 8u + 1u], X[e * 8u + 2u]); }
fn evel(e: u32) -> vec3<f32> { return vec3<f32>(X[e * 8u + 4u], X[e * 8u + 5u], X[e * 8u + 6u]); }

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < NE && i < 1u) {
        for (var e = 0u; e < NE; e++) {
            let r = 0.45 * pow(3.0 / 0.45, (f32(e) + rnd(e, 3u) * 0.6) / f32(NE));
            let a = rnd(e, 4u) * KTAU;
            let m = 1.0e-5 * (0.5 + 3.0 * pow(rnd(e, 5u), 3.0));
            let vk = sqrt(1.0 / r);
            X[e * 8u] = r * cos(a);
            X[e * 8u + 1u] = 0.0;
            X[e * 8u + 2u] = r * sin(a);
            X[e * 8u + 3u] = m;
            X[e * 8u + 4u] = -vk * sin(a);
            X[e * 8u + 5u] = 0.0;
            X[e * 8u + 6u] = vk * cos(a);
            X[e * 8u + 7u] = 0.0;
        }
    }
    if (i >= N) { return; }
    let r = RIN + 0.05 + (ROUT - RIN - 0.25) * rnd(i, 1u);
    let a = rnd(i, 2u) * KTAU;
    let h = 0.045 * pow(r, 1.25);
    let y = gss(i, 6u) * h;
    let vk = sqrt(1.0 / r);
    let p = vec3<f32>(r * cos(a), y, r * sin(a));
    let v = vec3<f32>(-sin(a), 0.0, cos(a)) * vk + vec3<f32>(gss(i, 7u), gss(i, 8u), gss(i, 9u)) * 0.01 * vk;
    let st = 0.002 * pow(50.0, rnd(i, 10u));
    A[i] = vec4<f32>(p, st);
    V[i] = vec4<f32>(v, rnd(i, 11u));
}

@compute @workgroup_size(256)
fn dust(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    var a = A[i];
    if (a.w < 0.0) { return; }
    var p = a.xyz;
    var v = V[i].xyz;
    var st = a.w;
    let dt = P[9];
    let ns = u32(P[10]);
    var ate = false;
    let pk = 0.3 * min(1.0, pow(st / 0.1, 0.3333));
    for (var s = 0u; s < 8u; s++) {
        if (s >= ns) { break; }
        let r2 = dot(p, p);
        var acc = -p / pow(r2 + 0.0004, 1.5);
        let tau = f32(s) * dt;
        for (var e = 0u; e < NE; e++) {
            let m = X[e * 8u + 3u];
            if (m <= 0.0) { continue; }
            let q = epos(e) + evel(e) * tau;
            let d = q - p;
            let rh = X[RHO + e];
            let d2 = dot(d, d);
            // swept up inside the pebble accretion radius
            let rc = max(rh * pk, 0.003);
            if (d2 < rc * rc) {
                atomicAdd(&W[EAT + e], 1);
                ate = true;
                break;
            }
            let ir = inverseSqrt(d2 + 0.09 * rh * rh);
            acc += d * (m * ir * ir * ir);
        }
        if (ate) { break; }
        // gas drag towards the sub-Keplerian gas
        let R = max(length(p.xz), 0.05);
        let om = pow(R, -1.5);
        let eta = 0.004 * sqrt(R);
        let vg = vec3<f32>(-p.z, 0.0, p.x) / R * sqrt(1.0 / R) * (1.0 - eta);
        v += acc * dt;
        v = vg + (v - vg) * exp(-dt * om / st);
        p += v * dt;
    }
    if (ate || length(p.xz) < 0.12) {
        A[i] = vec4<f32>(p, -1.0);
        return;
    }
    // coagulation: grains grow where the dust is dense (up to St 0.5)
    let R = length(p.xz);
    let sig = X[HIST + rbin(R)];
    st = min(st * (1.0 + dt * f32(ns) * sig * 0.6 * pow(R, -1.5)), 0.5);
    atomicAdd(&W[rbin(R)], 1);
    A[i] = vec4<f32>(p, st);
    V[i] = vec4<f32>(v, V[i].w);
}

@compute @workgroup_size(1)
fn bodies() {
    touch();
    let dt = P[9];
    let ns = u32(P[10]);
    // what each embryo ate this frame
    var grew = 0.0;
    for (var e = 0u; e < NE; e++) {
        let n = f32(atomicLoad(&W[EAT + e]));
        if (X[e * 8u + 3u] > 0.0) {
            X[e * 8u + 3u] += n * MD;
            X[e * 8u + 7u] = mix(X[e * 8u + 7u], n * MD / max(dt * f32(ns), 1e-5), 0.2);
        }
        grew += n;
    }
    var merges = 0.0;
    for (var s = 0u; s < 8u; s++) {
        if (s >= ns) { break; }
        for (var e = 0u; e < NE; e++) {
            let m = X[e * 8u + 3u];
            if (m <= 0.0) { continue; }
            let p = epos(e);
            var acc = -p / pow(dot(p, p) + 0.0004, 1.5);
            for (var f = 0u; f < NE; f++) {
                let mf = X[f * 8u + 3u];
                if (f == e || mf <= 0.0) { continue; }
                let d = epos(f) - p;
                acc += d * mf / pow(dot(d, d) + 1e-5, 1.5);
            }
            let v = evel(e) + acc * dt;
            X[e * 8u + 4u] = v.x;
            X[e * 8u + 5u] = v.y;
            X[e * 8u + 6u] = v.z;
        }
        for (var e = 0u; e < NE; e++) {
            if (X[e * 8u + 3u] <= 0.0) { continue; }
            let p = epos(e) + evel(e) * dt;
            X[e * 8u] = p.x;
            X[e * 8u + 1u] = p.y;
            X[e * 8u + 2u] = p.z;
        }
        // touching embryos merge, keeping momentum (radii inflated)
        for (var e = 0u; e < NE; e++) {
            let me = X[e * 8u + 3u];
            if (me <= 0.0) { continue; }
            for (var f = e + 1u; f < NE; f++) {
                let mf = X[f * 8u + 3u];
                if (mf <= 0.0) { continue; }
                let d = length(epos(f) - epos(e));
                let rr = 0.25 * (length(epos(e)) * pow(me / 3.0, 0.3333) + length(epos(f)) * pow(mf / 3.0, 0.3333));
                if (d < rr) {
                    let m = me + mf;
                    let p = (epos(e) * me + epos(f) * mf) / m;
                    let v = (evel(e) * me + evel(f) * mf) / m;
                    X[e * 8u] = p.x; X[e * 8u + 1u] = p.y; X[e * 8u + 2u] = p.z;
                    X[e * 8u + 4u] = v.x; X[e * 8u + 5u] = v.y; X[e * 8u + 6u] = v.z;
                    X[e * 8u + 3u] = m;
                    X[f * 8u + 3u] = 0.0;
                    merges += 1.0;
                }
            }
        }
    }
    for (var e = 0u; e < NE; e++) {
        X[RHO + e] = length(epos(e)) * pow(max(X[e * 8u + 3u], 0.0) / 3.0, 0.3333);
    }
    // the dust's surface density, for coagulation and the gaps
    var left = 0.0;
    var gapw = 0.0;
    for (var b = 0u; b < NR; b++) {
        let n = f32(atomicLoad(&W[b]));
        let R = RIN + (f32(b) + 0.5) / f32(NR) * (ROUT - RIN);
        let area = KTAU * R * (ROUT - RIN) / f32(NR);
        X[HIST + b] = n * MD / area * 60.0;
        left += n;
        let want = f32(N) / f32(NR);
        if (n < want * 0.25 && R > 0.5 && R < 3.0) { gapw += 1.0; }
    }
    var big = 0.0;
    var alive = 0.0;
    for (var e = 0u; e < NE; e++) {
        let m = X[e * 8u + 3u];
        big = max(big, m);
        if (m > 0.0) { alive += 1.0; }
        let o = EXO + e * 8u;
        hput(o, X[e * 8u]);
        hput(o + 1u, X[e * 8u + 1u]);
        hput(o + 2u, X[e * 8u + 2u]);
        hput(o + 3u, m);
        hput(o + 4u, X[e * 8u + 7u]);
    }
    // the first giant: an embryo past 100 Earth masses
    X[CLK] += dt * f32(ns);
    if (big > 3.0e-4 && X[CLK + 1u] <= 0.0) { X[CLK + 1u] = P[8]; }
    X[CLK + 2u] = X[CLK + 2u] * 0.9 + merges;
    let since = select(99.0, P[8] - X[CLK + 1u], X[CLK + 1u] > 0.0);
    hput(8u, since);
    hput(9u, X[CLK]);
    MT[0] = 1.0 - left / f32(N);
    MT[1] = clamp(big / 1.0e-3, 0.0, 1.0);
    MT[2] = X[CLK];
    MT[3] = clamp(X[CLK + 2u] + exp(-since * 1.5), 0.0, 1.0);
    MT[4] = big / 3.0e-6;
    MT[5] = alive;
    MT[6] = gapw / f32(NR);
    MT[7] = since;
}

@compute @workgroup_size(256)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let a = A[i];
    if (a.w < 0.0) { return; }
    let c = cam();
    let r = length(a.xyz);
    // scattered starlight (falling off as 1/r^2, and more for grains
    // raised into the light), and warm thermal glow in the hot inner disc
    let lit = 1.0 / (r * r + 0.05);
    let lift = 1.0 + 6.0 * abs(a.y) / max(r, 0.1);
    let big = smoothstep(0.003, 0.2, a.w);
    let tint = mix(vec3<f32>(0.75, 0.82, 1.0), vec3<f32>(1.0, 0.72, 0.45), big);
    var col = tint * lit * lift * 0.08;
    col += vec3<f32>(1.0, 0.45, 0.15) * smoothstep(0.9, 0.3, r) * 0.04;
    splat(c, a.xyz, col, 0.05, 0.009);
}
