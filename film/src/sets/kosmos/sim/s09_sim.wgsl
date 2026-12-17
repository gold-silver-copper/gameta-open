// Scene 09 (supernova): core collapse, on a 256 x 256 Eulerian hydro grid
// (a slice through the star, [-1, 1]^2): the compressible Euler equations,
// gamma 4/3 (radiation-dominated gas), MUSCL reconstruction (minmod) with
// Rusanov fluxes, the time step set by the fastest signal (CFL 0.3), and
// the gravity of the star's mass profile (a table summed once, 3D). The
// star starts in hydrostatic equilibrium in onion layers (iron, silicon,
// oxygen, carbon, helium, hydrogen), a passive composition field carried
// with the flow. Then the iron core loses its pressure (electron capture,
// photodisintegration) and falls; at the bounce, the energy the neutrinos
// deposit heats the core and a shock tears outward. Where it slows in
// the envelope (rho r^3 rising at the helium-hydrogen boundary) the hot,
// light inside pushes on the dense outside: Rayleigh-Taylor fingers,
// seeded by the layers' small ripples. Sizes not to scale (the core is
// far smaller in a real star).
// A: the conserved state [rho, mx, my, E] a cell; V: the next. X: the
// composition rho*l [0, NC), next [NC, 2NC), tables [TAB..], clock [CLK..].
// W[0]: the fastest signal this step (float bits).

const NG: i32 = 256;
const NC: u32 = 65536u;
const GAM: f32 = 1.3333333;
const DX: f32 = 0.0078125;
const RSTAR: f32 = 0.3;
const TAB: u32 = 131072u;
const NT: u32 = 512u;
const CLK: u32 = 132096u;
// the seeds the fingers grow from: the layers' ripple, the cells' noise
const RIP: f32 = 0.02;
const NOISE: f32 = 0.08;
// the picture's extra: 256 x 256 cells of emission [r, g, b, opacity]
const EXO: u32 = 2073664u;
const NP: i32 = 256;

fn ix(x: i32, y: i32) -> u32 { return u32(clamp(y, 0, NG - 1) * NG + clamp(x, 0, NG - 1)); }
fn ctr(x: i32, y: i32) -> vec2<f32> { return (vec2<f32>(f32(x), f32(y)) + 0.5) * DX - 1.0; }

// the star's density and layer at radius r (layer 0 hydrogen .. 5 iron)
fn rho0(r: f32) -> f32 {
    let core = 60.0 / (1.0 + pow(r / 0.02, 2.4));
    var env = 2.5 * pow(max(r, 0.05) / 0.05, -2.2);
    // the hydrogen envelope falls off slower: rho r^3 rises into it
    if (r > 0.17) { env = 2.5 * pow(0.17 / 0.05, -2.2) * pow(r / 0.17, -1.2); }
    let edge = smoothstep(RSTAR + 0.012, RSTAR - 0.012, r);
    // round the star, its wind (rho ~ r^-2): what the remnant ploughs into
    let wind = 0.03 * pow(RSTAR / max(r, RSTAR), 2.0);
    return (core + env) * edge + wind;
}
fn layer0(r: f32) -> f32 {
    return 5.0 - (step(0.035, r) + step(0.06, r) + step(0.095, r) + step(0.13, r) + step(0.19, r));
}
fn tab(k: u32, r: f32) -> f32 {
    let f = clamp(r / 1.5, 0.0, 1.0) * f32(NT - 1u);
    let i = u32(f);
    return mix(X[TAB + k * NT + i], X[TAB + k * NT + min(i + 1u, NT - 1u)], fract(f));
}
fn grav(p: vec2<f32>) -> vec2<f32> {
    let r = max(length(p), DX);
    let m = tab(0u, r) + X[CLK + 5u];
    return -p / r * m / (r * r + 0.0001);
}
fn prim(u: vec4<f32>) -> vec4<f32> {
    let rho = max(u.x, 1e-6);
    let v = u.yz / rho;
    let p = max((GAM - 1.0) * (u.w - 0.5 * rho * dot(v, v)), 1e-7);
    return vec4<f32>(rho, v, p);
}
fn cons(w: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(w.x, w.x * w.yz, w.w / (GAM - 1.0) + 0.5 * w.x * dot(w.yz, w.yz));
}
fn mm(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return select(vec4<f32>(0.0), sign(a) * min(abs(a), abs(b)), a * b > vec4<f32>(0.0));
}
fn mm1(a: f32, b: f32) -> f32 { return select(0.0, sign(a) * min(abs(a), abs(b)), a * b > 0.0); }

@compute @workgroup_size(1)
fn table() {
    touch();
    // M(r) = 4 pi int rho r^2 dr (scaled so the star's mass is ~1), and
    // the hydrostatic pressure P(r) = int_r^inf rho g dr
    var m = 0.0;
    let dr = 1.5 / f32(NT - 1u);
    for (var i = 0u; i < NT; i++) {
        let r = f32(i) * dr;
        X[TAB + i] = m;
        m += 4.0 * KPI * rho0(r + 0.5 * dr) * (r + 0.5 * dr) * (r + 0.5 * dr) * dr * 0.35;
    }
    var p = 1.0e-6;
    for (var j = 0u; j < NT; j++) {
        let i = NT - 1u - j;
        let r = f32(i) * dr;
        X[TAB + NT + i] = p;
        let rr = max(r, dr);
        p += rho0(rr) * (X[TAB + i] + X[CLK + 5u]) / (rr * rr + 0.0001) * dr;
    }
    for (var k = 0u; k < 16u; k++) { X[CLK + k] = 0.0; }
    atomicStore(&W[0], bitcast<i32>(1.0f));
}

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NC) { return; }
    let p = ctr(i32(i % u32(NG)), i32(i / u32(NG)));
    let r = length(p);
    let th = atan2(p.y, p.x);
    // the layers ripple a little: what the fingers grow from
    let rip = 1.0 + RIP * (sin(th * 7.0 + 1.0) + sin(th * 12.0 + 4.0) + sin(th * 19.0 + 2.0)) + NOISE * (rnd(i, 3u) - 0.5);
    let rho = rho0(r * rip);
    let pr = tab(1u, r);
    A[i] = cons(vec4<f32>(rho, 0.0, 0.0, pr));
    X[i] = rho * layer0(r * rip) / 5.0;
}

@compute @workgroup_size(1)
fn clock() {
    touch();
    // no step measured yet (the frozen star): assume the hot core's speed
    let bits = atomicLoad(&W[0]);
    let smax = select(max(bitcast<f32>(bits), 0.5), 60.0, bits == 0);
    atomicStore(&W[0], 0);
    let tgt = P[11];
    let now = X[CLK];
    var dt = clamp(min(0.3 * DX / smax, tgt - now), 0.0, 4.0e-4);
    X[CLK + 1u] = dt;
    X[CLK] = now + dt;
    // the collapse from the first step, the bounce at tau P[12]
    X[CLK + 2u] = select(0.0, 1.0, now > 0.0 && X[CLK + 3u] <= 0.0);
    // (on a step that moves: a step of dt 0 runs no flux, and the
    // neutrinos' energy, put in by the flux, would be lost)
    if (now >= P[12] && X[CLK + 3u] <= 0.0 && dt > 0.0) {
        X[CLK + 3u] = 1.0;
        X[CLK + 4u] = P[8];
        // the core becomes a neutron star: a point mass where it was
        X[CLK + 5u] = tab(0u, 0.03) * 0.6;
    }
}

fn face(a0: u32, a1: u32, a2: u32, a3: u32, dir: i32) -> vec4<f32> {
    // the Rusanov flux between cells a1 | a2 (a0, a3 beyond), along x or y
    let w0 = prim(A[a0]);
    let w1 = prim(A[a1]);
    let w2 = prim(A[a2]);
    let w3 = prim(A[a3]);
    let l = w1 + 0.5 * mm(w1 - w0, w2 - w1);
    let r = w2 - 0.5 * mm(w2 - w1, w3 - w2);
    let wl = vec4<f32>(max(l.x, 1e-6), l.yz, max(l.w, 1e-7));
    let wr = vec4<f32>(max(r.x, 1e-6), r.yz, max(r.w, 1e-7));
    let ul = cons(wl);
    let ur = cons(wr);
    let vl = select(wl.z, wl.y, dir == 0);
    let vr = select(wr.z, wr.y, dir == 0);
    let el = ul.w + wl.w;
    let er = ur.w + wr.w;
    var fl = vec4<f32>(ul.x * vl, ul.y * vl, ul.z * vl, el * vl);
    var fr = vec4<f32>(ur.x * vr, ur.y * vr, ur.z * vr, er * vr);
    if (dir == 0) { fl.y += wl.w; fr.y += wr.w; } else { fl.z += wl.w; fr.z += wr.w; }
    let s = max(abs(vl) + sqrt(GAM * wl.w / wl.x), abs(vr) + sqrt(GAM * wr.w / wr.x));
    return 0.5 * (fl + fr) - 0.5 * s * (ur - ul);
}
fn qface(a0: u32, a1: u32, a2: u32, a3: u32, f: f32) -> f32 {
    // the composition rides the mass flux (upwind, limited)
    let l0 = X[a0] / max(A[a0].x, 1e-6);
    let l1 = X[a1] / max(A[a1].x, 1e-6);
    let l2 = X[a2] / max(A[a2].x, 1e-6);
    let l3 = X[a3] / max(A[a3].x, 1e-6);
    let ll = l1 + 0.5 * mm1(l1 - l0, l2 - l1);
    let lr = l2 - 0.5 * mm1(l2 - l1, l3 - l2);
    return f * select(lr, ll, f > 0.0);
}

@compute @workgroup_size(256)
fn flux(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NC) { return; }
    let dt = X[CLK + 1u];
    let x = i32(i % u32(NG));
    let y = i32(i / u32(NG));
    var u = A[i];
    if (dt <= 0.0) { V[i] = u; X[NC + i] = X[i]; return; }
    let fxm = face(ix(x - 2, y), ix(x - 1, y), i, ix(x + 1, y), 0);
    let fxp = face(ix(x - 1, y), i, ix(x + 1, y), ix(x + 2, y), 0);
    let fym = face(ix(x, y - 2), ix(x, y - 1), i, ix(x, y + 1), 1);
    let fyp = face(ix(x, y - 1), i, ix(x, y + 1), ix(x, y + 2), 1);
    let q = X[i] - dt / DX * (qface(ix(x - 1, y), i, ix(x + 1, y), ix(x + 2, y), fxp.x) - qface(ix(x - 2, y), ix(x - 1, y), i, ix(x + 1, y), fxm.x)
        + qface(ix(x, y - 1), i, ix(x, y + 1), ix(x, y + 2), fyp.x) - qface(ix(x, y - 2), ix(x, y - 1), i, ix(x, y + 1), fym.x));
    u = u - dt / DX * (fxp - fxm + fyp - fym);
    // gravity
    let pc = ctr(x, y);
    let g = grav(pc);
    u = vec4<f32>(u.x, u.yz + u.x * g * dt, u.w + dt * dot(u.yz, g));
    var w = prim(u);
    let r = length(pc);
    // the collapse: the iron core loses its pressure support
    // (where the gas is iron: it falls with it), its pressure gone in a
    // tenth of the collapse
    if (X[CLK + 2u] > 0.5 && q > 0.9 * w.x) { w.w *= exp(-dt / 0.005); }
    // the bounce: the neutrinos' energy, dumped in the core all at once
    if (X[CLK + 3u] > 0.5 && X[CLK + 6u] <= 0.0 && r < 0.03) {
        w.w += w.x * (1.0 - r / 0.03) * 1500.0;
    }
    w = vec4<f32>(max(w.x, 1e-5), clamp(w.yz, vec2<f32>(-400.0), vec2<f32>(400.0)), max(w.w, 1e-7));
    V[i] = cons(w);
    X[NC + i] = clamp(q, 0.0, w.x);
    let c = sqrt(GAM * w.w / w.x) + length(w.yz);
    atomicMax(&W[0], bitcast<i32>(min(c, 1.0e4)));
}

@compute @workgroup_size(256)
fn copy(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i == 0u && X[CLK + 3u] > 0.5) { X[CLK + 6u] = 1.0; }
    if (i >= NC) { return; }
    A[i] = V[i];
    X[i] = X[NC + i];
}

fn lcol(l: f32) -> vec3<f32> {
    // hydrogen red (H alpha), helium gold, carbon/oxygen green (O III),
    // silicon blue, iron violet-white
    let k = clamp(l * 5.0, 0.0, 5.0);
    let a = vec3<f32>(1.0, 0.22, 0.16);
    let b = vec3<f32>(1.0, 0.75, 0.3);
    let c = vec3<f32>(0.35, 1.0, 0.55);
    let d = vec3<f32>(0.35, 0.55, 1.0);
    let e = vec3<f32>(0.85, 0.6, 1.0);
    var col = mix(a, b, clamp(k, 0.0, 1.0));
    col = mix(col, c, clamp(k - 1.5, 0.0, 1.0));
    col = mix(col, d, clamp(k - 3.0, 0.0, 1.0));
    col = mix(col, e, clamp(k - 4.2, 0.0, 1.0));
    return col;
}

// The slice as the fragment shader sees it: 256 x 256 cells of glow.
@compute @workgroup_size(256)
fn paint(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let k = id.x;
    if (k >= u32(NP * NP)) {
        return;
    }
    let w = prim(A[k]);
    let l = X[k] / w.x;
    let tt = w.w / w.x;
    // what glows: the gas by its temperature (log, from the star's 0.02 to
    // the shock's hundreds), coloured by what it is made of, the hottest
    // white; the cold wind round the star barely
    let h = clamp(log(1.0 + tt * 30.0) / 9.1, 0.0, 1.0);
    let dens = pow(w.x, 0.6);
    let lit = max(smoothstep(0.05, 0.2, w.x), h * h);
    var col = (lcol(l) * (0.12 + 0.7 * h) + vec3<f32>(1.0, 0.92, 0.85) * 0.5 * h * h * h) * dens * lit;
    let op = 1.0 - exp(-w.x * 4.0);
    let o = EXO + k * 4u;
    hput(o, col.x);
    hput(o + 1u, col.y);
    hput(o + 2u, col.z);
    hput(o + 3u, op);
    if (k == 0u) {
        let b = X[CLK + 4u];
        let since = select(99.0, P[8] - b, X[CLK + 3u] > 0.5);
        // how far the shock has gone: the outermost hot cell on the x axis
        var front = 0.0;
        for (var s = NG / 2; s < NG; s++) {
            let ws = prim(A[ix(s, NG / 2)]);
            if (ws.w / ws.x > 1.5 && length(ws.yz) > 0.3) { front = ctr(s, NG / 2).x; }
        }
        hput(8u, since);
        hput(9u, front);
        hput(10u, X[CLK]);
        hput(11u, X[CLK + 2u]);
        MT[0] = front;
        MT[1] = clamp(front / RSTAR, 0.0, 1.0);
        MT[2] = X[CLK];
        MT[3] = exp(-since * 1.2) + select(0.0, 1.0, abs(front - RSTAR) < 0.02);
        MT[4] = front;
        MT[5] = X[CLK + 5u];
        MT[6] = since;
        MT[7] = X[CLK + 2u];
    }
}
