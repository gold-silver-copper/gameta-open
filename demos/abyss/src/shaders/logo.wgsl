// The title: ABYSS in chrome dot-matrix blocks hanging over the swell.
// The dots fly in from far behind while it assembles, then it sways with
// the sea and mirrors the sky, the sun and the water below it.

import package::engine::math::sat;
import package::engine::view::eng;
import package::engine::logo::{logo_dots, logo_bit, LOGO_COLS};
import package::base::{P, FOut, full, ray_dir};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

fn logo_sdf(q: vec3<f32>) -> f32 { return logo_dots(q, vec3<f32>(0.46, 0.46, 0.55), 0.12); }

// Distance in the logo's plane from (x, y) to the nearest lit dot, for
// the dark halo that sets the chrome off against a bright sky.
fn logo_dist2(q: vec2<f32>) -> f32 {
    let gx = q.x + LOGO_COLS * 0.5;
    let gy = 3.5 - q.y;
    let cx = i32(floor(gx));
    let cy = i32(floor(gy));
    var d = 9.0;
    for (var dy = -2; dy <= 2; dy = dy + 1) {
        for (var dx = -2; dx <= 2; dx = dx + 1) {
            let col = cx + dx;
            let row = cy + dy;
            if (logo_bit(col, row)) {
                let c = vec2<f32>(f32(col) + 0.5 - LOGO_COLS * 0.5, 3.5 - (f32(row) + 0.5));
                let b = abs(q - c) - vec2<f32>(0.46);
                d = min(d, length(max(b, vec2<f32>(0.0))) + min(max(b.x, b.y), 0.0));
            }
        }
    }
    return d;
}

@fragment
fn fs_logo(in: FOut) -> @location(0) vec4<f32> {
    let amt = P.layers.w;
    if (amt <= 0.0) { discard; }
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    // The logo hangs ahead of the camera, level, rocking with the swell.
    let fwd0 = ray_dir(vec2<f32>(0.0, 0.0));
    let fwd = normalize(vec3<f32>(fwd0.x, 0.0, fwd0.z));
    let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(right, fwd);
    let t = eng.clock.x;
    let yaw = sin(t * 0.45) * 0.25;
    let roll = sin(t * 0.7) * 0.06;
    let r0 = right * cos(yaw) + fwd * sin(yaw);
    let f1 = fwd * cos(yaw) - right * sin(yaw);
    let r1 = r0 * cos(roll) + up * sin(roll);
    let u1 = up * cos(roll) - r0 * sin(roll);
    let scale = 0.11;
    let center = ro + fwd * 6.0 + vec3<f32>(0.0, 0.9 + sin(t * 0.7) * 0.1, 0.0);
    let to_l = mat3x3<f32>(vec3<f32>(r1.x, u1.x, -f1.x), vec3<f32>(r1.y, u1.y, -f1.y), vec3<f32>(r1.z, u1.z, -f1.z));
    let o = to_l * (ro - center) / scale;
    let d = to_l * rd;
    let bmin = vec3<f32>(-18.5, -7.5, -42.0);
    let bmax = vec3<f32>(18.5, 7.5, 1.0);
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
    if (!hit) {
        // A smoky dark halo just behind the letters once they have landed.
        let zp = -0.8;
        if (abs(d.z) < 1e-4) { discard; }
        let tp = (zp - o.z) / d.z;
        if (tp < 0.0) { discard; }
        let qp = o + d * tp;
        let dd = logo_dist2(qp.xy);
        let landed = smoothstep(0.75, 1.0, amt);
        let shadow = pow(sat(1.0 - dd / 2.2), 1.5) * 0.9 * landed;
        if (shadow < 0.004) { discard; }
        return vec4<f32>(vec3<f32>(0.0, 0.004, 0.012) * shadow, shadow);
    }
    let q = o + d * s;
    let e = 0.004;
    let nl = normalize(vec3<f32>(
        logo_sdf(q + vec3<f32>(e, 0.0, 0.0)) - logo_sdf(q - vec3<f32>(e, 0.0, 0.0)),
        logo_sdf(q + vec3<f32>(0.0, e, 0.0)) - logo_sdf(q - vec3<f32>(0.0, e, 0.0)),
        logo_sdf(q + vec3<f32>(0.0, 0.0, e)) - logo_sdf(q - vec3<f32>(0.0, 0.0, e))));
    let n = normalize(r1 * nl.x + u1 * nl.y - f1 * nl.z);
    let refl = reflect(rd, n);
    let sun = normalize(eng.sun.xyz);
    // Chrome, the demoscene way: a horizon runs across every letter. Above
    // it the reflection of a deep blue sky that whitens towards the line;
    // at it a hard bright edge; below it the dark sea, warming to a
    // sunlit brown at the bottom. The letter's own height tilts the
    // reflection so the line sits a little above the middle of each row.
    let h = refl.y * 0.6 + q.y * 0.16 - 0.06;
    var env: vec3<f32>;
    if (h > 0.0) {
        env = mix(vec3<f32>(0.75, 0.82, 0.9), vec3<f32>(0.02, 0.1, 0.45), pow(sat(h * 6.0), 0.4));
    } else {
        env = mix(vec3<f32>(0.01, 0.02, 0.05), vec3<f32>(0.55, 0.32, 0.14), pow(sat(-h * 2.2), 1.6));
        env = env + vec3<f32>(0.9, 0.75, 0.6) * exp(h * 60.0) * 0.5;
    }
    let fres = 0.75 + 0.25 * pow(1.0 - sat(dot(n, -rd)), 4.0);
    var c = env * fres * 1.25;
    c = c + vec3<f32>(1.0, 0.92, 0.78) * pow(sat(dot(refl, sun)), 60.0) * 4.0;
    // A cyan rim that breathes with the kick.
    c = c + vec3<f32>(0.1, 0.6, 1.2) * pow(1.0 - sat(dot(n, -rd)), 3.0) * (0.4 + P.hits.z);
    return vec4<f32>(c * amt, amt);
}
