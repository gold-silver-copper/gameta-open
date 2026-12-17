// Scene 04's picture: every star projected by the camera the scene flies
// (gstate 0..8) into a sharp picture (additive, fixed point), shrunk into
// a coarse glow, which scene_04.wgsl shows. Unassigned stars are white; the first
// assignment floods them with their cluster's colour, a front running out
// from every seed at one speed, so the fronts meet exactly on the borders
// between the clusters.

@group(0) @binding(0) var<storage, read_write> pts: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> lab: array<u32>;
@group(0) @binding(2) var<storage, read_write> st: array<atomic<u32>>;
fn touch() { _ = pts[0]; _ = lab[0]; _ = atomicLoad(&st[0]); }
fn sf(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&st[i])); }
fn sv(i: u32) -> vec3<f32> { return vec3<f32>(sf(i), sf(i + 1u), sf(i + 2u)); }
const Q: f32 = 262144.0;

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i < PW * PH * 3u) { atomicStore(&st[IMG + i], 0u); }
}

fn put(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let q = vec3<u32>(min(c * Q, vec3<f32>(1e9)));
    if (q.x + q.y + q.z == 0u) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 3u;
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}

// The glow: the picture summed in blocks of 8 x 8, after the splat.
@compute @workgroup_size(64)
fn shrink(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= GW * GH) { return; }
    let bx = (i % GW) * (PW / GW);
    let by = (i / GW) * (PH / GH);
    var s = vec3<u32>(0u);
    for (var y = 0u; y < PH / GH; y++) {
        for (var x = 0u; x < PW / GW; x++) {
            let at = IMG + ((by + y) * PW + bx + x) * 3u;
            s += vec3<u32>(atomicLoad(&st[at]), atomicLoad(&st[at + 1u]), atomicLoad(&st[at + 2u])) >> vec3<u32>(6u);
        }
    }
    let at = IMG + PW * PH * 3u + i * 3u;
    atomicStore(&st[at], s.x);
    atomicStore(&st[at + 1u], s.y);
    atomicStore(&st[at + 2u], s.z);
}

struct Cam { eye: vec3<f32>, fw: vec3<f32>, rt: vec3<f32>, up: vec3<f32>, f: f32 };

fn cam() -> Cam {
    let eye = sv(0u);
    let fw = normalize(sv(4u) - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    return Cam(eye, fw, rt, cross(rt, fw), 0.5 / tan(sf(3u) * 0.5));
}

// A point of light at world p: a bilinear point, or a soft disc up close.
fn star(cm: Cam, id: u32, w: vec3<f32>, col: vec3<f32>, size: f32) {
    let p = w - cm.eye;
    let z = dot(p, cm.fw);
    if (z < 0.15) { return; }
    let uv = vec2<f32>(dot(p, cm.rt), dot(p, cm.up)) * cm.f / z;
    let px = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH));
    if (px.x < -4.0 || px.y < -4.0 || px.x > f32(PW) + 4.0 || px.y > f32(PH) + 4.0) { return; }
    // brightness falls with distance, gently: a galaxy far off still glows
    let c = col * (524288.0 / f32(N)) / (1.0 + z * z * 0.0016) * smoothstep(0.15, 1.2, z);
    let rad = size * f32(PH) * cm.f / z;
    if (rad < 0.9) {
        // one pixel, drawn by its share of the point's spread: a new draw
        // each frame, which the film's frames gather into the bilinear point
        let fl = floor(px - 0.5);
        let fr = px - 0.5 - fl;
        let x = i32(fl.x) + select(0, 1, rnd(id, 0x51u + u32(sf(7u))) < fr.x);
        let y = i32(fl.y) + select(0, 1, rnd(id, 0x77u + u32(sf(7u))) < fr.y);
        put(x, y, c);
    } else {
        // a near star: a soft disc, a few random points of it each frame
        let r = min(rad, 4.0) * 0.6;
        let n = u32(clamp(rad * rad * 0.5, 1.0, 4.0));
        let fr = u32(sf(7u));
        for (var j = 0u; j < n; j++) {
            let a = rnd(id, 0x93u + fr * 4u + j) * 6.2831853;
            let d = sqrt(-2.0 * log(max(rnd(id, 0x3au + fr * 4u + j), 1e-4))) * r;
            let q = px + vec2<f32>(cos(a), sin(a)) * d;
            put(i32(floor(q.x)), i32(floor(q.y)), c / f32(n));
        }
    }
}

// The stars' own light by part: a warm bulge or elliptical core, blue-white
// young arms, the disk between, the faint halo.
fn tint(part: u32) -> vec3<f32> {
    switch part {
        case 0u: { return vec3<f32>(1.0, 0.8, 0.58) * 0.5; }
        case 1u: { return vec3<f32>(0.7, 0.84, 1.0) * 1.2; }
        case 2u: { return vec3<f32>(1.0, 0.9, 0.78) * 0.6; }
        default: { return vec3<f32>(0.95, 0.88, 0.8) * 0.42; }
    }
}

@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let cm = cam();
    let w = pts[i];
    let part = u32(w.w) % 4u;
    let tn = tint(part);
    let lum = dot(tn, vec3<f32>(0.3, 0.5, 0.2));
    let white = mix(vec3<f32>(lum), tn, 0.35) * (0.5 + 0.25 * rnd(i, 3u));
    let l = lab[i];
    let cur = l & 0xffu;
    let was = (l >> 8u) & 0xffu;
    var col = white;
    if (cur < K) {
        let mine = mix(pal(cur) * lum * 1.15, tn, 0.18);
        if (was >= K) {
            // the first assignment: the flood from the seed
            let front = sf(8u) - distance(w.xyz, sv(CEN + cur * 8u + 4u));
            if (front > 0.0) {
                let x = front / max(sf(9u), 1e-3);
                col = mix(white, mine * (1.0 + 3.5 * exp(-x * 3.0)), smoothstep(0.0, 0.25, x));
            }
        } else if (was != cur) {
            // a star that changed cluster this iteration: a flash from old to new
            let f = sf(10u);
            col = mix(pal(was) * lum * 1.15, mine, f) * (1.0 + 3.0 * (1.0 - f));
        } else {
            col = mine;
        }
    }
    star(cm, i, w.xyz, col, 0.022);
}

// Each centroid's path: its last positions, a fading line of its colour.
@compute @workgroup_size(64)
fn trails(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let k = id.x / TRAIL;
    let s = id.x % TRAIL;
    if (k >= K || sf(15u) < 0.5) { return; }
    let cm = cam();
    let b = CEN + k * 8u;
    var a = mix(sv(b + 4u), sv(b), sf(11u));
    if (s > 0u) { a = sv(TR + (k * TRAIL + s - 1u) * 4u); }
    let e = sv(TR + (k * TRAIL + s) * 4u);
    let len = distance(a, e);
    if (len < 1e-3) { return; }
    let n = u32(clamp(len * 6.0, 2.0, 160.0));
    let fade = 1.0 - f32(s) / f32(TRAIL);
    for (var j = 0u; j < n; j++) {
        let f = (f32(j) + 0.5) / f32(n);
        star(cm, id.x * 160u + j, mix(a, e, f), pal(k) * 3.0 * fade * fade, 0.0);
    }
}
