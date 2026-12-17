// An alpha particle flung past a nucleus, seen on the nucleus's push: the plane y = 0 is
// the plane the alpha flies in (D(0) scene units a femtometre), and over each place the
// ground stands as high as the push's energy there against the alpha's, D(2) at the
// head-on stopping distance D(1) fm (as d / r: the push's energy falls as one over the
// distance), up to D(10) times that. The alpha at (D(3), D(4)) when D(5) = 1, on the ground
// at its height; its path through D(6) points D(16 + 2 i), D(17 + 2 i) painted on the
// ground; D(7) earlier paths of 16 points each from D(144); a low round screen of radius
// D(9) with a green mark at each of D(8) angles from D(336) (radians, the way each shot
// left, turned the model's way).

fn ruth_height(r: f32) -> f32 {
    let d = D(1) * D(0);
    if (d <= 0.0) { return 0.0; }
    return D(2) * min(d / max(r, 1e-4), D(10));
}

fn ruth_slope(r: f32) -> f32 {
    let d = D(1) * D(0);
    if (d <= 0.0 || d / max(r, 1e-4) > D(10)) { return 0.0; }
    return D(2) * d / (r * r);
}

fn ruth_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
    return length(pa - ba * h);
}

fn map_rutherford(p: vec3<f32>) -> vec2<f32> {
    let r = length(p.xz);
    let ground = (p.y - ruth_height(r)) / sqrt(1.0 + ruth_slope(r) * ruth_slope(r));
    let reach = D(9) + 0.12;
    var o = U2(max(max(ground, r - reach), -p.y - 0.05), 14.0);
    o = un(o, U2(max(abs(p.y + 0.08) - 0.04, r - reach - 0.02), 0.0));
    // The screen: a low ring wall all round.
    let wall = max(abs(r - D(9)) - 0.012, abs(p.y - 0.07) - 0.07);
    o = un(o, U2(wall, 14.0));
    // The nucleus on its peak.
    if (D(1) > 0.0) {
        let top = ruth_height(0.0);
        o = un(o, U2(sd_sphere(p - vec3<f32>(0.0, top + 0.03, 0.0), 0.03), 8.0));
    } else {
        o = un(o, U2(sd_torus(p - vec3<f32>(0.0, 0.01, 0.0), 0.03, 0.006), 13.0));
    }
    // The alpha where it is.
    if (D(5) > 0.5) {
        let a = vec2<f32>(D(3), D(4));
        let c = vec3<f32>(a.x, ruth_height(length(a)) + 0.03, a.y);
        o = un(o, U2(sd_sphere(p - c, 0.03), 19.0));
    }
    return o;
}

fn paint_rutherford(p: vec3<f32>) -> vec3<f32> {
    let r = length(p.xz);
    // The screen: dark, green where a shot struck it.
    if (abs(r - D(9)) < 0.03 && p.y > 0.005) {
        let a = atan2(-p.z, p.x);
        var lit = 0.0;
        for (var i = 0; i < 60; i++) {
            if (i >= i32(D(8))) { break; }
            var da = abs(a - D(336 + i));
            da = min(da, TAU - da);
            lit = max(lit, smoothstep(0.035, 0.012, da));
        }
        return lin(INK_GREEN) * (0.04 + 1.4 * lit);
    }
    var c = vec3<f32>(0.012, 0.016, 0.03);
    // Lines of equal height: every quarter of the alpha's energy, gold where the push's
    // energy is all of it (where a head-on shot stops).
    let d = D(1) * D(0);
    if (d > 0.0) {
        let e = d / max(r, 1e-4);
        // About a pixel's worth of e at this distance (e changes by d / r² a unit).
        let w = max(0.004 * d / max(r * r, 1e-6), 1e-4);
        let q = e * 4.0;
        let line = 1.0 - smoothstep(0.0, 6.0 * w, abs(q - round(q)));
        c += lin(INK_MUTED) * 0.08 * line * step(e, D(10) - 0.01);
        let gold = 1.0 - smoothstep(0.0, 2.0 * w, abs(e - 1.0));
        c += lin(INK_GOLD) * 1.2 * gold;
    }
    // The earlier paths, dim, and this one, bright.
    let pp = p.xz;
    var old = 1e3;
    let paths = i32(D(7));
    for (var k = 0; k < 6; k++) {
        if (k >= paths) { break; }
        for (var i = 0; i < 15; i++) {
            let j = 144 + (k * 16 + i) * 2;
            old = min(old, ruth_seg(pp, vec2<f32>(D(j), D(j + 1)), vec2<f32>(D(j + 2), D(j + 3))));
        }
    }
    c += lin(INK_MUTED) * 0.35 * smoothstep(0.012, 0.004, old);
    var now = 1e3;
    let n = i32(D(6));
    for (var i = 0; i < 63; i++) {
        if (i + 1 >= n) { break; }
        let j = 16 + i * 2;
        now = min(now, ruth_seg(pp, vec2<f32>(D(j), D(j + 1)), vec2<f32>(D(j + 2), D(j + 3))));
    }
    c += lin(INK_COOL) * (1.6 * smoothstep(0.012, 0.003, now) + 0.25 * smoothstep(0.06, 0.0, now));
    return c;
}

fn vol_rutherford(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
