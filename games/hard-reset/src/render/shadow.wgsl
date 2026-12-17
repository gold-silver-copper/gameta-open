// One cascade of the sun's shadow map: depth alone.

struct Sun { view_proj: mat4x4<f32> }
@group(0) @binding(0) var<uniform> sun: Sun;

@vertex
fn vs_shadow(
    @location(0) pos: vec3<f32>,
    @location(2) m0: vec4<f32>,
    @location(3) m1: vec4<f32>,
    @location(4) m2: vec4<f32>,
    @location(5) m3: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let w = m0.xyz * pos.x + m1.xyz * pos.y + m2.xyz * pos.z + m3.xyz;
    return sun.view_proj * vec4<f32>(w, 1.0);
}

@vertex
fn vs_body(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    return sun.view_proj * vec4<f32>(pos, 1.0);
}
