// The world, raymarched: the Carpathian ridges and their spruce, the
// church's log frames notched at the corners, its stepped shingle roofs,
// cupolas and sun-crosses, the belfry and its swinging bells; inside, the
// nave with its painted heaven, the gilded iconostasis and the candles.
// Units are metres; x runs west to east along the church, y up, z south.

import package::engine::math::{PI, TAU, sat};
import package::engine::hash::{hash21, hash13};
import package::engine::noise::{gnoise, fbm};
import package::engine::view::eng;
import package::common::{P, LOG, BELFRY, FOut, SceneOut, full, ray_dir, depth_of};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

// ---------------------------------------------------------------- shapes

fn sd_box2(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

fn sd_box3(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0);
}

// A regular octagon of inradius r.
fn sd_oct(p0: vec2<f32>, r: f32) -> f32 {
    let k = vec3<f32>(-0.9238795325, 0.3826834323, 0.4142135623);
    var p = abs(p0);
    p = p - 2.0 * min(dot(vec2<f32>(k.x, k.y), p), 0.0) * vec2<f32>(k.x, k.y);
    p = p - 2.0 * min(dot(vec2<f32>(-k.x, k.y), p), 0.0) * vec2<f32>(-k.x, k.y);
    p = p - vec2<f32>(clamp(p.x, -k.z * r, k.z * r), r);
    return length(p) * sign(p.y);
}

// An octagonal frustum from radius r0 at y0 to r1 at y0 + h.
fn frustum(q: vec2<f32>, y: f32, y0: f32, h: f32, r0: f32, r1: f32) -> f32 {
    let t = sat((y - y0) / h);
    let r = mix(r0, r1, t);
    let k = h / sqrt(h * h + (r0 - r1) * (r0 - r1));
    return max(sd_oct(q, r) * k, max(y0 - y, y - y0 - h));
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = sat(0.5 + 0.5 * (b - a) / k);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// Materials.
const M_GROUND: f32 = 0.0;
const M_LOGS: f32 = 1.0;
const M_SHINGLE: f32 = 2.0;
const M_GOLD: f32 = 3.0;
const M_SPRUCE: f32 = 4.0;
const M_BRONZE: f32 = 5.0;
const M_WAX: f32 = 6.0;
const M_STONE: f32 = 7.0;

fn pick(a: vec2<f32>, d: f32, m: f32) -> vec2<f32> {
    return select(a, vec2<f32>(d, m), d < a.x);
}

// ---------------------------------------------------------------- the cross

// A Carpathian sun-cross of height `h` standing at the origin in the xy
// plane: the three-barred cross, a ring of the sun round its crossing,
// rays out of it, and the crescent it stands on.
fn sun_cross(p: vec3<f32>, h: f32) -> f32 {
    let t = 0.03 * h;
    var d = sd_box3(p - vec3<f32>(0.0, 0.5 * h, 0.0), vec3<f32>(t, 0.5 * h, t));
    let c = vec3<f32>(0.0, 0.66 * h, 0.0);
    d = min(d, sd_box3(p - c, vec3<f32>(0.26 * h, t, t)));
    d = min(d, sd_box3(p - vec3<f32>(0.0, 0.86 * h, 0.0), vec3<f32>(0.11 * h, t * 0.8, t)));
    // The footrest, slanting.
    let s = p - vec3<f32>(0.0, 0.36 * h, 0.0);
    let sr = vec3<f32>(s.x * 0.96 + s.y * 0.28, -s.x * 0.28 + s.y * 0.96, s.z);
    d = min(d, sd_box3(sr, vec3<f32>(0.15 * h, t * 0.8, t)));
    // The sun: a ring and its rays.
    let q = p - c;
    let rr = length(q.xy);
    d = min(d, length(vec2<f32>(rr - 0.17 * h, q.z)) - t * 0.6);
    let n = 12.0;
    let a = atan2(q.y, q.x);
    let sector = (fract(a / TAU * n + 0.5) - 0.5) * TAU / n;
    let rq = vec2<f32>(cos(sector), sin(sector)) * rr;
    d = min(d, max(sd_box2(rq - vec2<f32>(0.25 * h, 0.0), vec2<f32>(0.08 * h, t * 0.35)), abs(q.z) - t * 0.5));
    // The crescent under it.
    let m = p - vec3<f32>(0.0, 0.2 * h, 0.0);
    let cr = max(length(vec2<f32>(length(m.xy) - 0.15 * h, m.z)) - t * 0.9, m.y);
    d = min(d, cr);
    return d;
}

// ---------------------------------------------------------------- the church

fn courses_built(wall: f32) -> f32 {
    return floor(P.scene.z * wall / LOG + 1e-3) * LOG;
}

// The roof over frame `i` whose plan centre is at `q` (local xz): tiers,
// the cap, the cupola and the cross.
fn roof(q: vec2<f32>, y: f32, a: vec4<f32>, b: vec4<f32>) -> vec2<f32> {
    var res = vec2<f32>(1e5, M_SHINGLE);
    let yb = b.x;
    let total = b.z;
    let tiers = i32(b.y + 0.5);
    let shown = yb + P.scene.w * (total + 0.5) - 0.2;
    if (y > shown + 1.0) {
        return vec2<f32>(y - shown, M_SHINGLE);
    }
    var r = max(a.z, a.w) * 1.2;
    var y0 = yb;
    let h = total * 0.62 / f32(tiers);
    for (var k = 0; k < tiers; k = k + 1) {
        let r1 = r * 0.6;
        res = pick(res, frustum(q, y, y0, h * 0.74, r, r1), M_SHINGLE);
        let drum = max(sd_oct(q, r1 * 0.84), max(y0 + h * 0.7 - y, y - y0 - h));
        res = pick(res, drum, M_LOGS);
        y0 = y0 + h;
        r = r1 * 1.08;
    }
    // The cap.
    let cap_h = total * 0.12;
    res = pick(res, frustum(q, y, y0, cap_h, r, 0.18), M_SHINGLE);
    var yc = y0 + cap_h;
    let dome = b.w;
    if (dome > 0.0) {
        // The makivka: a neck and an onion with a spike.
        res = pick(res, max(length(q) - dome * 0.42, max(yc - 0.1 - y, y - yc - dome * 0.6)), M_SHINGLE);
        let bc = yc + dome * 1.25;
        let o = vec3<f32>(q.x, (y - bc) * 0.9, q.y);
        let onion = length(o) - dome;
        let spike = max(length(q) - max(0.0, (bc + dome * 1.9 - y)) * 0.35, bc - y);
        res = pick(res, smin(onion, spike, 0.25 * dome) * 0.85, M_SHINGLE);
        yc = bc + dome * 1.6;
    }
    let ch = max(0.0, yb + total - yc);
    if (ch > 0.0) {
        let lp = vec3<f32>(q.x, y - yc, q.y);
        if (length(lp - vec3<f32>(0.0, ch * 0.5, 0.0)) < ch) {
            res = pick(res, sun_cross(lp, ch), M_GOLD);
        } else {
            res = pick(res, length(lp - vec3<f32>(0.0, ch * 0.5, 0.0)) - ch * 0.8, M_GOLD);
        }
    }
    // Only what is raised.
    res.x = max(res.x, y - shown);
    return res;
}

fn log_ripple(y: f32) -> f32 {
    let f = fract(y / LOG) - 0.5;
    return 0.03 * f * f * 4.0;
}

// Frame `i`: its log walls (with the falling log, the corner ends, the
// gallery) and its roofs.
fn frame(p: vec3<f32>, i: i32) -> vec2<f32> {
    let a = P.frames[2 * i];
    let b = P.frames[2 * i + 1];
    let q = p.xz - a.xy;
    let hx = a.zw;
    let wall = b.x;
    let built = courses_built(wall);
    var res = vec2<f32>(1e5, M_LOGS);
    let bx = sd_box2(q, hx);
    // Bounding: far from the frame, its box.
    let reach = max(hx.x, hx.y) * 1.3 + 1.6;
    let bound = max(sd_box2(q, vec2<f32>(reach)), p.y - wall - b.z - 0.5);
    if (bound > 1.0) {
        return vec2<f32>(bound, M_LOGS);
    }
    var dw = abs(bx) - 0.17 + log_ripple(p.y);
    // The log ends crossing out at the corners.
    let c = abs(q) - hx;
    let ends = max(sd_box2(c, vec2<f32>(0.42)), -max(c.x, c.y) - 0.17) + log_ripple(p.y + LOG * 0.5);
    dw = min(dw, ends);
    res = pick(res, max(dw, max(p.y - built, -p.y - 0.5)), M_LOGS);
    // The next log, swinging down into its course.
    if (P.scene.z < 0.999) {
        let next = fract(P.scene.z * wall / LOG + 1e-3);
        let drop = (1.0 - next) * (1.0 - next) * 1.5;
        let ly = built + LOG * 0.5 + drop;
        let lg = max(min(abs(bx) - 0.16, ends), abs(p.y - ly) - LOG * 0.48);
        res = pick(res, max(lg, built + LOG * 0.5 - p.y + 0.0), M_LOGS);
    }
    // The opasannia: a skirt roof round the walls on brackets, once the
    // walls are past it.
    let g = P.church.z;
    if (built > g + 0.3 && P.scene.x < 0.5) {
        let e = bx - 0.17;
        let ys = g - 0.42 * e;
        let skirt = max(abs(p.y - ys) - 0.07, max(e - 1.15, 0.05 - e));
        res = pick(res, skirt * 0.9, M_SHINGLE);
    }
    // The stone footing.
    res = pick(res, max(abs(bx) - 0.24, max(p.y - 0.05, -p.y - 0.6)), M_STONE);
    if (P.scene.w > 0.0 && p.y > wall - 0.5) {
        let r = roof(q, p.y, a, b);
        res = pick(res, r.x, r.y);
    }
    return res;
}

fn church(p: vec3<f32>) -> vec2<f32> {
    var res = vec2<f32>(1e5, M_LOGS);
    let n = i32(P.church.x + 0.5);
    for (var i = 0; i < n; i = i + 1) {
        let f = frame(p, i);
        res = pick(res, f.x, f.y);
    }
    return res;
}

// ---------------------------------------------------------------- the belfry

// A bell of mouth radius `r` hanging from the axle at the origin, its
// mouth down: a hollow flared shell.
fn bell(p: vec3<f32>, r: f32, angle: f32) -> f32 {
    let c = cos(angle);
    let s = sin(angle);
    let q = vec3<f32>(p.x, c * p.y - s * p.z, s * p.y + c * p.z);
    let hgt = r * 1.5;
    let t = sat(-q.y / hgt);
    let prof = r * (0.5 + 0.5 * t * t * t) + r * 0.08 * smoothstep(0.85, 1.0, t);
    let d = (length(q.xz) - prof) * 0.8;
    let shell = max(abs(d + 0.02) - 0.03 * r, max(q.y - 0.0, -q.y - hgt));
    let crown = length(q - vec3<f32>(0.0, -0.02, 0.0)) - r * 0.52;
    let yoke = sd_box3(q - vec3<f32>(0.0, 0.12 * r, 0.0), vec3<f32>(r * 0.9, 0.08 * r, 0.1 * r));
    return min(min(shell, max(crown, -q.y - r * 0.5)), yoke);
}

fn belfry(p0: vec3<f32>) -> vec2<f32> {
    let p = p0 - vec3<f32>(BELFRY.x, 0.0, BELFRY.y);
    let bound = max(sd_box2(p.xz, vec2<f32>(3.6)), p.y - 13.5);
    if (bound > 1.0) {
        return vec2<f32>(bound, M_LOGS);
    }
    var res = vec2<f32>(1e5, M_LOGS);
    let hx = vec2<f32>(1.9, 1.9);
    let bx = sd_box2(p.xz, hx);
    // The log base.
    res = pick(res, max(abs(bx) - 0.15 + log_ripple(p.y), max(p.y - 4.2, -p.y - 0.5)), M_LOGS);
    // The open arcade: posts and a rail.
    let pc = abs(p.xz) - vec2<f32>(1.75);
    let pm = vec2<f32>(abs(abs(p.x) - 0.9), abs(abs(p.z) - 0.9));
    let posts = min(length(max(abs(pc) - 0.11, vec2<f32>(0.0))), min(max(abs(pc.x) - 0.08, pm.y - 0.08), max(abs(pc.y) - 0.08, pm.x - 0.08)));
    res = pick(res, max(posts, max(4.2 - p.y, p.y - 8.0)), M_LOGS);
    res = pick(res, max(abs(bx + 0.05) - 0.06, abs(p.y - 5.1) - 0.06), M_LOGS);
    // The skirt roof over the base and the tent roof over the bells.
    let e = bx;
    res = pick(res, max(abs(p.y - (4.3 - 0.4 * e)) - 0.06, max(e - 0.9, -e)) * 0.9, M_SHINGLE);
    res = pick(res, frustum(p.xz, p.y, 7.9, 4.0, 3.0, 0.22), M_SHINGLE);
    let lp = vec3<f32>(p.x, p.y - 11.9, p.z);
    if (length(lp) < 2.0) {
        res = pick(res, sun_cross(lp, 1.3), M_GOLD);
    }
    // The bells on their axle.
    let ay = BELFRY.z;
    res = pick(res, max(length(vec2<f32>(p.y - ay - 0.05, p.z)) - 0.06, abs(p.x) - 1.85), M_LOGS);
    res = pick(res, bell(p - vec3<f32>(0.0, ay, 0.0), 0.62, P.swing.x), M_BRONZE);
    res = pick(res, bell(p - vec3<f32>(-1.15, ay, 0.0), 0.3, P.swing.y), M_BRONZE);
    res = pick(res, bell(p - vec3<f32>(1.15, ay, 0.0), 0.26, P.swing.z), M_BRONZE);
    return res;
}

// ---------------------------------------------------------------- land

fn ground_h(xz: vec2<f32>) -> f32 {
    let r = length(xz);
    let hills = fbm(vec3<f32>(xz * 0.006, 1.7), 4) * 55.0 + 25.0;
    let near = gnoise(vec3<f32>(xz * 0.05, 3.1)) * 0.5;
    return near * smoothstep(8.0, 30.0, r) + hills * smoothstep(35.0, 260.0, r) - 0.02 * smoothstep(0.0, 40.0, r);
}

// Spruce on a jittered grid, kept off the churchyard.
fn spruce(p: vec3<f32>) -> f32 {
    let cell = 9.0;
    let id = floor(p.xz / cell);
    let h = hash21(id);
    let off = (vec2<f32>(hash21(id + 7.1), hash21(id + 3.3)) - 0.5) * 3.2;
    let c = (id + 0.5) * cell + off;
    let keep = h > 0.5 && length(c) > 50.0 && length(c) < 220.0 && length(c - vec2<f32>(BELFRY.x, BELFRY.y)) > 10.0;
    let q = p.xz - c;
    let edge = cell * 0.5 - max(abs(p.xz.x - (id.x + 0.5) * cell), abs(p.xz.y - (id.y + 0.5) * cell)) + 0.3;
    if (!keep) {
        return max(edge, 0.5);
    }
    let base = ground_h(c) - 0.3;
    let ht = 8.0 + 10.0 * hash21(id + 1.9);
    let y = p.y - base;
    let u = sat(y / ht);
    // Whorls of drooping branches: widest at the foot of each.
    let whorl = 1.0 - fract(u * 9.0 + h);
    let rad = ht * 0.15 * (1.0 - u) * (0.6 + 0.4 * whorl) + 0.06;
    let d = max(length(q) - rad, max(-y, y - ht)) * 0.6;
    return min(d, max(edge, 0.3));
}

fn map(p: vec3<f32>) -> vec2<f32> {
    var res = vec2<f32>(p.y - ground_h(p.xz), M_GROUND);
    res.x = res.x * 0.7;
    let ch = church(p);
    res = pick(res, ch.x, ch.y);
    let bf = belfry(p);
    res = pick(res, bf.x, bf.y);
    if (P.scene.x < 0.5 && p.y < 60.0) {
        res = pick(res, spruce(p), M_SPRUCE);
    }
    if (P.scene.x > 0.5) {
        res = pick(res, candles(p), M_WAX);
    }
    return res;
}

// ---------------------------------------------------------------- inside

// The nave's frame.
fn nave_a() -> vec4<f32> {
    return P.frames[2 * i32(P.church.w + 0.5)];
}
fn nave_b() -> vec4<f32> {
    return P.frames[2 * i32(P.church.w + 0.5) + 1];
}

// Where the candle stands are, and their flames.
fn stand(k: i32) -> vec3<f32> {
    let a = nave_a();
    let x = a.x + a.z - 1.7;
    let z = select(-1.35, 1.35, k == 1);
    return vec3<f32>(x, 0.0, a.y + z);
}

fn flame(k: i32) -> vec3<f32> {
    let s = stand(k / 5);
    let j = k % 5;
    let ang = f32(j) * TAU / 5.0;
    let r = select(0.16, 0.0, j == 0);
    let tall = select(1.18, 1.32, j == 0);
    return s + vec3<f32>(cos(ang) * r, tall + 0.06, sin(ang) * r);
}

fn candles(p: vec3<f32>) -> f32 {
    var d = 1e5;
    for (var s = 0; s < 2; s = s + 1) {
        let c = stand(s);
        let q = p - c;
        if (length(q.xz) > 0.6 || q.y > 1.6) {
            d = min(d, max(length(q.xz) - 0.5, q.y - 1.5));
            continue;
        }
        d = min(d, max(length(q.xz) - 0.035, max(-q.y, q.y - 1.0)));
        d = min(d, max(length(q.xz) - 0.26, abs(q.y - 1.0) - 0.02));
        d = min(d, max(length(q.xz) - 0.18, abs(q.y) - 0.04));
        for (var j = 0; j < 5; j = j + 1) {
            let f = flame(s * 5 + j);
            let w = p - vec3<f32>(f.x, 0.0, f.z);
            d = min(d, max(length(w.xz) - 0.018, max(1.0 - p.y, p.y - f.y + 0.06)));
        }
    }
    return d;
}

// ---------------------------------------------------------------- marching

struct Hit {
    t: f32,
    m: f32,
    ok: bool,
};

fn march(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> Hit {
    var h: Hit;
    h.ok = false;
    h.t = tmax;
    h.m = M_GROUND;
    var t = 0.05;
    for (var i = 0; i < 200; i = i + 1) {
        let p = ro + rd * t;
        let r = map(p);
        if (r.x < 0.0012 * t + 0.002) {
            h.ok = true;
            h.t = t;
            h.m = r.y;
            return h;
        }
        t = t + r.x;
        if (t > tmax) {
            break;
        }
    }
    return h;
}

fn normal(p: vec3<f32>, t: f32) -> vec3<f32> {
    let e = vec2<f32>(0.0015 + 0.0005 * t, 0.0);
    return normalize(vec3<f32>(
        map(p + e.xyy).x - map(p - e.xyy).x,
        map(p + e.yxy).x - map(p - e.yxy).x,
        map(p + e.yyx).x - map(p - e.yyx).x));
}

fn shadow(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> f32 {
    var res = 1.0;
    var t = 0.08;
    for (var i = 0; i < 40; i = i + 1) {
        let h = map(ro + rd * t).x;
        res = min(res, 10.0 * h / t);
        t = t + clamp(h, 0.05, 2.5);
        if (res < 0.01 || t > tmax) {
            break;
        }
    }
    return sat(res);
}

// Shadow from the church alone (the god rays' cheap occluder).
fn church_shadow(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    var t = 0.2;
    for (var i = 0; i < 14; i = i + 1) {
        let h = church(ro + rd * t).x;
        if (h < 0.05) {
            return 0.0;
        }
        t = t + max(h, 0.4);
        if (t > 40.0) {
            break;
        }
    }
    return 1.0;
}

fn ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var occ = 0.0;
    var w = 1.0;
    for (var i = 1; i <= 5; i = i + 1) {
        let h = 0.06 + 0.12 * f32(i);
        occ = occ + (h - map(p + n * h).x) * w;
        w = w * 0.7;
    }
    return sat(1.0 - 1.8 * occ);
}

// ---------------------------------------------------------------- light

// The light by time of day: 0 dawn, 1 alpenglow, 2 night (blended).
fn sun_colour() -> vec3<f32> {
    let tod = P.look.x;
    let dawn = vec3<f32>(2.4, 1.25, 0.62);
    let alpen = vec3<f32>(2.7, 1.15, 0.72);
    let night = vec3<f32>(0.2, 0.27, 0.45);
    return mix(mix(dawn, alpen, sat(tod)), night, sat(tod - 1.0));
}

fn sky_colour(rd: vec3<f32>) -> vec3<f32> {
    let tod = P.look.x;
    let sun = eng.sun.xyz;
    let up = sat(rd.y);
    // Dawn: indigo overhead, amber at the horizon.
    let dz = vec3<f32>(0.08, 0.1, 0.3);
    let dh = vec3<f32>(1.05, 0.58, 0.3);
    // Alpenglow: rose and violet.
    let az = vec3<f32>(0.16, 0.16, 0.42);
    let ah = vec3<f32>(1.2, 0.55, 0.42);
    // Night: deep blue.
    let nz = vec3<f32>(0.004, 0.008, 0.03);
    let nh = vec3<f32>(0.03, 0.05, 0.11);
    let zen = mix(mix(dz, az, sat(tod)), nz, sat(tod - 1.0));
    let hor = mix(mix(dh, ah, sat(tod)), nh, sat(tod - 1.0));
    var c = mix(hor, zen, pow(up, 0.45));
    // Warmth towards the sun.
    let mu = dot(rd, sun);
    let glow = pow(sat(mu), 6.0) * 0.8 + pow(sat(mu), 48.0) * 2.0;
    c = c + sun_colour() * glow * (1.0 - sat(tod - 1.0)) * 0.35 * exp(-up * 3.0);
    // The disc (the moon at night).
    let disc = smoothstep(0.9993, 0.9997, mu);
    c = c + mix(vec3<f32>(30.0, 18.0, 9.0), vec3<f32>(3.0, 3.3, 3.6), sat(tod - 1.0)) * disc * P.extra.w;
    return c;
}

// The far ridges: four layers of Carpathian mountains, each bluer and
// paler with distance, the nearest with spruce on its crest.
fn ridges(rd: vec3<f32>, base: vec3<f32>) -> vec4<f32> {
    let az = atan2(rd.z, rd.x);
    let el = rd.y;
    let tod = P.look.x;
    var col = base;
    var hit = 0.0;
    for (var k = 3; k >= 0; k = k - 1) {
        let fk = f32(k);
        let f = 2.0 + fk * 1.7;
        let s = vec3<f32>(cos(az) * f, sin(az) * f, fk * 9.1);
        var h = 0.02 + 0.03 * (3.0 - fk) * 0.4 + 0.055 * (1.0 - abs(gnoise(s))) + 0.025 * gnoise(s * 2.3);
        if (k == 0) {
            let n = 900.0;
            let tri = abs(fract(az / TAU * n) - 0.5) * 2.0;
            let th = hash21(vec2<f32>(floor(az / TAU * n), 3.0));
            h = h + (1.0 - tri) * 0.012 * step(0.35, th) * (0.5 + th);
        }
        if (el < h) {
            let haze = 0.25 + 0.2 * fk;
            let dark = mix(vec3<f32>(0.03, 0.04, 0.07), vec3<f32>(0.0, 0.003, 0.01), sat(tod - 1.0));
            let snowcap = P.look.y * smoothstep(h - 0.02, h, el) * 0.5;
            var mc = mix(dark, base, haze) + snowcap * sky_colour(vec3<f32>(0.0, 1.0, 0.0)) * 0.5;
            // Mist pooling in the valley under each ridge.
            let mist = exp(-(el - (h - 0.06)) * (el - (h - 0.06)) * 900.0) * P.look.z;
            mc = mix(mc, base * 1.1, sat(mist));
            col = mc;
            hit = 1.0;
        }
    }
    return vec4<f32>(col, hit);
}

// Shingles: rows of split spruce boards, staggered, silvered by weather.
fn shingle_col(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let row = p.y / 0.22;
    let ang = atan2(p.z, p.x);
    let along = (p.x + p.z) * 4.0 + floor(row) * 0.5;
    let f = fract(row);
    let edge = smoothstep(0.0, 0.18, f);
    let board = hash21(vec2<f32>(floor(along), floor(row)));
    let gap = smoothstep(0.0, 0.08, abs(fract(along) - 0.5) * 2.0 - 0.06);
    var c = mix(vec3<f32>(0.2, 0.17, 0.15), vec3<f32>(0.36, 0.33, 0.31), board) * (0.55 + 0.45 * edge) * (0.7 + 0.3 * gap);
    c = c * (0.85 + 0.3 * gnoise(p * 3.0 + vec3<f32>(ang)));
    return c;
}

fn logs_col(p: vec3<f32>, inside: bool) -> vec3<f32> {
    let f = fract(p.y / LOG);
    let seam = smoothstep(0.0, 0.12, f) * smoothstep(1.0, 0.85, f);
    let grain = gnoise(vec3<f32>(p.x * 0.6 + p.z * 0.6, p.y * 14.0, 1.0)) * 0.5 + 0.5;
    let course = hash21(vec2<f32>(floor(p.y / LOG), floor((p.x + p.z) * 0.2)));
    var c = mix(vec3<f32>(0.2, 0.13, 0.08), vec3<f32>(0.36, 0.24, 0.14), grain * 0.6 + course * 0.4);
    if (inside) {
        c = mix(vec3<f32>(0.42, 0.25, 0.12), vec3<f32>(0.6, 0.38, 0.18), grain * 0.6 + course * 0.4);
    }
    return c * (0.45 + 0.55 * seam);
}

// A window of frame `i` at `p`, lit from inside: small arched openings on
// the long walls of each frame.
fn window_glow(p: vec3<f32>) -> f32 {
    var g = 0.0;
    let n = i32(P.church.x + 0.5);
    for (var i = 0; i < n; i = i + 1) {
        let a = P.frames[2 * i];
        let b = P.frames[2 * i + 1];
        let q = p.xz - a.xy;
        if (abs(sd_box2(q, a.zw)) > 0.3) {
            continue;
        }
        // Along the wall, the coordinate across it.
        let along = select(q.x, q.y, abs(q.x) > a.z - 0.25);
        let span = select(a.z, a.w, abs(q.x) > a.z - 0.25);
        let wy = min(b.x * 0.55, 3.6);
        let cx = abs(along) - span * 0.45;
        let u = vec2<f32>(cx, p.y - wy);
        let arch = max(abs(u.x) - 0.24, abs(u.y) - 0.4);
        let top = length(vec2<f32>(u.x, u.y - 0.4)) - 0.24;
        let w = min(arch, max(top, -u.y + 0.4));
        g = max(g, 1.0 - smoothstep(-0.02, 0.02, w));
        // Muntins.
        g = g * (1.0 - 0.7 * (1.0 - smoothstep(0.0, 0.02, abs(u.x))) * step(w, 0.0));
    }
    return g;
}

// ---------------------------------------------------------------- the iconostasis

// The gilded screen on the nave's east wall, in its own plane: `uv` is
// (across, up) in metres from its foot's centre. Returns (gold relief
// height, colour) as vec4.
fn iconostasis(uv: vec2<f32>, width: f32, height: f32) -> vec4<f32> {
    let gold = vec3<f32>(1.0, 0.72, 0.3);
    if (abs(uv.x) > width || uv.y > height || uv.y < 0.0) {
        return vec4<f32>(0.0, -1.0, 0.0, 0.0);
    }
    // Tiers: the festal row, the Deesis, the prophets, from the ground
    // row of the Royal Doors and the great icons.
    var row_h = array<f32, 4>(2.1, 0.95, 0.85, 0.75);
    var y0 = 0.25;
    var row = -1;
    var rh = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        if (row < 0 && uv.y >= y0 && uv.y < y0 + row_h[k]) {
            row = k;
            rh = row_h[k];
        }
        if (row < 0) {
            y0 = y0 + row_h[k];
        }
    }
    if (row < 0) {
        // Above: the crowning cross on a gilded crest; below: the plinth.
        let crest = 0.5 + 0.5 * cos(uv.x * 9.0) * cos(uv.y * 9.0);
        return vec4<f32>(0.25 * crest, gold * (0.5 + 0.4 * crest));
    }
    var cols_of = array<f32, 4>(5.0, 7.0, 9.0, 11.0);
    let cols = cols_of[row];
    let cw = 2.0 * width / cols;
    let cx = (uv.x + width) / cw;
    let ci = floor(cx);
    let lx = (fract(cx) - 0.5) * cw;
    let ly = uv.y - y0;
    // The arch of each panel.
    let inner_w = cw * 0.5 - 0.07;
    let spring = rh - inner_w - 0.08;
    let in_rect = abs(lx) < inner_w && ly > 0.07 && ly < spring;
    let in_arch = ly >= spring && length(vec2<f32>(lx, ly - spring)) < inner_w;
    let inside = in_rect || in_arch;
    if (!inside) {
        // The carved, gilded frame: grapevine scrolls.
        let vine = sin(uv.x * 22.0 + sin(uv.y * 18.0) * 2.0) * sin(uv.y * 22.0 + cos(uv.x * 15.0) * 2.0);
        let grapes = smoothstep(0.75, 0.95, abs(vine));
        let h = 0.35 + 0.35 * vine + 0.3 * grapes;
        return vec4<f32>(h, gold * (0.55 + 0.45 * h));
    }
    // The Royal Doors: an openwork lattice of gilded vine round two
    // medallions.
    let centre = i32(ci) == i32(cols * 0.5);
    if (row == 0 && centre) {
        let m = vec2<f32>(lx, ly - rh * 0.62);
        let med = length(m) < 0.22 || length(vec2<f32>(lx, ly - rh * 0.28)) < 0.18;
        let lattice = abs(sin(lx * 30.0 + ly * 18.0) * sin(lx * 30.0 - ly * 18.0));
        if (med) {
            return vec4<f32>(0.1, vec3<f32>(0.55, 0.12, 0.08) + gold * 0.25);
        }
        return vec4<f32>(0.2 + 0.5 * lattice, gold * (0.25 + 0.8 * lattice));
    }
    // An icon: a gold ground, a saint in a robe, a nimbus with rays.
    let s = hash21(vec2<f32>(ci, f32(row)));
    let robe = mix(vec3<f32>(0.55, 0.08, 0.06), vec3<f32>(0.08, 0.16, 0.45), step(0.5, s));
    let mantle = mix(vec3<f32>(0.1, 0.3, 0.16), vec3<f32>(0.5, 0.15, 0.05), step(0.3, fract(s * 7.0)));
    let figure_h = (spring + inner_w) * 0.88;
    let head = vec2<f32>(0.0, figure_h * 0.8);
    let hr = inner_w * 0.28;
    let to_head = vec2<f32>(lx, ly) - head;
    let nimbus = length(to_head);
    var col = gold * 0.75;
    var h = 0.1;
    // The geometric halo: a disc, a ring and rays.
    let rays = 0.5 + 0.5 * cos(atan2(to_head.y, to_head.x) * 16.0);
    if (nimbus < hr * 1.9) {
        col = gold * (0.95 + 0.25 * rays);
        h = 0.3 + 0.15 * rays;
        if (abs(nimbus - hr * 1.75) < hr * 0.08) {
            h = 0.5;
        }
    }
    if (nimbus < hr) {
        col = vec3<f32>(0.62, 0.42, 0.28) * (0.8 + 0.2 * smoothstep(hr, 0.0, nimbus));
        h = 0.15;
    }
    // The robe: a tapering body under the head.
    let by = ly / max(figure_h * 0.72, 0.01);
    let bw = inner_w * (0.32 + 0.3 * by);
    if (by > 0.0 && by < 1.0 && abs(lx) < bw * (1.2 - by * 0.5)) {
        col = mix(robe, mantle, step(0.0, lx * (1.0 - 2.0 * step(0.5, s)) + by * 0.2 - 0.05));
        col = col * (0.8 + 0.2 * sin(lx * 80.0 + by * 6.0));
        h = 0.12;
    }
    return vec4<f32>(h, col);
}

// ---------------------------------------------------------------- shading

fn shade_inside(p: vec3<f32>, n: vec3<f32>, rd: vec3<f32>, m: f32, t: f32) -> vec3<f32> {
    let a = nave_a();
    let b = nave_b();
    let q = p.xz - a.xy;
    var alb = logs_col(p, true);
    var emit = vec3<f32>(0.0);
    var spec = 0.0;
    var nn = n;
    let tt = eng.clock.x;
    let pulse = 1.0 + 0.35 * P.pulse.z + 0.25 * P.pulse.y;
    // The iconostasis: the inner face of the east wall.
    if (m == M_LOGS && n.x < -0.6 && q.x > a.z - 0.4) {
        let uv = vec2<f32>(q.y, p.y);
        let ic = iconostasis(uv, a.w - 0.25, b.x - 0.05);
        if (ic.y >= 0.0) {
            alb = ic.yzw;
            spec = sat(ic.x * 1.4);
            // Relief: bend the normal along the carving.
            let e = 0.01;
            let hx = iconostasis(uv + vec2<f32>(e, 0.0), a.w - 0.25, b.x - 0.05).x - ic.x;
            let hy = iconostasis(uv + vec2<f32>(0.0, e), a.w - 0.25, b.x - 0.05).x - ic.x;
            nn = normalize(n + vec3<f32>(0.0, -hy, -hx) * 3.0);
        }
    }
    // The painted heaven: the ceiling deep blue with gilded stars.
    if (n.y < -0.6 && p.y > b.x - 0.3) {
        let sp = p.xz * 2.2;
        let cell = floor(sp);
        let f = fract(sp) - 0.5;
        let star = smoothstep(0.12, 0.0, length(f + (vec2<f32>(hash21(cell), hash21(cell + 2.0)) - 0.5) * 0.5)) * step(0.55, hash21(cell + 9.0));
        alb = mix(vec3<f32>(0.03, 0.06, 0.2), vec3<f32>(1.0, 0.75, 0.3), star);
        spec = star;
    }
    if (m == M_GROUND || (m == M_STONE && n.y > 0.5)) {
        let plank = fract(p.z * 3.0);
        alb = vec3<f32>(0.3, 0.18, 0.09) * (0.7 + 0.3 * smoothstep(0.0, 0.05, plank)) * (0.85 + 0.3 * hash21(vec2<f32>(floor(p.z * 3.0), floor(p.x * 0.5))));
    }
    if (m == M_WAX) {
        alb = vec3<f32>(0.9, 0.7, 0.35);
        emit = vec3<f32>(0.6, 0.3, 0.08) * smoothstep(0.9, 1.3, p.y);
    }
    if (m == M_GOLD || m == M_BRONZE) {
        alb = vec3<f32>(1.0, 0.72, 0.3);
        spec = 1.0;
    }
    // Candlelight: the two stands, flickering, and a glow from the screen.
    var light = vec3<f32>(0.0);
    for (var s = 0; s < 2; s = s + 1) {
        let lp = stand(s) + vec3<f32>(0.0, 1.35, 0.0);
        let l = lp - p;
        let d2 = dot(l, l);
        let fl = 0.85 + 0.15 * sin(tt * 13.0 + f32(s) * 2.0) * sin(tt * 7.3 + f32(s));
        light = light + vec3<f32>(2.6, 1.3, 0.45) * fl * sat(dot(nn, normalize(l))) / (1.0 + d2 * 0.9) * pulse;
    }
    // Daylight through the south windows, and the warm ambient.
    let sun = normalize(vec3<f32>(-0.3, 0.75, 0.55));
    light = light + vec3<f32>(0.9, 0.7, 0.45) * sat(dot(nn, sun)) * 0.25;
    let amb = vec3<f32>(0.16, 0.1, 0.06) * (0.6 + 0.4 * nn.y) + vec3<f32>(0.06, 0.04, 0.02);
    let occ = ao(p, n);
    var c = alb * (light + amb * occ);
    // Gold: the candlelight mirrored in the leaf.
    if (spec > 0.0) {
        let rf = reflect(rd, nn);
        var gl = vec3<f32>(0.0);
        for (var s = 0; s < 2; s = s + 1) {
            let lp = stand(s) + vec3<f32>(0.0, 1.35, 0.0);
            let l = normalize(lp - p);
            gl = gl + vec3<f32>(3.0, 1.9, 0.8) * pow(sat(dot(rf, l)), 12.0);
        }
        let fres = 0.4 + 0.6 * pow(1.0 - sat(dot(-rd, nn)), 3.0);
        c = c + vec3<f32>(1.0, 0.72, 0.3) * spec * (gl * 0.6 + vec3<f32>(0.5, 0.33, 0.12) * fres) * pulse * occ;
    }
    return c + emit;
}

fn shade_outside(p: vec3<f32>, n: vec3<f32>, rd: vec3<f32>, m: f32, t: f32) -> vec3<f32> {
    let tod = P.look.x;
    let night = sat(tod - 1.0);
    let sun = eng.sun.xyz;
    var alb = vec3<f32>(0.1);
    var spec = 0.0;
    var rough = 1.0;
    if (m == M_GROUND) {
        let g = gnoise(p * 0.3) * 0.5 + 0.5;
        alb = mix(vec3<f32>(0.07, 0.1, 0.04), vec3<f32>(0.16, 0.17, 0.07), g);
    } else if (m == M_LOGS) {
        alb = logs_col(p, false);
    } else if (m == M_SHINGLE) {
        alb = shingle_col(p, n);
    } else if (m == M_GOLD) {
        alb = vec3<f32>(1.0, 0.74, 0.32);
        spec = 1.0;
        rough = 0.2;
    } else if (m == M_SPRUCE) {
        alb = vec3<f32>(0.03, 0.065, 0.04) * (0.7 + 0.6 * hash13(floor(p * 3.0)));
    } else if (m == M_BRONZE) {
        alb = vec3<f32>(0.75, 0.5, 0.25);
        spec = 0.8;
        rough = 0.35;
    } else if (m == M_STONE) {
        alb = vec3<f32>(0.25, 0.24, 0.22) * (0.7 + 0.3 * gnoise(p * 4.0));
    }
    // Snow on what faces up.
    let cover = P.look.y * smoothstep(0.35, 0.75, n.y + 0.15 * gnoise(p * 2.0));
    if (m != M_GOLD) {
        alb = mix(alb, vec3<f32>(0.82, 0.86, 0.95), cover);
    }
    let dif = sat(dot(n, sun));
    let sh = select(1.0, shadow(p + n * 0.02, sun, 60.0), dif > 0.0);
    let occ = ao(p, n);
    let sky = sky_colour(normalize(vec3<f32>(n.x, max(n.y, 0.0) + 0.3, n.z)));
    var c = alb * (sun_colour() * dif * sh + sky * 0.55 * occ * (0.6 + 0.4 * n.y) + vec3<f32>(0.02, 0.018, 0.015) * occ);
    // Metal: the sky and the sun in it.
    if (spec > 0.0) {
        let rf = reflect(rd, n);
        let env = sky_colour(normalize(vec3<f32>(rf.x, abs(rf.y), rf.z)));
        let hl = pow(sat(dot(rf, sun)), mix(400.0, 30.0, rough)) * sh;
        let fres = 0.5 + 0.5 * pow(1.0 - sat(dot(-rd, n)), 4.0);
        c = c * 0.3 + alb * (env * fres + sun_colour() * hl * 6.0 * (1.0 + 2.0 * P.extra.z));
    }
    // Night: the candles in the windows, and their spill on the snow.
    let lit = P.look.w;
    if (lit > 0.0) {
        if (m == M_LOGS) {
            let w = window_glow(p);
            c = mix(c, vec3<f32>(3.2, 1.6, 0.5) * lit * (0.9 + 0.1 * sin(eng.clock.x * 9.0 + p.x)), w);
        }
        let near = church(p).x;
        let spill = exp(-near * 0.45) * lit;
        c = c + alb * vec3<f32>(1.0, 0.5, 0.18) * spill * 0.5 * occ;
    }
    return c;
}

// Haze along the view, by time of day.
fn fog(c: vec3<f32>, rd: vec3<f32>, t: f32) -> vec3<f32> {
    let k = 0.0009 + 0.0035 * P.look.z;
    let f = 1.0 - exp(-t * k);
    return mix(c, sky_colour(normalize(vec3<f32>(rd.x, max(rd.y, 0.02), rd.z))) * 0.9, f);
}

// God rays: light scattered off the haze where the church does not
// shadow it (marched against the church alone).
fn god_rays(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    let amt = P.extra.y;
    if (amt <= 0.0) {
        return vec3<f32>(0.0);
    }
    let sun = eng.sun.xyz;
    let mu = dot(rd, sun);
    let phase = 0.25 + 1.6 * pow(sat(mu), 8.0);
    var acc = 0.0;
    let n = 20;
    let len = min(tmax, 70.0);
    let j = hash21(rd.xy * 913.0 + eng.clock.x);
    for (var i = 0; i < n; i = i + 1) {
        let t = len * (f32(i) + j) / f32(n);
        let p = ro + rd * t;
        acc = acc + church_shadow(p, sun) * exp(-max(p.y, 0.0) * 0.04);
    }
    return sun_colour() * acc / f32(n) * phase * amt * len * 0.006;
}

// Incense: golden shafts from the south windows, curling.
fn incense(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    let amt = P.extra.x;
    if (amt <= 0.0) {
        return vec3<f32>(0.0);
    }
    let a = nave_a();
    let b = nave_b();
    let dir = normalize(vec3<f32>(0.25, -0.72, -0.62));
    var acc = 0.0;
    let n = 28;
    let len = min(tmax, 14.0);
    let j = hash21(rd.xy * 517.0 + eng.clock.x);
    for (var i = 0; i < n; i = i + 1) {
        let t = len * (f32(i) + j) / f32(n);
        let p = ro + rd * t;
        var d = 0.0;
        for (var k = 0; k < 2; k = k + 1) {
            let w = vec3<f32>(a.x - 1.2 + 2.4 * f32(k), b.x * 0.8, a.y + a.w);
            let v = p - w;
            let along = dot(v, dir);
            let off = length(v - dir * along);
            d = d + exp(-off * off * 5.0) * step(0.0, along);
        }
        let curl = 0.55 + 0.45 * gnoise(p * 1.7 + vec3<f32>(0.0, -eng.clock.x * 0.25, eng.clock.x * 0.1));
        acc = acc + d * curl;
    }
    let pulse = 1.0 + 0.6 * P.pulse.z;
    return vec3<f32>(1.0, 0.68, 0.3) * acc / f32(n) * len * 0.09 * amt * pulse;
}

// The candle flames, seen directly: a glow round each.
fn flames(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let tt = eng.clock.x;
    for (var k = 0; k < 10; k = k + 1) {
        let f = flame(k) + vec3<f32>(0.006 * sin(tt * 11.0 + f32(k)), 0.0, 0.0);
        let t = dot(f - ro, rd);
        if (t < 0.0 || t > tmax + 0.05) {
            continue;
        }
        let d = length(ro + rd * t - f);
        let fl = 0.8 + 0.2 * sin(tt * 17.0 + f32(k) * 3.1);
        // A flame: tight and white-gold in the core, a soft halo.
        c = c + vec3<f32>(3.5, 2.0, 0.7) * fl * (exp(-d * d * 9000.0) * 6.0 + 0.012 / (0.002 + d * d * 8.0) * 0.06);
    }
    return c;
}

// The great bell's golden rings, expanding shells of light.
fn rings(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let centre = vec3<f32>(BELFRY.x, BELFRY.z - 0.5, BELFRY.y);
    for (var k = 0; k < 4; k = k + 1) {
        let age = P.rings[k];
        if (age > 7.0) {
            continue;
        }
        let r = 1.0 + age * 11.0;
        let oc = ro - centre;
        let b = dot(oc, rd);
        let cc = dot(oc, oc) - r * r;
        let disc = b * b - cc;
        if (disc <= 0.0) {
            continue;
        }
        let s = sqrt(disc);
        let strength = exp(-age * 0.55) * smoothstep(0.0, 0.15, age);
        for (var e = 0; e < 2; e = e + 1) {
            let t = -b + select(-s, s, e == 1);
            if (t > 0.0 && t < tmax) {
                let p = ro + rd * t;
                let n = normalize(p - centre);
                let graze = 1.0 / (abs(dot(rd, n)) + 0.06);
                // Bands, as from the bell's own partials.
                let band = 0.6 + 0.4 * sin(n.y * 30.0 - age * 4.0);
                c = c + vec3<f32>(1.6, 0.95, 0.35) * strength * min(graze, 9.0) * band * 0.11;
            }
        }
    }
    return c;
}

@fragment
fn fs_world(in: FOut) -> SceneOut {
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    let inside = P.scene.x > 0.5;
    let tmax = select(900.0, 40.0, inside);
    let h = march(ro, rd, tmax);
    var o: SceneOut;
    var c = vec3<f32>(0.0);
    var alpha = 1.0;
    if (h.ok) {
        let p = ro + rd * h.t;
        let n = normal(p, h.t);
        if (inside) {
            c = shade_inside(p, n, rd, h.m, h.t);
        } else {
            c = fog(shade_outside(p, n, rd, h.m, h.t), rd, h.t);
        }
        o.depth = depth_of(p);
    } else {
        let sky = sky_colour(rd);
        let r = ridges(rd, sky);
        c = r.xyz;
        // Stars show through the clear night sky above the ridges.
        alpha = 1.0 - sat(P.look.x - 1.0) * (1.0 - r.w) * sat(rd.y * 6.0);
        o.depth = 1.0;
    }
    let tt = select(h.t, 1e4, !h.ok);
    if (inside) {
        c = c + incense(ro, rd, tt) + flames(ro, rd, tt);
    } else {
        c = c + god_rays(ro, rd, tt) + rings(ro, rd, tt);
    }
    o.colour = vec4<f32>(max(c, vec3<f32>(0.0)) * alpha, alpha);
    return o;
}
