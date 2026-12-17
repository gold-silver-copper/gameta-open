// Instanced 5x7 dot-matrix glyphs drawn into the HDR scene, so they bloom.

import package::engine::view::eng;

struct GIn {
    @location(0) pos: vec2<f32>,
    @location(1) size: f32,
    @location(2) glow: f32,
    @location(3) colour: vec4<f32>,
    @location(4) bits: vec2<u32>,
};

struct GOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) @interpolate(flat) bits: vec2<u32>,
    @location(3) glow: f32,
};

@vertex
fn vs_text(@builtin(vertex_index) vi: u32, g: GIn) -> GOut {
    let cx = f32((22u >> vi) & 1u);
    let cy = f32((52u >> vi) & 1u);
    let local = vec2<f32>(-1.5 + cx * 8.0, -1.5 + cy * 10.0);
    let px = g.pos + local * g.size;
    var o: GOut;
    o.clip = vec4<f32>(px.x / eng.viewport.x * 2.0 - 1.0, 1.0 - px.y / eng.viewport.y * 2.0, 0.0, 1.0);
    o.local = local;
    o.colour = g.colour;
    o.bits = g.bits;
    o.glow = g.glow;
    return o;
}

fn bit(bits: vec2<u32>, c: i32, r: i32) -> f32 {
    if (c < 0 || c > 4 || r < 0 || r > 6) { return 0.0; }
    let i = u32(r * 5 + c);
    if (i < 32u) { return f32((bits.x >> i) & 1u); }
    return f32((bits.y >> (i - 32u)) & 1u);
}

@fragment
fn fs_text(in: GOut) -> @location(0) vec4<f32> {
    let cell = floor(in.local);
    var core = 0.0;
    var glow = 0.0;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let c = cell + vec2<f32>(f32(dx), f32(dy));
            let b = bit(in.bits, i32(c.x), i32(c.y));
            if (b > 0.0) {
                let d = abs(in.local - (c + 0.5));
                let sq = max(d.x, d.y);
                core = max(core, 1.0 - smoothstep(0.38, 0.5, sq));
                glow = glow + exp(-length(in.local - (c + 0.5)) * 2.2);
            }
        }
    }
    let a = in.colour.a;
    let rgb = in.colour.rgb * (core + glow * 0.12 * in.glow);
    let alpha = sat1(core + glow * 0.1 * in.glow) * a;
    return vec4<f32>(rgb * a, alpha);
}

fn sat1(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
