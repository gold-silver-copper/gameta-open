// Lighting for the scene shaders (terrain, plants, bodies), after common.wgsl.
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

// Taps of a soft shadow edge: a disc of points, turned per pixel so the
// pattern does not show as bands.
const DISC: array<vec2<f32>, 8> = array<vec2<f32>, 8>(
    vec2(-0.613, 0.617), vec2(0.170, -0.040), vec2(-0.299, 0.791), vec2(0.645, 0.493),
    vec2(-0.651, 0.717), vec2(0.421, 0.027), vec2(-0.817, -0.271), vec2(-0.705, -0.668),
);

// How many shadow texels across the taps reach. Little more than the comparison
// sampler's own 2 × 2 filter: a sun's soft edge is about a centimetre where a
// shadow falls a metre from its caster, about a texel of the nearest cascade,
// so a wider spread smeared the buggy's 4 cm tubes away.
const SPREAD: f32 = 1.25;

// How much sun reaches `p` in cascade `c`, from a disc of taps `spread`
// texels across.
fn cascade_lit(p: vec3<f32>, n: vec3<f32>, c: u32, spread: f32, turn: f32) -> f32 {
    let texel = frame.texel[c];
    // Step off the surface along the normal so it does not shadow itself.
    let q = p + n * texel * 1.5;
    let lp = frame.cascades[c] * vec4(q, 1.0);
    let uv = lp.xy * vec2(0.5, -0.5) + 0.5;
    let step = spread / f32(textureDimensions(shadow_map).x);
    let cs = vec2(cos(turn), sin(turn));
    var lit = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let d = DISC[i];
        let o = vec2(d.x * cs.x - d.y * cs.y, d.x * cs.y + d.y * cs.x);
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + o * step, c, lp.z);
    }
    return lit / 8.0;
}

// How much sun reaches `p` (0 = full shadow), from the cascade covering it,
// blended into the next over the last part of each so no seam shows.
fn sunlit(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let dist = distance(p, frame.cam.xyz);
    if dist > frame.splits.w { return 1.0; }
    var c = 0u;
    for (var i = 0u; i < 3u; i++) {
        if dist > frame.splits[i] { c = i + 1u; }
    }
    // The taps' turn from the pixel `p` lands on (interleaved gradient noise), so the pattern
    // stays put on the screen as things move and is fine grain, never blocks.
    let clip = frame.view_proj * vec4(p, 1.0);
    let pixel = floor((clip.xy / clip.w * vec2(0.5, -0.5) + 0.5) * frame.screen.xy);
    let turn = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715)))) * 6.283;
    var lit = cascade_lit(p, n, c, SPREAD, turn);
    let end = frame.splits[c];
    let blend = smoothstep(end * 0.85, end, dist);
    if blend > 0.0 && c < 3u {
        lit = mix(lit, cascade_lit(p, n, c + 1u, SPREAD, turn), blend);
    }
    // Fade out at the far edge of the last cascade rather than cut off.
    let fade = smoothstep(frame.splits.w * 0.8, frame.splits.w, dist);
    return mix(lit, 1.0, fade);
}

// Sun, sky and light bounced off the desert floor on a surface of `albedo`
// with normal `n`, where `seen` is the share of the sky not hidden by the
// ground around. `wrap` lets light reach round thin leaves and twigs. `solid`
// is the surface's own normal, without any finer bumps on it: the shadow test
// steps off along it.
fn shade_bumped(albedo: vec3<f32>, n: vec3<f32>, solid: vec3<f32>, p: vec3<f32>, wrap: f32, seen: f32) -> vec3<f32> {
    let sun = frame.sun_dir.xyz;
    let ndl = max((dot(n, sun) + wrap) / (1.0 + wrap), 0.0);
    let lit = sunlit(p, solid);
    let direct = frame.sun_colour.rgb * ndl * lit;
    // The sky lights what faces up, the sunlit ground what faces down; both
    // as seen by a surface turned that way.
    return apply_haze(albedo * (direct + ambient_light(n, seen, lit)), p);
}

// Share of the sky a surface facing up sees filled instead by sunlit land: walls, rocks, the
// rise of the ground round it. Shade in the desert is lit warm by it as much as blue by the sky.
const LAND_FILL: f32 = 0.22;

// Light off the sunlit ground round the eye, as a surface facing it sees it.
fn land_light() -> vec3<f32> {
    return frame.bounce.rgb * (frame.sun_colour.rgb * frame.sun_dir.y + frame.sky_light.rgb);
}

// The light from all round reaching a surface with normal `n`: the sky over what faces up,
// sunlit ground under what faces down, and some ground light everywhere (LAND_FILL). Where
// the land round hides some of the sky (`seen` the share still open), that land lights it
// instead: lit by the sun as much as this point is (`lit`), since land close round a crack,
// a ripple's trough or a wash's floor shares its sun or shade, and never brighter than the
// open sky would have been, so a hollow is never lighter than the flat ground round it.
fn ambient_light(n: vec3<f32>, seen: f32, lit: f32) -> vec3<f32> {
    let up = n.y * 0.5 + 0.5;
    let open = mix(frame.sky_light.rgb, land_light(), mix(LAND_FILL, 1.0, 1.0 - up));
    let near = frame.bounce.rgb * (frame.sky_light.rgb + frame.sun_colour.rgb * frame.sun_dir.y * lit);
    return mix(min(near, open), open, seen);
}

fn shade_seen(albedo: vec3<f32>, n: vec3<f32>, p: vec3<f32>, wrap: f32, seen: f32) -> vec3<f32> {
    return shade_bumped(albedo, n, n, p, wrap, seen);
}

fn shade(albedo: vec3<f32>, n: vec3<f32>, p: vec3<f32>, wrap: f32) -> vec3<f32> {
    return shade_seen(albedo, n, p, wrap, 1.0);
}
