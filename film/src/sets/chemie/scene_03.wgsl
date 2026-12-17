// Scene 03 (gas): s03.rs's 500 hard disks in their box, seen through its
// glass front; each glows by its speed (blue slow, white, orange fast).
// The piston rides at the sim's height, the floor glows when it is held
// hot. Right: the speed histogram as it forms, with the 2D
// Maxwell-Boltzmann curve at the measured temperature over it, and the
// pressure the walls feel beside the hard-disk equation of state.

const C03_S: f32 = 1.4;
const C03_C: vec2<f32> = vec2<f32>(-0.75, 1.55);

fn c03_world(q: vec2<f32>) -> vec2<f32> { return C03_C + q * C03_S; }

fn map_03(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y - 0.0, 2.0);
    let b = sd_box(p - vec3<f32>(C03_C.x, C03_C.y, -0.1), vec3<f32>(C03_S + 0.2, C03_S + 0.25, 0.35));
    if (b > res.x) { return res; }
    // the back wall and the frame
    res = un(res, U2(sd_box(p - vec3<f32>(C03_C.x, C03_C.y, -0.12), vec3<f32>(C03_S + 0.1, C03_S + 0.1, 0.04)), 2.0));
    let side = vec3<f32>(abs(p.x - C03_C.x) - C03_S - 0.06, p.y - C03_C.y, p.z + 0.02);
    res = un(res, U2(sd_box(side, vec3<f32>(0.05, C03_S + 0.1, 0.1)), 0.0));
    let heat = D(2404) > 0.0;
    res = un(res, U2(sd_box(p - vec3<f32>(C03_C.x, C03_C.y - C03_S - 0.06, -0.02), vec3<f32>(C03_S + 0.1, 0.05, 0.1)), select(6.0, 8.0, heat)));
    // the piston and its rod
    let h = C03_C.y - C03_S + 2.0 * C03_S * D(2400);
    res = un(res, U2(sd_rbox(p - vec3<f32>(C03_C.x, h + 0.06, -0.02), vec3<f32>(C03_S, 0.06, 0.1), 0.01), 0.0));
    res = un(res, U2(sd_cyl(p - vec3<f32>(C03_C.x, h + 0.8, -0.02), 0.05, 0.75), 7.0));
    return res;
}

fn look_03() -> Look {
    let a = 0.12 * sin(T * 0.1);
    var l = look_default(vec3<f32>(0.3 + 4.8 * sin(a), 1.75, 4.8 * cos(a)), vec3<f32>(0.35, 1.5, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c03_speed(s: f32) -> vec3<f32> {
    let cold = vec3<f32>(0.15, 0.4, 1.6);
    let mid = vec3<f32>(1.3, 1.25, 1.2);
    let hot = vec3<f32>(2.2, 0.6, 0.1);
    return select(mix(mid, hot, (s - 0.35) / 0.65), mix(cold, mid, s / 0.35), s < 0.35);
}

fn c03_dots(q: vec2<f32>) -> vec3<f32> {
    let g = 24.0;
    let cell = floor((q + 1.0) * 0.5 * g);
    var col = vec3<f32>(0.0);
    let rad = 0.3 / 36.0 * 2.0;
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
                let s = fract(kind);
                let cc = c03_speed(s);
                col += cc * (smoothstep(rad * 1.15, rad * 0.75, d) * 1.2 + 0.12 * exp(-d * d / (rad * rad * 4.0)));
            }
        }
    }
    return col;
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    if (abs(rd.z) < 1e-4) { return vec4<f32>(0.0); }
    let tp = -ro.z / rd.z;
    if (tp <= 0.0 || tp > tmax) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xy;
    let q = (w - C03_C) / C03_S;
    let top = -1.0 + 2.0 * D(2400);
    if (abs(q.x) < 1.0 && q.y > -1.0 && q.y < top) {
        c += c03_dots(q);
        c += vec3<f32>(0.02, 0.03, 0.05);
        // the hot floor's glow into the gas
        if (D(2404) > 0.0) { c += vec3<f32>(0.5, 0.12, 0.02) * exp(-(q.y + 1.0) * 12.0); }
        a = 0.3;
    }
    // the histogram panel
    let p0 = vec2<f32>(1.0, 0.35);
    let ps = vec2<f32>(2.2, 2.2);
    let h = (w - p0) / ps;
    if (h.x > 0.0 && h.x < 1.0 && h.y > 0.0 && h.y < 1.0) {
        let v = h.x * 4.0;
        let i = i32(h.x * 32.0);
        let bar = D(2410 + i) / 1.0;
        let kt = max(D(2401), 0.01);
        let f = v / kt * exp(-v * v / (2.0 * kt));
        var pc = vec3<f32>(0.015, 0.02, 0.035);
        let inbar = h.y < bar && fract(h.x * 32.0) > 0.12;
        pc += select(vec3<f32>(0.0), c03_speed(clamp(v / 4.0, 0.0, 0.99)) * 0.55, inbar);
        // the curve
        let dy = abs(h.y - f);
        pc += vec3<f32>(1.6, 1.5, 1.3) * exp(-dy * dy / 0.00004);
        // axes and grid
        let gx = abs(fract(h.x * 4.0 + 0.5) - 0.5);
        pc += vec3<f32>(0.06, 0.08, 0.12) * smoothstep(0.012, 0.0, gx);
        pc += vec3<f32>(0.4) * smoothstep(0.006, 0.0, h.y) + vec3<f32>(0.4) * smoothstep(0.004, 0.0, h.x);
        c += pc;
        a = 0.85;
    }
    // pressure: measured (left) against the equation of state (right)
    let g0 = vec2<f32>(1.0, 2.7);
    let gq = (w - g0) / vec2<f32>(2.2, 0.16);
    if (gq.x > 0.0 && gq.x < 1.0 && gq.y > 0.0 && gq.y < 1.0) {
        let pm = D(2402) / 4.0;
        let pe = D(2405) / 4.0;
        var gc = vec3<f32>(0.02);
        if (gq.y > 0.5) { gc += select(vec3<f32>(0.0), vec3<f32>(1.6, 0.8, 0.2), gq.x < pm); }
        else { gc += select(vec3<f32>(0.0), vec3<f32>(0.3, 0.6, 1.4), gq.x < pe); }
        c += gc * 0.8;
        a = 0.85;
    }
    return vec4<f32>(c, a);
}
