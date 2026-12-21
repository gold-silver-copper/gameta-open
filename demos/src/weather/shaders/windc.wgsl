// What the wind particles' passes share.

import package::engine::math::sat;
import package::wx::{EARTH_KM, wind_at};

struct Particle {
    // Latitude, longitude (radians), age, life (seconds).
    p: vec4<f32>,
};

const SEGS: u32 = 7u;

// A step of `dt` real seconds from (lat, lon) along the wind there.
fn step_on(ll: vec2<f32>, dt: f32) -> vec2<f32> {
    let w = wind_at(ll);
    let k = dt / (EARTH_KM * 1000.0);
    let lat = clamp(ll.x + w.y * k, -1.55, 1.55);
    return vec2<f32>(lat, ll.y + w.x * k / max(cos(ll.x), 0.05));
}

// Speed to colour: slow blue, through cyan and white, the jet's core hot.
fn speed_colour(s: f32, surface: bool) -> vec3<f32> {
    let x = sat(s / select(80.0, 22.0, surface));
    var c = mix(vec3<f32>(0.15, 0.35, 1.0), vec3<f32>(0.3, 0.95, 1.0), sat(x * 2.0));
    c = mix(c, vec3<f32>(1.0, 1.0, 0.95), sat(x * 2.0 - 1.0));
    c = mix(c, vec3<f32>(1.0, 0.55, 0.25), sat(x * 3.0 - 2.2));
    return c;
}

