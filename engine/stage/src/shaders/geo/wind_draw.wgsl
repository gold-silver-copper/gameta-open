// The wind particles drawn: each a short streamline traced back through
// the field from where the compute pass left it (geo::wind).

import package::engine::math::sat;
import package::engine::view::eng;
import package::engine::geo::{GEO, geo_at, geo_dir, geo_limb, geo_lift};
import package::geo::wind::{Particle, SEGS, W, speed_colour, step_on, wind_at};

@group(2) @binding(3) var<storage, read> parts: array<Particle>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) colour: vec4<f32>,
};

@vertex
fn vs_wind(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.colour = vec4<f32>(0.0);
    if (ii >= arrayLength(&parts) || W.look.x <= 0.0) { return o; }
    let q = parts[ii].p;
    // Both ends of this vertex's segment: a segment with either end past
    // a cut is hidden whole (a line to an off-screen point would streak).
    let k0 = vi / 2u;
    let end = vi % 2u;
    var ll = q.xy;
    var ll0 = q.xy;
    let h = -0.09 * W.look.z;
    for (var j = 0u; j <= k0; j = j + 1u) {
        ll0 = ll;
        ll = step_on(ll, h);
    }
    let head = geo_dir(q.x, q.y);
    let p0 = geo_at(geo_dir(ll0.x, ll0.y), W.p.w, head);
    let p1 = geo_at(geo_dir(ll.x, ll.y), W.p.w, head);
    if (min(p0.valid, p1.valid) < 0.0) { return o; }
    var p = p0;
    let k = k0 + end;
    if (end == 1u) { p = p1; } else { ll = ll0; }
    o.pos = eng_clip(p.pos + p.up * geo_lift(W.look.y));
    let s = length(wind_at(ll));
    let tail = 1.0 - f32(k) / f32(SEGS + 1u);
    let life = sat(q.z * 3.0) * sat((q.w - q.z) * 2.0);
    let limb = mix(1.0, geo_limb(p), GEO.proj.w);
    let fast = smoothstep(W.p.y * 0.1, W.p.y * 0.8, s);
    let a = tail * life * limb * W.look.x * W.p.z * (0.15 + fast);
    o.colour = vec4<f32>(speed_colour(s) * a, a);
    return o;
}

fn eng_clip(p: vec3<f32>) -> vec4<f32> {
    return eng.view_proj * vec4<f32>(p, 1.0);
}

@fragment
fn fs_wind(in: VOut) -> @location(0) vec4<f32> {
    return in.colour;
}
