// An electron's wave in a well, along x from 0 to D(0): hard walls at both ends (D(1) = 1)
// or a proton at x = 0 (D(1) = 0); the wave stepped out, through D(2) points
// (D(16 + 2 i), D(17 + 2 i)) in the plane z = 0, bright when the energy is found (D(5) = 1);
// under it, a cloud round y = -0.9 as dense at each place as ψ² there, from D(6) values
// D(220 + i) evenly along; to the right a ladder: D(3) levels at heights D(300 + i), lit
// when found (D(320 + i) = 1), and the guess now at height D(4).

fn wb_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>, tmax: f32) -> f32 {
    let ab = b - a;
    let w0 = ro - a;
    let bb = dot(rd, ab);
    let cc = max(dot(ab, ab), 1e-8);
    let dd = dot(rd, w0);
    let ee = dot(ab, w0);
    let den = max(cc - bb * bb, 1e-8);
    let sv = clamp((ee - bb * dd) / den, 0.0, 1.0);
    let q = a + ab * sv;
    let tr = dot(q - ro, rd);
    if (tr <= 0.0 || tr >= tmax) { return 1e3; }
    return length(ro + rd * tr - q);
}

fn wb_density(x: f32) -> f32 {
    let n = i32(D(6));
    let u = clamp(x / D(0), 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(u)), n - 2);
    return mix(D(220 + i), D(221 + i), u - f32(i));
}

fn map_wavebox(p: vec3<f32>) -> vec2<f32> {
    let len = D(0);
    // The base, and the walls or the proton.
    var o = U2(sd_box(p - vec3<f32>(len * 0.5, -1.45, 0.0), vec3<f32>(len * 0.5 + 1.6, 0.02, 1.0)), 0.0);
    if (D(1) > 0.5) {
        for (var s = 0; s < 2; s++) {
            let x = select(len + 0.03, -0.03, s == 0);
            o = un(o, U2(sd_rbox(p - vec3<f32>(x, -0.4, 0.0), vec3<f32>(0.03, 1.05, 0.4), 0.01), 13.0));
        }
    } else {
        o = un(o, U2(sd_sphere(p - vec3<f32>(0.0, 0.0, 0.0), 0.06), 8.0));
    }
    // The ladder: a post, a rung for every level, the guess now as a gold bead.
    let lx = len + 0.7;
    o = un(o, U2(sd_capsule(p, vec3<f32>(lx, -1.43, 0.0), vec3<f32>(lx, 1.1, 0.0), 0.012), 13.0));
    let m = i32(D(3));
    for (var i = 0; i < 8; i++) {
        if (i >= m) { break; }
        let y = D(300 + i);
        let mat = select(13.0, 19.0, D(320 + i) > 0.5);
        o = un(o, U2(sd_capsule(p, vec3<f32>(lx - 0.25, y, 0.0), vec3<f32>(lx + 0.25, y, 0.0), 0.012), mat));
    }
    o = un(o, U2(sd_sphere(p - vec3<f32>(lx, D(4), 0.05), 0.035), 18.0));
    return o;
}

fn paint_wavebox(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_wavebox(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var g = vec3<f32>(0.0);
    // The wave, and its axis.
    let n = i32(D(2));
    var near = 1e3;
    for (var i = 0; i < 95; i++) {
        if (i + 1 >= n) { break; }
        let j = 16 + 2 * i;
        near = min(near, wb_seg(ro, rd, vec3<f32>(D(j), D(j + 1), 0.0), vec3<f32>(D(j + 2), D(j + 3), 0.0), tmax));
    }
    let lit = 0.5 + 0.5 * D(5);
    g += lin(INK_COOL) * lit * (1.2 * exp(-near * near / 0.00008) + 0.15 * exp(-near * near / 0.003));
    let axis = wb_seg(ro, rd, vec3<f32>(0.0), vec3<f32>(D(0), 0.0, 0.0), tmax);
    g += lin(INK_MUTED) * 0.2 * exp(-axis * axis / 0.00002);
    // The cloud: as dense at each place as ψ², round the line y = -0.9.
    let c = vec3<f32>(0.0, -0.9, 0.0);
    let r = 0.32;
    let oy = ro - c;
    let a = dot(rd.yz, rd.yz);
    let b = dot(oy.yz, rd.yz);
    let cc = dot(oy.yz, oy.yz) - r * r;
    let h = b * b - a * cc;
    if (h > 0.0 && a > 1e-8) {
        let s = sqrt(h);
        var t0 = max((-b - s) / a, 0.0);
        let t1 = min((-b + s) / a, tmax);
        let steps = 24;
        let dt = (t1 - t0) / f32(steps);
        for (var i = 0; i < steps; i++) {
            if (t1 <= t0) { break; }
            let q = ro + rd * (t0 + (f32(i) + 0.5) * dt) - c;
            if (q.x < 0.0 || q.x > D(0)) { continue; }
            let fall = exp(-dot(q.yz, q.yz) / 0.025);
            g += lin(INK_COOL) * wb_density(q.x) * fall * dt * 2.2;
        }
    }
    return vec4<f32>(g, 0.0);
}
