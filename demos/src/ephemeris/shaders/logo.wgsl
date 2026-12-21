// The chrome dot-matrix logo, ray marched in front of the camera. Its
// dots fly in from the dark, and its chrome reflects the real sky.

import package::engine::math::sat;
import package::engine::view::eng;
import package::engine::logo::{logo_dots, LOGO_COLS};
import package::common::{V, to_world, ray_view, FOut, full_tri, milky_way};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}

fn logo_sdf(q: vec3<f32>) -> f32 { return logo_dots(q, vec3<f32>(0.4, 0.4, 0.5), 0.16); }

// What chrome sees: the sky around (in the view frame), plus a studio
// horizon and light strips so the metal reads as metal.
fn chrome_env(r: vec3<f32>) -> vec3<f32> {
    let w = to_world(r);
    let sky = milky_way(w) * 2.0;
    let horizon = vec3<f32>(1.8, 1.0, 0.55);
    let zen = vec3<f32>(0.08, 0.2, 0.6);
    var c = mix(horizon, zen, smoothstep(-0.05, 0.5, r.y)) + sky;
    if (r.y < 0.0) {
        let fl = r.xz / max(-r.y, 0.05);
        let gp = abs(fract(fl * 1.5) - 0.5);
        let grid = 1.0 - smoothstep(0.0, 0.05, min(gp.x, gp.y));
        c = mix(horizon * 0.5, vec3<f32>(0.01, 0.01, 0.03), smoothstep(0.0, 0.25, -r.y)) + vec3<f32>(0.3, 0.7, 1.6) * grid * exp(r.y * 4.0);
    }
    let strips = smoothstep(0.04, 0.0, abs(r.y - 0.42)) * 4.0 + smoothstep(0.03, 0.0, abs(r.x - 0.6)) * smoothstep(-0.2, 0.3, r.y) * 2.0;
    return c + vec3<f32>(1.0, 0.97, 0.92) * strips * 2.0;
}

@fragment
fn fs_logo(in: FOut) -> @location(0) vec4<f32> {
    let amt = V.fx.y;
    if (amt <= 0.0) { discard; }
    let rd = ray_view(in.ndc);
    let t = eng.clock.x;
    let yaw = sin(t * 0.45) * 0.3;
    let pitch = sin(t * 0.33) * 0.1;
    // Logo space: x right, y up, z towards the camera; the logo hangs 1.7
    // units ahead.
    let cy = cos(yaw);
    let sy = sin(yaw);
    let cp = cos(pitch);
    let sp = sin(pitch);
    let r1 = vec3<f32>(cy, 0.0, sy);
    let f1 = vec3<f32>(-sy, 0.0, cy);
    let u1 = vec3<f32>(0.0, cp, 0.0) - f1 * sp;
    let f2 = f1 * cp + vec3<f32>(0.0, sp, 0.0);
    let scale = 0.03;
    let centre = vec3<f32>(0.0, 0.1, 1.35);
    let to_l = mat3x3<f32>(vec3<f32>(r1.x, u1.x, -f2.x), vec3<f32>(r1.y, u1.y, -f2.y), vec3<f32>(r1.z, u1.z, -f2.z));
    let o = to_l * (-centre) / scale;
    let d = to_l * rd;
    let hw = LOGO_COLS * 0.5 + 1.0;
    let bmin = vec3<f32>(-hw, -4.5, -42.0);
    let bmax = vec3<f32>(hw, 4.5, 1.0);
    let inv = 1.0 / d;
    let ta = (bmin - o) * inv;
    let tb = (bmax - o) * inv;
    let tn = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), min(ta.z, tb.z));
    let tf = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), max(ta.z, tb.z));
    if (tn > tf || tf < 0.0) { discard; }
    var s = max(tn, 0.0);
    var hit = false;
    for (var i = 0; i < 90; i = i + 1) {
        let h = logo_sdf(o + d * s);
        if (h < 0.002) { hit = true; break; }
        s = s + h * 0.9;
        if (s > tf) { break; }
    }
    if (!hit) { discard; }
    let q = o + d * s;
    let e = 0.004;
    let nl = normalize(vec3<f32>(
        logo_sdf(q + vec3<f32>(e, 0.0, 0.0)) - logo_sdf(q - vec3<f32>(e, 0.0, 0.0)),
        logo_sdf(q + vec3<f32>(0.0, e, 0.0)) - logo_sdf(q - vec3<f32>(0.0, e, 0.0)),
        logo_sdf(q + vec3<f32>(0.0, 0.0, e)) - logo_sdf(q - vec3<f32>(0.0, 0.0, e))));
    let n = normalize(r1 * nl.x + u1 * nl.y - f2 * nl.z);
    let refl = reflect(rd, n);
    let fres = 0.55 + 0.45 * pow(1.0 - sat(dot(n, -rd)), 4.0);
    var c = chrome_env(refl) * fres * vec3<f32>(1.0, 0.98, 1.03);
    c = c + vec3<f32>(1.0, 0.9, 0.7) * pow(sat(dot(refl, normalize(vec3<f32>(-0.4, 0.5, -0.6)))), 60.0) * 6.0;
    c = c + vec3<f32>(0.3, 0.7, 1.5) * pow(1.0 - sat(dot(n, -rd)), 3.0) * (0.6 + V.hits.x);
    return vec4<f32>(c * amt, amt);
}
