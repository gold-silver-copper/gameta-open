fn behind(px: vec2<f32>) -> vec3<f32> {
    // The lamp hangs behind the cloth, a little above the middle.
    let at = vec2<f32>(u.view.z * 0.5 + 12.0 * sin(now() * 1.1), u.size.y * 0.44 + 8.0 * sin(now() * 1.7));
    let d = distance(px, at) / 760.0;
    let flame = 0.93 + 0.05 * sin(now() * 9.0) * sin(now() * 13.7) + 0.03 * sin(now() * 23.0);
    return mix(vec3<f32>(1.35, 1.08, 0.70), vec3<f32>(0.42, 0.13, 0.035), smoothstep(0.05, 1.12, d)) * flame;
}

fn cloth(p: vec2<f32>) -> f32 {
    return 0.95 + 0.05 * sin(p.x * 1.57) * sin(p.y * 1.57) + 0.05 * (fbm(p / 60.0) - 0.5);
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    // Hide of uneven thickness, dyed; light comes through what is thin.
    let hide = 0.72 + 0.55 * fbm(c.w / 48.0);
    var through = c.bg * hide;
    if (is_water(c.kind)) {
        through *= 1.0 + 0.28 * sin(c.w.y * 0.13 + 2.6 * sin(c.w.x * 0.028 + now() * 0.9) + now());
    }
    // Seams where two pieces are stitched, with pricked holes along them.
    let seam = edge(c, 0.10);
    through *= 1.0 - 0.62 * smoothstep(0.25, 0.7, seam);
    let along = select(c.w.x, c.w.y, (c.edges & 10u) != 0u);
    through = mix(through, vec3<f32>(1.0, 0.85, 0.55), smoothstep(0.55, 0.8, seam) * smoothstep(0.30, 0.15, abs(fract(along / 13.0) - 0.5)) * 0.8);
    if (c.thing > 0u) {
        // Cut leather: opaque at the rim, coloured light in the body.
        let body = mix(c.fg, c.fg * 3.2, smoothstep(0.6, 3.0, g.y));
        through = mix(through * (1.0 - 0.35 * smoothstep(-5.0, 0.0, g.y)), body, g.x);
    } else {
        through = mix(through, c.fg * hide, g.x * 0.8);
    }
    through = mix(through, vec3<f32>(0.45, 0.02, 0.01), 0.8 * c.blood * smoothstep(0.42, 0.56, fbm(c.w / 10.0)));
    var out = through * behind(c.w - u.view.xy) * (u.day.rgb + u.lamp.rgb * c.lamp * night() * 1.3);
    if (c.thing == 7u || c.thing == 8u) { out += vec3<f32>(1.0, 0.36, 0.06) * g.x * (0.3 + 0.9 * night()); }
    return out;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    let light = behind(q.px) * (u.day.rgb + 0.25 + u.lamp.rgb * q.lamp * night());
    if (q.kind == GLOW) { return over(vec3<f32>(1.5, 0.75, 0.22), q.color.a * max(g.x, 0.5 * smoothstep(-7.0, 1.0, g.y))); }
    if (q.kind == RAIN || q.kind == MOTE) { return over(q.color.rgb * light, q.color.a * g.x * 0.6); }
    if (q.kind == DRAGON) {
        let jewel = mix(vec3<f32>(0.75, 0.05, 0.02), vec3<f32>(0.03, 0.34, 0.16), 0.5 + 0.5 * sin(q.param * 34.0 - now() * 5.0));
        let body = mix(vec3<f32>(0.02, 0.006, 0.003), jewel * 1.7, smoothstep(0.4, 2.6, g.y));
        return over(mix(vec3<f32>(1.0, 0.72, 0.32) * light, body * (light + 0.25), g.x), max(smoothstep(-6.0, -4.0, g.y) * 0.95, g.x));
    }
    // A puppet: light cut out all round it, dark within.
    return creature(q, g, light, 6.0, vec3<f32>(1.6, 0.12, 0.03));
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    // The wooden stage beside the cloth.
    let x = px.x - u.view.z;
    let grain = fbm(px * vec2<f32>(0.055, 0.004) + 2.0);
    let wood = vec3<f32>(0.017, 0.0052, 0.0022) * (0.55 + 1.0 * grain);
    let glow = exp(-x / 60.0) * vec3<f32>(0.055, 0.020, 0.005);
    return (wood + glow) * smoothstep(-2.0, 8.0, x);
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    var c = scene_at(px);
    if (on_map(px)) {
        // Pressed to the cloth it is sharp; toward the edges it lifts away.
        let q = px / vec2<f32>(u.view.z, u.size.y) - 0.5;
        c = mix(c, soft_at(px), smoothstep(0.17, 0.60, dot(q, q)) * 0.8);
        c *= cloth(px);
        c += max(wide_at(px) - 0.35, vec3<f32>(0.0)) * vec3<f32>(0.40, 0.26, 0.12);
        c *= 1.0 - 0.9 * smoothstep(0.22, 0.55, dot(q, q));
    }
    return c;
}
