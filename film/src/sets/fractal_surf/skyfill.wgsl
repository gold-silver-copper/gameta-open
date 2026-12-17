// The scene's ground: the far world as resolved (kept at the march's
// size), and wherever it holds nothing nearer than the haze's end, the
// painted sky map (`sky.wgsl`) in that direction. Drawn after the chunks,
// only where they left the view open.
// `air.wgsl` comes first (the camera).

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
    let held = textureSampleLevel(far_world, far_s, frag.xy / size, 0.0);
    let end = u.air.y * DEPTH;
    if held.a < end * 0.999 {
        return held;
    }
    let uv = vec2<f32>(frag.x / size.x * 2.0 - 1.0, 1.0 - frag.y / size.y * 2.0);
    let th = u.eye.w;
    let dir = normalize(u.fwd.xyz + u.right.xyz * uv.x * th + u.up.xyz * uv.y * th * size.y / size.x);
    let lon = atan2(dir.x, dir.z);
    let lat = asin(clamp(dir.y, -1.0, 1.0));
    let at = vec2<f32>(lon / 6.2831853 + 0.5, 0.5 - lat / 3.14159265);
    return vec4<f32>(textureSampleLevel(sky_map, sky_s, at, 0.0).rgb, held.a);
}
