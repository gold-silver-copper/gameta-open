const SHEET = vec3<f32>(0.90, 0.78, 0.55);
const KEY = vec3<f32>(0.013, 0.008, 0.008);

// Where a block printed thin.
fn printed(p: vec2<f32>, seed: f32) -> f32 {
    let wood = value_noise(p * vec2<f32>(0.018, 0.42) + seed);
    let bare = smoothstep(0.70, 0.92, value_noise(p / 2.4 + seed * 3.0)) * smoothstep(0.45, 0.7, fbm(p / 75.0 + seed));
    return clamp(0.86 + 0.14 * wood - 0.55 * bare, 0.0, 1.0);
}

// Coverage of the glyph's colour block, laid a little down and right of the key.
fn block(g: vec2<f32>, n: vec2<f32>) -> f32 {
    return smoothstep(-0.6, 0.6, g.y + 0.4 - dot(clamp(n, vec2<f32>(-1.0), vec2<f32>(1.0)), vec2<f32>(1.5, 1.1)));
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    var out = mix(SHEET, c.bg, printed(c.w, f32(c.kind)));
    if (is_water(c.kind)) {
        let s = 40.0;
        let q = vec2<f32>(fract(c.w.x / s + 0.5 * floor((c.w.y / s * 2.0) % 2.0)) - 0.5, fract(c.w.y / s * 2.0) * 0.5 - 0.5);
        let r = length(q) + 0.012 * sin(now() * 2.0 + c.w.x * 0.02);
        let ring = smoothstep(0.035, 0.0, abs(r - 0.44)) + smoothstep(0.028, 0.0, abs(r - 0.29));
        out = mix(out, vec3<f32>(0.90, 0.93, 0.90), clamp(ring, 0.0, 1.0) * 0.65);
    }
    if (c.kind == ROOF || c.kind == WALL) { out = mix(out, KEY, 0.5 * smoothstep(0.10, 0.02, fract(c.p.y * 2.0))); }
    let rim = edge(c, 0.075);
    out = mix(out, KEY, smoothstep(0.40, 0.62, rim + 0.25 * (value_noise(c.w / 6.0) - 0.5)) * 0.92);
    out = mix(out, vec3<f32>(0.62, 0.015, 0.015), c.blood * step(0.5, fbm(c.w / 10.0)));
    if (c.thing > 0u) {
        // Colour inside, the black line round it.
        out = mix(out, KEY, smoothstep(-3.1, -2.2, g.y + 0.5 * (value_noise(c.w / 3.0) - 0.5)));
        out = mix(out, mix(SHEET, c.fg, printed(c.w, 40.0)), block(g, c.n));
    } else {
        out = mix(out, c.fg, block(g, c.n) * 0.85);
    }
    out *= u.day.rgb + u.lamp.rgb * c.lamp * night();
    if (c.thing == 7u || c.thing == 8u) { out = mix(out, c.fg * 1.15, g.x * night()); }
    return out;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    let light = u.day.rgb * 0.35 + 0.65 + u.lamp.rgb * q.lamp * night() * 0.2;
    if (q.kind == GLOW) { return over(vec3<f32>(1.0, 0.75, 0.1), q.color.a * step(-1.5, g.y)); }
    if (q.kind == RAIN || q.kind == MOTE) { return over(mix(q.color.rgb, vec3<f32>(0.75, 0.85, 0.95), night() * 0.6), q.color.a * g.x); }
    if (q.kind == DRAGON) {
        let red = mix(vec3<f32>(0.70, 0.012, 0.012), vec3<f32>(0.02, 0.33, 0.12), step(0.35, sin(q.param * 34.0 - now() * 5.0)));
        let yellow = smoothstep(-5.0, -4.2, g.y);
        let line = smoothstep(-7.4, -6.6, g.y);
        var c = mix(KEY, vec3<f32>(1.0, 0.66, 0.03), yellow);
        c = mix(c, red, block(g, q.n));
        return over(c * light, line);
    }
    // A sticker: a coloured ground, the line outside it.
    let line = smoothstep(-7.2, -6.4, g.y);
    let fill = smoothstep(-5.0, -4.2, g.y);
    var c = mix(KEY, q.back.rgb, fill);
    let hurt = select(0.0, q.param, q.kind == ACTOR);
    c = mix(c, mix(q.color.rgb, vec3<f32>(1.0, 0.05, 0.02), hurt), g.x);
    return over(c * light, line * q.color.a);
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let x = px.x - u.view.z;
    var c = mix(SHEET, vec3<f32>(0.92, 0.80, 0.56), 0.5);
    let d = min(min(x, u.size.x - px.x), min(px.y, u.size.y - px.y));
    let red = mix(SHEET, vec3<f32>(0.70, 0.012, 0.012), printed(px, 5.0));
    c = mix(c, red, step(d, 13.0));
    return mix(c, KEY, step(abs(d - 15.0), 1.6) + step(d, 2.5));
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    let fibre = 0.95 + 0.04 * value_noise(px * vec2<f32>(0.5, 0.05)) + 0.03 * value_noise(px * vec2<f32>(0.06, 0.7) + 9.0);
    var c = scene_at(px) * fibre;
    if (on_map(px)) { c += max(wide_at(px) - 0.8, vec3<f32>(0.0)) * 0.2; }
    return c;
}
