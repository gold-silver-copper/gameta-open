// Scene 07 (unschaerfe): phase space, x across and p into the picture.
// The Wigner function W(x, p) of the trapped particle (sim/s07.rs: the
// state on the CPU by split-step FFT, W on the GPU, 256 x 256) stands as a
// landscape: gold where positive, blue where it dips below zero. Its
// shadows are drawn on two dark glass walls: |psi(x)|^2 on the back wall
// (orange), |phi(p)|^2 on the left wall (blue), each bracketed by its
// spread. A bar along the top of the back wall is dx dp, its tick 1/2:
// the bar touches the tick and never falls short of it.

const Z07_QB: i32 = 133184;

fn map_07(p: vec3<f32>) -> vec2<f32> {
    var r = un(z00_floor(p, -1.2), U2(sd_rbox(p - vec3<f32>(0.0, -1.1, 0.0), vec3<f32>(3.15, 0.05, 3.15), 0.02), 6.0));
    r = un(r, U2(sd_box(p - vec3<f32>(0.0, 0.4, -3.32), vec3<f32>(3.3, 1.6, 0.03)), 2.0));
    r = un(r, U2(sd_box(p - vec3<f32>(-3.32, 0.4, 0.0), vec3<f32>(0.03, 1.6, 3.3)), 2.0));
    return r;
}

fn look_07() -> Look {
    var l = z00_look(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    return l;
}

fn z07_m(base: i32, u: f32) -> f32 {
    let x = clamp(u, 0.0, 1.0) * 255.0;
    let i = i32(floor(x));
    return mix(G(base + i), G(base + min(i + 1, 255)), x - f32(i));
}

// A marginal on a wall: s is the position along it (-3..3 world), y the
// height; the curve rises from y0 by its value.
fn z07_curve(s: f32, y: f32, v: f32, col: vec3<f32>, mean: f32, spread: f32) -> vec3<f32> {
    let y0 = 0.03;
    let h = y0 + v * 0.9;
    var c = vec3<f32>(0.0);
    let fill = step(y0, y) * step(y, h);
    c += col * (fill * (0.08 + 0.35 * (y - y0) / max(h - y0, 0.01)) + z00_glow(y - h, 0.012) * 1.4);
    c += vec3<f32>(0.5, 0.55, 0.7) * z00_glow(y - y0, 0.004) * 0.6;
    // the spread: brackets at mean +- spread
    let b = min(abs(s - mean - spread), abs(s - mean + spread));
    c += vec3<f32>(1.0, 0.95, 0.85) * z00_glow(b, 0.008) * step(y, y0 + 1.6) * step(y0, y) * 0.35;
    return c;
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    var tend = tmax;
    let s = z04_surface(ro, rd, tmax, 1.0, vec3<f32>(0.35, 0.42, 0.7));
    if (s.w > 0.0) {
        c = s.rgb;
        a = 1.0;
        tend = s.w;
    }
    let mx = G(16) * 0.5;
    let mp = -G(17) * 0.5;
    let dx = G(18) * 0.5;
    let dp = G(19) * 0.5;
    // the back wall: |psi(x)|^2, x = 2 X
    let tb = z00_plane(ro, rd, vec3<f32>(0.0, 0.0, 1.0), -3.285);
    if (tb > 0.0 && tb < tend) {
        let p = ro + rd * tb;
        if (abs(p.x) < 3.0 && p.y > -1.0 && p.y < 1.95) {
            let v = z07_m(Z07_QB, (p.x * 2.0 + 6.0) / 12.0);
            c += z07_curve(p.x, p.y, v, vec3<f32>(1.5, 0.55, 0.12), mx, dx);
            // dx dp along the top: 1/2 is a tick at 1 unit in
            let bar = clamp(G(20), 0.0, 3.0) * 2.0;
            let y = p.y - 1.82;
            let on = step(-3.0, p.x) * step(p.x, -3.0 + bar);
            c += vec3<f32>(1.2, 1.0, 0.6) * on * smoothstep(0.04, 0.02, abs(y)) * 0.6;
            c += vec3<f32>(1.0) * z00_glow(p.x + 2.0, 0.01) * smoothstep(0.09, 0.05, abs(y)) * 1.2;
        }
    }
    // the left wall: |phi(p)|^2, p = -2 Z
    let tl = z00_plane(ro, rd, vec3<f32>(1.0, 0.0, 0.0), -3.285);
    if (tl > 0.0 && tl < tend) {
        let p = ro + rd * tl;
        if (abs(p.z) < 3.0 && p.y > -1.0 && p.y < 1.95) {
            let v = z07_m(Z07_QB + 256, (-p.z * 2.0 + 6.0) / 12.0);
            c += z07_curve(p.z, p.y, v, vec3<f32>(0.25, 0.6, 1.6), mp, dp);
        }
    }
    // the axes through the origin, faint, on the landscape's floor
    let tf = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), 0.0);
    if (tf > 0.0 && tf < tend + 0.01) {
        let p = ro + rd * tf;
        if (abs(p.x) < 3.0 && abs(p.z) < 3.0) {
            c += vec3<f32>(0.45, 0.5, 0.7) * (z00_glow(p.x, 0.006) + z00_glow(p.z, 0.006)) * 0.5;
        }
    }
    return vec4<f32>(c, a);
}
