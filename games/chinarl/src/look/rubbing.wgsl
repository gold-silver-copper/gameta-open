const PAPER_WHITE = vec3<f32>(0.80, 0.74, 0.62);

// Where the pad touched: blotches of its round face, and the stone's grain.
fn dab(p: vec2<f32>) -> f32 {
    return 0.55 * fbm(p / 38.0) + 0.45 * fbm(p / 120.0 + 11.0);
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    let pad = dab(c.w);
    var out = c.bg * (0.45 + 1.15 * pad);
    // Pits the ink never reached.
    let grain = value_noise(c.w / 1.7);
    out = mix(out, PAPER_WHITE * 0.55, smoothstep(0.86, 0.97, grain) * smoothstep(0.35, 0.65, pad) * 0.7);
    // Cracks in the stele.
    let crack = abs(fbm(c.w / 230.0 + 3.0) - 0.5);
    out = mix(out, PAPER_WHITE * 0.6, smoothstep(0.0035, 0.0, crack) * 0.75);
    // The ruled grid.
    let line = min(min(c.p.x, 1.0 - c.p.x), min(c.p.y, 1.0 - c.p.y)) * u.size.z;
    out = mix(out, PAPER_WHITE * 0.30, smoothstep(1.1, 0.3, line) * (0.25 + 0.5 * grain));
    if (is_water(c.kind)) {
        let wave = sin(c.w.y * 0.40 + 2.2 * sin(c.w.x * 0.045 + now() * 0.8));
        out = mix(out, PAPER_WHITE * 0.16, smoothstep(0.86, 1.0, wave) * 0.8);
    }
    out = mix(out, PAPER_WHITE * 0.5, smoothstep(0.5, 0.9, edge(c, 0.06)) * 0.6 * step(0.3, grain));
    // Worn letters: the edge crumbles.
    let worn = g.y + (value_noise(c.w / 2.1) - 0.5) * 2.2 - 1.2 * smoothstep(0.62, 0.8, fbm(c.w / 26.0));
    let left = smoothstep(-0.5, 0.6, worn);
    let ink_on = 0.80 + 0.35 * grain;
    out *= 1.0 - 0.4 * smoothstep(-3.0, 0.0, g.y) * step(1.0, f32(c.thing));
    out = mix(out, c.fg * ink_on, left * select(0.85, 1.0, c.thing > 0u));
    out = mix(out, vec3<f32>(0.55, 0.045, 0.02), c.blood * smoothstep(0.45, 0.55, fbm(c.w / 9.0)) * 0.85);
    out *= u.day.rgb + u.lamp.rgb * c.lamp * (0.1 + 0.9 * night());
    return out;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    let light = u.day.rgb * 0.4 + 0.6 + u.lamp.rgb * q.lamp * night() * 0.3;
    if (q.kind == GLOW) { return over(vec3<f32>(1.0, 0.55, 0.2), q.color.a * max(g.x, 0.35 * smoothstep(-7.0, 1.0, g.y))); }
    let worn = g.y + (value_noise(q.px / 2.1) - 0.5) * 1.3;
    if (q.kind == RAIN || q.kind == MOTE) { return over(q.color.rgb * light, q.color.a * smoothstep(-0.5, 0.5, worn) * 0.5); }
    if (q.kind == DRAGON) {
        // The one thing carved in relief.
        let side = clamp(dot(q.n, vec2<f32>(-0.7, -0.7)), -1.0, 1.0) * smoothstep(5.0, 0.0, g.y);
        let white = PAPER_WHITE * (0.95 + 0.45 * side) * (0.75 + 0.4 * value_noise(q.px / 2.0));
        return over(mix(vec3<f32>(0.004), white, smoothstep(-0.5, 0.6, worn)), max(smoothstep(-7.0, -3.0, g.y), g.x));
    }
    return creature(q, vec2<f32>(smoothstep(-0.5, 0.6, worn), g.y), light, 6.5, vec3<f32>(0.9, 0.08, 0.03));
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let x = px.x - u.view.z;
    var c = vec3<f32>(0.0055, 0.0050, 0.0046) * (0.6 + 1.0 * dab(px));
    c = mix(c, PAPER_WHITE * 0.45, smoothstep(0.955, 0.99, value_noise(px / 1.7)) * 0.25);
    let edge_line = smoothstep(1.6, 0.6, abs(x - 6.0)) + smoothstep(3.2, 2.2, abs(x - 14.0));
    return mix(c, PAPER_WHITE * 0.75, clamp(edge_line, 0.0, 1.0) * (0.5 + 0.5 * value_noise(px / 2.0)));
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    var c = scene_at(px);
    if (on_map(px)) {
        // The sheet's own margin shows round the rubbing.
        let d = min(min(px.x, u.view.z - px.x), min(px.y, u.size.y - px.y)) - 13.0 * fbm(px / 20.0);
        let sheet = PAPER_WHITE * (0.88 + 0.12 * value_noise(px * vec2<f32>(0.05, 0.6))) * (0.35 + 0.65 * u.day.rgb);
        c = mix(c, sheet, smoothstep(6.0, 0.0, d));
        c += max(wide_at(px) - 0.25, vec3<f32>(0.0)) * 0.4 * night();
    }
    return c * (0.96 + 0.08 * value_noise(px / 1.3));
}
