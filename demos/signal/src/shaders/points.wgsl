// Points: cities, landing stations, data centres, satellites, snow in the
// water, the packet. Each a soft disc of light facing the eye, a fixed
// size on screen, depth-tested against the planet.

import package::engine::view::eng;

struct Point {
    // Where (view-space units) and its size (px; negative: metres).
    pos: vec4<f32>,
    colour: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> pts: array<Point>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
};

@vertex
fn vs_point(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.colour = vec4<f32>(0.0);
    if (ii >= arrayLength(&pts)) { return o; }
    let p = pts[ii];
    let c = eng.view_proj * vec4<f32>(p.pos.xyz, 1.0);
    if (c.w <= 1e-6) { return o; }
    let xs = array<f32, 6>(-1.0, 1.0, -1.0, -1.0, 1.0, 1.0);
    let ys = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    let uv = vec2<f32>(xs[vi % 6u], ys[vi % 6u]);
    let focal = eng.viewport.y / (2.0 * tan(eng.lens.z * 0.5));
    var size = p.pos.w;
    if (size < 0.0) {
        size = clamp(-size * focal / c.w, 1.0, 5.0);
    }
    let off = uv * size / eng.viewport.xy;
    o.pos = vec4<f32>(c.xy + off * c.w, c.z, c.w);
    o.uv = uv;
    o.colour = p.colour;
    return o;
}

@fragment
fn fs_point(in: VOut) -> @location(0) vec4<f32> {
    let d2 = dot(in.uv, in.uv);
    if (d2 > 1.0) { discard; }
    let k = exp(-d2 * 10.0) + 0.25 * exp(-d2 * 3.0);
    return vec4<f32>(in.colour.rgb * in.colour.a * k, 0.0);
}
