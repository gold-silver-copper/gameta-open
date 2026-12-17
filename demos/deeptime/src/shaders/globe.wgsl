// The planet through time, traced per pixel from the engine's view: the
// PALEOMAP elevation of the age (two 5-million-year frames blended), or
// today's Blue Marble over today's elevation with the sea at any level
// (a bathtub: water wherever the ground lies below it), the ice sheets of
// the last glacial, the night lights of today and the first cities, and
// the air.

import package::engine::math::{PI, TAU, sat, rsi};
import package::engine::view::{eng, ray};

struct Globe {
    // Paleo frame a, frame b, blend between them, paleo (1) or today (0).
    paleo: vec4<f32>,
    // Sea level (m), ice layer a, ice layer b, ice blend.
    sea: vec4<f32>,
    // Ice shown 0..1, today's night lights 0..1, first-city lights 0..1, the age (ka) the cities are lit at.
    life: vec4<f32>,
    // Exposure, atmosphere, relief shading, highlight of new water (0..1).
    look: vec4<f32>,
    // Up to 32 first cities: lat, lon (degrees), founded (ka), brightness.
    marks: array<vec4<f32>, 32>,
};

@group(1) @binding(0) var<uniform> G: Globe;
@group(1) @binding(1) var paleo: texture_2d_array<f32>;
@group(1) @binding(2) var elev: texture_2d<f32>;
@group(1) @binding(3) var day: texture_2d<f32>;
@group(1) @binding(4) var night: texture_2d<f32>;
@group(1) @binding(5) var ice: texture_2d_array<f32>;
@group(1) @binding(6) var smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_globe(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

fn uv_of(n: vec3<f32>) -> vec2<f32> {
    let lon = atan2(n.x, n.z);
    let lat = asin(clamp(n.y, -1.0, 1.0));
    return vec2<f32>(lon / TAU + 0.5, 0.5 - lat / PI);
}

fn paleo_at(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(paleo, smp, uv, i32(G.paleo.x), 0.0).r;
    let b = textureSampleLevel(paleo, smp, uv, i32(G.paleo.y), 0.0).r;
    return mix(a, b, G.paleo.z);
}

fn ice_at(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(ice, smp, uv, i32(G.sea.y), 0.0).r;
    let b = textureSampleLevel(ice, smp, uv, i32(G.sea.z), 0.0).r;
    return mix(a, b, G.sea.w) * G.life.x;
}

fn today_at(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(elev, smp, uv, 0.0).r;
}

// The ocean by its depth (m, positive down): turquoise shelves, navy deeps.
fn sea_colour(depth: f32) -> vec3<f32> {
    let shelf = vec3<f32>(0.05, 0.32, 0.42);
    let mid = vec3<f32>(0.02, 0.1, 0.25);
    let deep = vec3<f32>(0.006, 0.03, 0.1);
    return mix(mix(shelf, mid, sat(depth / 600.0)), deep, sat((depth - 600.0) / 3500.0));
}

// Land with no imagery (deep time, and today's shelves when the sea
// falls): green where it is wet, ochre in the dry subtropics, brown and
// then snow with height.
fn land_colour(h: f32, lat: f32) -> vec3<f32> {
    let dry = exp(-pow((abs(lat) - 24.0) / 11.0, 2.0));
    let cold = sat((abs(lat) - 55.0) / 15.0);
    var c = mix(vec3<f32>(0.1, 0.24, 0.06), vec3<f32>(0.56, 0.38, 0.18), dry);
    c = mix(c, vec3<f32>(0.42, 0.4, 0.3), cold);
    c = mix(c, vec3<f32>(0.4, 0.33, 0.26), sat((h - 800.0) / 1500.0));
    c = mix(c, vec3<f32>(0.9, 0.92, 0.95), sat((h - 4200.0) / 900.0));
    return c;
}

// Relief: the slope of `h` (m) across the surface at `uv`, as a normal
// tilt, from four samples one texel `e` apart.
fn relief(n: vec3<f32>, dx: f32, dy: f32, e_m: f32) -> vec3<f32> {
    let east = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n) + vec3<f32>(1e-5, 0.0, 0.0));
    let north = cross(n, east);
    let k = G.look.z * 25.0 / e_m;
    return normalize(n - (east * dx + north * dy) * k);
}

struct Surface {
    colour: vec3<f32>,
    normal: vec3<f32>,
    wet: f32,
};

fn surface_at(n: vec3<f32>) -> Surface {
    let uv = uv_of(n);
    let lat = asin(clamp(n.y, -1.0, 1.0)) * 180.0 / PI;
    let coslat = max(cos(lat * PI / 180.0), 0.05);
    var s: Surface;
    if (G.paleo.w > 0.5) {
        let ex = 1.0 / 360.0;
        let h = paleo_at(uv);
        let dx = (paleo_at(uv + vec2<f32>(ex, 0.0)) - paleo_at(uv - vec2<f32>(ex, 0.0))) * 0.5;
        let dy = (paleo_at(uv - vec2<f32>(0.0, ex)) - paleo_at(uv + vec2<f32>(0.0, ex))) * 0.5;
        if (h < 0.0) {
            s.colour = sea_colour(-h);
            s.normal = n;
            s.wet = 1.0;
        } else {
            s.colour = land_colour(h, lat);
            s.normal = relief(n, dx, dy, 111000.0 * coslat);
            s.wet = 0.0;
        }
        return s;
    }
    let ex = 1.0 / f32(textureDimensions(elev).x);
    let h = today_at(uv);
    let sea = G.sea.x;
    let img = textureSampleLevel(day, smp, uv, 0.0).rgb;
    // Blue Marble's own water: blue and dark.
    let was_sea = sat((img.b - img.r) * 6.0) * sat(1.0 - length(img) * 1.6);
    let dx = (today_at(uv + vec2<f32>(ex, 0.0)) - today_at(uv - vec2<f32>(ex, 0.0))) * 0.5;
    let dy = (today_at(uv - vec2<f32>(0.0, ex)) - today_at(uv + vec2<f32>(0.0, ex))) * 0.5;
    let e_m = 40030000.0 * ex * coslat;
    if (h < sea) {
        // Under the sea of the time: today's ocean as the imagery shows
        // it, land drowned by the rise as water over it.
        let drowned = 1.0 - was_sea;
        let depth = sea - h;
        let new_water = mix(vec3<f32>(0.1, 0.45, 0.5), sea_colour(depth), sat(depth / 60.0));
        s.colour = mix(img, new_water + vec3<f32>(0.1, 0.25, 0.35) * G.look.w * exp(-depth / 8.0), sat(drowned * 1.5));
        if (h >= 0.0) {
            s.colour = new_water + vec3<f32>(0.12, 0.3, 0.4) * G.look.w * exp(-depth / 8.0);
        }
        s.normal = n;
        s.wet = 1.0;
    } else {
        // Dry ground: the imagery, and where the imagery shows sea (the
        // shelves the fallen sea laid bare), bare plains and tundra.
        let bare = land_colour(max(h, 0.0), lat) * 0.9 + vec3<f32>(0.04, 0.03, 0.0);
        s.colour = mix(img, bare, sat(was_sea * 1.4));
        if (h < 0.0) {
            s.colour = bare;
        }
        s.normal = relief(n, dx, dy, e_m);
        s.wet = 0.0;
    }
    // The ice sheets of the glacial: white over everything, its domes
    // shaded by their own slope.
    let th = ice_at(uv);
    if (th > 5.0) {
        let ei = 1.0 / 720.0;
        let ix = (ice_at(uv + vec2<f32>(ei, 0.0)) - ice_at(uv - vec2<f32>(ei, 0.0))) * 0.5;
        let iy = (ice_at(uv - vec2<f32>(0.0, ei)) - ice_at(uv + vec2<f32>(0.0, ei))) * 0.5;
        let k = sat(th / 120.0);
        let white = mix(vec3<f32>(0.62, 0.74, 0.86), vec3<f32>(0.93, 0.95, 0.98), sat(th / 1500.0));
        s.colour = mix(s.colour, white, k);
        s.normal = normalize(mix(s.normal, relief(n, ix, iy, 55600.0 * coslat), k));
        s.wet = s.wet * (1.0 - k);
    }
    return s;
}

// The lights at night: today's (DMSP) and the first cities, each a glow
// that comes on when it is founded.
fn lights(n: vec3<f32>) -> vec3<f32> {
    let uv = uv_of(n);
    let today = textureSampleLevel(night, smp, uv, 0.0).rgb;
    var c = today * today * vec3<f32>(1.2, 0.85, 0.5) * G.life.y * 2.0;
    if (G.life.z > 0.0) {
        for (var i = 0; i < 32; i = i + 1) {
            let m = G.marks[i];
            if (m.w <= 0.0 || G.life.w > m.z) { continue; }
            let la = m.x * PI / 180.0;
            let lo = m.y * PI / 180.0;
            let p = vec3<f32>(cos(la) * sin(lo), sin(la), cos(la) * cos(lo));
            let d = acos(clamp(dot(p, n), -1.0, 1.0)) * 6371.0;
            // Brighter the newer it is, settling.
            let age = m.z - G.life.w;
            let flash = 1.0 + 3.0 * exp(-age * 1.5);
            c = c + vec3<f32>(1.6, 1.0, 0.45) * m.w * flash * (exp(-d * d / 900.0) + 0.25 * exp(-d / 120.0)) * G.life.z;
        }
    }
    return c;
}

fn atmosphere(ro: vec3<f32>, rd: vec3<f32>, t_end: f32, sun: vec3<f32>) -> vec4<f32> {
    let top = 1.025;
    let hit = rsi(ro, rd, top);
    let t0 = max(hit.x, 0.0);
    let t1 = min(hit.y, t_end);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let dt = (t1 - t0) / 8.0;
    var light = 0.0;
    var depth = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let p = ro + rd * (t0 + dt * (f32(i) + 0.5));
        let hh = sat((length(p) - 1.0) / (top - 1.0));
        let dens = exp(-hh * 6.0);
        depth = depth + dens * dt;
        light = light + dens * sat(dot(normalize(p), sun) * 2.5 + 0.35) * exp(-depth * 4.0) * dt;
    }
    let mu = dot(rd, sun);
    let phase = 0.75 * (1.0 + mu * mu) + 0.6 * pow(sat(mu), 12.0);
    return vec4<f32>(vec3<f32>(0.3, 0.55, 1.0) * light * phase * 9.0 * G.look.y, sat(1.0 - exp(-depth * 3.0)));
}

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_globe(in: VOut) -> FOut {
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz;
    let sun = normalize(eng.sun.xyz);
    let hit = rsi(ro, rd, 1.0);
    var o: FOut;
    o.depth = eng.lens.w;
    var col = vec3<f32>(0.0);
    var t_end = 1e30;
    if (hit.x < hit.y && hit.y > 0.0) {
        let t = max(hit.x, 0.0);
        let p = ro + rd * t;
        let n = normalize(p);
        let s = surface_at(n);
        let lit = sat(dot(s.normal, sun) * 1.1 + 0.04);
        col = s.colour * lit;
        // Water glints a little.
        let hv = normalize(sun - rd);
        col = col + vec3<f32>(1.0, 0.93, 0.8) * pow(sat(dot(n, hv)), 180.0) * s.wet * 0.06 * sat(dot(n, sun) * 4.0);
        let dark = sat(-dot(n, sun) * 5.0 + 0.25);
        col = col + lights(n) * dark;
        t_end = t;
        let clip = eng.view_proj * vec4<f32>(p, 1.0);
        o.depth = clamp(clip.z / clip.w, 0.0, 1.0);
    }
    let air = atmosphere(ro, rd, t_end, sun);
    if (t_end > 1e29 && air.a <= 0.0) { discard; }
    col = col * (1.0 - air.a * 0.25) + air.rgb;
    let alpha = select(air.a, 1.0, t_end < 1e29);
    o.colour = vec4<f32>(col * G.look.x * eng.sun.w, alpha);
    return o;
}
