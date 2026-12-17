// Two weights joined by a string over a pulley, in the plane z = 0: the wheel (radius
// D(0)) hung from a beam at y = D(1), turned through D(2) rad as far as the string has
// run over it; the string from each side of the wheel down to a block: the first (left)
// at height D(3) with half side D(4), the second (right) at D(5) with half side D(6),
// each block's side as its mass's cube root (the second not drawn at D(6) = 0, nor the
// string); on the first, D(7) upright forces of lengths D(8..): its weight (red), the
// string's pull (blue), a stop's push (grey), side by side just in front of it.

fn pulley_arrow(p: vec3<f32>, a: vec3<f32>, d: vec3<f32>) -> f32 {
    let l = length(d);
    if (l < 0.02) { return 1e3; }
    let u = d / l;
    let head = min(0.12, l * 0.45);
    let neck = a + d - u * head;
    let shaft = sd_capsule(p, a, neck, 0.018);
    let q = p - neck;
    let h = dot(q, u);
    let across = length(q - u * h);
    let cone = max(across - 0.055 * (1.0 - clamp(h / head, 0.0, 1.0)), max(-h, h - head));
    return min(shaft, cone * 0.7);
}

fn map_pulley(p: vec3<f32>) -> vec2<f32> {
    let r = D(0);
    let top = D(1);
    let c = vec3<f32>(0.0, top - r - 0.25, 0.0);
    // The beam and the hanger.
    var o = U2(sd_rbox(p - vec3<f32>(0.0, top + 0.08, 0.0), vec3<f32>(1.4, 0.08, 0.3), 0.02), 0.0);
    o = un(o, U2(sd_capsule(p, vec3<f32>(0.0, top, 0.0), c, 0.025), 0.0));
    // The wheel: a rim with a groove, its hub, six spokes turned as the string has run.
    let q = p - c;
    let rim = max(abs(length(q.xy) - r) - 0.035, abs(q.z) - 0.05);
    let groove = max(abs(length(q.xy) - r - 0.03) - 0.02, abs(q.z) - 0.02);
    o = un(o, U2(max(rim, -groove), 13.0));
    o = un(o, U2(sd_cyl(q.xzy, 0.06, 0.07), 0.0));
    let a = atan2(q.y, q.x) - D(2);
    let sector = TAU / 6.0;
    let b = a - sector * round(a / sector);
    let w = length(q.xy) * sin(b);
    let spoke = max(max(abs(w) - 0.015, abs(q.z) - 0.02), max(length(q.xy) - r, 0.05 - length(q.xy)));
    o = un(o, U2(spoke, 13.0));
    // The string over the top of the wheel and down each side to the blocks.
    let left = vec3<f32>(-r - 0.03, c.y, 0.0);
    let right = vec3<f32>(r + 0.03, c.y, 0.0);
    let b1 = vec3<f32>(-r - 0.03, D(3), 0.0);
    let b2 = vec3<f32>(r + 0.03, D(5), 0.0);
    if (D(6) > 0.0) {
        let s_over = max(abs(length(q.xy) - r - 0.03) - 0.006, max(-q.y, abs(q.z) - 0.006));
        o = un(o, U2(s_over, 18.0));
        o = un(o, U2(sd_capsule(p, left, b1 + vec3<f32>(0.0, D(4), 0.0), 0.006), 18.0));
        o = un(o, U2(sd_capsule(p, right, b2 + vec3<f32>(0.0, D(6), 0.0), 0.006), 18.0));
        o = un(o, U2(sd_rbox(p - b2, vec3<f32>(D(6)), 0.015), 12.0));
    }
    // The first block, hung by its top.
    o = un(o, U2(sd_rbox(p - b1, vec3<f32>(D(4)), 0.015), 1.0));
    // Its forces, from its middle, side by side just in front of it.
    let m1 = b1 + vec3<f32>(-0.09, 0.0, D(4) + 0.08);
    let n = i32(D(7));
    for (var i = 0; i < 3; i++) {
        if (i >= n) { break; }
        let mat = select(select(13.0, 19.0, i == 1), 20.0, i == 0);
        let at = m1 + vec3<f32>(0.09 * f32(i), 0.0, 0.0);
        o = un(o, U2(pulley_arrow(p, at, vec3<f32>(0.0, D(8 + i), 0.0)), mat));
    }
    // The floor far below.
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -2.25, 0.0), vec3<f32>(1.6, 0.03, 0.6)), 0.0));
    return o;
}

fn paint_pulley(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_pulley(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
