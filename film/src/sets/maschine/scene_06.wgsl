// Scene 06: a jet engine cut away. Fan, compressor stages, the glowing
// combustion chamber, turbine stages, all spinning; the camera flies along
// the axis from the intake to the exhaust, whose glow pulses on the beat.
// The engine's axis is x, the intake at x = -6, the exhaust at x = 6.

fn s06_blades(q: vec3<f32>, n: f32, r0: f32, r1: f32, w: f32, twist: f32, a: f32) -> f32 {
    // a blade row: q.x along the axis, n blades from radius r0 to r1
    let yz = rot2(a) * q.yz;
    let s = sector(yz, n);
    let t = twist * (s.x - r0) / (r1 - r0) + 0.6;
    let bq = rot2(t) * vec2<f32>(q.x, s.y);
    let blade = max(sd_box(vec3<f32>(bq.x, bq.y, 0.0), vec3<f32>(w, 0.012 + 0.01 * (r1 - s.x), 1.0)), abs(s.x - 0.5 * (r0 + r1)) - 0.5 * (r1 - r0));
    return blade * 0.7;
}

fn s06_pulse() -> f32 { return exp(-fract(B) * 4.0); }

fn map_06(p: vec3<f32>) -> vec2<f32> {
    let spin = T * 9.0;
    let r = length(p.yz);
    var res = U2(1e5, 0.0);
    // the casing: a quarter cut away, cut faces red
    let rad = 1.55 - 0.25 * smoothstep(-1.0, 3.5, p.x) + 0.2 * smoothstep(-6.0, -4.5, p.x) * 0.0;
    let shell = max(abs(r - rad - 0.1) - 0.05, abs(p.x) - 6.0);
    // cut: the quarter toward the camera (y > 0 and z > 0) is gone
    let cut = min(p.y, p.z);
    let casing = max(shell, cut);
    res = un(res, U2(casing, select(0.0, 3.0, cut > shell - 0.004)));
    let bound = max(r - rad - 0.2, abs(p.x) - 6.2);
    if (bound > res.x) { return res; }
    // the spool: a shaft and a hub cone
    var hub = sd_cyl(p.yxz, 0.12, 6.0);
    let nose = length(vec2<f32>(r, p.x + 4.6)) - 0.45;
    hub = min(hub, max(nose, p.x + 4.6 - 0.6));
    let drum = max(r - mix(0.45, 0.65, smoothstep(-4.0, -0.6, p.x)), max(-p.x - 4.4, p.x - 4.2));
    hub = min(hub, drum);
    res = un(res, U2(hub, 7.0));
    // the fan: wide twisted blades
    if (abs(p.x + 4.4) - 0.3 < res.x) {
        res = un(res, U2(s06_blades(p + vec3<f32>(4.4, 0.0, 0.0), 18.0, 0.4, 1.5, 0.18, 0.9, spin * 0.6), 7.0));
    }
    // compressor: many stages, rotor and stator rows
    let cx = p.x + 3.6;
    if (max(-0.2 - cx, cx - 3.0) < res.x) {
        let k = clamp(round(cx / 0.35), 0.0, 8.0);
        let lx = cx - k * 0.35;
        let rot = select(-0.3, spin, fract(k * 0.5) < 0.25);
        let r1 = 1.3 - k * 0.04;
        res = un(res, U2(s06_blades(vec3<f32>(lx, p.y, p.z), 28.0 + k * 2.0, 0.55, r1, 0.06, 0.5, rot + k), select(1.0, 0.0, fract(k * 0.5) < 0.25)));
    }
    // combustion chamber: a glowing liner ring
    let cc = vec2<f32>(r - 0.95, p.x - 0.8);
    let liner = abs(length(cc * vec2<f32>(1.0, 0.5)) - 0.25) - 0.03;
    res = un(res, U2(max(liner, cut), 5.0));
    res = un(res, U2(length(cc * vec2<f32>(1.0, 0.5)) - 0.17, 8.0));
    // turbine: fewer, stubbier, glowing hot at their roots
    let tx = p.x - 2.2;
    if (max(-0.2 - tx, tx - 1.3) < res.x) {
        let k = clamp(round(tx / 0.4), 0.0, 3.0);
        let lx = tx - k * 0.4;
        let tb = s06_blades(vec3<f32>(lx, p.y, p.z), 36.0, 0.5, 1.2, 0.08, -0.6, spin * 1.3 + k);
        res = un(res, U2(tb, select(0.0, 5.0, k > 1.5)));
    }
    // exhaust cone and its glow
    let ex = max(length(vec2<f32>(r, p.x - 3.8)) - 0.5, -(p.x - 3.8));
    res = un(res, U2(ex, 6.0));
    let glow = max(abs(r - 0.7 - 0.05 * s06_pulse()) - 0.08 - 0.15 * s06_pulse(), abs(p.x - 5.0) - 1.0);
    res = un(res, U2(max(glow, 0.25 - r), 8.0));
    return res;
}

fn look_06() -> Look {
    let k = smoothstep(0.0, 1.0, T / max(LEN, 1.0));
    let x = mix(-9.0, 8.0, k);
    let eye = vec3<f32>(x, 1.6 + 1.0 * sin(k * PI), 2.8 + 0.6 * cos(k * PI));
    var l = look_default(eye, vec3<f32>(x + 3.0, 0.0, 0.0));
    l.fov = 1.1;
    l.key = normalize(vec3<f32>(0.2, 0.9, 0.6));
    l.top = vec3<f32>(0.05, 0.06, 0.08);
    return l;
}
