// Scene 08 (verschraenkung): a Bell test with 262,144 entangled pairs. A
// crystal emits pairs in the singlet state, back to back in a random
// direction; each side's analyser takes its own random angle (Alice a, Bob
// b, uniform), and each particle is found +1 or -1: Alice's +-1 half and
// half, Bob's the same as hers with probability sin^2((a - b) / 2), the
// quantum rule, so E(a, b) = <AB> = -cos(a - b). Every detection adds its
// product AB to the bin of a - b (128 bins round the circle): the
// correlation curve builds from single events. From the bins at +-45 and
// +-135 degrees (CHSH: a = 0, a' = 90, b = 45, b' = 135) comes
// S = |E(a,b) - E(a,b') + E(a',b) + E(a',b')| with its statistical error;
// any local hidden-variable theory keeps S <= 2.
//
// Pair i is born at t0 + (i / A)^(1/4) (a rate that swells), flies for
// FLIGHT seconds to the detector sphere.
// state: [0..8) camera; [8..16) S, sigma(S), (S - 2) / sigma, the time it
// passed 5 sigma (-1 not yet), pairs detected; from BINS 128 counts (u32),
// from SUMS 128 sums of AB (i32); from IMG the picture (3 u32 a pixel).
// par: [t before, t now, A, t0, cam[8]].

const N: u32 = 262144u;
const BINS: u32 = 16u;
const SUMS: u32 = 144u;
const IMG: u32 = 512u;
const PW: u32 = 960u;
const PH: u32 = 540u;
const FLIGHT: f32 = 1.0;
const RDET: f32 = 3.0;
const SRCP: vec3<f32> = vec3<f32>(0.0, 3.0, 0.0);
const TAU: f32 = 6.2831853;

@group(0) @binding(0) var<storage, read_write> par: array<f32>;
@group(0) @binding(1) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> mt: array<f32>;
fn touch() { _ = par[0]; _ = atomicLoad(&st[0]); _ = mt[0]; }

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }
fn setf(i: u32, v: f32) { atomicStore(&st[i], bitcast<u32>(v)); }

struct Pair { born: f32, d: vec3<f32>, a: f32, b: f32, ra: f32, rb: f32 };

fn pair(i: u32) -> Pair {
    var p: Pair;
    p.born = par[3] + pow(f32(i) / par[2], 0.25);
    let z = rnd(i, 1u) * 2.0 - 1.0;
    let ph = rnd(i, 2u) * TAU;
    let s = sqrt(max(1.0 - z * z, 0.0));
    p.d = vec3<f32>(s * cos(ph), z, s * sin(ph));
    p.a = rnd(i, 3u) * TAU;
    p.b = rnd(i, 4u) * TAU;
    p.ra = select(-1.0, 1.0, rnd(i, 5u) < 0.5);
    let same = sin(0.5 * (p.a - p.b));
    p.rb = select(-p.ra, p.ra, rnd(i, 6u) < same * same);
    return p;
}

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < 256u) { atomicStore(&st[BINS + i], 0u); }
    if (i >= 8u && i < 16u) { setf(i, 0.0); }
    if (i == 11u) { setf(11u, -1.0); }
    if (i < 8u) { mt[i] = 0.0; }
}

// The detections between the last frame and this one, into the bins.
@compute @workgroup_size(256)
fn detect(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let p = pair(i);
    let at = p.born + FLIGHT;
    if (at <= par[0] || at > par[1]) { return; }
    var dl = (p.a - p.b) / TAU;
    dl = dl - floor(dl);
    let k = u32(round(dl * 128.0)) % 128u;
    atomicAdd(&st[BINS + k], 1u);
    atomicAdd(&st[SUMS + k], bitcast<u32>(i32(p.ra * p.rb)));
}

fn ecount(k: u32) -> vec2<f32> {
    let n = f32(atomicLoad(&st[BINS + k % 128u]));
    let s = f32(bitcast<i32>(atomicLoad(&st[SUMS + k % 128u])));
    return vec2<f32>(s, n);
}
// E over a window of 5 bins round bin k: (E, n).
fn ewin(k: u32) -> vec2<f32> {
    var a = vec2<f32>(0.0);
    for (var j = 0u; j < 5u; j++) { a += ecount(k + 126u + j); }
    return vec2<f32>(a.x / max(a.y, 1.0), a.y);
}

// S and its error; when it first stands 5 sigma above 2.
@compute @workgroup_size(1)
fn chsh() {
    touch();
    // a - b: -45 (bin 112), -135 (80), 45 (16), -45 again
    let e1 = ewin(112u);
    let e2 = ewin(80u);
    let e3 = ewin(16u);
    let s = abs(e1.x - e2.x + e3.x + e1.x);
    let var1 = (1.0 - e1.x * e1.x) / max(e1.y, 1.0) * 4.0;
    let var2 = (1.0 - e2.x * e2.x) / max(e2.y, 1.0);
    let var3 = (1.0 - e3.x * e3.x) / max(e3.y, 1.0);
    let sig = sqrt(var1 + var2 + var3);
    var tot = 0.0;
    for (var k = 0u; k < 128u; k++) { tot += ecount(k).y; }
    let ok = e1.y > 4.0 && e2.y > 4.0 && e3.y > 4.0;
    let z = select(0.0, (s - 2.0) / max(sig, 1e-4), ok);
    setf(8u, select(0.0, s, ok));
    setf(9u, sig);
    setf(10u, z);
    if (sf(11u) < 0.0 && z > 5.0) { setf(11u, par[1]); }
    setf(12u, tot);
    mt[0] = abs(2.828427 - s);
    mt[1] = clamp(s / 2.828427, 0.0, 1.0);
    mt[4] = select(0.0, s, ok);
    mt[5] = tot / 1000.0;
    mt[6] = z;
    mt[7] = sf(11u);
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) { atomicStore(&st[IMG + i], 0u); }
    if (i < 8u) { setf(i, par[4u + i]); }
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

fn splat1(w: vec3<f32>, col: vec3<f32>) {
    let eye = vec3<f32>(par[4], par[5], par[6]);
    let at = vec3<f32>(par[8], par[9], par[10]);
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(par[7] * 0.5);
    let p = w - eye;
    let z = dot(p, fw);
    if (z < 0.1) { return; }
    let uv = vec2<f32>(dot(p, rt), dot(p, up)) * f / z;
    let px = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH));
    if (px.x < -2.0 || px.y < -2.0 || px.x > f32(PW) + 2.0 || px.y > f32(PH) + 2.0) { return; }
    let fl = floor(px - 0.5);
    let fr = px - 0.5 - fl;
    let x = i32(fl.x);
    let y = i32(fl.y);
    putpx(x, y, col * (1.0 - fr.x) * (1.0 - fr.y));
    putpx(x + 1, y, col * fr.x * (1.0 - fr.y));
    putpx(x, y + 1, col * (1.0 - fr.x) * fr.y);
    putpx(x + 1, y + 1, col * fr.x * fr.y);
}

// Every pair in flight (two sparks running apart) or just detected (two
// flashes on the sphere, the colour its result), into the picture.
@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let p = pair(i);
    let age = par[1] - p.born;
    if (age < 0.0 || age > FLIGHT + 2.5) { return; }
    // brighter while there are few
    let few = clamp(25.0 / pow(max(f32(i), 1.0), 0.5), 0.02, 1.0);
    if (age < FLIGHT) {
        let r = RDET * age / FLIGHT;
        let col = vec3<f32>(0.9, 0.75, 1.3) * 0.25 * few;
        // a short streak behind each spark
        for (var k = 0; k < 2; k++) {
            let rr = max(r - f32(k) * 0.05, 0.0);
            splat1(SRCP + p.d * rr, col * (1.0 - f32(k) * 0.3));
            splat1(SRCP - p.d * rr, col * (1.0 - f32(k) * 0.3));
        }
    } else {
        let s = age - FLIGHT;
        let fl = exp(-s * 5.0) * 1.2 + 0.05 * exp(-s * 0.6);
        let plus = vec3<f32>(0.25, 0.75, 1.5);
        let minus = vec3<f32>(1.5, 0.35, 0.6);
        splat1(SRCP + p.d * RDET, select(minus, plus, p.ra > 0.0) * fl * few);
        splat1(SRCP - p.d * RDET, select(minus, plus, p.rb > 0.0) * fl * few);
    }
}
