// Points of light: the ships and canoes at the heads of their tracks,
// islands, planets too small to see, the Sun. Screen-sized billboards
// added on top, depth-tested.

import package::engine::math::sat;
import package::engine::view::eng;

struct Sprite {
    p: vec3<f32>,
    // Size in pixels.
    size: f32,
    c: vec4<f32>,
    // Kind (0 glow, 1 ring, 2 star with rays), unused.
    k: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> sprites: array<Sprite>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) col: vec4<f32>,
    @location(2) kind: f32,
    @location(3) dir: vec2<f32>,
};

@vertex
fn vs_sprite(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    let s = sprites[ii];
    let corner = vi % 6u;
    let x = select(-1.0, 1.0, corner == 1u || corner == 2u || corner == 4u);
    let y = select(-1.0, 1.0, corner == 2u || corner == 4u || corner == 5u);
    var o: VOut;
    let c = eng.view_proj * vec4<f32>(s.p, 1.0);
    o.pos = vec4<f32>(c.xy + vec2<f32>(x, y) * s.size / eng.viewport.xy * c.w, c.z, c.w);
    if (c.w <= 1e-6) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    o.uv = vec2<f32>(x, y);
    o.col = s.c;
    o.kind = s.k.x;
    o.dir = s.k.yz;
    return o;
}

@fragment
fn fs_sprite(in: VOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    var a = 0.0;
    if (in.kind < 0.5) {
        a = exp(-r2 * 9.0) * 1.5 + exp(-r2 * 3.0) * 0.35;
    } else if (in.kind < 1.5) {
        let r = sqrt(r2);
        a = exp(-pow((r - 0.7) * 9.0, 2.0)) + exp(-r2 * 30.0) * 0.8;
    } else if (in.kind > 2.5) {
        // A beam of scattered light along the screen direction (k.y, k.z).
        let d = normalize(vec2<f32>(in.dir.x, in.dir.y));
        let across = abs(dot(in.uv, vec2<f32>(-d.y, d.x)));
        let along = abs(dot(in.uv, d));
        a = (exp(-pow(across / 0.012, 2.0)) * 0.5 + exp(-pow(across / 0.05, 2.0)) * 0.12) * (1.0 - along);
        return vec4<f32>(in.col.rgb * a * in.col.a, 0.0);
    } else {
        let ax = exp(-abs(in.uv.y) * 40.0) * (1.0 - abs(in.uv.x));
        let ay = exp(-abs(in.uv.x) * 40.0) * (1.0 - abs(in.uv.y));
        a = exp(-r2 * 40.0) * 3.0 + exp(-r2 * 6.0) * 0.4 + (ax + ay) * 0.6;
    }
    a = a * sat(1.0 - r2);
    return vec4<f32>(in.col.rgb * a * in.col.a, 0.0);
}
