// Moons and planets, ray traced on a billboard round each: a sphere
// mapped with its picture (the Moon, Jupiter) or banded (Saturn, the
// others), lit by the Sun, with a ring plane for Saturn that casts its
// shadow on the planet and takes the planet's. Writes its depth.

import package::engine::math::{PI, TAU, sat};
import package::engine::view::eng;
import package::engine::noise::fbm;

struct Body {
    // Centre, radius.
    a: vec4<f32>,
    // Pole (unit), ring inner radius (radii, 0 none).
    b: vec4<f32>,
    // Prime meridian (unit, at right angles to the pole), ring outer radius.
    c: vec4<f32>,
    // Direction to the Sun, kind (0 plain, 1 the Moon, 2 Jupiter, 3 Saturn, 4 ice giant).
    d: vec4<f32>,
    // Colour, exposure.
    e: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> bodies: array<Body>;
@group(1) @binding(1) var moon_map: texture_2d<f32>;
@group(1) @binding(2) var jupiter_map: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) id: u32,
};

@vertex
fn vs_body(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    let b = bodies[ii];
    let centre = b.a.xyz;
    let r = b.a.w * max(1.0, b.c.w) * 1.02;
    let eye = eng.eye.xyz;
    let to = centre - eye;
    let d = length(to);
    let f = to / max(d, 1e-9);
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(dot(up, f)) > 0.99) { up = vec3<f32>(1.0, 0.0, 0.0); }
    let rt = normalize(cross(f, up));
    let u = cross(rt, f);
    // The silhouette of a sphere seen from nearby is wider than its radius.
    let grow = d / sqrt(max(d * d - r * r, r * r * 0.01));
    let corner = vi % 6u;
    let x = select(-1.0, 1.0, corner == 1u || corner == 2u || corner == 4u);
    let y = select(-1.0, 1.0, corner == 2u || corner == 4u || corner == 5u);
    // Put the billboard in front of the body so it is never clipped by it.
    let w = centre - f * r + (rt * x + u * y) * r * grow * (d - r) / max(d, 1e-9);
    var o: VOut;
    o.pos = eng.view_proj * vec4<f32>(w, 1.0);
    o.world = w;
    o.id = ii;
    return o;
}

fn sphere(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, r: f32) -> f32 {
    let oc = ro - c;
    let bb = dot(oc, rd);
    let cc = dot(oc, oc) - r * r;
    let h = bb * bb - cc;
    if (h < 0.0) { return -1.0; }
    return -bb - sqrt(h);
}

// Saturn's rings by radius (planet radii): C, B, the Cassini division, A
// with the Encke gap, and the thin F ring.
fn ring_density(x: f32) -> f32 {
    var d = 0.0;
    if (x > 1.24 && x < 1.53) { d = 0.12 + 0.05 * sin(x * 300.0); }
    if (x >= 1.53 && x < 1.95) { d = 0.75 + 0.2 * sin(x * 140.0) + 0.05 * sin(x * 977.0); }
    if (x >= 1.95 && x < 2.03) { d = 0.04; }
    if (x >= 2.03 && x < 2.27) { d = 0.45 + 0.1 * sin(x * 211.0); }
    if (x > 2.21 && x < 2.218) { d = 0.0; }
    if (x > 2.322 && x < 2.33) { d = 0.5; }
    return sat(d);
}

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_body(in: VOut) -> FOut {
    let b = bodies[in.id];
    let centre = b.a.xyz;
    let r = b.a.w;
    let pole = b.b.xyz;
    let mer = b.c.xyz;
    let east = cross(pole, mer);
    let sun = normalize(b.d.xyz);
    let kind = b.d.w;
    let ro = eng.eye.xyz;
    let rd = normalize(in.world - ro);
    let ts = sphere(ro, rd, centre, r);
    // The ring plane.
    var tr = -1.0;
    var ring = 0.0;
    var rx = 0.0;
    if (b.b.w > 0.0) {
        let den = dot(rd, pole);
        if (abs(den) > 1e-6) {
            let t = dot(centre - ro, pole) / den;
            let q = ro + rd * t - centre;
            rx = length(q) / r;
            if (t > 0.0 && rx > b.b.w && rx < b.c.w) {
                tr = t;
                ring = ring_density(rx);
            }
        }
    }
    var col = vec3<f32>(0.0);
    var alpha = 0.0;
    var t_hit = -1.0;
    if (ts > 0.0) {
        let p = ro + rd * ts;
        let n = (p - centre) / r;
        let lat = asin(clamp(dot(n, pole), -1.0, 1.0));
        let lon = atan2(dot(n, east), dot(n, mer));
        let uv = vec2<f32>(lon / TAU + 0.5, 0.5 - lat / PI);
        var albedo = b.e.rgb;
        if (kind > 0.5 && kind < 1.5) {
            albedo = textureSampleLevel(moon_map, smp, uv, 0.0).rgb * 1.2;
        } else if (kind > 1.5 && kind < 2.5) {
            albedo = textureSampleLevel(jupiter_map, smp, uv, 0.0).rgb;
        } else if (kind > 2.5 && kind < 3.5) {
            let s = sin(lat * 1.0);
            let band = 0.5 + 0.5 * sin(s * 38.0 + fbm(n * 6.0, 3) * 1.5);
            albedo = mix(vec3<f32>(0.82, 0.7, 0.5), vec3<f32>(0.95, 0.88, 0.7), band);
        } else if (kind > 3.5) {
            let band = 0.5 + 0.5 * sin(sin(lat) * 12.0);
            albedo = b.e.rgb * (0.92 + 0.08 * band);
        }
        var light = sat(dot(n, sun));
        // The rings' shadow on the planet.
        if (b.b.w > 0.0) {
            let den = dot(sun, pole);
            if (abs(den) > 1e-4) {
                let t = dot(centre - p, pole) / den;
                if (t > 0.0) {
                    let x = length(p + sun * t - centre) / r;
                    if (x > b.b.w && x < b.c.w) { light = light * (1.0 - 0.8 * ring_density(x)); }
                }
            }
        }
        // A soft limb for the gas giants.
        let limb = select(1.0, 0.75 + 0.25 * sat(dot(n, -rd)), kind > 1.5);
        col = albedo * (light * 1.25 + 0.015) * limb;
        alpha = 1.0;
        t_hit = ts;
    }
    if (tr > 0.0 && ring > 0.0 && (ts < 0.0 || tr < ts)) {
        let q = ro + rd * tr;
        // The planet's shadow on the rings.
        let lit = select(1.0, 0.05, sphere(q, sun, centre, r) > 0.0);
        let rc = mix(vec3<f32>(0.75, 0.68, 0.58), vec3<f32>(0.92, 0.86, 0.74), sat((rx - 1.5) * 1.5));
        let rcol = rc * lit * (0.25 + 0.9 * abs(dot(sun, pole)));
        col = rcol * ring + col * (1.0 - ring);
        alpha = ring + alpha * (1.0 - ring);
        t_hit = tr;
    }
    if (alpha <= 0.002) { discard; }
    var o: FOut;
    let c = eng.view_proj * vec4<f32>(ro + rd * t_hit, 1.0);
    o.depth = c.z / c.w;
    o.colour = vec4<f32>(col * b.e.w * alpha, alpha);
    return o;
}
