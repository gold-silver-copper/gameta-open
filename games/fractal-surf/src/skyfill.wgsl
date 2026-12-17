// Premultiplied terrain over the current full-resolution sky. A clear
// ray, even on the first frame, shows the sky map and not the haze.
@group(1) @binding(0) var far_world: texture_2d<f32>;
@group(1) @binding(1) var sky_map: texture_2d<f32>;
@group(1) @binding(2) var sky_s: sampler;
@group(1) @binding(3) var far_s: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // At the farthest depth (0: nearer is greater): the pass keeps it
    // where no chunk was drawn.
    return fullscreen(i);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    // This pass is the window's size; the far world is kept smaller.
    let size = vec2<f32>(u.origin.w, u.haze.w);
    let end = u.air.y * DEPTH;
    var held = vec4<f32>(0.0);
    if u.far.y == 0.0 {
        held = textureSampleLevel(far_world, far_s, frag.xy / size, 0.0);
        if held.a >= 1.0 { return vec4<f32>(held.rgb, end); }
    }
    let uv = vec2<f32>(frag.x / size.x * 2.0 - 1.0, 1.0 - frag.y / size.y * 2.0);
    let th = u.eye.w;
    let dir = normalize(u.fwd.xyz + u.right.xyz * uv.x * th + u.up.xyz * uv.y * th * size.y / size.x);
    let lon = atan2(dir.x, dir.z);
    let lat = asin(clamp(dir.y, -1.0, 1.0));
    let at = vec2<f32>(lon / 6.2831853 + 0.5, 0.5 - lat / 3.14159265);
    var sky_rgb = textureSampleLevel(sky_map, sky_s, at, 0.0).rgb;
    if u.chart.w != 0.0 {
        // The same low air as on the islands, thinning into a blue
        // vault. Keep the sky's mathematical drawing behind the sun.
        let vault = sky_rgb * vec3<f32>(0.27, 0.76, 1.42) + vec3<f32>(0.005, 0.012, 0.062);
        let veil = 1.0 - smoothstep(0.0, 0.42, abs(dir.y));
        let day = max(0.0, dot(dir, u.sun.xyz));
        let gold = vec3<f32>(1.0, 0.54, 0.21) * (pow(day, 20.0) * 0.45 + smoothstep(0.9990, 0.9992, day));
        sky_rgb = mix(vault, fog_colour(dir), veil) + gold;
    }
    return vec4<f32>(held.rgb + (1.0 - held.a) * sky_rgb, end);
}
