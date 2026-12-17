// Scene 06 (sternentstehung): a rotating, turbulent molecular cloud of
// 262,144 gas particles collapses under its own gravity.
//  - gravity: the monopole of the cloud's own mass (a radial histogram,
//    summed outward: the shell theorem) plus the protostar's mass;
//  - gas: a 64^3 grid of counts and momenta; isothermal pressure pushes
//    down the density gradient (-cs^2 grad rho / rho) and collisions relax
//    each particle towards its cell's mean velocity (what kills random and
//    vertical motion: the disc forms because angular momentum cannot go);
//  - the sink: what falls inside RS joins the protostar; once it has
//    ignited, a fraction FJ of the accreted gas is thrown out along the
//    spin axis at about the escape speed (the magnetocentrifugal outflow,
//    whose magnetic field is not simulated).
// A: position, w = kind (0 gas, 1 jet, -1 gone); V: velocity, w = age.
// W: radial counts [0, NB), accreted [NB], jets [NB+1], grid from GOFF.
// X: enclosed mass [0, NB), star mass [NB], ignition time [NB+1], time
//    [NB+2], accretion rate [NB+3].

const N: u32 = 262144u;
const NB: u32 = 256u;
const RMAX: f32 = 3.0;
const GR: i32 = 64;
const GL: f32 = 2.2;
const GOFF: u32 = 272u;
const RS: f32 = 0.06;
const FJ: f32 = 0.22;
const CS2: f32 = 0.018;
const MP: f32 = 1.0 / 262144.0;
const MOM: f32 = 256.0;

fn bin(r: f32) -> u32 { return min(u32(sqrt(clamp(r / RMAX, 0.0, 1.0)) * f32(NB)), NB - 1u); }
fn menc(r: f32) -> f32 {
    let f = sqrt(clamp(r / RMAX, 0.0, 1.0)) * f32(NB);
    let b = u32(clamp(f, 0.0, f32(NB) - 1.0));
    let lo = select(0.0, X[b - 1u], b > 0u);
    return mix(lo, X[b], clamp(f - f32(b), 0.0, 1.0));
}
fn cell(p: vec3<f32>) -> vec3<i32> { return vec3<i32>(floor((p + vec3<f32>(GL)) / (2.0 * GL) * f32(GR))); }
fn inside(c: vec3<i32>) -> bool { return all(c >= vec3<i32>(0)) && all(c < vec3<i32>(GR)); }
fn cid(c: vec3<i32>) -> u32 { return GOFF + u32((c.z * GR + c.y) * GR + c.x) * 4u; }
fn cnt(c: vec3<i32>) -> f32 {
    let k = clamp(c, vec3<i32>(0), vec3<i32>(GR - 1));
    return f32(atomicLoad(&W[cid(k)]));
}

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let ii = id.x;
    if (ii >= N) { return; }
    // particles come in mirrored pairs (p, v) and (-p, -v): the cloud has
    // no net momentum and stays on the sink
    let i = ii & ~1u;
    // a uniform sphere of radius 2, clumpy: a few overdense knots
    var d = vec3<f32>(gss(i, 1u), gss(i, 2u), gss(i, 3u));
    d = normalize(d + vec3<f32>(1e-4));
    var r = 2.0 * pow(rnd(i, 4u), 0.3333);
    var p = d * r;
    // two thirds of the gas in clumps and filaments: knots strung along
    // a few random lines through the cloud
    if (rnd(i, 20u) < 0.66) {
        let f = hsh(i) % 7u;
        let o = vec3<f32>(gss(f, 21u), gss(f, 22u), gss(f, 23u)) * 0.7;
        let dir = normalize(vec3<f32>(gss(f, 24u), gss(f, 25u), gss(f, 26u)));
        let along = (rnd(i, 27u) * 2.0 - 1.0) * 1.8;
        p = o + dir * along + vec3<f32>(gss(i, 28u), gss(i, 29u), gss(i, 30u)) * (0.09 + 0.12 * rnd(i, 31u));
        p = p * min(1.0, 2.0 / max(length(p), 1e-3));
    }
    // the turbulence: a velocity field of six random modes
    var v = vec3<f32>(0.0);
    for (var k = 0u; k < 6u; k++) {
        let kv = normalize(vec3<f32>(gss(k, 50u), gss(k, 51u), gss(k, 52u))) * (1.0 + 1.5 * rnd(k, 53u));
        let pol = normalize(cross(kv, vec3<f32>(gss(k, 54u), gss(k, 55u), gss(k, 56u))));
        v += pol * sin(dot(kv, p) + rnd(k, 57u) * KTAU) * 0.12 / (1.0 + 0.4 * f32(k));
    }
    // solid-body spin about y: the outer shell's centrifugal radius ~0.5
    v += cross(vec3<f32>(0.0, 0.11, 0.0), p);
    let sg = select(1.0, -1.0, (ii & 1u) == 1u);
    A[ii] = vec4<f32>(p * sg, 0.0);
    V[ii] = vec4<f32>(v * sg, rnd(ii, 9u));
}

@compute @workgroup_size(256)
fn deposit(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let a = A[i];
    if (a.w < 0.0) { return; }
    atomicAdd(&W[bin(length(a.xyz))], 1);
    if (a.w > 0.5) { return; }
    let c = cell(a.xyz);
    if (!inside(c)) { return; }
    let k = cid(c);
    let v = clamp(V[i].xyz, vec3<f32>(-30.0), vec3<f32>(30.0)) * MOM;
    atomicAdd(&W[k], 1);
    atomicAdd(&W[k + 1u], i32(v.x));
    atomicAdd(&W[k + 2u], i32(v.y));
    atomicAdd(&W[k + 3u], i32(v.z));
}

@compute @workgroup_size(1)
fn scan() {
    touch();
    var m = 0.0;
    var mr = 0.0;
    var n = 0.0;
    for (var b = 0u; b < NB; b++) {
        let c = f32(atomicLoad(&W[b]));
        m += c * MP;
        X[b] = m;
        let rb = (f32(b) + 0.5) / f32(NB);
        mr += c * rb * rb * RMAX;
        n += c;
    }
    let acc = f32(atomicLoad(&W[NB])) * MP;
    let jets = f32(atomicLoad(&W[NB + 1u]));
    X[NB] += acc;
    let dt = max(P[9] * P[10], 1e-5);
    X[NB + 3u] = mix(X[NB + 3u], acc / dt, 0.15);
    X[NB + 2u] += dt;
    if (X[NB] > 0.025 && X[NB + 1u] <= 0.0) { X[NB + 1u] = P[8]; }
    let ms = X[NB];
    let ign = X[NB + 1u];
    let since = select(99.0, P[8] - ign, ign > 0.0);
    MT[0] = mr / max(n, 1.0);
    MT[1] = clamp(ms, 0.0, 1.0);
    MT[2] = X[NB + 2u];
    MT[3] = clamp(exp(-since * 1.5) + jets * 0.002, 0.0, 1.0);
    MT[4] = ms;
    MT[5] = X[NB + 3u];
    MT[6] = jets;
    MT[7] = since;
    hput(8u, ms);
    hput(9u, X[NB + 3u]);
    hput(10u, since);
}

@compute @workgroup_size(256)
fn move_gas(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    var a = A[i];
    if (a.w < 0.0) { return; }
    var p = a.xyz;
    var vv = V[i];
    var v = vv.xyz;
    let dt = P[9];
    let ns = u32(P[10]);
    let ms = X[NB];
    let lit = X[NB + 1u] > 0.0;
    let c = cell(p);
    var vm = v;
    var grad = vec3<f32>(0.0);
    var nn = 0.0;
    if (a.w < 0.5 && inside(c)) {
        let k = cid(c);
        nn = f32(atomicLoad(&W[k]));
        if (nn > 0.0) {
            vm = vec3<f32>(f32(atomicLoad(&W[k + 1u])), f32(atomicLoad(&W[k + 2u])), f32(atomicLoad(&W[k + 3u]))) / (nn * MOM);
        }
        let h = 2.0 * GL / f32(GR);
        grad = vec3<f32>(
            cnt(c + vec3<i32>(1, 0, 0)) - cnt(c - vec3<i32>(1, 0, 0)),
            cnt(c + vec3<i32>(0, 1, 0)) - cnt(c - vec3<i32>(0, 1, 0)),
            cnt(c + vec3<i32>(0, 0, 1)) - cnt(c - vec3<i32>(0, 0, 1))) / (2.0 * h * max(nn, 2.0));
    }
    for (var s = 0u; s < 8u; s++) {
        if (s >= ns) { break; }
        let r = length(p);
        let mg = menc(r) + ms;
        var acc = -p * mg / pow(r * r + 0.0016, 1.5);
        if (a.w < 0.5) {
            acc -= CS2 * grad;
            v += (vm - v) * min(0.06, 0.25 * nn * dt);
        }
        v += acc * dt;
        p += v * dt;
        if (a.w < 0.5 && length(p) < RS) {
            if (lit && rnd(i, u32(X[NB + 2u] * 1000.0)) < FJ) {
                // thrown out along the spin axis, precessing slowly
                let sgn = select(-1.0, 1.0, rnd(i, 77u) < 0.5);
                let pr = X[NB + 2u] * 0.9;
                let ax = normalize(vec3<f32>(0.08 * cos(pr), 1.0, 0.08 * sin(pr))) * sgn;
                let jit = vec3<f32>(gss(i, 78u), gss(i, 79u), gss(i, 80u)) * 0.06;
                p = ax * 0.05 + jit * 0.2;
                v = ax * (3.4 + rnd(i, 81u) * 1.2) + jit;
                a.w = 1.0;
                vv.w = 0.0;
                atomicAdd(&W[NB + 1u], 1);
            } else {
                a.w = -1.0;
                atomicAdd(&W[NB], 1);
                break;
            }
        }
        if (a.w > 0.5 && length(p) > 5.0) { a.w = -1.0; break; }
    }
    vv.w += dt * f32(ns);
    A[i] = vec4<f32>(p, a.w);
    V[i] = vec4<f32>(v, vv.w);
}

@compute @workgroup_size(256)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let a = A[i];
    if (a.w < 0.0) { return; }
    let c = cam();
    let ms = X[NB];
    let r = length(a.xyz);
    if (a.w > 0.5) {
        // the outflow: shocked gas, hot blue-white, dimming as it spreads
        let age = V[i].w;
        let k = exp(-age * 0.9);
        splat(c, a.xyz, vec3<f32>(0.45, 0.7, 1.4) * (0.05 + 0.25 * k), 0.0, 0.006);
        return;
    }
    // the gas: cold dust-laden H2 glows faintly; lit by the young star near
    // it, and warmed where it is dense
    let lum = ms * (1.0 + 4.0 * X[NB + 3u]);
    let lit = lum / (r * r * 6.0 + 0.04);
    let sp = length(V[i].xyz);
    let cold = vec3<f32>(0.30, 0.10, 0.16) * 0.03;
    let warm = vec3<f32>(1.0, 0.6, 0.28) * min(lit, 8.0) * 0.06;
    let hot = vec3<f32>(1.0, 0.85, 0.6) * smoothstep(1.0, 3.0, sp) * 0.04;
    splat(c, a.xyz, cold + warm + hot, 0.03, 0.004);
}
