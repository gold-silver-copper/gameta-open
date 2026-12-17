// Scene 03 (netz): the cosmic web. 262,144 dark-matter particles under
// their own gravity (sim/s03.rs: particle-mesh, 128^3 FFT Poisson solve,
// all on the GPU), from a nearly uniform start at z = 24 to today. The GPU
// splats every particle into the picture from the camera flying through
// the periodic box; here it is shown, with a soft glow round the dense
// knots where the halos sit.

fn map_03(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_03() -> Look {
    return o00_look();
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_03();
    let px = o00_px(rd, l);
    var c = o00_acc(px, 0.06);
    // a filmic shoulder: the halos burn white, the filaments stay coloured
    c = c / (1.0 + 0.35 * max(max(c.r, c.g), c.b)) * 1.3;
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    c *= smoothstep(0.0, 0.06, s);
    return vec4<f32>(c, 1.0);
}
