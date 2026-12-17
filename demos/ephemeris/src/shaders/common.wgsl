// Shared by every scene shader: the view's settings, the bindings, the
// sky projections (stereographic lens, perspective and all-sky maps) and
// noise. The scene's world is equatorial J2000 (z to the north celestial
// pole); the engine's camera looks out in its ecliptic space.

import package::engine::math::{PI, TAU, sat};
import package::engine::view::eng;
import package::space::EQ_TO_SPACE;

const SQRT2: f32 = 1.41421356;

const M_STEREO: i32 = 0;
const M_HAMMER: i32 = 1;
const M_MOLLWEIDE: i32 = 2;
const M_EQUIRECT: i32 = 3;
const M_PERSP: i32 = 4;

// Spheres are placed in kilometres.
const SPHERE_M: f32 = 1000.0;

// The view's own settings (group 1, one per view at a dynamic offset);
// the camera, clock and lens are the engine's (`eng`, group 0).
struct Look {
    proj: vec4<f32>,        // mode a, mode b, mix, unused
    scale: vec4<f32>,       // scale a, scale b, pan x, pan y (screen heights)
    scam: vec4<f32>,        // star camera (pc), exposure
    lcam: vec4<f32>,        // local camera (scene units), magnitude limit
    horizon: mat4x4<f32>,   // world -> (east, north, up)
    atmo: vec4<f32>,        // atmosphere, sun altitude (rad), ground, twinkle
    sun: vec4<f32>,         // the Sun (world km from the camera), sun light (eclipse fraction)
    hits: vec4<f32>,        // kick, bell, crash, unused
    stars: vec4<f32>,       // star alpha, trail angle (rad), sprite size, milky way
    fx: vec4<f32>,          // corona, logo, microwave background, galaxy volume
    fx2: vec4<f32>,         // first sphere, sphere count, unused, unused
    hole: vec4<f32>,        // black hole: disc, mass (view units), unused, time
    trail_axis: vec4<f32>,  // world axis the sky turns about
    groups: array<vec4<f32>, 16>, // per line group: alpha, space (0 stars, 1 local), width px, reveal
};

struct Star {
    pos: vec4<f32>,   // xyz parsecs, magnitude at distance w of col
    col: vec4<f32>,   // rgb, reference distance (pc)
};

struct Segment {
    a: vec4<f32>,     // xyz, group
    b: vec4<f32>,     // xyz, order (0..1, for reveals)
    col: vec4<f32>,   // rgb, alpha
};

struct Sphere {
    centre: vec4<f32>,    // relative to the camera (scene units), radius
    axis: vec4<f32>,      // pole (world), polar flattening
    meridian: vec4<f32>,  // prime meridian direction (world), kind
    tint: vec4<f32>,      // rgb, rings outer radius (radii) or 0
};

@group(1) @binding(0) var<uniform> V: Look;
@group(1) @binding(1) var milky: texture_2d<f32>;
@group(1) @binding(2) var lin: sampler;
@group(1) @binding(3) var moon_tex: texture_2d<f32>;
@group(1) @binding(4) var moon_dem: texture_2d<f32>;
@group(1) @binding(5) var<storage, read> STARS: array<Star>;
@group(1) @binding(6) var<storage, read> SEGS: array<Segment>;
@group(1) @binding(7) var<storage, read> SPHERES: array<Sphere>;
@group(1) @binding(8) var jupiter_tex: texture_2d<f32>;
@group(1) @binding(9) var cmb_tex: texture_2d<f32>;


// The engine camera's right, up and forward in its space, read off the
// rows of its view-projection (a perspective's last row is forward).
fn view_axes() -> mat3x3<f32> {
    let m = eng.view_proj;
    let r = normalize(vec3<f32>(m[0].x, m[1].x, m[2].x));
    let u = normalize(vec3<f32>(m[0].y, m[1].y, m[2].y));
    let f = normalize(vec3<f32>(m[0].w, m[1].w, m[2].w));
    return mat3x3<f32>(r, u, f);
}

// A world direction in the view frame (x right, y up, z forward), and back.
fn to_view(w: vec3<f32>) -> vec3<f32> { return (EQ_TO_SPACE * w) * view_axes(); }
fn to_world(v: vec3<f32>) -> vec3<f32> { return (view_axes() * v) * EQ_TO_SPACE; }

// The view's width over its height, and two pixels in NDC.
fn aspect() -> f32 { return eng.viewport.x * eng.viewport.w; }
fn pixel() -> f32 { return 2.0 * eng.viewport.w; }

// One projection of a view-frame direction, in "map units".
fn project1(d: vec3<f32>, mode: i32) -> vec2<f32> {
    if (mode == M_PERSP) {
        return d.xy / max(d.z, 1e-4);
    }
    if (mode == M_STEREO) {
        return 2.0 * d.xy / max(1.0 + d.z, 0.02);
    }
    let lon = atan2(d.x, d.z);
    let lat = asin(clamp(d.y, -1.0, 1.0));
    if (mode == M_HAMMER) {
        let den = sqrt(1.0 + cos(lat) * cos(lon * 0.5));
        return vec2<f32>(2.0 * SQRT2 * cos(lat) * sin(lon * 0.5) / den, SQRT2 * sin(lat) / den) / (2.0 * SQRT2);
    }
    if (mode == M_MOLLWEIDE) {
        var th = lat;
        for (var i = 0; i < 8; i = i + 1) {
            let f = 2.0 * th + sin(2.0 * th) - PI * sin(lat);
            th = th - f / max(2.0 + 2.0 * cos(2.0 * th), 1e-4);
        }
        return vec2<f32>(2.0 * SQRT2 / PI * lon * cos(th), SQRT2 * sin(th)) / (2.0 * SQRT2);
    }
    return vec2<f32>(lon / PI, lat / PI);
}

// How far along the morph from projection a to b a direction is. While
// a stereographic lens unrolls into an all-sky map, directions behind the
// viewer (where the lens would throw them to infinity) unroll first, so
// every point stays finite and the rim stays smooth.
fn mix_at(d: vec3<f32>) -> f32 {
    let m = V.proj.z;
    if (m <= 0.0) { return 0.0; }
    let a = i32(V.proj.x);
    let b = i32(V.proj.y);
    if (a == M_STEREO && b != M_STEREO) {
        let behind = smoothstep(-0.2, -0.85, d.z) * smoothstep(0.0, 0.3, m);
        return m + (1.0 - m) * behind;
    }
    return m;
}

// A view-frame direction to screen-height units (y up, spans -1..1).
fn project(d: vec3<f32>) -> vec2<f32> {
    let a = i32(V.proj.x);
    let b = i32(V.proj.y);
    let pa = project1(d, a) * V.scale.x;
    var p = pa;
    let m = mix_at(d);
    if (m > 0.0) {
        p = mix(pa, project1(d, b) * V.scale.y, m);
    }
    return p + V.scale.zw;
}

// The weight of the stereographic lens at a direction.
fn stereo_weight(d: vec3<f32>) -> f32 {
    let m = mix_at(d);
    var w = 0.0;
    if (i32(V.proj.x) == M_STEREO) { w = w + (1.0 - m); }
    if (i32(V.proj.y) == M_STEREO) { w = w + m; }
    return w;
}

// Is the direction safely drawable (not near the stereographic antipode)?
fn drawable(d: vec3<f32>) -> bool {
    if (i32(V.proj.x) == M_PERSP) { return d.z > 0.02; }
    return stereo_weight(d) < 0.5 || d.z > -0.92;
}

// A direction pulled in to the lens rim if it lies beyond it, for meshes
// that must not lose vertices (a culled vertex would drag its triangles
// across the screen).
fn rim_dir(d: vec3<f32>) -> vec3<f32> {
    if (drawable(d)) { return d; }
    let s = sqrt(1.0 - 0.92 * 0.92);
    let xy = d.xy / max(length(d.xy), 1e-6);
    return vec3<f32>(xy * s, -0.92);
}

// Brightness towards the culled antipode: fades to nothing before the
// cut, so the lens has a soft rim instead of a ragged one.
fn edge_fade(d: vec3<f32>) -> f32 {
    let w = sat((stereo_weight(d) - 0.3) / 0.2);
    var f = mix(1.0, smoothstep(-0.92, -0.7, d.z), w);
    // Mid-morph, the far side folds over the near side: it waits in the
    // dark until the map is nearly flat.
    let m = V.proj.z;
    if (m > 0.0 && m < 1.0 && i32(V.proj.x) == M_STEREO && i32(V.proj.y) != M_STEREO) {
        let back = smoothstep(-0.1, -0.6, d.z);
        f = f * (1.0 - back * (1.0 - smoothstep(0.7, 0.97, m)) * smoothstep(0.0, 0.15, m));
    }
    return f;
}

fn to_ndc(p: vec2<f32>) -> vec2<f32> { return vec2<f32>(p.x / aspect(), p.y); }

// The view ray through a pixel (stereographic or perspective camera).
fn ray_view(ndc: vec2<f32>) -> vec3<f32> {
    let p = (vec2<f32>(ndc.x * aspect(), ndc.y) - V.scale.zw) / V.scale.x;
    if (i32(V.proj.x) == M_PERSP) { return normalize(vec3<f32>(p, 1.0)); }
    let r2 = dot(p, p);
    return normalize(vec3<f32>(4.0 * p, 4.0 - r2));
}

struct FOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// A triangle over the whole view (each module's `vs_full` entry).
fn full_tri(vi: u32) -> FOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: FOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.5, 1.0);
    o.ndc = o.pos.xy;
    return o;
}

fn hash11(x: f32) -> f32 { return fract(sin(x * 127.1) * 43758.5453); }

fn hash33(p0: vec3<f32>) -> vec3<f32> {
    var p = fract(p0 * vec3<f32>(0.1031, 0.1030, 0.0973));
    p = p + dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash33(i).x;
    let n100 = hash33(i + vec3<f32>(1.0, 0.0, 0.0)).x;
    let n010 = hash33(i + vec3<f32>(0.0, 1.0, 0.0)).x;
    let n110 = hash33(i + vec3<f32>(1.0, 1.0, 0.0)).x;
    let n001 = hash33(i + vec3<f32>(0.0, 0.0, 1.0)).x;
    let n101 = hash33(i + vec3<f32>(1.0, 0.0, 1.0)).x;
    let n011 = hash33(i + vec3<f32>(0.0, 1.0, 1.0)).x;
    let n111 = hash33(i + vec3<f32>(1.0, 1.0, 1.0)).x;
    return mix(mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y),
               mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y), u.z);
}

fn fbm(p0: vec3<f32>, oct: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < oct; i = i + 1) {
        s = s + a * vnoise(p);
        p = p * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        a = a * 0.5;
    }
    return s;
}

// The galactic frame (IAU): towards the centre, l = 90, the north pole.
const GAL_X = vec3<f32>(-0.0548756, -0.8734371, -0.4838350);
const GAL_Y = vec3<f32>(0.4941094, -0.4448296, 0.7469823);
const GAL_Z = vec3<f32>(-0.8676661, -0.1980764, 0.4559838);

// The Milky Way panorama at a world direction (equatorial plate carree,
// right ascension increasing to the left, as NASA's map has it).
fn milky_way(w: vec3<f32>) -> vec3<f32> {
    let ra = atan2(w.y, w.x);
    let dec = asin(clamp(w.z, -1.0, 1.0));
    let uv = vec2<f32>(fract(0.5 - ra / TAU), 0.5 - dec / PI);
    return textureSampleLevel(milky, lin, uv, 0.0).rgb;
}

// The night sky's glow and the ground, for scenes on the Earth: returns
// (sky radiance added, transmission of what lies beyond).
struct Air {
    glow: vec3<f32>,
    trans: f32,
};

fn air(w: vec3<f32>) -> Air {
    var o: Air;
    o.glow = vec3<f32>(0.0);
    o.trans = 1.0;
    let amt = V.atmo.x;
    if (amt <= 0.0) { return o; }
    let h = (V.horizon * vec4<f32>(w, 0.0)).xyz;
    let alt = asin(clamp(h.z, -1.0, 1.0));
    let sun_h = (V.horizon * vec4<f32>(V.sun.xyz, 0.0)).xyz;
    let sun_alt = V.atmo.y;
    let light = V.sun.w;
    // Airmass and extinction of the stars.
    let am = 1.0 / max(sin(max(alt, 0.0)) + 0.025, 0.03);
    // Sky brightness: day, twilight, night (falls ~2.5 magnitudes per 3 degrees).
    let day = exp(clamp(sun_alt / 0.07, -9.0, 0.0)) * light * 0.12;
    let cosg = dot(normalize(h), normalize(sun_h));
    let mie = pow(sat(cosg), 8.0) * 0.8 + pow(sat(cosg), 64.0) * 2.5;
    let horizon_band = exp(-max(alt, 0.0) * 6.0);
    let blue = vec3<f32>(0.1, 0.3, 1.0);
    let warm = vec3<f32>(1.0, 0.45, 0.16);
    let twi = sat(1.0 - sun_alt / 0.2);
    var sky = blue * (0.6 + 0.8 * horizon_band) * day * 1.3;
    sky = sky + mix(vec3<f32>(1.0, 0.85, 0.7), warm, twi) * mie * day * (0.3 + horizon_band);
    sky = sky + warm * horizon_band * twi * day * 1.5 * (0.5 + 0.5 * cosg);
    // Airglow and light pollution: a faint green-grey at the horizon.
    sky = sky + vec3<f32>(0.010, 0.016, 0.014) * (0.3 + horizon_band * 2.5);
    o.glow = sky * amt;
    o.trans = mix(1.0, exp(-0.25 * (am - 1.0)) * smoothstep(-0.005, 0.01, alt), amt);
    // The ground: a dark ridge line.
    let az = atan2(h.x, h.y);
    let ridge = 0.012 + 0.03 * fbm(vec3<f32>(cos(az) * 3.0, sin(az) * 3.0, 0.5), 5) + 0.01 * fbm(vec3<f32>(cos(az) * 20.0, sin(az) * 20.0, 2.0), 3);
    if (alt < ridge * V.atmo.z) {
        let g = vec3<f32>(0.004, 0.005, 0.007) + blue * day * 0.05 + warm * twi * day * 0.02;
        o.glow = mix(o.glow, g, V.atmo.z);
        o.trans = mix(o.trans, 0.0, V.atmo.z);
    }
    return o;
}
