// The scene, drawn small (LOOK.md): every face from its pixel-art
// texture at 16 texels a metre, anchored to the world; lit in steps by
// the key light, the probes and the flames (light.wgsl); hazed in
// whole steps far off; under a sky painted in its own pixels. What leaves here is still
// light; post.wgsl presses it to the palette.

// The far hills in one direction, as tangents of their height: the near
// ridge's (from short of where the far land ends to 4.8 km), the middle
// one's (to 9 km) and the far one's (to 14 km); and of where the snow
// begins on each of the three (over its ridge where it has none). A
// range that is not there has `NO_RIDGE`
// for its tangent, far under any real one: a ridge under the eye has a
// tangent under 0, and under -1 seen steeply from a great height.
struct Ridges {
    top: vec4<f32>,
    snow: vec4<f32>,
}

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
    // The far hills in each of 128 directions from +x towards +z.
    skyline: array<Ridges, 128>,
    // Optional fire/smoke/flash overlay (all zero when inactive):
    // smoke, fire glow, flash power, mode (0 none, 1 night fire, 2 shelled dawn);
    // fire centre and spread; flash centre and reach.
    war: vec4<f32>,
    fire: vec4<f32>,
    flash: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var art: texture_2d_array<f32>;
@group(0) @binding(2) var nearest: sampler;

const KIND_GLOW: u32 = 5u;
const KIND_WATER: u32 = 14u;
const KIND_WINDOW: u32 = 16u;
const KIND_WAX: u32 = 19u;
// One of the sky's own pixels, radians (about a pixel of the picture, looking level).
const SKY_PIXEL: f32 = 0.0045;
// What the haze keeps of the mist's colour looking down on the country
// (a pale sage), and what the haze over the land's own ground keeps.
const SAGE: vec3<f32> = vec3<f32>(0.86, 0.95, 0.74);
const LAND_HAZE: vec3<f32> = vec3<f32>(0.42, 0.48, 0.4);
const KIND_GRASS: u32 = 8u;
const KIND_LEAF: u32 = 15u;

// How low the sun is: 0 high, 1 at the skyline (0 at night).
fn sun_low() -> f32 {
    return (1.0 - smoothstep(0.0, 0.42, frame.sun.y)) * (1.0 - frame.sun.w);
}

// The way `v` points across the ground, a metre long (+x where it points
// straight up or down, or nowhere).
fn level(v: vec3<f32>) -> vec3<f32> {
    let across = length(v.xz);
    return select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(v.x, 0.0, v.z) / max(across, 1e-5), across > 1e-5);
}

// How far `dir` looks toward the sun, across the ground: 0 away, 1 at it.
fn sunward(dir: vec3<f32>) -> f32 {
    let t = clamp(dot(level(dir), level(frame.sun.xyz)) * 0.5 + 0.5, 0.0, 1.0);
    return t * t;
}

// The air at the skyline along `dir`, where the sky ends and what is far
// is lost: by day a pale silver mist with a little of the sky's blue in
// it (never the sky's own strong blue); at dusk gold and rose toward the
// sun and a cool lavender stone away from it; at night ink and slate.
fn mist(dir: vec3<f32>) -> vec3<f32> {
    let toward = sunward(dir);
    let day = mix(mix(STONE7, LIME7, 0.3), BLUE7, 0.16);
    let dusk = mix(mix(STONE5, ROSE4, 0.35), mix(ROSE6, GOLD6, toward), toward);
    let dark = mix(STONE1, BLUE1, 0.4) * 0.6;
    return mix(mix(day, dusk, sun_low()), dark, frame.sun.w);
}

// The sky's colour along `dir` without what is painted on it: by day a
// strong blue overhead, paler down the sky and a pale mist at the
// skyline; at dusk gold and rose toward the sun and violet away from it;
// at night ink.
fn air(dir: vec3<f32>) -> vec3<f32> {
    let low = clamp(1.0 - dir.y, 0.0, 1.0);
    let h = low * low * low;
    let night = frame.sun.w;
    let toward = sunward(dir);
    let low_air = mist(dir);
    let day = mix(mix(BLUE4, BLUE6, smoothstep(0.0, 0.7, h)), low_air, smoothstep(0.78, 1.0, h));
    let glow = mix(mix(ROSE4, ROSE6, h), mix(ROSE5, GOLD6, h), toward);
    let dusk = mix(mix(mix(BLUE2, ROSE3, toward * 0.6), glow, h), low_air, smoothstep(0.8, 1.0, h));
    let dark = mix(STONE0 * 0.6, low_air, h);
    return war_air(dir, mix(mix(day, dusk, sun_low()), dark, night));
}

// How much a direction looks toward the fires, 0..1.
fn toward_fire(dir: vec3<f32>) -> f32 {
    let f = level(frame.fire.xyz - frame.eye.xyz);
    let d = level(dir);
    return dot(f, d) * 0.5 + 0.5;
}

// The sky over a fire or smoke overlay: a city burning lights its own sky red
// from below; a shelled height at dawn is under a sky of smoke, rose low down.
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

// A transient flash on a face at `p` looking along `n`.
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

// The haze that takes what is far: the mist at the skyline looking
// level, a little warmer and greener (a pale sage) looking down over the
// country from a height, so what lies below the eye is lost in land, not
// in sky. It turns to sage in four whole steps down the first 0.06 of
// the way down, each a flat band: never a slope of colour.
fn haze(dir: vec3<f32>) -> vec3<f32> {
    let down = floor(clamp(-dir.y / 0.06, 0.0, 1.0) * 4.0 + 0.5) / 4.0;
    return mist(dir) * mix(vec3<f32>(1.0), SAGE, down);
}

// The haze over the land's own ground: the mist's colour at half its
// light and a little green, a mid sage, so a far meadow pales as a
// meadow and a far wood as a wood, on their own ramps, and neither
// whitens nor greys.
fn land_haze(dir: vec3<f32>) -> vec3<f32> {
    return mist(dir) * LAND_HAZE;
}

// What stands low on the land goes, at the end of where it is built,
// into the tone of the ground behind it as the far land paints it under
// the light there is: a wood's green for what grows (`grows`), a yard's
// pale earth for what is built.
fn ground_tone(grows: bool) -> vec3<f32> {
    let lit = light.sky_colour.rgb + light.key_colour.rgb * max(light.key.y, 0.0);
    var tone = vec3<f32>(0.6, 0.53, 0.4);
    if grows {
        tone = vec3<f32>(0.055, 0.14, 0.05);
    }
    return tone * lit;
}

// One of the three ranges painted beyond the far land (0 the nearest),
// seen along `dir`: one flat tone, the mist's own colour with less of
// its light: the nearest a dim green of wooded country (the tone the far
// land ends in), a slate behind it, and the farthest pale.
fn range_tone(dir: vec3<f32>, which: u32) -> vec3<f32> {
    var tone = vec3<f32>(0.16, 0.36, 0.14);
    if which == 1u {
        tone = vec3<f32>(0.46, 0.5, 0.54);
    } else if which == 2u {
        tone = vec3<f32>(0.66, 0.69, 0.75);
    }
    return mist(dir) * tone;
}

// The clouds' own hash of a lattice point, 0..1: the prelude's `hash2`
// shifted, so the sky keeps the clouds it was painted with.
fn cloud_hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030) + vec2<f32>(0.37, 0.71));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

// One of the sky's own pixels: which (around, up), the angles of its
// middle, and the way to its middle.
struct Painted {
    cell: vec2<i32>,
    mid: vec2<f32>,
    d: vec3<f32>,
}

// The sky's pixel `dir` looks at.
fn painted(dir: vec3<f32>) -> Painted {
    var at: Painted;
    let turn = atan2(dir.z, dir.x);
    let rise = asin(clamp(dir.y, -1.0, 1.0));
    at.cell = vec2<i32>(floor(vec2<f32>(turn, rise) / SKY_PIXEL));
    at.mid = (vec2<f32>(at.cell) + 0.5) * SKY_PIXEL;
    at.d = vec3<f32>(cos(at.mid.x) * cos(at.mid.y), sin(at.mid.y), sin(at.mid.x) * cos(at.mid.y));
    return at;
}

// What is painted behind everything that is built, in the sky's pixel
// `at`: a far range or its snow, the haze under them all, or the air;
// and in `a`, 1 where it is the open air (what is on the sky, sun, moon,
// clouds and stars, is painted over that only) and 0 where it is land.
fn behind(at: Painted) -> vec4<f32> {
    let night = frame.sun.w;
    let mid = at.mid;
    let d = at.d;
    // The hills far off (beyond the far land that is drawn), three
    // ranges one behind another, each a flat tone of stone behind the
    // mist: the farthest the palest and the most veiled, the nearest a
    // slate. Each range wears its snow from its own snow line up. They
    // are there under the eye's own height too: from a tower or a
    // hillside the low country beyond the far land is its ranges still,
    // each filling the picture from its crest down (only crests are
    // kept: a range has no lower edge of its own).
    // (A ridge runs straight from each direction's height to the next's,
    // and its snow line with it: no range is given another's snow where
    // the one before the other changes between two directions. A range
    // that is not there in either direction is not there between them.)
    let around = fract(mid.x / 6.2831853) * 128.0;
    let k = u32(floor(around)) % 128u;
    let here = frame.skyline[k];
    let next = frame.skyline[(k + 1u) % 128u];
    let none = min(here.top, next.top) < vec4<f32>(NO_RIDGE * 0.1);
    let hills = select(mix(here.top, next.top, fract(around)), vec4<f32>(NO_RIDGE), none);
    let caps = mix(here.snow, next.snow, fract(around));
    let tangent = d.y / max(length(d.xz), 1e-4);
    if tangent < max(hills.x, max(hills.y, hills.z)) {
        // The range seen here: the nearest that stands this high.
        var cap = caps.z;
        var which = 2u;
        if tangent < hills.x {
            cap = caps.x;
            which = 0u;
        } else if tangent < hills.y {
            cap = caps.y;
            which = 1u;
        }
        if tangent < cap {
            return vec4<f32>(range_tone(d, which), 0.0);
        }
        // Snow: pale by day, gold under a low sun, dim at night; a step
        // under that (rose at dusk) on a range seen against the sun,
        // whose faces this way are in shade; a little of the mist over
        // it the farther its range.
        let sunlit = step(0.0, -dot(level(d), level(frame.sun.xyz)));
        let lit = mix(mix(STONE6, STONE7, sunlit) * 1.12, mix(ROSE6, GOLD6, sunlit), sun_low());
        let snow = mix(lit, mix(STONE3, BLUE3, 0.5), night);
        return vec4<f32>(mix(snow, haze(d), 0.12 + 0.1 * f32(which)), 0.0);
    }
    if d.y < 0.0 {
        // Under the skyline and over every range: the land beyond them
        // all, lost in the haze.
        return vec4<f32>(haze(d), 0.0);
    }
    return vec4<f32>(air(d), 1.0);
}

// The screen-pixel ray direction shared by the sky pass and every fragment's
// backdrop fade, derived identically from `@builtin(position)` so sky pixels
// round the exact same way across both passes.
fn screen_ray(clip: vec2<f32>) -> vec3<f32> {
    return normalize(ray(clip * frame.size.zw));
}

// The sky as painted: its pixels are its own, so what is on it (sun,
// moon, clouds, stars) is made of squares that turn with the head.
fn sky(dir: vec3<f32>) -> vec3<f32> {
    let night = frame.sun.w;
    let at = painted(dir);
    let cell = at.cell;
    let mid = at.mid;
    let d = at.d;
    let back = behind(at);
    if back.a < 0.5 {
        return back.rgb;
    }
    var c = back.rgb;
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
        let low = sun_low();
        let top = mix(mix(STONE7 * 1.15, ROSE6, low), STONE2, night);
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

// The air between the eye and `p`: haze (`haze`), in whole steps by
// distance with no pattern (a step's edge is a line across the ground,
// as a wall's shade is), and none of it near: a square, a street, a
// castle's ward and the country round them are clear.
//
// The land's own ground (`land`: not what stands on it) is seen all the
// way across the far land, below the eye as above it: its haze is a
// ramp from 450 m to 1900 m counted in whole eighths, none to about
// 690 m, then an eighth of it gone into the haze, two from about 1175 m
// and three from about 1660 m, so meadow, wood, field, water, crag and
// snow keep their colours for two kilometres. Over the last of the far
// land (`END_FROM` and `END_OVER` on: `RING` less 360 m to `RING` less
// 80 m, all of it by 100 m short of `RING`) it goes by eighths to what
// is painted behind it along the same line of sight (`backdrop`: that
// range, its snow, the haze or the air), so the land that is built ends
// in what is painted with no line between, looking down from a tower as
// looking up at a snowy ridge. (The nearest painted range is the land
// from short of `END_FROM` on: a mountain the far land ends on goes
// into its own painted crest, not into the sky.)
//
// What stands on the land is there only as far as its cell is
// (`world.rs`: a cell is kept while any of it or of its lots is within
// `TALL_GONE` of anywhere the eye can be in the walker's cell), and
// goes by eighths into what is behind it over the last of that
// (`STAND_CLEAR` to `STAND_GONE`; `TALL_CLEAR` to `TALL_GONE` for a
// tower or a spire, 10 to 26 m over the eye and more): the haze where it
// stands over the eye, against the sky, the ground's own tone
// (`ground_tone`) where it lies under the eye, against the land: one or
// the other, with a hard line between at 2 m over the eye.
// Returns `vec4(rgb, 1.0)` for drawn pixels, or `vec4(0.0)` when a pixel has
// finished its last fade step so the caller discards it without writing depth
// or colour, revealing the exact underlying terrain or sky pass with zero
// silhouette or edge jump.
fn fog(colour: vec3<f32>, p: vec3<f32>, clip: vec2<f32>, land: bool, grows: bool) -> vec4<f32> {
    let to = p - frame.eye.xyz;
    let far = length(to);
    let dir = to / max(far, 1e-4);
    if land {
        let aerial = floor(clamp((far - 450.0) / 1450.0, 0.0, 1.0) * 3.0 + 0.5) / 8.0;
        let end = floor(clamp((far - END_FROM) / END_OVER, 0.0, 1.0) * 8.0 + 0.5) / 8.0;
        if end >= 1.0 {
            return vec4<f32>(0.0);
        }
        var out = colour;
        if aerial > 0.0 {
            out = mix(out, land_haze(dir), aerial);
        }
        if end > 0.0 {
            out = mix(out, sky(screen_ray(clip)), end);
        }
        return vec4<f32>(out, 1.0);
    }
    let tall = smoothstep(10.0, 26.0, p.y - frame.eye.y + 1.64);
    let first = mix(STAND_CLEAR, TALL_CLEAR, tall);
    let gone = mix(STAND_GONE, TALL_GONE, tall);
    let lost = floor(clamp((far - first) / (gone - first), 0.0, 1.0) * 8.0 + 0.5) / 8.0;
    if lost <= 0.0 {
        return vec4<f32>(colour, 1.0);
    }
    if lost >= 1.0 {
        return vec4<f32>(0.0);
    }
    var into = ground_tone(grows);
    if p.y - frame.eye.y >= 2.0 {
        into = sky(screen_ray(clip));
    }
    return vec4<f32>(mix(colour, into, lost), 1.0);
}

@fragment
fn fs(in: Seen) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let p = in.world;
    let kind = in.mat.x;
    let at = vec2<i32>(in.clip.xy);
    var c = face_coords(p, n);
    if kind == KIND_WATER {
        // Water moves: its ripple lines slide along it a whole texel at a
        // time (three in two seconds), by turns one way and the other in
        // bands of eight rows of texels, so they pass each other. Texels
        // stay whole and where they are between steps: nothing blurs, and
        // at time 0 the water is as it was painted.
        let band = floor(c.y * TEXELS / 8.0);
        let way = 1.0 - 2.0 * (band - 2.0 * floor(band * 0.5));
        c.x += way * floor(frame.eye.w * 1.5) / TEXELS;
    }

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
        // A flame's own body: it swells and sinks a little (6 % either
        // way, a smooth wave of the time alone; none at time 0), and is
        // pressed to the palette like everything else.
        return vec4<f32>(GOLD7 * 1.5 * (1.0 + 0.06 * sin(frame.eye.w * 2.6)), 1.0);
    }

    let ambient = probe(p + n * 1.6);
    // The sky lights what faces up most; what faces sideways or down
    // gets, where it is open, the light the ground gives back, warm.
    let up = max(n.y, 0.0);
    var lit = ambient.rgb * (HEMI_LOW + (1.0 - HEMI_LOW) * up);
    let ground = light.key_colour.rgb * max(light.key.y, 0.0) + light.sky_colour.rgb;
    lit += ground * STONE_BACK * (GROUND_BACK * (1.0 - up) * ambient.a);
    let facing = floor(max(dot(n, light.key.xyz), 0.0) * FACINGS + 0.5) / FACINGS;
    lit += light.key_colour.rgb * sunlight(p + n * 0.07) * facing;
    lit += lamp_light(p, n);
    lit += flash_light(p, n);
    // Light is counted in steps: brighter by a step or not at all.
    let level = max(lit.r, max(lit.g, lit.b));
    lit *= floor(level * STEPS + 0.5) / STEPS / max(level, 1e-4);
    let colour = albedo * lit + texel * glow;
    let out = fog(colour, p, in.clip.xy, in.mat.y == 1u, kind == KIND_LEAF || kind == KIND_GRASS);
    if out.a < 0.5 {
        discard;
    }
    return out;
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
    if outside {
        let within = probe(p - n * 3.0).rgb;
        colour = c * (within * 7.0 + light.sky_colour.rgb * 0.1) + air(reflect(view, n)) * 0.04;
    } else {
        let blaze = pow(max(dot(view, light.key.xyz), 0.0), 6.0);
        colour = c * (light.sky_colour.rgb * 1.9 + light.key_colour.rgb * (0.22 + 1.5 * blaze));
    }
    let out = fog(colour, p, in.clip.xy, false, false);
    if out.a < 0.5 {
        discard;
    }
    return out;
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
    return vec4<f32>(sky(screen_ray(in.clip.xy)), 1.0);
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
    let side = level(frame.right.xyz);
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
        let n = vnoise(vec3<f32>(px.x * 0.7 + seed, px.y * 0.5 + t * 6.0, seed + t));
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

@group(2) @binding(0) var depth_map: texture_2d<f32>;

// The key light's shafts in the air under a roof: along each pixel's
// line of sight, how much lit air there is and what colour the glass made
// the light. Quiet: a shaft has three strengths and no more, with hard
// edges and no pattern, and at its strongest it adds less
// light than one step of a wall's shade, so stone and glass read through it.
@fragment
fn beams_fs(in: Whole) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.clip.xy);
    let depth = textureLoad(depth_map, clamp(at, vec2<i32>(0), vec2<i32>(frame.size.xy) - 1), 0).r;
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
