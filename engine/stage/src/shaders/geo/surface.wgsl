// The surface layers: each draws the shared surface mesh through the
// projection and shades it from its textures (imagery, night lights,
// relief, a graticule, clouds, a scalar field through a colour ramp, its
// contours). Every one returns premultiplied colour times its fade.

import package::engine::math::{PI, sat};
import package::engine::noise::fbm;
import package::engine::geo::{DEG, EARTH_M, GEO, Surf, geo_lat, geo_lift, geo_lon, geo_sun, grid_in, grid_uv, surface};

struct Surface {
    // Fade, lift (share of the camera's distance), exposure, height (m,
    // on the globe).
    look: vec4<f32>,
    // The grid's bounds: north, south, west, east (degrees).
    bounds: vec4<f32>,
    // The kind's own (see each).
    p: vec4<f32>,
    colour: vec4<f32>,
    // A grid's lowest value and span (texels are 0..1 of it).
    decode: vec4<f32>,
};

@group(2) @binding(0) var<uniform> S: Surface;
@group(2) @binding(1) var t0: texture_2d<f32>;
@group(2) @binding(2) var t1: texture_2d<f32>;
@group(2) @binding(3) var smp: sampler;

@vertex
fn vs_surface(@builtin(vertex_index) vi: u32) -> Surf {
    let lift = geo_lift(S.look.y) + S.look.w / EARTH_M * GEO.proj.w * GEO.time.y;
    return surface(vi, lift);
}

fn dir_of(in: Surf) -> vec3<f32> {
    if (in.valid < 0.0) { discard; }
    return normalize(in.g);
}

// The grid's value at uv.
fn value(uv: vec2<f32>) -> f32 {
    return S.decode.x + textureSampleLevel(t0, smp, uv, 0.0).r * S.decode.y;
}

fn out(c: vec3<f32>, a: f32) -> vec4<f32> {
    let k = a * S.look.x;
    return vec4<f32>(c * k, k);
}

// Blue Marble, by day and night alike (the night layer darkens it).
@fragment
fn fs_imagery(in: Surf) -> @location(0) vec4<f32> {
    let g = dir_of(in);
    let uv = grid_uv(g, vec4<f32>(90.0, -90.0, -180.0, 180.0));
    let c = textureSampleLevel(t0, smp, uv, 0.0).rgb;
    return out(c * S.look.z, 1.0);
}

// Night: the dark side, the city lights in it, and the twilight between.
// p: darkness of the night side, lights' gain, twilight glow, unused.
@fragment
fn fs_night(in: Surf) -> @location(0) vec4<f32> {
    let g = dir_of(in);
    let mu = geo_sun(g);
    let dark = smoothstep(0.04, -0.12, mu);
    let uv = grid_uv(g, vec4<f32>(90.0, -90.0, -180.0, 180.0));
    let l = textureSampleLevel(t0, smp, uv, 0.0).rgb;
    let lights = l * l * vec3<f32>(1.25, 0.82, 0.45) * 2.2 * S.p.y * dark;
    let glow = vec3<f32>(1.0, 0.5, 0.2) * exp(-pow(mu / 0.03, 2.0)) * S.p.z;
    let a = dark * S.p.x;
    let k = S.look.x;
    return vec4<f32>((lights + glow * (1.0 - a)) * k, a * k);
}

// Relief: hillshade of the elevation grid (metres) lit from the north-west,
// as on a printed map. p: strength, height exaggeration, unused, unused.
@fragment
fn fs_relief(in: Surf) -> @location(0) vec4<f32> {
    let g = dir_of(in);
    let uv = grid_uv(g, S.bounds);
    let dims = vec2<f32>(textureDimensions(t0));
    let d = 1.0 / dims;
    let h = value(uv);
    let he = value(uv + vec2<f32>(d.x, 0.0));
    let hw = value(uv - vec2<f32>(d.x, 0.0));
    let hn = value(uv - vec2<f32>(0.0, d.y));
    let hs = value(uv + vec2<f32>(0.0, d.y));
    let span = vec2<f32>(S.bounds.w - S.bounds.z, S.bounds.x - S.bounds.y) * DEG * EARTH_M;
    let cell = span * d * vec2<f32>(max(cos(geo_lat(g)), 0.05), 1.0) * 2.0;
    let grad = vec2<f32>((he - hw) / cell.x, (hn - hs) / cell.y) * S.p.y;
    let n = normalize(vec3<f32>(-grad.x, -grad.y, 1.0));
    let light = normalize(vec3<f32>(-0.6, 0.6, 0.55));
    let shade = dot(n, light) - light.z;
    let land = select(0.35, 1.0, h > 0.0);
    // Shadow darkens; lit slopes brighten a little.
    let a = sat(-shade * 1.6) * S.p.x * land;
    let lit = sat(shade * 1.2) * S.p.x * land * 0.35;
    let k = S.look.x;
    return vec4<f32>(vec3<f32>(lit) * k, a * k);
}

// Lines every p.x degrees (a bolder one every p.y-th), p.z pixels wide.
@fragment
fn fs_graticule(in: Surf) -> @location(0) vec4<f32> {
    let g = dir_of(in);
    let lat = geo_lat(g) / DEG;
    let lon = geo_lon(g) / DEG;
    let step = max(S.p.x, 0.1);
    let fl = vec2<f32>(lat, lon) / step;
    // Pixels to the nearest line, from the derivatives (longitude's jump
    // at the antimeridian ignored).
    let w = max(fwidth(fl), vec2<f32>(1e-5));
    let wl = select(w.y, w.x * 2.0, w.y > 10.0);
    let dl = abs(fract(fl + 0.5) - 0.5) / vec2<f32>(w.x, wl);
    let major = vec2<f32>(round(fl.x), round(fl.y)) % max(S.p.y, 1.0);
    let wide = vec2<f32>(select(1.0, 1.8, abs(major.x) < 0.5), select(1.0, 1.8, abs(major.y) < 0.5)) * S.p.z;
    let line = max(1.0 - smoothstep(wide.x * 0.5 - 0.5, wide.x * 0.5 + 0.5, dl.x),
                   (1.0 - smoothstep(wide.y * 0.5 - 0.5, wide.y * 0.5 + 0.5, dl.y)) * select(1.0, 0.0, abs(lat) > 89.0));
    return out(S.colour.rgb, line * S.colour.a);
}

// Clouds: cover 0..1 in the grid's first channel, white where the Sun
// lights them, grey at dusk, faint by night. p: opacity, night level,
// unused, unused.
@fragment
fn fs_clouds(in: Surf) -> @location(0) vec4<f32> {
    let g = dir_of(in);
    let uv = grid_uv(g, S.bounds);
    var cover = sat(value(uv)) * grid_in(uv);
    // Close to a local camera the field's coarse cells break up into
    // clouds a few kilometres across (where there is cover to break up).
    let local = GEO.view.z;
    if (local > 0.0) {
        let p = g * (EARTH_M / 6000.0);
        // Gone where a cell is under a few pixels (no static from afar).
        let fine = 1.0 - smoothstep(0.08, 0.4, length(fwidth(p)));
        let n = fbm(p, 4);
        cover = sat(cover + n * 0.9 * local * fine * smoothstep(0.0, 0.3, cover));
    }
    let mu = geo_sun(g);
    var lit = mix(S.p.y, 1.0, smoothstep(-0.1, 0.25, mu));
    // Seen from under the layer, thick cloud is darker.
    let below = local * step(GEO.view.x * EARTH_M, S.look.w);
    lit = lit * mix(1.0, 1.0 - 0.55 * smoothstep(0.3, 1.0, cover), below);
    let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(1.0), sat(mu * 4.0));
    // p.z: gone close up, where the 3D clouds are.
    let a = smoothstep(0.05, 0.9, cover) * S.p.x * (1.0 - local * S.p.z);
    return out(tint * lit * S.look.z, a);
}

// A scalar field through the ramp (t1, its u from p.x to p.y); p.z its
// opacity. The ramp's own alpha leaves out what it should (light rain).
@fragment
fn fs_scalar(in: Surf) -> @location(0) vec4<f32> {
    let g = dir_of(in);
    let uv = grid_uv(g, S.bounds);
    let v = value(uv);
    let u = sat((v - S.p.x) / max(S.p.y - S.p.x, 1e-6));
    let c = textureSampleLevel(t1, smp, vec2<f32>(u * 0.996 + 0.002, 0.5), 0.0);
    return out(c.rgb, c.a * S.p.z * grid_in(uv));
}

// Contours of the field every p.x from p.y, p.z pixels wide, a bolder one
// every p.w-th (isobars).
@fragment
fn fs_contours(in: Surf) -> @location(0) vec4<f32> {
    let g = dir_of(in);
    let uv = grid_uv(g, S.bounds);
    let v = (value(uv) - S.p.y) / max(S.p.x, 1e-6);
    let w = max(fwidth(v), 1e-6);
    let d = abs(fract(v + 0.5) - 0.5) / w;
    let major = abs(round(v) % max(S.p.w, 1.0)) < 0.5;
    let width = S.p.z * select(1.0, 2.0, major);
    let line = 1.0 - smoothstep(width * 0.5 - 0.5, width * 0.5 + 0.5, d);
    return out(S.colour.rgb, line * S.colour.a * grid_in(uv));
}
