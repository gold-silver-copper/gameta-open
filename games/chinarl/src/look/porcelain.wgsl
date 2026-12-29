const GLAZE = vec3<f32>(0.86, 0.92, 0.95);

// Cracks in the glaze: the seams between scattered cells.
fn crackle(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var near = 9.0;
    var next = 9.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y));
            let h = vec2<f32>(hash2(i + o), hash2(i + o + 57.0));
            let d = length(o + h - f);
            if (d < near) { next = near; near = d; } else if (d < next) { next = d; }
        }
    }
    return smoothstep(0.035, 0.0, next - near);
}

fn gloss(p: vec2<f32>) -> f32 {
    let d = (p.x * 0.8 + p.y) / 900.0 - fract(now() * 0.07) * 3.2 + 0.5;
    return exp(-d * d * 60.0);
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    // A wash of thin cobalt, swept on in one direction.
    let sweep = fbm(c.w * vec2<f32>(0.006, 0.030));
    let thin = GLAZE - c.bg;
    var out = GLAZE - thin * (0.55 + 0.95 * sweep);
    if (is_water(c.kind)) {
        let wave = sin(c.w.y * 0.35 + 3.0 * sin(c.w.x * 0.035 + now() * 0.7));
        out = mix(out, vec3<f32>(0.10, 0.22, 0.58), 0.35 * smoothstep(0.80, 1.0, wave));
    }
    let rim = edge(c, 0.10);
    out = mix(out, vec3<f32>(0.045, 0.12, 0.42), 0.75 * smoothstep(0.35, 0.8, rim));
    // Heaped and piled: pigment darkest just inside the stroke's edge.
    let pooled = 1.0 - 0.45 * smoothstep(2.6, 0.3, g.y);
    let spot = 1.0 - 0.6 * smoothstep(0.72, 0.85, value_noise(c.w / 2.2));
    let bleed = smoothstep(-3.0, 0.5, g.y) * 0.16;
    let stroke = c.fg * mix(1.5, 1.0, c.rnd) * pooled * spot;
    let strong = select(0.8, 1.0, c.thing > 0u);
    out = mix(out, stroke, clamp(max(g.x * strong, bleed * strong), 0.0, 1.0));
    out = mix(out, vec3<f32>(0.42, 0.035, 0.03), 0.75 * c.blood * smoothstep(0.42, 0.58, fbm(c.w / 10.0)));
    return out * (u.day.rgb + u.lamp.rgb * c.lamp * night());
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    let light = u.day.rgb * 0.55 + 0.45 + u.lamp.rgb * q.lamp * night() * 0.4;
    if (q.kind == GLOW) { return over(vec3<f32>(1.0, 0.85, 0.5), q.color.a * max(g.x, 0.5 * smoothstep(-7.0, 1.0, g.y))); }
    if (q.kind == RAIN || q.kind == MOTE) { return over(q.color.rgb * light, q.color.a * g.x * 0.55); }
    if (q.kind == DRAGON) {
        let pooled = 1.0 - 0.4 * smoothstep(4.0, 0.3, g.y);
        let blue = mix(vec3<f32>(0.02, 0.06, 0.32), vec3<f32>(0.10, 0.26, 0.72), 0.5 + 0.5 * sin(q.param * 34.0 - now() * 6.0));
        return over(mix(GLAZE * light, blue * pooled, g.x), max(smoothstep(-6.5, -4.5, g.y), g.x));
    }
    // A creature is painted on its own white, ringed with a thin line.
    let made = creature(q, vec2<f32>(g.x, g.y), light, 6.0, vec3<f32>(0.85, 0.06, 0.05));
    let ring = smoothstep(-6.4, -5.6, g.y) * smoothstep(-4.2, -5.0, g.y) * q.color.a;
    return mix(made, vec4<f32>(q.color.rgb * light, 1.0), ring * 0.7);
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let x = px.x - u.view.z;
    var c = GLAZE * (0.98 - 0.05 * fbm(px / 200.0));
    // A border of lines and key-fret.
    let blue = vec3<f32>(0.035, 0.10, 0.40);
    c = mix(c, blue, smoothstep(1.6, 0.8, abs(x - 5.0)) + smoothstep(1.0, 0.4, abs(x - 11.0)));
    return c;
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    let place = select(px, px + u.view.xy, on_map(px));
    var c = scene_at(px);
    let lit_here = clamp(luma(c) * 2.0, 0.0, 1.0);
    c = mix(c, c * vec3<f32>(0.62, 0.66, 0.70), crackle(place / 74.0) * 0.55 * lit_here);
    c += vec3<f32>(0.9, 0.96, 1.0) * gloss(px) * 0.07;
    if (on_map(px)) {
        c += max(wide_at(px) - 0.72, vec3<f32>(0.0)) * 0.25;
        // The bowl falls away at its rim.
        let q = px / vec2<f32>(u.view.z, u.size.y) - 0.5;
        c *= mix(vec3<f32>(1.0), vec3<f32>(0.66, 0.76, 0.90), smoothstep(0.14, 0.5, dot(q, q)));
    }
    return c;
}
