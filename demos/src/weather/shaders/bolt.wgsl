// Lightning: the channel and its branches as glowing ribbons facing the
// camera, one instance a segment, added over the storm and hidden behind
// the towers by depth.

import package::engine::math::sat;
import package::engine::view::eng;

struct Seg {
    // From (xyz, width in metres), to (xyz, brightness).
    a: vec4<f32>,
    b: vec4<f32>,
};

struct Bolt {
    // Brightness now, segments, _, _.
    k: vec4<f32>,
    segs: array<Seg, 192>,
};

@group(1) @binding(0) var<uniform> B: Bolt;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) across: f32,
    @location(1) glow: f32,
};

@vertex
fn vs_bolt(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    let s = B.segs[min(ii, 191u)];
    let end = select(0.0, 1.0, vi == 1u || vi == 2u || vi == 4u);
    let side = select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u);
    let p = mix(s.a.xyz, s.b.xyz, end);
    let to_eye = normalize(eng.eye.xyz - p);
    let dir = normalize(s.b.xyz - s.a.xyz + vec3<f32>(1e-4));
    let w = normalize(cross(dir, to_eye) + vec3<f32>(1e-5));
    // Wide enough to glow, never thinner than about two pixels.
    let dist = length(eng.eye.xyz - p);
    let px = dist * 2.0 * tan(eng.lens.z * 0.5) / eng.viewport.y;
    let width = max(s.a.w * 6.0, px * 2.5);
    o.pos = eng.view_proj * vec4<f32>(p + w * side * width, 1.0);
    o.across = side;
    o.glow = s.b.w * B.k.x * select(0.0, 1.0, f32(ii) < B.k.y);
    return o;
}

@fragment
fn fs_bolt(in: VOut) -> @location(0) vec4<f32> {
    let x = abs(in.across);
    let core = exp(-x * x * 40.0) * 6.0 + exp(-x * x * 4.0) * 0.8;
    let c = vec3<f32>(0.75, 0.82, 1.0) * core * in.glow * 6.0;
    return vec4<f32>(c, 0.0);
}
