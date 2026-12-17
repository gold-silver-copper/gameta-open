// Scene 06 (enzym): four enzymes (s06.rs) with their active-site pockets,
// which close round a bound substrate (induced fit). Substrates green,
// products magenta. Lower right the live Michaelis-Menten plot: each dot
// the measured rate per enzyme (over 2 s) against [S]; the dashed line
// kcat, the rate it can never pass.

fn q06_enz(p: vec3<f32>, c: vec3<f32>, d: vec3<f32>, bound: f32) -> f32 {
    let q = p - c;
    var s = length(q) - 1.5 + 0.06 * sin(q.x * 5.0) * sin(q.y * 4.0) * sin(q.z * 4.5);
    // the pocket narrows while it holds a substrate
    let pocket = length(q - d * 1.55) - mix(0.72, 0.42, bound);
    s = max(s, -pocket);
    return s;
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var d = 1e3;
    for (var j = 0; j < 4; j++) {
        let o = 900 + j * 7;
        let c = vec3<f32>(D(o), D(o + 1), D(o + 2));
        let b = length(p - c) - 1.7;
        if (b > d) { continue; }
        d = min(d, q06_enz(p, c, vec3<f32>(D(o + 3), D(o + 4), D(o + 5)), D(o + 6)));
    }
    return U2(d, 4.0);
}

fn look_06() -> Look {
    let a = 0.4 + T * 0.05;
    var l = q00_look(vec3<f32>(6.2 * sin(a), 3.0, 6.2 * cos(a)), vec3<f32>(0.4, 0.6, 0.0), vec3<f32>(0.03, 0.07, 0.08), vec3<f32>(0.0, 0.01, 0.015));
    l.fov = 1.15;
    return l;
}

// The screen position of a ray, in the units render() builds rays from.
fn q06_uv(rd: vec3<f32>, l: Look) -> vec2<f32> {
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let k = 0.5 / tan(l.fov * 0.5);
    return vec2<f32>(dot(rd, rt), dot(rd, up)) / dot(rd, fw) * k;
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    for (var i = 0; i < 160; i++) {
        let c = vec3<f32>(D(i * 4), D(i * 4 + 1), D(i * 4 + 2));
        if (q00_near(ro, rd, c) > 0.4) { continue; }
        let k = D(i * 4 + 3);
        if (k < 0.5) {
            q00_sph(ro, rd, c, 0.26, vec3<f32>(0.3, 0.9, 0.35), 0.15);
        } else if (k < 1.5) {
            q00_sph(ro, rd, c, 0.2, vec3<f32>(1.0, 0.35, 0.8), 0.3);
        } else {
            q00_sph(ro, rd, c, 0.26, vec3<f32>(0.5, 1.0, 0.5), 0.6);
        }
    }
    for (var j = 0; j < 4; j++) {
        let o = 900 + j * 7;
        let site = vec3<f32>(D(o), D(o + 1), D(o + 2)) + vec3<f32>(D(o + 3), D(o + 4), D(o + 5)) * 1.5;
        q00_glow(ro, rd, site, 0.35, vec3<f32>(0.3, 1.0, 0.6) * (0.25 + D(o + 6)));
    }
    var v = q00_end(rd, vec3<f32>(0.0, 0.02, 0.025), 0.05);
    // the plot
    let uv = q06_uv(rd, look_06());
    let o = vec2<f32>(0.38, -0.43);
    let sz = vec2<f32>(0.46, 0.3);
    let q = (uv - o) / sz;
    if (q.x > -0.05 && q.x < 1.05 && q.y > -0.08 && q.y < 1.08) {
        let px = 1.0 / (u.res.y * sz.y);
        var c = vec3<f32>(0.0);
        var a = 0.8;
        if (abs(q.x + 0.05) < px * 1.5 || abs(q.x - 1.05) < px * 1.5 || abs(q.y + 0.08) < px * 1.5 || abs(q.y - 1.08) < px * 1.5) { c = vec3<f32>(0.3, 0.5, 0.5); a = 1.0; }
        // axes
        let ax = min(abs(q.x), abs(q.y));
        if ((abs(q.x) < px * 1.5 && q.y > 0.0) || (abs(q.y) < px * 1.5 && q.x > 0.0)) { c = vec3<f32>(0.7); a = 1.0; }
        // kcat, dashed
        if (abs(q.y - 0.8) < px * 1.2 && fract(q.x * 20.0) < 0.5) { c = vec3<f32>(1.0, 0.6, 0.3); a = 1.0; }
        let n = i32(D(1000));
        for (var k = 0; k < 60; k++) {
            if (k >= n) { break; }
            let pt = vec2<f32>(D(1001 + k * 2), D(1002 + k * 2) * 0.8);
            let d = length((q - pt) * vec2<f32>(sz.x / sz.y, 1.0));
            let r = select(0.025, 0.045, k == 0);
            if (d < r) { c = select(vec3<f32>(0.4, 1.0, 0.5), vec3<f32>(1.0), k == 0); a = 1.0; }
        }
        v = vec4<f32>(v.rgb * (1.0 - a) + c * a, max(v.a, a));
        v = vec4<f32>(v.rgb, v.a);
        if (a < 0.6) {
            // the panel shows the world dimmed behind it
            v = vec4<f32>(v.rgb, max(v.a, 0.0));
        }
    }
    return v;
}
