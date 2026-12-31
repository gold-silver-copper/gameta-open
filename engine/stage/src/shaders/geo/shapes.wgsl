// Polygons through the shared projection: filled areas on the surface,
// and translucent volumes between a floor and a ceiling (lit walls,
// brighter along their top and bottom edges and seen edge-on, faint caps).

import package::engine::math::sat;
import package::engine::view::eng;
import package::engine::geo::{GEO, EARTH_M, geo_at, geo_deg, geo_lift, geo_limb};
import package::engine::atmos::atmos_march;

struct Shapes {
    // Fade, lift, the local camera's weight, the eye's height (m).
    look: vec4<f32>,
    // The Sun (geographic).
    sun: vec4<f32>,
    // The Sun in the view's world.
    sun_w: vec4<f32>,
};

@group(2) @binding(0) var<uniform> S: Shapes;

struct VIn {
    // Lat, lon (degrees), altitude (m), shade.
    @location(0) a: vec4<f32>,
    // The triangle's anchor (lat, lon).
    @location(1) anchor: vec4<f32>,
    @location(2) colour: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) colour: vec4<f32>,
    // Shade, facing (0 at the limb), lit.
    @location(1) q: vec3<f32>,
    @location(2) world: vec3<f32>,
};

@vertex
fn vs_shapes(v: VIn) -> VOut {
    var o: VOut;
    let g = geo_deg(v.a.x, v.a.y);
    let p = geo_at(g, v.a.z, geo_deg(v.anchor.x, v.anchor.y));
    if (p.valid < 0.0 || S.look.x <= 0.0) {
        o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        o.colour = vec4<f32>(0.0);
        o.q = vec3<f32>(0.0);
        o.world = vec3<f32>(0.0);
        return o;
    }
    let pos = p.pos + p.up * geo_lift(S.look.y);
    o.pos = eng.view_proj * vec4<f32>(pos, 1.0);
    o.colour = v.colour;
    o.q = vec3<f32>(v.a.w, geo_limb(p), smoothstep(-0.15, 0.2, dot(g, S.sun.xyz)));
    o.world = pos;
    return o;
}

@fragment
fn fs_areas(in: VOut) -> @location(0) vec4<f32> {
    // The globe hides what is on its far side (close up the ground is not
    // the sphere, and an area lies over it).
    let shows = mix(1.0, in.q.y, GEO.proj.w * (1.0 - S.look.z));
    let a = in.colour.a * S.look.x * mix(1.0, 0.7, S.look.z) * shows;
    if (a <= 0.002) { discard; }
    let h = hazed(in.colour.rgb, a, in.world);
    return vec4<f32>(h.rgb * h.a, h.a);
}

@fragment
fn fs_volumes(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // The wall's normal from the screen-space slope of its position: seen
    // edge-on it is denser, as a shell of glass is.
    let n = normalize(cross(dpdx(in.world), dpdy(in.world)));
    let v = normalize(eng.eye.xyz - in.world);
    let edge_on = 1.0 - abs(dot(n, v));
    var a = in.colour.a;
    var glow = 0.0;
    if (in.q.x <= 1.0) {
        // The wall's top and bottom edges as lines (in pixels).
        let w = fwidth(in.q.x);
        let line = max(1.0 - smoothstep(w, w * 2.5, in.q.x), 1.0 - smoothstep(w, w * 2.5, 1.0 - in.q.x));
        glow = line;
        a = a * (0.55 + 0.9 * edge_on * edge_on) + line * 0.6;
    } else {
        a = a * 0.35;
    }
    // Faint at night, their edges still drawn.
    let lit = 0.3 + 0.7 * in.q.z;
    a = sat(a * mix(lit, 1.0, glow)) * S.look.x;
    if (a <= 0.002) { discard; }
    var c = in.colour.rgb * (0.5 + 0.5 * in.q.z) + vec3<f32>(glow * 0.4 * lit);
    let h = hazed(c, a, in.world);
    return vec4<f32>(h.rgb * h.a, h.a);
}

// Close to a local camera the air between dims a shape far away (what
// shows behind it is already hazed): its colour and alpha.
fn hazed(c: vec3<f32>, a: f32, world: vec3<f32>) -> vec4<f32> {
    if (S.look.z <= 0.0) { return vec4<f32>(c, a); }
    let rel = world - eng.eye.xyz;
    let dist = length(rel) * EARTH_M;
    let o = normalize(eng.eye.xyz) * (EARTH_M + max(S.look.w, 0.5));
    let r = atmos_march(o, rel / max(length(rel), 1e-9), dist, S.sun_w.xyz, 6u);
    let t = dot(r.through, vec3<f32>(0.3, 0.5, 0.2));
    let k = S.look.z;
    return vec4<f32>(c, a * mix(1.0, t * t, k));
}
