// The star sky layer: stars hashed on the sphere of directions (a fixed
// sky, the same from every camera), with a faint Milky Way band, behind
// everything (no depth written).

import package::engine::math::sat;
import package::engine::hash::hash13;
import package::engine::noise::fbm;
import package::engine::view::{eng, ray};

struct Sky {
    // From the view's space into the sky's (galactic plane = y = 0).
    to_sky: mat4x4<f32>,
    // Brightness, star density, Milky Way, twinkle.
    look: vec4<f32>,
};

@group(1) @binding(0) var<uniform> S: Sky;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

fn stars_at(d: vec3<f32>, cells: f32) -> f32 {
    // A cube map of cells, one candidate star in each.
    let a = abs(d);
    var uv: vec2<f32>;
    var face: f32;
    if (a.x >= a.y && a.x >= a.z) { uv = d.yz / a.x; face = sign(d.x); }
    else if (a.y >= a.z) { uv = d.xz / a.y; face = 2.0 * sign(d.y); }
    else { uv = d.xy / a.z; face = 3.0 * sign(d.z); }
    let g = (uv * 0.5 + 0.5) * cells;
    let cell = floor(g);
    let f = fract(g) - 0.5;
    let h = hash13(vec3<f32>(cell, face));
    let off = vec2<f32>(hash13(vec3<f32>(cell, face + 7.0)), hash13(vec3<f32>(cell, face + 13.0))) - 0.5;
    let r = length(f - off * 0.7);
    let size = 0.5 / cells * eng.viewport.y / (2.0 * tan(eng.lens.z * 0.5));
    let mag = pow(h, 18.0);
    return mag * exp(-r * r * size * size * 6.0) * step(0.2, h);
}

@fragment
fn fs_sky(in: VOut) -> @location(0) vec4<f32> {
    let d = normalize((S.to_sky * vec4<f32>(ray(in.ndc), 0.0)).xyz);
    let tw = 1.0 + S.look.w * 0.3 * sin(eng.clock.x * 3.0 + hash13(floor(d * 300.0)) * 40.0);
    var s = stars_at(d, 180.0 * S.look.y) * 6.0 + stars_at(d, 60.0 * S.look.y) * 14.0;
    s = s * tw;
    let band = exp(-d.y * d.y * 40.0) * (0.6 + 0.4 * fbm(d * 6.0, 4));
    let milky = vec3<f32>(0.55, 0.6, 0.8) * band * 0.04 * S.look.z;
    let col = vec3<f32>(1.0, 0.95, 0.9) * s + milky;
    return vec4<f32>(col * S.look.x, 1.0);
}
