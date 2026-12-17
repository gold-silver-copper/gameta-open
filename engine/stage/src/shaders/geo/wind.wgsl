// Wind particles on a u/v field (m/s east and north, the grid's first two
// channels): a compute pass carries each one along the wind, sped up, and
// respawns it where it dies; each draws as a short streamline traced back
// through the field, through the shared projection, coloured by speed.

import package::engine::math::{PI, sat};
import package::engine::geo::{EARTH_M, geo_dir, grid_in, grid_uv};

struct Wind {
    // Fade, lift, speed-up (sim seconds a real one), step (s, this frame).
    look: vec4<f32>,
    // The grid's bounds: north, south, west, east (degrees).
    bounds: vec4<f32>,
    // Particles, the speed the colours top out at (m/s), brightness,
    // altitude drawn at (m).
    p: vec4<f32>,
};

struct Particle {
    // Latitude, longitude (radians), age, life (seconds).
    p: vec4<f32>,
};

const SEGS: u32 = 7u;

@group(2) @binding(0) var<uniform> W: Wind;
@group(2) @binding(1) var field: texture_2d<f32>;
@group(2) @binding(2) var smp: sampler;

fn wind_at(ll: vec2<f32>) -> vec2<f32> {
    let uv = grid_uv(geo_dir(ll.x, ll.y), W.bounds);
    return textureSampleLevel(field, smp, uv, 0.0).xy * grid_in(uv);
}

// A step of `dt` sim seconds from (lat, lon) along the wind there.
fn step_on(ll: vec2<f32>, dt: f32) -> vec2<f32> {
    let w = wind_at(ll);
    let k = dt / EARTH_M;
    let lat = clamp(ll.x + w.y * k, -1.55, 1.55);
    return vec2<f32>(lat, ll.y + w.x * k / max(cos(ll.x), 0.05));
}

fn speed_colour(s: f32) -> vec3<f32> {
    let x = sat(s / max(W.p.y, 1.0));
    var c = mix(vec3<f32>(0.15, 0.35, 1.0), vec3<f32>(0.3, 0.95, 1.0), sat(x * 2.0));
    c = mix(c, vec3<f32>(1.0, 1.0, 0.95), sat(x * 2.0 - 1.0));
    c = mix(c, vec3<f32>(1.0, 0.55, 0.25), sat(x * 3.0 - 2.2));
    return c;
}

