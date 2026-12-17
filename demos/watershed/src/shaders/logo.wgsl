// The title in drops of water: each dot of the 5x7 lettering falls from
// above at its own moment, lands, and rings out a ripple.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::view::eng;
import package::engine::logo::{LOGO_COLS, logo_bit};

struct Logo {
    // Shown (0..1), seconds since the drops began, kick, height (dots above
    // the centre).
    a: vec4<f32>,
    // Width of the lettering (fraction of the frame), fall time (s), spread
    // of the landings (s).
    b: vec4<f32>,
};

@group(1) @binding(0) var<uniform> O: Logo;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_logo(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

fn landing(col: i32, row: i32) -> f32 {
    return hash21(vec2<f32>(f32(col), f32(row)) * 1.37 + 0.5) * O.b.z + f32(col) * 0.012;
}

@fragment
fn fs_logo(in: VOut) -> @location(0) vec4<f32> {
    let px = (in.ndc * 0.5 + 0.5) * eng.viewport.xy;
    let pitch = eng.viewport.x * O.b.x / LOGO_COLS;
    // Logo space in dots: x from the left edge, y up from the bottom row.
    let gx = (px.x - eng.viewport.x * 0.5) / pitch + LOGO_COLS * 0.5;
    let gy = (px.y - eng.viewport.y * 0.5) / pitch + 3.5 - O.a.w;
    let col = i32(floor(gx));
    let t = O.a.y;
    var c = vec3<f32>(0.0);
    // Falling and landed drops in this column.
    for (var row = 0; row < 7; row = row + 1) {
        if (!logo_bit(col, row)) { continue; }
        let land = landing(col, row);
        let fall = max(land - t, 0.0) / max(O.b.y, 0.01);
        if (fall > 1.0) { continue; }
        let centre = vec2<f32>(f32(col) + 0.5, 7.0 - (f32(row) + 0.5) + fall * fall * 14.0);
        let q = vec2<f32>(gx, gy) - centre;
        // A drop stretches as it falls.
        let stretch = 1.0 + fall * 2.5;
        let d = length(vec2<f32>(q.x, q.y / stretch));
        let body = sat((0.4 - d) * pitch * 0.5);
        let glow = exp(-d * d * 6.0) * 0.5;
        let wet = select(1.0, 0.6, fall > 0.0);
        c = c + vec3<f32>(0.55, 0.85, 1.0) * (body * 1.4 + glow) * wet;
    }
    // Ripples round the landings of the neighbouring dots.
    let cx = i32(floor(gx));
    let cy = i32(floor(7.0 - gy));
    for (var dy = -2; dy <= 2; dy = dy + 1) {
        for (var dx = -2; dx <= 2; dx = dx + 1) {
            let ccol = cx + dx;
            let crow = cy + dy;
            if (!logo_bit(ccol, crow)) { continue; }
            let since = t - landing(ccol, crow);
            if (since < 0.0 || since > 2.0) { continue; }
            let centre = vec2<f32>(f32(ccol) + 0.5, 7.0 - (f32(crow) + 0.5));
            let r = length(vec2<f32>(gx, gy) - centre);
            let ring = exp(-pow((r - since * 1.6) * 6.0, 2.0)) * (1.0 - since / 2.0);
            c = c + vec3<f32>(0.3, 0.6, 1.0) * ring * 0.5;
        }
    }
    c = c * (1.0 + O.a.z * 0.4);
    return vec4<f32>(c * O.a.x, 0.0);
}
