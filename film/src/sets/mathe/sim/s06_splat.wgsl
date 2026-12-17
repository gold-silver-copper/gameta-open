// MATHEMATIK's parametric surface splatter (scenes 06 and 07): each frame
// up to four surfaces, each sampled on a grid of (u, v) in 0..1, are
// projected by the camera in the header into a PW x PH visibility buffer:
// pass `depth` keeps each pixel's nearest depth (atomicMin of the float's
// bits), pass `paint` lets the nearest samples write their normal and
// (surface, u, v). The fragment shader shades from those.
//
// st: [0..64) the header (eye xyz, fov, at xyz, _, the scene's parameters
// 8..48, the surfaces 48..64 as kind, nu, nv, mat); from 64 depth, normal
// (octahedral 16:16); 32..40 each surface's net (a, b: lines of u, v; 0 whole); 40..44 each surface's share of points kept, info (mat 4 | u 14 | v 14), PW x PH each.
// The scene's own WGSL, joined after this, defines
//   fn surf(kind: u32, u: f32, v: f32) -> vec4<f32>  (xyz, w < 0: no point)

@group(0) @binding(0) var<storage, read_write> st: array<atomic<u32>>;
const PW: u32 = 1280u;
const PH: u32 = 720u;
const DEP: u32 = 64u;
const NRM: u32 = 921664u;
const INF: u32 = 1843264u;
fn P(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }
fn hash1(n: u32) -> f32 {
    var x = n * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return f32((x >> 22u) ^ x) / 4294967296.0;
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= PW * PH) { return; }
    atomicStore(&st[DEP + i], 0x7f7fffffu);
    atomicStore(&st[NRM + i], 0u);
    atomicStore(&st[INF + i], 0u);
}

struct Smp { ok: bool, z: f32, px: vec2<f32>, h: f32, n: vec3<f32>, info: u32 };

fn proj(p: vec3<f32>, eye: vec3<f32>, fw: vec3<f32>, rt: vec3<f32>, up: vec3<f32>, f: f32) -> vec3<f32> {
    let q = p - eye;
    let z = dot(q, fw);
    let uv = vec2<f32>(dot(q, rt), dot(q, up)) * f / max(z, 1e-4);
    return vec3<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH), z);
}

fn sample(i0: u32) -> Smp {
    var out = Smp(false, 0.0, vec2<f32>(0.0), 0.0, vec3<f32>(0.0), 0u);
    var i = i0;
    var k = 0u;
    var nu = 0u;
    var nv = 0u;
    var found = false;
    for (var j = 0u; j < 4u; j++) {
        nu = u32(P(49u + j * 4u));
        nv = u32(P(50u + j * 4u));
        if (i < nu * nv) { k = j; found = true; break; }
        i -= nu * nv;
    }
    if (!found) { return out; }
    let kind = u32(P(48u + k * 4u));
    let mat = u32(P(51u + k * 4u));
    let du = 1.0 / f32(nu);
    let dv = 1.0 / f32(nv);
    let u = (f32(i % nu) + 0.5) * du;
    let v = (f32(i / nu) + 0.5) * dv;
    // a dissolve: each surface keeps the share P(40 + k) of its points
    if (hash1(i0) >= P(40u + k)) { return out; }
    // a net: only the points near every 1/a-th u and 1/b-th v line
    let net = vec2<f32>(P(32u + k * 2u), P(33u + k * 2u));
    if (net.x > 0.0) {
        let g = fract(vec2<f32>(u, v) * net);
        if (g.x > 0.012 * net.x && g.y > 0.004 * net.y) { return out; }
    }
    let p = surf(kind, u, v);
    if (p.w < 0.0) { return out; }
    let a0 = surf(kind, u + du * 0.5, v);
    let a1 = surf(kind, u - du * 0.5, v);
    let b0 = surf(kind, u, v + dv * 0.5);
    let b1 = surf(kind, u, v - dv * 0.5);
    if (min(min(a0.w, a1.w), min(b0.w, b1.w)) < 0.0) { return out; }
    let pu = a0.xyz - a1.xyz;
    let pv = b0.xyz - b1.xyz;
    let c = cross(pu, pv);
    if (dot(c, c) < 1e-20) { return out; }
    let n = normalize(c);
    let eye = vec3<f32>(P(0u), P(1u), P(2u));
    let at = vec3<f32>(P(4u), P(5u), P(6u));
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(P(3u) * 0.5);
    let s = proj(p.xyz, eye, fw, rt, up, f);
    if (s.z < 0.05) { return out; }
    // the cell's size on screen: the footprint that leaves no holes
    let su = length(pu) * f * f32(PH) / s.z;
    let sv = length(pv) * f * f32(PH) / s.z;
    out.ok = true;
    out.z = s.z;
    out.px = s.xy;
    out.h = clamp(max(su, sv) * 0.55 + 0.35, 0.5, select(3.5, 1.1, net.x > 0.0));
    out.n = n;
    let qu = u32(clamp(u, 0.0, 1.0) * 16383.0);
    let qv = u32(clamp(v, 0.0, 1.0) * 16383.0);
    out.info = (mat << 28u) | (qu << 14u) | qv;
    return out;
}

fn total() -> u32 {
    var n = 0u;
    for (var j = 0u; j < 4u; j++) { n += u32(P(49u + j * 4u)) * u32(P(50u + j * 4u)); }
    return n;
}

fn oct(n: vec3<f32>) -> u32 {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if (n.z < 0.0) { p = (1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0)); }
    let q = vec2<u32>(clamp(p * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) * 65535.0);
    return (q.x << 16u) | q.y;
}

@compute @workgroup_size(256)
fn depth(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.y * 65535u * 256u + gid.x;
    if (i >= total()) { return; }
    let s = sample(i);
    if (!s.ok) { return; }
    let zb = bitcast<u32>(s.z);
    let x0 = i32(floor(s.px.x - s.h + 0.5));
    let x1 = i32(floor(s.px.x + s.h - 0.5));
    let y0 = i32(floor(s.px.y - s.h + 0.5));
    let y1 = i32(floor(s.px.y + s.h - 0.5));
    for (var y = max(y0, 0); y <= min(y1, i32(PH) - 1); y++) {
        for (var x = max(x0, 0); x <= min(x1, i32(PW) - 1); x++) {
            atomicMin(&st[DEP + u32(y) * PW + u32(x)], zb);
        }
    }
}

@compute @workgroup_size(256)
fn paint(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.y * 65535u * 256u + gid.x;
    if (i >= total()) { return; }
    let s = sample(i);
    if (!s.ok) { return; }
    let on = oct(s.n);
    let x0 = i32(floor(s.px.x - s.h + 0.5));
    let x1 = i32(floor(s.px.x + s.h - 0.5));
    let y0 = i32(floor(s.px.y - s.h + 0.5));
    let y1 = i32(floor(s.px.y + s.h - 0.5));
    for (var y = max(y0, 0); y <= min(y1, i32(PH) - 1); y++) {
        for (var x = max(x0, 0); x <= min(x1, i32(PW) - 1); x++) {
            let at = u32(y) * PW + u32(x);
            let zmin = bitcast<f32>(atomicLoad(&st[DEP + at]));
            if (s.z <= zmin * 1.0008 + 1e-4) {
                atomicStore(&st[NRM + at], on);
                atomicStore(&st[INF + at], s.info);
            }
        }
    }
}
