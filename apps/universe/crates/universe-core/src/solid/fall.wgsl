// A skydiver falling belly down, one scene unit a metre: the torso along x at the origin,
// arms and legs spread D(0) wide (the drag area set); from the middle their weight
// (red, down, D(1) long) and the air's drag (green, up, D(2) long; none when D(2) = 0); the
// air streaming up past: 60 streaks at fixed places across, each risen D(3) (as far as the
// diver has fallen, drawn small) round a column D(6) tall, each D(4) long (as fast as they
// fall).

fn fall_arrow(p: vec3<f32>, a: vec3<f32>, d: vec3<f32>) -> f32 {
    let l = length(d);
    if (l < 0.02) { return 1e3; }
    let u = d / l;
    let head = min(0.16, l * 0.45);
    let neck = a + d - u * head;
    let shaft = sd_capsule(p, a, neck, 0.022);
    let q = p - neck;
    let h = dot(q, u);
    let across = length(q - u * h);
    let cone = max(across - 0.065 * (1.0 - clamp(h / head, 0.0, 1.0)), max(-h, h - head));
    return min(shaft, cone * 0.7);
}

fn map_fall(p: vec3<f32>) -> vec2<f32> {
    let w = D(0) * 0.5;
    // Torso, head, and the limbs out to the width set (arms forward, legs back).
    var body = sd_capsule(p, vec3<f32>(-0.32, 0.0, 0.0), vec3<f32>(0.3, 0.0, 0.0), 0.15);
    body = smin(body, sd_sphere(p - vec3<f32>(0.55, 0.04, 0.0), 0.11), 0.05);
    let q = vec3<f32>(p.x, p.y, abs(p.z));
    let arm = sd_capsule(q, vec3<f32>(0.25, 0.0, 0.12), vec3<f32>(0.25 + 0.35, 0.05, w), 0.05);
    let leg = sd_capsule(q, vec3<f32>(-0.3, 0.0, 0.08), vec3<f32>(-0.95, 0.04, w * 0.75), 0.07);
    body = smin(body, min(arm, leg), 0.06);
    var o = U2(body, 20.0);
    // The helmet.
    o = un(o, U2(sd_sphere(p - vec3<f32>(0.57, 0.07, 0.0), 0.105), 13.0));
    // The forces from the middle, just in front of the body.
    let c = vec3<f32>(0.0, 0.0, 0.0);
    o = un(o, U2(fall_arrow(p, c + vec3<f32>(-0.06, -0.16, 0.0), vec3<f32>(0.0, -D(1), 0.0)), 20.0));
    if (D(2) > 0.0) {
        o = un(o, U2(fall_arrow(p, c + vec3<f32>(0.06, 0.16, 0.0), vec3<f32>(0.0, D(2), 0.0)), 18.0));
    }
    return o;
}

fn paint_fall(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_fall(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // The air: upright streaks rising past, each where its own place puts it.
    let tall = D(6);
    let len = D(4);
    var g = vec3<f32>(0.0);
    for (var i = 0; i < 60; i++) {
        let h = hash3(vec3<f32>(f32(i), 1.7, 3.1));
        let x = (h.x - 0.5) * 5.0;
        let z = (h.y - 0.5) * 3.0 - 0.3;
        let y = fract(h.z + D(3) / tall) * tall - tall * 0.5;
        let a = vec3<f32>(x, y, z);
        // The closest the ray comes to this upright segment.
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let w = cross(rd, up);
        let wl = length(w);
        if (wl < 1e-4) { continue; }
        let n = w / wl;
        let d = abs(dot(a - ro, n));
        let s = dot(cross(a - ro, rd), w) / (wl * wl);
        let t = dot(cross(a - ro, up), w) / (wl * wl);
        if (t <= 0.0 || t >= tmax || s < 0.0 || s > len) { continue; }
        let fade = smoothstep(0.0, 0.15 * len + 1e-3, s) * (1.0 - smoothstep(0.5 * len, len, s));
        g += lin(INK_MUTED) * 0.18 * fade * exp(-(d * d) / 0.00012);
    }
    return vec4<f32>(g, 0.0);
}
