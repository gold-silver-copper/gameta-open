// The hexagon wipe: cells of a hexagon grid open from the centre outwards
// (a little shuffled) as `progress` goes 0..1. x: how much of the new
// picture shows at `uv` (0 or 1), y: the bright rim at the cells' edges.

import package::engine::hash::hash21;

fn hex_wipe(uv: vec2<f32>, aspect: f32, progress: f32) -> vec2<f32> {
    let q = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 9.0;
    let s = vec2<f32>(1.0, 1.7320508);
    let hh = s * 0.5;
    let va = q - s * floor(q / s) - hh;
    let vb = (q - hh) - s * floor((q - hh) / s) - hh;
    let gv = select(vb, va, dot(va, va) < dot(vb, vb));
    let cell = q - gv;
    let order = length(cell) / 9.0 + hash21(floor(cell * 2.0)) * 0.35;
    let front = progress * 1.6;
    let edge_d = max(dot(abs(gv), normalize(vec2<f32>(1.0, 1.7320508))), abs(gv.x));
    let local = clamp((front - order) * 6.0, 0.0, 1.0);
    let shown = step(edge_d, local * 0.5);
    let rim = (1.0 - smoothstep(0.0, 0.04, abs(edge_d - local * 0.5))) * step(0.01, local) * step(local, 0.99);
    return vec2<f32>(shown, rim);
}
