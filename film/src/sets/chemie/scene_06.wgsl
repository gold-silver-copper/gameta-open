// Scene 06 (reaktion): s06.rs's box of A (red) and B (blue) turning into
// C (violet) and D (gold) when they collide hard enough. Right, above:
// the energy along the reaction coordinate (reactants, the barrier EA,
// products Q lower), with the latest A-B collision's energy as a level,
// green when it got over. Below: [A] counted (dots) and the rate law's
// prediction at the measured temperature (line).

const C06_S: f32 = 1.4;
const C06_C: vec2<f32> = vec2<f32>(-0.75, 1.55);

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y, 2.0);
    let b = sd_box(p - vec3<f32>(C06_C.x, C06_C.y, -0.1), vec3<f32>(C06_S + 0.2, C06_S + 0.2, 0.3));
    if (b > res.x) { return res; }
    res = un(res, U2(sd_box(p - vec3<f32>(C06_C.x, C06_C.y, -0.12), vec3<f32>(C06_S + 0.1, C06_S + 0.1, 0.04)), 2.0));
    let fr = max(sd_box(p - vec3<f32>(C06_C.x, C06_C.y, -0.03), vec3<f32>(C06_S + 0.1, C06_S + 0.1, 0.06)), -sd_box(p - vec3<f32>(C06_C.x, C06_C.y, 0.0), vec3<f32>(C06_S, C06_S, 1.0)));
    res = un(res, U2(fr, 1.0));
    return res;
}

fn look_06() -> Look {
    let a = 0.1 * sin(T * 0.08);
    var l = look_default(vec3<f32>(0.3 + 4.8 * sin(a), 1.7, 4.8 * cos(a)), vec3<f32>(0.35, 1.5, 0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c06_kind(k: f32) -> vec3<f32> {
    if (k < 1.5) { return vec3<f32>(2.0, 0.2, 0.12); }
    if (k < 2.5) { return vec3<f32>(0.2, 0.5, 2.2); }
    if (k < 3.5) { return vec3<f32>(1.3, 0.4, 2.0); }
    return vec3<f32>(2.2, 1.5, 0.3);
}

fn c06_dots(q: vec2<f32>) -> vec3<f32> {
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
                col += c06_kind(kind) * (smoothstep(rad, rad * 0.6, d) + 0.1 * exp(-d * d / (rad * rad * 4.0)));
            }
        }
    }
    return col;
}

// The energy profile along the reaction coordinate x (0..1).
fn c06_e(x: f32) -> f32 {
    let ea = D(2401);
    let q = D(2402);
    return -q * smoothstep(0.3, 0.7, x) + (ea + 0.5 * q) * exp(-pow((x - 0.5) / 0.12, 2.0));
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    if (abs(rd.z) < 1e-4) { return vec4<f32>(0.0); }
    let tp = -ro.z / rd.z;
    if (tp <= 0.0 || tp > tmax) { return vec4<f32>(0.0); }
    let w = (ro + rd * tp).xy;
    let q = (w - C06_C) / C06_S;
    if (abs(q.x) < 1.0 && abs(q.y) < 1.0) {
        c += c06_dots(q) + vec3<f32>(0.015, 0.02, 0.035);
        a = 0.3;
    }
    // the energy diagram
    let h = (w - vec2<f32>(1.0, 1.65)) / vec2<f32>(2.2, 1.25);
    if (h.x > 0.0 && h.x < 1.0 && h.y > 0.0 && h.y < 1.0) {
        let ea = D(2401);
        let lo = -D(2402) - 0.6;
        let hi = ea + 1.2;
        let ey = (h.y * (hi - lo) + lo);
        let e = c06_e(h.x);
        let sl = (c06_e(h.x + 0.002) - e) / 0.002 / (hi - lo);
        let dy = abs((ey - e) / (hi - lo)) / sqrt(1.0 + sl * sl * 0.2);
        var pc = vec3<f32>(0.015, 0.02, 0.035);
        pc += vec3<f32>(1.5, 1.4, 1.2) * exp(-dy * dy / 0.00005);
        // the latest A-B collision's energy, held while it is fresh
        let ce = D(2403);
        let ok = D(2404) > 0.5;
        let fade = exp(-D(2405) * 1.5);
        let cy = (ce - lo) / (hi - lo);
        let lc = select(vec3<f32>(1.6, 0.3, 0.1), vec3<f32>(0.3, 1.8, 0.4), ok);
        pc += lc * exp(-pow((h.y - cy) / 0.006, 2.0)) * fade * step(h.x, 0.5);
        // kT level
        let ky = (D(2400) - lo) / (hi - lo);
        pc += vec3<f32>(0.6, 0.3, 0.1) * exp(-pow((h.y - ky) / 0.004, 2.0)) * step(fract(h.x * 30.0), 0.5);
        c += pc;
        a = 0.85;
    }
    // concentration of A against time
    let g = (w - vec2<f32>(1.0, 0.25)) / vec2<f32>(2.2, 1.2);
    if (g.x > 0.0 && g.x < 1.0 && g.y > 0.0 && g.y < 1.0) {
        var pc = vec3<f32>(0.015, 0.02, 0.035);
        let n = D(2550);
        let fi = g.x * 63.0;
        let i = i32(fi);
        if (f32(i) < n - 1.0) {
            let pv = mix(D(2480 + i), D(2481 + i), fract(fi));
            pc += vec3<f32>(1.4, 1.3, 1.1) * exp(-pow((g.y - pv) / 0.007, 2.0));
        }
        let j = i32(round(fi));
        if (f32(j) < n) {
            let cv = D(2410 + j);
            let d = length(vec2<f32>((fi - f32(j)) / 63.0 * 2.2, (g.y - cv) * 1.2));
            pc += vec3<f32>(2.0, 0.25, 0.15) * smoothstep(0.025, 0.012, d);
        }
        pc += vec3<f32>(0.4) * (smoothstep(0.006, 0.0, g.y) + smoothstep(0.004, 0.0, g.x));
        c += pc;
        a = 0.85;
    }
    return vec4<f32>(c, a);
}
