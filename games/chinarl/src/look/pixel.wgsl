const DOT = 3.0;

fn bayer(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p / DOT)) & vec2<i32>(3));
    let a = q.x ^ q.y;
    let v = ((a & 1u) << 3u) | ((q.y & 1u) << 2u) | (a & 2u) | ((q.y & 2u) >> 1u);
    return (f32(v) + 0.5) / 16.0;
}

// Light in five steps, dithered from one to the next.
fn steps(lamp: f32, at: vec2<f32>) -> vec3<f32> {
    let l = floor(lamp * 5.0 + bayer(at)) / 5.0;
    return u.day.rgb + u.lamp.rgb * l * (0.1 + 0.9 * night());
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    let dot_at = floor(c.w / DOT);
    var out = c.bg;
    // A few pixels out of place in every tile.
    let h = hash2(dot_at + 0.5);
    out = mix(out, c.fg, step(0.972, h));
    out *= 1.0 - 0.16 * step(h, 0.03);
    if (is_water(c.kind)) {
        let wave = sin(dot_at.x * 0.16 + floor(now() * 6.0) * 0.5 + sin(dot_at.y * 0.45) * 2.0);
        out = mix(out, c.fg, 0.7 * step(0.93, wave) * step(0.5, fract(dot_at.y / 5.0)));
        out = mix(out, vec3<f32>(0.80, 0.92, 0.98), step(0.5, edge(c, 0.14)));
    } else if (edge(c, 0.14) > 0.45) {
        out *= 0.66;
    }
    out = mix(out, vec3<f32>(0.42, 0.03, 0.06), c.blood * step(0.52, fbm(dot_at / 3.0)));
    if (c.thing > 0u) { out *= 1.0 - 0.55 * step(-3.4, g.y); }
    let water = select(1.0, 0.8 + 0.4 * step(0.0, sin(floor(now() * 4.0) + c.rnd * 40.0)), c.kind == WATER);
    out = mix(out, c.fg * water, step(0.5, g.x));
    out *= steps(c.lamp, c.w);
    if (c.thing == 7u || c.thing == 8u) { out = mix(out, c.fg, step(0.5, g.x)); }
    return out;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    let on = step(0.5, g.x);
    if (q.kind == GLOW) { return over(vec3<f32>(0.75, 1.0, 0.4), on * step(0.35, q.color.a)); }
    if (q.kind == RAIN || q.kind == MOTE) { return over(q.color.rgb * (0.4 + 0.6 * u.day.rgb), on * step(0.25, q.color.a) * 0.85); }
    let ring = step(-3.4, g.y);
    var body = q.color.rgb;
    if (q.kind == ACTOR) { body = mix(body * max(steps(q.lamp, q.px), vec3<f32>(0.75)), vec3<f32>(1.0), step(0.3, q.param)); }
    if (q.kind == DRAGON) { body = mix(vec3<f32>(1.0, 0.75, 0.16), vec3<f32>(1.0, 0.95, 0.7), step(0.6, sin(q.param * 34.0 - floor(now() * 12.0) * 0.8))); }
    return over(mix(q.back.rgb, body, on), max(ring, on) * step(0.3, q.color.a));
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let x = px.x - u.view.z;
    let d = min(min(x, u.size.x - px.x), min(px.y, u.size.y - px.y));
    let base = vec3<f32>(0.0103, 0.0116, 0.0252);
    if (d < 6.0) { return vec3<f32>(0.0); }
    if (d < 12.0) { return vec3<f32>(0.33, 0.44, 0.54); }
    if (d < 15.0) { return vec3<f32>(0.093, 0.152, 0.24); }
    return base;
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    var c = srgb_encode(clamp(scene_at(px), vec3<f32>(0.0), vec3<f32>(1.0)));
    // Five bits a channel.
    c = floor(c * 31.0 + 0.5) / 31.0;
    return srgb_decode(c);
}
