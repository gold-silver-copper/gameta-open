// The living background: slow field lines in the ground colour's range, tinted
// toward the card's field colour. Stays dim so panels keep their contrast.
struct U {
    size: vec2<f32>,
    time: f32,
    pulse: f32,
    tint: vec4<f32>,
    ground: vec4<f32>,
}
@group(0) @binding(0) var<uniform> u: U;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

fn potential(p: vec2<f32>, t: f32) -> f32 {
    var v = 0.0;
    v += sin(p.x * 1.7 + t * 0.21 + sin(p.y * 1.3 - t * 0.13) * 1.6);
    v += 0.6 * sin(p.y * 2.3 - t * 0.17 + sin(p.x * 0.9 + t * 0.11) * 2.0);
    v += 0.35 * (value_noise(p * 1.6 + vec2<f32>(t * 0.05, -t * 0.04)) - 0.5) * 4.0;
    return v;
}

@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let aspect = u.size.x / max(u.size.y, 1.0);
    let uv = pos.xy / max(u.size, vec2<f32>(1.0));
    let p = vec2<f32>(uv.x * aspect, uv.y) * 2.2;
    let ground = srgb_decode(u.ground.rgb);
    var color = ground;
    if u.tint.a > 0.5 {
        let v = potential(p, u.time);
        // Field lines: thin bands of equal potential.
        let bands = abs(fract(v * 2.2) - 0.5) * 2.0;
        let width = fwidth(v * 2.2) * 1.4 + 0.002;
        let line = 1.0 - smoothstep(0.0, width * 2.0, 1.0 - bands);
        let tint = srgb_decode(u.tint.rgb);
        let glow = exp(-length(uv - vec2<f32>(0.5, 0.35)) * 2.2);
        let strength = 0.016 + 0.03 * u.pulse;
        color += tint * line * strength * (0.4 + glow);
        color += tint * glow * (0.006 + 0.012 * u.pulse);
        // A soft particle haze.
        let cell = floor(pos.xy / 9.0);
        let spark = step(0.996, hash2(cell + floor(u.time * 0.05) * 7.0));
        color += tint * spark * 0.01;
    }
    let vignette = 1.0 - 0.35 * length(uv - vec2<f32>(0.5)) ;
    return vec4<f32>(color * vignette, 1.0);
}
