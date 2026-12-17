// Shared by the scene shaders: the frame, the light and air, shadows.
// Mirrors `FrameUniform` in mod.rs.
struct Frame {
    view_proj: mat4x4<f32>,
    sky_from_clip: mat4x4<f32>, // clip space to directions, eye at the origin
    cascades: array<mat4x4<f32>, 4>,
    cam: vec4<f32>,        // eye position
    sun_dir: vec4<f32>,    // unit vector towards the sun
    sun_colour: vec4<f32>, // sunlight reaching the ground, exposure in w
    splits: vec4<f32>,     // how far each shadow cascade reaches
    texel: vec4<f32>,      // world size of a shadow texel in each cascade
    sky_light: vec4<f32>,  // light the whole sky sheds on level ground
    wind: vec4<f32>,       // the way the wind blows in xy, seconds in z
    haze: vec4<f32>,       // density per metre at base, falloff per metre, base height
    bounce: vec4<f32>,     // colour of the ground under the eye, linear
    screen: vec4<f32>,     // the target's width and height in pixels
};

@group(0) @binding(0) var<uniform> frame: Frame;
// The sky's radiance by angle round from the sun and height above the horizon
// (sky.rs).
@group(0) @binding(3) var sky_table: texture_2d<f32>;
@group(0) @binding(4) var sky_sampler: sampler;

const PI: f32 = 3.14159265;

// The sky's light arriving from `dir`, read from the table sky.rs made.
fn sky_colour(dir: vec3<f32>) -> vec3<f32> {
    let sun = frame.sun_dir.xyz;
    let flat_sun = normalize(vec2(sun.x, sun.z));
    let flat = dir.xz / max(length(dir.xz), 1e-5);
    let around = acos(clamp(dot(flat, flat_sun), -1.0, 1.0)) / PI;
    let up = asin(clamp(dir.y, -1.0, 1.0)) / (0.5 * PI);
    let v = 0.5 + 0.5 * sign(up) * sqrt(abs(up));
    return textureSampleLevel(sky_table, sky_sampler, vec2(around, v), 0.0).rgb;
}

// The colour of a long look through the dusty air along `dir`: the sky just
// above the horizon that way, which is the same air lit the same way.
fn haze_colour(dir: vec3<f32>) -> vec3<f32> {
    return sky_colour(normalize(vec3(dir.x, max(dir.y, 0.015), dir.z)));
}

// Share of light from distance `dist` along `dir` that survives the haze,
// whose density falls off exponentially with height.
fn transmittance(start: vec3<f32>, dir: vec3<f32>, dist: f32) -> f32 {
    let a = frame.haze.x;
    let b = frame.haze.y;
    let at_eye = a * exp(-b * (start.y - frame.haze.z));
    let rise = b * dir.y * dist;
    var depth = at_eye * dist;
    if abs(rise) > 1e-3 {
        depth = at_eye * dist * (1.0 - exp(-rise)) / rise;
    }
    return exp(-depth);
}

fn apply_haze(colour: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    let v = world_pos - frame.cam.xyz;
    let dist = max(length(v), 1e-3);
    let dir = v / dist;
    return mix(haze_colour(dir), colour, transmittance(frame.cam.xyz, dir, dist));
}

// A number in 0..1 for the integer cell holding `p`. Three integer
// multiplies: they are dear on some GPUs, and the ground hashes many cells.
fn cell_hash(p: vec2<f32>) -> f32 {
    let i = bitcast<vec2<u32>>(vec2<i32>(floor(p)));
    var h = i.x * 0x8da6b343u ^ i.y * 0xd8163841u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}

// Smooth value noise in 0..1 over `cell_hash` (the prelude's `value_noise` hashes otherwise).
fn cell_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = cell_hash(i);
    let b = cell_hash(i + vec2(1.0, 0.0));
    let c = cell_hash(i + vec2(0.0, 1.0));
    let d = cell_hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The slope of `cell_noise` at `p`, per unit of `p`.
fn noise_slope(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = cell_hash(i);
    let b = cell_hash(i + vec2(1.0, 0.0));
    let c = cell_hash(i + vec2(0.0, 1.0));
    let d = cell_hash(i + vec2(1.0, 1.0));
    return vec2(
        du.x * mix(b - a, d - c, u.y),
        du.y * mix(c - a, d - b, u.x),
    );
}
