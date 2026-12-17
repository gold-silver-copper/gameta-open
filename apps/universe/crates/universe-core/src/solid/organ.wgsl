// An organ pipe stopped at x = 0 and open at x = D(0) (stopped there too when D(2) = 0),
// radius D(1), its metal's near half cut away; the air inside as crowded (warm) or thinned
// (cool) as the model says at D(3) places evenly along it, D(16 + i) of the strongest
// (signed); D(4) slices of air, slice j at x = D(100 + j) (shifted as the model shifts it,
// drawn eight times as far).

fn organ_squeeze(x: f32) -> f32 {
    let n = i32(D(3));
    let u = clamp(x / D(0), 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(u)), n - 2);
    return mix(D(16 + i), D(17 + i), u - f32(i));
}

fn map_organ(p: vec3<f32>) -> vec2<f32> {
    let len = D(0);
    let r = D(1);
    // The pipe's back half, the stopper, the mouth (or a second stopper).
    let q = p - vec3<f32>(len * 0.5, 0.0, 0.0);
    var shell = max(abs(length(q.yz) - r) - 0.014, abs(q.x) - len * 0.5);
    shell = max(shell, q.z);
    var o = U2(shell, 13.0);
    let ring = sd_torus((p - vec3<f32>(0.0, 0.0, 0.0)).yxz, r, 0.016);
    o = un(o, U2(sd_cyl((p - vec3<f32>(-0.03, 0.0, 0.0)).yxz, r + 0.02, 0.03), 2.0));
    o = un(o, U2(ring, 13.0));
    let mouth = p - vec3<f32>(len, 0.0, 0.0);
    if (D(2) > 0.5) {
        o = un(o, U2(sd_torus(mouth.yxz, r, 0.016), 13.0));
    } else {
        o = un(o, U2(sd_cyl((mouth - vec3<f32>(0.03, 0.0, 0.0)).yxz, r + 0.02, 0.03), 2.0));
    }
    // Two stands and the floor.
    for (var s = 0; s < 2; s++) {
        let x = len * (0.2 + 0.6 * f32(s));
        o = un(o, U2(sd_box(p - vec3<f32>(x, -0.5 * (r + 0.6), 0.0), vec3<f32>(0.025, 0.5 * (0.6 - r), 0.1)), 0.0));
    }
    o = un(o, U2(sd_box(p - vec3<f32>(len * 0.5, -0.62, 0.0), vec3<f32>(len * 0.5 + 1.4, 0.02, 1.2)), 0.0));
    return o;
}

fn paint_organ(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_organ(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let len = D(0);
    let r = D(1) - 0.012;
    let a = dot(rd.yz, rd.yz);
    let b = dot(ro.yz, rd.yz);
    let c = dot(ro.yz, ro.yz) - r * r;
    let h = b * b - a * c;
    if (h < 0.0 || a < 1e-8) { return vec4<f32>(0.0); }
    let s = sqrt(h);
    var t0 = (-b - s) / a;
    var t1 = (-b + s) / a;
    if (abs(rd.x) > 1e-6) {
        let ta = (0.0 - ro.x) / rd.x;
        let tb = (len - ro.x) / rd.x;
        t0 = max(t0, min(ta, tb));
        t1 = min(t1, max(ta, tb));
    }
    t0 = max(t0, 0.0);
    t1 = min(t1, tmax);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    // The air: warm where crowded, cool where thinned, as strongly as the model says.
    var g = vec3<f32>(0.0);
    var alpha = 0.0;
    let steps = 24;
    let dt = (t1 - t0) / f32(steps);
    for (var i = 0; i < steps; i++) {
        let q = ro + rd * (t0 + (f32(i) + 0.5) * dt);
        let v = organ_squeeze(q.x);
        let col = select(lin(INK_COOL), lin(INK_HOT), v > 0.0);
        let k = 1.0 - exp(-3.0 * abs(v) * dt);
        g += col * 1.6 * k * (1.0 - alpha);
        alpha += k * 0.5 * (1.0 - alpha);
    }
    // The slices: a faint disc each, its rim brighter.
    let m = i32(D(4));
    if (abs(rd.x) > 1e-5) {
        for (var j = 0; j < 64; j++) {
            if (j >= m) { break; }
            let t = (D(100 + j) - ro.x) / rd.x;
            if (t <= t0 - 0.5 || t >= tmax) { continue; }
            let q = ro + rd * t;
            let rr = length(q.yz);
            if (rr > r) { continue; }
            g += vec3<f32>(0.9, 0.9, 0.85) * (0.025 + 0.25 * smoothstep(r - 0.03, r, rr)) * (1.0 - alpha * 0.5);
        }
    }
    return vec4<f32>(g, alpha);
}
