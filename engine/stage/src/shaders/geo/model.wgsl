// A small 3D model at a place on the Earth (the chased aircraft): its
// vertices in metres in the model's frame (right, up, forward), turned and
// placed relative to the eye (from f64 on the CPU), lit by the Sun; a
// city's walls have windows, some lit at night. An aircraft's lights are
// camera-facing glows (`vs_light`), steady, flashing or forward.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::geo::{GEO, EARTH_M};
import package::engine::atmos::atmos_haze;

struct Model {
    // Model metres to world units (turned and scaled), columns.
    m: mat4x4<f32>,
    // Where the model is, relative to the eye (world units); opacity.
    at: vec4<f32>,
    // The Sun (world), exposure.
    sun: vec4<f32>,
    // The zenith there (world), the eye's height (m).
    up: vec4<f32>,
    // Lit windows' gain (0: none), the clock (s, wraps every 120), landing
    // lights on (1), the lights' gain.
    look: vec4<f32>,
    // The screen's right and up (world); pixels per unit a unit away, the
    // smallest glow (px).
    cam_r: vec4<f32>,
    cam_u: vec4<f32>,
};

@group(2) @binding(0) var<uniform> M: Model;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec3<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec3<f32>,
    @location(2) rel: vec3<f32>,
    // In the model's metres, and its normal there.
    @location(3) pos: vec3<f32>,
    @location(4) mn: vec3<f32>,
};

@vertex
fn vs_model(v: VIn) -> VOut {
    let rel = M.at.xyz + (M.m * vec4<f32>(v.pos, 0.0)).xyz;
    var o: VOut;
    o.clip = GEO.rel_vp * vec4<f32>(rel, 1.0);
    o.normal = (M.m * vec4<f32>(v.normal, 0.0)).xyz;
    o.colour = v.colour;
    o.rel = rel;
    o.pos = v.pos;
    o.mn = v.normal;
    return o;
}

@fragment
fn fs_model(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    if (!front) { n = -n; }
    let sun = M.sun.xyz;
    let s = dot(sun, M.up.xyz);
    let day = smoothstep(-0.12, 0.08, s);
    let direct = max(dot(n, sun), 0.0) * smoothstep(-0.03, 0.06, s);
    let sky = (0.35 + 0.15 * dot(n, M.up.xyz)) * day + 0.04;
    // A glint off the skin.
    let v = normalize(-in.rel);
    let spec = pow(max(dot(reflect(-sun, n), v), 0.0), 24.0) * 0.4 * direct;
    var lit = (in.colour * (direct * 1.2 + sky) + spec) * M.sun.w;
    // Windows on a wall: a storey every 3.6 m, a bay every 3 m; at night
    // about a quarter of them lit, warm or cool, each its own. (Worked out
    // everywhere, outside any branch, so the screen derivatives hold.)
    let wall = step(abs(in.mn.y), 0.5) * M.look.x;
    let t = normalize(vec2<f32>(-in.mn.z, in.mn.x) + vec2<f32>(1e-6, 0.0));
    let w = vec2<f32>(dot(in.pos.xz, t) / 3.0, in.pos.y / 3.6);
    let cell = floor(w);
    let f = fract(w);
    // Soft-edged panes, blurred into an even glow where a storey is
    // under a pixel.
    let px = max(fwidth(w), vec2<f32>(1e-4));
    let edge = clamp((min(f, 1.0 - f) - vec2<f32>(0.18, 0.25)) / px + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let on = step(0.72, hash21(cell + floor(in.pos.xz * 0.01) * 17.0));
    let pane = mix(edge.x * edge.y * on, 0.28 * 0.32, sat(px.y - 1.0));
    let tone = mix(vec3<f32>(1.0, 0.72, 0.4), vec3<f32>(0.8, 0.88, 1.0), hash21(cell.yx + 3.7));
    lit = lit + tone * pane * 1.1 * wall * (1.0 - day);
    let dist = length(in.rel) * EARTH_M;
    let col = atmos_haze(lit, dist, normalize(in.rel), M.up.xyz, sun, M.up.w);
    let a = M.at.w;
    return vec4<f32>(col * a, a);
}

// ---------------------------------------------------------------- lights

struct LIn {
    // Model metres, size (m).
    @location(0) pos: vec4<f32>,
    // Colour (linear, at night), how it shines: 0 steady, 1 strobe, 2
    // beacon, 3 landing.
    @location(1) colour: vec4<f32>,
    // Phase (s), unused x3.
    @location(2) phase: vec4<f32>,
};

struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

// How much of a flash cycle `glow` is lit at `t` seconds.
fn flash(glow: f32, t: f32) -> f32 {
    if (glow < 0.5) { return 1.0; }
    if (glow < 1.5) {
        // A double flash every 1.2 s.
        let c = fract(t / 1.2);
        return step(c, 0.05) + step(0.14, c) * step(c, 0.19);
    }
    if (glow < 2.5) {
        // A beacon: a red flash once a second, rising and falling.
        let c = fract(t);
        return smoothstep(0.0, 0.04, c) * (1.0 - smoothstep(0.1, 0.22, c));
    }
    return M.look.z;
}

@vertex
fn vs_light(l: LIn, @builtin(vertex_index) vi: u32) -> LOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let uv = corners[vi % 6u];
    let per_m = length(M.m[0].xyz);
    var rel = M.at.xyz + (M.m * vec4<f32>(l.pos.xyz, 0.0)).xyz;
    let dist = max(length(rel), 1e-12);
    let to_eye = -rel / dist;
    // Its glow: its own size, at least a few pixels across; landing lights
    // shine forward, brightest seen from ahead.
    let r = max(l.pos.w * per_m, M.cam_u.w * dist / M.cam_r.w);
    var k = flash(l.colour.w, M.look.y + l.phase.x);
    if (l.colour.w > 2.5) {
        let fwd = normalize((M.m * vec4<f32>(0.0, 0.0, 1.0, 0.0)).xyz);
        k = k * (0.06 + pow(max(dot(fwd, to_eye), 0.0), 6.0));
    }
    // Night: full strength; by day much weaker.
    let s = dot(M.sun.xyz, M.up.xyz);
    let day = smoothstep(-0.12, 0.08, s);
    k = k * mix(1.0, 0.12, day) * M.look.w * M.at.w;
    // Drawn a little towards the eye so the skin it sits on doesn't cut
    // it.
    rel = rel + to_eye * min(r, l.pos.w * per_m * 4.0);
    let p = rel + (M.cam_r.xyz * uv.x + M.cam_u.xyz * uv.y) * r;
    // Through the air: what of it reaches the eye (the haze is a mix).
    let dm = dist * EARTH_M;
    let d = -to_eye;
    let seen = atmos_haze(l.colour.xyz, dm, d, M.up.xyz, M.sun.xyz, M.up.w)
        - atmos_haze(vec3<f32>(0.0), dm, d, M.up.xyz, M.sun.xyz, M.up.w);
    var o: LOut;
    o.clip = GEO.rel_vp * vec4<f32>(p, 1.0);
    o.uv = uv;
    o.colour = max(seen, vec3<f32>(0.0)) * k;
    return o;
}

@fragment
fn fs_light(in: LOut) -> @location(0) vec4<f32> {
    let d2 = dot(in.uv, in.uv);
    // A hot core and a soft halo.
    let g = exp(-d2 * 14.0) + 0.12 * exp(-d2 * 3.5) * (1.0 - d2);
    return vec4<f32>(in.colour * max(g, 0.0), 0.0);
}
