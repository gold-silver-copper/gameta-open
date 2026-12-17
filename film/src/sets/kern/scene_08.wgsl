// Scene 08 (fusion): the D-T plasma of s08.rs inside a cage of copper
// field coils. Deuterons glow blue, tritons green, each where the sim has
// it; a fusion flashes white-gold, leaves a helium nucleus (yellow, fast,
// then slowed) and fires its 14 MeV neutron straight out through the
// coils, a streak fading as it goes.

fn map_08(p: vec3<f32>) -> vec2<f32> {
    var r = U2(p.y + 2.6, 2.0);
    let bound = length(p) - 2.4;
    if (bound > r.x) { return r; }
    var d = 1e3;
    for (var i = -2; i <= 2; i++) {
        let y = f32(i) * 0.75;
        let rr = sqrt(max(4.4 - y * y, 0.1)) + 0.05;
        d = min(d, sd_torus(p - vec3<f32>(0.0, y, 0.0), rr, 0.06));
    }
    // a vertical ring holds them
    d = min(d, sd_torus(vec3<f32>(p.x, p.z, p.y), 2.2, 0.04));
    return un(r, U2(d, 5.0));
}

fn look_08() -> Look {
    let a = T * 0.1;
    var l = look_default(vec3<f32>(5.2 * sin(a), 1.3 + 0.5 * sin(T * 0.13), 5.2 * cos(a)), vec3<f32>(0.0));
    l.fov = 0.95;
    l.top = vec3<f32>(0.02, 0.02, 0.035);
    l.bottom = vec3<f32>(0.002);
    l.key_col = vec3<f32>(0.6, 0.55, 0.7);
    return l;
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let temp = M1().x;
    let d0 = n00_pt(ro, rd, vec3<f32>(0.0), 60.0);
    c += vec3<f32>(0.5, 0.3, 0.9) * exp(-d0 * d0 * 0.6) * 0.12 * clamp(temp / 15.0, 0.5, 2.0);
    let n = i32(D(400));
    for (var i = 0; i < 100; i++) {
        if (i >= n) { break; }
        let p = vec3<f32>(D(i * 4), D(i * 4 + 1), D(i * 4 + 2));
        let k = D(i * 4 + 3);
        let d = n00_pt(ro, rd, p, tmax);
        if (d > 0.5) { continue; }
        var col = vec3<f32>(0.3, 0.55, 1.4);
        var r = 0.022;
        if (k > 0.5) { col = vec3<f32>(0.35, 1.2, 0.5); r = 0.026; }
        if (k > 1.5) { col = vec3<f32>(1.6, 1.3, 0.5); r = 0.035; }
        c += col * (n00_glow(d, r) * 1.4 + n00_glow(d, r * 4.0) * 0.08);
    }
    let nf = i32(D(401));
    for (var i = 0; i < 16; i++) {
        if (i >= nf) { break; }
        let b = 512 + i * 8;
        let p = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let dir = vec3<f32>(D(b + 3), D(b + 4), D(b + 5));
        let age = D(b + 6);
        if (age > 3.0) { continue; }
        let d = n00_pt(ro, rd, p, 60.0);
        c += vec3<f32>(2.0, 1.6, 1.0) * exp(-age * 4.0) * (n00_glow(d, 0.05) * 3.0 + n00_glow(d, 0.5) * 0.4);
        let ring = abs(d - age * 2.5);
        c += vec3<f32>(1.0, 0.8, 0.5) * exp(-ring * ring * 60.0) * exp(-age * 2.0) * 0.3;
        // the neutron: 59 units a second, gone in an instant, its streak stays
        let end = p + dir * min(age * 59.0, 12.0);
        let tail = p + dir * max(age * 59.0 - 8.0, 0.0);
        let h = n00_seg(ro, rd, tail, end);
        c += vec3<f32>(0.7, 0.85, 1.6) * n00_glow(h.x, 0.012) * exp(-age * 1.2) * 1.5;
    }
    return vec4<f32>(c, 0.0);
}
