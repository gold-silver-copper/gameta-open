// Scene 06 (spin): 2^20 silver atoms through three Stern-Gerlach magnets,
// on the GPU. Each atom (by its index, hashed) leaves the oven at its own
// time with its own speed and a random pure spin (uniform on the Bloch
// sphere: an unpolarised beam). Magnet A measures S_z by Born's rule (up
// with probability (1 + n_z) / 2) and the spin collapses onto the result;
// the down beam is stopped. B measures S_x of the up beam; -x is stopped.
// C measures S_z again: the +x beam, all "up" before B, splits half and
// half. Inside a magnet the force is constant: a parabola, its sideways
// reach scaling as 1 / v^2 (a slow atom is in the field longer).
// Every frame each atom is placed at its point now: if in flight it is splatted into a picture from the
// camera (colour by what it was last measured as, and the nearest depth
// per pixel, for occlusion by the magnets); if it has reached the screen
// it lands in the hit map (in the frame it arrives); if it hit a stop, it
// is counted.
// state: 0..8 the camera (CPU), 8..16 counts (finish), 16 t, 17 emission
// end, 18 the last frame's t (-1: none), 19 1 to start the screen again, IMG the picture (rgb, u32 / 65536), DEP the depth (f32 bits), HIT
// the screen's hits 256 x 256 (y 0..2.4 by z -1.2..1.2), up then down.

const NA: u32 = 1048576u;
const PW: u32 = 1280u;
const PH: u32 = 720u;
const IMG: u32 = 64u;
const DEP: u32 = IMG + PW * PH * 3u;
const HIT: u32 = DEP + PW * PH;
const HN: u32 = 256u;
const XS: f32 = -6.5;
const XE: f32 = 6.0;
const SLOPE: f32 = 0.09;
const BEAM: f32 = 1.2;

@group(0) @binding(0) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(1) var<storage, read_write> mt: array<f32>;
fn touch() { _ = atomicLoad(&st[0]); _ = mt[0]; }
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }
fn gau(a: u32, b: u32) -> f32 {
    let u = max(rnd(a, b), 1e-7);
    let v = rnd(a, b + 101u);
    return sqrt(-2.0 * log(u)) * cos(6.2831853 * v);
}

fn g(x: f32, a: f32, b: f32) -> f32 {
    if (x < a) { return 0.0; }
    if (x < b) { return SLOPE * (x - a) * (x - a) / (2.0 * (b - a)); }
    return SLOPE * ((b - a) * 0.5 + (x - b));
}
// Path p's offset (y, z) from the beam line at x, for an atom k times as
// deflectable as the design atom (k = (3 / v)^2).
fn off(p: u32, x: f32, k: f32) -> vec2<f32> {
    let ga = g(x, -4.6, -3.4) * k;
    let gb = g(x, -1.0, 0.4) * k;
    let gc = g(x, 2.4, 3.6) * k;
    if (p == 0u) { return vec2<f32>(-ga, 0.0); }
    if (p == 1u) { return vec2<f32>(ga, -gb); }
    if (p == 2u) { return vec2<f32>(ga + gc, gb); }
    return vec2<f32>(ga - gc, gb);
}
fn stop_x(p: u32) -> f32 {
    if (p == 0u) { return -2.2; }
    if (p == 1u) { return 1.4; }
    return XE;
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) { atomicStore(&st[IMG + i], 0u); }
    if (i < PW * PH) { atomicStore(&st[DEP + i], 0x7f000000u); }
    if (sf(19u) > 0.5) {
        if (i < 2u * HN * HN) { atomicStore(&st[HIT + i], 0u); }
        if (i < 8u) { atomicStore(&st[8u + i], 0u); }
    }
}

fn put(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 3u;
    let q = vec3<u32>(min(c * 65536.0, vec3<f32>(1e8)));
    if (q.x + q.y + q.z == 0u) { return; }
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}

// Born's rule along axis a for Bloch vector n: up with (1 + n.a) / 2;
// the spin then collapses onto +a or -a (the next call's n).
fn measure(n: vec3<f32>, a: vec3<f32>, u: f32) -> bool {
    return u < 0.5 * (1.0 + dot(n, a));
}

@compute @workgroup_size(256)
fn fly(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NA) { return; }
    let t = sf(16u);
    let tend = sf(17u);
    // emission: faster and faster, from 0.3 s to tend
    let r = (f32(i) + rnd(i, 1u)) / f32(NA);
    let born = 0.3 + (tend - 0.3) * pow(r, 0.6);
    if (t < born) { return; }
    let v = 2.75 + 0.6 * rnd(i, 2u);
    let k = (3.0 / v) * (3.0 / v);
    // the spin: uniform on the sphere, then three measurements
    let cz = rnd(i, 3u) * 2.0 - 1.0;
    let ph = rnd(i, 4u) * 6.2831853;
    let sr = sqrt(max(1.0 - cz * cz, 0.0));
    let n = vec3<f32>(sr * cos(ph), sr * sin(ph), cz);
    var p = 0u;
    if (!measure(n, vec3<f32>(0.0, 0.0, 1.0), rnd(i, 5u))) {
        p = 0u;
    } else if (!measure(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), rnd(i, 6u))) {
        p = 1u;
    } else if (measure(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), rnd(i, 7u))) {
        p = 2u;
    } else {
        p = 3u;
    }
    let x = XS + (t - born) * v;
    // the beam's width and divergence
    let jy = gau(i, 8u) * 0.022 + gau(i, 9u) * 0.0025 * (x - XS);
    let jz = gau(i, 10u) * 0.022 + gau(i, 11u) * 0.0025 * (x - XS);
    if (x >= stop_x(p)) {
        // counted once: in the frame it arrives
        let was = XS + (sf(18u) - born) * v;
        if (sf(18u) >= born && was >= stop_x(p)) { return; }
        if (p < 2u) {
            atomicAdd(&st[8u + p], 1u);
            return;
        }
        atomicAdd(&st[8u + p], 1u);
        let o = off(p, XE, k);
        let hy = (BEAM + o.x + jy - 0.6) / 2.4 * f32(HN);
        let hz = (o.y + jz + 1.2) / 2.4 * f32(HN);
        if (hy >= 0.0 && hz >= 0.0 && hy < f32(HN) && hz < f32(HN)) {
            atomicAdd(&st[HIT + (p - 2u) * HN * HN + u32(hy) * HN + u32(hz)], 1u);
        }
        return;
    }
    let o = off(p, x, k);
    let pos = vec3<f32>(x, BEAM + o.x + jy, o.y + jz);
    // its colour: white until A, then what it was last found to be
    var col = vec3<f32>(1.0, 0.95, 0.9);
    if (x > -4.3) {
        if (p == 0u) { col = vec3<f32>(0.35, 0.6, 1.6); }
        else if (x < -0.6) { col = vec3<f32>(1.6, 0.6, 0.15); }
        else if (p == 1u) { col = vec3<f32>(0.4, 1.4, 0.7); }
        else if (x < 2.7) { col = vec3<f32>(1.3, 1.2, 0.5); }
        else if (p == 2u) { col = vec3<f32>(1.6, 0.6, 0.15); }
        else { col = vec3<f32>(0.35, 0.6, 1.6); }
    }
    // into the camera's picture
    let eye = vec3<f32>(sf(0u), sf(1u), sf(2u));
    let at = vec3<f32>(sf(4u), sf(5u), sf(6u));
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(sf(3u) * 0.5);
    let q = pos - eye;
    let z = dot(q, fw);
    if (z < 0.05) { return; }
    let uv = vec2<f32>(dot(q, rt), dot(q, up)) * f / z;
    let px = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH));
    if (px.x < 0.0 || px.y < 0.0 || px.x >= f32(PW) - 1.0 || px.y >= f32(PH) - 1.0) { return; }
    let b = 0.08 * min(9.0 / (z * z), 4.0);
    let fl = floor(px - 0.5);
    let fr = px - 0.5 - fl;
    let xi = i32(fl.x);
    let yi = i32(fl.y);
    put(xi, yi, col * b * (1.0 - fr.x) * (1.0 - fr.y));
    put(xi + 1, yi, col * b * fr.x * (1.0 - fr.y));
    put(xi, yi + 1, col * b * (1.0 - fr.x) * fr.y);
    put(xi + 1, yi + 1, col * b * fr.x * fr.y);
    let pi = u32(px.y) * PW + u32(px.x);
    atomicMin(&st[DEP + pi], bitcast<u32>(z));
}

@compute @workgroup_size(1)
fn finish() {
    touch();
    let sa = f32(atomicLoad(&st[8u]));
    let sb = f32(atomicLoad(&st[9u]));
    let up = f32(atomicLoad(&st[10u]));
    let dn = f32(atomicLoad(&st[11u]));
    let prev = sf(15u);
    let hits = up + dn;
    mt[0] = select(1.0, abs(up - dn) / max(up + dn, 1.0), up + dn > 0.0);
    mt[1] = (sa + sb + up + dn) / f32(NA);
    mt[2] = hits;
    mt[3] = clamp((hits - prev) / 2000.0, 0.0, 1.0);
    mt[4] = up / f32(NA);
    mt[5] = dn / f32(NA);
    mt[6] = sa / f32(NA);
    mt[7] = sb / f32(NA);
    atomicStore(&st[12u], bitcast<u32>(up));
    atomicStore(&st[13u], bitcast<u32>(dn));
    atomicStore(&st[14u], bitcast<u32>(mt[3]));
    atomicStore(&st[15u], bitcast<u32>(hits));
}
