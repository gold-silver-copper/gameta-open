// Black smokers on a sulphide mound, as at TAG: knobbly chimneys venting
// water at 360 C that the pressure keeps from boiling, its dissolved
// metals precipitating into black smoke; swarms of shrimp on the walls
// (the swarm pass). Only the submersible's floodlights and a dull glow at
// the orifices light it.
// Units are metres, the mound's foot at y = 0.
// a: smoke, unused, lamps, unused

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::noise::{gnoise, fbm};
import package::engine::view::eng;
import package::base::{P, FOut, SceneOut, full, ray_dir, depth_of, scene_out, transmit};
import package::surface::vnoise2;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

const N_CHIMNEYS: i32 = 5;

// Chimney k: base xz, height, base radius.
fn chimney(k: i32) -> vec4<f32> {
    var c = array<vec4<f32>, 5>(
        vec4<f32>(0.0, 0.0, 12.0, 1.3),
        vec4<f32>(7.5, -5.0, 7.0, 0.9),
        vec4<f32>(-6.0, 4.0, 9.0, 1.0),
        vec4<f32>(3.5, 8.5, 5.0, 0.7),
        vec4<f32>(-8.5, -7.0, 6.0, 0.8));
    return c[k];
}

// The mound's broad shape, and its rubble.
fn mound_base(xz: vec2<f32>) -> f32 {
    return 3.2 * exp(-dot(xz, xz) / 260.0);
}

// 2D value-noise fbm: the rubble only needs a heightfield, and this is
// a quarter of the cost of 3D gradient noise.
fn fbm2(p0: vec2<f32>, octaves: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < octaves; i = i + 1) {
        s = s + a * vnoise2(p);
        p = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * p + vec2<f32>(3.1, 7.7);
        a = a * 0.5;
    }
    return s;
}

fn mound(xz: vec2<f32>) -> f32 {
    let rough = fbm2(xz * 0.35, 3) * 0.75 + vnoise2(xz * 1.7 + 2.0) * 0.08;
    return mound_base(xz) + rough;
}

struct Hit {
    d: f32,
    mat: f32,   // 0 floor, 1 chimney
    k: f32,     // which chimney
};

fn vent_sdf(p: vec3<f32>) -> Hit {
    var h: Hit;
    // Well above the floor its smooth shape bounds it; only near it pay
    // for the rubble.
    let above = p.y - mound_base(p.xz);
    if (above > 1.2) {
        h.d = (above - 0.9) * 0.6;
    } else {
        h.d = (p.y - mound(p.xz)) * 0.6;
    }
    h.mat = 0.0;
    h.k = 0.0;
    for (var k = 0; k < N_CHIMNEYS; k = k + 1) {
        let ch = chimney(k);
        let q = p - vec3<f32>(ch.x, mound_base(ch.xy) - 0.5, ch.y);
        let hh = ch.z;
        let y = clamp(q.y / hh, 0.0, 1.0);
        let r = mix(ch.w, ch.w * 0.32, y);
        // A plain cone first; only near it pay for the sulphide knobs and
        // the ledges (flanges) here and there.
        var radial = length(q.xz) - r;
        if (radial < 0.6) {
            let knob = gnoise(q * 1.8 + f32(k) * 7.0) * 0.18 + gnoise(q * 5.0) * 0.05;
            let flange = smoothstep(0.08, 0.0, abs(fract(q.y * 0.42 + f32(k) * 0.3) - 0.5) - 0.42) * 0.25 * (1.0 - y);
            radial = radial - knob - flange;
        } else {
            radial = radial - 0.25;
        }
        let cap = max(radial, max(q.y - hh, -q.y - 1.0));
        if (cap < h.d) {
            h.d = cap;
            h.mat = 1.0;
            h.k = f32(k);
        }
    }
    return h;
}

// The gradient from four samples on a tetrahedron (not six).
fn vent_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.01;
    let k = vec2<f32>(1.0, -1.0);
    return normalize(
        k.xyy * vent_sdf(p + k.xyy * e).d + k.yyx * vent_sdf(p + k.yyx * e).d +
        k.yxy * vent_sdf(p + k.yxy * e).d + k.xxx * vent_sdf(p + k.xxx * e).d);
}

// The top of chimney k, where the smoke leaves it.
fn vent_top(k: i32) -> vec3<f32> {
    let ch = chimney(k);
    return vec3<f32>(ch.x, mound_base(ch.xy) - 0.5 + ch.z, ch.y);
}

// Smoke: rising, widening, bending in the bottom current, churned. Returns
// the density and the vents' red glow on it, in one pass over the chimneys.
fn smoke(p: vec3<f32>) -> vec2<f32> {
    let t = eng.clock.x;
    var d = 0.0;
    var hot = 0.0;
    for (var k = 0; k < N_CHIMNEYS; k = k + 1) {
        let ch = chimney(k);
        let q = p - vent_top(k);
        if (q.y > -0.3 && q.y < 45.0) {
            let drift = 0.012 * q.y * q.y;
            let r = ch.w * 0.32 + q.y * 0.22;
            let off = vec2<f32>(q.x - drift, q.z);
            let radial = dot(off, off) / (r * r);
            if (radial < 3.0) {
                let n = fbm(vec3<f32>(p.x * 0.7 - drift * 0.5, p.y * 0.7 - t * 1.6, p.z * 0.7) + f32(k) * 3.0, 2);
                d = d + exp(-radial * 1.6) * sat(0.55 + n) * (1.0 + 2.0 * exp(-q.y * 0.6)) * ch.w;
            }
        }
        hot = hot + exp(-length(q) * 2.5);
    }
    return vec2<f32>(d, hot);
}

// The submersible's two lamps, a little either side of the camera, white
// light that the water reddens out of with distance.
fn lamps(p: vec3<f32>, n: vec3<f32>, ro: vec3<f32>, fwd: vec3<f32>) -> vec3<f32> {
    let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 2; i = i + 1) {
        let lp = ro + right * (f32(i) * 2.0 - 1.0) * 1.2 + vec3<f32>(0.0, 0.6, 0.0);
        let l = lp - p;
        let dl = length(l);
        let ld = l / dl;
        let cone = smoothstep(0.45, 0.85, dot(-ld, fwd));
        c = c + vec3<f32>(1.0, 0.96, 0.9) * sat(dot(n, ld)) * cone * 50.0 / (dl * dl + 6.0) * transmit(dl * 0.45);
    }
    return c * P.a.z;
}

@fragment
fn fs_vents(in: FOut) -> SceneOut {
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    let fwd = ray_dir(vec2<f32>(0.0, 0.0));
    let t = eng.clock.x;
    var s = 0.05;
    var hit = false;
    var h: Hit;
    for (var i = 0; i < 90; i = i + 1) {
        let p = ro + rd * s;
        h = vent_sdf(p);
        if (h.d < 0.003 * s + 0.002) { hit = true; break; }
        s = s + h.d * 0.9;
        if (s > 120.0) { break; }
    }
    // The water: black, a little blue where the lamps scatter.
    var c = vec3<f32>(0.0, 0.006, 0.012) + vec3<f32>(0.02, 0.05, 0.07) * pow(sat(dot(rd, fwd)), 6.0) * P.a.z;
    var depth = eng.lens.w;
    if (hit) {
        let p = ro + rd * s;
        let n = vent_normal(p);
        var alb = vec3<f32>(0.0);
        if (h.mat < 0.5) {
            // Basalt and sulphide talus, white bacterial mats in patches.
            let mats = smoothstep(0.45, 0.7, fbm2(p.xz * 0.6 + 4.0, 3) + 0.25 * exp(-length(p.xz) * 0.15));
            let grit = 0.6 + 0.4 * vnoise2(p.xz * 9.0) * vnoise2(p.xz * 3.1 + 7.0);
            alb = mix(vec3<f32>(0.07, 0.065, 0.06), vec3<f32>(0.8, 0.76, 0.6), mats * 0.5) * grit;
            alb = mix(alb, vec3<f32>(0.45, 0.2, 0.06), smoothstep(0.2, 0.7, fbm2(p.xz * 2.0 + 1.0, 2)) * 0.5);
        } else {
            // Chimney: black sulphide, rusty iron oxide streaks, white anhydrite up top.
            let ch = chimney(i32(h.k));
            let y = sat((p.y - mound_base(ch.xy)) / ch.z);
            let rust = smoothstep(0.2, 0.7, fbm(p * vec3<f32>(1.5, 0.4, 1.5), 3) + 0.2);
            alb = mix(vec3<f32>(0.05, 0.045, 0.04), vec3<f32>(0.5, 0.24, 0.07), rust * 0.6);
            alb = mix(alb, vec3<f32>(0.7, 0.68, 0.6), smoothstep(0.75, 1.0, y) * 0.5);
        }
        c = alb * lamps(p, n, ro, fwd) + alb * vec3<f32>(0.005, 0.012, 0.02);
        // The orifices glow dull red, too faint for an eye but not for a camera.
        for (var k = 0; k < N_CHIMNEYS; k = k + 1) {
            c = c + vec3<f32>(1.0, 0.3, 0.05) * exp(-length(p - vent_top(k)) * 3.0) * 0.6;
        }
        // Far rock fades into the black water.
        c = mix(c, vec3<f32>(0.0, 0.006, 0.012), 1.0 - exp(-s * 0.035));
        depth = depth_of(p);
    }
    // The plumes, marched through to whatever is behind them; only the
    // stretch of the ray that passes over the field and under the plumes'
    // tops is marched.
    if (P.a.x > 0.0) {
        var u0 = 0.0;
        var u1 = min(s, 70.0);
        // Clip to the slab 0 < y < 60 the plumes live in.
        if (abs(rd.y) > 1e-4) {
            let ya = (0.0 - ro.y) / rd.y;
            let yb = (60.0 - ro.y) / rd.y;
            u0 = max(u0, min(ya, yb));
            u1 = min(u1, max(ya, yb));
        }
        let steps = 16;
        let ds = max(u1 - u0, 0.0) / f32(steps);
        var u = u0 + ds * hash21(in.pos.xy + fract(t) * 7.0);
        var tr = 1.0;
        var add = vec3<f32>(0.0);
        for (var i = 0; i < steps; i = i + 1) {
            if (ds <= 0.0) { break; }
            let q = ro + rd * u;
            let sm = smoke(q);
            let d = sm.x * P.a.x;
            if (d > 0.01) {
                let a = 1.0 - exp(-d * ds * 1.6);
                // Smoke catches the lamps a little, and glows at the vent.
                let lit = vec3<f32>(0.22, 0.2, 0.17) * P.a.z * 2.0 / (1.0 + dot(q - ro, q - ro) * 0.01);
                let hot = vec3<f32>(1.2, 0.35, 0.06) * sm.y * 0.5;
                add = add + tr * a * (lit + hot);
                tr = tr * (1.0 - a);
                if (tr < 0.02) { break; }
            }
            u = u + ds;
        }
        c = c * tr + add;
    }
    return scene_out(c, depth);
}
