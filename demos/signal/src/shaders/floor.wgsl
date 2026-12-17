// The seafloor off Bilbao: Terrarium's heights on a grid in a local space
// (metres, y up, heights times `shape.x` when the relief is exaggerated),
// with a fine patch round the camera where the sediment has its own shape:
// sand ripples on the shelf, mounds and burrows in the abyssal mud, and
// MAREA lying in it, buried here, bare there, its pulses of light spilling
// on the floor beside it.
//
// Sunlight comes down through the water and each colour dies at its own
// depth (red first, blue last: Jerlov's open-ocean attenuation, roughly);
// in the shallows the surface's waves focus it into caustics and shafts.
// Below a few hundred metres the only light is the camera's lamp, a cone
// in the water. On the slope a relief view (contours and a light for
// sight, labelled as such on screen) shows the shape the dark hides.

import package::engine::math::sat;
import package::engine::noise::fbm;
import package::engine::view::eng;

struct Floor {
    // West-north corner (x, z) and size (w, d), metres.
    rect: vec4<f32>,
    // Height scale, sediment detail, grid cells a side, the fine patch's half size (m; 0 none).
    shape: vec4<f32>,
    // Lamp strength, its range (m), the cone's cosine, sunlight at the surface.
    lamp: vec4<f32>,
    // The camera's forward direction, time.
    fwd: vec4<f32>,
    // How far one sees (m), exposure, relief view, shafts.
    water: vec4<f32>,
    // The cable near the camera: a point on it (x, z) and its direction (x, z).
    cable: vec4<f32>,
    // Km along the cable at that point, pulse speed (km/s), spacing (km), pulse gain.
    flow: vec4<f32>,
    // The fine patch's centre (x, z), the heights' grid size (columns, rows).
    near: vec4<f32>,
};

@group(1) @binding(0) var<uniform> F: Floor;
@group(1) @binding(1) var<storage, read> heights: array<f32>;

// Attenuation per metre of red, green and blue light in clear ocean water.
const K: vec3<f32> = vec3<f32>(0.32, 0.055, 0.028);
// The cable's colour, as lines.wgsl draws it.
const GLASS: vec3<f32> = vec3<f32>(0.35, 0.9, 1.0);

fn texel(i: vec2<i32>) -> f32 {
    let dims = vec2<i32>(F.near.zw);
    let c = clamp(i, vec2<i32>(0), dims - 1);
    let k = u32(c.y * dims.x + c.x);
    if (k >= arrayLength(&heights)) { return -1.0; }
    return heights[k];
}

// The data's height (m, unexaggerated) at uv, bilinear, as the CPU reads it.
fn h_true(uv: vec2<f32>) -> f32 {
    let f = uv * F.near.zw - 0.5;
    let i = vec2<i32>(floor(f));
    let w = f - floor(f);
    let a = texel(i);
    let b = texel(i + vec2<i32>(1, 0));
    let c = texel(i + vec2<i32>(0, 1));
    let d = texel(i + vec2<i32>(1, 1));
    // Under water only: the land is not this layer's.
    return min(mix(mix(a, b, w.x), mix(c, d, w.x), w.y), -1.0);
}

fn uv_of(xz: vec2<f32>) -> vec2<f32> {
    return (xz - F.rect.xy) / F.rect.zw;
}

fn h_base(xz: vec2<f32>) -> f32 {
    return h_true(uv_of(xz)) * F.shape.x;
}

// Distance (m) from the cable's line across the floor, and km along it.
fn cable_frame(xz: vec2<f32>) -> vec2<f32> {
    let d = normalize(F.cable.zw + vec2<f32>(1e-6, 0.0));
    let r = xz - F.cable.xy;
    let across = r.x * d.y - r.y * d.x;
    return vec2<f32>(across, F.flow.x + dot(r, d) / 1000.0);
}

// The sediment's own shape (m, true scale) at a point `depth` metres down.
fn detail(xz: vec2<f32>, depth: f32) -> f32 {
    // Shelf sand: wave ripples across the swell, megaripples, low lumps.
    let dir = normalize(vec2<f32>(0.8, 0.6));
    let bend = fbm(vec3<f32>(xz * 0.05, 3.0), 2) * 5.0;
    let ph = dot(xz, dir) * 7.5 + bend;
    let crest = 1.0 - abs(sin(ph * 0.5));
    let ripples = (crest * crest - 0.4) * 0.05;
    let mega = sin(dot(xz, vec2<f32>(0.6, -0.8)) * 0.5 + bend * 0.4) * 0.12;
    let sand = ripples + mega + fbm(vec3<f32>(xz * 0.04, 0.0), 3) * 0.5;
    // Abyssal mud: smooth mounds, and the pits of burrowing animals.
    let mounds = fbm(vec3<f32>(xz * 0.15, 7.0), 3) * 0.5 + fbm(vec3<f32>(xz * 0.9, 9.0), 2) * 0.08;
    let cell = floor(xz * 0.5);
    let jit = fract(sin(vec2<f32>(dot(cell, vec2<f32>(127.1, 311.7)), dot(cell, vec2<f32>(269.5, 183.3)))) * 43758.5);
    let pit_at = (cell + 0.2 + jit * 0.6) * 2.0;
    let pd = length(xz - pit_at);
    let pit = -0.08 * exp(-pd * pd * 60.0) + 0.03 * exp(-pow((pd - 0.12) * 18.0, 2.0));
    let mud = mounds + pit * 1.5 * step(0.35, jit.x);
    var h = mix(sand, mud, sat((depth - 150.0) / 600.0));
    // Round the cable: scoured here, buried there, along its length.
    let cf = cable_frame(xz);
    let near = exp(-cf.x * cf.x * 6.0);
    if (near > 0.001) {
        let cover = fbm(vec3<f32>(cf.y * 1000.0 * 0.15, 0.0, 5.0), 3) * 3.0 + 0.35;
        let bed = 0.06 * cover;
        h = mix(h, bed, near);
    }
    return h * F.shape.y;
}

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) fine: u32,
};

@vertex
fn vs_floor(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    let n = u32(F.shape.z);
    let quad = vi / 6u;
    let corner = vi % 6u;
    let cx = array<u32, 6>(0u, 1u, 0u, 0u, 1u, 1u);
    let cz = array<u32, 6>(0u, 0u, 1u, 1u, 0u, 1u);
    let gx = quad % n + cx[corner];
    let gz = quad / n + cz[corner];
    let g = vec2<f32>(f32(gx), f32(gz)) / f32(n);
    var o: VOut;
    o.fine = ii;
    var xz = F.rect.xy + g * F.rect.zw;
    if (ii == 1u) {
        if (F.shape.w <= 0.0) {
            o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
            return o;
        }
        xz = F.near.xy + (g * 2.0 - 1.0) * F.shape.w;
    }
    var y = h_base(xz);
    if (ii == 1u) {
        // The sediment fades out towards the patch's edge, where the
        // coarse floor takes over.
        let e = max(abs(xz.x - F.near.x), abs(xz.y - F.near.y)) / F.shape.w;
        y = y + detail(xz, -y / max(F.shape.x, 1e-3)) * (1.0 - smoothstep(0.7, 0.97, e));
    }
    let p = vec3<f32>(xz.x, y, xz.y);
    o.pos = eng.view_proj * vec4<f32>(p, 1.0);
    o.world = p;
    return o;
}

// Light focused by the waves on the floor (or a shaft of it in the
// water): bright wandering lines.
fn caustic(xz: vec2<f32>, t: f32) -> f32 {
    var c = 0.0;
    var p = xz * 0.35;
    for (var i = 0; i < 3; i = i + 1) {
        let fi = f32(i);
        let w = vec2<f32>(sin(p.y * 1.3 + t * (0.6 + fi * 0.2)), cos(p.x * 1.1 - t * (0.5 + fi * 0.15)));
        p = p + w * 0.7;
        c = c + abs(sin(p.x + p.y * 0.7 + fi));
    }
    return pow(1.0 - sat(c / 3.0), 4.0) * 3.0;
}

// The lamp: where it is, and how much of it reaches `q`.
fn lamp_pos() -> vec3<f32> {
    let f = normalize(F.fwd.xyz);
    let right = normalize(cross(f, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(1e-6, 0.0, 0.0));
    return eng.eye.xyz + right * 1.6 + vec3<f32>(0.0, 1.4, 0.0);
}

fn lamp_at(q: vec3<f32>) -> vec3<f32> {
    if (F.lamp.x <= 0.0) { return vec3<f32>(0.0); }
    let l = q - lamp_pos();
    let d = max(length(l), 0.05);
    let cone = pow(smoothstep(F.lamp.z, 1.0, dot(l / d, normalize(F.fwd.xyz))), 1.3);
    let fall = 1.0 / (1.0 + d * d / (F.lamp.y * F.lamp.y));
    return F.lamp.x * cone * fall * exp(-K * d) * vec3<f32>(1.0, 0.95, 0.85);
}

// Sunlight left at `depth` metres.
fn sun_at(depth: f32) -> vec3<f32> {
    return exp(-K * max(depth, 0.0)) * F.lamp.w;
}

// What the water itself sends back towards the eye along `rd` from `ro`,
// out to `tmax`: sunlight scattered on the way, its shafts, the lamp's
// beam. The far part (the water's glow) and the near part (marched).
fn water_glow(depth: f32, dir: vec3<f32>) -> vec3<f32> {
    let up = sat(dir.y * 0.5 + 0.5);
    return sun_at(depth) * vec3<f32>(0.03, 0.14, 0.2) * (0.25 + 1.1 * up * up);
}

fn inscatter(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    let vis = max(F.water.x, 1.0);
    let reach = min(tmax, vis * 2.5);
    let steps = 16;
    let dt = reach / f32(steps);
    var acc = vec3<f32>(0.0);
    let t = F.fwd.w;
    let sun = normalize(eng.sun.xyz);
    let jitter = fract(sin(dot(rd.xy, vec2<f32>(12.9898, 78.233))) * 43758.5);
    for (var i = 0; i < steps; i = i + 1) {
        let s = (f32(i) + jitter) * dt;
        let q = ro + rd * s;
        let depth = max(-q.y / max(F.shape.x, 1e-3), 0.0);
        var c = lamp_at(q) * 0.004;
        if (F.water.w > 0.0) {
            // A shaft: the caustic pattern at the surface, carried down
            // along the Sun's direction.
            let top = q.xz + sun.xz / max(sun.y, 0.2) * (-q.y);
            let shaft = caustic(top * 0.25, t * 0.5);
            c = c + sun_at(depth) * vec3<f32>(0.1, 0.32, 0.4) * (0.15 + shaft) * 0.07 * F.water.w;
        }
        acc = acc + c * exp(-s / vis) * dt;
    }
    return acc;
}

// The colour and brightness of the cable's pulses at `km` along it.
fn pulse_at(km: f32) -> f32 {
    let sp = max(F.flow.z, 1e-4);
    let ph = fract(km / sp - F.fwd.w * F.flow.y / sp);
    return pow(ph, 14.0) * F.flow.w;
}

@fragment
fn fs_floor(in: VOut) -> @location(0) vec4<f32> {
    let p = in.world;
    // The coarse floor gives way to the fine patch inside it.
    if (in.fine == 0u && F.shape.w > 0.0) {
        let e = max(abs(p.x - F.near.x), abs(p.z - F.near.y));
        if (e < F.shape.w * 0.96) { discard; }
    }
    let ex = max(F.shape.x, 1e-3);
    let e = 40.0;
    let dx = h_base(p.xz + vec2<f32>(e, 0.0)) - h_base(p.xz - vec2<f32>(e, 0.0));
    let dz = h_base(p.xz + vec2<f32>(0.0, e)) - h_base(p.xz - vec2<f32>(0.0, e));
    var n = normalize(vec3<f32>(-dx / (2.0 * e), 1.0, -dz / (2.0 * e)));
    let dist = length(p - eng.eye.xyz);
    let depth = max(-p.y / ex, 0.0);
    let eye_depth = max(-eng.eye.y / ex, 0.0);
    // The sediment's slopes, fading with distance.
    let near = sat(1.0 - dist / 120.0) * step(0.001, F.shape.y);
    if (near > 0.0) {
        let s = 0.04 + dist * 0.004;
        let d0 = detail(p.xz, depth);
        let ddx = detail(p.xz + vec2<f32>(s, 0.0), depth) - d0;
        let ddz = detail(p.xz + vec2<f32>(0.0, s), depth) - d0;
        n = normalize(n + vec3<f32>(-ddx / s, 0.0, -ddz / s) * near);
    }
    // Pale shelf sand with broken shell; grey-brown ooze in the deep;
    // darker where the ground is steep.
    let v = fbm(vec3<f32>(p.xz * 0.02, 1.0), 3);
    let speck = step(0.93, fract(sin(dot(floor(p.xz * 14.0), vec2<f32>(12.9898, 78.233))) * 43758.5)) * near;
    let sand = vec3<f32>(0.66, 0.6, 0.48);
    let mud = vec3<f32>(0.42, 0.39, 0.34);
    var albedo = mix(sand, mud, sat((depth - 100.0) / 500.0)) * clamp(0.8 + 0.6 * v, 0.45, 1.25) + speck * 0.25;
    albedo = mix(albedo, vec3<f32>(0.25, 0.24, 0.23), sat((0.85 - n.y) * 3.0));
    // Sunlight from above, through the water to here, focused by the
    // waves in the shallows.
    let sun = normalize(eng.sun.xyz);
    let caus = 1.0 + caustic(p.xz - sun.xz / max(sun.y, 0.2) * depth, F.fwd.w * 0.8) * F.water.w * 1.5 * exp(-depth / 60.0);
    let down = sun_at(depth) * (sat(dot(n, sun)) * 0.85 + 0.2) * caus;
    // The lamp, and the cable's own pulses on the mud beside it.
    let lamp = lamp_at(p) * sat(dot(n, normalize(lamp_pos() - p)) * 0.9 + 0.1);
    let cf = cable_frame(p.xz);
    let spill = GLASS * (0.12 + pulse_at(cf.y)) * exp(-cf.x * cf.x * 8.0) * 0.6 * F.flow.w * near;
    var col = albedo * (down + lamp) + spill * albedo;
    // The water between: light lost along the way, the water's own glow
    // and what it scatters added.
    let vis = max(F.water.x, 1.0);
    let haze = 1.0 - exp(-dist / vis);
    let view = normalize(p - eng.eye.xyz);
    let lost = exp(-K * dist * 0.5 * (1.0 - F.water.z));
    col = col * lost * (1.0 - haze) + water_glow(eye_depth, view) * haze + inscatter(eng.eye.xyz, view, dist);
    // The relief view: a light for sight and contours every 100 m
    // (heavier every 1,000 m), in true depths, seen through no water.
    if (F.water.z > 0.0) {
        let key = sat(dot(n, normalize(vec3<f32>(-0.5, 0.7, -0.4))));
        let relief = vec3<f32>(0.05, 0.1, 0.14) * (0.1 + 0.9 * key * key);
        let cz = depth / 100.0;
        let fw = max(fwidth(cz), 1e-4);
        let line_ = 1.0 - smoothstep(0.0, 1.5 * fw, abs(fract(cz + 0.5) - 0.5));
        let kz = depth / 1000.0;
        let kw = max(fwidth(kz), 1e-5);
        let kline = 1.0 - smoothstep(0.0, 2.0 * kw, abs(fract(kz + 0.5) - 0.5));
        let ink = vec3<f32>(0.2, 0.7, 1.0) * (line_ * 0.12 + kline * 0.5);
        col = col + (relief + ink) * F.water.z * exp(-dist / 60000.0);
    }
    return vec4<f32>(col * F.water.y, 1.0);
}

// The water behind everything: fullscreen, its glow by direction, its
// shafts and the lamp's beam, and the surface's rippling light overhead
// when it is near.
struct SOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_water(@builtin(vertex_index) vi: u32) -> SOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: SOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

@fragment
fn fs_water(in: SOut) -> @location(0) vec4<f32> {
    // The eye's ray, from two points of finite depth (reversed Z: 1 near).
    let a = eng.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let b = eng.inv_view_proj * vec4<f32>(in.ndc, 0.5, 1.0);
    let rd = normalize(b.xyz / b.w - a.xyz / a.w);
    let eye_depth = max(-eng.eye.y / max(F.shape.x, 1e-3), 0.0);
    var col = water_glow(eye_depth, rd) + inscatter(eng.eye.xyz, rd, F.water.x * 3.0);
    // The surface, seen from below.
    if (rd.y > 0.02) {
        let t = -eng.eye.y / rd.y;
        let hit = eng.eye.xyz + rd * t;
        let w = fbm(vec3<f32>(hit.xz * 0.08, F.fwd.w * 0.4), 3);
        let shimmer = pow(sat(0.5 + w), 6.0) * 1.2 + 0.15;
        let window = smoothstep(0.65, 0.9, rd.y);
        col = col + vec3<f32>(0.25, 0.55, 0.6) * shimmer * window * exp(-K * t / max(F.shape.x, 1e-3)) * F.lamp.w;
    }
    return vec4<f32>(col * F.water.y, 1.0);
}
