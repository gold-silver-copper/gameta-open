// Scene 07 (katalyse): s07.rs's reactor. A (red) and B (blue) fly above a
// row of catalyst sites (the bright studs on the floor); stuck ones sit on
// their studs, product AB (violet) leaves. A flash where a pair reacts.
// The floor glows as it is heated. Right, above: the two paths, the gas
// barrier and the catalyst's lower one; below: the turnover rate rising.

const C07_S: f32 = 1.4;
const C07_C: vec2<f32> = vec2<f32>(-0.75, 1.55);

fn map_07(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y, 2.0);
    let b = sd_box(p - vec3<f32>(C07_C.x, C07_C.y, -0.1), vec3<f32>(C07_S + 0.25, C07_S + 0.3, 0.3));
    if (b > res.x) { return res; }
    res = un(res, U2(sd_box(p - vec3<f32>(C07_C.x, C07_C.y, -0.12), vec3<f32>(C07_S + 0.1, C07_S + 0.1, 0.04)), 2.0));
    let fr = max(sd_box(p - vec3<f32>(C07_C.x, C07_C.y, -0.03), vec3<f32>(C07_S + 0.1, C07_S + 0.1, 0.06)), -sd_box(p - vec3<f32>(C07_C.x, C07_C.y, 0.0), vec3<f32>(C07_S, C07_S, 1.0)));
    res = un(res, U2(fr, 0.0));
    // the catalyst bed and its sites
    let bed = C07_C.y - C07_S;
    res = un(res, U2(sd_box(p - vec3<f32>(C07_C.x, bed - 0.08, -0.02), vec3<f32>(C07_S + 0.12, 0.08, 0.12)), select(6.0, 8.0, D(2400) > 1.3)));
    let sw = 2.0 * C07_S / 24.0;
    let lx = clamp(floor((p.x - (C07_C.x - C07_S)) / sw), 0.0, 23.0);
    let sx = C07_C.x - C07_S + (lx + 0.5) * sw;
    res = un(res, U2(sd_sphere(p - vec3<f32>(sx, bed, 0.0), sw * 0.3), 7.0));
    return res;
}

fn look_07() -> Look {
    let a = 0.1 * sin(T * 0.08 + 1.0);
    var l = look_default(vec3<f32>(0.3 + 4.8 * sin(a), 1.6, 4.8 * cos(a)), vec3<f32>(0.35, 1.45, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c07_kind(k: f32) -> vec3<f32> {
    if (k < 1.9) { return vec3<f32>(2.0, 0.2, 0.12); }
    if (k < 2.9) { return vec3<f32>(0.2, 0.5, 2.2); }
    return vec3<f32>(1.4, 0.45, 2.1);
}

fn c07_dots(q: vec2<f32>) -> vec3<f32> {
    let g = 24.0;
    let cell = floor((q + 1.0) * 0.5 * g);
    var col = vec3<f32>(0.0);
    let rad = 0.45 / 36.0 * 2.0;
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
                let ads = fract(kind) > 0.25;
                col += c07_kind(kind) * (smoothstep(rad, rad * 0.6, d) * select(1.0, 1.5, ads) + 0.1 * exp(-d * d / (rad * rad * 4.0)));
            }
        }
    }
    return col;
}

fn c07_e(x: f32, ea: f32) -> f32 {
    return -1.0 * smoothstep(0.3, 0.7, x) + (ea + 0.5) * exp(-pow((x - 0.5) / 0.12, 2.0));
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    if (abs(rd.z) < 1e-4) { return vec4<f32>(0.0); }
    let tp = -ro.z / rd.z;
    if (tp <= 0.0 || tp > tmax) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xy;
    let q = (w - C07_C) / C07_S;
    if (abs(q.x) < 1.0 && abs(q.y) < 1.0) {
        c += c07_dots(q) + vec3<f32>(0.015, 0.02, 0.035);
        // the heated bed's warmth and the last reaction's flash
        let kt = D(2400);
        c += vec3<f32>(0.6, 0.15, 0.02) * smoothstep(0.6, 1.6, kt) * exp(-(q.y + 1.0) * 10.0);
        let rx = vec2<f32>(D(2404) * 2.0 - 1.0, -1.0);
        let fl = exp(-D(2405) * 4.0);
        c += vec3<f32>(2.0, 1.6, 2.4) * fl * exp(-dot(q - rx, q - rx) / 0.003);
        a = 0.3;
    }
    // the two paths
    let h = (w - vec2<f32>(1.0, 1.65)) / vec2<f32>(2.2, 1.25);
    if (h.x > 0.0 && h.x < 1.0 && h.y > 0.0 && h.y < 1.0) {
        let lo = -1.6;
        let hi = D(2402) + 1.0;
        let ey = h.y * (hi - lo) + lo;
        var pc = vec3<f32>(0.015, 0.02, 0.035);
        let eg = c07_e(h.x, D(2402));
        let ec = c07_e(h.x, D(2403));
        pc += vec3<f32>(0.9, 0.3, 0.2) * exp(-pow((ey - eg) / (hi - lo) / 0.006, 2.0));
        pc += vec3<f32>(0.4, 1.6, 0.8) * exp(-pow((ey - ec) / (hi - lo) / 0.006, 2.0));
        let ky = (D(2400) - lo) / (hi - lo);
        pc += vec3<f32>(0.6, 0.3, 0.1) * exp(-pow((h.y - ky) / 0.004, 2.0)) * step(fract(h.x * 30.0), 0.5);
        c += pc;
        a = 0.85;
    }
    // the rate's history
    let g = (w - vec2<f32>(1.0, 0.25)) / vec2<f32>(2.2, 1.2);
    if (g.x > 0.0 && g.x < 1.0 && g.y > 0.0 && g.y < 1.0) {
        var pc = vec3<f32>(0.015, 0.02, 0.035);
        let fi = g.x * 63.0;
        let i = i32(fi);
        if (f32(i) < D(2510) - 1.0) {
            let r = mix(D(2440 + i), D(2441 + i), fract(fi)) / 3.0;
            pc += select(vec3<f32>(0.0), vec3<f32>(0.3, 0.9, 0.5) * 0.4, g.y < r);
            pc += vec3<f32>(0.6, 2.0, 1.0) * exp(-pow((g.y - r) / 0.008, 2.0));
        }
        pc += vec3<f32>(0.4) * (smoothstep(0.006, 0.0, g.y) + smoothstep(0.004, 0.0, g.x));
        c += pc;
        a = 0.85;
    }
    return vec4<f32>(c, a);
}
