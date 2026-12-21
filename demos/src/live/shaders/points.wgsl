// Everything that is a point on the planet, one instance each: the
// aircraft (flown on along their great circles from their last report,
// with a trail when time runs fast), the fires, the earthquakes (a ring
// that spreads when one strikes in the replay), the ISS's track and the
// ISS itself. Drawn additively over the globe, hidden behind it.
//
// Instance a: latitude, longitude, altitude (m), kind; b: track (degrees),
// speed (m/s), report time (s from the origin), value (magnitude, FRP,
// minutes from now) or, for an aircraft, when it was first reported. An
// aircraft's c and d are its report before this one (latitude, longitude,
// altitude, when it stopped reporting; track, speed, report time, when the
// easing from it to this one starts); a quake's d.w is when it was first
// seen live.

import package::engine::math::{PI, sat};
import package::engine::view::eng;
import package::engine::hash::hash11;

struct Points {
    // Time (s from the epoch), trail (s), dot size (px), altitude scale.
    time: vec4<f32>,
    // Aircraft (share revealed), fires, quakes, the ISS's track.
    show: vec4<f32>,
    // Replay rate (sim s per demo s), replay (1) or live ripples (2), ring
    // size, aircraft brightness.
    quake: vec4<f32>,
    // The ISS (globe space) and its brightness.
    iss: vec4<f32>,
    // A region in focus: its centre and the cosine of its radius (-2: none).
    focus: vec4<f32>,
    // The title: formed 0..1, dots, unused, jitter.
    title: vec4<f32>,
    // The title's plane: origin, and one dot's step right and up.
    t_o: vec4<f32>,
    t_x: vec4<f32>,
    t_y: vec4<f32>,
    // The title's dots, two to a vec4 (x, y in dots).
    dots: array<vec4<f32>, 32>,
};

@group(1) @binding(0) var<uniform> P: Points;

struct VIn {
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
    @location(2) c: vec4<f32>,
    @location(3) d: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    // The quad's own coordinates: pixels along and across a trail, or
    // -1..1 over a ring.
    @location(0) q: vec2<f32>,
    @location(1) colour: vec4<f32>,
    // Trail length (px), half width (px), ring radius 0..1, ring (1).
    @location(2) shape: vec4<f32>,
};

const R_M: f32 = 6371000.0;

fn latlon(lat: f32, lon: f32) -> vec3<f32> {
    let la = lat * PI / 180.0;
    let lo = lon * PI / 180.0;
    return vec3<f32>(cos(la) * sin(lo), sin(la), cos(la) * cos(lo));
}

fn east_of(n: vec3<f32>) -> vec3<f32> {
    return normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n) + vec3<f32>(1e-6, 0.0, 0.0));
}

// An aircraft's report (lat, lon, alt; track, speed, time) flown on to
// time `t` along its great circle (dead reckoning, at most two hours).
fn reckon(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    let p0 = latlon(a.x, a.y);
    let east = east_of(p0);
    let north = cross(p0, east);
    let h = b.x * PI / 180.0;
    let heading = north * cos(h) + east * sin(h);
    let d = b.y * clamp(t - b.z, -7200.0, 7200.0) / R_M;
    let p = p0 * cos(d) + heading * sin(d);
    return p * (1.0 + a.z * P.time.w / R_M);
}

const EASE: f32 = 30.0;

// An aircraft at `t`: its report flown on, eased from where the report
// before put it over the half minute after the new one came.
fn flight_at(v: VIn, t: f32) -> vec3<f32> {
    let now = reckon(v.a.xyz, v.b.xyz, t);
    let k = sat((t - v.d.w) / EASE);
    if (k >= 1.0) { return now; }
    let before = reckon(v.c.xyz, v.d.xyz, t);
    let e = k * k * (3.0 - 2.0 * k);
    return normalize(mix(before, now, e)) * mix(length(before), length(now), e);
}

fn px_of(c: vec4<f32>) -> vec2<f32> {
    return c.xy / c.w * 0.5 * eng.viewport.xy;
}

fn culled() -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.q = vec2<f32>(0.0);
    o.colour = vec4<f32>(0.0);
    o.shape = vec4<f32>(0.0);
    return o;
}

fn facing(p: vec3<f32>) -> bool {
    return dot(normalize(p), eng.eye.xyz - p) > 0.0;
}

// A trail from `tail` to `head` (globe space), `w` pixels half wide, as a
// screen-space capsule.
fn capsule(head: vec3<f32>, tail: vec3<f32>, w: f32, u: f32, s: f32, colour: vec4<f32>) -> VOut {
    let ch = eng.view_proj * vec4<f32>(head, 1.0);
    let ct = eng.view_proj * vec4<f32>(tail, 1.0);
    if (ch.w <= 0.0) { return culled(); }
    let ph = px_of(ch);
    var pt = ph;
    if (ct.w > 0.0) { pt = px_of(ct); }
    let seg = ph - pt;
    let len = length(seg);
    var ax = vec2<f32>(1.0, 0.0);
    if (len > 0.01) { ax = seg / len; }
    let perp = vec2<f32>(-ax.y, ax.x);
    let along = mix(-w, len + w, u);
    let px = pt + ax * along + perp * s * w;
    var o: VOut;
    o.pos = vec4<f32>(px / (0.5 * eng.viewport.xy) * ch.w, ch.z, ch.w);
    o.q = vec2<f32>(along, s * w);
    o.colour = colour;
    o.shape = vec4<f32>(len, w, 0.0, 0.0);
    return o;
}

fn depth_colour(km: f32) -> vec3<f32> {
    // USGS's convention: shallow red, intermediate yellow, deep blue.
    let shallow = vec3<f32>(1.0, 0.25, 0.1);
    let mid = vec3<f32>(1.0, 0.8, 0.2);
    let deep = vec3<f32>(0.35, 0.5, 1.0);
    return mix(mix(shallow, mid, sat((km - 20.0) / 80.0)), deep, sat((km - 150.0) / 250.0));
}

fn focus_gain(p: vec3<f32>) -> f32 {
    if (P.focus.w < -1.5) { return 1.0; }
    let c = dot(normalize(p), P.focus.xyz);
    return mix(0.3, 1.4, smoothstep(P.focus.w - 0.02, P.focus.w + 0.02, c));
}

@vertex
fn vs_points(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32, v: VIn) -> VOut {
    var cu = array<f32, 6>(0.0, 1.0, 0.0, 0.0, 1.0, 1.0);
    var cs = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    let u = cu[vi % 6u];
    let s = cs[vi % 6u];
    let kind = i32(v.a.w + 0.5);
    let t = P.time.x;
    let unit = eng.viewport.y / 1080.0;
    let seed = hash11(f32(ii) * 0.6180339 + 0.5);
    if (kind == 0) {
        // An aircraft.
        let form = P.title.x;
        if (seed > P.show.x && form <= 0.0) { return culled(); }
        // New aircraft fade in, the ones that stopped reporting fade out.
        let shown = sat((t - v.b.w) / 8.0) * (1.0 - sat((t - v.c.w) / 20.0));
        if (shown <= 0.0) { return culled(); }
        var head = flight_at(v, t);
        var tail = flight_at(v, t - P.time.y);
        if (form > 0.0) {
            let n = max(u32(P.title.y), 1u);
            let k = ii % n;
            let d = P.dots[k / 2u];
            var xy = d.xy;
            if ((k & 1u) == 1u) { xy = d.zw; }
            let j = (vec2<f32>(hash11(f32(ii) * 1.7), hash11(f32(ii) * 2.3)) - 0.5) * P.title.w;
            let goal = P.t_o.xyz + P.t_x.xyz * (xy.x + j.x) + P.t_y.xyz * (xy.y + j.y);
            let e = form * form * (3.0 - 2.0 * form);
            // Each flies in on its own delay.
            let k2 = sat(e * 1.6 - seed * 0.6);
            head = mix(head, goal, k2);
            tail = mix(tail, goal, sat(k2 * 1.3));
        } else if (!facing(head)) {
            return culled();
        }
        let alt = sat(v.a.z / 11000.0);
        let c = mix(vec3<f32>(1.0, 0.55, 0.22), vec3<f32>(0.55, 0.85, 1.0), alt) * P.quake.w * focus_gain(head);
        return capsule(head, tail, P.time.z * unit * mix(0.8, 1.15, alt), u, s, vec4<f32>(c * shown, 1.0));
    }
    if (kind == 1) {
        // A fire: its glow by its power, flickering.
        if (P.show.y <= 0.0) { return culled(); }
        let p = latlon(v.a.x, v.a.y) * 1.0005;
        if (!facing(p)) { return culled(); }
        let flicker = 0.75 + 0.25 * sin(eng.clock.x * (7.0 + seed * 9.0) + seed * 40.0);
        let w = P.time.z * unit * (0.7 + 0.35 * sqrt(max(v.b.w, 1.0)) / 4.0);
        let c = vec3<f32>(1.0, 0.33, 0.07) * (0.6 + sqrt(max(v.b.w, 1.0)) * 0.08) * flicker * P.show.y;
        return capsule(p, p, w, u, s, vec4<f32>(c, 1.0));
    }
    if (kind == 2) {
        // An earthquake.
        if (P.show.z <= 0.0) { return culled(); }
        let n = latlon(v.a.x, v.a.y);
        if (!facing(n)) { return culled(); }
        let mag = v.b.w;
        let c = depth_colour(v.a.z / 1000.0);
        let age_live = t - v.d.w;
        if (P.quake.y > 1.5 && age_live >= 0.0 && age_live < 8.0) {
            // Live: a quake just reported ripples out from it.
            let rad = 0.01 * pow(1.6, mag) * P.quake.z;
            let ring = fract(age_live / 2.0);
            let east = east_of(n);
            let north = cross(n, east);
            let qx = u * 2.0 - 1.0;
            let p = n * 1.002 + (east * qx + north * s) * rad;
            var o: VOut;
            o.pos = eng.view_proj * vec4<f32>(p, 1.0);
            o.q = vec2<f32>(qx, s);
            o.colour = vec4<f32>(c * 3.0 * P.show.z * (1.0 - age_live / 8.0), 1.0 - ring);
            o.shape = vec4<f32>(0.0, 0.0, ring, 1.0);
            return o;
        }
        if (P.quake.y > 0.5 && P.quake.y < 1.5) {
            // The replay: nothing before it strikes, then a ring spreading
            // over its felt area and a mark left behind.
            if (v.b.z > t) { return culled(); }
            let age = (t - v.b.z) / max(P.quake.x, 1.0);
            let rad = 0.01 * pow(1.6, mag) * P.quake.z;
            let ring = sat(age / 1.6);
            let east = east_of(n);
            let north = cross(n, east);
            let qx = u * 2.0 - 1.0;
            let p = n * 1.002 + (east * qx + north * s) * rad;
            let clip = eng.view_proj * vec4<f32>(p, 1.0);
            var o: VOut;
            o.pos = clip;
            o.q = vec2<f32>(qx, s);
            o.colour = vec4<f32>(c * (1.0 + 3.0 * exp(-age * 2.0)) * P.show.z, 1.0 - ring);
            o.shape = vec4<f32>(0.0, 0.0, ring, 1.0);
            return o;
        }
        let w = P.time.z * unit * (0.6 + 0.5 * max(mag - 1.0, 0.0));
        return capsule(n * 1.001, n * 1.001, w, u, s, vec4<f32>(c * 0.9 * P.show.z, 1.0));
    }
    if (kind == 3) {
        // The ISS's track: past solid, future fading.
        if (P.show.w <= 0.0) { return culled(); }
        let p = latlon(v.a.x, v.a.y) * (1.0 + v.a.z / R_M);
        let minutes = v.b.w - (t - v.b.z) / 60.0;
        let fade = exp(-abs(minutes) / 35.0) * select(0.45, 1.0, minutes < 0.0);
        return capsule(p, p, P.time.z * unit * 1.1, u, s, vec4<f32>(vec3<f32>(0.6, 0.9, 1.0) * 1.6 * fade * P.show.w, 1.0));
    }
    // The ISS.
    if (P.iss.w <= 0.0) { return culled(); }
    let pulse = 1.0 + 0.5 * eng.clock.w;
    return capsule(P.iss.xyz, P.iss.xyz, P.time.z * unit * 5.0, u, s, vec4<f32>(vec3<f32>(1.0, 0.97, 0.9) * 6.0 * P.iss.w * pulse, 1.0));
}

@fragment
fn fs_points(in: VOut) -> @location(0) vec4<f32> {
    if (in.shape.w > 0.5) {
        let r = length(in.q);
        if (r > 1.0) { discard; }
        let ring = exp(-pow((r - in.shape.z) / 0.07, 2.0)) * in.colour.a;
        let core = exp(-r * r * 150.0) * 2.0;
        return vec4<f32>(in.colour.rgb * (ring + core), 0.0);
    }
    let len = in.shape.x;
    let w = max(in.shape.y, 0.5);
    let x = clamp(in.q.x, 0.0, len);
    let d = length(vec2<f32>(in.q.x - x, in.q.y)) / w;
    var along = 1.0;
    if (len > 0.5) { along = x / len; }
    let g = exp(-d * d * 3.0) * mix(0.1, 1.0, along * along);
    if (g < 0.003) { discard; }
    return vec4<f32>(in.colour.rgb * g * in.colour.a, 0.0);
}
