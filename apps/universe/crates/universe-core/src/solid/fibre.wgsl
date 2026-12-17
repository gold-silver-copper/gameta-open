// A glass fibre along x from -D(0) to D(0): a core of radius D(1) inside a cladding of
// radius D(2); a lamp at its near end and a detector at its far end lit D(3) (the share
// that arrives); the ray's D(4) pieces, piece i from (D(16 + 8 i), D(17 + 8 i)) to
// (D(18 + 8 i), D(19 + 8 i)) in the plane z = 0, as bright as D(20 + 8 i), and what leaks
// out of the core where it meets the wall, D(21 + 8 i) as bright, along
// (D(22 + 8 i), D(23 + 8 i)).

fn fibre_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>, tmax: f32) -> f32 {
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

fn map_fibre(p: vec3<f32>) -> vec2<f32> {
    let half = D(0);
    // The lamp, the detector at the far end, two clamps, the floor.
    var o = U2(sd_sphere(p - vec3<f32>(-half - 0.18, 0.0, 0.0), 0.1), 8.0);
    let det = p - vec3<f32>(half + 0.08, 0.0, 0.0);
    o = un(o, U2(sd_rbox(det - vec3<f32>(0.06, 0.0, 0.0), vec3<f32>(0.05, 0.3, 0.3), 0.02), 0.0));
    o = un(o, U2(sd_cyl(det.yxz, D(1), 0.012), select(13.0, 8.0, D(3) > 0.05)));
    for (var s = -1; s <= 1; s += 2) {
        let c = p - vec3<f32>(f32(s) * half * 0.6, 0.0, 0.0);
        let clamp_ring = max(abs(length(c.yz) - D(2) - 0.02) - 0.02, abs(c.x) - 0.05);
        o = un(o, U2(clamp_ring, 0.0));
        o = un(o, U2(sd_box(c - vec3<f32>(0.0, -D(2) - 0.3, 0.0), vec3<f32>(0.03, 0.28, 0.08)), 0.0));
    }
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -D(2) - 0.6, 0.0), vec3<f32>(half + 1.0, 0.02, 1.2)), 0.0));
    return o;
}

fn paint_fibre(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_fibre(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var g = vec3<f32>(0.0);
    // The glass: the core's and the cladding's surfaces, bright where the ray grazes them.
    for (var k = 0; k < 2; k++) {
        let r = select(D(2), D(1), k == 0);
        let a = dot(rd.yz, rd.yz);
        let b = dot(ro.yz, rd.yz);
        let c = dot(ro.yz, ro.yz) - r * r;
        let h = b * b - a * c;
        if (h < 0.0 || a < 1e-8) { continue; }
        let s = sqrt(h);
        for (var e = 0; e < 2; e++) {
            let t = (-b + select(s, -s, e == 0)) / a;
            if (t <= 0.0 || t >= tmax) { continue; }
            let q = ro + rd * t;
            if (abs(q.x) > D(0)) { continue; }
            let n = normalize(vec3<f32>(0.0, q.y, q.z));
            let graze = 1.0 - abs(dot(n, rd));
            let tint = select(vec3<f32>(0.4, 0.55, 0.75), vec3<f32>(0.5, 0.75, 0.9), k == 0);
            g += tint * (0.02 + 0.22 * pow(graze, 4.0));
        }
    }
    // The ray, piece by piece, and what leaks from each meeting.
    let m = i32(D(4));
    for (var i = 0; i < 48; i++) {
        if (i >= m) { break; }
        let j = 16 + 8 * i;
        let a = vec3<f32>(D(j), D(j + 1), 0.0);
        let b = vec3<f32>(D(j + 2), D(j + 3), 0.0);
        let d = fibre_seg(ro, rd, a, b, tmax);
        g += lin(INK_GOLD) * D(j + 4) * (1.1 * exp(-d * d / 0.00008) + 0.12 * exp(-d * d / 0.003));
        if (D(j + 5) > 0.002) {
            let out = b + vec3<f32>(D(j + 6), D(j + 7), 0.0) * 0.3;
            let dl = fibre_seg(ro, rd, b, out, tmax);
            g += lin(INK_GOLD) * D(j + 5) * 0.8 * exp(-dl * dl / 0.00006);
        }
    }
    return vec4<f32>(g, 0.0);
}
