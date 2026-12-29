fn tube(c: vec3<f32>, g: vec2<f32>, power: f32) -> vec3<f32> {
    let core = smoothstep(0.2, 1.8, g.y);
    let glow = exp(min(g.y, 0.0) * 0.55);
    return (c * (g.x * 1.6 + glow * 0.30) + vec3<f32>(1.0) * core * 0.45) * power;
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    var out = c.bg * (0.6 + 0.8 * fbm(c.w / 60.0));
    // Puddles: smooth black that keeps what light falls in it.
    let puddle = smoothstep(0.50, 0.60, fbm(c.w / 110.0 + 31.0)) * (0.4 + 0.6 * rain());
    out *= 1.0 - 0.6 * puddle;
    var hum = 0.85 + 0.3 * sin(now() * 1.2 + c.rnd * 40.0);
    if (is_water(c.kind)) { hum *= 0.7 + 0.9 * smoothstep(0.2, 1.0, sin(c.w.x * 0.03 - c.w.y * 0.05 + now() * 2.0)); }
    let dead = step(0.985, c.rnd) * step(0.5, hash2(vec2<f32>(floor(now() * 14.0), c.rnd * 90.0)));
    if (c.thing > 0u) {
        out += tube(c.fg, g, 1.0 - 0.8 * dead);
    } else {
        out = mix(out, c.fg * hum, g.x * 0.9);
    }
    // Kerbs glow where one ground meets another.
    out += c.fg * smoothstep(0.55, 1.0, edge(c, 0.07)) * 0.9;
    out += vec3<f32>(0.6, 0.0, 0.10) * c.blood * smoothstep(0.45, 0.6, fbm(c.w / 9.0));
    out += (c.fg * 0.6 + 0.01) * u.lamp.rgb * c.lamp * (0.25 + 0.5 * night());
    return out * (0.55 + 0.6 * luma(u.day.rgb));
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    if (q.kind == RAIN) { return vec4<f32>(q.color.rgb * q.color.a * g.x * 0.6, 0.0); }
    if (q.kind == MOTE || q.kind == GLOW) { return vec4<f32>(tube(q.color.rgb, g, q.color.a * 0.8), 0.0); }
    var hue = q.color.rgb;
    var power = 1.35;
    if (q.kind == DRAGON) {
        let t = q.param * 5.0 - now() * 1.4;
        hue = 0.5 + 0.5 * cos(6.283 * (t * 0.35 + vec3<f32>(0.0, 0.33, 0.67)));
        hue = hue * hue * 1.3;
        power = 1.7;
    }
    if (q.kind == ACTOR) { hue = mix(hue, vec3<f32>(3.0), q.param); }
    let dark = smoothstep(-8.0, -2.0, g.y);
    return vec4<f32>(tube(hue, g, power) * q.color.a, dark * 0.9 * q.color.a);
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let x = px.x - u.view.z;
    let rule = exp(-abs(x - 3.0) * 0.45);
    return vec3<f32>(0.0022, 0.0018, 0.0045) + vec3<f32>(1.0, 0.06, 0.38) * rule
        + vec3<f32>(0.0, 0.012, 0.02) * step(0.96, fract(px.y / 36.0)) * 0.4;
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    if (!on_map(px)) { return scene_at(px) + max(soft_at(px) - 0.04, vec3<f32>(0.0)) * 0.5; }
    let w = px + u.view.xy;
    // Colours part a little toward the edges, as in cheap glass.
    let q = px / vec2<f32>(u.view.z, u.size.y) - 0.5;
    let part = q * 3.2 * dot(q, q) * 2.0;
    var c = vec3<f32>(scene_at(px + part).r, scene_at(px).g, scene_at(px - part).b);
    // Wet ground doubles every light below itself.
    let wet = 0.18 + 0.6 * rain() + 0.12 * night();
    let ripple = vec2<f32>((value_noise(w / 7.0 + now() * 1.5) - 0.5) * 9.0, 0.0);
    var smear = vec3<f32>(0.0);
    for (var i = 1; i <= 5; i++) {
        smear += soft_at(px + ripple - vec2<f32>(0.0, 11.0 * f32(i))) * (1.0 - f32(i) / 6.5);
    }
    c += smear * 0.24 * wet;
    c += soft_at(px) * 0.55 + wide_at(px) * 0.75;
    let haze = wide_at(px + vec2<f32>(0.0, 30.0)) * fbm(w / 200.0 + vec2<f32>(0.0, now() * 0.12));
    c += haze * 0.6;
    c *= 0.95 + 0.05 * sin(px.y * 2.1);
    c *= 1.0 - 0.8 * dot(q, q);
    return aces(c * 0.95);
}
