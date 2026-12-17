// Polylines on the Earth (routes, cables, rivers, coastlines, borders,
// tracks): each segment a screen-space quad between its ends projected
// through the shared projection, both on its start's side of any cut (a
// segment across a seam is dropped), antialiased, dashed and flowing if
// asked.

import package::engine::math::sat;
import package::engine::view::eng;
import package::engine::geo::{GEO, geo_at, geo_deg, geo_lift, geo_limb, geo_px};

struct Lines {
    // Fade, lift, width scale, unused.
    look: vec4<f32>,
};

@group(2) @binding(0) var<uniform> L: Lines;

struct VIn {
    // Start: lat, lon (degrees), altitude (m), width (px at 1080 rows).
    @location(0) a: vec4<f32>,
    // End: lat, lon, altitude, unused.
    @location(1) b: vec4<f32>,
    // Linear colour and alpha.
    @location(2) colour: vec4<f32>,
    // Distance along the line at the start and end (km), dash period (km,
    // 0 solid), flow (km a second).
    @location(3) dash: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) colour: vec4<f32>,
    // Across (px), half width (px), km along, unused.
    @location(1) q: vec4<f32>,
    @location(2) @interpolate(flat) dash: vec2<f32>,
};

fn hidden() -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.colour = vec4<f32>(0.0);
    o.q = vec4<f32>(0.0);
    o.dash = vec2<f32>(0.0);
    return o;
}

fn px_of(c: vec4<f32>) -> vec2<f32> {
    return c.xy / c.w * 0.5 * eng.viewport.xy;
}

@vertex
fn vs_lines(@builtin(vertex_index) vi: u32, v: VIn) -> VOut {
    var cu = array<f32, 6>(0.0, 1.0, 0.0, 0.0, 1.0, 1.0);
    var cs = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    let u = cu[vi % 6u];
    let s = cs[vi % 6u];
    let ga = geo_deg(v.a.x, v.a.y);
    let gb = geo_deg(v.b.x, v.b.y);
    let pa = geo_at(ga, v.a.z, ga);
    let pb = geo_at(gb, v.b.z, ga);
    if (min(pa.valid, pb.valid) < 0.0 || L.look.x <= 0.0) { return hidden(); }
    let lift = geo_lift(L.look.y);
    let ca = eng.view_proj * vec4<f32>(pa.pos + pa.up * lift, 1.0);
    let cb = eng.view_proj * vec4<f32>(pb.pos + pb.up * lift, 1.0);
    if (ca.w <= 0.0 || cb.w <= 0.0) { return hidden(); }
    let a = px_of(ca);
    let b = px_of(cb);
    let seg = b - a;
    let len = length(seg);
    var ax = vec2<f32>(1.0, 0.0);
    if (len > 1e-3) { ax = seg / len; }
    let perp = vec2<f32>(-ax.y, ax.x);
    let w = max(geo_px(v.a.w * L.look.z), 0.5) + 1.0;
    var c = ca;
    var p = a;
    if (u > 0.5) { c = cb; p = b; }
    let ext = select(-0.5, 0.5, u > 0.5) * w;
    let at = p + ax * ext + perp * s * w;
    var o: VOut;
    o.pos = vec4<f32>(at / (0.5 * eng.viewport.xy) * c.w, c.z, c.w);
    let limb = min(geo_limb(pa), geo_limb(pb));
    o.colour = vec4<f32>(v.colour.rgb, v.colour.a * mix(limb, 1.0, 1.0 - GEO.proj.w) * L.look.x);
    o.q = vec4<f32>(s * w, w, mix(v.dash.x, v.dash.y, u), 0.0);
    o.dash = v.dash.zw;
    return o;
}

@fragment
fn fs_lines(in: VOut) -> @location(0) vec4<f32> {
    let edge = 1.0 - smoothstep(in.q.y - 1.5, in.q.y - 0.5, abs(in.q.x));
    var a = in.colour.a * edge;
    if (in.dash.x > 0.0) {
        let k = fract((in.q.z - in.dash.y * GEO.time.x) / in.dash.x);
        a = a * smoothstep(0.0, 0.08, k) * (1.0 - smoothstep(0.5, 0.58, k));
    }
    if (a <= 0.002) { discard; }
    return vec4<f32>(in.colour.rgb * a, a);
}
