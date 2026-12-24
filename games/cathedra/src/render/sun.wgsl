// The light that throws shadows (the sun by day, the moon by night), as
// the maps drawn from where it stands tell it: how far its light gets,
// and what glass it passed on the way. Whoever includes this declares
// `light`, `sun_map`, `compare`, `glass_map` and `glass_depth`.

struct Light {
    key_proj: mat4x4<f32>,
    // The way to the light.
    key: vec4<f32>,
    key_colour: vec4<f32>,
    // What the open sky gives a face.
    sky_colour: vec4<f32>,
    // The probes' grid: its low corner and the metres between probes; how
    // many along x, up and along z.
    probe_lo: vec4<f32>,
    probe_dims: vec4<f32>,
    // The lamps' grid: its corner (x, z), a cell's side, cells a side.
    grid: vec4<f32>,
}

// The key light reaching `p`: none in shadow (a hard edge), the glass's
// colours behind a window.
fn sunlight(p: vec3<f32>) -> vec3<f32> {
    let c = light.key_proj * vec4<f32>(p, 1.0);
    let uv = c.xy * vec2<f32>(0.5, -0.5) + 0.5;
    if uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || c.z > 1.0 {
        return vec3<f32>(1.0);
    }
    let lit = step(0.5, textureSampleCompareLevel(sun_map, compare, uv, c.z - 0.0004));
    let size = vec2<f32>(textureDimensions(glass_depth));
    let at = vec2<i32>(uv * size);
    let behind = textureLoad(glass_depth, at, 0).r;
    var tint = vec3<f32>(1.0);
    if c.z > behind + 0.0005 {
        tint = textureLoad(glass_map, at, 0).rgb;
    }
    return tint * lit;
}
