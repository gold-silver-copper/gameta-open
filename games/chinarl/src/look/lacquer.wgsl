// A light passing slowly over the box; `n` tips the surface.
fn shine(p: vec2<f32>, n: vec2<f32>, tight: f32) -> f32 {
    let at = vec2<f32>(u.view.z * (0.5 + 0.55 * sin(now() * 0.45)), u.size.y * (0.35 + 0.2 * cos(now() * 0.31)));
    let d = (p - at) / 620.0 + n * 0.9;
    return exp(-dot(d, d) * tight);
}

fn inlay(c: vec3<f32>, p: vec2<f32>, n: vec2<f32>) -> vec3<f32> {
    let leaf = 0.8 + 0.4 * value_noise(p / 5.0) + 0.3 * hash2(floor(p / 1.5));
    return c * leaf * (0.50 + 2.1 * shine(p, n, 2.2)) + vec3<f32>(1.0, 0.86, 0.6) * pow(shine(p, n * 1.5, 7.0), 3.0) * 0.5;
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    let px = c.w - u.view.xy;
    // Polished through coat on coat: streaks, and darker coats beneath.
    let coat = fbm(c.w * vec2<f32>(0.010, 0.022) + 3.0);
    var out = c.bg * (0.65 + 0.75 * coat);
    if (is_water(c.kind)) {
        // Shell set in black.
        let s = hash2(floor(c.w / 7.0)) + 0.25 * sin(now() * 0.8 + c.w.x * 0.02);
        let hue = 0.5 + 0.5 * cos(6.283 * (s + vec3<f32>(0.0, 0.25, 0.45)) + (c.w.x + c.w.y) * 0.012);
        out += hue * vec3<f32>(0.05, 0.13, 0.12) * step(0.55, hash2(floor(c.w / 7.0) + 9.0)) * (0.35 + 1.3 * shine(px, vec2<f32>(s - 0.5), 1.5));
    }
    // Ground characters are carved: lit on one wall, dark on the other.
    let wall = clamp(dot(c.n, vec2<f32>(-0.7, -0.7)), -1.0, 1.0) * smoothstep(-2.5, 0.0, g.y) * smoothstep(3.0, 0.0, g.y);
    if (c.thing == 0u) {
        out = mix(out, c.fg, g.x * 0.55) * (1.0 + 0.55 * wall);
    } else {
        out *= 1.0 - 0.6 * smoothstep(-4.0, 0.0, g.y);
        out = mix(out, inlay(c.fg, px, c.n) * (1.0 + 0.4 * wall), g.x);
    }
    out = mix(out, inlay(vec3<f32>(0.75, 0.42, 0.11), px, vec2<f32>(0.0)), 0.85 * smoothstep(0.4, 0.7, edge(c, 0.07)));
    out = mix(out, vec3<f32>(0.9, 0.06, 0.02) * 0.5, c.blood * smoothstep(0.45, 0.55, fbm(c.w / 10.0)) * 0.8);
    out *= u.day.rgb + u.lamp.rgb * c.lamp * (0.15 + 0.85 * night());
    // The varnish over everything.
    out += vec3<f32>(1.0, 0.9, 0.78) * pow(shine(px, vec2<f32>(coat - 0.5) * 0.8, 1.6), 3.0) * 0.035;
    if (c.thing == 7u || c.thing == 8u) { out += c.fg * g.x * (0.4 + 1.6 * night()); }
    return out;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    if (q.kind == GLOW) { return over(vec3<f32>(1.8, 1.1, 0.35), q.color.a * max(g.x, 0.35 * smoothstep(-7.0, 1.0, g.y))); }
    if (q.kind == RAIN || q.kind == MOTE) { return over(inlay(q.color.rgb, q.px, vec2<f32>(q.seed - 0.5)), q.color.a * g.x * 0.65); }
    var body = inlay(q.color.rgb, q.px, q.n) * 0.65 + q.color.rgb * 0.45;
    if (q.kind == DRAGON) {
        body = inlay(vec3<f32>(1.0, 0.66, 0.18), q.px, q.n) + vec3<f32>(1.0, 0.5, 0.1) * 0.7 * pow(0.5 + 0.5 * sin(q.param * 30.0 - now() * 8.0), 4.0);
    }
    if (q.kind == ACTOR) { body = mix(body, vec3<f32>(2.4, 0.25, 0.08), q.param); }
    let halo = smoothstep(-6.0, -2.5, g.y) * 0.95;
    return over(mix(q.back.rgb, body, g.x), max(halo, g.x) * q.color.a);
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let x = px.x - u.view.z;
    let base = vec3<f32>(0.0085, 0.0022, 0.0018) * (0.7 + 0.8 * fbm(px * vec2<f32>(0.01, 0.02)));
    let gold = inlay(vec3<f32>(0.70, 0.38, 0.09), px, vec2<f32>(0.0));
    let inner = vec2<f32>(x - 14.0, min(px.y - 14.0, u.size.y - 14.0 - px.y));
    let frame = smoothstep(1.6, 0.6, abs(x - 14.0)) * step(0.0, inner.y)
        + smoothstep(1.6, 0.6, abs(inner.y)) * step(14.0, x) * step(x, 466.0) + smoothstep(1.6, 0.6, abs(x - 466.0)) * step(0.0, inner.y);
    return mix(base, gold, clamp(frame, 0.0, 1.0) * 0.8) + vec3<f32>(0.03, 0.02, 0.016) * pow(shine(px, vec2<f32>(0.0), 1.4), 3.0);
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    var c = scene_at(px);
    if (on_map(px)) {
        c += max(soft_at(px) - 0.5, vec3<f32>(0.0)) * 0.45 + max(wide_at(px) - 0.2, vec3<f32>(0.0)) * 0.4;
        let q = px / vec2<f32>(u.view.z, u.size.y) - 0.5;
        c *= 1.0 - 0.7 * dot(q, q);
    }
    return aces(c * 1.15);
}
