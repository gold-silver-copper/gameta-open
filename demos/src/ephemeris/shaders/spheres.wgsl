// Worlds, ray traced: the Sun, the Moon with NASA's maps, the planets,
// Saturn's rings with their real divisions and shadows, and the solar
// corona when the Moon covers the Sun. (The Earth is the engine's globe.)
// They write their depth, so the globe and other layers compose with them.

import package::engine::math::{PI, TAU, sat};
import package::engine::view::eng;
import package::common::{Sphere, V, lin, moon_tex, moon_dem, SPHERES, jupiter_tex, to_world, pixel, ray_view, FOut,
    full_tri, hash33, vnoise, fbm, SPHERE_M};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}

const K_PLAIN: i32 = 0;
const K_MOON: i32 = 1;
const K_SUN: i32 = 3;
const K_JUPITER: i32 = 4;
const K_SATURN: i32 = 5;
const K_MARS: i32 = 6;
const K_VENUS: i32 = 7;
const K_ICE: i32 = 8;
const K_MERCURY: i32 = 9;
const K_GALILEAN: i32 = 10;

// Distance along the ray to the surface being shaded.
var<private> HIT_T: f32;

struct Hit {
    t: f32,
    i: i32,
};

// Ray from the camera (origin) along unit d against a sphere at c with
// radius r; robust when the sphere is far and small (the Sun at 1 AU).
fn sphere_t(c: vec3<f32>, r: f32, d: vec3<f32>) -> f32 {
    let tm = dot(c, d);
    let perp = length(cross(c, d));
    if (perp >= r || tm <= 0.0) { return -1.0; }
    let h = sqrt((r - perp) * (r + perp));
    return tm - h;
}

// An oblate planet (polar flattening f): squash space along the pole so
// the spheroid becomes a sphere, intersect, return t.
fn spheroid_t(s: Sphere, d: vec3<f32>) -> f32 {
    let pole = s.axis.xyz;
    let k = 1.0 / (1.0 - s.axis.w) - 1.0;
    let sd = d + pole * dot(d, pole) * k;
    let sc = s.centre.xyz + pole * dot(s.centre.xyz, pole) * k;
    let a = dot(sd, sd);
    let b = dot(sd, sc);
    let c = dot(sc, sc) - s.centre.w * s.centre.w;
    let disc = b * b - a * c;
    if (disc < 0.0 || b <= 0.0) { return -1.0; }
    return (b - sqrt(disc)) / a;
}

// The outward normal of a sphere or spheroid at p.
fn sphere_normal(s: Sphere, p: vec3<f32>) -> vec3<f32> {
    let v = p - s.centre.xyz;
    if (s.axis.w <= 0.0) { return normalize(v); }
    let pole = s.axis.xyz;
    let q = 1.0 / ((1.0 - s.axis.w) * (1.0 - s.axis.w)) - 1.0;
    return normalize(v + pole * dot(v, pole) * q);
}

// How much of the Sun's disc a point p sees past the other worlds: each
// occluder's disc against the Sun's, umbra and penumbra both.
fn sunlight(p: vec3<f32>, self_i: i32, first: i32, count: i32) -> f32 {
    let to_sun = V.sun.xyz - p;
    let ds = length(to_sun);
    let ls = to_sun / ds;
    let rs = 696000.0 / ds;
    var light = 1.0;
    for (var j = first; j < first + count; j = j + 1) {
        if (j == self_i) { continue; }
        let o = SPHERES[j];
        if (i32(o.meridian.w) == K_SUN) { continue; }
        let v = o.centre.xyz - p;
        let dist = length(v);
        if (dot(v, ls) <= 0.0 || dist >= ds) { continue; }
        let ro = asin(min(o.centre.w / dist, 1.0));
        let sep = acos(clamp(dot(v / dist, ls), -1.0, 1.0));
        if (sep >= ro + rs) { continue; }
        // Covered fraction of the Sun's disc: full overlap (ro > rs is a
        // total eclipse, else an annulus), linear across the penumbra.
        let full = min(ro * ro / (rs * rs), 1.0);
        let inner = abs(ro - rs);
        let cover = full * sat((ro + rs - sep) / max(ro + rs - inner, 1e-9));
        light = light * (1.0 - cover);
    }
    return light;
}

fn ring_opacity(x: f32) -> f32 {
    // Radii in Saturn radii (Cassini): C, B, Cassini Division, A with the
    // Encke gap, and the thin F ring.
    var o = 0.0;
    o = o + 0.08 * smoothstep(1.239, 1.25, x) * (1.0 - smoothstep(1.517, 1.527, x));
    o = o + (0.55 + 0.4 * smoothstep(1.53, 1.75, x)) * smoothstep(1.525, 1.535, x) * (1.0 - smoothstep(1.945, 1.951, x));
    o = o + 0.07 * smoothstep(1.951, 1.96, x) * (1.0 - smoothstep(2.02, 2.027, x));
    o = o + 0.5 * smoothstep(2.025, 2.03, x) * (1.0 - smoothstep(2.262, 2.269, x)) * (1.0 - step(abs(x - 2.2165), 0.003));
    o = o + 0.35 * (1.0 - smoothstep(0.0, 0.004, abs(x - 2.326)));
    // Fine ringlets.
    o = o * (0.8 + 0.2 * sin(x * 900.0) * sin(x * 371.0));
    return sat(o);
}

fn ring_colour(x: f32) -> vec3<f32> {
    let c = mix(vec3<f32>(0.55, 0.5, 0.45), vec3<f32>(0.95, 0.85, 0.7), smoothstep(1.4, 1.8, x));
    return mix(c, vec3<f32>(0.8, 0.78, 0.74), smoothstep(2.0, 2.2, x));
}

fn local_frame(s: Sphere, n: vec3<f32>) -> vec2<f32> {
    let pole = s.axis.xyz;
    let m0 = s.meridian.xyz;
    let m90 = cross(pole, m0);
    let lon = atan2(dot(n, m90), dot(n, m0));
    let lat = asin(clamp(dot(n, pole), -1.0, 1.0));
    return vec2<f32>(lon, lat);
}

fn equirect(ll: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(fract(0.5 + ll.x / TAU), 0.5 - ll.y / PI);
}

// Bands for the gas giants.
fn bands(lat: f32, lon: f32, seed: f32, warm: vec3<f32>, cool: vec3<f32>) -> vec3<f32> {
    let p = vec3<f32>(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
    let turb = fbm(p * 6.0 + vec3<f32>(seed), 5) - 0.5;
    let y = sin(lat) + turb * 0.06 + 0.02 * sin(lon * 3.0 + lat * 30.0);
    let b = 0.5 + 0.5 * sin(y * 28.0 + seed) * sin(y * 11.0 + seed * 2.0);
    return mix(cool, warm, b);
}

fn surface(s: Sphere, i: i32, n: vec3<f32>, l: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
    let kind = i32(s.meridian.w);
    let ll = local_frame(s, n);
    let ndl = dot(n, l);
    var lit = sat(ndl);
    var albedo = s.tint.rgb;
    var extra = vec3<f32>(0.0);
    if (kind == K_SUN) {
        let mu = sat(dot(n, -view));
        let limb = 1.0 - 0.62 * (1.0 - mu) - 0.2 * (1.0 - mu) * (1.0 - mu);
        let gran = 0.92 + 0.08 * vnoise(n * 220.0 + vec3<f32>(eng.clock.x * 0.3));
        return vec3<f32>(1.0, 0.86, 0.66) * limb * gran * s.tint.r;
    }
    if (kind == K_MOON || kind == K_MERCURY) {
        let uv = equirect(ll);
        albedo = textureSampleLevel(moon_tex, lin, uv, 0.0).rgb;
        // Relief from LOLA: the surface normal tilted by the real slopes.
        let k = s.centre.w / 1737.4;
        let nn = moon_normal(s, n, uv, ll.y, k, view);
        // Lunar photometry: a Lommel-Seeliger-like law keeps the full
        // Moon flat-looking.
        let mu0 = sat(dot(nn, l));
        let mu = sat(dot(n, -view));
        lit = mu0 / max(mu0 + mu, 0.05) * 1.2 * smoothstep(-0.02, 0.06, ndl + 0.04);
        if (kind == K_MERCURY) { albedo = vec3<f32>(dot(albedo, vec3<f32>(0.33))) * vec3<f32>(1.0, 0.95, 0.9); }
        // Earthshine on the dark side.
        extra = albedo * 0.0025 * s.tint.rgb;
        return albedo * lit * 0.55 + extra;
    }
    if (kind == K_JUPITER) {
        // Cassini's cylindrical map (west longitude increasing to the
        // right, as planetary maps have it).
        let uv = vec2<f32>(fract(0.5 - ll.x / TAU), 0.5 - ll.y / PI);
        albedo = textureSampleLevel(jupiter_tex, lin, uv, 0.0).rgb * 1.1;
    }
    if (kind == K_GALILEAN) {
        let m = fbm(n * 5.0 + s.tint.rgb * 7.0, 5);
        albedo = s.tint.rgb * (0.75 + 0.5 * m);
    }
    if (kind == K_SATURN) {
        albedo = bands(ll.y, ll.x, 7.0, vec3<f32>(0.85, 0.74, 0.52), vec3<f32>(0.62, 0.5, 0.34));
        // The polar hexagon's blue-grey cap.
        albedo = mix(albedo, vec3<f32>(0.45, 0.52, 0.6), smoothstep(1.2, 1.4, abs(ll.y)));
    }
    if (kind == K_MARS) {
        let p = n * 3.0;
        let dark = fbm(p + vec3<f32>(2.0), 5);
        albedo = mix(vec3<f32>(0.75, 0.42, 0.25), vec3<f32>(0.42, 0.25, 0.17), smoothstep(0.45, 0.65, dark));
        albedo = mix(albedo, vec3<f32>(0.95), smoothstep(1.2, 1.3, abs(ll.y)));
    }
    if (kind == K_VENUS) {
        albedo = vec3<f32>(0.95, 0.9, 0.78) * (0.9 + 0.1 * fbm(n * 4.0, 4));
    }
    if (kind == K_ICE) {
        albedo = s.tint.rgb * (0.95 + 0.05 * sin(ll.y * 20.0));
    }
    // Limb darkening for the giants.
    let mu = sat(dot(n, -view));
    return albedo * lit * (0.75 + 0.25 * mu) * 0.85;
}

// ---------------------------------------------------------------- the Moon's relief

// Height of the Moon's surface (km above 1737.4 km, LRO LOLA) under a
// direction from its centre.
fn moon_height(s: Sphere, n: vec3<f32>) -> f32 {
    return textureSampleLevel(moon_dem, lin, equirect(local_frame(s, n)), 0.0).r;
}

// Small craters below the elevation map's 1.9 km grid: one per cell at
// three scales, a bowl with a raised rim, as a slope (east, north). A
// model of the texture of the ground, not a map of it.
fn crater_slope(n: vec3<f32>, east: vec3<f32>, north: vec3<f32>, foot_km: f32) -> vec2<f32> {
    var g = vec3<f32>(0.0);
    var cell_km = 6.0;
    for (var o = 0; o < 3; o = o + 1) {
        let fade = 1.0 - smoothstep(cell_km * 0.15, cell_km * 0.5, foot_km);
        if (fade > 0.0) {
            let q = n * (1737.4 / cell_km);
            let c = floor(q);
            let h = hash33(c + vec3<f32>(f32(o) * 17.0));
            let centre = c + 0.3 + h * 0.4;
            let rad = 0.12 + 0.3 * h.x * h.y;
            let dv = q - centre;
            let r = length(dv) / rad;
            if (r < 1.6 && h.z > 0.25) {
                // h(r) = depth (r^2 - 1) inside, a rim just outside; slope dh/dr.
                let depth = 0.2 * rad;
                var dh = 0.0;
                if (r < 1.0) { dh = 2.0 * r * depth; }
                dh = dh - depth * 2.4 * (r - 1.0) / 0.09 * exp(-(r - 1.0) * (r - 1.0) / 0.09) * 0.35;
                g = g + normalize(dv) * dh / rad * fade;
            }
        }
        cell_km = cell_km * 0.4;
    }
    return vec2<f32>(dot(g, east), dot(g, north));
}

// The surface normal at direction n: LOLA slopes, plus craters when close.
fn moon_normal(s: Sphere, n: vec3<f32>, uv: vec2<f32>, lat: f32, k: f32, view: vec3<f32>) -> vec3<f32> {
    let dims = vec2<f32>(textureDimensions(moon_dem));
    let du = 1.0 / dims.x;
    let dv = 1.0 / dims.y;
    let he = textureSampleLevel(moon_dem, lin, uv + vec2<f32>(du, 0.0), 0.0).r;
    let hw = textureSampleLevel(moon_dem, lin, uv - vec2<f32>(du, 0.0), 0.0).r;
    let hn = textureSampleLevel(moon_dem, lin, uv - vec2<f32>(0.0, dv), 0.0).r;
    let hs = textureSampleLevel(moon_dem, lin, uv + vec2<f32>(0.0, dv), 0.0).r;
    let dx = 1737.4 * TAU * du * max(cos(lat), 0.05);
    let dy = 1737.4 * PI * dv;
    let pole = s.axis.xyz;
    let east = normalize(cross(pole, n) + vec3<f32>(1e-6));
    let north = cross(n, east);
    var slope = vec2<f32>((he - hw) / (2.0 * dx), (hn - hs) / (2.0 * dy));
    // The ground's footprint per pixel, km, for the craters' fade.
    let foot = HIT_T / k * pixel() / max(V.scale.x, 1e-3);
    slope = slope + crater_slope(n, east, north, foot);
    return normalize(n - east * slope.x - north * slope.y);
}

// A ray against the Moon's real relief (for views from close by): march
// in from the sphere through the highest peaks until the ground is hit.
fn relief_t(s: Sphere, d: vec3<f32>) -> f32 {
    let c = s.centre.xyz;
    let k = s.centre.w / 1737.4;
    let top = s.centre.w + 11.0 * k;
    let tm = dot(c, d);
    let perp2 = max(dot(c, c) - tm * tm, 0.0);
    if (perp2 > top * top || tm <= 0.0) { return -1.0; }
    let hw = sqrt(top * top - perp2);
    var t = max(tm - hw, 0.0);
    let t1 = tm + hw;
    var prev = t;
    for (var i = 0; i < 200; i = i + 1) {
        let v = d * t - c;
        let r = length(v);
        let gap = r - s.centre.w - moon_height(s, v / r) * k;
        if (gap < 0.0) {
            // Bisect between the last point above and this one below.
            var a = prev;
            var b = t;
            for (var j = 0; j < 6; j = j + 1) {
                let m = 0.5 * (a + b);
                let vm = d * m - c;
                let rm = length(vm);
                if (rm - s.centre.w - moon_height(s, vm / rm) * k < 0.0) { b = m; } else { a = m; }
            }
            return b;
        }
        prev = t;
        t = t + max(gap * 0.7, (0.03 + t * 0.0004) * k);
        if (t > t1) { return -1.0; }
    }
    return -1.0;
}

// How much of the Sun a point on the Moon sees past the terrain towards
// it (soft, from the steepest blocking slope).
fn relief_light(s: Sphere, p: vec3<f32>, l: vec3<f32>) -> f32 {
    let c = s.centre.xyz;
    let k = s.centre.w / 1737.4;
    var t = 0.3 * k;
    var vis = 1.0;
    for (var i = 0; i < 28; i = i + 1) {
        let v = p + l * t - c;
        let r = length(v);
        let gap = r - s.centre.w - moon_height(s, v / r) * k;
        // The Sun is half a degree across: soften over its disc.
        vis = min(vis, sat(0.5 + gap / (t * 0.0093)));
        if (r > s.centre.w + 11.0 * k) { break; }
        t = t * 1.35 + 0.2 * k;
    }
    return vis;
}

// The depth of a point `z` kilometres ahead of the camera, as the engine's
// lens has it (reversed and infinite without a far plane).
fn depth_at(z_km: f32) -> f32 {
    let z = max(z_km * SPHERE_M / eng.eye.w, eng.lens.x);
    let near = eng.lens.x;
    let far = eng.lens.y;
    if (far <= 0.0) { return sat(near / z); }
    return sat(far * (z - near) / ((far - near) * z));
}

struct SphereOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_spheres(in: FOut) -> SphereOut {
    let dv = ray_view(in.ndc);
    let d = to_world(dv);
    let first = i32(V.fx2.x);
    let count = i32(V.fx2.y);
    var best_t = 1e30;
    var best = -1;
    for (var i = first; i < first + count; i = i + 1) {
        let s = SPHERES[i];
        var t = sphere_t(s.centre.xyz, s.centre.w, d);
        if (s.axis.w > 0.0) { t = spheroid_t(s, d); }
        if (i32(s.meridian.w) == K_MOON && length(s.centre.xyz) < 1.3 * s.centre.w) {
            t = relief_t(s, d);
        }
        if (t > 0.0 && t < best_t) {
            best_t = t;
            best = i;
        }
    }
    var col = vec3<f32>(0.0);
    var alpha = 0.0;
    let sunp = V.sun.xyz;
    if (best >= 0) {
        let s = SPHERES[best];
        let p = d * best_t;
        HIT_T = best_t;
        let n = sphere_normal(s, p);
        let l = normalize(sunp - p);
        col = surface(s, best, n, l, d);
        // Shadows of the other worlds: moons on Jupiter, Jupiter on moons.
        if (count > 1 && i32(s.meridian.w) != K_SUN) {
            col = col * (0.015 + 0.985 * sunlight(p + n * s.centre.w * 1e-4, best, first, count));
        }
        if (i32(s.meridian.w) == K_MOON && length(s.centre.xyz) < 1.3 * s.centre.w) {
            col = col * (0.02 + 0.98 * relief_light(s, p, l));
        }
        alpha = 1.0;
        // Shadow of a ring on its planet.
        if (s.tint.w > 0.0) {
            let pole = s.axis.xyz;
            let dn = dot(l, pole);
            if (abs(dn) > 1e-4) {
                let tr = -dot(p - s.centre.xyz, pole) / dn;
                if (tr > 0.0) {
                    let x = length(p + l * tr - s.centre.xyz) / s.centre.w;
                    col = col * (1.0 - 0.85 * ring_opacity(x));
                }
            }
        }
    }
    // Rings: in front of the planet, or seen beside it.
    for (var i = first; i < first + count; i = i + 1) {
        let s = SPHERES[i];
        if (s.tint.w <= 0.0) { continue; }
        let pole = s.axis.xyz;
        let dn = dot(d, pole);
        if (abs(dn) < 1e-5) { continue; }
        let t = dot(s.centre.xyz, pole) / dn;
        if (t <= 0.0 || (best >= 0 && t > best_t)) { continue; }
        let q = d * t;
        let x = length(q - s.centre.xyz) / s.centre.w;
        let op = ring_opacity(x);
        if (op <= 0.0) { continue; }
        let l = normalize(sunp - q);
        // The planet's shadow across the rings.
        let ts = sphere_t(s.centre.xyz - q, s.centre.w, l);
        let shade = select(1.0, 0.04, ts > 0.0);
        // Lit side or unlit side: light passes through thin parts.
        let same = sign(dot(l, pole)) == sign(-dn);
        let through = select(0.35 * (1.0 - op), 1.0, same);
        let rc = ring_colour(x) * shade * through * 1.1;
        col = rc * op + col * (1.0 - op);
        alpha = op + alpha * (1.0 - op);
    }
    // The Sun's glow and, when the sky is dark around it, the corona.
    let corona = V.fx.x;
    if (corona > 0.0 && (best < 0 || i32(SPHERES[best].meridian.w) != K_SUN)) {
        let sd = normalize(sunp);
        let ang = acos(clamp(dot(d, sd), -1.0, 1.0));
        let rs = 0.004654;
        let x = ang / rs;
        if (x > 1.0) {
            let up = normalize(cross(sd, vec3<f32>(0.0, 0.0, 1.0)));
            let side = cross(sd, up);
            let pa = atan2(dot(d, side), dot(d, up));
            // Streamers: long, along the solar equator; fine plumes at the
            // poles. Radial structure from noise in position angle only.
            let n1 = fbm(vec3<f32>(cos(pa) * 2.0, sin(pa) * 2.0, 0.3), 3);
            let n2 = vnoise(vec3<f32>(cos(pa) * 24.0, sin(pa) * 24.0, 1.7));
            let equ = pow(abs(sin(pa)), 3.0);
            let streamer = smoothstep(0.45, 0.75, n1) * equ;
            let plumes = (0.5 + 0.5 * n2) * (1.0 - equ);
            let reach = mix(3.2, 1.6, streamer);
            let k = pow(x, -4.0) * (0.7 + 0.3 * n2) * 1.1 + pow(x, -reach) * (0.12 + 0.5 * streamer + 0.08 * plumes);
            let glow = vec3<f32>(0.9, 0.93, 1.0) * k * corona;
            // Prominences: red tongues just beyond the limb.
            let prom = exp(-(x - 1.0) * 60.0) * smoothstep(0.55, 0.85, vnoise(vec3<f32>(cos(pa) * 9.0, sin(pa) * 9.0, 1.0)));
            if (best < 0) {
                col = col + glow + vec3<f32>(3.0, 0.25, 0.35) * prom * corona;
            }
        }
    }
    var o: SphereOut;
    o.colour = vec4<f32>(col, alpha);
    o.depth = eng.lens.w;
    if (best >= 0) { o.depth = depth_at(best_t * dv.z); }
    return o;
}
