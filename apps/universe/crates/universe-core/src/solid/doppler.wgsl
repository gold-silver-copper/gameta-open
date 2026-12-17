// A siren driving along a road, and its sound: the ground at y = 0, the road along x
// (D(0) scene units a metre); the car at x = D(1) (its size the picture's), its lamp as
// bright as D(2) (the siren's turning vector, from its angle); D(3) crests, each a dome
// of air as far out as sound has carried it, from where the car was when it left: crest
// i from x = D(16 + 2 i) with radius D(17 + 2 i), its ring on the ground D(7) wide;
// a listener at each end of the road, x = ±D(6), lit D(4) (ahead) and D(5) (behind) as a
// crest reaches them.

fn map_doppler(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 14.0);
    // The car: a body, a cab, four wheels, the siren's lamp on the roof.
    let c = p - vec3<f32>(D(1), 0.0, 0.0);
    o = un(o, U2(sd_rbox(c - vec3<f32>(0.0, 0.055, 0.0), vec3<f32>(0.11, 0.03, 0.05), 0.012), 20.0));
    o = un(o, U2(sd_rbox(c - vec3<f32>(-0.015, 0.1, 0.0), vec3<f32>(0.055, 0.025, 0.045), 0.012), 13.0));
    let w = vec3<f32>(abs(c.x) - 0.065, c.y - 0.028, abs(c.z) - 0.05);
    o = un(o, U2(sd_cyl(w.xzy, 0.026, 0.01), 0.0));
    o = un(o, U2(sd_sphere(c - vec3<f32>(-0.015, 0.14, 0.0), 0.018), select(13.0, 8.0, D(2) > 0.5)));
    // The two listeners: a post with a microphone's head, lit as a crest arrives.
    for (var i = 0; i < 2; i++) {
        let x = select(-D(6), D(6), i == 0);
        let q = p - vec3<f32>(x, 0.0, 0.16);
        o = un(o, U2(sd_capsule(q, vec3<f32>(0.0), vec3<f32>(0.0, 0.16, 0.0), 0.008), 13.0));
        o = un(o, U2(sd_sphere(q - vec3<f32>(0.0, 0.18, 0.0), 0.028), select(13.0, 8.0, D(4 + i) > 0.5)));
    }
    return o;
}

fn paint_doppler(p: vec3<f32>) -> vec3<f32> {
    // The road, its dashed middle line, and the ground round it.
    var c = vec3<f32>(0.01, 0.013, 0.022);
    if (abs(p.z) < 0.09) {
        c = vec3<f32>(0.022, 0.024, 0.03);
        let dash = step(0.5, fract(p.x * 4.0)) * (1.0 - smoothstep(0.003, 0.006, abs(p.z)));
        c += lin(INK_GOLD) * 0.12 * dash;
    }
    // Each crest's ring where its dome meets the ground.
    let n = i32(D(3));
    var ring = 0.0;
    for (var i = 0; i < 24; i++) {
        if (i >= n) { break; }
        let r = length(vec2<f32>(p.x - D(16 + 2 * i), p.z));
        ring = max(ring, 1.0 - smoothstep(0.0, D(7), abs(r - D(17 + 2 * i))));
    }
    c += lin(INK_COOL) * 0.9 * ring;
    return c;
}

fn vol_doppler(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // The domes: thin shells of air, brighter where the ray grazes them.
    let n = i32(D(3));
    var g = vec3<f32>(0.0);
    for (var i = 0; i < 24; i++) {
        if (i >= n) { break; }
        let c = vec3<f32>(D(16 + 2 * i), 0.0, 0.0);
        let r = D(17 + 2 * i);
        let h = ball(ro, rd, c, r);
        if (h.y < h.x) { continue; }
        for (var k = 0; k < 2; k++) {
            let t = select(h.y, h.x, k == 0);
            if (t <= 0.0 || t >= tmax) { continue; }
            let q = ro + rd * t;
            if (q.y < 0.0) { continue; }
            let graze = 1.0 / max(abs(dot(normalize(q - c), rd)), 0.15);
            g += lin(INK_COOL) * 0.0012 * graze * graze;
        }
    }
    return vec4<f32>(g, 0.0);
}
