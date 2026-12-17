// fjell's hash of a 2D point, 0..1: Dave Hoskins' hash taken through 3D,
// what fjell's noise, scree and grain were made with (the prelude's
// `hash2` is the 2D form, a different pattern).
fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
