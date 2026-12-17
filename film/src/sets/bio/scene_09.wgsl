// Scene 09 (evolution): the peppered moth (s09.rs). The bark (lichen-pale,
// then black with soot) with the 300 moths resting on it, each drawn in its
// own heritable darkness; a ring marks where a bird took the last one. To
// the right the population's histogram of darkness, the bark's shade as
// a marker beneath it, and the mean darkness over time.

fn b09_moth(q: vec2<f32>) -> f32 {
    // two wings spread from a thin body, in moth-sized units
    let w = vec2<f32>(abs(q.x), q.y);
    let fore = length((w - vec2<f32>(0.045, 0.012)) * vec2<f32>(1.0, 1.6)) - 0.045;
    let hind = length((w - vec2<f32>(0.03, -0.02)) * vec2<f32>(1.0, 1.3)) - 0.03;
    return min(min(fore, hind), length(q * vec2<f32>(3.0, 0.8)) - 0.025);
}

fn map_09(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 2.6, 6.0);
    // the trunk's face and the chart's board
    res = un(res, U2(sd_box(p - vec3<f32>(0.0, 0.0, -0.1), vec3<f32>(2.3, 2.4, 0.1)), 6.0));
    res = un(res, U2(sd_box(p - vec3<f32>(3.6, 0.0, -0.1), vec3<f32>(1.1, 2.0, 0.08)), 2.0));
    return res;
}

fn look_09() -> Look {
    let a = 0.22 + 0.06 * sin(T * 0.2);
    var l = look_default(vec3<f32>(7.0 * sin(a) + 0.9, 0.4, 7.0 * cos(a)), vec3<f32>(1.0, 0.0, 0.0));
    l.top = vec3<f32>(0.18, 0.2, 0.22);
    l.bottom = vec3<f32>(0.03, 0.03, 0.03);
    l.fov = 0.95;
    return l;
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let tz = b00_tz(ro, rd, 0.0);
    if (tz < 0.0 || tz > tmax + 0.02) { return vec4<f32>(0.0); }
    let q = (ro + rd * tz).xy;
    var c = vec3<f32>(0.0);
    let bark = D(40);
    if (abs(q.x) < 2.3 && abs(q.y) < 2.4) {
        // bark: furrows and lichen patches, pale -> soot
        let n = hash(vec3<f32>(floor(q * vec2<f32>(9.0, 3.0)), 2.0));
        let furrow = smoothstep(0.0, 0.25, abs(fract(q.x * 3.0 + 0.4 * sin(q.y * 2.0) + n * 0.2) - 0.5));
        let lichen = smoothstep(0.55, 0.75, hash(vec3<f32>(floor(q * 14.0), 3.0)));
        let base = mix(vec3<f32>(0.72, 0.72, 0.64), vec3<f32>(0.05, 0.045, 0.04), bark);
        c = base * (0.75 + 0.25 * furrow) * (0.9 + 0.2 * n) + vec3<f32>(0.08, 0.1, 0.05) * lichen * (1.0 - bark);
        for (var i = 0; i < 300; i++) {
            let b = 100 + i * 3;
            let mp = vec2<f32>(D(b), D(b + 1)) * 2.1;
            let dq = q - mp;
            if (dot(dq, dq) > 0.04) { continue; }
            let d = b09_moth(dq * 0.55);
            let dk = D(b + 2);
            let col = mix(vec3<f32>(0.85, 0.83, 0.76), vec3<f32>(0.03, 0.03, 0.03), dk) * (0.85 + 0.3 * hash(vec3<f32>(floor(dq * 200.0), f32(i))));
            c = mix(c, col, 1.0 - smoothstep(0.0, 0.004, d));
        }
        // the last strike: the gap where a bird took a moth
        let s = vec2<f32>(D(42), D(43)) * 2.1;
        c += vec3<f32>(1.4, 0.5, 0.2) * exp(-abs(length(q - s) - 0.09) * 60.0) * 0.6;
        return vec4<f32>(c, 1.0);
    }
    if (abs(q.x - 3.6) < 1.0 && abs(q.y) < 1.9) {
        c = vec3<f32>(0.015, 0.017, 0.02);
        // the histogram over darkness 0..1 (x 2.7..4.5), up to 30 percent
        let u = (q.x - 2.7) / 1.8;
        if (u > 0.0 && u < 1.0 && q.y > 0.0 && q.y < 1.7) {
            let i = i32(u * 32.0);
            let h = D(i) / 0.3 * 1.6;
            if (q.y < h && fract(u * 32.0) > 0.12) {
                c = mix(vec3<f32>(0.9, 0.88, 0.8), vec3<f32>(0.22, 0.2, 0.2), u) * 1.1;
            }
        }
        // the bark's shade and the mean, as markers under the axis
        if (q.y < -0.02 && q.y > -0.12) {
            c += vec3<f32>(1.6, 0.5, 0.1) * (1.0 - smoothstep(0.0, 0.025, abs(u - bark)));
            c += vec3<f32>(0.4, 0.9, 1.6) * (1.0 - smoothstep(0.0, 0.015, abs(u - D(41))));
        }
        // the mean darkness over time (y -1.8..-0.3)
        let n = D(1099);
        let s = u * 255.0;
        if (u > 0.0 && u < 1.0 && s < n - 1.0) {
            let k = i32(s);
            let m = mix(D(1100 + k), D(1101 + k), fract(s));
            let y = -1.8 + m * 1.4;
            c += vec3<f32>(0.4, 0.9, 1.6) * exp(-pow((q.y - y) / 0.015, 2.0));
        }
        return vec4<f32>(c, 1.0);
    }
    return vec4<f32>(0.0);
}
