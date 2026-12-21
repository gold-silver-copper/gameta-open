// The wind particles drawn: each a short streamline traced back through
// the field from where the compute pass left it, coloured by speed.

import package::engine::math::sat;
import package::engine::view::eng;
import package::wx::{W, EARTH_KM, unit, wind_at};
import package::windc::{Particle, SEGS, step_on, speed_colour};

@group(2) @binding(0) var<storage, read> parts: array<Particle>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) colour: vec4<f32>,
};

@vertex
fn vs_wind(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    let q = parts[ii].p;
    // Vertex vi of the line list: segment vi / 2, its end vi % 2.
    let k = vi / 2u + vi % 2u;
    var ll = q.xy;
    let h = -0.09 * W.part.y;
    for (var j = 0u; j < k; j = j + 1u) {
        ll = step_on(ll, h);
    }
    let surface = W.wind.w > 0.5;
    let lift = select(1.0 + 10.0 * W.sky.w / EARTH_KM, 1.0 + 1.2 * W.sky.w / EARTH_KM, surface);
    let p = unit(ll.x, ll.y) * lift;
    o.pos = eng.view_proj * vec4<f32>(p, 1.0);
    let s = length(wind_at(ll));
    let tail = 1.0 - f32(k) / f32(SEGS + 1u);
    let life = sat(q.z * 3.0) * sat((q.w - q.z) * 2.0);
    // Far side of the planet: hidden by depth; the limb fades.
    let facing = sat(dot(normalize(p), normalize(eng.eye.xyz - p)) * 4.0);
    let gain = select(0.0, 1.0, abs(ll.x - q.x) < 0.5) * W.part.z * W.part.w;
    // The fast air shines; the calm barely shows.
    let fast = select(smoothstep(28.0, 75.0, s), smoothstep(3.0, 12.0, s), surface);
    o.colour = vec4<f32>(speed_colour(s, surface) * tail * life * facing * gain * (0.04 + 1.3 * fast), 1.0);
    return o;
}

@fragment
fn fs_wind(in: VOut) -> @location(0) vec4<f32> {
    return in.colour;
}
