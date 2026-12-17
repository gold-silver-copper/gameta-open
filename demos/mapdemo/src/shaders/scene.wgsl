// MERIDIAN's own bind group (group 1, after the engine's view at group
// 0): the per-view look, the baked Earth and its tables; and the helpers
// every scene pass shares (background, sampling the Earth, the sky).

import package::common::{N_CITIES, N_COUNTRIES, dir_lat, dir_lon};
import package::engine::math::{PI, TAU, rsi, sat};
import package::engine::noise::fbm;
import package::engine::view::eng;

// A view's look (one per view, at a dynamic offset).
struct View {
    rot: mat4x4<f32>,     // aspect frame -> geographic frame
    proj: vec4<f32>,      // proj a, proj b, mix, zoom
    pan: vec4<f32>,       // pan x, pan y, relief, prism
    style: vec4<f32>,     // style a, style b, mix, spikes
    focus: vec4<f32>,     // geographic focus dir, tile zoom
    terr: vec4<f32>,      // particles / focus lat (rad), arcs / focus lon (rad), aurora / exaggeration, lidar
    misc: vec4<f32>,      // swipe x (ndc), swipe style, alpha, mesh divisor
    ov: array<vec4<f32>, 4>,
    fx: vec4<f32>,        // starlink, hex rise, hex data mix, city height colouring
    fx2: vec4<f32>,       // city lidar, flight network, chrome logo, volumetric clouds
    env: vec4<f32>,       // globe weight, space amount, kick envelope, lead envelope
};

struct Globals {
    cities: array<vec4<f32>, 48>,     // unit direction, population 0..1
    countries: array<vec4<f32>, 256>, // choropleth value, map colour 1..7
    counts: vec4<f32>,                // city count, country count, quake count
    detail: vec4<f32>,                // flyover patch: lat0, lat1, lon0, lon1 (radians)
    quakes: array<vec4<f32>, 128>,    // direction * (1 + depth km / 1000), magnitude
    quake_t: array<vec4<f32>, 32>,    // when in the month, 0..1, four per entry
    pyr: array<vec4<f32>, 12>,        // Sentinel-2 pyramid levels: zoom, tile x0, y0, present
};

@group(1) @binding(0) var<uniform> V: View;
@group(1) @binding(1) var<uniform> G: Globals;
@group(1) @binding(2) var world_tex: texture_2d<f32>;
@group(1) @binding(3) var lin: sampler;
@group(1) @binding(4) var near: sampler;
@group(1) @binding(5) var imagery: texture_2d<f32>;
@group(1) @binding(6) var detail_tex: texture_2d<f32>;

struct PolyFace {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    m: mat4x4<f32>,
};

struct PolyU {
    faces: array<PolyFace, 20>,
    params: vec4<f32>,   // inflate to sphere, edge glow
};

@group(1) @binding(7) var<uniform> POLY: PolyU;
@group(1) @binding(8) var<storage, read> PART: array<vec4<f32>>;
@group(1) @binding(9) var<storage, read> ROUTES: array<vec4<f32>>;
@group(1) @binding(10) var pyramid: texture_2d_array<f32>;
@group(1) @binding(11) var drape: texture_2d<f32>;

// Sentinel-2 at the sharpest pyramid level that covers `g` without
// aliasing at `pxr` radians a pixel: colour, and how much to trust it
// over the Blue Marble (0 where it has nothing finer).
fn hires(g: vec3<f32>, pxr: f32) -> vec4<f32> {
    let lat = dir_lat(g);
    let lon = dir_lon(g);
    let my = (1.0 - log(tan(PI / 4.0 + clamp(lat, -1.48, 1.48) / 2.0)) / PI) * 0.5;
    let mx = lon / TAU + 0.5;
    for (var i = 11; i >= 0; i = i - 1) {
        let o = G.pyr[i];
        if (o.w < 0.5) { continue; }
        let n = exp2(o.x);
        let texel = TAU * cos(lat) / (256.0 * n);
        if (texel < pxr * 0.7) { continue; }
        let uv = (vec2<f32>(mx, my) * n - o.yz) / 4.0;
        if (any(uv < vec2<f32>(0.01)) || any(uv > vec2<f32>(0.99))) { continue; }
        let c = textureSampleLevel(pyramid, lin, uv, i, 0.0).rgb;
        let edge = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
        return vec4<f32>(c, smoothstep(3.6, 5.0, o.x) * smoothstep(0.01, 0.08, edge));
    }
    return vec4<f32>(0.0);
}

// Cloud cover over the (geographic) globe: drifting weather systems, more
// in the storm tracks and the tropics.
fn cloud_cov(geo: vec3<f32>, t: f32, octaves: i32) -> f32 {
    let ang = t * 0.015;
    let cg = vec3<f32>(geo.x * cos(ang) - geo.z * sin(ang), geo.y, geo.x * sin(ang) + geo.z * cos(ang));
    let lat = dir_lat(geo);
    let c = fbm(cg * 2.4 + vec3<f32>(0.0, 0.0, t * 0.01), octaves) + 0.1 * cos(lat * 7.0);
    return smoothstep(0.06, 0.42, c);
}

// Style ids (kept in step with `timeline.rs`).
const S_SATELLITE: i32 = 0;
const S_TOPO: i32 = 1;
const S_POLITICAL: i32 = 2;
const S_CHOROPLETH: i32 = 3;
const S_THERMAL: i32 = 4;
const S_NIGHT: i32 = 5;
const S_VECTOR: i32 = 6;
const S_ANTIQUE: i32 = 7;
const S_BATHY: i32 = 8;
const S_HOLO: i32 = 9;
const S_BLUEPRINT: i32 = 10;
const S_NDVI: i32 = 11;
const S_DEM: i32 = 12;

fn ov(i: u32) -> f32 {
    return V.ov[i / 4u][i % 4u];
}

fn geo_uv(g: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(dir_lon(g) / TAU + 0.5, 0.5 - dir_lat(g) / PI);
}

fn world_at(g: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(world_tex, lin, geo_uv(g), 0.0);
}

fn world_uv(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(world_tex, lin, uv, 0.0);
}

fn country_at(g: vec3<f32>) -> u32 {
    return u32(textureSampleLevel(world_tex, near, geo_uv(g), 0.0).b + 0.5);
}

// Blue Marble colour (linear) and DMSP night lights (alpha).
fn image_at(g: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(imagery, lin, geo_uv(g), 0.0);
}

fn country_value(id: u32) -> f32 {
    if (id == 0u || id > N_COUNTRIES) { return 0.0; }
    return G.countries[id - 1u].x;
}

// Natural Earth's MAPCOLOR7: no two neighbours share a colour.
fn country_colour(id: u32) -> vec3<f32> {
    if (id == 0u || id > N_COUNTRIES) { return vec3<f32>(0.9); }
    switch (u32(G.countries[id - 1u].y)) {
        case 1u: { return vec3<f32>(0.98, 0.80, 0.60); }
        case 2u: { return vec3<f32>(0.78, 0.88, 0.62); }
        case 3u: { return vec3<f32>(0.99, 0.92, 0.60); }
        case 4u: { return vec3<f32>(0.84, 0.77, 0.92); }
        case 5u: { return vec3<f32>(0.96, 0.70, 0.72); }
        case 6u: { return vec3<f32>(0.80, 0.74, 0.62); }
        default: { return vec3<f32>(0.93, 0.79, 0.87); }
    }
}

// Population, from the night lights plus a glow at the big cities.
fn population(g: vec3<f32>) -> f32 {
    var p = pow(image_at(g).a, 1.3) * 1.2;
    let n = u32(G.counts.x);
    for (var i = 0u; i < N_CITIES; i = i + 1u) {
        if (i >= n) { break; }
        let c = G.cities[i];
        let d = length(g - c.xyz);
        p = p + c.w * exp(-d * d * 20000.0) * 0.8;
    }
    return p;
}

struct FOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// The full-view triangle (each module with full-view passes has its own
// `vs_full` entry calling it).
fn full_tri(vi: u32) -> FOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: FOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 1.0, 1.0);
    o.ndc = o.pos.xy;
    return o;
}

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}

fn ray_dir(ndc: vec2<f32>) -> vec3<f32> {
    let a = eng.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let b = eng.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(b.xyz / b.w - a.xyz / a.w);
}

fn style_bg(s: i32, ndc: vec2<f32>, frag: vec2<f32>) -> vec3<f32> {
    let vign = 1.0 - 0.35 * dot(ndc, ndc);
    switch (s) {
        case 7: {
            let n = fbm(vec3<f32>(frag * 0.004, 1.0), 5);
            let stain = fbm(vec3<f32>(frag * 0.0012, 4.0), 3);
            return vec3<f32>(0.58, 0.45, 0.24) * (0.92 + 0.12 * n - 0.15 * sat(stain)) * vign;
        }
        case 10: {
            let gp = abs(fract(frag / 32.0) - 0.5);
            let gl = 1.0 - smoothstep(0.0, 0.04, min(gp.x, gp.y));
            return vec3<f32>(0.006, 0.03, 0.11) + gl * 0.02;
        }
        case 6, 9: {
            let gp = abs(fract(frag / 48.0) - 0.5);
            let gl = 1.0 - smoothstep(0.0, 0.03, min(gp.x, gp.y));
            return vec3<f32>(0.0, 0.012, 0.02) + gl * vec3<f32>(0.0, 0.03, 0.04);
        }
        case 2, 3: { return vec3<f32>(0.11, 0.12, 0.14) * vign; }
        default: { return vec3<f32>(0.012, 0.016, 0.028) * vign; }
    }
}

// The background over the engine's star sky (drawn first, additively):
// the style's own, giving way to space by `env.y`, seen through the
// atmosphere round the globe. Alpha is how much of the stars shows
// through (the pipeline adds the stars back scaled by it).
@fragment
fn fs_bg(in: FOut) -> @location(0) vec4<f32> {
    let rd = ray_dir(in.ndc);
    let eye = eng.eye.xyz;
    let a = i32(V.style.x);
    let b = i32(V.style.y);
    let space = V.env.y;
    var col = mix(style_bg(a, in.ndc, in.pos.xy), style_bg(b, in.ndc, in.pos.xy), V.style.z) * (1.0 - space);
    var through = vec3<f32>(space);
    // The atmosphere around the globe, and the sun.
    let gw = V.env.x;
    if (gw > 0.001 && space > 0.0) {
        let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
        let at = atmosphere(eye, rd, 1e9, sun_w);
        let tr = mix(vec3<f32>(1.0), at.trans, gw);
        col = col * tr + at.scatter * gw * space;
        through = through * tr;
        let sg = pow(sat(dot(rd, sun_w)), 900.0) * 30.0 + pow(sat(dot(rd, sun_w)), 30.0) * 0.12;
        let blocked = step(0.0, rsi(eye, rd, 1.0).x);
        col = col + sg * gw * space * (1.0 - blocked) * vec3<f32>(1.0, 0.9, 0.75) * at.trans;
    }
    return vec4<f32>(col, dot(through, vec3<f32>(1.0 / 3.0)));
}

// ---------------------------------------------------------------- atmosphere
// Single scattering (Rayleigh + Mie) through a shell round the unit
// globe. Scale heights are exaggerated about tenfold so the sky shows at
// this distance; the coefficients are scaled down to keep real optical depths.

const ATMO_R: f32 = 1.06;
const H_R: f32 = 0.012;
const H_M: f32 = 0.004;
const BETA_R: vec3<f32> = vec3<f32>(3.9, 9.0, 22.0);
const BETA_M: f32 = 3.0;
const SUN_POWER: f32 = 7.0;

struct Atmo {
    scatter: vec3<f32>,
    trans: vec3<f32>,
};

fn atmosphere(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, sun: vec3<f32>) -> Atmo {
    var o: Atmo;
    o.scatter = vec3<f32>(0.0);
    o.trans = vec3<f32>(1.0);
    let shell = rsi(ro, rd, ATMO_R);
    if (shell.x > shell.y) { return o; }
    var t0 = max(shell.x, 0.0);
    var t1 = min(shell.y, tmax);
    let ground = rsi(ro, rd, 1.0);
    if (ground.x < ground.y && ground.x > 0.0) { t1 = min(t1, ground.x); }
    if (t1 <= t0) { return o; }
    let steps = 12;
    let ds = (t1 - t0) / f32(steps);
    var od_r = 0.0;
    var od_m = 0.0;
    var sum_r = vec3<f32>(0.0);
    var sum_m = vec3<f32>(0.0);
    for (var i = 0; i < steps; i = i + 1) {
        let p = ro + rd * (t0 + (f32(i) + 0.5) * ds);
        let h = max(length(p) - 1.0, 0.0);
        let dr = exp(-h / H_R) * ds;
        let dm = exp(-h / H_M) * ds;
        od_r = od_r + dr;
        od_m = od_m + dm;
        // Light reaching p, unless the planet shadows it.
        let g2 = rsi(p, sun, 1.0);
        if (g2.x < g2.y && g2.x > 0.0) { continue; }
        let ls = rsi(p, sun, ATMO_R).y / 4.0;
        var lr = 0.0;
        var lm = 0.0;
        for (var j = 0; j < 4; j = j + 1) {
            let q = p + sun * ((f32(j) + 0.5) * ls);
            let hq = max(length(q) - 1.0, 0.0);
            lr = lr + exp(-hq / H_R) * ls;
            lm = lm + exp(-hq / H_M) * ls;
        }
        let tau = BETA_R * (od_r + lr) + vec3<f32>(BETA_M * 1.1 * (od_m + lm));
        let att = exp(-tau);
        sum_r = sum_r + dr * att;
        sum_m = sum_m + dm * att;
    }
    let mu = dot(rd, sun);
    let pr = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
    let gm = 0.76;
    let pm = 3.0 / (8.0 * PI) * ((1.0 - gm * gm) * (1.0 + mu * mu)) / ((2.0 + gm * gm) * pow(1.0 + gm * gm - 2.0 * gm * mu, 1.5));
    o.scatter = SUN_POWER * (sum_r * BETA_R * pr + sum_m * BETA_M * pm);
    o.trans = exp(-(BETA_R * od_r + vec3<f32>(BETA_M * 1.1 * od_m)));
    return o;
}
