// Scene 07 (zyklotron): two copper dees, open on top, on the iron pole of
// the magnet (s07.rs). The proton is a white spark; behind it its path,
// each half-turn the circle the sim recorded, brightest where it is now.
// The gap glows with the alternating field: orange pushing right, blue
// pushing left, flipping every half-turn in step with the proton.

fn n07_dee(p: vec3<f32>, s: f32) -> f32 {
    let q = p - vec3<f32>(0.0, -0.05, 0.0);
    var d = max(sd_cyl(q, 2.5, 0.16), -sd_cyl(q - vec3<f32>(0.0, 0.05, 0.0), 2.46, 0.17));
    d = max(d, -(s * p.x - 0.1));
    // the straight edge at the gap: a lip with a slot for the beam
    let lip = max(sd_box(vec3<f32>(s * p.x - 0.115, q.y, q.z), vec3<f32>(0.015, 0.16, 2.5)), sd_cyl(q, 2.5, 0.16));
    let slot = sd_box(vec3<f32>(s * p.x - 0.115, q.y - 0.05, q.z), vec3<f32>(0.03, 0.05, 2.3));
    return min(d, max(lip, -slot));
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    var r = U2(p.y + 2.0, 2.0);
    r = un(r, U2(sd_cyl(p - vec3<f32>(0.0, -0.55, 0.0), 2.9, 0.3), 6.0));
    r = un(r, U2(sd_rbox(p - vec3<f32>(0.0, -1.35, 0.0), vec3<f32>(3.4, 0.5, 1.6), 0.05), 6.0));
    r = un(r, U2(sd_rbox(p - vec3<f32>(0.0, 0.0, -3.4), vec3<f32>(3.4, 1.8, 0.4), 0.05), 6.0));
    if (abs(p.y) < 0.3 && length(p.xz) < 2.6) {
        r = un(r, U2(n07_dee(p, 1.0), 5.0));
        r = un(r, U2(n07_dee(p, -1.0), 5.0));
    } else {
        r = un(r, U2(max(sd_cyl(p - vec3<f32>(0.0, -0.05, 0.0), 2.5, 0.16), 0.2), 5.0));
    }
    // the RF feeds
    r = un(r, U2(sd_capsule(p, vec3<f32>(1.3, 0.1, 2.5), vec3<f32>(1.3, 0.1, 3.6), 0.05), 1.0));
    r = un(r, U2(sd_capsule(p, vec3<f32>(-1.3, 0.1, 2.5), vec3<f32>(-1.3, 0.1, 3.6), 0.05), 1.0));
    return r;
}

fn look_07() -> Look {
    let a = 0.2 * sin(T * 0.08) + 0.15;
    let k = smoothstep(0.0, 18.0, T);
    let r = mix(4.4, 5.8, k);
    var l = look_default(vec3<f32>(r * sin(a), mix(3.4, 4.6, k), r * cos(a)), vec3<f32>(0.0, -0.1, 0.1));
    l.fov = 1.05;
    l.top = vec3<f32>(0.04, 0.035, 0.03);
    l.bottom = vec3<f32>(0.005);
    return l;
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let h = n00_floor(ro, rd, 0.0, tmax + 0.3);
    let n = i32(D(4));
    let pp = vec2<f32>(D(0), D(1));
    if (h.z > 0.0) {
        let q = h.xy;
        if (length(q) < 2.6) {
            for (var i = 0; i < 60; i++) {
                if (i >= n) { break; }
                let b = 16 + i * 8;
                let cc = vec2<f32>(D(b), D(b + 1));
                let r = D(b + 2);
                let e = vec2<f32>(D(b + 3), D(b + 4));
                let s = D(b + 5);
                let age = f32(n - 1 - i);
                let lum = 0.25 + 1.2 * exp(-age * 0.25);
                var on = s * q.x > 0.03;
                if (i == n - 1) {
                    // the half-turn in progress: only as far as the proton
                    let a0 = atan2(e.y - cc.y, e.x - cc.x);
                    let sw = fract((atan2(q.y - cc.y, q.x - cc.x) - a0) / TAU);
                    let now = fract((atan2(pp.y - cc.y, pp.x - cc.x) - a0) / TAU);
                    on = on && sw <= now;
                }
                if (on) {
                    let d = abs(length(q - cc) - r);
                    c += vec3<f32>(0.4, 0.7, 1.6) * exp(-d * d * 6000.0) * lum;
                }
                // across the gap, from this half-turn's end to the next start
                if (i + 1 < n) {
                    let x = vec2<f32>(e.x, 2.0 * cc.y - e.y);
                    let b2 = 16 + (i + 1) * 8;
                    let y = vec2<f32>(D(b2 + 3), D(b2 + 4));
                    let ba = y - x;
                    let hh = clamp(dot(q - x, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
                    let d = length(q - x - ba * hh);
                    c += vec3<f32>(0.9, 0.9, 1.6) * exp(-d * d * 6000.0) * lum;
                }
            }
            // the field in the gap
            let v = D(2);
            if (abs(q.x) < 0.1 && length(q) < 2.45) {
                let col = select(vec3<f32>(0.3, 0.5, 1.5), vec3<f32>(1.5, 0.6, 0.15), v > 0.0);
                c += col * abs(v) * 0.35 * smoothstep(0.1, 0.0, abs(q.x)) * smoothstep(2.5, 2.2, abs(q.y));
                // field arrows: dashes running the way it pushes
                let dash = smoothstep(0.3, 0.5, abs(fract(q.y * 6.0 + sign(v) * 0.0) - 0.5)) * smoothstep(0.05, 0.0, abs(q.x - 0.02 * sign(v) * fract(T * 3.0)));
                c += col * dash * abs(v) * 0.2;
            }
        }
        if (D(5) > 0.5) {
            // extracted: the straight line out from its last half-turn
            let b = 16 + (n - 1) * 8;
            let x0 = vec2<f32>(D(b) + D(b + 2), D(b + 1));
            let ba = pp - x0;
            let hh = clamp(dot(q - x0, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
            let d = length(q - x0 - ba * hh);
            c += vec3<f32>(1.0, 1.0, 1.6) * exp(-d * d * 5000.0) * 1.5;
        }
    }
    let d = n00_pt(ro, rd, vec3<f32>(pp.x, 0.0, pp.y), tmax + 0.3);
    c += vec3<f32>(1.0, 0.95, 1.2) * (n00_glow(d, 0.03) * 3.0 + n00_glow(d, 0.15) * 0.3) * step(0.5, T);
    return vec4<f32>(c, 0.0);
}
