// An airport close up: its pavement, paint and buildings (metres east,
// up, north of its centre, placed relative to the eye from f64 on the
// CPU), lit by the Sun and hazed; and its lights as camera-facing HDR
// sprites, depth-tested, brighter as night falls. Everything is drawn a
// little nearer the eye than it is (pulled towards it by a fraction of its
// distance: the picture stays, the depth wins over the terrain), each kind
// of surface over the one below.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::geo::{GEO, EARTH_M};
import package::engine::atmos::atmos_haze;

struct Air {
    // Metres (east, up, north) to world units, columns.
    m: mat4x4<f32>,
    // The centre relative to the eye (world units); opacity.
    at: vec4<f32>,
    // The Sun (world), exposure.
    sun: vec4<f32>,
    // The zenith there (world), the eye's height (m).
    up: vec4<f32>,
    // The lights' gain (0 by day), night (0..1), the focal length (px),
    // unused.
    look: vec4<f32>,
    // The frame's pixels, unused x2.
    screen: vec4<f32>,
};

@group(2) @binding(0) var<uniform> A: Air;

// How far towards the eye a point `dist_m` away is drawn, as a share of
// its distance: more further out, where the terrain's heights are coarser
// (a plane on the runway close by still shows over it), and at least a
// few metres close by. Kinds: 0 a
// building, 1 apron, 2 taxiway, 3 runway, 4 paint, 5 glass; each over the
// one before.
fn pull(kind: f32, dist_m: f32) -> f32 {
    let k = select(kind, 0.0, kind > 4.5);
    // At least 3 m close by (a third of the way at most).
    let m = max((0.008 + 0.05 * smoothstep(150.0, 3000.0, dist_m)) * dist_m, min(3.0, 0.3 * dist_m));
    return 1.0 - (m / max(dist_m, 1e-3) + 0.0006 * k);
}

struct GIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec3<f32>,
    @location(3) kind: f32,
};

struct GOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec3<f32>,
    @location(2) rel: vec3<f32>,
    @location(3) pos: vec3<f32>,
    @location(4) mn: vec3<f32>,
    @location(5) @interpolate(flat) kind: f32,
};

@vertex
fn vs_ground(v: GIn) -> GOut {
    let rel = A.at.xyz + (A.m * vec4<f32>(v.pos, 0.0)).xyz;
    var o: GOut;
    o.clip = GEO.rel_vp * vec4<f32>(rel * pull(v.kind, length(rel) * EARTH_M), 1.0);
    o.normal = normalize((A.m * vec4<f32>(v.normal, 0.0)).xyz);
    o.colour = v.colour;
    o.rel = rel;
    o.pos = v.pos;
    o.mn = v.normal;
    o.kind = v.kind;
    return o;
}

@fragment
fn fs_ground(in: GOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    if (!front) { n = -n; }
    let sun = A.sun.xyz;
    let s = dot(sun, A.up.xyz);
    let day = smoothstep(-0.12, 0.08, s);
    let direct = max(dot(n, sun), 0.0) * smoothstep(-0.03, 0.06, s);
    let sky = (0.35 + 0.15 * dot(n, A.up.xyz)) * day + 0.03;
    var colour = in.colour;
    // Pavement: slabs and patches, rubber where wheels land; their mean
    // where they are under a pixel.
    let flat = step(0.5, in.kind) * step(in.kind, 3.5);
    let px = max(fwidth(in.pos.x) + fwidth(in.pos.z), 1e-4);
    let fine = sat(1.5 - px);
    let slab = hash21(floor(in.pos.xz / 7.5));
    let blotch = hash21(floor(in.pos.xz / 40.0) + 3.1);
    colour = colour * (1.0 + flat * ((slab - 0.5) * 0.12 * fine + (blotch - 0.5) * 0.18));
    let v = normalize(-in.rel);
    let spec = pow(max(dot(reflect(-sun, n), v), 0.0), 16.0) * 0.12 * direct * step(in.kind, 4.5);
    let glass = step(4.5, in.kind);
    var lit = (colour * (direct * 1.1 + sky) + spec * (1.0 + glass * 4.0)) * A.sun.w;
    // At night: floodlit aprons (sodium), lit windows in the walls.
    let night = A.look.y;
    lit = lit + in.colour * vec3<f32>(1.0, 0.7, 0.42) * 0.22 * night * step(0.5, in.kind) * step(in.kind, 1.5);
    let wall = step(abs(in.mn.y), 0.5) * (step(in.kind, 0.5) + glass);
    let t = normalize(vec2<f32>(-in.mn.z, in.mn.x) + vec2<f32>(1e-6, 0.0));
    let w = vec2<f32>(dot(in.pos.xz, t) / 3.0, in.pos.y / 4.0);
    let cell = floor(w);
    let f = fract(w);
    let wpx = max(fwidth(w), vec2<f32>(1e-4));
    let edge = clamp((min(f, 1.0 - f) - vec2<f32>(0.12, 0.2)) / wpx + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let share = mix(0.75, 0.25, glass);
    let on = step(share, hash21(cell + floor(in.pos.xz * 0.01) * 17.0));
    let pane = mix(edge.x * edge.y * on, (1.0 - share) * 0.45, sat(wpx.y - 1.0));
    let tone = mix(vec3<f32>(1.0, 0.78, 0.5), vec3<f32>(0.85, 0.92, 1.0), hash21(cell.yx + 3.7));
    lit = lit + tone * pane * 1.2 * wall * night;
    let dist = length(in.rel) * EARTH_M;
    let col = atmos_haze(lit, dist, normalize(in.rel), A.up.xyz, sun, A.up.w);
    let a = A.at.w;
    return vec4<f32>(col * a, a);
}

struct LIn {
    @builtin(vertex_index) vi: u32,
    // Metres, size (m).
    @location(0) p: vec4<f32>,
    // Colour (HDR), kind (0 steady, 1 strobe, 2 PAPI).
    @location(1) c: vec4<f32>,
    // The way it shines (zero: all round), phase.
    @location(2) d: vec4<f32>,
};

struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

@vertex
fn vs_light(l: LIn) -> LOut {
    var o: LOut;
    let rel = A.at.xyz + (A.m * vec4<f32>(l.p.xyz, 0.0)).xyz;
    let dist = max(length(rel) * EARTH_M, 1.0);
    let to_eye = -normalize(rel);
    var k = A.look.x * A.at.w;
    if (dot(l.d.xyz, l.d.xyz) > 0.25) {
        let d = normalize((A.m * vec4<f32>(l.d.xyz, 0.0)).xyz);
        k = k * smoothstep(-0.3, 0.4, dot(d, to_eye));
    }
    var colour = l.c.rgb;
    if (l.c.w > 0.5 && l.c.w < 1.5) {
        // A strobe: twice a second, each its turn in the line.
        let t = fract(GEO.time.x * 2.0 - l.d.w);
        colour = colour * smoothstep(0.08, 0.0, t);
    } else if (l.c.w > 1.5) {
        // A PAPI unit: white above its angle, red below.
        let angle = degrees(asin(clamp(dot(to_eye, A.up.xyz), -1.0, 1.0)));
        colour = mix(vec3<f32>(6.0, 0.25, 0.15), vec3<f32>(6.0, 5.6, 4.8), smoothstep(-0.04, 0.04, angle - l.d.w));
    }
    // A pixel and a half at least; dimmer as it shrinks past that.
    let world_px = l.p.w * A.look.z / dist;
    let r = max(world_px, 1.2);
    let gain = clamp(world_px / 1.2, 0.25, 1.0);
    let corner = vec2<f32>(f32((l.vi + 1u) % 6u / 3u) * 2.0 - 1.0, f32(((l.vi + 5u) % 6u) / 3u) * 2.0 - 1.0);
    var clip = GEO.rel_vp * vec4<f32>(rel * (pull(6.0, dist) - 0.004), 1.0);
    clip = vec4<f32>(clip.xy + corner * r * 2.5 * 2.0 / A.screen.xy * clip.w, clip.zw);
    o.clip = select(vec4<f32>(0.0, 0.0, -1.0, 1.0), clip, clip.w > 0.0 && k > 1e-4);
    o.uv = corner * 2.5;
    o.colour = colour * k * gain;
    return o;
}

@fragment
fn fs_light(in: LOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    let f = max(exp(-r2 * 2.0) + 0.04 * exp(-r2 * 0.5) - 0.04 * exp(-3.125), 0.0);
    return vec4<f32>(in.colour * f, 0.0);
}
