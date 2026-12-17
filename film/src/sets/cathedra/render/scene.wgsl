// The scene, drawn small (LOOK.md): every face from its pixel-art
// texture at 16 texels a metre, anchored to the world; lit in steps by
// the key light, the probes and the flames (light.wgsl); fogged in
// whole steps; under a sky painted in its own pixels. What leaves here is still
// light; post.wgsl presses it to the palette.

struct Frame {
    view_proj: mat4x4<f32>,
    // The eye, and the time in seconds.
    eye: vec4<f32>,
    // The eye's axes; with them half the view's width and height at a
    // metre ahead, and the near plane.
    right: vec4<f32>,
    up: vec4<f32>,
    fwd: vec4<f32>,
    // The way to the sun, and how far into night it is (0..1).
    sun: vec4<f32>,
    // The way to the moon, and how much of its face is lit.
    moon: vec4<f32>,
    // The small picture's size in pixels.
    size: vec4<f32>,
    // The far hills: the tangent of the horizon's height in each of 128
    // directions from +x towards +z.
    skyline: array<vec4<f32>, 32>,
    // A war: smoke, fires' glow, flash, mode (0 none, 1 night fire, 2 shelled dawn);
    // where the fires are and how far they spread; where a flash is and its reach.
    war: vec4<f32>,
    fire: vec4<f32>,
    flash: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var art: texture_2d_array<f32>;
@group(0) @binding(2) var nearest: sampler;

const KIND_GLOW: u32 = 5u;
const KIND_WINDOW: u32 = 16u;
const KIND_WAX: u32 = 19u;
// One of the sky's own pixels, radians (about a pixel of the picture, looking level).
const SKY_PIXEL: f32 = 0.0045;

// The sky's colour along `dir` without what is painted on it: by day
// blue, paler low down; at dusk gold and rose toward the sun and violet
// away from it; at night ink.
fn air(dir: vec3<f32>) -> vec3<f32> {
    let h = pow(1.0 - max(dir.y, 0.0), 3.0);
    let night = frame.sun.w;
    let flat_dir = normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let flat_sun = normalize(vec3<f32>(frame.sun.x, 0.0, frame.sun.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let toward = pow(dot(flat_dir, flat_sun) * 0.5 + 0.5, 2.0);
    // How low the sun is: 0 high, 1 at the skyline.
    let low = (1.0 - smoothstep(0.0, 0.42, frame.sun.y)) * (1.0 - night);
    let day = mix(BLUE4, BLUE7, h);
    let glow = mix(mix(ROSE4, ROSE6, h), mix(ROSE5, GOLD6, h), toward);
    let dusk = mix(mix(BLUE2, ROSE3, toward * 0.6), glow, h);
    let dark = mix(STONE0 * 0.6, BLUE1 * 0.7, h);
    return war_air(dir, mix(mix(day, dusk, low), dark, night));
}

// How much a direction looks toward the fires, 0..1.
fn toward_fire(dir: vec3<f32>) -> f32 {
    let to = frame.fire.xyz - frame.eye.xyz;
    let f = normalize(vec3<f32>(to.x, 0.0, to.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let d = normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(1e-5, 0.0, 0.0));
    return dot(f, d) * 0.5 + 0.5;
}

// The sky over a war: a city burning lights its own sky red from below;
// a shelled height at dawn is under a sky of smoke, rose low down.
fn war_air(dir: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let mode = frame.war.w;
    if mode < 0.5 {
        return c;
    }
    let h = 1.0 - max(dir.y, 0.0);
    if mode < 1.5 {
        let low = pow(h, 5.0);
        let glow = mix(vec3<f32>(0.012, 0.006, 0.012), vec3<f32>(0.3, 0.07, 0.015), low)
            * (0.35 + 1.0 * pow(toward_fire(dir), 3.0));
        return c * 0.25 + glow * frame.war.y;
    }
    let low = pow(h, 3.0);
    let smoke = mix(vec3<f32>(0.22, 0.21, 0.24), vec3<f32>(0.6, 0.36, 0.28), low);
    return mix(c, smoke, 0.55 * frame.war.x);
}

// A shell's flash on a face at `p` looking along `n` (no shadow: it is gone in a moment).
fn flash_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if frame.war.z <= 0.0 {
        return vec3<f32>(0.0);
    }
    let to = frame.flash.xyz - p;
    let d = length(to);
    let r = frame.flash.w;
    let face = max(dot(n, to / max(d, 1e-3)), 0.0) * 0.7 + 0.3;
    return vec3<f32>(1.0, 0.7, 0.4) * frame.war.z * face / (1.0 + d * d / (r * r));
}

fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x),
        mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x),
        mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

// How thick the smoke is at `p`: billows rising off the fires and
// drifting on the wind, thinning with height.
fn smoke_at(p: vec3<f32>) -> f32 {
    let t = frame.eye.w;
    let rise = vec3<f32>(-t * 1.6, -t * 2.4, -t * 0.7);
    let q = (p + rise) * 0.035;
    var n = vnoise(q) * 0.55 + vnoise(q * 2.03 + 7.1) * 0.3 + vnoise(q * 4.1 + 3.3) * 0.15;
    let off = length((p - frame.fire.xyz).xz) / frame.fire.w;
    let near = exp(-off * off);
    let above = p.y - frame.fire.y;
    var body: f32;
    if frame.war.w < 1.5 {
        // Over the burning town: thick from the roofs up, thinning far overhead.
        body = smoothstep(-6.0, 12.0, above) * exp(-max(above, 0.0) / 140.0) * (0.25 + 0.75 * near);
    } else {
        // Up a slope: lying low along the ground, under the height.
        body = exp(-max(above, 0.0) / 60.0) * smoothstep(-80.0, -10.0, above) * (0.3 + 0.7 * near);
    }
    return max(n - 0.42, 0.0) * 2.4 * body * frame.war.x;
}

// The haze that hides what is far: the low sky's own colour looking
// level, a darker and greener haze of land looking down over the country
// from a height (so what stands below the eye is lost in land, not in sky).
fn haze(dir: vec3<f32>) -> vec3<f32> {
    let level = normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let low = air(normalize(level + vec3<f32>(0.0, 0.05, 0.0))) * 0.8;
    let down = smoothstep(0.0, 0.06, -dir.y);
    return mix(low, low * vec3<f32>(0.7, 0.8, 0.68), down);
}

// The clouds' own hash of a lattice point, 0..1: the prelude's `hash2`
// shifted, so the sky keeps the clouds it was painted with.
fn cloud_hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030) + vec2<f32>(0.37, 0.71));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

// The sky as painted: its pixels are its own, so what is on it (sun,
// moon, clouds, stars) is made of squares that turn with the head.
fn sky(dir: vec3<f32>) -> vec3<f32> {
    let night = frame.sun.w;
    // Which of the sky's pixels, and the way to its middle.
    let turn = atan2(dir.z, dir.x);
    let rise = asin(clamp(dir.y, -1.0, 1.0));
    let cell = vec2<i32>(floor(vec2<f32>(turn, rise) / SKY_PIXEL));
    let mid = (vec2<f32>(cell) + 0.5) * SKY_PIXEL;
    let d = vec3<f32>(cos(mid.x) * cos(mid.y), sin(mid.y), sin(mid.x) * cos(mid.y));
    if d.y < 0.0 {
        // Below the skyline: the land beyond what is built, the fog's own
        // colour, so the town's far edge is lost in it.
        return haze(d);
    }
    // The hills far off (beyond the far land that is drawn): a haze a
    // little darker than the low sky, lighter than what is nearer.
    let k = u32(floor(fract(mid.x / 6.2831853) * 128.0 + 0.5)) % 128u;
    let hill = frame.skyline[k / 4u][k % 4u];
    if d.y / max(length(d.xz), 1e-4) < hill {
        return air(normalize(vec3<f32>(d.x, 0.05, d.z) + vec3<f32>(1e-5, 0.0, 0.0))) * 0.8 * 0.8;
    }
    var c = air(d);
    // Stars, a pixel each, overhead at night.
    let star = ihash(cell.x, cell.y, 77u);
    if (star % 211u) == 0u && d.y > 0.1 {
        c += mix(STONE5, STONE7, f32((star >> 9u) & 1u)) * night * night;
    }
    // Long flat clouds in two tones, lit from the sun's side.
    let drift = frame.eye.w * 0.0004;
    let lump = vec2<f32>((mid.x + drift) / 0.11, mid.y / 0.028);
    let base = floor(lump);
    let fr = fract(lump);
    let s = fr * fr * (3.0 - 2.0 * fr);
    let cloud = mix(mix(cloud_hash(base), cloud_hash(base + vec2<f32>(1.0, 0.0)), s.x),
        mix(cloud_hash(base + vec2<f32>(0.0, 1.0)), cloud_hash(base + vec2<f32>(1.0, 1.0)), s.x), s.y);
    let band = smoothstep(0.03, 0.14, d.y) * (1.0 - smoothstep(0.35, 0.7, d.y));
    if cloud * band > 0.56 {
        let low = (1.0 - smoothstep(0.0, 0.42, frame.sun.y)) * (1.0 - night);
        let top = mix(mix(STONE7, ROSE6, low), STONE2, night);
        let under = mix(mix(STONE6, GOLD5, low), STONE1, night);
        c = top;
        if cloud * band < 0.63 || fr.y < 0.3 {
            c = under;
        }
    }
    // The sun: a square-pixel disc, gold as it sinks.
    let to_sun = acos(clamp(dot(d, frame.sun.xyz), -1.0, 1.0));
    if to_sun < 0.024 {
        c = mix(GOLD6, GOLD7, smoothstep(0.05, 0.3, frame.sun.y)) * 1.6;
    } else if to_sun < 0.034 {
        c = mix(c, GOLD5, 0.7);
    }
    // The moon: a pale disc, its lit part turned to the sun.
    let m = frame.moon.xyz;
    let to_moon = acos(clamp(dot(d, m), -1.0, 1.0));
    if to_moon < 0.03 && m.y > -0.03 {
        let side = normalize(cross(m, vec3<f32>(0.0, 1.0, 0.0)));
        let upward = cross(side, m);
        var lit_side = side;
        if dot(frame.sun.xyz, side) < 0.0 {
            lit_side = -side;
        }
        let q = vec2<f32>(dot(d, lit_side), dot(d, upward)) / 0.03;
        let edge = sqrt(max(1.0 - q.y * q.y, 0.0)) * (1.0 - 2.0 * frame.moon.w);
        if q.x > edge {
            var face = STONE7;
            if (ihash(cell.x / 3, cell.y / 3, 5u) % 5u) == 0u {
                face = STONE6;
            }
            c = face * mix(0.75, 1.0, night);
        }
    }
    return c;
}

struct Vertex {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) mat: vec4<u32>,
    @location(4) tint: vec4<u32>,
}

struct Seen {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) mat: vec4<u32>,
    @location(4) @interpolate(flat) tint: vec4<u32>,
}

@vertex
fn vs(v: Vertex) -> Seen {
    var out: Seen;
    out.clip = frame.view_proj * vec4<f32>(v.pos, 1.0);
    out.world = v.pos;
    out.normal = v.normal.xyz;
    out.uv = v.uv;
    out.mat = v.mat;
    out.tint = v.tint;
    return out;
}

// Along a face and up it, in metres, the same on every face of a wall
// and from one wall to the next: where a texel falls depends only on
// where in the world the face is.
fn face_coords(p: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    var t = vec3<f32>(1.0, 0.0, 0.0);
    if abs(n.y) < 0.99 {
        t = normalize(vec3<f32>(n.z, 0.0, -n.x));
    }
    return vec2<f32>(dot(p, t), dot(p, cross(n, t)));
}

// Fog between the eye and `p`, outside only: the colour of the low sky,
// in eight whole steps by distance (fewer for what stands tall), no pattern (the step's edge is a line
// across the ground, as a wall's shade is). Under a roof the air is clear.
fn fog(colour: vec3<f32>, p: vec3<f32>, openness: f32) -> vec3<f32> {
    let to = p - frame.eye.xyz;
    let far = length(to);
    let outside = haze(to / max(far, 1e-4));
    // The fog lies low: what stands tall (a tower, a spire) keeps a third
    // of the fog a roof has, so the skyline shows as flat silhouettes
    // over the last steps of the streets.
    let tall = smoothstep(10.0, 26.0, p.y - frame.eye.y + 1.64);
    let gone = floor((1.0 - exp(-far * 0.0045 * mix(1.0, 0.34, tall))) * 8.0 + 0.5) / 8.0;
    // At the edge of what is there nothing is left to see: houses are
    // there to 384 m, churches to 560 m.
    let edge = smoothstep(mix(300.0, 520.0, tall), mix(370.0, 590.0, tall), far);
    // What stands tall goes to a tone well under the sky's, not to the
    // sky's own, and from 250 to 450 m becomes that tone almost wholly: a
    // far tower is a flat dark shape against the sky to the last.
    let into = outside * mix(1.0, 0.5, tall);
    let shape = smoothstep(250.0, 450.0, far) * tall * 0.85;
    return mix(colour, into, max(max(min(gone, 1.0), shape) * openness, edge));
}

@fragment
fn fs(in: Seen) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let p = in.world;
    let kind = in.mat.x;
    let at = vec2<i32>(in.clip.xy);
    let c = face_coords(p, n);

    var layer = layer_of(kind);
    var glow = vec3<f32>(0.0);
    var tinted = in.tint.x != 255u || in.tint.y != 255u || in.tint.z != 255u;
    if kind == KIND_WINDOW {
        // A window painted on a wall: dark leaded panes; lit from within
        // (those the builder marked) from dusk on.
        tinted = false;
        if in.tint.x > 127u && light.sky_colour.g < 0.3 {
            layer = L_PANES_LIT;
            glow = vec3<f32>(1.1);
        }
    }
    let texel = textureSample(art, nearest, c * (TEXELS / 64.0), layer).rgb;
    var albedo = texel;
    if tinted {
        // The face's own colour (the builder's), with the texture's light
        // and dark: brick stays brick, in that house's red.
        let own = pow(vec3<f32>(in.tint.rgb) / 255.0, vec3<f32>(2.2));
        let shade = dot(texel, vec3<f32>(0.2126, 0.7152, 0.0722)) / mean_of(layer);
        albedo = own * clamp(shade, 0.35, 1.8);
    }
    if kind == KIND_WAX {
        // A candle's own body: pale, and a little lit by its flame.
        glow = vec3<f32>(0.25);
    }
    if kind == KIND_GLOW {
        // A flame's own body.
        return vec4<f32>(GOLD7 * 1.5, 1.0);
    }

    let ambient = probe(p + n * 1.6);
    var lit = ambient.rgb * (0.82 + 0.18 * n.y);
    let facing = floor(max(dot(n, light.key.xyz), 0.0) * 4.0 + 0.5) / 4.0;
    lit += light.key_colour.rgb * sunlight(p + n * 0.07) * facing;
    lit += lamp_light(p, n);
    lit += flash_light(p, n);
    // Light is counted in steps: brighter by a step or not at all.
    let level = max(lit.r, max(lit.g, lit.b));
    lit *= floor(level * STEPS + 0.5) / STEPS / max(level, 1e-4);
    let colour = albedo * lit + texel * glow;
    return vec4<f32>(fog(colour, p, ambient.a), 1.0);
}

// Glass, seen from either side. From inside it is the sky behind it in
// its own colours, blazing where the eye looks through it at the sun or
// the moon; from outside it is dark by day and, at night, glows with
// whatever burns within.
@fragment
fn fs_glass(in: Seen, @builtin(front_facing) outside: bool) -> @location(0) vec4<f32> {
    let p = in.world;
    let c = glass(in.uv, in.mat, in.tint, distance(p, frame.eye.xyz));
    let n = normalize(in.normal);
    let view = normalize(p - frame.eye.xyz);
    var colour: vec3<f32>;
    var openness = 1.0;
    if outside {
        let within = probe(p - n * 3.0).rgb;
        colour = c * (within * 7.0 + light.sky_colour.rgb * 0.1) + air(reflect(view, n)) * 0.04;
    } else {
        let blaze = pow(max(dot(view, light.key.xyz), 0.0), 6.0);
        colour = c * (light.sky_colour.rgb * 1.9 + light.key_colour.rgb * (0.22 + 1.5 * blaze));
        openness = 0.0;
    }
    return vec4<f32>(fog(colour, p, openness), 1.0);
}

struct Whole {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle over the whole picture, at the far plane.
@vertex
fn whole_vs(@builtin(vertex_index) i: u32) -> Whole {
    var out: Whole;
    out.clip = fullscreen(i);
    out.uv = fullscreen_uv(i);
    return out;
}

fn ray(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    return frame.fwd.xyz + frame.right.xyz * (ndc.x * frame.right.w) + frame.up.xyz * (ndc.y * frame.up.w);
}

@fragment
fn sky_fs(in: Whole) -> @location(0) vec4<f32> {
    return vec4<f32>(sky(normalize(ray(in.uv))), 1.0);
}

// A flame as a small picture that turns to the eye: one for each lamp,
// four frames, eight a second. Added to the picture, so its halo is light.
struct Flame {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn flame_vs(@builtin(vertex_index) i: u32, @builtin(instance_index) id: u32) -> Flame {
    var out: Flame;
    let lamp = lamps.lamps[id];
    let q = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u));
    let side = normalize(vec3<f32>(frame.right.x, 0.0, frame.right.z) + vec3<f32>(1e-5, 0.0, 0.0));
    var world = lamp.at.xyz + side * (q.x * 2.0 - 1.0) + vec3<f32>(0.0, q.y * 2.0 - 1.0, 0.0);
    if frame.war.w > 0.5 {
        // A fire: a tall tongue of flame standing on the floor.
        let size = 1.0 + f32(id % 3u) * 0.4;
        world = lamp.at.xyz + side * (q.x * 2.0 - 1.0) * 1.0 * size + vec3<f32>(0.0, q.y * 3.2 * size - 1.4, 0.0);
    }
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    if lamp.at.w <= 0.0 {
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    }
    let shown = (u32(frame.eye.w * 8.0) + id * 3u) % 4u;
    let cell = vec2<f32>(f32(shown & 1u), f32(shown >> 1u));
    out.uv = (cell + q) * 0.5;
    if frame.war.w > 0.5 {
        out.uv = vec2<f32>(q.x + f32(id % 97u) * 3.0, q.y);
    }
    return out;
}

@fragment
fn flame_fs(in: Flame) -> @location(0) vec4<f32> {
    if frame.war.w > 0.5 {
        // A fire's flames in square pixels: licking up, ragged, yellow at the root.
        let x = fract(in.uv.x) * 2.0 - 1.0;
        let y = in.uv.y;
        let seed = floor(in.uv.x);
        let t = frame.eye.w;
        let px = floor(vec2<f32>(x, y) * vec2<f32>(6.0, 12.0));
        let n = vnoise(vec3<f32>(px.x * 0.7 + seed, px.y * 0.5 + t * 6.0, seed + t)) ;
        let width = (1.0 - y) * (0.7 + 0.5 * n);
        let h = 1.0 - y;
        if abs(x) > width || h < 0.0 || n < 0.25 + y * 0.6 {
            return vec4<f32>(0.0);
        }
        let heat = clamp(h * 1.3 - abs(x) * 0.6 + (n - 0.5) * 0.4, 0.0, 1.0);
        let c = mix(vec3<f32>(0.7, 0.08, 0.01), mix(vec3<f32>(1.0, 0.42, 0.05), vec3<f32>(1.0, 0.85, 0.4), smoothstep(0.6, 0.95, heat)), smoothstep(0.2, 0.6, heat));
        return vec4<f32>(c * 0.55, 1.0);
    }
    let texel = textureSampleLevel(art, nearest, in.uv, L_FLAMES, 0.0);
    let halo = f32(texel.g < 0.3);
    return vec4<f32>(texel.rgb * texel.a * mix(1.5, 0.45, halo), 1.0);
}

@group(2) @binding(0) var depth_map: texture_depth_2d;

// The key light's shafts in the air under a roof: along each pixel's
// line of sight, how much lit air there is and what colour the glass made
// the light. Quiet: a shaft has three strengths and no more, with hard
// edges and no pattern, and at its strongest it adds less
// light than one step of a wall's shade, so stone and glass read through it.
@fragment
fn beams_fs(in: Whole) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.clip.xy);
    let depth = textureLoad(depth_map, clamp(at, vec2<i32>(0), vec2<i32>(frame.size.xy) - 1), 0);
    let dir = ray(in.uv);
    let far = min(frame.fwd.w / max(depth, 1e-6), 120.0);
    let steps = 28.0;
    var sum = vec3<f32>(0.0);
    for (var i = 0.0; i < steps; i += 1.0) {
        let p = frame.eye.xyz + dir * ((i + 0.5) / steps * far);
        // (The glass's colours half washed together, or a shaft is confetti.)
        let s = sunlight(p);
        sum += mix(s, vec3<f32>(dot(s, vec3<f32>(0.34))), 0.5) * (1.0 - probe(p).a);
    }
    let toward = max(dot(normalize(dir), light.key.xyz), 0.0);
    let phase = 0.5 + 1.6 * pow(toward, 4.0);
    let thick = far * length(dir) / steps * 0.011;
    let shaft = sum * light.key_colour.rgb * (thick * phase);
    let level = max(shaft.r, max(shaft.g, shaft.b));
    let strength = floor(min(level / 0.2, 1.0) * 3.0 + 0.5) / 3.0 * 0.06;
    let beam = shaft * (strength / max(level, 1e-4));
    if frame.war.x <= 0.0 {
        return vec4<f32>(beam, 0.0);
    }
    // Smoke along the line of sight: lit by the moon or the low sun (with
    // its shadows), by the fires' glow from under it, by a flash.
    let reach = min(frame.fwd.w / max(depth, 1e-6), 700.0);
    let n = 40.0;
    let len = length(dir);
    let unit = dir / len;
    var through = 1.0;
    var smoke = vec3<f32>(0.0);
    let jitter = hash3(vec3<f32>(f32(at.x), f32(at.y), floor(frame.eye.w * 24.0)));
    for (var i = 0.0; i < n; i += 1.0) {
        // Denser steps near the eye.
        let a = (i + jitter) / n;
        let b = (i + 1.0 + jitter) / n;
        let d0 = reach * a * a;
        let d1 = reach * b * b;
        let p = frame.eye.xyz + unit * d0;
        let rho = smoke_at(p);
        if rho > 0.0 {
            let off = length((p - frame.fire.xyz).xz) / frame.fire.w;
            let above = max(p.y - frame.fire.y, 0.0);
            let glow = vec3<f32>(1.0, 0.34, 0.07) * frame.war.y * exp(-off * off * 0.7) * exp(-above / 70.0) * 1.4;
            let key = light.key_colour.rgb * sunlight(p) * 0.9;
            let c = glow + key + light.sky_colour.rgb * 0.8 + flash_light(p, -unit) * 1.5;
            let k = 1.0 - exp(-rho * (d1 - d0) * 0.06);
            smoke += through * k * c * mix(vec3<f32>(0.2, 0.18, 0.17), vec3<f32>(0.32, 0.3, 0.3), step(1.5, frame.war.w));
            through *= 1.0 - k;
            if through < 0.02 {
                break;
            }
        }
    }
    return vec4<f32>(beam * through + smoke, 1.0 - through);
}
