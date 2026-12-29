// What every art direction draws with. A look's own shader adds:
//   fn ground(c: Tile, g: vec2<f32>) -> vec3<f32>          one pixel of the map
//   fn figure(q: Figure, g: vec2<f32>) -> vec4<f32>        a creature, a mote, the dragon, a number
//   fn panel(px: vec2<f32>) -> vec3<f32>                   the panel's paper
//   fn finish(px: vec2<f32>) -> vec3<f32>                  the finished picture
// `g` is a glyph's (coverage 0..1, distance from its edge in pixels, positive
// inside). Colours are linear RGB.

struct Frame {
    size: vec4<f32>,   // width, height, tile, seconds
    view: vec4<f32>,   // the map's top left in the world (pixels), map width, map height
    sky: vec4<f32>,    // night 0..1, rain 0..1, columns, rows
    me: vec4<f32>,     // where I am (world pixels), dragon's head (world pixels; x < -9000: none)
    day: vec4<f32>,    // daylight, seed
    lamp: vec4<f32>,   // lamplight, 1 while a blow shakes the picture
};

struct Cell {
    uv: u32, shape: u32, kind: u32, fg: u32, bg: u32, lamp: u32, rnd: u32, off: u32,
};

struct Quad {
    rect: vec4<f32>,
    uv: u32, size: u32, color: u32, back: u32,
    kind: u32, param: f32, turn: f32, seed: f32,
};

@group(0) @binding(0) var<uniform> u: Frame;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read> quads: array<Quad>;
@group(0) @binding(3) var atlas: texture_2d<f32>;
@group(0) @binding(4) var smooth_s: sampler;
@group(0) @binding(5) var scene: texture_2d<f32>;
@group(0) @binding(6) var soft: texture_2d<f32>;
@group(0) @binding(7) var wide: texture_2d<f32>;

const GRASS = 0u; const SAND = 1u; const SHALLOW = 2u; const WATER = 3u; const ROAD = 4u;
const SOIL = 5u; const PADDY = 6u; const FLOOR = 7u; const ROCK = 8u; const MOUNTAIN = 9u;
const SNOW = 10u; const BRIDGE = 11u; const MOSS = 12u; const WALL = 13u; const ROOF = 14u;

const TEXT = 0u; const ACTOR = 1u; const PAPER = 2u; const MOTE = 3u; const DRAGON = 4u;
const POP = 5u; const RAIN = 6u; const GLOW = 7u;

// A tile, and the pixel of it being drawn.
struct Tile {
    kind: u32,        // GRASS ... ROOF
    thing: u32,       // 0 for none, else 1 + the thing
    edges: u32,       // another kind of ground to the 1 north, 2 east, 4 south, 8 west
    blood: f32,
    fg: vec3<f32>,
    bg: vec3<f32>,
    lamp: f32,        // lamplight here 0..1, smooth across tiles, my own light in it
    rnd: f32,         // its own number 0..1
    p: vec2<f32>,     // in the tile, 0..1
    w: vec2<f32>,     // in the world, pixels
    n: vec2<f32>,     // which way the character's edge distance grows
};

struct Figure {
    kind: u32,
    color: vec4<f32>,
    back: vec4<f32>,
    param: f32,       // hurt (ACTOR), age 0..1 (MOTE, POP), place along the body (DRAGON)
    seed: f32,
    px: vec2<f32>,    // on the screen
    p: vec2<f32>,     // in the figure, 0..1
    lamp: f32,
    n: vec2<f32>,
};

fn rgba(c: u32) -> vec4<f32> {
    let v = unpack4x8unorm(c);
    return vec4<f32>(srgb_decode(v.rgb), v.a);
}

fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }

fn fbm(p: vec2<f32>) -> f32 {
    return value_noise(p) * 0.5 + value_noise(p * 2.03 + 17.1) * 0.27
        + value_noise(p * 4.1 + 5.3) * 0.15 + value_noise(p * 8.3 + 9.7) * 0.08;
}

fn night() -> f32 { return u.sky.x; }
fn rain() -> f32 { return u.sky.y; }
fn now() -> f32 { return u.size.w; }
fn is_water(k: u32) -> bool { return k == WATER || k == SHALLOW; }

fn flicker(at: vec2<f32>) -> f32 {
    return 0.92 + 0.08 * sin(now() * 7.0 + at.x * 0.013) * sin(now() * 11.3 + at.y * 0.017);
}

fn lamp_of(cell: vec2<i32>) -> f32 {
    let c = clamp(cell, vec2<i32>(0), vec2<i32>(u.sky.zw) - 1);
    return f32(cells[c.y * i32(u.sky.z) + c.x].lamp) / 255.0;
}

// Lamplight at a point of the world: the lamps', mine at night, the dragon's.
fn lamp_at(w: vec2<f32>) -> f32 {
    let q = w / u.size.z - 0.5;
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    let lamps = mix(mix(lamp_of(i), lamp_of(i + vec2<i32>(1, 0)), f.x),
        mix(lamp_of(i + vec2<i32>(0, 1)), lamp_of(i + vec2<i32>(1, 1)), f.x), f.y);
    let mine = 0.55 * night() * smoothstep(5.0, 0.0, distance(w, u.me.xy) / u.size.z);
    let dragon = 0.8 * smoothstep(8.0, 0.0, distance(w, u.me.zw) / u.size.z);
    return clamp((1.0 - (1.0 - lamps) * (1.0 - mine) * (1.0 - dragon)) * flicker(w), 0.0, 1.0);
}

// Daylight and lamplight on something lit `lamp`.
fn lit(lamp: f32) -> vec3<f32> {
    return u.day.rgb + u.lamp.rgb * lamp * (0.15 + 0.85 * night());
}

// 0 in the tile, 1 at an edge with another kind of ground, over `reach` of a tile.
fn edge(c: Tile, reach: f32) -> f32 {
    var e = 0.0;
    if ((c.edges & 1u) != 0u) { e = max(e, 1.0 - c.p.y / reach); }
    if ((c.edges & 2u) != 0u) { e = max(e, 1.0 - (1.0 - c.p.x) / reach); }
    if ((c.edges & 4u) != 0u) { e = max(e, 1.0 - (1.0 - c.p.y) / reach); }
    if ((c.edges & 8u) != 0u) { e = max(e, 1.0 - c.p.x / reach); }
    return clamp(e, 0.0, 1.0);
}

fn ink_at(uv: vec2<f32>) -> vec2<f32> {
    let t = textureSampleLevel(atlas, smooth_s, uv / 2048.0, 0.0).rg;
    return vec2<f32>(t.r, (t.g - 0.5) * 16.0);
}

// Which way the distance to the ink's edge grows.
fn slope(uv: vec2<f32>, d: f32) -> vec2<f32> {
    return vec2<f32>(ink_at(uv + vec2<f32>(1.0, 0.0)).y - d, ink_at(uv + vec2<f32>(0.0, 1.0)).y - d);
}

fn scene_at(px: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(scene, smooth_s, px / u.size.xy, 0.0).rgb;
}
fn soft_at(px: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(soft, smooth_s, px / u.size.xy, 0.0).rgb;
}
fn wide_at(px: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(wide, smooth_s, px / u.size.xy, 0.0).rgb;
}
fn on_map(px: vec2<f32>) -> bool { return px.x < u.view.z; }

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

@fragment fn fs_ground(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    if (at.x >= u.view.z) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let w = at.xy + u.view.xy;
    let cell = vec2<i32>(floor(w / u.size.z));
    if (any(cell < vec2<i32>(0)) || any(cell >= vec2<i32>(u.sky.zw))) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let raw = cells[cell.y * i32(u.sky.z) + cell.x];
    var c: Tile;
    c.kind = raw.kind & 255u;
    c.thing = (raw.kind >> 8u) & 255u;
    c.edges = (raw.kind >> 16u) & 255u;
    c.blood = f32((raw.kind >> 24u) & 1u);
    c.fg = rgba(raw.fg).rgb;
    c.bg = rgba(raw.bg).rgb;
    c.rnd = f32(raw.rnd & 65535u) / 65535.0;
    c.w = w;
    c.p = fract(w / u.size.z);
    c.lamp = lamp_at(w);
    // The glyph's tile, set in the middle of the map's.
    let shape = vec2<f32>(f32(raw.shape & 65535u), f32(raw.shape >> 16u));
    let q = c.p * u.size.z - (vec2<f32>(u.size.z) - shape) * 0.5;
    var g = vec2<f32>(0.0, -8.0);
    if (shape.x > 0.0 && all(q > vec2<f32>(0.5)) && all(q < shape - 0.5)) {
        let uv = vec2<f32>(f32(raw.uv & 65535u), f32(raw.uv >> 16u)) + q;
        g = ink_at(uv);
        c.n = slope(uv, g.y);
    }
    return vec4<f32>(max(ground(c, g), vec3<f32>(0.0)), 1.0);
}

struct Out {
    @builtin(position) at: vec4<f32>,
    @location(0) p: vec2<f32>,
    @location(1) @interpolate(flat) i: u32,
};

@vertex fn vs_quad(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Out {
    let q = quads[i];
    let p = vec2<f32>(f32(v & 1u), f32((v >> 1u) & 1u));
    let middle = q.rect.zw * 0.5;
    let d = (p * 2.0 - 1.0) * middle;
    let s = sin(q.turn);
    let c = cos(q.turn);
    let px = q.rect.xy + middle + vec2<f32>(d.x * c - d.y * s, d.x * s + d.y * c);
    var out: Out;
    out.at = vec4<f32>(px.x / u.size.x * 2.0 - 1.0, 1.0 - px.y / u.size.y * 2.0, 0.0, 1.0);
    out.p = p;
    out.i = i;
    return out;
}

// Premultiplied.
fn over(c: vec3<f32>, a: f32) -> vec4<f32> { return vec4<f32>(c * a, a); }

@fragment fn fs_quad(in: Out) -> @location(0) vec4<f32> {
    let q = quads[in.i];
    if (q.kind == PAPER) { return over(panel(in.at.xy), 1.0); }
    let size = vec2<f32>(f32(q.size & 65535u), f32(q.size >> 16u));
    var g = vec2<f32>(0.0, -8.0);
    var n = vec2<f32>(0.0);
    if (size.x > 0.0) {
        let uv = clamp(in.p * size, vec2<f32>(0.5), size - 0.5)
            + vec2<f32>(f32(q.uv & 65535u), f32(q.uv >> 16u));
        g = ink_at(uv);
        if (q.kind != TEXT) { n = slope(uv, g.y); }
    }
    let color = rgba(q.color);
    if (q.kind == TEXT) { return over(color.rgb, color.a * g.x); }
    var f: Figure;
    f.kind = q.kind;
    f.color = color;
    f.back = rgba(q.back);
    f.param = q.param;
    f.seed = q.seed;
    f.px = in.at.xy;
    f.p = in.p;
    f.lamp = lamp_at(in.at.xy + u.view.xy);
    f.n = n;
    return figure(f, g);
}

// A character in `light`, cut out of the ground by its own dark (or light)
// halo `reach` pixels wide; what is hurt flashes `wound`.
fn creature(q: Figure, g: vec2<f32>, light: vec3<f32>, reach: f32, wound: vec3<f32>) -> vec4<f32> {
    let halo = smoothstep(-reach, -reach * 0.35, g.y) * 0.92;
    let hurt = select(0.0, q.param, q.kind == ACTOR);
    let body = mix(q.color.rgb * light, wound, hurt);
    return over(mix(q.back.rgb * light, body, g.x), max(halo, g.x) * q.color.a);
}

struct Seen { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs_post(@builtin(vertex_index) i: u32) -> Seen {
    var out: Seen;
    out.at = fullscreen(i);
    out.uv = fullscreen_uv(i);
    return out;
}

@fragment fn fs_finish(in: Seen) -> @location(0) vec4<f32> {
    let px = in.uv * u.size.xy;
    return vec4<f32>(clamp(finish(px), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// The blurs read `scene`, whatever is bound there.
fn blur(uv: vec2<f32>, step: vec2<f32>) -> vec4<f32> {
    var sum = vec3<f32>(0.0);
    var all_w = 0.0;
    for (var i = -6; i <= 6; i++) {
        let w = exp(-f32(i * i) / 14.0);
        sum += w * min(textureSampleLevel(scene, smooth_s, uv + step * f32(i), 0.0).rgb, vec3<f32>(24.0));
        all_w += w;
    }
    return vec4<f32>(sum / all_w, 1.0);
}
@fragment fn fs_across(in: Seen) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(1.0 / f32(textureDimensions(scene).x), 0.0));
}
@fragment fn fs_down(in: Seen) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(0.0, 1.0 / f32(textureDimensions(scene).y)));
}
