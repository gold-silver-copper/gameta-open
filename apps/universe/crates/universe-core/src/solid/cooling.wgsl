// A hot block cooling through a bar into a cold bath: the block's face at x = 0 (the block
// to its left), coloured as warm as D(0) (0 the bath's warmth, 1 where it began); the bar
// from x = 0 to D(3) along the axis at y = 0, in D(2) stretches, stretch i tinted by how
// many of the heat's walkers are there, D(16 + i) of the most (cut in the middle when
// D(1) = 0); the bath, a glass beaker of cold water, from x = D(3).

fn cool_heat(f: f32) -> vec3<f32> {
    return mix(lin(INK_COOL) * 0.25, lin(INK_HOT) * 0.9, clamp(f, 0.0, 1.0));
}

fn map_cooling(p: vec3<f32>) -> vec2<f32> {
    let len = D(3);
    // The floor and a bench.
    var o = U2(sd_box(p - vec3<f32>(len * 0.5, -0.62, 0.0), vec3<f32>(len * 0.5 + 1.6, 0.02, 1.2)), 0.0);
    // The block, on two feet.
    o = un(o, U2(sd_rbox(p - vec3<f32>(-0.3, 0.0, 0.0), vec3<f32>(0.3, 0.3, 0.3), 0.02), 14.0));
    o = un(o, U2(sd_box(p - vec3<f32>(-0.3, -0.45, 0.0), vec3<f32>(0.04, 0.15, 0.2)), 0.0));
    // The bar, cut in the middle when taken away.
    var bar = sd_rbox(p - vec3<f32>(len * 0.5, 0.0, 0.0), vec3<f32>(len * 0.5, 0.07, 0.07), 0.008);
    if (D(1) < 0.5) {
        bar = max(bar, -(abs(p.x - len * 0.5) - 0.04));
    }
    o = un(o, U2(bar, 14.0));
    // Its cold end held in the water.
    o = un(o, U2(sd_rbox(p - vec3<f32>(len + 0.12, 0.0, 0.0), vec3<f32>(0.12, 0.04, 0.04), 0.006), 13.0));
    // The beaker: its rim and two rods behind; the water inside.
    let b = p - vec3<f32>(len + 0.32, -0.6, 0.0);
    o = un(o, U2(sd_torus(b - vec3<f32>(0.0, 0.85, 0.0), 0.33, 0.012), 13.0));
    o = un(o, U2(sd_cyl(b - vec3<f32>(0.0, 0.01, 0.0), 0.34, 0.012), 13.0));
    let rods = vec3<f32>(abs(b.x) - 0.33, b.y - 0.43, b.z + 0.08);
    o = un(o, U2(sd_cyl(rods, 0.008, 0.42), 13.0));
    o = un(o, U2(sd_cyl(b - vec3<f32>(0.0, 0.36, 0.0), 0.31, 0.35), 19.0));
    return o;
}

fn paint_cooling(p: vec3<f32>) -> vec3<f32> {
    if (p.x < 0.002) {
        return cool_heat(D(0)) * 0.7;
    }
    let n = i32(D(2));
    let i = clamp(i32(floor(p.x / D(3) * f32(n))), 0, n - 1);
    return cool_heat(D(16 + i) * D(0));
}

fn vol_cooling(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
