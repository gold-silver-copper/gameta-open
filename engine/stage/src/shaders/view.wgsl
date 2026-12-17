// The engine's view uniform: bind group 0 of every pipeline in every
// screen. One per view of a frame (a dynamic offset picks it); the whole
// frame's is the first.

struct Engine {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    // The eye in its space's units, and metres in one unit.
    eye: vec4<f32>,
    // Demo seconds, beat in the bar, bar, beat pulse (1 on the beat).
    clock: vec4<f32>,
    // The direction to the Sun in the view's space, and its strength.
    sun: vec4<f32>,
    // The view's size in pixels and their inverses.
    viewport: vec4<f32>,
    // Near, far (0: infinite reversed Z), vertical fov (radians), the
    // depth the pass clears to.
    lens: vec4<f32>,
};

@group(0) @binding(0) var<uniform> eng: Engine;

// The direction of the eye's ray through `ndc`. Unprojects a far point
// (the point at infinity of a reversed-Z camera, else the far plane), not a
// near one: a near point lies too close to a distant eye for f32 to tell
// them apart, and the rays would come out in blocks.
fn ray(ndc: vec2<f32>) -> vec3<f32> {
    if (eng.lens.y <= 0.0) {
        return normalize((eng.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0)).xyz);
    }
    let p = eng.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(p.xyz / p.w - eng.eye.xyz);
}
