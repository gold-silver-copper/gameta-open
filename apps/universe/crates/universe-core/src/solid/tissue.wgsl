// An ultrasound probe on a block of tissue, cut open in front: the skin at y = 0, the
// boundary D(0) below it, an organ under that; the block D(1) wide and deep; the sound in
// the tissue painted on the cut face, gold where the model pushes a piece one way and blue
// the other, from D(2) places evenly from the skin down to the boundary, D(16 + i) (signed,
// of the strongest); the probe pressed to the skin, its face glowing D(3) as loud as it
// hears now.

fn tissue_shift(y: f32) -> f32 {
    let n = i32(D(2));
    let u = clamp(-y / D(0), 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(u)), n - 2);
    return mix(D(16 + i), D(17 + i), u - f32(i));
}

fn map_tissue(p: vec3<f32>) -> vec2<f32> {
    let deep = D(0);
    let w = D(1);
    // The tissue down to the boundary, the organ under it (both cut open in front).
    let tissue = sd_box(p - vec3<f32>(0.0, -deep * 0.5, 0.0), vec3<f32>(w, deep * 0.5, w));
    var o = U2(tissue, 14.0);
    let organ = sd_box(p - vec3<f32>(0.0, -deep - 0.2, 0.0), vec3<f32>(w, 0.2, w));
    o = un(o, U2(organ, 20.0));
    // The probe: a rounded body on the skin, its face, its cable up and away.
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, 0.2, 0.0), vec3<f32>(0.1, 0.2, 0.16), 0.04), 13.0));
    o = un(o, U2(sd_cyl(p - vec3<f32>(0.0, 0.012, 0.0), 0.13, 0.012), select(13.0, 8.0, D(3) > 0.3)));
    o = un(o, U2(sd_capsule(p, vec3<f32>(0.0, 0.4, 0.0), vec3<f32>(-0.4, 0.9, -0.3), 0.02), 0.0));
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -deep - 0.42, 0.0), vec3<f32>(w + 1.0, 0.02, w + 0.8)), 0.0));
    return o;
}

fn paint_tissue(p: vec3<f32>) -> vec3<f32> {
    let base = lin(INK_WARM) * 0.05;
    // The sound shows on the cut face; the skin and sides are plain tissue.
    if (p.z < D(1) - 0.004) { return base; }
    let v = tissue_shift(p.y);
    let col = select(lin(INK_COOL), lin(INK_GOLD), v > 0.0);
    return base + col * abs(v) * 1.4;
}

fn vol_tissue(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
