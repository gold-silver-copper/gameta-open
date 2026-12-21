// The earthquakes' hypocentres as glowing dots, coloured by depth, in
// the planet's space, added on top and tested against its depth.

import package::engine::math::sat;
import package::engine::view::eng;

struct Dots {
    // Size (pixels at 1080), alpha, deepest shown (km), glow.
    look: vec4<f32>,
    // Shallowest shown (km), how far round the globe from the camera
    // they fade (dot of their direction and the eye's), unused.
    more: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> dots: array<vec4<f32>>;
@group(1) @binding(1) var<uniform> D: Dots;

struct DOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

// A depth ramp: shallow yellow, red, violet, deep blue-white.
fn depth_colour(km: f32) -> vec3<f32> {
    let k = sat(km / 700.0);
    if (k < 0.15) { return mix(vec3<f32>(1.6, 1.3, 0.4), vec3<f32>(1.6, 0.35, 0.1), k / 0.15); }
    if (k < 0.5) { return mix(vec3<f32>(1.6, 0.35, 0.1), vec3<f32>(1.0, 0.15, 0.8), (k - 0.15) / 0.35); }
    return mix(vec3<f32>(1.0, 0.15, 0.8), vec3<f32>(0.5, 0.8, 1.8), (k - 0.5) / 0.5);
}

@vertex
fn vs_dot(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> DOut {
    let d = dots[ii];
    var o: DOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.colour = vec3<f32>(0.0);
    if (d.w > D.look.z || d.w < D.more.x) { return o; }
    let clip = eng.view_proj * vec4<f32>(d.xyz, 1.0);
    if (clip.w <= 1e-4) { return o; }
    let corner = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corner[vi % 6u];
    let size = D.look.x * eng.viewport.y / 1080.0;
    o.pos = clip + vec4<f32>(c * size / eng.viewport.xy * clip.w, 0.0, 0.0);
    o.uv = c;
    let facing = dot(normalize(d.xyz), normalize(eng.eye.xyz));
    o.colour = depth_colour(d.w) * D.look.y * sat((facing - D.more.y) * 4.0);
    return o;
}

@fragment
fn fs_dot(in: DOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 > 1.0) { discard; }
    let k = exp(-r2 * 3.0) * (1.0 + D.look.w * exp(-r2 * 12.0));
    return vec4<f32>(in.colour * k, 0.0);
}
