// The probes' light, made again whenever the key light has moved: each
// probe asks the sixteen places on the stone round it (found once, on the
// CPU: probe.rs) whether the light now reaches them, and through what
// glass. That, with the sky it sees and a share of the flames it sees, is
// what it gives the faces near it. One level of the grid a draw.
// (`Light` and `sunlight` come from sun.wgsl.)

@group(0) @binding(0) var<uniform> light: Light;
@group(0) @binding(1) var sun_map: texture_depth_2d;
@group(0) @binding(2) var compare: sampler_comparison;
@group(0) @binding(3) var glass_map: texture_2d<f32>;
@group(0) @binding(4) var glass_depth: texture_depth_2d;
@group(0) @binding(5) var seen: texture_2d_array<f32>;

const RAYS: i32 = 16;
// (`STONE_BACK`, what stone gives back of the light that falls on it, and
// `FLAME_FILL` come from light.rs.)

struct Level {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) level: u32,
}

@vertex
fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) level: u32) -> Level {
    var out: Level;
    let q = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    out.clip = vec4<f32>(q * 2.0 - 1.0, 0.0, 1.0);
    out.level = level;
    return out;
}

@fragment
fn fs(in: Level) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(in.clip.xy);
    let at = vec2<i32>(cell.x, cell.y + i32(in.level) * i32(light.probe_dims.z));
    let middle = light.probe_lo.xyz
        + (vec3<f32>(f32(cell.x), f32(in.level), f32(cell.y)) + 0.5) * light.probe_lo.w;
    var back = vec3<f32>(0.0);
    for (var r = 0; r < RAYS; r += 1) {
        let h = textureLoad(seen, at, r, 0);
        if h.a > 0.5 {
            back += sunlight(middle + h.xyz);
        }
    }
    let sky = textureLoad(seen, at, RAYS, 0);
    let flames = textureLoad(seen, at, RAYS + 1, 0);
    let bounce = back / f32(RAYS) * light.key_colour.rgb * STONE_BACK;
    // (light.rs's `shut`.) What a shut place keeps: light gone round corners.
    let shut = clamp(1.0 - sky.a * 3.0, 0.0, 1.0);
    let kept = (light.sky_colour.rgb * SHUT_SKY + SHUT_AIR) * shut;
    return vec4<f32>(sky.rgb * light.sky_colour.rgb + bounce + flames.rgb * FLAME_FILL + kept, sky.a);
}
