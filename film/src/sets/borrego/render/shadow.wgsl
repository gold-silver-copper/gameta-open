// Depth-only drawing from the sun for one shadow cascade.
struct Cascade {
    light: mat4x4<f32>,
    wind: vec4<f32>,
};
@group(0) @binding(0) var<uniform> cascade: Cascade;

@vertex
fn vs_terrain(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    return cascade.light * vec4(pos, 1.0);
}

// Meshes the GPU moves, placed as bodies.wgsl places them (moved.wgsl).
@vertex
fn vs_carried(@location(0) pos: vec3<f32>, @location(3) slot: u32) -> @builtin(position) vec4<f32> {
    return cascade.light * vec4(carry(slot, pos, 1.0), 1.0);
}

@vertex
fn vs_bent(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(3) bones: vec2<u32>,
    @location(4) share: f32,
    @builtin(instance_index) base: u32,
) -> @builtin(position) vec4<f32> {
    return cascade.light * vec4(bend(base, pos, normal.xyz, bones, share).pos, 1.0);
}

@vertex
fn vs_plant(
    @location(0) pos: vec3<f32>,
    @location(3) a: vec4<f32>,
    @location(4) b: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    return cascade.light * vec4(plant_place(pos, a, b) + plant_sway(pos, a, b, cascade.wind), 1.0);
}

// Plants and their stems, each turned by its own quaternion `c`.
@vertex
fn vs_plant_turned(
    @location(0) pos: vec3<f32>,
    @location(3) a: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) c: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let w = plant_place_turned(pos, a, b, c) + plant_sway(pos, a, b, cascade.wind);
    return cascade.light * vec4(w, 1.0);
}
