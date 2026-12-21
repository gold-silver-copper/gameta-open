// Things drawn on top of the map through the same projections: wind
// particle trails, lifted 3D flight arcs, the hex grid and the satellites.

import package::common::{DEG, N_PART, PART_H, lin3, magma, proj_up, proj_valid, project, turbo};
import package::engine::hash::hash11;
import package::engine::math::{PI, TAU, rsi, sat};
import package::engine::view::eng;
import package::map::{hypso, place};
import package::scene::{G, PART, ROUTES, V, image_at, world_at};

struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec3<f32>,
};

struct PG {
    pos: vec3<f32>,
    up: vec3<f32>,
    valid: f32,
    alon: f32,
};

fn to_aspect(g: vec3<f32>) -> vec3<f32> {
    return (transpose(V.rot) * vec4<f32>(g, 0.0)).xyz;
}

// A geographic point through the view's (morphing) projection. `anchor`
// picks the lobe of interrupted maps, so both ends of a segment agree.
fn proj_geo(g: vec3<f32>, anchor: vec3<f32>) -> PG {
    let a = to_aspect(g);
    let c = to_aspect(anchor);
    let lat = asin(clamp(a.y, -1.0, 1.0));
    let lon = atan2(a.x, a.z);
    let clat = asin(clamp(c.y, -1.0, 1.0));
    let clon = atan2(c.x, c.z);
    let ia = i32(V.proj.x);
    let ib = i32(V.proj.y);
    let m = V.proj.z;
    let pa = place(ia, project(ia, lat, lon, clat, clon));
    let pb = place(ib, project(ib, lat, lon, clat, clon));
    var o: PG;
    o.pos = mix(pa, pb, m);
    o.up = normalize(mix(proj_up(ia, pa), proj_up(ib, pb), m) + vec3<f32>(0.0, 0.0, 1e-4));
    o.valid = mix(proj_valid(ia, lat, lon), proj_valid(ib, lat, lon), m);
    o.alon = lon;
    return o;
}

fn hidden() -> LOut {
    var o: LOut;
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.colour = vec3<f32>(0.0);
    return o;
}

@vertex
fn vs_particle(@builtin(vertex_index) vi: u32) -> LOut {
    let seg = vi / 2u;
    let end = vi % 2u;
    let p = seg / (PART_H - 1u);
    let k = seg % (PART_H - 1u);
    let alpha = V.terr.x;
    let a = PART[p * PART_H + k];
    let b = PART[p * PART_H + k + 1u];
    let st = PART[N_PART * PART_H + p];
    if (alpha <= 0.0 || dot(b.xyz, b.xyz) < 0.5) { return hidden(); }
    let pa = proj_geo(a.xyz, a.xyz);
    let pb = proj_geo(b.xyz, a.xyz);
    var vis = alpha;
    if (abs(pa.alon - pb.alon) > 1.0 || min(pa.valid, pb.valid) < 0.0) { vis = 0.0; }
    var me = pa;
    if (end == 1u) { me = pb; }
    var o: LOut;
    o.clip = eng.view_proj * vec4<f32>(me.pos + me.up * 0.006, 1.0);
    let fade = 1.0 - (f32(k) + f32(end)) / f32(PART_H - 1u);
    let life = smoothstep(0.0, 0.6, st.x) * (1.0 - smoothstep(st.y - 0.6, st.y, st.x));
    let speed = sat(a.w * 0.9);
    let tint = mix(turbo(0.12 + speed * 0.85), vec3<f32>(0.55), V.terr.w);
    o.colour = tint * fade * fade * life * vis * (0.5 + speed) * 1.4;
    return o;
}

const ARC_SEG: u32 = 48u;
const N_ARCS: u32 = 96u;

@vertex
fn vs_arc(@builtin(vertex_index) vi: u32) -> LOut {
    let seg = vi / 2u;
    let end = vi % 2u;
    let r = seg / ARC_SEG;
    let k = seg % ARC_SEG;
    let n = u32(G.counts.x);
    let alpha = V.terr.y;
    if (alpha <= 0.0 || n < 9u) { return hidden(); }
    let ia = r % 8u;
    let ib = (8u + r * 7u) % n;
    let ca = G.cities[ia].xyz;
    let cb = G.cities[ib].xyz;
    let w = acos(clamp(dot(ca, cb), -1.0, 1.0));
    if (ia == ib || w < 0.05) { return hidden(); }
    let u0 = f32(k) / f32(ARC_SEG);
    let u1 = f32(k + 1u) / f32(ARC_SEG);
    let reveal = sat(alpha * 1.6 - f32(r) * 0.006);
    if (u0 > reveal) { return hidden(); }
    let g0 = (sin((1.0 - u0) * w) * ca + sin(u0 * w) * cb) / sin(w);
    let g1 = (sin((1.0 - u1) * w) * ca + sin(u1 * w) * cb) / sin(w);
    let p0 = proj_geo(g0, g0);
    let p1 = proj_geo(g1, g0);
    var vis = 1.0;
    if (abs(p0.alon - p1.alon) > 1.0 || min(p0.valid, p1.valid) < 0.0) { vis = 0.0; }
    var me = p0;
    var u = u0;
    if (end == 1u) { me = p1; u = u1; }
    let lift = 0.004 + 0.13 * w * sin(PI * u);
    var o: LOut;
    o.clip = eng.view_proj * vec4<f32>(me.pos + me.up * lift, 1.0);
    // A comet flies along each arc.
    let head = fract(eng.clock.x * 0.11 + hash11(f32(r) * 3.7));
    let d = head - u;
    var trail = 0.0;
    if (d >= 0.0 && d < 0.35) { trail = exp(-d * 16.0); }
    let c = mix(vec3<f32>(1.0, 0.55, 0.18), vec3<f32>(0.35, 0.75, 1.0), hash11(f32(r) * 1.3));
    o.colour = c * (0.10 + trail * 3.0) * vis * min(alpha, 1.0);
    return o;
}

@fragment
fn fs_line(in: LOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.colour, 1.0);
}

// ---------------------------------------------------------------- hex grid

struct HIn {
    @location(0) dir: vec4<f32>,
    @location(1) center: vec4<f32>,
};

struct HOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) @interpolate(flat) data: vec4<f32>,   // km, lights, cap, lift
    @location(2) @interpolate(flat) gc: vec3<f32>,
};

@vertex
fn vs_hex(v: HIn) -> HOut {
    let gc = normalize((V.rot * vec4<f32>(v.center.xyz, 0.0)).xyz);
    let w = world_at(gc);
    let lights = image_at(gc).a;
    let km = w.r;
    var h_elev = 0.003;
    if (km > 0.0) { h_elev = 0.006 + sqrt(km) * 0.055; }
    let h_pop = 0.003 + pow(lights, 1.4) * 0.3;
    let h = mix(h_elev, h_pop, V.fx.z);
    // The cells rise in a wave spreading from the focus.
    let d = acos(clamp(dot(gc, V.focus.xyz), -1.0, 1.0));
    let k = sat((V.fx.y * 3.8 - d) / 0.6);
    let lift = smoothstep(0.0, 1.0, k) * (1.0 + 0.3 * sin(min(k, 1.0) * PI));
    let r = 1.002 + v.dir.w * h * lift;
    var o: HOut;
    let pos = v.dir.xyz * r;
    o.clip = eng.view_proj * vec4<f32>(pos, 1.0);
    o.wpos = pos;
    o.data = vec4<f32>(km, lights, v.center.w, lift);
    o.gc = gc;
    return o;
}

@fragment
fn fs_hex(in: HOut) -> @location(0) vec4<f32> {
    let n = normalize(cross(dpdx(in.wpos), dpdy(in.wpos)));
    let vdir = normalize(eng.eye.xyz - in.wpos);
    let nn = select(-n, n, dot(n, vdir) > 0.0);
    let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
    let light = 0.25 + 0.85 * sat(dot(nn, normalize(sun_w + vec3<f32>(0.0, 0.3, 0.3))));
    let km = in.data.x;
    let lights = in.data.y;
    var elev: vec3<f32>;
    if (km > 0.0) {
        elev = lin3(hypso(km));
    } else {
        elev = lin3(mix(vec3<f32>(0.10, 0.35, 0.60), vec3<f32>(0.02, 0.08, 0.25), sat(-km / 5.0)));
    }
    var pop = lin3(magma(0.12 + sat(lights * 1.1) * 0.8));
    if (km <= 0.0) { pop = lin3(vec3<f32>(0.02, 0.04, 0.1)); }
    let m = V.fx.z;
    var col = mix(elev, pop * 0.6, m) * light;
    if (in.data.z < 0.5) { col = col * 0.55; }
    let emit = pop * pow(lights, 1.5) * 2.5 * m * in.data.w;
    return vec4<f32>(col + emit, 1.0);
}

// ---------------------------------------------------------------- starlink
// Shell 1: 72 planes of 22 satellites at 53 degrees, 550 km (drawn 1.8x higher).

const SL_PLANES: u32 = 72u;
const SL_PER: u32 = 22u;

fn sat_pos(i: u32) -> vec3<f32> {
    let p = i / SL_PER;
    let s = i % SL_PER;
    let t = eng.clock.x;
    let om = TAU * f32(p) / f32(SL_PLANES) - t * 0.02;
    let inc = 53.0 * DEG;
    let node = vec3<f32>(sin(om), 0.0, cos(om));
    let e = vec3<f32>(cos(om), 0.0, -sin(om));
    let q = cos(inc) * e + sin(inc) * vec3<f32>(0.0, 1.0, 0.0);
    let u = TAU * (f32(s) + f32(p) * 0.39) / f32(SL_PER) + t * 0.3;
    let r = 1.0 + 550.0 / 6371.0 * 1.8;
    let geo = r * (cos(u) * node + sin(u) * q);
    return (transpose(V.rot) * vec4<f32>(geo, 0.0)).xyz;
}

struct SOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec3<f32>,
    @location(1) local: vec2<f32>,
};

@vertex
fn vs_sat(@builtin(vertex_index) vi: u32) -> SOut {
    let i = vi / 6u;
    let c = vi % 6u;
    let corner = vec2<f32>(f32((22u >> c) & 1u), f32((52u >> c) & 1u)) * 2.0 - 1.0;
    let p = sat_pos(i);
    var o: SOut;
    let clip = eng.view_proj * vec4<f32>(p, 1.0);
    o.clip = clip + vec4<f32>(corner * 0.006 * clip.w, 0.0, 0.0);
    let sun_w = (transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz;
    let shadow = rsi(p, normalize(sun_w), 1.0);
    let lit = select(1.0, 0.25, shadow.x < shadow.y && shadow.x > 0.0);
    o.colour = vec3<f32>(0.8, 0.9, 1.0) * lit * V.fx.x;
    o.local = corner;
    return o;
}

@fragment
fn fs_sat(in: SOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.local, in.local);
    let g = exp(-r2 * 7.0) * 2.5 + exp(-r2 * 40.0) * 4.0;
    return vec4<f32>(in.colour * g, 1.0);
}

// Laser links to the next satellite in the same plane.
@vertex
fn vs_link(@builtin(vertex_index) vi: u32) -> LOut {
    let i = vi / 2u;
    let p = i / SL_PER;
    let s = (i % SL_PER + vi % 2u) % SL_PER;
    let pos = sat_pos(p * SL_PER + s);
    var o: LOut;
    o.clip = eng.view_proj * vec4<f32>(pos, 1.0);
    o.colour = vec3<f32>(0.15, 0.4, 1.0) * 0.35 * V.fx.x;
    return o;
}

// ---------------------------------------------------------------- flights
// The OpenFlights network: every airport pair, as a lifted great circle.

const FLIGHT_SEG: u32 = 14u;

@vertex
fn vs_flight(@builtin(vertex_index) vi: u32) -> LOut {
    let seg = vi / 2u;
    let end = vi % 2u;
    let r = seg / FLIGHT_SEG;
    let k = seg % FLIGHT_SEG;
    let alpha = V.fx2.y;
    let ra = ROUTES[r * 2u];
    let rb = ROUTES[r * 2u + 1u];
    let ca = ra.xyz;
    let cb = rb.xyz;
    let w = acos(clamp(dot(ca, cb), -1.0, 1.0));
    if (alpha <= 0.0 || w < 0.004) { return hidden(); }
    // Routes appear busiest first as the alpha rises.
    let rank = f32(r) / 14000.0;
    if (rank > alpha * 1.2) { return hidden(); }
    let u0 = f32(k) / f32(FLIGHT_SEG);
    let u1 = f32(k + 1u) / f32(FLIGHT_SEG);
    let g0 = (sin((1.0 - u0) * w) * ca + sin(u0 * w) * cb) / sin(w);
    let g1 = (sin((1.0 - u1) * w) * ca + sin(u1 * w) * cb) / sin(w);
    let p0 = proj_geo(g0, g0);
    let p1 = proj_geo(g1, g0);
    var vis = 1.0;
    if (abs(p0.alon - p1.alon) > 1.0 || min(p0.valid, p1.valid) < 0.0) { vis = 0.0; }
    var me = p0;
    var u = u0;
    if (end == 1u) { me = p1; u = u1; }
    let lift = 0.003 + 0.09 * w * sin(PI * u);
    var o: LOut;
    o.clip = eng.view_proj * vec4<f32>(me.pos + me.up * lift, 1.0);
    let busy = sat(log2(ra.w + 1.0) / 4.0);
    let seed = rb.w;
    let head = fract(eng.clock.x * (0.08 + 0.05 * seed) + seed * 7.0);
    let d = head - u;
    var trail = 0.0;
    if (d >= 0.0 && d < 0.2) { trail = exp(-d * 30.0); }
    let c = mix(vec3<f32>(0.15, 0.35, 0.9), vec3<f32>(1.0, 0.6, 0.2), busy);
    o.colour = c * (0.018 + 0.05 * busy + trail * (0.25 + 0.6 * busy)) * vis * min(alpha, 1.0);
    return o;
}
