// Scene 06's particles: 65536 test particles on Kerr geodesics (M = 1,
// spin A), integrated by RK4 in Boyer-Lindquist coordinates from the
// Hamiltonian H = 1/2 g^{mu nu} p_mu p_nu (E and L conserved, p_r and p_th
// pushed by -dH/dr, -dH/dth), each to the same coordinate time: what a far
// observer's clock says. Near the horizon a particle's clock (dt/dtau)
// runs away and it freezes there, turning at the horizon's angular velocity
// and redshifted away as exp(-kappa t). Each frame deposits them into a
// density grid (all of it and its co-rotating part) the renderer marches.

@group(0) @binding(0) var<storage, read_write> ps: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> acc: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> st: array<f32>;
@group(0) @binding(3) var<storage, read_write> mt: array<f32>;
@group(0) @binding(4) var<storage, read_write> par: array<f32>;

const N: u32 = 65536u;
const A: f32 = 0.95;
const NX: u32 = 128u;
const NY: u32 = 48u;
const NZ: u32 = 128u;
const CELLS: u32 = 786432u;
const EXT: vec3<f32> = vec3<f32>(16.0, 6.0, 16.0);
const GOFF: u32 = 16u;
const CNT: u32 = 1572864u;
const PI: f32 = 3.14159265;

fn touch() { _ = ps[0]; _ = atomicLoad(&acc[0]); _ = st[0]; _ = mt[0]; _ = par[0]; }

fn rnd(i: u32, k: u32) -> f32 {
    var x = i * 747796405u + k * 2891336453u + 12345u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    x = (x >> 22u) ^ x;
    return f32(x) / 4294967296.0;
}

struct Met { gtt: f32, gtp: f32, gpp: f32, grr: f32, ghh: f32 };

fn met(r: f32, th: f32) -> Met {
    let s = max(abs(sin(th)), 1e-3);
    let c = cos(th);
    let s2 = s * s;
    let a2 = A * A;
    let sig = r * r + a2 * c * c;
    let del = max(r * r - 2.0 * r + a2, 1e-5);
    let big = (r * r + a2) * (r * r + a2) - a2 * del * s2;
    let sd = sig * del;
    return Met(-big / sd, -2.0 * A * r / sd, (del - a2 * s2) / (sd * s2), del / sig, 1.0 / sig);
}

fn ham(r: f32, th: f32, pr: f32, ph: f32, e: f32, l: f32) -> f32 {
    let m = met(r, th);
    return 0.5 * (m.gtt * e * e - 2.0 * m.gtp * e * l + m.gpp * l * l + m.grr * pr * pr + m.ghh * ph * ph);
}

// d/dtau of (r, th, phi, t) and (p_r, p_th).
struct D { x: vec4<f32>, p: vec2<f32> };

fn deriv(x: vec4<f32>, p: vec2<f32>, e: f32, l: f32) -> D {
    let m = met(x.x, x.y);
    let er = 1e-3 * x.x;
    let eh = 1e-3;
    let dhr = (ham(x.x + er, x.y, p.x, p.y, e, l) - ham(x.x - er, x.y, p.x, p.y, e, l)) / (2.0 * er);
    let dhh = (ham(x.x, x.y + eh, p.x, p.y, e, l) - ham(x.x, x.y - eh, p.x, p.y, e, l)) / (2.0 * eh);
    let dx = vec4<f32>(m.grr * p.x, m.ghh * p.y, -m.gtp * e + m.gpp * l, -m.gtt * e + m.gtp * l);
    return D(dx, vec2<f32>(-dhr, -dhh));
}

fn rp() -> f32 { return 1.0 + sqrt(1.0 - A * A); }

// Particle i: ps[3i] = (r, th, phi, t), ps[3i+1] = (p_r, p_th, E, L),
// ps[3i+2] = (frozen at t, 0 = falling, unused, unused).
@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let r = 6.2 + 20.0 * pow(rnd(i, 1u), 0.7);
    let th = PI * 0.5 + (rnd(i, 2u) - 0.5) * 0.8 + 0.25 * sin(rnd(i, 7u) * 6.28);
    let phi = rnd(i, 3u) * 6.2831853 + 0.6 * sin(r * 2.0);
    // four in five counter-rotate, all with less than a circular orbit's
    // angular momentum, so they fall
    var sg = -1.0;
    if (rnd(i, 4u) < 0.22) { sg = 1.0; }
    let l = sg * sqrt(r) * (0.25 + 0.55 * rnd(i, 5u)) * sin(th);
    let pth = (rnd(i, 6u) - 0.5) * 0.9 * sqrt(r / 8.0);
    let m = met(r, th);
    let c = m.gpp * l * l + m.ghh * pth * pth + 1.0;
    let e = (m.gtp * l - sqrt(max(m.gtp * m.gtp * l * l - m.gtt * c, 0.0))) / m.gtt;
    ps[3u * i] = vec4<f32>(r, th, phi, 0.0);
    ps[3u * i + 1u] = vec4<f32>(0.0, pth, e, l);
    ps[3u * i + 2u] = vec4<f32>(0.0, 0.0, 0.0, 0.0);
}

fn put(p: vec3<f32>, w: f32, pro: f32) {
    let q = (p + EXT) / (2.0 * EXT) * vec3<f32>(f32(NX), f32(NY), f32(NZ));
    if (any(q < vec3<f32>(0.0)) || q.x >= f32(NX) || q.y >= f32(NY) || q.z >= f32(NZ)) { return; }
    let k = (u32(q.z) * NY + u32(q.y)) * NX + u32(q.x);
    let wq = u32(w * 256.0);
    if (wq == 0u) { return; }
    atomicAdd(&acc[k], wq);
    atomicAdd(&acc[CELLS + k], u32(w * pro * 256.0));
}

@compute @workgroup_size(256)
fn adv(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let tg = par[0];
    var x = ps[3u * i];
    let q = ps[3u * i + 1u];
    var p = q.xy;
    let e = q.z;
    let l = q.w;
    var fz = ps[3u * i + 2u];
    let r_h = rp();
    let oh = A / (2.0 * r_h);
    let kap = sqrt(1.0 - A * A) / (2.0 * r_h);
    var dpdt = oh;
    if (fz.y < 0.5) {
        for (var k = 0; k < 10; k++) {
            let left = tg - x.w;
            if (left <= 1e-4) { break; }
            let d0 = deriv(x, p, e, l);
            let dtt = max(d0.x.w, 1.0);
            var h = 0.012 * pow(x.x, 1.5) * clamp((x.x - r_h) / x.x * 4.0, 0.02, 1.0);
            h = min(h, left / dtt);
            let d1 = deriv(x + d0.x * h * 0.5, p + d0.p * h * 0.5, e, l);
            let d2 = deriv(x + d1.x * h * 0.5, p + d1.p * h * 0.5, e, l);
            let d3 = deriv(x + d2.x * h, p + d2.p * h, e, l);
            x += (d0.x + 2.0 * d1.x + 2.0 * d2.x + d3.x) * h / 6.0;
            p += (d0.p + 2.0 * d1.p + 2.0 * d2.p + d3.p) * h / 6.0;
            dpdt = d3.x.z / max(d3.x.w, 1e-3);
            // the horizon: its clock has run away, it stays there
            if (x.x < r_h + 0.03 || d3.x.w > 400.0 || x.x != x.x) {
                x.x = max(x.x, r_h + 0.02);
                if (x.x != x.x) { x.x = r_h + 0.02; }
                fz = vec4<f32>(x.w, 1.0, 0.0, 0.0);
                break;
            }
            if (x.x > 40.0) { break; }
        }
    }
    if (fz.y > 0.5) {
        // frozen: carried round at the horizon's rate, fading
        x.z += oh * max(tg - x.w, 0.0);
        x.w = tg;
        dpdt = oh;
    }
    x.y = clamp(x.y, 0.02, PI - 0.02);
    ps[3u * i] = x;
    ps[3u * i + 1u] = vec4<f32>(p, e, l);
    ps[3u * i + 2u] = fz;
    // brightness: falling particles shine, frozen ones redden away
    var w = 1.0;
    if (fz.y > 0.5) { w = exp(-kap * (tg - fz.x) * 1.2) * 0.9 + 0.0; }
    let rr = x.x;
    let s = sin(x.y);
    let pos = vec3<f32>(rr * s * cos(x.z), rr * cos(x.y), -rr * s * sin(x.z));
    var pro = 0.0;
    if (dpdt > 0.0) { pro = 1.0; }
    put(pos, w, pro);
    if (pro > 0.5) { atomicAdd(&acc[CNT], 1u); }
    if (fz.y > 0.5) { atomicAdd(&acc[CNT + 1u], 1u); }
    atomicAdd(&acc[CNT + 2u], u32(min(rr, 60.0) * 16.0));
}

// The grid to floats for the renderer; the counts to metrics.
@compute @workgroup_size(256)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < 2u * CELLS) {
        st[GOFF + i] = f32(atomicLoad(&acc[i])) / 256.0;
        atomicStore(&acc[i], 0u);
    }
    if (i == 0u) {
        let pro = f32(atomicLoad(&acc[CNT])) / f32(N);
        let frz = f32(atomicLoad(&acc[CNT + 1u])) / f32(N);
        let mr = f32(atomicLoad(&acc[CNT + 2u])) / (16.0 * f32(N));
        mt[0] = 1.0 - pro;
        mt[1] = pro;
        mt[4] = mr;
        mt[5] = frz;
        mt[6] = A;
        mt[7] = A / (2.0 * rp());
        atomicStore(&acc[CNT], 0u);
        atomicStore(&acc[CNT + 1u], 0u);
        atomicStore(&acc[CNT + 2u], 0u);
    }
}
