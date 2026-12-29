const RAW = vec3<f32>(0.80, 0.72, 0.58);

fn fibre(p: vec2<f32>) -> f32 {
    return 0.94 + 0.05 * value_noise(p * vec2<f32>(0.05, 0.6)) + 0.05 * value_noise(p * vec2<f32>(0.7, 0.04) + 40.0)
        + 0.03 * hash2(floor(p));
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    // A wash of the ground's own grey, uneven, darker where it dried.
    let pool = fbm(c.w / 95.0 + vec2<f32>(3.0, 9.0));
    let dark = 1.0 - c.bg / RAW;
    var wash = dark * (0.35 + 1.5 * smoothstep(0.25, 0.8, pool));
    wash *= 1.0 + 0.8 * smoothstep(0.035, 0.0, abs(pool - 0.52));
    wash += vec3<f32>(0.20, 0.19, 0.17) * edge(c, 0.3 + 0.5 * value_noise(c.w / 17.0)) * select(0.35, 0.9, c.kind >= ROCK);
    if (is_water(c.kind)) {
        let line = sin(c.w.y * 0.16 + 6.0 * fbm(c.w / 160.0 + now() * 0.03) + now() * 0.5);
        wash += vec3<f32>(0.16, 0.13, 0.11) * smoothstep(0.86, 1.0, line);
    }
    var out = RAW * exp(-max(wash, vec3<f32>(0.0)) * 1.1);
    out = mix(out, vec3<f32>(0.42, 0.03, 0.015), 0.8 * c.blood * smoothstep(0.42, 0.6, fbm(c.w / 11.0)));
    // The brush: edges run into the paper, the heart of a stroke may be dry.
    let run = g.y + (value_noise(c.w / 2.6) - 0.5) * 1.7;
    let dry = 0.72 + 0.28 * smoothstep(0.25, 0.55, value_noise(c.w * vec2<f32>(0.10, 0.5)));
    let bleed = 0.20 * smoothstep(-5.0, 0.0, run);
    let stroke = smoothstep(-0.7, 0.7, run) * dry;
    let strong = select(0.62, 1.0, c.thing > 0u);
    out = mix(out, c.fg, clamp(stroke * strong + bleed * select(0.2, 1.0, c.thing > 0u), 0.0, 1.0));
    let shade = u.day.rgb + u.lamp.rgb * c.lamp * night();
    return out * shade;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    let light = u.day.rgb * 0.8 + 0.2 + u.lamp.rgb * q.lamp * night();
    let run = g.y + (value_noise(q.px / 2.4) - 0.5) * 1.5;
    if (q.kind == GLOW) { return over(vec3<f32>(1.0, 0.72, 0.28), q.color.a * 0.8 * smoothstep(-6.0, 1.0, g.y)); }
    if (q.kind == RAIN || q.kind == MOTE) {
        let dark = mix(q.color.rgb, RAW * 0.75, night() * 0.75);
        return over(dark, q.color.a * smoothstep(-1.0, 1.0, run) * 0.55);
    }
    if (q.kind == DRAGON) {
        // Broken ink, thick and thin, trailing cloud.
        let cloud = 0.75 * smoothstep(-8.0, -1.0, run);
        return over(mix(RAW * light * 1.05, vec3<f32>(0.006), smoothstep(-0.6, 0.8, run)), max(cloud, smoothstep(-0.6, 0.8, run)));
    }
    return creature(q, vec2<f32>(smoothstep(-0.6, 0.6, run), g.y), light, 7.0, vec3<f32>(0.75, 0.04, 0.02));
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let seam = smoothstep(9.0, 0.0, px.x - u.view.z);
    return RAW * vec3<f32>(1.03, 1.03, 1.02) * (1.0 - 0.45 * seam);
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    var c = scene_at(px) * fibre(px);
    if (on_map(px)) {
        // Unpainted paper drifts through as mist, and frames the painting.
        let w = px + u.view.xy;
        let mist = smoothstep(0.52, 0.86, fbm(w / 300.0 + vec2<f32>(now() * 0.03, 1.0))) * (0.55 + 0.25 * rain());
        c = mix(c, RAW * u.day.rgb * 1.04, mist * 0.75);
        let q = abs(px / vec2<f32>(u.view.z, u.size.y) - 0.5) * 2.0;
        let rim = max(q.x, q.y) + 0.10 * (fbm(px / 60.0) - 0.5);
        c = mix(c, RAW * mix(vec3<f32>(1.0), u.day.rgb, 0.8), smoothstep(0.93, 1.03, rim) * 0.85);
        c += max(wide_at(px) - RAW * u.day.rgb, vec3<f32>(0.0)) * 0.25 * night();
    }
    return c;
}
