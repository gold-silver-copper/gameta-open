// The near world: the chunks the mesher built round the player
// (`world_gen::explore::mesher`), drawn as triangles and lit as the
// march lights what lies past them (`world.wgsl`, whose uniform and air
// come before this file). A chunk's vertices are in its own frame, metres
// from its corner; its instance carries the corner from the view's origin.
//
// `fs_cover` writes only how far the surface is, at the march's size, so
// the march skips what the chunks hide; `fs_lit` is the picture.

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
    // The chunk's corner from the view's origin; w: its material family.
    @location(3) corner: vec4<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) @interpolate(flat) family: f32,
};

// (`NEAR`, the nearest drawn, comes before this file: `chunkpass::NEAR`.)

@vertex
fn vs_chunk(in: VIn) -> VOut {
    let at = in.pos + in.corner.xyz;
    let v = at - u.eye.xyz;
    let z = dot(v, u.fwd.xyz);
    let th = u.eye.w;
    var out: VOut;
    out.clip = vec4<f32>(
        dot(v, u.right.xyz) / th,
        dot(v, u.up.xyz) / th * u.screen.x / u.screen.y,
        NEAR,
        z,
    );
    out.at = at;
    out.normal = in.normal;
    out.colour = in.colour;
    out.family = in.corner.w;
    return out;
}

// The sun's view, for its shadow map: depth only.
@vertex
fn vs_shadow(in: VIn) -> @builtin(position) vec4<f32> {
    return u.light * vec4<f32>(in.pos + in.corner.xyz, 1.0);
}

@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_cmp: sampler_comparison;

// How much of the sun reaches a point (metres from the origin) on a face
// with normal `n`: the shadow map, four taps; all of it past the map.
fn sunlit(at: vec3<f32>, n: vec3<f32>) -> f32 {
    let p = u.light * vec4<f32>(at + n * 0.35, 1.0);
    let uv = p.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || p.z > 1.0 {
        return 1.0;
    }
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    var lit = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<f32>(f32(k & 1) - 0.5, f32(k >> 1u) - 0.5) * texel * 1.5;
        lit += textureSampleCompareLevel(shadow_map, shadow_cmp, uv + o, p.z - 0.0015);
    }
    // Leave no hard square of sunlight at the edge of the shadow map.
    return mix(lit * 0.25, 1.0, smoothstep(0.76, 1.0, max(abs(p.x), abs(p.y))));
}

// How much darker each material family's undersides are.
const UNDERSIDE: array<f32, 15> = array<f32, 15>(
    0.3, 0.35, 0.25, 0.0, 0.15, 0.1, 0.2, 0.0, 0.0, 0.3, 0.35, 0.2, 0.0, 0.0, 0.0,
);

// The level lines' colour: the surface colour's complement (mirrored
// through its own lightness), as bright as the colour's brightest
// channel, leaned toward the sky at the horizon.
fn line_accent(color: vec3<f32>) -> vec3<f32> {
    let top = max(max(color.r, color.g), color.b);
    let bottom = min(min(color.r, color.g), color.b);
    let opposite = vec3<f32>(top + bottom) - color;
    let lit = opposite / max(max(max(opposite.r, opposite.g), opposite.b), 1e-3);
    let sky = u.haze.rgb / max(max(max(u.haze.r, u.haze.g), u.haze.b), 1e-3);
    return mix(lit, sky, 0.35) * (0.3 + 0.7 * top);
}

@fragment
fn fs_cover(in: VOut) -> @location(0) vec4<f32> {
    if HAS_CLIP && clip_sdf(in.at) > 0.0 { discard; }
    let t = distance(in.at, u.eye.xyz);
    return vec4<f32>(0.0, 0.0, 0.0, t * DEPTH);
}

// Two crests of light run out over the actual faces, revealing the bank
// even when its plain colour matches the sky. An echo stays at the bite
// while the rider accelerates toward it; it never follows the camera.
fn echo(v: vec3<f32>, wave: vec4<f32>, reach: f32, footprint: f32) -> f32 {
    if wave.w <= 0.0 { return 0.0; }
    let r = distance(v, wave.xyz);
    let front = reach * (1.0 - wave.w);
    let width = 0.14 + 0.012 * front;
    let band = min(abs(r - front), abs(r - 0.72 * front) * 2.0);
    let visible = max(width, footprint);
    let ridge = (1.0 - smoothstep(0.0, visible, band)) * width / visible;
    return wave.w * (ridge + 0.32 * exp(-r * 0.45));
}

// Mother of pearl. Slice a hierarchy of octahedra *through* the
// surface: on a flat bank they nest, on a curved one they wind around
// the profile. Fade whole octaves before they can crawl under motion.
// All periods divide the 8192 m wrapped origin.
fn nacre(world: vec3<f32>, footprint: f32) -> vec2<f32> {
    var p = world / 32.0;
    var width = footprint / 32.0;
    var ink = vec2<f32>(0.0);
    var strength = 1.0;
    for (var i = 0; i < 6; i++) {
        let v = abs(fract(p) - 0.5);
        let line = abs(v.x + v.y + v.z - 0.7);
        let show = 1.0 - smoothstep(0.025, 0.12, width);
        let edge = 1.0 - smoothstep(0.0, max(width, 0.038), line);
        ink += vec2<f32>(edge, smoothstep(0.0, 0.35, line) - 0.5) * (show * strength);
        p *= 2.0;
        width *= 2.0;
        strength *= 0.79;
    }
    return ink;
}

@fragment
fn fs_lit(in: VOut) -> @location(0) vec4<f32> {
    if HAS_CLIP && clip_sdf(in.at) > 0.0 { discard; }
    let eye = u.eye.xyz;
    let v = in.at - eye;
    let t = length(v);
    let dir = v / max(t, 1e-4);
    var n = normalize(in.normal);
    // The chunks are two-sided: a face seen from behind is lit as it faces.
    if dot(n, dir) > 0.0 {
        n = -n;
    }
    // hyper-surf's surface: the paint, toned where it stands in the world
    // so a long wall is not one flat colour (a slow drift over tens of
    // metres and a finer grain that fades with distance), each material
    // family's own close-up detail, undersides darker.
    let world = in.at + u.origin.xyz;
    let family = in.family;
    let footprint = max(length(dpdx(v)), length(dpdy(v)));
    let across = cross(dpdx(in.at), dpdy(in.at));
    let facet = across * inverseSqrt(max(dot(across, across), 1e-30));
    let face = select(facet, -facet, dot(facet, dir) >= 0.0);
    let level = face.y;
    // Cut crystal faces should meet at a crease. Keep just enough of
    // the field normal to soften the joins within each flat plane.
    let crystal = family == 5.0 && u.far.y == 0.0;
    if crystal {
        n = normalize(mix(n, face, 0.85));
    }
    let side_face = 1.0 - saturate(n.y * 0.5 + 0.5);
    let detail_fade = 1.0 - smoothstep(160.0, 1300.0, t);
    var rgb = in.colour.rgb;
    let faceted = crystal || (family > 3.5 && family < 4.5);
    let untextured = (family > 7.5 && family < 8.5) || (family > 11.5 && family < 12.5);
    let macro_tone = value_noise(world.xz * 0.018 + world.y * 0.004);
    rgb *= select(0.84 + 0.32 * macro_tone, 1.0, untextured);
    // The close-up detail, only as far as it shows.
    if detail_fade > 0.0 && !faceted {
        let micro_tone = value_noise(world.xz * 0.11 + vec2<f32>(world.y * 0.06, 0.0));
        rgb *= 1.0 + (0.16 * micro_tone - 0.08) * detail_fade;
    }
    if detail_fade <= 0.0 {
        // Past where any family's detail shows.
    } else if family < 0.5 {
        // Rock: strata, tonal bands that follow height, broken by a slow
        // drift so beds wander like real sediment.
        let strata = value_noise(
            vec2<f32>(world.y * 0.22, 0.0) + vec2<f32>(value_noise(world.xz * 0.01) * 1.8, 0.0),
        );
        rgb *= 1.0 + (0.14 * strata - 0.07) * side_face * detail_fade;
    } else if family < 1.5 {
        // Built: tight rectilinear panel seams every few metres.
        let seam_uv = fract(world.xz / 3.0);
        let seam_y = fract(world.y / 3.0);
        let edge = min(
            min(seam_uv.x, 1.0 - seam_uv.x),
            min(min(seam_uv.y, 1.0 - seam_uv.y), min(seam_y, 1.0 - seam_y)),
        );
        rgb *= 1.0 - (1.0 - smoothstep(0.01, 0.03, edge)) * 0.16 * detail_fade;
    } else if family < 2.5 {
        // Organic: soft blotches that lean the hue rather than the tone.
        let blotch = value_noise(world.xz * 0.05 + vec2<f32>(world.y * 0.03, 7.0));
        rgb = mix(rgb, rgb * vec3<f32>(1.08, 0.95, 1.02), blotch * 0.5 * detail_fade);
    }
    var pearl = vec2<f32>(0.0);
    if family == 6.0 && u.chart.w == 0.0 && footprint < 4.0 {
        pearl = nacre(world, footprint);
        rgb *= 1.0 + 0.21 * pearl.y - 0.23 * pearl.x;
    }
    rgb *= 1.0 - saturate(-n.y) * UNDERSIDE[u32(clamp(family, 0.0, 14.0))];
    let glow = 1.0 - in.colour.a;
    // The sun's map is asked only by faces the sun can reach.
    var sun = 0.0;
    if dot(n, u.sun.xyz) > 0.0 {
        sun = sunlit(in.at, n);
    }
    var col = lit(rgb, glow, n, sun);
    if u.ambient.w > 0.0 {
        let ink = flux(world, footprint);
        let sheen = 1.0 - saturate(-dot(dir, n));
        let shine = rgb + vec3<f32>(0.017, 0.06, 0.088);
        col = col * (1.0 - 0.27 * saturate(ink.x)) + shine * (0.18 + 0.7 * sheen) * ink.y;
    }
    if u.chart.w != 0.0 {
        col = glaze(col, in.at, n, dir, sun, footprint, vec4<f32>(rgb, glow), t);
    }
    // Faces steep enough to surf carry faint level lines along them:
    // judged by the triangle the player collides with, facing the camera,
    // not the smoothed normal; only where the lines stand apart on screen.
    let surfable = smoothstep(0.38, 0.44, level) * (1.0 - smoothstep(0.64, 0.7, level));
    let contour = abs(fract(world.y / 4.0) - 0.5) * 4.0;
    let rise = max(fwidth(world.y), 1e-4);
    let line = 1.0 - smoothstep(0.0, rise * 1.5, contour);
    let apart = smoothstep(8.0, 20.0, 4.0 / rise);
    // On the three open landscapes, a brighter contour every fourth
    // interval lets the eye follow a ride across a broad unbroken bank.
    let major = 1.0 - smoothstep(0.0, rise * 1.5, abs(fract((world.y - 2.0) / 16.0 + 0.5) - 0.5) * 16.0);
    let weight = mix(0.25, 0.45 + major, u.far.y);
    col += line_accent(in.colour.rgb) * surfable * line * apart * weight;
    col += line_accent(in.colour.rgb) * pearl.x * (0.036 + 0.08 * pow(1.0 - saturate(-dot(dir, n)), 2.0));
    let bite = echo(v, u.waves[0], 28.0, footprint);
    // Keep near landings out of the foreground. A crest seen edge-on
    // from metres away otherwise reads as a white streak across the view.
    let hop = echo(v, u.waves[1], 18.0, footprint) * smoothstep(3.0, 11.0, t);
    col += vec3<f32>(1.0, 0.67, 0.28) * bite * 1.35
         + mix(line_accent(in.colour.rgb), vec3<f32>(0.82, 0.96, 1.0), 0.6) * hop * 0.25;
    col += rim_light(n, dir, 1.0);
    col = apply_air(col, dir, t, in.at.y - eye.y);
    return vec4<f32>(col, t * DEPTH);
}

// --- Motes ---------------------------------------------------------------
// The swarms' lights (`life.rs`): points of light added over the scene,
// behind whatever the chunks hide. An instance a mote: where it is
// (metres from the view's origin) and its radius; its light.

struct MoteIn {
    @location(0) at: vec4<f32>,
    @location(1) light: vec4<f32>,
};

struct MoteOut {
    @builtin(position) clip: vec4<f32>,
    // The corner of its square, -1 to 1.
    @location(0) corner: vec2<f32>,
    @location(1) light: vec3<f32>,
    @location(2) wings: vec2<f32>,
};

// The least a mote is drawn, pixels of radius: a smaller one is drawn
// this size and its light thinned to match, so a far swarm is faint, not
// a speckle. And how far they are seen, metres.
const MOTE_LEAST: f32 = 1.2;
const MOTE_SIGHT: f32 = 340.0;

@vertex
fn vs_mote(@builtin(vertex_index) i: u32, in: MoteIn) -> MoteOut {
    var out: MoteOut;
    out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    out.corner = vec2<f32>(0.0);
    out.light = vec3<f32>(0.0);
    out.wings = vec2<f32>(0.0);
    let v = in.at.xyz - u.eye.xyz;
    let z = dot(v, u.fwd.xyz);
    if z < NEAR * 4.0 { return out; }
    let t = length(v);
    let th = u.eye.w;
    let window = vec2<f32>(u.origin.w, u.haze.w);
    // A few of the lights in a swarm unfold. A wingspan of 1.4 m
    // gives the enormous banks a human scale. Like the lights, they
    // follow the world's air currents, never the camera or its speed.
    let sail = u.chart.w != 0.0 && in.light.w < 0.065;
    let radius = select(in.at.w, 0.7, sail);
    // A sail is parallel to the camera plane. Point sprites instead
    // retain their angular size as the view turns past them.
    let pixels = radius / (select(t, z, sail) * 2.0 * th / window.x);
    let thin = min(1.0, (pixels / MOTE_LEAST) * (pixels / MOTE_LEAST));
    let seen = thin * (1.0 - fog_of(t)) * (1.0 - smoothstep(MOTE_SIGHT * 0.7, MOTE_SIGHT, t));
    var light = in.light.rgb * seen;
    if sail {
        let phase = 120.0 * in.light.w;
        out.wings = vec2<f32>(0.3 * sin(phase + u.screen.z), 0.35 + 0.34 * sin(phase + 6.0 * u.screen.z));
        light = mix(light, light.bgr, 0.3) * smoothstep(2.0, 12.0, t);
    }
    if max(light.r, max(light.g, light.b)) < 0.004 {
        return out;
    }
    let corner = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u)) * 2.0 - 1.0;
    let across = max(pixels, MOTE_LEAST) * 2.0;
    out.clip = vec4<f32>(
        dot(v, u.right.xyz) / th + corner.x * across / window.x * z,
        dot(v, u.up.xyz) / th * window.x / window.y + corner.y * across / window.y * z,
        NEAR,
        z,
    );
    out.corner = corner;
    out.light = light;
    return out;
}

@fragment
fn fs_mote(in: MoteOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.corner, in.corner);
    if r2 > 1.0 {
        discard;
    }
    if in.wings.y > 0.0 {
        let x = abs(in.corner.x);
        let y = in.corner.y - in.wings.x * in.corner.x;
        let crease = abs(y + 0.17 - in.wings.y * x);
        let kite = 1.0 - smoothstep(0.0, 0.56 - 0.46 * x, crease);
        return vec4<f32>(in.light * kite, 0.0);
    }
    return vec4<f32>(in.light * exp(-3.0 * r2), 0.0);
}
