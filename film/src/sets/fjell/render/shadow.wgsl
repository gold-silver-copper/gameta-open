// Depth from the sun, for one shadow cascade.

struct Shadow {
    view_proj: mat4x4<f32>,
    wind: vec4<f32>,
};

@group(0) @binding(0) var<uniform> s: Shadow;

@vertex
fn vs_terrain(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) snow: f32, @location(3) ice: f32, @location(4) scree: f32) -> @builtin(position) vec4<f32> {
    return s.view_proj * vec4<f32>(pos, 1.0);
}

// The skier, their gear and the head the view is in throw their shadow too.
@vertex
fn vs_gear(
    @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) mat: f32,
    @location(4) m0: vec4<f32>, @location(5) m1: vec4<f32>, @location(6) m2: vec4<f32>, @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    return s.view_proj * mat4x4<f32>(m0, m1, m2, m3) * vec4<f32>(pos, 1.0);
}

@vertex
fn vs_mesh(
    @location(0) vpos: vec3<f32>, @location(1) vnormal: vec3<f32>, @location(2) vcolor: vec3<f32>,
    @location(3) ipos: vec3<f32>, @location(4) iparams: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let c = cos(iparams.y);
    let sn = sin(iparams.y);
    let r = vec3<f32>(vpos.x * c - vpos.z * sn, vpos.y, vpos.x * sn + vpos.z * c);
    return s.view_proj * vec4<f32>(ipos + r * iparams.x, 1.0);
}
