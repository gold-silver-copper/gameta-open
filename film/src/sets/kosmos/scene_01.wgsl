// Scene 01 (inflation): the inflaton's quantum fluctuations on a plane
// (sim/s01.rs: every Fourier mode's exact de Sitter solution, inverse-
// FFT'd each frame; gstate from 16, 512x512 comoving cells; header 9 the
// wavenumber leaving the horizon, 10 the e-folds, 11 reheating). The view
// is a fixed physical patch: one world unit is the Hubble length, the
// ring is the horizon. The comoving grid and the frozen pattern stretch
// past it; inside, the jitter keeps freezing in.

fn map_01(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_01() -> Look {
    return o00_look();
}

fn o01_tap(x: i32, y: i32) -> f32 {
    return G(16 + (y & 511) * 512 + (x & 511));
}

fn o01_field(q: vec2<f32>) -> f32 {
    let p = q - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let s = f;
    return mix(mix(o01_tap(i.x, i.y), o01_tap(i.x + 1, i.y), s.x), mix(o01_tap(i.x, i.y + 1), o01_tap(i.x + 1, i.y + 1), s.x), s.y);
}

fn o01_grid(cell: vec2<f32>, step: f32, px: f32) -> f32 {
    let g = abs(fract(cell / step + 0.5) - 0.5) * step;
    let w = max(px * 1.2, 0.02);
    return 1.0 - smoothstep(0.0, w, min(g.x, g.y));
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let kexit = max(G(9), 1.0);
    let rh = G(11);
    var c = vec3<f32>(0.0);
    if (rd.y < -0.01) {
        let t = -ro.y / rd.y;
        let p = ro + rd * t;
        // one world unit is the Hubble length: 512 / kexit comoving cells
        let cpw = 512.0 / kexit;
        let cell = p.xz * cpw + vec2<f32>(256.0, 256.0);
        let v = o01_field(cell);
        let e = 0.6;
        let gx = o01_field(cell + vec2<f32>(e, 0.0)) - o01_field(cell - vec2<f32>(e, 0.0));
        let gz = o01_field(cell + vec2<f32>(0.0, e)) - o01_field(cell - vec2<f32>(0.0, e));
        // relief: the field as a surface lit from one side
        let n = normalize(vec3<f32>(-gx * 3.0, 1.0, -gz * 3.0));
        let lit = 0.55 + 0.6 * max(dot(n, normalize(vec3<f32>(0.5, 0.7, 0.3))), 0.0);
        let pos = vec3<f32>(1.0, 0.62, 0.22);
        let neg = vec3<f32>(0.22, 0.32, 1.0);
        let a = clamp(abs(v), 0.0, 2.0);
        var col = mix(neg, pos, step(0.0, v)) * (0.08 + 0.55 * a) * lit;
        // the comoving grid, three levels, each fading in as it is
        // stretched wide enough to see and out as it grows too wide
        let pxw = t * 0.003 * cpw;
        for (var lv = 0; lv < 3; lv++) {
            let stp = pow(8.0, f32(lv));
            let sw = stp / cpw;
            let vis = smoothstep(0.03, 0.12, sw) * smoothstep(6.0, 2.0, sw);
            col += vec3<f32>(0.45, 0.6, 0.85) * o01_grid(cell, stp, pxw) * vis * 0.22;
        }
        // the horizon: a ring of fixed physical size
        let r = length(p.xz);
        col += vec3<f32>(0.9, 0.95, 1.0) * exp(-pow((r - 1.0) / (0.012 * t), 2.0)) * 0.7 * (1.0 - rh);
        // reheating: the field's energy becomes hot plasma, brighter where
        // the fluctuation is
        let hot = mix(vec3<f32>(1.0, 0.5, 0.18), vec3<f32>(1.0, 0.9, 0.75), clamp(0.5 + 0.4 * v, 0.0, 1.0));
        col = mix(col, hot * (0.8 + 0.35 * v), rh);
        c = col * smoothstep(40.0, 6.0, t);
    }
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    c *= smoothstep(0.0, 0.07, s);
    return vec4<f32>(c, 1.0);
}
