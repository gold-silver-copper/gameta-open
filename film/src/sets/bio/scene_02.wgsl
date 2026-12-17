// Scene 02 (mitose): mitosis (s02.rs). The cell, cut open, shows its
// chromosomes condensing (shorter, thicker), the spindle's fibres from
// the two poles to every captured kinetochore, the plate, the chromatids
// parting, and the contractile ring (glowing) pinching the cell in two.

fn b02_cell(p: vec3<f32>) -> f32 {
    let lobe = D(2);
    let rho = D(1);
    let r = 1.45 - 0.33 * lobe;
    var d = smin(length(p - vec3<f32>(lobe, 0.0, 0.0)) - r, length(p + vec3<f32>(lobe, 0.0, 0.0)) - r, 0.3);
    // the furrow where the ring pulls the cortex in
    let g = 0.6;
    d = max(d, -(length(vec2<f32>(length(p.yz) - (rho + g), p.x)) - g));
    return d;
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.9, 6.0);
    let outer = length(p) - 2.4;
    if (outer > res.x) { return res; }
    let cell = b02_cell(p);
    res = un(res, U2(max(abs(cell) - 0.025, p.z - 0.05), 4.0));
    // the poles (centrosomes)
    let L = D(0);
    res = un(res, U2(min(sd_sphere(p - vec3<f32>(L, 0.0, 0.0), 0.06), sd_sphere(p + vec3<f32>(L, 0.0, 0.0), 0.06)), 1.0));
    // the contractile ring
    if (D(4) > 0.5) {
        let q = vec3<f32>(p.y, p.x, p.z);
        res = un(res, U2(sd_torus(q, max(D(1), 0.03), 0.035), 8.0));
    }
    // chromatids
    let cb = length(p) - 1.7;
    if (cb > 0.1) {
        res = un(res, U2(cb, 11.0));
    } else {
        let cond = D(3);
        let half_len = mix(0.42, 0.17, cond);
        let rad = mix(0.012, 0.042, cond);
        var ch = 1e5;
        for (var k = 0; k < 12; k++) {
            let b = 16 + k * 8;
            let c = vec3<f32>(D(b), D(b + 1), D(b + 2));
            let a = D(b + 3);
            // the arm lies across the spindle, wavy while uncondensed
            let ax = vec3<f32>(0.0, cos(a), sin(a));
            let wob = vec3<f32>(0.08 * (1.0 - cond), 0.0, 0.0);
            ch = min(ch, min(sd_capsule(p, c - ax * half_len + wob, c, rad), sd_capsule(p, c, c + ax * half_len - wob, rad)));
        }
        res = un(res, U2(ch, 11.0));
    }
    return res;
}

fn look_02() -> Look {
    let a = 0.3 * sin(T * 0.1) + 0.15;
    var l = look_default(vec3<f32>(4.6 * sin(a), 1.5, 4.6 * cos(a)), vec3<f32>(0.0, -0.05, 0.0));
    l.top = vec3<f32>(0.05, 0.06, 0.09);
    l.bottom = vec3<f32>(0.0, 0.0, 0.01);
    l.key = normalize(vec3<f32>(0.3, 0.8, 0.8));
    return l;
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let L = D(0);
    let blue = vec3<f32>(0.3, 0.6, 1.4);
    // kinetochore fibres: pole to every captured kinetochore
    for (var k = 0; k < 12; k++) {
        let b = 16 + k * 8;
        if (D(b + 4) > 0.5) {
            let pole = vec3<f32>(select(L, -L, k % 2 == 0), 0.0, 0.0);
            let h = b00_seg(ro, rd, pole, vec3<f32>(D(b), D(b + 1), D(b + 2)));
            if (h.y < tmax) {
                c += blue * 0.0005 / (h.x * h.x + 0.0007);
            }
        }
    }
    // astral rays from the poles
    for (var s = 0; s < 2; s++) {
        let pole = vec3<f32>(select(L, -L, s == 0), 0.0, 0.0);
        for (var j = 0; j < 10; j++) {
            let a = f32(j) * 0.628 + 0.3;
            let dir = normalize(vec3<f32>(select(1.0, -1.0, s == 0) * 0.6, cos(a), sin(a)));
            let h = b00_seg(ro, rd, pole, pole + dir * 0.55);
            if (h.y < tmax) {
                c += blue * 0.00015 / (h.x * h.x + 0.0005) * (1.0 - h.z);
            }
        }
        let q = b00_pt(ro, rd, pole);
        c += vec3<f32>(1.2, 0.9, 0.4) * 0.002 / (q.x * q.x + 0.002);
    }
    // the nuclear envelope, fading as it breaks down
    let env = D(5);
    if (env > 0.01) {
        let h = b00_pt(ro, rd, vec3<f32>(0.0));
        c += vec3<f32>(0.6, 0.5, 0.9) * env * exp(-pow((h.x - 0.85) * 18.0, 2.0)) * 0.6;
    }
    return vec4<f32>(c, 0.0);
}
