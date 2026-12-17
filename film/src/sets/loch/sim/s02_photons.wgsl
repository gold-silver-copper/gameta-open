// Scene 02's GPU: 8192 photons in four waves, fired in fans of eight
// planes past a Schwarzschild hole (M = 1) at impact parameters crowding
// the critical 3 sqrt(3). Each is integrated from its launch every frame
// (x'' = -3/2 h^2 x / r^5, h = |x x v|: exactly the orbit u'' = -u + 3u^2,
// velocity Verlet) up to where its light has got to, and its last stretch
// is splatted into a screen-sized picture seen by the scene's camera
// (fixed point, atomic adds). The two hero photons' paths (integrated in
// f64 on the CPU) and the guides are splatted by `lines`.
//
// st: [0..16) header (eye xyz, fov, at xyz, t, len, speed, trail, hero
// points a, hero points b, guide points, 0, 0); from IMG the picture, 3 u32
// a pixel (1/4096).

const NPH: u32 = 8192u;
const IMG: u32 = 16u;
const PW: u32 = 960u;
const PH: u32 = 540u;
const BC: f32 = 5.196152;
const FIX: f32 = 4096.0;

@group(0) @binding(0) var<storage, read_write> st: array<atomic<u32>>;
@group(0) @binding(1) var<storage, read_write> hero: array<vec4<f32>>;
fn touch() { _ = atomicLoad(&st[0]); _ = hero[0]; }
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) { atomicStore(&st[IMG + i], 0u); }
}

fn put(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 3u;
    let q = vec3<u32>(clamp(c * FIX, vec3<f32>(0.0), vec3<f32>(1e7)));
    if (q.x + q.y + q.z == 0u) { return; }
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}

struct Cam { eye: vec3<f32>, fw: vec3<f32>, rt: vec3<f32>, up: vec3<f32>, f: f32 };

fn cam() -> Cam {
    let eye = vec3<f32>(sf(0u), sf(1u), sf(2u));
    let at = vec3<f32>(sf(4u), sf(5u), sf(6u));
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    return Cam(eye, fw, rt, cross(rt, fw), 0.5 / tan(sf(3u) * 0.5));
}

// A point of light into the picture (bilinear), dimmed by distance.
fn splat(c: Cam, p: vec3<f32>, col: vec3<f32>) {
    let q = p - c.eye;
    let z = dot(q, c.fw);
    if (z < 0.5) { return; }
    let uv = vec2<f32>(dot(q, c.rt), dot(q, c.up)) * c.f / z;
    let px = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH)) - 0.5;
    if (px.x < -2.0 || px.y < -2.0 || px.x > f32(PW) + 2.0 || px.y > f32(PH) + 2.0) { return; }
    let fl = floor(px);
    let fr = px - fl;
    let x = i32(fl.x);
    let y = i32(fl.y);
    let k = col * (900.0 / (z * z));
    put(x, y, k * (1.0 - fr.x) * (1.0 - fr.y));
    put(x + 1, y, k * fr.x * (1.0 - fr.y));
    put(x, y + 1, k * (1.0 - fr.x) * fr.y);
    put(x + 1, y + 1, k * fr.x * fr.y);
}

fn acc(x: vec3<f32>, h2: f32) -> vec3<f32> {
    let r2 = dot(x, x);
    let r = sqrt(r2);
    return -1.5 * h2 * x / (r2 * r2 * r);
}

// The fans: photon i in plane i % 8, wave (i / 8) % 4.
@compute @workgroup_size(64)
fn fans(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NPH) { return; }
    let c = cam();
    let t = sf(7u);
    let speed = sf(9u);
    let trail = sf(10u);
    let k = i % 8u;
    let j = i / 8u;
    let w = j % 4u;
    let m = j / 4u;
    let fire = 1.0 + f32(w) * 3.4 + f32(k) * 0.04;
    let head = (t - fire) * speed;
    if (head <= 0.0) { return; }
    let v0 = (f32(m) + rnd(i, 1u)) / 128.0 - 1.0;
    let b = BC + sign(v0) * 4.6 * pow(abs(v0), 2.4);
    let pa = f32(k) * 3.14159265 / 8.0;
    let off = vec3<f32>(0.0, sin(pa), cos(pa));
    var x = vec3<f32>(-36.0, 0.0, 0.0) + off * b;
    var v = vec3<f32>(1.0, 0.0, 0.0);
    let h2 = b * b;
    // colour by fate: falling warm, escaping cold, the near-critical gold
    let near = exp(-abs(b - BC) * 3.0);
    var col = select(vec3<f32>(0.3, 0.55, 1.0), vec3<f32>(1.0, 0.32, 0.08), b < BC);
    col = mix(col, vec3<f32>(1.0, 0.78, 0.35), near);
    let main = select(0.14, 1.0, k == 0u);
    col *= main * (0.6 + 0.8 * near);
    var lam = 0.0;
    var a = acc(x, h2);
    let lmax = min(head, 260.0);
    let lfrom = head - trail;
    for (var s = 0; s < 3000; s++) {
        let r = length(x);
        let dl = 0.08 * clamp(r / 6.0, 1.0, 2.5);
        v += a * (0.5 * dl);
        x += v * dl;
        a = acc(x, h2);
        v += a * (0.5 * dl);
        lam += dl;
        if (lam > lfrom) {
            let f = clamp((lam - lfrom) / trail, 0.0, 1.0);
            splat(c, x, col * (f * f * dl * 1.2));
        }
        if (lam >= lmax || r < 2.02 || r > 60.0) { break; }
    }
    if (head < 260.0 && length(x) >= 2.02 && length(x) <= 60.0) {
        splat(c, x, col * 2.5);
    }
}

// The heroes' paths and the guides: the photon sphere r = 3 and the two
// critical lines z = +-3 sqrt(3) in the main plane.
@compute @workgroup_size(64)
fn lines(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    let c = cam();
    let t = sf(7u);
    let na = u32(sf(11u));
    let nb = u32(sf(12u));
    let ng = u32(sf(13u));
    if (i >= na + nb + ng) { return; }
    let p = hero[i];
    if (i < na + nb) {
        // p.w: the path length at this point; the heroes fly at `speed`
        let head = (t - sf(14u)) * sf(9u);
        if (p.w > head) { return; }
        let gone = head - p.w;
        var col = select(vec3<f32>(1.0, 0.82, 0.4), vec3<f32>(1.0, 0.25, 0.12), i >= na);
        col *= 0.05 * (0.35 + 3.0 * exp(-gone / 8.0)) * 2.0;
        splat(c, p.xyz, col);
        if (gone < 0.06) { splat(c, p.xyz, col * 60.0); }
    } else {
        let fade = clamp((t - 0.5) / 2.0, 0.0, 1.0);
        splat(c, p.xyz, vec3<f32>(0.25, 0.4, 0.8) * 0.02 * fade * p.w);
    }
}
