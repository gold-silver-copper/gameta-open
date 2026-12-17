// Scene 02 (bindung): s02.rs's two hydrogen nuclei at their separation r,
// in the LCAO electron density (1sA + 1sB)^2 / (2 + 2S), two clouds that
// merge into the bonding orbital. Behind, the Morse curve of H2, with the
// pair's total energy as a level and its point (r, V(r)) riding the curve.

const C02_K: f32 = 0.55; // world units an angstrom

fn map_02(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.6, 2.0);
    // the board
    res = un(res, U2(sd_box(p - vec3<f32>(0.0, 1.3, -2.0), vec3<f32>(3.0, 1.6, 0.05)), 2.0));
    let r = D(0) * C02_K * 0.5;
    let c = p - vec3<f32>(0.0, 0.9, 0.6);
    res = un(res, U2(length(c - vec3<f32>(r, 0.0, 0.0)) - 0.05, 8.0));
    res = un(res, U2(length(c + vec3<f32>(r, 0.0, 0.0)) - 0.05, 8.0));
    return res;
}

fn look_02() -> Look {
    let a = 0.3 + 0.15 * sin(T * 0.1);
    var l = look_default(vec3<f32>(4.6 * sin(a), 1.9, 0.6 + 4.6 * cos(a)), vec3<f32>(0.0, 1.0, -0.4));
    l.fov = 1.0;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn c02_morse(r: f32) -> f32 {
    let e = 1.0 - exp(-1.942 * (r - 0.741));
    return 4.746 * e * e - 4.746;
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var tr = 1.0;
    // the board's plot, where the ray met the board
    if (rd.z < 0.0) {
        let tp = (-1.95 - ro.z) / rd.z;
        if (tp > 0.0 && tp < tmax + 0.02) {
            let w = (ro + rd * tp).xy;
            let h = (w - vec2<f32>(-2.8, -0.2)) / vec2<f32>(5.6, 2.9);
            if (h.x > 0.0 && h.x < 1.0 && h.y > 0.0 && h.y < 1.0) {
                let rr = 0.3 + h.x * 4.2;
                let ey = -5.2 + h.y * 7.0;
                let v = c02_morse(rr);
                let sl = (c02_morse(rr + 0.01) - v) / 0.01 * (4.2 / 7.0) * (2.9 / 5.6);
                let dy = abs(ey - v) / 7.0 / sqrt(1.0 + sl * sl);
                var pc = vec3<f32>(1.5, 1.3, 1.0) * exp(-dy * dy / 0.00003);
                // zero, axes
                pc += vec3<f32>(0.15) * exp(-pow((ey) / 0.02, 2.0)) * step(fract(h.x * 40.0), 0.5);
                pc += vec3<f32>(0.3) * smoothstep(0.004, 0.0, h.x);
                // the pair: its energy level and its point on the curve
                let e = D(1);
                let r = D(0);
                pc += vec3<f32>(0.3, 0.9, 1.8) * exp(-pow((ey - e) / 0.03, 2.0)) * 0.6;
                let px = (r - 0.3) / 4.2;
                let py = (c02_morse(r) + 5.2) / 7.0;
                let d = length((h - vec2<f32>(px, py)) * vec2<f32>(5.6, 2.9));
                pc += vec3<f32>(2.5, 1.2, 0.3) * (smoothstep(0.07, 0.04, d) + 0.3 * exp(-d * d / 0.03));
                pc += vec3<f32>(0.4, 0.3, 0.1) * exp(-pow((h.x - px) * 5.6 / 0.01, 2.0)) * 0.5;
                c += pc;
            }
        }
    }
    // the electron cloud
    let r = D(0) * C02_K * 0.5;
    let cen = vec3<f32>(0.0, 0.9, 0.6);
    let oc = ro - cen;
    let B = vec3<f32>(r + 1.0, 1.0, 1.0);
    let inv = 1.0 / rd;
    let t1v = (-B - oc) * inv;
    let t2v = (B - oc) * inv;
    let tn = max(max(min(t1v.x, t2v.x), min(t1v.y, t2v.y)), min(t1v.z, t2v.z));
    let tf = min(min(max(t1v.x, t2v.x), max(t1v.y, t2v.y)), max(t1v.z, t2v.z));
    let t0 = max(tn, 0.0);
    let t1 = min(tf, tmax);
    if (t1 > t0) {
        let steps = 48;
        let dt = (t1 - t0) / f32(steps);
        let s = D(3);
        let a0 = 0.529 * C02_K;
        var cc = vec3<f32>(0.0);
        for (var i = 0; i < steps; i++) {
            let t = t0 + (f32(i) + hash(rd * 77.0 + vec3<f32>(f32(i)))) * dt;
            let p = ro + rd * t - cen;
            let ra = length(p - vec3<f32>(r, 0.0, 0.0)) / a0;
            let rb = length(p + vec3<f32>(r, 0.0, 0.0)) / a0;
            let psi = exp(-ra) + exp(-rb);
            let dens = psi * psi / (2.0 + 2.0 * s);
            cc += tr * vec3<f32>(0.35, 0.7, 1.8) * dens * dt * 4.0;
            tr *= exp(-dens * dt * 2.0);
        }
        c = c * tr + cc;
    }
    return vec4<f32>(c, 1.0 - tr);
}
