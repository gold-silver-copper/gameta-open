// Shared by TSERKVA's scene shaders: its own uniform (group 1; the
// engine's view is group 0), the full-screen triangle, rays and depth.

import package::engine::view::eng;

struct Params {
    // Kind (0 outside, 1 the nave inside), seconds into the scene, walls
    // built 0..1, roofs raised 0..1.
    scene: vec4<f32>,
    // Time of day (0 dawn, 1 alpenglow, 2 winter night, blended), snow
    // cover 0..1, mist, the windows' candlelight.
    look: vec4<f32>,
    // The music: great bell, small bells, voices, the axe.
    pulse: vec4<f32>,
    // The bells' swing (radians): great, left, right; the drone.
    swing: vec4<f32>,
    // Seconds since the last four great-bell strokes (the golden rings).
    rings: vec4<f32>,
    // Frames, style, gallery height, the nave's index (church.rs).
    church: vec4<f32>,
    // Two a frame: (centre x, z, half x, z), (wall, tiers, roof, dome).
    frames: array<vec4<f32>, 10>,
    // Motes: snowfall, embers, golden dust, their size (pixels at 1080p).
    motes: vec4<f32>,
    // Incense shafts, god rays, the crosses' gleam, sun-disc strength.
    extra: vec4<f32>,
};

@group(1) @binding(0) var<uniform> P: Params;

// Kept in step with church.rs and timeline.rs.
const LOG: f32 = 0.3;
const BELFRY: vec3<f32> = vec3<f32>(-15.0, 11.0, 6.6);

struct FOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

struct SceneOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn full(vi: u32) -> FOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: FOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.ndc = vec2<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0);
    return o;
}

fn ray_dir(ndc: vec2<f32>) -> vec3<f32> {
    let a = eng.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let b = eng.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(b.xyz / b.w - a.xyz / a.w);
}

fn depth_of(p: vec3<f32>) -> f32 {
    let c = eng.view_proj * vec4<f32>(p, 1.0);
    return clamp(c.z / c.w, 0.0, 1.0);
}
