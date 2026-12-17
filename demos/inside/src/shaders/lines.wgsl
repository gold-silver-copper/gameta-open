// Glowing lines and dots in the planet's space: the seismic rays (their
// points carry travel time, so drawing them up to a moment draws the
// wavefront at their heads), the magnetic field lines (their points carry
// arc length, and pulses run out along them), and the earthquakes'
// hypocentres. Screen-space quads, added on top, tested against the
// planet's depth.

import package::engine::math::{sat, TAU};
import package::engine::view::eng;

struct Pt {
    // Position (Earth radii), and its parameter (seconds or arc length).
    p: vec4<f32>,
    // The line it belongs to, its set, unused.
    q: vec4<f32>,
};

struct Set {
    colour: vec4<f32>,
    // Shown from, up to, the head's glow length, the tail's fade length.
    reveal: vec4<f32>,
    // Width (pixels at 1080), alpha, pulse speed, pulse spacing.
    style: vec4<f32>,
};

struct Lines {
    sets: array<Set, 8>,
};

@group(1) @binding(0) var<storage, read> pts: array<Pt>;
@group(1) @binding(1) var<uniform> L: Lines;

struct LOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) s: f32,
    @location(1) side: f32,
    @location(2) @interpolate(flat) which: u32,
};

fn degenerate() -> LOut {
    var o: LOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.s = 0.0;
    o.side = 0.0;
    o.which = 0u;
    return o;
}

@vertex
fn vs_line(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> LOut {
    let n = arrayLength(&pts);
    if (ii + 1u >= n) { return degenerate(); }
    let a = pts[ii];
    let b = pts[ii + 1u];
    if (a.q.x != b.q.x) { return degenerate(); }
    let set_i = u32(a.q.y) & 7u;
    let st = L.sets[set_i];
    if (st.style.y <= 0.0 || min(a.p.w, b.p.w) > st.reveal.y || max(a.p.w, b.p.w) < st.reveal.x) { return degenerate(); }
    let ca = eng.view_proj * vec4<f32>(a.p.xyz, 1.0);
    let cb = eng.view_proj * vec4<f32>(b.p.xyz, 1.0);
    if (ca.w <= 1e-4 || cb.w <= 1e-4) { return degenerate(); }
    let vp = eng.viewport.xy;
    let sa = ca.xy / ca.w * vp * 0.5;
    let sb = cb.xy / cb.w * vp * 0.5;
    let d = normalize(sb - sa + vec2<f32>(1e-6, 0.0));
    let nrm = vec2<f32>(-d.y, d.x);
    let corner = array<vec2<f32>, 6>(vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corner[vi % 6u];
    let w = st.style.x * vp.y / 1080.0 * 0.5;
    let clip = mix(ca, cb, c.x);
    var o: LOut;
    o.pos = clip + vec4<f32>(nrm * c.y * w / vp * 2.0 * clip.w, 0.0, 0.0);
    o.s = mix(a.p.w, b.p.w, c.x);
    o.side = c.y;
    o.which = set_i;
    return o;
}

@fragment
fn fs_line(in: LOut) -> @location(0) vec4<f32> {
    let st = L.sets[in.which];
    if (in.s > st.reveal.y || in.s < st.reveal.x) { discard; }
    let edge = exp(-in.side * in.side * 3.0);
    let behind = st.reveal.y - in.s;
    var k = st.style.y * edge;
    if (st.reveal.z > 0.0) { k = k * (1.0 + 3.0 * exp(-behind / st.reveal.z)); }
    if (st.reveal.w > 0.0) { k = k * (0.15 + 0.85 * exp(-behind / st.reveal.w)); }
    if (st.style.w > 0.0) {
        let ph = fract((in.s - eng.clock.x * st.style.z) / st.style.w);
        k = k * (0.35 + 2.2 * pow(sat(1.0 - abs(ph * 2.0 - 1.0) * 1.6), 6.0));
    }
    return vec4<f32>(st.colour.rgb * k, 0.0);
}
