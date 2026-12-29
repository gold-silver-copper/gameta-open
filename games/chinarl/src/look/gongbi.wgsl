const GOLD = vec3<f32>(0.80, 0.50, 0.13);

fn weave(p: vec2<f32>) -> f32 {
    return 0.95 + 0.05 * sin(p.x * 2.1) * sin(p.y * 2.1) + 0.06 * (value_noise(p * vec2<f32>(0.02, 0.9)) - 0.5);
}
fn glint(p: vec2<f32>) -> f32 {
    return 0.75 + 0.6 * pow(0.5 + 0.5 * sin((p.x + p.y) * 0.006 - now() * 0.9), 6.0) + 0.25 * hash2(floor(p / 2.0));
}

fn ground(c: Tile, g: vec2<f32>) -> vec3<f32> {
    // Mineral pigment: ground coarse, laid thick at the crest and thin below.
    let thick = fbm(c.w / 85.0 + 7.0);
    var out = c.bg * (0.72 + 0.60 * thick) * (0.93 + 0.14 * hash2(floor(c.w / 1.5)));
    if (c.kind == MOUNTAIN || c.kind == ROCK || c.kind == MOSS) {
        let ridge = fbm(vec2<f32>(c.w.x / 60.0, c.w.y / 150.0));
        out = mix(out, vec3<f32>(0.10, 0.36, 0.24), 0.65 * smoothstep(0.48, 0.70, ridge));
        out = mix(out, vec3<f32>(0.42, 0.28, 0.11), 0.6 * smoothstep(0.40, 0.25, ridge));
        out = mix(out, GOLD * glint(c.w), 0.55 * smoothstep(0.012, 0.0, abs(ridge - 0.48)));
    }
    if (is_water(c.kind)) {
        // Fish-scale waves, a hair of gold on each.
        let s = 30.0;
        let row = floor(c.w.y / (s * 0.4));
        let x = fract(c.w.x / s + 0.5 * (row % 2.0) + sin(now() * 0.6 + row) * 0.06) - 0.5;
        let r = length(vec2<f32>(x, (fract(c.w.y / (s * 0.4)) - 1.0) * 0.4));
        for (var i = 0; i < 2; i++) {
            out = mix(out, vec3<f32>(0.75, 0.72, 0.52), 0.30 * smoothstep(0.03, 0.0, abs(r - 0.42 + 0.13 * f32(i))));
        }
    }
    out = mix(out, vec3<f32>(0.35, 0.02, 0.01), 0.8 * c.blood * smoothstep(0.4, 0.55, fbm(c.w / 10.0)));
    out = mix(out, GOLD * glint(c.w), 0.8 * smoothstep(0.35, 0.8, edge(c, 0.09)));
    if (c.thing > 0u) {
        // Coloured in, then outlined in gold.
        let ring = smoothstep(-2.6, -1.4, g.y) * (1.0 - g.x);
        out = mix(out, GOLD * glint(c.w) * 1.1, ring * 0.9);
        out = mix(out, c.fg * (1.0 + 0.5 * smoothstep(0.0, 3.0, g.y)), g.x);
    } else {
        out = mix(out, c.fg, g.x * 0.75);
    }
    out *= u.day.rgb + u.lamp.rgb * c.lamp * night();
    if (c.thing == 7u || c.thing == 8u) { out += c.fg * g.x * night() * 1.2; }
    return out;
}

fn figure(q: Figure, g: vec2<f32>) -> vec4<f32> {
    let light = u.day.rgb * 0.6 + 0.4 + u.lamp.rgb * q.lamp * night() * 0.5;
    if (q.kind == GLOW) { return over(GOLD * 2.0, q.color.a * max(g.x, 0.4 * smoothstep(-7.0, 1.0, g.y))); }
    if (q.kind == RAIN || q.kind == MOTE) { return over(q.color.rgb * light, q.color.a * g.x * 0.6); }
    if (q.kind == DRAGON) {
        let sheen = GOLD * (1.3 + 1.2 * pow(0.5 + 0.5 * sin(q.param * 30.0 - now() * 7.0), 3.0));
        let ring = smoothstep(-5.0, -3.0, g.y);
        return over(mix(vec3<f32>(0.01, 0.07, 0.16), sheen, g.x), max(ring, g.x));
    }
    let made = creature(q, g, light, 5.0, vec3<f32>(1.0, 0.1, 0.03));
    let ring = smoothstep(-5.0, -4.2, g.y) * smoothstep(-2.6, -3.4, g.y) * q.color.a;
    return mix(made, vec4<f32>(q.color.rgb * light, 1.0), ring * 0.8);
}

fn panel(px: vec2<f32>) -> vec3<f32> {
    let silk = vec3<f32>(0.55, 0.35, 0.135) * (0.86 + 0.28 * fbm(px / 190.0));
    let x = px.x - u.view.z;
    // A brocade border.
    let k = abs(fract(vec2<f32>(x, px.y) / 14.0) - 0.5);
    let band = step(x, 14.0);
    let cloth = mix(vec3<f32>(0.03, 0.09, 0.16), GOLD * glint(px), step(k.x + k.y, 0.28));
    return mix(silk, cloth, band);
}

fn finish(px: vec2<f32>) -> vec3<f32> {
    var c = scene_at(px) * weave(px);
    if (on_map(px)) {
        let w = px + u.view.xy;
        // Bands of white cloud with a drawn rim.
        let f = fbm(vec2<f32>(w.x / 420.0 - now() * 0.025, w.y / 90.0));
        let cloud = smoothstep(0.66, 0.74, f);
        let paler = vec3<f32>(0.80, 0.72, 0.54) * u.day.rgb;
        c = mix(c, paler, cloud * 0.55);
        c = mix(c, GOLD * glint(px) * u.day.rgb, 0.7 * smoothstep(0.010, 0.0, abs(f - 0.665)));
        c += max(wide_at(px) - 0.45, vec3<f32>(0.0)) * 0.45 * night();
        c *= 1.0 - 0.22 * smoothstep(0.55, 1.0, fbm(px / 330.0 + 21.0));
        let q = px / vec2<f32>(u.view.z, u.size.y) - 0.5;
        c *= mix(vec3<f32>(1.0), vec3<f32>(0.72, 0.60, 0.44), smoothstep(0.16, 0.5, dot(q, q)));
    }
    return c;
}
