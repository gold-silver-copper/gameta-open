// A bead threaded on a hilly wire, in the plane z = 0, the ground at y = 0: the wire
// through D(7) heights D(16 + i) at x = D(8) + i D(9) (scene units), on posts; the
// bead at (D(0), D(1)) with its velocity (D(2), D(3)) along the wire; a rough wire when
// D(10) = 1, no higher than D(11). Beside it two glass columns D(6) tall, filled D(4) with the energy of
// motion (gold) and D(5) with the energy of height (blue), a kilogram's worth each.

fn coaster_h(i: i32) -> vec2<f32> {
    let n = i32(D(7));
    let j = clamp(i, 0, n - 1);
    return vec2<f32>(D(8) + f32(j) * D(9), D(16 + j));
}

fn coaster_arrow(p: vec3<f32>, a: vec3<f32>, d: vec3<f32>) -> f32 {
    let l = length(d);
    if (l < 0.02) { return 1e3; }
    let u = d / l;
    let head = min(0.1, l * 0.45);
    let neck = a + d - u * head;
    let shaft = sd_capsule(p, a, neck, 0.014);
    let q = p - neck;
    let h = dot(q, u);
    let across = length(q - u * h);
    let cone = max(across - 0.045 * (1.0 - clamp(h / head, 0.0, 1.0)), max(-h, h - head));
    return min(shaft, cone * 0.7);
}

fn map_coaster(p: vec3<f32>) -> vec2<f32> {
    let n = i32(D(7));
    let dx = D(9);
    let x0 = D(8);
    // The wire: the nearest few pieces of the line through the heights. Pieces farther
    // along than those are at least that far away, so the distance never overshoots.
    let k = i32(floor((p.x - x0) / dx));
    // Pieces farther along are at least 3 dx away, and every piece lies in the box from the
    // ground to the highest point, end to end.
    let half = vec3<f32>(0.5 * f32(n - 1) * dx, 0.5 * D(11), 0.0);
    let boxed = sd_box(p - vec3<f32>(x0 + half.x, half.y, 0.0), half) - 0.012;
    var wire = max(3.0 * dx, boxed);
    for (var i = -3; i <= 3; i++) {
        let j = k + i;
        if (j < 0 || j >= n - 1) { continue; }
        let a = coaster_h(j);
        let b = coaster_h(j + 1);
        wire = min(wire, sd_capsule(p, vec3<f32>(a, 0.0), vec3<f32>(b, 0.0), 0.012));
    }
    let rail = select(22.0, 21.0, D(10) > 0.5);
    var o = U2(wire, rail);
    // Posts every fourth height, each on a foot.
    let pj = clamp(round((p.x - x0) / (4.0 * dx)), 0.0, floor(f32(n - 1) / 4.0));
    let post = coaster_h(i32(pj) * 4);
    o = un(o, U2(sd_box(p - vec3<f32>(post.x, post.y * 0.5, -0.03), vec3<f32>(0.008, post.y * 0.5, 0.008)), 13.0));
    o = un(o, U2(sd_box(p - vec3<f32>(post.x, 0.01, -0.03), vec3<f32>(0.05, 0.01, 0.05)), 13.0));
    // The ground.
    o = un(o, U2(sd_box(p - vec3<f32>(0.3, -0.03, 0.0), vec3<f32>(2.6, 0.03, 1.0)), 0.0));
    // The bead on the wire, and its velocity.
    let c = vec3<f32>(D(0), D(1), 0.0);
    o = un(o, U2(sd_sphere(p - c, 0.075), 19.0));
    o = un(o, U2(coaster_arrow(p, c, vec3<f32>(D(2), D(3), 0.0)), 18.0));
    // The two columns: a ring at each end of a tube held by two rods, the energy inside.
    let full = D(6);
    for (var i = 0; i < 2; i++) {
        let base = vec3<f32>(2.05 + 0.26 * f32(i), 0.0, 0.0);
        let q = p - base - vec3<f32>(0.0, full * 0.5, 0.0);
        let rods = vec3<f32>(abs(q.x) - 0.087, q.y, q.z + 0.03);
        o = un(o, U2(sd_cyl(rods, 0.006, full * 0.5), 13.0));
        let ends = vec3<f32>(q.x, abs(q.y) - full * 0.5, q.z);
        o = un(o, U2(sd_torus(ends, 0.087, 0.008), 13.0));
        let e = max(D(4 + i), 0.0005);
        let liquid = sd_cyl(p - base - vec3<f32>(0.0, e * 0.5, 0.0), 0.075, e * 0.5);
        o = un(o, U2(liquid, select(19.0, 18.0, i == 0)));
    }
    return o;
}

fn paint_coaster(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_coaster(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
