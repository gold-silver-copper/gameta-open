// Scene 10 (verschmelzung): two black holes spiralling together, ray-traced.
// Each photon is bent by both holes at once (the Schwarzschild bending of
// each, added: a superposition, close to exact while they are apart), so
// each shadow lenses the other and the stars and the circumbinary disc
// round them. The orbit is the CPU's (sim/s10.rs: Peters' inspiral). After
// the merger one hole of 0.952 M, spin 0.686, rings down: its bending
// carries the l = m = 2 quadrupole, decaying in 11.6 M.

fn map_10(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, 7.0);
}

fn look_10() -> Look {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let k = smoothstep(0.0, 0.62, s);
    let back = smoothstep(0.66, 1.0, s);
    let r = mix(mix(30.0, 17.0, k), 24.0, back);
    let el = mix(mix(0.42, 0.22, k), 0.3, back);
    let az = 0.3 + 0.6 * s;
    let eye = vec3<f32>(r * cos(el) * cos(az), r * sin(el), r * cos(el) * sin(az));
    var l = look_default(eye, vec3<f32>(0.0));
    l.fov = mix(1.0, 0.9, k);
    return l;
}

fn h10_acc(x: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    if (D(10) > 0.5) {
        // the remnant, ringing: its bending with a turning quadrupole
        let ph = atan2(-x.z, x.x);
        let q = 1.0 + D(8) * cos(2.0 * ph - 2.0 * D(9));
        return h06_acc(x, v, D(11) * q, D(12));
    }
    let c1 = vec3<f32>(D(0), D(1), D(2));
    let c2 = vec3<f32>(D(4), D(5), D(6));
    // each hole bends as if alone, by the ray's angular momentum about it
    return h06_acc(x - c1, v, D(3), 0.0) + h06_acc(x - c2, v, D(7), 0.0);
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let pix = h06_pix();
    let tm = D(13);
    let merged = D(10) > 0.5;
    let c1 = vec3<f32>(D(0), D(1), D(2));
    let c2 = vec3<f32>(D(4), D(5), D(6));
    var x = ro;
    var v = rd;
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    var captured = false;
    let jit = hash(rd * 541.0 + vec3<f32>(fract(T * 3.0)));
    for (var i = 0; i < 360; i++) {
        let r = length(x);
        var near = r;
        if (merged) {
            if (r < (1.0 + sqrt(1.0 - D(12) * D(12))) * D(11) * 1.02) { captured = true; break; }
        } else {
            let r1 = length(x - c1);
            let r2 = length(x - c2);
            if (r1 < 2.0 * D(3) * 1.02 || r2 < 2.0 * D(7) * 1.02) { captured = true; break; }
            near = min(r1, r2) * 2.0;
        }
        if (r > 70.0 && dot(x, v) > 0.0) { break; }
        var dl = clamp(0.06 * near, 0.01, 4.0);
        if (i == 0) { dl *= 0.3 + jit; }
        let vh = v + 0.5 * dl * h10_acc(x, v);
        let xn = x + dl * vh;
        let vn = vh + 0.5 * dl * h10_acc(xn, vh);
        if (x.y * xn.y < 0.0) {
            let f = x.y / (x.y - xn.y);
            let p = mix(x, xn, f);
            // the circumbinary disc, its cavity cleared by the binary's torque
            let d = h06_disc(p, vh, 0.0, 11.0, 34.0, tm, 6200.0);
            col += tr * d.rgb * 0.3;
            tr *= 1.0 - d.a * 0.85;
        }
        x = xn;
        v = vn;
        if (tr < 0.01) { break; }
    }
    if (!captured && tr > 0.01) {
        col += tr * h06_sky(normalize(v), pix, 1.0);
    }
    return vec4<f32>(col, 1.0);
}
