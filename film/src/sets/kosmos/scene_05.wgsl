// Scene 05 (kollision): two disc galaxies collide (sim/s05.rs: 196,608
// stars and gas clouds in the field of two merging dark halos, Toomre's
// method, with Kennicutt-Schmidt star formation in the compressed gas).
// The GPU splats every particle into the picture; here it is shown over
// a faint sky, with a glow round the dense cores and the starburst.

fn map_05(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_05() -> Look {
    return o00_look();
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_05();
    var c = o00_acc(o00_px(rd, l), 0.08);
    c = c / (1.0 + 0.25 * max(max(c.r, c.g), c.b)) * 1.25;
    c += o00_stars(rd, 0.12) * 0.12 * G(8);
    return vec4<f32>(c, 1.0);
}
