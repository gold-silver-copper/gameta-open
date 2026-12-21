// Floating sunlit golden linen dust & Carpathian twilight motes.
// Drawn additively as soft screen-aligned particles in front of the cloth.

import package::engine::math::{TAU, sat};
import package::engine::hash::{hash11, hash21};
import package::engine::view::eng;

struct MotesU {
    // alpha, size (1080p px), drift_speed, pulse
    style: vec4<f32>,
    // tint RGB, spread radius
    colour: vec4<f32>,
};

@group(1) @binding(0) var<uniform> M: MotesU;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) quad: vec2<f32>,
    @location(1) glow: f32,
};

@vertex
fn vs_mote(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    let q = corners[vi];
    let id = f32(ii) + 1.0;
    let t = eng.clock.x * M.style.z;
    let spread = M.colour.w;

    // Deterministic gentle 3D buoyant drift in front of the cloth
    let h1 = hash11(id * 1.13);
    let h2 = hash11(id * 2.71);
    let h3 = hash11(id * 4.19);

    let px = (h1 - 0.5) * 2.0 * spread + sin(t * (0.4 + 0.3 * h2) + h3 * TAU) * 0.32;
    let py = fract(h2 + t * (0.025 + 0.02 * h3)) * 2.0 * spread - spread;
    let pz = (h3 - 0.35) * 1.8 + 0.55 + cos(t * 0.5 + h1 * TAU) * 0.25;

    let clip = eng.view_proj * vec4<f32>(px, py, pz, 1.0);
    let scale = M.style.y * (0.55 + 0.85 * hash21(vec2<f32>(id, 3.7))) * (eng.viewport.y / 1080.0);
    let offset = vec2<f32>(q.x * scale * eng.viewport.z * 2.0, q.y * scale * eng.viewport.w * 2.0) * clip.w;

    var o: VOut;
    o.pos = vec4<f32>(clip.xy + offset, clip.z, clip.w);
    o.quad = q;
    let twinkle = 0.55 + 0.45 * sin(eng.clock.x * (1.8 + 2.5 * h1) + id * 5.3);
    o.glow = twinkle * M.style.x * (0.8 + 0.4 * M.style.w);
    return o;
}

@fragment
fn fs_mote(in: VOut) -> @location(0) vec4<f32> {
    if (in.glow <= 0.001) {
        discard;
    }
    let r2 = dot(in.quad, in.quad);
    if (r2 > 1.0) {
        discard;
    }
    let falloff = exp(-r2 * 4.5) * (1.0 - r2);
    let col = M.colour.rgb * falloff * in.glow;
    return vec4<f32>(col, 1.0);
}
