// Scene 09 (elektrolyse): s09.rs's cell. H+ (orange) drift left to the
// cathode, OH- (blue) right to the anode; the bubbles of H2 and O2 grow
// on the plates, let go and rise; above, the two collecting tubes fill,
// hydrogen's twice as fast.

const C09_S: f32 = 1.5;
const C09_C: vec2<f32> = vec2<f32>(0.0, 1.6);

fn map_09(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y, 2.0);
    let b = sd_box(p - vec3<f32>(C09_C.x, C09_C.y, -0.1), vec3<f32>(C09_S + 0.25, C09_S + 0.3, 0.35));
    if (b > res.x) { return res; }
    res = un(res, U2(sd_box(p - vec3<f32>(C09_C.x, C09_C.y, -0.14), vec3<f32>(C09_S + 0.1, C09_S + 0.1, 0.04)), 2.0));
    let fr = max(sd_box(p - vec3<f32>(C09_C.x, C09_C.y, -0.03), vec3<f32>(C09_S + 0.1, C09_S + 0.1, 0.06)), -sd_box(p - vec3<f32>(C09_C.x, C09_C.y, 0.0), vec3<f32>(C09_S, C09_S, 1.0)));
    res = un(res, U2(fr, 0.0));
    // the electrodes: platinum plates at x = 5 and 31 of 36
    let ex = (5.0 / 36.0 * 2.0 - 1.0) * C09_S;
    let top = C09_C.y + 0.6 * C09_S;
    let lo = C09_C.y - C09_S;
    let eh = (top - lo) * 0.5;
    res = un(res, U2(sd_box(p - vec3<f32>(C09_C.x + ex - 0.03, lo + eh, -0.05), vec3<f32>(0.03, eh, 0.1)), 7.0));
    res = un(res, U2(sd_box(p - vec3<f32>(C09_C.x - ex + 0.03, lo + eh, -0.05), vec3<f32>(0.03, eh, 0.1)), 7.0));
    return res;
}

fn look_09() -> Look {
    let a = 0.12 * sin(T * 0.07);
    var l = look_default(vec3<f32>(4.6 * sin(a), 1.8, 4.6 * cos(a)), vec3<f32>(0.0, 1.6, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c09_dots(q: vec2<f32>) -> vec3<f32> {
    let g = 24.0;
    let cell = floor((q + 1.0) * 0.5 * g);
    var col = vec3<f32>(0.0);
    let rad = 0.012;
    for (var oy = -1; oy <= 1; oy++) {
        for (var ox = -1; ox <= 1; ox++) {
            let c = cell + vec2<f32>(f32(ox), f32(oy));
            if (c.x < 0.0 || c.y < 0.0 || c.x >= g || c.y >= g) { continue; }
            let base = (i32(c.y) * 24 + i32(c.x)) * 12;
            for (var k = 0; k < 4; k++) {
                let b = base + k * 3;
                let kind = D(b + 2);
                if (kind < 0.5) { break; }
                let d = length(q - vec2<f32>(D(b), D(b + 1)));
                let cc = select(vec3<f32>(0.3, 0.7, 2.4), vec3<f32>(2.4, 0.9, 0.2), kind < 1.5);
                col += cc * (smoothstep(rad * 1.4, rad * 0.8, d) + 0.15 * exp(-d * d / (rad * rad * 6.0)));
            }
        }
    }
    return col;
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    if (abs(rd.z) < 1e-4) { return vec4<f32>(0.0); }
    let tp = -ro.z / rd.z;
    if (tp <= 0.0 || tp > tmax + 0.01) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xy;
    let q = (w - C09_C) / C09_S;
    if (abs(q.x) > 1.0 || abs(q.y) > 1.0) { return vec4<f32>(0.0); }
    let water = 0.44;
    if (q.y < water) {
        c += vec3<f32>(0.02, 0.05, 0.09) + c09_dots(q);
        // the field: faint lines from anode to cathode
        c += vec3<f32>(0.03, 0.05, 0.08) * smoothstep(0.02, 0.0, abs(fract(q.y * 8.0) - 0.5) - 0.48) * step(abs(q.x), 0.7);
        a = 0.4;
        c += vec3<f32>(0.2, 0.4, 0.6) * exp(-pow((q.y - water) / 0.006, 2.0));
    }
    // the collecting tubes over each electrode
    let hx = 5.0 / 36.0 * 2.0 - 1.0;
    for (var s = 0; s < 2; s++) {
        let x0 = select(-hx, hx, s == 0);
        let n = select(D(2401), D(2400), s == 0);
        let tq = vec2<f32>((q.x - x0) / 0.1, (q.y - 0.5) / 0.48);
        if (abs(tq.x) < 1.0 && tq.y > 0.0 && tq.y < 1.0) {
            let fill = min(n / 500.0, 1.0);
            let gas = select(vec3<f32>(1.2, 0.6, 0.6), vec3<f32>(0.9, 0.95, 1.3), s == 0);
            var tc = vec3<f32>(0.03) + vec3<f32>(0.3) * smoothstep(0.85, 1.0, abs(tq.x));
            tc += select(vec3<f32>(0.0), gas * 0.45, (1.0 - tq.y) < fill);
            tc += vec3<f32>(0.5) * smoothstep(0.08, 0.0, abs(fract(tq.y * 10.0) - 0.5) - 0.45) * step(0.6, abs(tq.x));
            c += tc;
            a = 0.7;
        }
    }
    // bubbles
    for (var k = 0; k < 64; k++) {
        let b = 2410 + k * 4;
        let kind = D(b + 3);
        if (kind < 0.5) { break; }
        let d = length(q - vec2<f32>(D(b), D(b + 1)));
        let r = D(b + 2);
        if (d < r * 1.3) {
            let rim = exp(-pow((d - r) / (r * 0.15 + 0.002), 2.0));
            let col = select(vec3<f32>(1.6, 0.8, 0.8), vec3<f32>(1.2, 1.3, 1.7), kind < 1.5);
            c += col * (rim * 0.9 + 0.15 * step(d, r)) + vec3<f32>(1.5) * exp(-dot(q - vec2<f32>(D(b), D(b + 1)) - vec2<f32>(-0.35, 0.35) * r, q - vec2<f32>(D(b), D(b + 1)) - vec2<f32>(-0.35, 0.35) * r) / (r * r * 0.03));
        }
    }
    return vec4<f32>(c, a);
}
