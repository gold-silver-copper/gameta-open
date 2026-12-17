// Moving points through the shared projection, one instance each:
// aircraft, ships, satellites, quakes, fires. Each is flown on along its
// great circle from its report (dead reckoning, capped), drawn as a shape
// turned to its heading on screen, with a fading tail behind it, its own
// colour and size, a ring when selected. And pulses: rings spreading from
// a point.

import package::engine::math::{PI, sat};
import package::engine::view::eng;
import package::engine::geo::{DEG, EARTH_M, GEO, GeoP, geo_at, geo_deg, geo_facing, geo_lift, geo_limb, geo_point, geo_px, geo_travel};

struct Points {
    // Fade, lift, the tail's seconds, size scale.
    look: vec4<f32>,
    // Seconds a report is flown on at most, unused, unused, unused.
    reckon: vec4<f32>,
};

@group(2) @binding(0) var<uniform> P: Points;

struct VIn {
    // Latitude, longitude (degrees), altitude (m), heading (degrees).
    @location(0) a: vec4<f32>,
    // Speed (m/s), report time (s, the app's clock), size (px at 1080
    // rows), flags: shape in bits 0..7, selected 8, hidden 9, no tail 10.
    @location(1) b: vec4<f32>,
    @location(2) colour: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    // The quad in the shape's frame: along the heading, across (in sizes).
    @location(0) q: vec2<f32>,
    @location(1) colour: vec4<f32>,
    // Shape, selected, tail length (in sizes), unused.
    @location(2) @interpolate(flat) kind: vec4<f32>,
};

fn hidden() -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.q = vec2<f32>(0.0);
    o.colour = vec4<f32>(0.0);
    o.kind = vec4<f32>(0.0);
    return o;
}

fn px_of(c: vec4<f32>) -> vec2<f32> {
    return c.xy / c.w * 0.5 * eng.viewport.xy;
}

// Where a report is at time `t`: flown on along its heading.
fn reckon(v: VIn, t: f32) -> vec3<f32> {
    let g = geo_deg(v.a.x, v.a.y);
    let dt = clamp(t - v.b.y, -P.reckon.x, P.reckon.x);
    return geo_travel(g, v.a.w * DEG, v.b.x * dt / EARTH_M);
}

@vertex
fn vs_points(@builtin(vertex_index) vi: u32, v: VIn) -> VOut {
    var cu = array<f32, 6>(-1.0, 1.0, -1.0, -1.0, 1.0, 1.0);
    var cs = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    let flags = u32(v.b.w);
    if ((flags & 512u) != 0u || P.look.x <= 0.0) { return hidden(); }
    let t = GEO.time.x;
    let g = reckon(v, t);
    let p = geo_point(g, v.a.z);
    if (p.valid < 0.0 || !geo_facing(p)) { return hidden(); }
    let lift = geo_lift(P.look.y);
    let c = eng.view_proj * vec4<f32>(p.pos + p.up * lift, 1.0);
    if (c.w <= 0.0) { return hidden(); }
    let here = px_of(c);
    // The heading on screen: towards a point a little ahead.
    let ahead = geo_at(geo_travel(g, v.a.w * DEG, 2e-4), v.a.z, g);
    let ca = eng.view_proj * vec4<f32>(ahead.pos + ahead.up * lift, 1.0);
    var ax = vec2<f32>(0.0, 1.0);
    if (ca.w > 0.0 && ahead.valid >= 0.0) {
        let d = px_of(ca) - here;
        if (length(d) > 1e-4) { ax = normalize(d); }
    }
    let selected = (flags & 256u) != 0u;
    let size = geo_px(v.b.z * P.look.w) * select(1.0, 1.4, selected);
    // The tail: where it was `look.z` seconds ago, on screen, in sizes.
    var tail = 0.0;
    if ((flags & 1024u) == 0u && P.look.z > 0.0 && v.b.x > 0.5) {
        // Anchored on the point: a tail across a cut is not drawn.
        let back = geo_at(reckon(v, t - P.look.z), v.a.z, g);
        let cb = eng.view_proj * vec4<f32>(back.pos + back.up * lift, 1.0);
        if (cb.w > 0.0 && back.valid >= 0.0) {
            tail = min(length(px_of(cb) - here) / max(size, 0.5), 40.0);
        }
    }
    let perp = vec2<f32>(ax.y, -ax.x);
    // The quad: the shape's square, stretched back over the tail.
    let qa = select(cu[vi % 6u], cu[vi % 6u] * (1.0 + tail * 0.5) - tail * 0.5, cu[vi % 6u] < 0.0);
    let qs = cs[vi % 6u];
    let ring = select(1.0, 1.6, selected);
    let at = here + (ax * qa + perp * qs) * size * ring;
    var o: VOut;
    o.pos = vec4<f32>(at / (0.5 * eng.viewport.xy) * c.w, c.z, c.w);
    o.q = vec2<f32>(qa, qs) * ring;
    o.colour = vec4<f32>(v.colour.rgb, v.colour.a * P.look.x * mix(1.0, geo_limb(p), GEO.proj.w));
    o.kind = vec4<f32>(f32(flags & 255u), select(0.0, 1.0, selected), tail, 0.0);
    return o;
}

// The shape's coverage at q (in sizes): 0 dot, 1 aircraft, 2 ring, 3
// diamond, 4 square.
fn shape(kind: i32, q: vec2<f32>) -> f32 {
    let aa = 0.12;
    switch (kind) {
        case 1: {
            // An aircraft seen from above: fuselage, wings, tail plane.
            let body = max(abs(q.y) - 0.13, abs(q.x) - 0.95);
            let wx = q.x + 0.05 + abs(q.y) * 0.45;
            let wing = max(abs(wx) - 0.16, abs(q.y) - 0.95);
            let tx = q.x + 0.78 + abs(q.y) * 0.3;
            let tailp = max(abs(tx) - 0.1, abs(q.y) - 0.38);
            let d = min(body, min(wing, tailp));
            return 1.0 - smoothstep(-aa, aa, d);
        }
        case 2: {
            let r = length(q);
            return 1.0 - smoothstep(0.0, aa * 1.5, abs(r - 0.75) - 0.12);
        }
        case 3: {
            return 1.0 - smoothstep(-aa, aa, abs(q.x) + abs(q.y) - 0.9);
        }
        case 4: {
            return 1.0 - smoothstep(-aa, aa, max(abs(q.x), abs(q.y)) - 0.7);
        }
        default: {
            let r = length(q);
            return 1.0 - smoothstep(0.55, 0.75, r);
        }
    }
}

@fragment
fn fs_points(in: VOut) -> @location(0) vec4<f32> {
    var a = 0.0;
    if (in.q.x >= -1.0 || in.kind.z <= 0.0) {
        a = shape(i32(in.kind.x + 0.5), in.q);
    }
    // The tail: a thin line behind, fading.
    if (in.kind.z > 0.0 && in.q.x < 0.0) {
        let back = -in.q.x / max(in.kind.z, 1e-3);
        let line = (1.0 - smoothstep(0.08, 0.2, abs(in.q.y))) * (1.0 - sat(back)) * 0.6;
        a = max(a, line);
    }
    // Selected: a ring round it.
    if (in.kind.y > 0.5) {
        let r = length(in.q);
        a = max(a, (1.0 - smoothstep(0.0, 0.15, abs(r - 1.45) - 0.06)));
    }
    a = a * in.colour.a;
    if (a <= 0.003) { discard; }
    return vec4<f32>(in.colour.rgb * a, a);
}

// ---------------------------------------------------------------- pulses

struct PIn {
    // Latitude, longitude, start time (s), period (s).
    @location(0) a: vec4<f32>,
    // Radius at the end (km), rings, unused, unused.
    @location(1) b: vec4<f32>,
    @location(2) colour: vec4<f32>,
};

struct POut {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) @interpolate(flat) age: vec2<f32>,
};

@vertex
fn vs_pulses(@builtin(vertex_index) vi: u32, v: PIn) -> POut {
    var cu = array<f32, 6>(-1.0, 1.0, -1.0, -1.0, 1.0, 1.0);
    var cs = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    var o: POut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.q = vec2<f32>(0.0);
    o.colour = vec4<f32>(0.0);
    o.age = vec2<f32>(0.0);
    let t = GEO.time.x - v.a.z;
    if (t < 0.0 || P.look.x <= 0.0) { return o; }
    let g = geo_deg(v.a.x, v.a.y);
    let p = geo_point(g, 0.0);
    if (p.valid < 0.0 || !geo_facing(p)) { return o; }
    let lift = geo_lift(P.look.y);
    let c = eng.view_proj * vec4<f32>(p.pos + p.up * lift, 1.0);
    if (c.w <= 0.0) { return o; }
    // The radius on screen: to a point that far north.
    let edge = geo_at(geo_travel(g, 0.0, v.b.x * 1000.0 / EARTH_M), 0.0, g);
    let ce = eng.view_proj * vec4<f32>(edge.pos + edge.up * lift, 1.0);
    let here = px_of(c);
    var r = geo_px(20.0);
    if (ce.w > 0.0 && edge.valid >= 0.0) { r = max(length(px_of(ce) - here), 2.0); }
    let q = vec2<f32>(cu[vi % 6u], cs[vi % 6u]);
    o.pos = vec4<f32>((here + q * r) / (0.5 * eng.viewport.xy) * c.w, c.z, c.w);
    o.q = q;
    o.colour = vec4<f32>(v.colour.rgb, v.colour.a * P.look.x);
    o.age = vec2<f32>(fract(t / max(v.a.w, 1e-3)), max(v.b.y, 1.0));
    return o;
}

@fragment
fn fs_pulses(in: POut) -> @location(0) vec4<f32> {
    let r = length(in.q);
    let w = fwidth(r) * 1.5 + 0.02;
    if (r > 1.0) { discard; }
    var a = 0.0;
    // A ring count from vertex data, bounded: the loop must end.
    let n = min(in.age.y, 8.0);
    for (var i = 0.0; i < n; i = i + 1.0) {
        let k = fract(in.age.x + i / n);
        a = a + (1.0 - smoothstep(0.0, w, abs(r - k))) * (1.0 - k);
    }
    a = sat(a + exp(-r * r * 200.0)) * in.colour.a;
    if (a <= 0.003) { discard; }
    return vec4<f32>(in.colour.rgb * a, a);
}
