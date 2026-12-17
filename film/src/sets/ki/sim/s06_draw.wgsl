// Scene 06's net, made ready to draw (sim/s06.rs): published into the
// scene's state with normals and occlusion, rasterised into which quad each
// pixel sees nearest and into the key light's shadow map; and once, the
// marble's own shadow map.

@group(0) @binding(0) var<storage, read_write> pos: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> col: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> st: array<atomic<u32>>;
fn touch() { _ = pos[0]; _ = col[0]; _ = atomicLoad(&st[0]); }

const N: i32 = 128;
const NN: u32 = 16384u;
const QUADS: u32 = 16129u;
const NODE: u32 = 64u;
const VIS: u32 = 131136u;
const VW: i32 = 1280;
const VH: i32 = 720;
const SHC: u32 = 1052736u;
const SHB: u32 = 2101312u;
const SW: i32 = 1024;
const LC: vec3<f32> = vec3<f32>(0.0, -0.1, 0.0);
const LR: f32 = 1.7;
const FAR: f32 = 1e9;
// the widest a quad may cover, in pixels each way
const SPAN: i32 = 64;
// texels of the marble's shadow map baked a dispatch (the chunk at st[12])
const CHUNK: u32 = 65536u;

fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }
fn put(i: u32, v: f32) { atomicStore(&st[i], bitcast<u32>(v)); }
fn P(x: i32, y: i32) -> vec3<f32> { return pos[u32(clamp(y, 0, N - 1) * N + clamp(x, 0, N - 1))].xyz; }
fn light() -> vec3<f32> { return normalize(vec3<f32>(sf(8u), sf(9u), sf(10u)) + vec3<f32>(0.0, 1e-6, 0.0)); }

// Node i into the state: position, colour, normal and occlusion.
@compute @workgroup_size(64)
fn publish(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= NN) { return; }
    let x = i32(i % 128u);
    let y = i32(i / 128u);
    let p = P(x, y);
    let dx = P(x + 1, y) - P(x - 1, y);
    let dy = P(x, y + 1) - P(x, y - 1);
    var n = cross(dy, dx);
    n = select(vec3<f32>(0.0, 0.0, 1.0), n / max(length(n), 1e-9), length(n) > 1e-9);
    // the marble close along the normal (whichever side it is on), and the
    // fold the node lies in (its neighbours standing out past it)
    var o = n;
    if (k06_set(p + n * 0.03) < k06_set(p - n * 0.03)) { o = -n; }
    var occ = 0.0;
    var w = 1.0;
    for (var k = 1; k <= 4; k++) {
        let h = 0.04 * f32(k);
        occ += w * max(h - k06_set(p + o * h), 0.0);
        w *= 0.6;
    }
    let lap = (P(x + 1, y) + P(x - 1, y) + P(x, y + 1) + P(x, y - 1)) * 0.25 - p;
    let gap = max(length(dx) + length(dy), 1e-5) * 0.25;
    let fold = dot(lap, o) / gap;
    let ao = clamp(1.0 - 3.5 * occ, 0.25, 1.0) * clamp(1.0 - 0.8 * max(fold, 0.0), 0.4, 1.0);
    let b = NODE + i * 8u;
    put(b, p.x);
    put(b + 1u, p.y);
    put(b + 2u, p.z);
    atomicStore(&st[b + 3u], pack4x8unorm(vec4<f32>(clamp(col[i].xyz, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0)));
    atomicStore(&st[b + 4u], pack4x8snorm(vec4<f32>(n, ao * 2.0 - 1.0)));
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    let vis = u32(VW * VH);
    if (i < vis) {
        atomicStore(&st[VIS + i], 0xffffffffu);
    } else if (i < vis + u32(SW * SW)) {
        atomicStore(&st[SHC + i - vis], bitcast<u32>(FAR));
    }
}

// Barycentric weights of p in the triangle (a, b, c), or negative.
fn bary(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> vec3<f32> {
    let v0 = b - a;
    let v1 = c - a;
    let v2 = p - a;
    let den = v0.x * v1.y - v1.x * v0.y;
    if (abs(den) < 1e-12) { return vec3<f32>(-1.0); }
    let v = (v2.x * v1.y - v1.x * v2.y) / den;
    let w = (v0.x * v2.y - v2.x * v0.y) / den;
    return vec3<f32>(1.0 - v - w, v, w);
}

fn inside(w: vec3<f32>) -> bool { return min(w.x, min(w.y, w.z)) >= -1e-4; }

// Quad q's four corners (x, y on the picture, z depth), from the camera or the light.
fn corners(q: u32, eye: bool) -> array<vec3<f32>, 4> {
    let x = i32(q % 127u);
    let y = i32(q / 127u);
    var ps = array<vec3<f32>, 4>(P(x, y), P(x + 1, y), P(x, y + 1), P(x + 1, y + 1));
    var out: array<vec3<f32>, 4>;
    if (eye) {
        let e = vec3<f32>(sf(0u), sf(1u), sf(2u));
        let fw = normalize(vec3<f32>(sf(4u), sf(5u), sf(6u)) - e);
        let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
        let up = cross(rt, fw);
        let fl = 0.5 / tan(sf(3u) * 0.5);
        for (var k = 0; k < 4; k++) {
            let v = ps[k] - e;
            let z = dot(v, fw);
            let uv = vec2<f32>(dot(v, rt), dot(v, up)) * fl / max(z, 1e-4);
            out[k] = vec3<f32>(uv.x * f32(VH) + 0.5 * f32(VW), -uv.y * f32(VH) + 0.5 * f32(VH), z);
        }
    } else {
        let L = light();
        let lx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), L));
        let ly = cross(L, lx);
        for (var k = 0; k < 4; k++) {
            let v = ps[k] - LC;
            out[k] = vec3<f32>((dot(v, lx) / LR * 0.5 + 0.5) * f32(SW), (dot(v, ly) / LR * 0.5 + 0.5) * f32(SW), 8.0 - dot(v, L));
        }
    }
    return out;
}

// Quad q into the picture (its id under its depth) or the light's map (its depth).
fn raster(q: u32, eye: bool) {
    if (q >= QUADS) { return; }
    var c = corners(q, eye);
    if (eye && min(min(c[0].z, c[1].z), min(c[2].z, c[3].z)) < 0.05) { return; }
    let w = select(SW, VW, eye);
    let h = select(SW, VH, eye);
    let lo = vec2<i32>(floor(min(min(c[0].xy, c[1].xy), min(c[2].xy, c[3].xy))));
    let hi = vec2<i32>(floor(max(max(c[0].xy, c[1].xy), max(c[2].xy, c[3].xy))));
    // a quad wider than SPAN is edge-on to the eye or torn: skipped, so
    // no thread ever loops over more than SPAN squared pixels
    if (any(hi - lo > vec2<i32>(SPAN))) { return; }
    let a = max(lo, vec2<i32>(0));
    let b = min(hi, vec2<i32>(w - 1, h - 1));
    for (var y = a.y; y <= b.y; y++) {
        for (var x = a.x; x <= b.x; x++) {
            let pc = vec2<f32>(f32(x) + 0.5, f32(y) + 0.5);
            var z = -1.0;
            let t1 = bary(pc, c[0].xy, c[1].xy, c[2].xy);
            if (inside(t1)) {
                z = t1.x * c[0].z + t1.y * c[1].z + t1.z * c[2].z;
            } else {
                let t2 = bary(pc, c[1].xy, c[3].xy, c[2].xy);
                if (inside(t2)) { z = t2.x * c[1].z + t2.y * c[3].z + t2.z * c[2].z; }
            }
            if (z <= 0.0) { continue; }
            if (eye) {
                let key = (u32(clamp(z / 16.0, 0.0, 0.99999) * 262144.0) << 14u) | q;
                atomicMin(&st[VIS + u32(y * VW + x)], key);
            } else {
                atomicMin(&st[SHC + u32(y * SW + x)], bitcast<u32>(z));
            }
        }
    }
}

@compute @workgroup_size(64)
fn raster_eye(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    raster(id.x, true);
}

@compute @workgroup_size(64)
fn raster_light(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    raster(id.x, false);
}

// The marble's shadow map, a chunk a frame over the first frames: each
// texel's ray from the light to the set.
@compute @workgroup_size(64)
fn bake(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = atomicLoad(&st[12u]) * CHUNK + id.x;
    if (id.x >= CHUNK || i >= u32(SW * SW)) { return; }
    let L = light();
    let lx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), L));
    let ly = cross(L, lx);
    let s = (vec2<f32>(f32(i % u32(SW)), f32(i / u32(SW))) + 0.5) / f32(SW) * 2.0 - 1.0;
    let o = LC + (lx * s.x + ly * s.y) * LR + L * 4.0;
    var t = 0.0;
    var z = FAR;
    for (var k = 0; k < 128; k++) {
        let d = k06_set(o - L * t);
        if (d < 0.001) { z = 4.0 + t; break; }
        t += d * 0.9;
        if (t > 8.0) { break; }
    }
    atomicStore(&st[SHB + i], bitcast<u32>(z));
}
