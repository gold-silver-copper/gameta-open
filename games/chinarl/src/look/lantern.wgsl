fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    var earth = c.bg * (0.78 + 0.44 * fbm(c.w / 70.0)) * (0.94 + 0.12 * hash2(floor(c.w)));
    var ink = c.fg;
    if (is_water(c.kind)) {
        let swell = sin(c.w.x * 0.045 + c.w.y * 0.02 + now() * 1.3 + 5.0 * fbm(c.w / 130.0 + now() * 0.05));
        earth *= 1.0 + 0.16 * swell;
        ink *= 1.0 + 0.55 * swell;
        // Lamps lie broken on the water.
        earth += u.lamp.rgb * c.lamp * night() * 0.05 * smoothstep(0.6, 1.0, swell);
        earth += vec3<f32>(0.25, 0.35, 0.4) * edge(c, 0.22) * 0.35;
    }
    if (c.kind == SNOW) { earth += vec3<f32>(0.08) * step(0.985, hash2(floor(c.w / 2.0))); }
    if (c.kind == ROOF) { earth *= 0.75 + 0.5 * abs(sin(c.p.y * 9.4)); }
    earth = mix(earth, vec3<f32>(0.12, 0.004, 0.002), c.blood * smoothstep(0.35, 0.65, fbm(c.w / 9.0)));
    let wet = 1.0 - 0.28 * rain();
    var out = earth * wet;
    if (c.thing > 0u) {
        // What stands up throws a little dark round itself.
        out *= 1.0 - 0.55 * smoothstep(-6.0, 0.0, g.y);
        out = mix(out, ink * (0.8 + 0.35 * smoothstep(0.9, 0.1, c.p.y)), g.x);
    } else {
        out = mix(out, ink * wet, g.x * 0.85);
    }
    out *= lit(c.lamp);
    if (c.thing == 7u || c.thing == 8u) { out += c.fg * g.x * (0.6 + 2.6 * night()) * flicker(c.w); }
    return out;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    if (q.kind == GLOW) { return over(vec3<f32>(0.9, 1.0, 0.35) * 2.4, q.color.a * max(g.x, 0.5 * smoothstep(-7.0, 1.0, g.y))); }
    if (q.kind == RAIN || q.kind == MOTE) { return over(q.color.rgb * (lit(q.lamp) * 0.8 + 0.08), q.color.a * g.x * 0.7); }
    if (q.kind == POP) { return creature(q, g, vec3<f32>(1.5), 5.0, vec3<f32>(0.0)); }
    if (q.kind == DRAGON) {
        let scale = 0.8 + 0.6 * sin(q.param * 40.0 - now() * 9.0) * 0.5;
        let c = creature(q, g, vec3<f32>(1.3 * scale), 6.0, vec3<f32>(0.0));
        return c + vec4<f32>(vec3<f32>(1.0, 0.42, 0.08) * 0.35 * smoothstep(-8.0, 0.0, g.y) * (1.0 - g.x), 0.0);
    }
    return creature(q, g, lit(q.lamp) * 0.65 + 0.4, 6.0, vec3<f32>(3.0, 0.3, 0.12));
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let paper = vec3<f32>(0.0062, 0.0048, 0.0040) * (0.8 + 0.5 * fbm(px / vec2<f32>(220.0, 14.0)));
    let rule = smoothstep(2.0, 0.0, abs(px.x - u.view.z - 2.0));
    return paper + vec3<f32>(0.20, 0.10, 0.035) * rule;
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    var c = scene_at(px);
    if (!on_map(px)) { return c; }
    let w = px + u.view.xy;
    // Mist, thicker at night and in the rain, lit by what is in it.
    let mist = smoothstep(0.42, 0.85, fbm(w / 260.0 + vec2<f32>(now() * 0.05, 0.0))) * (0.10 + 0.22 * night() + 0.25 * rain());
    c = mix(c, wide_at(px) * 0.9 + u.day.rgb * vec3<f32>(0.10, 0.13, 0.16), mist);
    c += max(soft_at(px) - 0.35, vec3<f32>(0.0)) * 0.35 + max(wide_at(px) - 0.18, vec3<f32>(0.0)) * 0.5;
    let q = px / vec2<f32>(u.view.z, u.size.y) - 0.5;
    c *= 1.0 - 0.75 * dot(q, q);
    return aces(c * 1.05);
}
