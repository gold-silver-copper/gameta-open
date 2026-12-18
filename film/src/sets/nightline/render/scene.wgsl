// The night city in one pass (see LOOK.md): ground (wet asphalt, lane
// paint, kerbs, paving), buildings (each mass drawn by its skin), the
// river's water, plain lit things, things that glow, and lamps seen from
// afar. Three nights: the city's own neon (mode 0), the Blitz (mode 1:
// blacked out, whole blocks burning, searchlights, flak, barrage balloons,
// smoke) and VE night (mode 2: every light on, searchlights in a V,
// fireworks). Colours leave here as light, unbounded; post.wgsl makes the
// picture.

// A light: where (w: how far it reaches), its colour (w: how high it burns).
struct Light {
    at: vec4<f32>,
    colour: vec4<f32>,
}
struct Frame {
    view_proj: mat4x4<f32>,
    // xyz, time
    eye: vec4<f32>,
    // The camera's axes; w of right and up are the tangents of half the view.
    right: vec4<f32>,
    up: vec4<f32>,
    fwd: vec4<f32>,
    // rgb, density
    fog: vec4<f32>,
    // unused, lamp strength, sky light, mode
    tone: vec4<f32>,
    // How many of `lamps` are set; the searchlights' anchor.
    counts: vec4<f32>,
    // The fires.
    lamps: array<Light, 24>,
}
@group(0) @binding(0) var<uniform> frame: Frame;

struct In {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) light: vec3<f32>,
    @location(3) a: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) c: vec4<f32>,
    @location(6) m0: vec4<f32>,
    @location(7) m1: vec4<f32>,
    @location(8) m2: vec4<f32>,
    @location(9) paint: vec4<f32>,
    @location(10) lit: vec4<f32>,
    @location(11) ambient: vec4<f32>,
}
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) light: vec3<f32>,
    @location(3) a: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) c: vec4<f32>,
}

@vertex
fn vs(in: In) -> Out {
    var out: Out;
    let p = vec4<f32>(in.pos, 1.0);
    var world = vec4<f32>(dot(in.m0, p), dot(in.m1, p), dot(in.m2, p), 1.0);
    var far_light = 1.0;
    if in.b.x > 6.5 {
        // A lamp seen from afar: a square turned to the eye.
        let dist = length(world.xyz - frame.eye.xyz);
        let size = max(in.a.z, dist * FAR_PIXEL);
        world = vec4<f32>(world.xyz + (frame.right.xyz * in.a.x + frame.up.xyz * in.a.y) * size, 1.0);
        far_light = (in.a.z / size) * (in.a.z / size);
    }
    var a = in.a;
    if frame.tone.w > 2.5 && in.b.x > 0.5 && in.b.x < 1.5 && (in.b.y < 9.5 || in.b.y > 10.5) {
        // 1939 to 1945: an old city of five and six storeys, a few towers
        // (and in 1945, what is left of it standing).
        let rt = select(old_tall(in.a.z, in.a.w), ruin_tall(in.a.z, in.a.w), fall() > 0.5);
        world.y -= max(in.a.y - rt, 0.0);
        a = vec4<f32>(in.a.x, min(in.a.y, rt), in.a.z, rt);
    }
    out.clip = frame.view_proj * world;
    out.world = world.xyz;
    out.normal = vec3<f32>(dot(in.m0.xyz, in.normal), dot(in.m1.xyz, in.normal), dot(in.m2.xyz, in.normal));
    out.light = in.light * far_light;
    out.a = a;
    out.b = in.b;
    out.c = in.c;
    return out;
}

fn blitz() -> f32 {
    return step(0.5, frame.tone.w) * step(frame.tone.w, 1.5);
}
fn mode_is(m: f32) -> f32 {
    return step(m - 0.5, frame.tone.w) * step(frame.tone.w, m + 0.5);
}
fn victory() -> f32 {
    return mode_is(2.0);
}
// Berlin, 1 September 1939: lit, then the blackout sweeping in (tone.x:
// how far from the eye the lights are still on, metres).
fn lit39() -> f32 {
    return mode_is(3.0);
}
// Hamburg, July 1943: the firestorm.
fn storm() -> f32 {
    return mode_is(4.0);
}
// Berlin, April 1945: ruins, fires, the guns on the horizon.
fn fall() -> f32 {
    return mode_is(5.0);
}
// The nights blacked out and burning.
fn burns() -> f32 {
    return blitz() + storm() + fall();
}
// How tall a mass stands in the old city (metres over the street).
fn old_tall(seed: f32, tall: f32) -> f32 {
    let h = hash1(seed * 5.1 + 0.71);
    return min(tall, select(17.0 + 9.0 * h, 30.0 + 25.0 * h, tall > 120.0));
}
// The tall a ruined mass still stands, 1945.
fn ruin_tall(seed: f32, tall: f32) -> f32 {
    let h = hash1(seed * 7.7 + 0.13);
    return min(old_tall(seed, tall), max(old_tall(seed, tall) * (0.35 + 0.6 * h), 4.0));
}
// How bright the street's lamps are, as glow.
fn lampk() -> f32 {
    return min(frame.tone.y, 1.0);
}
fn anchor() -> vec3<f32> {
    return frame.counts.yzw;
}

// The three inks (LOOK.md).
const SODIUM: vec3<f32> = vec3<f32>(1.0, 0.54, 0.16);
const CYAN: vec3<f32> = vec3<f32>(0.21, 0.88, 1.0);
const MAGENTA: vec3<f32> = vec3<f32>(1.0, 0.16, 0.55);
// How wide a lamp seen from afar is at the least: radians across (about
// a pixel and a half at 1080 lines).
const FAR_PIXEL: f32 = 0.0014;

// How much haze lies between the eye and a thing `dist` off whose ray
// runs at `mid` metres up on the whole and ends `high` metres above the eye, per
// metre of the fog's density. The haze lies low: thick along the street,
// thin up among the towers, and over what stands high above the street
// (a range seen from the street, the tallest towers) thinner still. It lies over the city
// round the eye: beyond a kilometre the air is clearer, so the far city's
// lights and the ranges on the horizon show.
fn haze_depth(dist: f32, mid: f32, high: f32) -> f32 {
    let far = min(dist, 1000.0) + max(dist - 1000.0, 0.0) * 0.12;
    return far * (0.35 * exp(-max(high - 50.0, 0.0) / 120.0) + 0.65 * exp(-mid / 45.0));
}

fn ink(i: f32) -> vec3<f32> {
    if frame.tone.w > 2.5 {
        // 1939 to 1945: no neon, only bulbs and sodium.
        if i < 0.5 {
            return SODIUM;
        } else if i < 1.5 {
            return vec3<f32>(1.0, 0.74, 0.46);
        }
        return vec3<f32>(1.0, 0.62, 0.32);
    }
    if i < 0.5 {
        return SODIUM;
    } else if i < 1.5 {
        return CYAN;
    }
    return MAGENTA;
}

fn hash1(p: f32) -> f32 {
    return fract(sin(p * 12.9898) * 43758.5453);
}
const LANE: f32 = 3.5;
const FACE: f32 = 0.05;
// Lamps stand this far apart along a road, their heads this high and this
// far in from the kerb (city.rs places them so).
const LAMP_EVERY: f32 = 36.0;
const LAMP_HIGH: f32 = 9.5;
const LAMP_IN: f32 = 2.2;

// A painted line `w` wide whose middle is `d` away, smoothed over a pixel.
fn line(d: f32, w: f32) -> f32 {
    let px = max(fwidth(d), 1e-4);
    return clamp((w * 0.5 - abs(d)) / px + 0.5, 0.0, 1.0) * min(w / px, 1.0);
}

struct Surface {
    albedo: vec3<f32>,
    glow: vec3<f32>,
    // How much the headlights light it beyond its albedo (paint throws light back).
    shine: f32,
}

// The streaks the road's own lamps lay on wet asphalt at p, seen from the
// eye: each lamp's mirror image in a rough wet surface, long towards the
// eye and narrow across.
fn streaks(in: Out, half: f32) -> vec3<f32> {
    let lk = lampk();
    if lk <= 0.0 {
        return vec3<f32>(0.0);
    }
    let p = in.world;
    let t = vec3<f32>(in.c.x, 0.0, in.c.y);
    let s = vec3<f32>(-in.c.y, 0.0, in.c.x);
    let to_eye = frame.eye.xyz - p;
    let v = normalize(to_eye);
    // Along the line of sight on the ground, and across it.
    let sight = normalize(vec3<f32>(v.x, 0.0, v.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let cross_sight = vec3<f32>(-sight.z, 0.0, sight.x);
    let nearest = floor(in.a.y / LAMP_EVERY);
    var sum = 0.0;
    for (var k = -1.0; k <= 2.0; k += 1.0) {
        let along = (nearest + k + 0.5) * LAMP_EVERY - in.a.y;
        for (var side = -1.0; side <= 1.0; side += 2.0) {
            let across = side * (half - LAMP_IN) - in.a.x;
            let l = t * along + s * across + vec3<f32>(0.0, LAMP_HIGH, 0.0);
            let dist = length(l);
            let h = normalize(l / dist + v);
            let a = dot(h, sight) / 0.22;
            let b = dot(h, cross_sight) / 0.028;
            let lobe = exp(-(a * a + b * b) / max(h.y * h.y, 1e-4));
            sum += lobe / (1.0 + dist * dist * 0.0012);
        }
    }
    // Wet more here, less there; nearly a mirror at a glancing angle.
    let glance = 0.06 + 0.94 * pow(1.0 - max(v.y, 0.0), 5.0);
    let puddle = 0.45 + 0.55 * value_noise(p.xz * 0.21);
    return ink(in.c.z) * sum * glance * puddle * 3.2 * lk;
}

fn ground(in: Out) -> Surface {
    var s: Surface;
    let across = in.a.x;
    let along = in.a.y;
    let half = in.a.z;
    let median = in.a.w;
    let lanes = in.b.y;
    let kerb = in.b.z;
    let other = in.b.w;
    let grain = value_noise(in.world.xz * 7.0) * 0.5 + value_noise(in.world.xz * 0.6) * 0.5;
    s.glow = vec3<f32>(0.0);
    s.shine = 0.0;
    if kerb > FACE * 0.9 {
        // Paving: slabs, a paler stone along the kerb.
        let slab = step(0.04, fract(in.world.x / 1.2)) * step(0.04, fract(in.world.z / 1.2));
        let stone = 1.0 - smoothstep(0.25, 0.3, kerb);
        s.albedo = vec3<f32>(0.10, 0.10, 0.125) * (0.75 + 0.25 * grain) * (0.8 + 0.2 * slab)
            + vec3<f32>(0.14) * stone;
        s.shine = 0.6 * stone;
        return s;
    }
    if kerb > 0.0 {
        s.albedo = vec3<f32>(0.36, 0.36, 0.38);
        s.shine = 1.0;
        return s;
    }
    s.albedo = vec3<f32>(0.034, 0.033, 0.045) * (0.7 + 0.6 * grain);
    // Paint: nothing in a junction, fading in over two metres out of it.
    let clear = clamp(other * 0.5, 0.0, 1.0);
    let a = abs(across) - median;
    let nearest = round(a / LANE);
    let d = a - nearest * LANE;
    var paint = 0.0;
    var yellow = 0.0;
    if nearest > 0.5 && nearest < lanes - 0.5 {
        // Lane lines: three metres of paint, nine of gap.
        paint = line(d, 0.15) * step(fract(along / 12.0), 0.25);
    } else if nearest >= lanes - 0.5 {
        paint = line(a - (lanes * LANE + 0.05), 0.15);
    } else if median > 0.0 {
        paint = line(a - 0.22, 0.15);
        yellow = 1.0;
    } else {
        // No strip down the middle: a double line.
        paint = line(abs(across) - 0.14, 0.12);
        yellow = 1.0;
    }
    paint *= clear * (0.8 + 0.2 * value_noise(in.world.xz * 3.0));
    let colour = mix(vec3<f32>(0.62, 0.62, 0.64), vec3<f32>(0.70, 0.46, 0.08), yellow);
    s.albedo = mix(s.albedo, colour, paint);
    s.shine = paint * 2.4;
    // Lamp streaks where lamps stand along this road; none in a junction or
    // a fork, where two roads' lamps would each say something else.
    if in.c.w > 0.5 && in.c.w < 1.5 {
        s.glow = streaks(in, half) * (1.0 - paint) * clamp(other * 0.25, 0.0, 1.0);
    }
    return s;
}

// Whether `flags` (a whole number of bits) has the bit worth `bit`.
fn has(flags: f32, bit: f32) -> f32 {
    return step(0.5, floor(flags / bit + 0.01) % 2.0);
}

// How near p comes to the stroke from a to b.
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

// The ends of stroke `k` of a glyph's lattice, in lattice units (see
// glyphs.rs `unit`): across, up, rising, falling; past 41 a cell's dot
// (both ends its middle).
fn stroke_ends(k: u32) -> vec4<f32> {
    if k < 12u {
        let p = vec2<f32>(f32(k % 3u), f32(k / 3u));
        return vec4<f32>(p, p + vec2<f32>(1.0, 0.0));
    } else if k < 24u {
        let j = k - 12u;
        let p = vec2<f32>(f32(j / 3u), f32(j % 3u));
        return vec4<f32>(p, p + vec2<f32>(0.0, 1.0));
    } else if k < 33u {
        let j = k - 24u;
        let p = vec2<f32>(f32(j % 3u), f32(j / 3u));
        return vec4<f32>(p, p + vec2<f32>(1.0, 1.0));
    } else if k < 42u {
        let j = k - 33u;
        let p = vec2<f32>(f32(j % 3u), f32(j / 3u));
        return vec4<f32>(p + vec2<f32>(0.0, 1.0), p + vec2<f32>(1.0, 0.0));
    }
    let j = k - 42u;
    let c = vec2<f32>(f32(j % 3u), f32(j / 3u)) + 0.5;
    return vec4<f32>(c, c);
}

// An invented glyph, numbered `id`, in the unit square at p (v up): one
// of the table's (glyphs.wgsl), its strokes and dots drawn on a lattice of
// four points by four; how much of p they cover, smoothed over a pixel.
fn glyph(p: vec2<f32>, id: f32) -> f32 {
    let g = GLYPHS[u32(floor(hash1(id * 3.17 + 0.5) * f32(GLYPH_COUNT))) % GLYPH_COUNT];
    let q = (p - 0.1) * 3.75;
    // (A pixel's size, taken before the loop: neighbouring pixels part ways in it.)
    let px = max(length(fwidth(q)), 1e-4);
    var d = 1e3;
    for (var k = 0u; k < 51u; k++) {
        var bit = 0u;
        if k < 32u {
            bit = (g.x >> k) & 1u;
        } else {
            bit = (g.y >> (k - 32u)) & 1u;
        }
        if bit == 0u {
            continue;
        }
        let e = stroke_ends(k);
        // (A dot is drawn a little bolder than a stroke.)
        d = min(d, seg(q, e.xy, e.zw) - 0.12 * step(41.5, f32(k)));
    }
    let w = 0.26;
    let inside = step(0.0, p.x) * step(p.x, 1.0) * step(0.0, p.y) * step(p.y, 1.0);
    return clamp((w - d) / px + 0.5, 0.0, 1.0) * inside;
}

// How much of a pattern whose cells are `cell` across is lost to distance:
// 0 where a cell is many pixels, 1 where it is smaller than one.
fn lost(cell: vec2<f32>) -> f32 {
    return clamp(max(fwidth(cell.x), fwidth(cell.y)) * 1.5 - 0.3, 0.0, 1.0);
}

// A sign's face h high: a row of glyphs lit on a dark board, or (on a
// face taller than it is wide) a column of them, read from the top.
fn sign_face(local: vec2<f32>, size: vec2<f32>, seed: f32) -> f32 {
    let column = size.y > size.x * 1.5;
    var p = local;
    var s = size;
    if column {
        p = vec2<f32>(size.y - local.y, local.x);
        s = size.yx;
    }
    let margin = s.y * 0.14;
    let wide = (s.y - 2.0 * margin) * 1.1;
    let q = vec2<f32>((p.x - margin) / wide, (p.y - margin) / (s.y - 2.0 * margin));
    let count = max(floor((s.x - 2.0 * margin) / wide), 1.0);
    let id = floor(q.x);
    let on = step(0.0, q.x) * step(id, count - 0.5) * step(0.0, q.y) * step(q.y, 1.0);
    // (A column's glyphs stand upright: its across is the glyph's x.)
    var g = vec2<f32>(fract(q.x) * 1.1 - 0.05, q.y);
    if column {
        g = vec2<f32>(q.y, 1.05 - fract(q.x) * 1.1);
    }
    let sharp = glyph(g, id + seed * 61.0) * on;
    return mix(sharp, 0.3 * on, lost(q * 9.0));
}

// A blade's face (`size` across and up): panels stacked up it, each a
// column of glyphs, most lit on a dark board within a lit rim, some a lit
// board with the glyphs dark on it. The light it gives, in `own` and
// `second` (or magenta on a few panels).
fn blade_face(local: vec2<f32>, size: vec2<f32>, seed: f32, first: vec3<f32>, second: vec3<f32>) -> vec3<f32> {
    let cell = size.x;
    // Glyphs to a panel: one panel all the way up on some.
    let one = step(hash1(seed + 4.1), 0.3);
    let per = mix(2.0 + floor(hash1(seed + 6.3) * 3.0), max(floor(size.y / cell - 0.4), 1.0), one);
    let high = (per + 0.4) * cell;
    let v = local.y / high;
    let panel = floor(v);
    let within = fract(v) * (per + 0.4) - 0.2;
    let u = local.x / cell;
    let h = hash1(seed * 1.7 + panel * 3.9);
    let colour = mix(mix(first, second, step(0.5, h)), MAGENTA, step(0.88, h));
    let board = step(0.0, within) * step(within, per) * step(0.06, u) * step(u, 0.94);
    let rim = board * (1.0 - step(0.12, u) * step(u, 0.88) * step(0.08, within) * step(within, per - 0.08));
    let k = floor(within);
    let g = glyph(vec2<f32>((u - 0.14) / 0.72, (fract(within) - 0.14) / 0.72), k + panel * 7.0 + seed * 53.0)
        * board * step(within, per - 0.001);
    let blur = lost(vec2<f32>(u, within) * 9.0);
    let lit_board = step(hash1(seed * 2.3 + panel * 1.3), 0.35);
    let dark = mix(g * 2.4 + rim * 1.4, 0.55 * board, blur);
    let light = mix(board * (1.0 - g * 0.92) * 0.9, 0.6 * board, blur);
    return colour * (mix(dark, light, lit_board) + 0.05);
}

fn building(in: Out) -> Surface {
    var s: Surface;
    let seed = in.a.z;
    let up = in.a.y;
    let tall = in.a.w;
    let skin = in.b.y;
    let flags = in.b.z;
    let base = in.b.w;
    let wall = in.c.z;
    let along = in.a.x - in.c.w;
    s.shine = 0.0;
    s.albedo = vec3<f32>(0.020, 0.018, 0.030) * (0.7 + 0.9 * hash1(seed + 0.3));
    s.glow = vec3<f32>(0.0);
    // Its district's two inks.
    let first = ink(in.c.x);
    let second = ink(in.c.y);
    let warm = has(flags, 32.0);
    // (Mostly the first: the second is the rarer in every district.)
    let own = mix(mix(first, second, step(0.8, hash1(seed + 0.7))), first, warm);
    let beat = 0.85 + 0.6 * victory();
    if in.normal.y < -0.9 {
        // An underside: a canopy's lights.
        s.glow = mix(own, vec3<f32>(1.0, 0.9, 0.8), 0.5) * 1.5 * has(flags, 64.0);
        return s;
    }
    if in.normal.y > 0.9 {
        return s;
    }
    // From the ground, floors begin above the street's floor; a mass set
    // on another begins its own.
    let grounded = step(base, 0.01);
    let floor0 = mix(base + 0.5, 4.6, grounded);
    let top = tall - 1.2;
    let all_lit = max(has(flags, 128.0), victory());
    if skin < 3.5 {
        // Windows. Their cell, the part of it that is glass, how many are
        // lit and whether in runs along a floor.
        var cell = vec2<f32>(3.2, 3.6);
        var lo = vec2<f32>(0.2, 0.3);
        var hi = vec2<f32>(0.8, 0.78);
        var share = 0.05 + 0.16 * hash1(seed + 1.9);
        var run = 1.0;
        if skin > 2.5 {
            cell = vec2<f32>(1.6, 3.9);
            lo = vec2<f32>(0.05, 0.08);
            hi = vec2<f32>(0.95, 0.92);
            share = 0.10 + 0.2 * hash1(seed + 1.9);
            run = 5.0;
        } else if skin > 1.5 {
            cell = vec2<f32>(2.5, 3.2);
            lo = vec2<f32>(0.3, 0.28);
            hi = vec2<f32>(0.7, 0.76);
            share = 0.10 + 0.22 * hash1(seed + 1.9) + 0.14 * warm;
        } else if skin > 0.5 {
            cell = vec2<f32>(5.0, 3.5);
            lo = vec2<f32>(0.0, 0.36);
            hi = vec2<f32>(1.0, 0.8);
            share = 0.12 + 0.2 * hash1(seed + 1.9);
            run = 2.0;
        }
        let uv = vec2<f32>(in.a.x / cell.x, (up - floor0) / cell.y);
        let id = floor(uv);
        let f = fract(uv);
        let blur = lost(uv);
        let within = step(floor0, up) * step(up, top);
        let shape = step(lo.x, f.x) * step(f.x, hi.x) * step(lo.y, f.y) * step(f.y, hi.y);
        let cover = (hi.x - lo.x) * (hi.y - lo.y);
        let glass = mix(shape, cover, blur) * within;
        let r = hash2(vec2<f32>(floor(id.x / run), id.y) + vec2<f32>(seed * 17.0, seed * 3.0));
        let lit_share = mix(mix(share, 0.85, all_lit), 0.5 + 0.3 * hash1(seed + 4.1), lit39());
        let lit = mix(step(r, lit_share), lit_share, blur);
        let window = mix(own, vec3<f32>(1.0, 0.9, 0.8), 0.25 * fract(r * 91.0) + 0.2 * warm);
        s.albedo = mix(s.albedo, vec3<f32>(0.008, 0.008, 0.014), glass);
        s.glow = window * glass * lit * (0.9 + 1.3 * fract(r * 57.0)) * (1.0 - 0.45 * all_lit);
        // A curtain wall's sky glow: glass throws a little of the haze back.
        s.glow += frame.fog.rgb * glass * 0.5 * step(2.5, skin);
    } else if skin < 4.5 {
        // Blank panels: seams.
        let seam = line(fract(in.a.x / 4.0) - 0.5, 0.01) + line(fract(up / 3.0) - 0.5, 0.012);
        s.albedo *= 1.0 + 0.5 * seam * (1.0 - lost(vec2<f32>(in.a.x / 4.0, up / 3.0)));
    } else if skin < 5.5 {
        // A shed: ribbed sheet, a row of small high windows, a lamp over each door.
        let rib = 0.5 + 0.5 * sin(in.a.x * 9.0);
        s.albedo *= mix(0.75 + 0.5 * rib, 1.0, lost(vec2<f32>(in.a.x * 1.5, up)));
        let uv = vec2<f32>(in.a.x / 4.2, 0.0);
        let f = fract(uv.x);
        let high = step(tall - 3.0, up) * step(up, tall - 1.8) * step(7.0, tall);
        let blur = lost(vec2<f32>(uv.x, up / 1.2));
        let pane = mix(step(0.2, f) * step(f, 0.8), 0.6, blur) * high;
        let r = hash2(vec2<f32>(floor(uv.x), seed * 91.0));
        s.glow = mix(first, vec3<f32>(1.0, 0.9, 0.8), 0.3) * pane * mix(step(r, 0.35), 0.35, blur) * 1.2;
        let door = fract(in.a.x / 12.6) - 0.5;
        let lamp = line(door * 12.6, 0.7) * smoothstep(4.5, 4.6, up) * smoothstep(4.95, 4.85, up) * grounded;
        s.glow += SODIUM * lamp * 2.0;
        s.albedo = mix(s.albedo, vec3<f32>(0.006, 0.006, 0.010),
            step(abs(door * 12.6), 2.2) * step(up, 4.3) * grounded * (1.0 - blur));
    } else if skin < 6.5 {
        // A car park: each floor open between its slab and the next, dark
        // inside but for the line of tubes under each slab, a column every
        // eight metres.
        let v = (up - 0.6) / 3.0;
        let f = fract(v);
        let blur = lost(vec2<f32>(in.a.x / 8.0, v));
        let within = step(0.6, up) * step(up, tall - 0.3);
        let gap = mix(step(0.38, f) * step(f, 0.9), 0.52, blur) * within;
        let tube = mix(step(0.82, f) * step(f, 0.9), 0.08, blur) * within;
        let column = mix(step(0.06, fract(in.a.x / 8.0)), 0.94, blur);
        let r = hash2(vec2<f32>(floor(v), seed * 13.0));
        s.albedo = mix(s.albedo * 1.6, vec3<f32>(0.006, 0.006, 0.010), gap);
        s.glow = mix(first, vec3<f32>(0.9, 1.0, 1.0), 0.4) * column
            * (tube * (0.9 + 0.6 * r) + gap * 0.035);
    } else if skin < 7.5 {
        if burns() > 0.5 {
            return s;
        }
        // A sign: type lit on a dark board, in the district's second ink
        // (or magenta on some).
        let colour = mix(second, MAGENTA, step(0.75, hash1(seed + 8.3)));
        let size = vec2<f32>(wall, tall - base);
        let face = sign_face(vec2<f32>(along, up - base), size, seed);
        let on = face;
        s.glow = colour * (0.12 + 2.4 * on) * beat;
        return s;
    } else if skin < 8.5 {
        if burns() > 0.5 {
            return s;
        }
        // A hoarding: one of three pictures made of big shapes of light,
        // inside a dark frame.
        let size = vec2<f32>(max(wall, 0.1), tall - base);
        let q = vec2<f32>(along, up - base) / size;
        let frame_in = step(0.03, q.x) * step(q.x, 0.97) * step(0.06, q.y) * step(q.y, 0.94);
        let which = hash1(seed + 2.7);
        let centre = (q - vec2<f32>(0.3, 0.5)) * vec2<f32>(size.x / size.y, 1.0);
        var picture = vec3<f32>(0.0);
        if which < 0.34 {
            // A disc and bars.
            let disc = smoothstep(0.36, 0.33, length(centre));
            let bars = step(0.55, q.x) * step(0.5, fract(q.y * 4.0));
            picture = first * disc * 1.6 + second * bars;
        } else if which < 0.67 {
            // Slanted bands of two inks.
            let band = fract((q.x * size.x / size.y + q.y) * 1.5);
            picture = mix(first, second, step(0.5, band)) * (0.35 + 0.65 * step(0.25, fract(band * 2.0)));
        } else {
            // A word and a rule under it.
            let word = sign_face((q - vec2<f32>(0.0, 0.3)) * size, size * vec2<f32>(1.0, 0.6), seed);
            let rule = step(0.14, q.y) * step(q.y, 0.2) * step(0.1, q.x) * step(q.x, 0.9);
            picture = second * word * 1.8 + first * rule;
        }
        s.glow = picture * frame_in * 1.3 * beat * step(0.01, wall);
        return s;
    } else if skin < 9.5 {
        // Plain and dark.
    } else if skin < 10.5 {
        // A tree: darker than any wall, a little green.
        s.albedo = vec3<f32>(0.012, 0.024, 0.020) * (0.6 + 0.8 * hash1(seed + 0.3));
        s.glow = s.albedo * first * 1.6 * exp(-max(up, 0.0) / 9.0);
        return s;
    } else if skin < 11.5 {
        // A stadium's bowl: ribs, and a band of light where its concourse is open.
        let rib = line((fract(in.a.x / 5.0) - 0.5) * 5.0, 0.5) * (1.0 - lost(vec2<f32>(in.a.x / 5.0, up)));
        s.albedo *= 1.0 + 1.5 * rib;
        let band = smoothstep(tall * 0.52, tall * 0.55, up) * smoothstep(tall * 0.68, tall * 0.65, up);
        s.glow = mix(own, vec3<f32>(1.0, 0.95, 0.9), 0.5) * band * (1.0 - 0.8 * rib) * 0.8;
    } else if skin < 12.5 {
        // A floodlight, or a clock's lit face.
        s.glow = vec3<f32>(1.0, 0.97, 0.9) * mix(1.6, 7.0, all_lit);
        return s;
    } else if skin < 13.5 {
        if burns() > 0.5 {
            return s;
        }
        // A blade: its broad faces carry the panels; its narrow edges are
        // a lit tube.
        if wall < 0.6 {
            s.glow = own * 1.1 * beat;
            return s;
        }
        s.glow = blade_face(vec2<f32>(along, up - base), vec2<f32>(wall, tall - base), seed, own, second) * beat;
        return s;
    } else if skin < 14.5 {
        // A vending machine: on its front (the wider face) a lit window of
        // goods in rows, a lit strip of buttons, the dark slot below; its
        // sides painted, lit a little by its own front.
        let paint = mix(own, vec3<f32>(1.0), 0.35);
        if wall < 0.85 {
            s.glow = paint * 0.12;
            return s;
        }
        let q = vec2<f32>(along / wall, up / 1.85);
        let window = step(0.08, q.x) * step(q.x, 0.92) * step(0.5, q.y) * step(q.y, 0.93);
        let rows = step(0.3, fract(q.y * 18.0)) * step(0.2, fract(q.x * 7.0)) * step(fract(q.x * 7.0), 0.8);
        let goods = mix(rows, 0.45, lost(vec2<f32>(q.x * 7.0, q.y * 18.0)));
        let buttons = step(0.08, q.x) * step(q.x, 0.92) * step(0.42, q.y) * step(q.y, 0.47);
        let slot = step(0.2, q.x) * step(q.x, 0.8) * step(0.08, q.y) * step(q.y, 0.2);
        let front = step(0.0, q.y) * step(q.y, 1.0);
        s.glow = (vec3<f32>(1.0, 0.98, 0.94) * window * (0.9 + 1.4 * goods)
            + paint * buttons * 2.0
            + paint * 0.35 * front * (1.0 - window) * (1.0 - slot)) * 1.1;
        return s;
    } else if skin < 15.5 {
        if burns() > 0.5 {
            return s;
        }
        // A convenience store's band: stripes of its two inks across a pale
        // lit board, the chain's glyphs at one end.
        let v = (up - base) / max(tall - base, 0.1);
        let stripe = mix(first, second, step(0.5, v)) * (step(0.22, v) * step(v, 0.4) + step(0.6, v) * step(v, 0.78));
        let name = glyph(vec2<f32>((along - 0.4) / 0.8, (v - 0.12) / 0.76), seed * 31.0) * step(along, 1.3);
        let board = vec3<f32>(0.9, 0.95, 1.0) * 0.5 * step(0.0, v) * step(v, 1.0);
        s.glow = (mix(board, stripe * 2.2, step(0.01, max(stripe.r, max(stripe.g, stripe.b))) * (1.0 - name)) + second * name * 2.0) * beat;
        return s;
    } else {
        // Lacquered wood under a lamp (a shrine's gate): its quarter's first
        // ink, and on a lantern (lit) the lantern's own warm light.
        s.glow = mix(first * 0.22, mix(first, vec3<f32>(1.0, 0.9, 0.7), 0.4) * 2.2, all_lit);
        return s;
    }
    // The way in: glass in the middle of each wall, lit from deep inside
    // (brightest low, where the floor shows), its doors' frames dark.
    let door = step(abs(along - wall * 0.5), min(wall * 0.22, 7.0));
    let lobby = has(flags, 4.0) * grounded * door * smoothstep(0.3, 0.4, up) * smoothstep(3.5, 3.4, up);
    let mullion = mix(step(0.07, fract(along / 2.4)), 0.93, lost(vec2<f32>(along / 2.4, up)));
    s.glow += mix(first, vec3<f32>(1.0, 0.9, 0.8), 0.35) * lobby * mullion * (0.42 - 0.09 * up);
    // One line of light at street level, broken into shop lengths; it is
    // what speed is read from. A line along the top on some. Both lift on the beat.
    let shop = floor(in.a.x / 9.0);
    let open = step(0.35, hash2(vec2<f32>(shop, seed * 31.0)));
    let gap = step(0.04, fract(in.a.x / 9.0)) * step(fract(in.a.x / 9.0), 0.96);
    let sign = mix(first, second, step(0.5, hash2(vec2<f32>(shop, seed * 7.0))));
    let band = smoothstep(3.55, 3.7, up) * smoothstep(4.25, 4.1, up) * grounded;
    s.glow += sign * band * open * gap * 1.8 * beat * has(flags, 1.0);
    let crown = smoothstep(tall - 0.9, tall - 0.7, up) * has(flags, 2.0);
    s.glow += mix(MAGENTA, own, step(0.3, hash1(seed + 5.3))) * crown * 3.0 * beat;
    // Fins of light up its height.
    let fin = line((fract(in.a.x / 6.4) - 0.5) * 6.4, 0.16) * step(floor0, up) * has(flags, 8.0);
    s.glow += own * fin * 0.9;
    // Warning lights at the top of what aircraft must see.
    let beacon = smoothstep(tall - 1.6, tall - 1.4, up) * has(flags, 16.0);
    s.glow += vec3<f32>(1.0, 0.1, 0.12) * beacon * 3.0;
    // What the street's lamps leave on the lower floors.
    s.glow += s.albedo * first * 1.2 * exp(-max(up, 0.0) / 8.0);
    return s;
}

fn water(in: Out) -> vec3<f32> {
    let p = in.world;
    let to = p - frame.eye.xyz;
    let dist = length(to);
    let v = to / dist;
    // Ripples, flattened with distance so they never shimmer.
    let calm = clamp(dist / 220.0, 0.0, 1.0);
    let ripple = vec2<f32>(
        value_noise(p.xz * 0.9 + vec2<f32>(frame.eye.w * 0.35, 0.0)) - 0.5,
        value_noise(p.zx * 0.7 + vec2<f32>(0.0, frame.eye.w * 0.27)) - 0.5,
    ) * 0.2 * (1.0 - calm);
    let n = normalize(vec3<f32>(ripple.x, 1.0, ripple.y));
    let r = reflect(v, n);
    let glance = 0.04 + 0.96 * pow(1.0 - max(-v.y, 0.0), 5.0);
    // A light on the far bank lies on the water along the line from it to
    // the eye: streaks by the bearing from the eye, a degree or so wide,
    // swung a little by each ripple.
    let bearing = atan2(to.z, to.x) * 55.0 + ripple.x * 6.0;
    let streak = smoothstep(0.62, 0.86, value_noise(vec2<f32>(bearing, 7.3)));
    let which = step(0.5, value_noise(vec2<f32>(bearing * 0.31, 2.1)));
    let broken = 0.45 + 0.55 * value_noise(vec2<f32>(bearing * 3.0, dist * 0.35 - frame.eye.w * 0.5));
    let lights = mix(ink(in.c.x), ink(in.c.y), which) * streak * broken * exp(-max(r.y, 0.0) * 5.0) * (1.0 - burns());
    return vec3<f32>(0.003, 0.004, 0.010) + (sky(r) * 1.2 + lights * 0.55) * glance;
}

// ---- The war's lights -------------------------------------------------

const FIRE: vec3<f32> = vec3<f32>(1.0, 0.38, 0.08);
const BEAM: vec3<f32> = vec3<f32>(0.70, 0.82, 1.0);
const WIND: vec2<f32> = vec2<f32>(0.8, 0.35);

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += value_noise(q) * amp;
        q = q * 2.03 + vec2<f32>(17.1, 9.3);
        amp *= 0.5;
    }
    return sum;
}

// How a fire breathes.
fn flick(i: f32) -> f32 {
    let t = frame.eye.w;
    return 0.72 + 0.18 * sin(t * 7.3 + i * 3.1) * sin(t * 3.7 + i * 1.3) + 0.2 * value_noise(vec2<f32>(t * 5.0, i * 7.0));
}

// The light the fires (and, on VE night, the fireworks) throw on a surface.
fn fires(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = i32(frame.counts.x);
    for (var i = 0; i < count; i++) {
        let f = frame.lamps[i];
        let d = f.at.xyz - p;
        let d2 = dot(d, d);
        let r = f.at.w;
        let l = d * inverseSqrt(max(d2, 1e-4));
        let wrap = 0.3 + 0.7 * max(dot(n, l), 0.0);
        sum += f.colour.rgb * flick(f32(i)) * wrap * (r * r) / (d2 + r * r);
    }
    if victory() > 0.5 {
        for (var k = 0; k < FW; k++) {
            let b = burst(f32(k));
            if b.e > 0.0 && b.e < 2.0 {
                let d = b.at - p;
                let l = normalize(d);
                sum += b.colour * exp(-b.e * 2.0) * 9000.0 / (dot(d, d) + 3000.0) * (0.3 + 0.7 * max(dot(n, l), 0.0));
            }
        }
    }
    return sum;
}

// The fires seen in the wet road: each one's long streak towards the eye.
fn fire_wet(p: vec3<f32>) -> vec3<f32> {
    let v = normalize(frame.eye.xyz - p);
    let sight = normalize(vec3<f32>(v.x, 0.0, v.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let cross_sight = vec3<f32>(-sight.z, 0.0, sight.x);
    var sum = vec3<f32>(0.0);
    let count = i32(frame.counts.x);
    for (var i = 0; i < count; i++) {
        let f = frame.lamps[i];
        let l = f.at.xyz - p;
        let dist = length(l);
        let h = normalize(l / dist + v);
        let a = dot(h, sight) / 0.20;
        let b = dot(h, cross_sight) / (0.04 + f.at.w / max(dist, 1.0) * 0.5);
        let lobe = exp(-(a * a + b * b) / max(h.y * h.y, 1e-4));
        sum += f.colour.rgb * flick(f32(i)) * lobe * f.at.w * f.at.w / (f.at.w * f.at.w + dist * dist * 0.02);
    }
    let glance = 0.08 + 0.92 * pow(1.0 - max(v.y, 0.0), 5.0);
    let puddle = 0.35 + 0.65 * smoothstep(0.3, 0.7, value_noise(p.xz * 0.17));
    return sum * glance * puddle * 0.18;
}

// How much of p is inside a burning block: 0..1.
fn burning(p: vec3<f32>) -> f32 {
    var most = 0.0;
    let count = i32(frame.counts.x);
    for (var i = 0; i < count; i++) {
        let f = frame.lamps[i];
        let r = f.at.w;
        let inside = smoothstep(r * 1.2, r * 0.9, length(p.xz - f.at.xz)) * step(p.y, f.colour.w + 0.5);
        most = max(most, inside);
    }
    return most;
}

// A building under the blackout: dark but for a chink here and there; and
// if it is burning, fire in every window and licking up its face.
fn blackout(in: Out, s0: Surface) -> Surface {
    var s = s0;
    let seed = in.a.z;
    let up = in.a.y;
    let t = frame.eye.w;
    let uv = vec2<f32>(in.a.x / 3.2, (up - 4.6) / 3.6);
    let id = floor(uv);
    let f = fract(uv);
    let glass = step(0.22, f.x) * step(f.x, 0.78) * step(0.28, f.y) * step(f.y, 0.8) * step(4.6, up);
    let r = hash2(id + vec2<f32>(seed * 17.0, seed * 3.0));
    s.glow = vec3<f32>(1.0, 0.6, 0.3) * glass * step(r, 0.004 + 0.008 * lit39()) * (0.15 + 0.5 * lit39());
    let burn = max(burning(in.world), district(in.world));
    if burn > 0.0 {
        let n = value_noise(vec2<f32>(in.a.x * 0.35 + seed, up * 0.25 - t * 1.6));
        let n2 = value_noise(vec2<f32>(in.a.x * 0.9 - seed, up * 0.6 - t * 3.1));
        // Flames out of the windows and up the face, stronger high up.
        let tongue = smoothstep(0.45, 0.85, n * 0.6 + n2 * 0.5 + (f.y - 0.5) * 0.3);
        let inner = glass * (0.6 + 2.6 * n2) * (0.7 + 0.3 * hash1(r * 9.0));
        let heat = mix(vec3<f32>(1.0, 0.25, 0.04), vec3<f32>(1.0, 0.5, 0.12), n2);
        let roof = step(0.9, in.normal.y) * (0.6 + 2.5 * n * n2);
        s.glow = heat * (inner * 1.6 + tongue * 1.6 + roof * 2.0) * burn * (0.8 + 0.4 * flick(seed));
        s.albedo *= 1.0 - 0.7 * burn;
    }
    return s;
}

// The searchlights: where each stands and which way it points, now.
fn beam_count() -> i32 {
    if victory() > 0.5 {
        return 8;
    }
    if lit39() > 0.5 {
        return 1;
    }
    if storm() + fall() > 0.5 {
        return 0;
    }
    return 9;
}
fn beam_at(i: f32) -> vec3<f32> {
    let a = anchor();
    if victory() > 0.5 {
        let pair = floor(i * 0.5);
        let side = normalize(vec3<f32>(frame.right.x, 0.0, frame.right.z) + vec3<f32>(1e-4, 0.0, 0.0));
        let back = vec3<f32>(-side.z, 0.0, side.x);
        return a + side * (pair - 1.5) * 420.0 + back * (hash1(pair * 3.1) - 0.3) * 300.0;
    }
    let away = normalize(a.xz - frame.eye.xz + vec2<f32>(1e-3, 0.0));
    let side = vec2<f32>(-away.y, away.x);
    if lit39() > 0.5 {
        let q = a.xz + side * 380.0 + away * 300.0;
        return vec3<f32>(q.x, a.y, q.y);
    }
    let q = a.xz + side * (hash1(i * 7.1 + 0.3) - 0.5) * 2400.0 + away * (hash1(i * 3.7 + 0.1) - 0.35) * 1600.0;
    return vec3<f32>(q.x, a.y, q.y);
}
fn beam_dir(i: f32) -> vec3<f32> {
    let t = frame.eye.w;
    if victory() > 0.5 {
        let pair = floor(i * 0.5);
        let sign = (i - pair * 2.0) * 2.0 - 1.0;
        let side = normalize(vec3<f32>(frame.right.x, 0.0, frame.right.z) + vec3<f32>(1e-4, 0.0, 0.0));
        let a = 0.42 + 0.06 * sin(t * 0.4 + pair);
        return normalize(vec3<f32>(0.0, cos(a), 0.0) + side * sign * sin(a));
    }
    if lit39() > 0.5 {
        let away = normalize(anchor().xz - frame.eye.xz + vec2<f32>(1e-3, 0.0));
        let tilt = 0.35 + 0.18 * sin(t * 0.23);
        let swing = -0.6 + 0.5 * sin(t * 0.17);
        let side = vec2<f32>(-away.y, away.x);
        let h = (away * cos(swing) + side * sin(swing)) * sin(tilt);
        return normalize(vec3<f32>(h.x, cos(tilt), h.y));
    }
    let az = hash1(i * 1.3) * 6.283 + 0.45 * sin(t * (0.08 + 0.06 * hash1(i * 5.1)) + i * 2.0);
    let el = 0.85 + 0.35 * sin(t * (0.05 + 0.05 * hash1(i * 2.3)) + i * 1.7);
    return vec3<f32>(cos(el) * sin(az), sin(el), -cos(el) * cos(az));
}

// The beams' light scattered towards the eye along d, as far as `most`.
fn searchlights(ro: vec3<f32>, d: vec3<f32>, most: f32) -> vec3<f32> {
    var sum = 0.0;
    let n = beam_count();
    for (var k = 0; k < n; k++) {
        let p = beam_at(f32(k));
        let b = beam_dir(f32(k));
        let w = ro - p;
        let bd = dot(d, b);
        let dw = dot(d, w);
        let bw = dot(b, w);
        let den = max(1.0 - bd * bd, 1e-4);
        let s = clamp((bd * bw - dw) / den, 0.0, most);
        let q = ro + d * s;
        let u = max(dot(q - p, b), 0.0);
        let dist = length(q - (p + b * u));
        let width = 3.5 + u * 0.014;
        let along = min(inverseSqrt(den), 5.0);
        // Thicker low in the haze; the light dies far up.
        sum += exp(-dist * dist / (width * width)) * exp(-u / 2200.0) * along * (0.5 + 0.5 * exp(-q.y / 400.0));
    }
    return BEAM * sum * 0.22 * beam_fade();
}

// The fires' glow in the smoke along d, as far as `most`.
fn fire_scatter(ro: vec3<f32>, d: vec3<f32>, most: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = i32(frame.counts.x);
    for (var i = 0; i < count; i++) {
        let f = frame.lamps[i];
        let v = f.at.xyz - ro;
        let s0 = dot(v, d);
        let r = f.at.w;
        let h = sqrt(max(dot(v, v) - s0 * s0, r * r * 0.3));
        let through = (atan((most - s0) / h) - atan(-s0 / h)) / h;
        sum += f.colour.rgb * flick(f32(i)) * through * r * r;
    }
    return sum * 0.00012;
}

// The smoke going up from the fires, leaning in the wind: what it hides (w)
// and the fire's light on its underside (rgb).
fn smoke(ro: vec3<f32>, d: vec3<f32>, most: f32) -> vec4<f32> {
    var hidden = 0.0;
    var lit = vec3<f32>(0.0);
    let count = i32(frame.counts.x);
    let t = frame.eye.w;
    let dh = d.xz;
    let l2 = max(dot(dh, dh), 1e-5);
    for (var i = 0; i < count; i++) {
        let f = frame.lamps[i];
        let r = f.at.w;
        let top = f.colour.w;
        let wind = mix(WIND, normalize(anchor().xz - f.at.xz + vec2<f32>(1e-3, 0.0)) * 1.1, storm());
        var s = clamp(dot(f.at.xz - ro.xz, dh) / l2, 0.0, most);
        var hy = ro.y + d.y * s - top;
        let lean = wind * max(hy, 0.0) * 0.45 + wind * t * 2.0;
        s = clamp(dot(f.at.xz + lean - ro.xz, dh) / l2, 0.0, most);
        hy = ro.y + d.y * s - top;
        let rr = length(ro.xz + dh * s - (f.at.xz + wind * max(hy, 0.0) * 0.45));
        let wide = r * 0.9 + max(hy, 0.0) * 0.32;
        let n = fbm(vec2<f32>(rr * 0.04 + f32(i) * 3.0, hy * 0.025 - t * 0.35));
        let dens = smoothstep(wide, wide * 0.15, rr) * smoothstep(0.25, 0.65, n)
            * smoothstep(-r, r * 0.5, hy) * exp(-max(hy, 0.0) / 900.0);
        let k = clamp(dens * 0.92, 0.0, 1.0);
        lit = lit * (1.0 - k) + f.colour.rgb * flick(f32(i)) * k * (0.12 * exp(-max(hy, 0.0) / 110.0) + 0.006);
        hidden = 1.0 - (1.0 - hidden) * (1.0 - k);
        // Flames over the roof, licking up into it.
        let fl = fbm(vec2<f32>(rr * 0.12 + f32(i) * 5.0, hy * 0.06 - t * 2.2));
        let flame = smoothstep(r * 0.9, 0.0, rr) * smoothstep(0.35 + max(hy, 0.0) / 40.0, 0.2, fl) * smoothstep(-2.0, 1.0, hy) * step(hy, 30.0);
        lit += mix(vec3<f32>(1.0, 0.22, 0.03), vec3<f32>(1.0, 0.55, 0.15), fl) * flame * 2.5;
    }
    return vec4<f32>(lit, hidden);
}

// Flak: shells bursting high over the city, a flash and a puff each.
fn flak(ro: vec3<f32>, d: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    var c = base;
    let t = frame.eye.w;
    for (var k = 0; k < 26; k++) {
        let kf = f32(k);
        let period = 1.8 + hash1(kf * 1.7) * 2.6;
        let cyc = (t + hash1(kf * 3.3) * period) / period;
        let age = fract(cyc) * period;
        let sk = kf * 13.1 + floor(cyc) * 7.7;
        let away = normalize(anchor().xz - frame.eye.xz + vec2<f32>(1e-3, 0.0));
        let q = anchor().xz + vec2<f32>(-away.y, away.x) * (hash1(sk) - 0.5) * 2600.0 + away * (hash1(sk + 2.0) - 0.2) * 1800.0;
        let at = vec3<f32>(q.x, anchor().y + 260.0 + hash1(sk + 1.0) * 380.0, q.y);
        let v = at - ro;
        let s = dot(v, d);
        if s < 0.0 {
            continue;
        }
        let dist = length(v - d * s);
        let flash = exp(-age * 7.0);
        let r = 5.0 + age * 3.0;
        let puff = smoothstep(r, r * 0.3, dist) * exp(-age * 0.5) * 0.75;
        c = mix(c, vec3<f32>(0.006, 0.005, 0.005) + FIRE * 0.01, puff);
        c += vec3<f32>(1.0, 0.85, 0.6) * flash * (exp(-dist * dist / 30.0) * 40.0 + 6000.0 / (dist * dist + 1600.0));
    }
    return c;
}

// The barrage balloons: the nearest hit along d (x: distance, or -1) and its normal.
fn ellipsoid(o: vec3<f32>, d: vec3<f32>, r: vec3<f32>) -> vec4<f32> {
    let oo = o / r;
    let dd = d / r;
    let a = dot(dd, dd);
    let b = dot(oo, dd);
    let c = dot(oo, oo) - 1.0;
    let h = b * b - a * c;
    if h < 0.0 {
        return vec4<f32>(-1.0);
    }
    let s = (-b - sqrt(h)) / a;
    if s < 0.0 {
        return vec4<f32>(-1.0);
    }
    let p = o + d * s;
    return vec4<f32>(s, normalize(p / (r * r)));
}
fn balloons(ro: vec3<f32>, d: vec3<f32>) -> vec4<f32> {
    var best = vec4<f32>(1e9, 0.0, 0.0, 0.0);
    let t = frame.eye.w;
    let to_anchor = anchor().xz - frame.eye.xz;
    let away = normalize(to_anchor + vec2<f32>(1e-3, 0.0));
    let gap = length(to_anchor);
    for (var k = 0; k < 9; k++) {
        let kf = f32(k);
        let q = frame.eye.xz + away * gap * (0.35 + hash1(kf * 8.1) * 0.9) + vec2<f32>(-away.y, away.x) * (hash1(kf * 5.3) - 0.5) * gap * 1.3;
        let c = vec3<f32>(q.x, anchor().y + 150.0 + hash1(kf * 2.9) * 170.0 + sin(t * 0.3 + kf) * 2.0, q.y);
        let yaw = atan2(away.x, away.y) + 1.25 + hash1(kf * 4.4) * 0.6 + sin(t * 0.05 + kf) * 0.1;
        let cs = cos(yaw);
        let sn = sin(yaw);
        let o0 = ro - c;
        let o = vec3<f32>(cs * o0.x - sn * o0.z, o0.y, sn * o0.x + cs * o0.z);
        let dl = vec3<f32>(cs * d.x - sn * d.z, d.y, sn * d.x + cs * d.z);
        var hits = array<vec4<f32>, 4>(
            ellipsoid(o, dl, vec3<f32>(7.0, 7.0, 16.0)),
            ellipsoid(o - vec3<f32>(0.0, 3.5, 11.0), dl, vec3<f32>(0.5, 3.8, 3.8)),
            ellipsoid(o - vec3<f32>(3.6, -2.2, 11.0), dl, vec3<f32>(3.8, 0.5, 3.8)),
            ellipsoid(o - vec3<f32>(-3.6, -2.2, 11.0), dl, vec3<f32>(3.8, 0.5, 3.8)),
        );
        for (var j = 0; j < 4; j++) {
            let h = hits[j];
            if h.x > 0.0 && h.x < best.x {
                let n = h.yzw;
                best = vec4<f32>(h.x, cs * n.x + sn * n.z, n.y, -sn * n.x + cs * n.z);
            }
        }
        // Its cable down to the ground, a hair against the glow.
        let w = o0;
        let bd = d.y;
        let den = max(1.0 - bd * bd, 1e-4);
        let s = (bd * w.y - dot(d, w)) / den;
        let cq = ro + d * s - c;
        if s > 0.0 && cq.y < -6.0 && length(cq.xz) < s * 0.0007 && s < best.x {
            best = vec4<f32>(s, 0.0, 0.0, 0.0);
        }
    }
    return best;
}

// The cloud deck over the city: its cover (w) and its light (rgb).
fn clouds(ro: vec3<f32>, d: vec3<f32>) -> vec4<f32> {
    if d.y < 0.01 {
        return vec4<f32>(0.0);
    }
    let high = 760.0;
    let s = (high - ro.y) / d.y;
    let q = ro + d * s;
    let t = frame.eye.w;
    let n = fbm(q.xz * 0.0016 + vec2<f32>(t * 0.006, t * 0.002));
    let cover = smoothstep(0.42, 0.75, n) * exp(-s / 9000.0) * 0.7;
    var light = vec3<f32>(0.004, 0.005, 0.009);
    let a = anchor();
    let near_fire = exp(-length(q.xz - a.xz) / 2200.0);
    if frame.tone.w < 2.5 {
        light += mix(FIRE * 0.05 * near_fire * near_fire * near_fire * (0.2 + 1.5 * n * n), vec3<f32>(0.10, 0.05, 0.08) * near_fire, victory());
    } else {
        light += cloud_light(q, n, near_fire);
    }
    let count = beam_count();
    for (var k = 0; k < count; k++) {
        let p = beam_at(f32(k));
        let b = beam_dir(f32(k));
        let hit = p + b * ((high - p.y) / max(b.y, 0.05));
        let r = 30.0 + length(hit - p) * 0.012;
        light += BEAM * exp(-dot(hit.xz - q.xz, hit.xz - q.xz) / (r * r)) * 0.9 * beam_fade();
    }
    return vec4<f32>(light * (0.5 + n), cover);
}

// The fireworks of VE night: one burst's middle, its age since it burst
// (seconds, negative while the rocket climbs), its colour and its size.
struct Burst {
    at: vec3<f32>,
    site: vec3<f32>,
    e: f32,
    climb: f32,
    colour: vec3<f32>,
    size: f32,
}
const FW: i32 = 18;
fn burst(kf: f32) -> Burst {
    var b: Burst;
    let t = frame.eye.w;
    let period = 3.2 + hash1(kf * 1.9) * 2.4;
    let cyc = (t + hash1(kf * 4.3) * period) / period;
    let age = fract(cyc) * period;
    let sk = kf * 11.3 + floor(cyc) * 5.9;
    let side = normalize(vec3<f32>(frame.right.x, 0.0, frame.right.z) + vec3<f32>(1e-4, 0.0, 0.0));
    let back = vec3<f32>(-side.z, 0.0, side.x);
    b.site = anchor() + side * (hash1(sk) - 0.5) * 1100.0 + back * (hash1(sk + 1.0) - 0.4) * 700.0;
    b.at = b.site + vec3<f32>(0.0, 220.0 + hash1(sk + 2.0) * 220.0, 0.0);
    b.climb = 1.2;
    b.e = age - b.climb;
    let which = hash1(sk + 3.0);
    if which < 0.2 {
        b.colour = vec3<f32>(1.0, 0.18, 0.12);
    } else if which < 0.4 {
        b.colour = vec3<f32>(1.0, 0.95, 0.85);
    } else if which < 0.6 {
        b.colour = vec3<f32>(0.25, 0.4, 1.0);
    } else if which < 0.8 {
        b.colour = vec3<f32>(1.0, 0.7, 0.25);
    } else {
        b.colour = vec3<f32>(0.4, 1.0, 0.45);
    }
    b.size = 75.0 + hash1(sk + 4.0) * 70.0;
    return b;
}

// A stroke from a to b seen along d from ro: how near the ray comes, as
// an angle.
fn seen_seg(ro: vec3<f32>, d: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {
    let pa = a - ro;
    let pb = b - ro;
    let qa = pa / max(dot(pa, d), 1.0);
    let qb = pb / max(dot(pb, d), 1.0);
    let ua = qa - d * dot(qa, d);
    let ub = qb - d * dot(qb, d);
    let ba = ub - ua;
    let h = clamp(dot(-ua, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
    return length(ua + ba * h);
}

fn fireworks(ro: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let t = frame.eye.w;
    for (var k = 0; k < FW; k++) {
        let b = burst(f32(k));
        let v = b.at - ro;
        let s = dot(v, d);
        if s < 50.0 {
            continue;
        }
        if b.e < 0.0 {
            // The rocket climbing: a spark and its trail.
            let f = (b.e + b.climb) / b.climb;
            let head = mix(b.site, b.at, pow(f, 0.6));
            let tail = mix(b.site, b.at, pow(max(f - 0.15, 0.0), 0.6));
            let a = seen_seg(ro, d, tail, head);
            sum += vec3<f32>(1.0, 0.8, 0.5) * exp(-a * a / 2.0e-6) * 1.5;
            continue;
        }
        if b.e > 3.0 {
            continue;
        }
        let grow = b.size * (1.0 - exp(-b.e * 2.2));
        let dist = length(v - d * s);
        if dist > grow * 1.3 + 40.0 {
            continue;
        }
        let fade = pow(1.0 - b.e / 3.0, 1.6);
        // The flash of the burst lights the smoke round it.
        sum += b.colour * exp(-b.e * 5.0) * 6.0 / (dist * dist / (grow * grow * 0.15 + 100.0) + 1.0) * smoothstep(grow * 1.3 + 40.0, grow * 0.4, dist);
        let drop = vec3<f32>(0.0, -3.5 * b.e * b.e, 0.0);
        let prev = b.size * (1.0 - exp(-max(b.e - 0.18, 0.0) * 2.2));
        for (var j = 0; j < 44; j++) {
            let jf = f32(j);
            let z = 1.0 - (jf + 0.5) / 22.0;
            let rho = sqrt(max(1.0 - z * z, 0.0));
            let phi = jf * 2.39996 + f32(k);
            let dir = vec3<f32>(rho * cos(phi), z, rho * sin(phi));
            let a = seen_seg(ro, d, b.at + dir * prev + drop * 0.8, b.at + dir * grow + drop);
            let twinkle = 0.6 + 0.4 * sin(t * 30.0 + jf * 7.0);
            sum += mix(b.colour, vec3<f32>(1.0), 0.3) * exp(-a * a / 5.0e-6) * fade * twinkle * 3.5;
        }
    }
    return sum;
}

// The sky towards d, before the war's lights.
fn sky(d: vec3<f32>) -> vec3<f32> {
    let high = smoothstep(0.0, 0.8, d.y);
    let band = exp(-max(d.y, 0.0) * 4.0);
    let to = normalize(anchor().xz - frame.eye.xz + vec2<f32>(1e-3, 0.0));
    let toward = 0.4 + 0.6 * max(dot(normalize(d.xz + vec2<f32>(1e-5, 0.0)), to), 0.0);
    if frame.tone.w > 2.5 {
        return late_sky(d, band, high, toward);
    }
    let burning = vec3<f32>(0.002, 0.002, 0.005) * (1.0 - band) + FIRE * 0.09 * band * band * toward;
    let free = vec3<f32>(0.004, 0.004, 0.010) + (vec3<f32>(0.30, 0.12, 0.10) * 0.12 * band) * toward;
    return mix(burning, free, victory());
}

// The war's lights over what is `most` along d (`base` the colour there).
fn war(ro: vec3<f32>, d: vec3<f32>, most: f32, base: vec3<f32>) -> vec3<f32> {
    if frame.tone.w < 0.5 {
        return base;
    }
    var c = base;
    if burns() > 0.5 {
        c += fire_scatter(ro, d, most) * (1.0 - 0.6 * storm());
        let sm = smoke(ro, d, most);
        c = c * (1.0 - sm.w) + sm.rgb + frame.fog.rgb * 0.3 * sm.w;
    }
    if storm() > 0.5 {
        let col = column(ro, d, most);
        c = c * (1.0 - col.w) + col.rgb;
        c += embers(ro, d, most);
    }
    if fall() > 0.5 {
        c += rockets(ro, d, most);
    }
    c += searchlights(ro, d, most);
    return c;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let kind = in.b.x;
    let n = normalize(in.normal);
    let to = in.world - frame.eye.xyz;
    let dist = length(to);
    var s: Surface;
    var lamps = in.light;
    if kind > 6.5 {
        // A lamp seen from afar: round, brightest in its middle.
        let r = 1.0 - dot(in.a.xy, in.a.xy);
        s.albedo = vec3<f32>(0.0);
        s.glow = in.light * max(r, 0.0) * max(r, 0.0) * 3.0 * lampk();
        s.shine = 0.0;
        lamps = vec3<f32>(0.0);
    } else if kind > 5.5 {
        s.albedo = vec3<f32>(0.0);
        s.glow = water(in);
        s.shine = 0.0;
        lamps = vec3<f32>(0.0);
    } else if kind < 0.5 {
        s = ground(in);
        if burns() > 0.5 && in.b.z <= 0.0 {
            s.glow += fire_wet(in.world);
        }
    } else if kind < 1.5 {
        if fall() > 0.5 && (in.b.y < 9.5 || in.b.y > 10.5) {
            // A broken top: the walls stand ragged, the roof is gone.
            let notch = pow(hash1(floor(in.a.x / 3.2) * 1.7 + in.a.z * 91.0), 2.0) * min(in.a.w * 0.5, 9.0);
            if n.y > 0.9 || in.a.y > in.a.w - notch - 0.05 {
                discard;
            }
        }
        s = building(in);
        if burns() > 0.5 {
            s = blackout(in, s);
            if fall() > 0.5 {
                // Bare, scorched masonry, pale enough for the fires to find.
                s.albedo = s.albedo * 1.2 + vec3<f32>(0.035, 0.032, 0.03) * (0.6 + 0.8 * value_noise(in.world.xz * 0.3 + in.world.y * 0.4));
            }
        }
        lamps = vec3<f32>(0.0);
    } else if kind < 2.5 {
        s.albedo = in.light;
        s.glow = vec3<f32>(0.0);
        s.shine = 0.0;
        lamps = in.a.xyz;
    } else {
        s.albedo = vec3<f32>(0.0);
        s.glow = in.light * mix(1.0, lampk(), 1.0 - victory());
        s.shine = 0.0;
        lamps = vec3<f32>(0.0);
    }
    if lit39() > 0.5 {
        // The lights going out, district by district, towards the eye.
        let jitter = select(0.0, hash1(in.a.z * 3.3) * 160.0, kind > 0.5 && kind < 1.5);
        let on = on39(in.world, jitter);
        if kind > 0.5 && kind < 1.5 {
            if on < 1.0 {
                let dark = blackout(in, s);
                s.glow = mix(dark.glow, s.glow, on);
            }
        } else {
            s.glow *= on;
        }
        lamps *= on;
        let skin = in.b.y;
        if kind > 0.5 && kind < 1.5 && ((skin > 6.5 && skin < 8.5) || (skin > 12.5 && skin < 15.5)) {
            // A shop's sign in 1939: a plain lit board.
            s.glow = SODIUM * 0.5 * on * step(0.01, dot(s.glow, vec3<f32>(1.0)));
        }
        // No neon in 1939: every light a bulb or a sodium lamp.
        let warm = vec3<f32>(1.0, 0.68, 0.36);
        s.glow = dot(s.glow, vec3<f32>(0.3, 0.5, 0.2)) * warm * 1.25;
        lamps = dot(lamps, vec3<f32>(0.3, 0.5, 0.2)) * warm * 1.25;
    }
    let sky_light = vec3<f32>(0.010, 0.010, 0.022) * frame.tone.z * (0.6 + 0.4 * n.y) * (1.0 + 6.0 * lit39());
    var colour = s.albedo * (sky_light + lamps * frame.tone.y) + s.glow;
    if frame.tone.w > 0.5 {
        colour += s.albedo * fires(in.world, n) * (1.0 + 4.0 * s.shine) * select(1.0, 0.15, kind > 1.5 && kind < 2.5);
    }
    if storm() > 0.5 {
        // The whole city burning round: lit orange from below.
        let low = exp(-max(in.world.y - anchor().y, 0.0) / 90.0);
        colour += s.albedo * FIRE * (0.15 + 0.6 * low) * (0.55 + 0.45 * max(-n.y, 0.0) + 0.3 * (1.0 - abs(n.y))) * (1.0 + 2.0 * s.shine) * (0.85 + 0.15 * flick(3.0));
    }
    if fall() > 0.5 {
        // The guns' flashes on everything that faces the sky.
        colour += s.albedo * vec3<f32>(1.0, 0.82, 0.62) * artillery() * (0.3 + 0.7 * max(n.y, 0.0) + 0.4 * max(dot(n.xz, -guns_way()), 0.0));
    }
    let mid = max((in.world.y + frame.eye.y) * 0.5, 0.0);
    let drift = mix(1.0, 0.5 + 1.0 * value_noise(in.world.xz * 0.012 + vec2<f32>(frame.eye.w * 0.08, 0.0)), burns());
    let haze = 1.0 - exp(-haze_depth(dist, mid, in.world.y - frame.eye.y) * frame.fog.w * drift);
    colour = mix(colour, frame.fog.rgb, haze);
    colour = war(frame.eye.xyz, to / max(dist, 1e-4), dist, colour);
    return vec4<f32>(colour, 1.0);
}

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex
fn sky_vs(@builtin(vertex_index) i: u32) -> SkyOut {
    var out: SkyOut;
    // At the far plane (depth 0: the depth runs backwards).
    out.clip = fullscreen(i);
    out.at = out.clip.xy;
    return out;
}

@fragment
fn sky_fs(in: SkyOut) -> @location(0) vec4<f32> {
    let d = normalize(
        frame.fwd.xyz + frame.right.xyz * in.at.x * frame.right.w + frame.up.xyz * in.at.y * frame.up.w,
    );
    let ro = frame.eye.xyz;
    let high = smoothstep(0.0, 0.5, d.y);
    var colour = sky(d);
    // A few stars above the glow.
    let cell = floor(d.xz / (abs(d.y) + 0.4) * 220.0);
    let star = step(0.9985, hash2(cell)) * high * high;
    colour += vec3<f32>(0.5, 0.6, 0.9) * star * (1.0 - 0.6 * victory()) * (1.0 - blitz() - storm() - 0.6 * fall());
    if frame.tone.w > 0.5 {
        if blitz() > 0.5 {
            // A bomber's moon.
            let moon = normalize(vec3<f32>(-0.55, 0.32, -0.75));
            let m = dot(d, moon);
            colour += vec3<f32>(1.0, 0.95, 0.8) * (smoothstep(0.99985, 0.99992, m) * 2.0 + pow(max(m, 0.0), 900.0) * 0.15);
        }
        let cl = clouds(ro, d);
        colour = mix(colour, cl.rgb, cl.w);
        if blitz() > 0.5 {
            colour = flak(ro, d, colour);
        } else if victory() > 0.5 {
            colour += fireworks(ro, d);
        }
        if blitz() > 0.5 {
            let b = balloons(ro, d);
            if b.x < 1e8 {
                let n = b.yzw;
                let fire_under = FIRE * 0.05 * max(-n.y, 0.0);
                let rim = vec3<f32>(0.6, 0.7, 0.9) * pow(1.0 - abs(dot(n, d)), 3.0) * 0.012 * step(0.5, length(n));
                colour = vec3<f32>(0.012, 0.011, 0.012) + fire_under + rim;
            }
        }
        colour = war(ro, d, 3000.0, colour);
    }
    return vec4<f32>(colour, 1.0);
}

// ---- 1939, 1943, 1945 ---------------------------------------------------

// 1939: whether the lights at p are still on: each district goes dark as
// the blackout's edge (tone.x metres off the eye) passes it.
fn on39(p: vec3<f32>, jitter: f32) -> f32 {
    let cell = floor(p.xz / 240.0);
    let c = (cell + 0.5) * 240.0;
    let r = length(c - frame.eye.xz) + (hash2(cell) - 0.5) * 700.0 + jitter;
    return smoothstep(r - 15.0, r + 15.0, frame.tone.x);
}
// 1939: how much of the city's glow is left.
fn glow39() -> f32 {
    return clamp(frame.tone.x / 3500.0, 0.0, 1.0);
}
// 1939: the one searchlight, testing the sky once the city is dark.
fn beam_fade() -> f32 {
    return select(1.0, smoothstep(700.0, -150.0, frame.tone.x), lit39() > 0.5);
}

// 1943: how much of a district is burning, round the storm's heart.
fn district(p: vec3<f32>) -> f32 {
    if storm() < 0.5 {
        return 0.0;
    }
    let near = exp(-length(p.xz - anchor().xz) / 1400.0);
    let n = fbm(p.xz * 0.005 + vec2<f32>(7.0, 3.0));
    return smoothstep(0.6 - 0.18 * near, 0.64 - 0.18 * near, n);
}

// 1945: the way to the guns, from the city (xz).
fn guns_way() -> vec2<f32> {
    let w = normalize(anchor().xz - frame.eye.xz + vec2<f32>(1e-3, 0.0));
    return vec2<f32>(w.x * 0.95 - w.y * 0.31, w.x * 0.31 + w.y * 0.95);
}
// One gun's flash: its age (seconds) and its bearing off the guns' way.
fn gun(k: f32) -> vec2<f32> {
    let t = frame.eye.w;
    let period = 0.8 + hash1(k * 1.7) * 2.4;
    let cyc = (t + hash1(k * 3.1) * period) / period;
    return vec2<f32>(fract(cyc) * period, (hash1(k * 5.3 + floor(cyc) * 1.9) - 0.5) * 2.4);
}
// The guns' light over the whole city, now.
fn artillery() -> f32 {
    var sum = 0.0;
    for (var k = 0; k < 9; k++) {
        let g = gun(f32(k));
        sum += exp(-g.x * 6.0) * (0.4 + 0.6 * hash1(f32(k) * 9.1));
    }
    return sum * 0.35;
}
// The flashes along the horizon towards d.
fn sky_flash(d: vec3<f32>) -> f32 {
    let w = guns_way();
    let base = atan2(w.y, w.x);
    let dh = normalize(d.xz + vec2<f32>(1e-5, 0.0));
    var sum = 0.0;
    for (var k = 0; k < 9; k++) {
        let g = gun(f32(k));
        let a = base + g.y;
        let c = dot(dh, vec2<f32>(cos(a), sin(a)));
        sum += exp(-g.x * 6.0) * (exp(-(1.0 - c) * 60.0) * 2.0 + exp(-(1.0 - c) * 6.0) * 0.3);
    }
    return sum;
}

// The sky of the late nights, before their lights.
fn late_sky(d: vec3<f32>, band: f32, high: f32, toward: f32) -> vec3<f32> {
    let dark = vec3<f32>(0.0025, 0.003, 0.0075) * (1.0 - band) + vec3<f32>(0.005, 0.0055, 0.010) * band;
    if lit39() > 0.5 {
        return dark + vec3<f32>(0.30, 0.17, 0.08) * 0.09 * band * band * (0.08 + 0.92 * glow39()) * (0.5 + 0.5 * toward);
    }
    if storm() > 0.5 {
        return vec3<f32>(0.006, 0.0025, 0.0015) + FIRE * (0.16 * band * band + 0.008 * (1.0 - high)) * (0.5 + 0.5 * toward);
    }
    let flash = sky_flash(d) * band * band;
    return dark + FIRE * 0.035 * band * band * toward + vec3<f32>(1.0, 0.72, 0.48) * flash * 0.12;
}

// The cloud deck's light on the late nights.
fn cloud_light(q: vec3<f32>, n: f32, near_fire: f32) -> vec3<f32> {
    if lit39() > 0.5 {
        return vec3<f32>(0.30, 0.17, 0.08) * 0.05 * near_fire * glow39();
    }
    if storm() > 0.5 {
        return FIRE * (0.08 * near_fire + 0.01) * (0.3 + n);
    }
    return FIRE * 0.015 * near_fire + vec3<f32>(1.0, 0.8, 0.6) * artillery() * 0.025;
}

// 1943: the firestorm's column over the centre: what it hides (w) and its
// light (rgb), marched along d as far as `most`.
fn column(ro: vec3<f32>, d: vec3<f32>, most: f32) -> vec4<f32> {
    let a = anchor();
    let big = 1500.0;
    let o = ro.xz - a.xz;
    let dd = d.xz;
    let qa = max(dot(dd, dd), 1e-6);
    let qb = dot(o, dd);
    let qc = dot(o, o) - big * big;
    let h = qb * qb - qa * qc;
    if h < 0.0 {
        return vec4<f32>(0.0);
    }
    let sq = sqrt(h);
    let s0 = max((-qb - sq) / qa, 0.0);
    let s1 = min(min((-qb + sq) / qa, most), 9000.0);
    if s1 <= s0 {
        return vec4<f32>(0.0);
    }
    let t = frame.eye.w;
    let count = 30;
    let step_len = (s1 - s0) / f32(count);
    var s = s0 + step_len * hash2(d.xy * 913.0 + vec2<f32>(d.z * 71.0, t));
    var lit = vec3<f32>(0.0);
    var trans = 1.0;
    for (var i = 0; i < count; i++) {
        let q = ro + d * s;
        let hgt = q.y - a.y;
        if hgt > -10.0 && hgt < 4800.0 {
            let rel = q.xz - a.xz;
            let rad = 130.0 + max(hgt, 0.0) * 0.09 + hgt * hgt * 0.00003;
            let nz = fbm(rel * 0.0022 + vec2<f32>(hgt * 0.0021 - t * 0.09, -hgt * 0.0012 + t * 0.03));
            let rr = length(rel) + (nz - 0.5) * rad * 0.9;
            let dens = smoothstep(rad, rad * 0.6, rr) * smoothstep(-10.0, 50.0, hgt) * (1.0 - smoothstep(3200.0, 4800.0, hgt));
            let k = 1.0 - exp(-dens * step_len * 0.012);
            let heat = exp(-max(hgt, 0.0) / 260.0) * smoothstep(rad, rad * 0.15, rr);
            let flame = smoothstep(0.5, 0.8, nz + heat * 0.5 - max(hgt, 0.0) / 900.0) * heat;
            // Smoke lit from the fire under it, darker the higher, its edges darkest.
            let under = FIRE * (0.012 + 0.7 * exp(-max(hgt, 0.0) / 600.0)) * (0.2 + 1.3 * nz * nz);
            let colour = under + mix(FIRE, vec3<f32>(1.0, 0.62, 0.22), nz) * flame * 1.6;
            lit += trans * k * colour;
            trans *= 1.0 - k;
        }
        s += step_len;
    }
    return vec4<f32>(lit, 1.0 - trans);
}

// 1943: sparks and embers on the storm wind, swept in towards the fire.
fn embers(ro: vec3<f32>, d: vec3<f32>, most: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let t = frame.eye.w;
    let a = anchor();
    for (var k = 0; k < 140; k++) {
        let kf = f32(k);
        let life = 3.0 + hash1(kf * 1.3) * 3.5;
        let cyc = (t + hash1(kf * 2.7) * life) / life;
        let age = fract(cyc) * life;
        let sk = kf * 7.3 + floor(cyc) * 3.1;
        let ang = hash1(sk) * 6.283;
        var origin: vec3<f32>;
        if k < 110 {
            // Round the eye, out to a couple of hundred metres.
            let r = 6.0 + pow(hash1(sk + 1.0), 1.5) * 220.0;
            origin = vec3<f32>(ro.x + cos(ang) * r, a.y + hash1(sk + 2.0) * 190.0, ro.z + sin(ang) * r);
        } else {
            let r = 200.0 + hash1(sk + 1.0) * 500.0;
            origin = vec3<f32>(a.x + cos(ang) * r, a.y + hash1(sk + 2.0) * 300.0, a.z + sin(ang) * r);
        }
        let to = normalize(a.xz - origin.xz + vec2<f32>(1e-3, 0.0));
        let wind = to * (10.0 + 12.0 * hash1(sk + 3.0));
        let rise = 2.0 + 6.0 * hash1(sk + 4.0);
        let wob = vec3<f32>(sin(age * 2.3 + kf), sin(age * 3.1 + kf * 0.7) * 0.6, cos(age * 1.9 + kf * 1.7)) * 2.0;
        let vel = vec3<f32>(wind.x, rise, wind.y);
        let p = origin + vel * age + wob;
        let v = p - ro;
        let s = dot(v, d);
        if s < 0.5 || s > most {
            continue;
        }
        let p0 = p - vel * 0.07;
        let off = seen_seg(ro, d, p0, p);
        let w = 0.0011 + 0.09 / s;
        let fade = smoothstep(0.0, 0.4, age) * smoothstep(life, life * 0.5, age);
        let twinkle = 0.6 + 0.4 * sin(t * 23.0 + kf * 5.0);
        sum += mix(vec3<f32>(1.0, 0.45, 0.12), vec3<f32>(1.0, 0.8, 0.45), hash1(sk + 5.0)) * exp(-off * off / (w * w)) * fade * twinkle * (1.2 + 2.5 * hash1(sk + 6.0));
    }
    return sum;
}

// 1945: a rocket's arc from where it was fired to where it falls.
fn arc(start: vec2<f32>, end: vec2<f32>, y0: f32, apex: f32, u: f32) -> vec3<f32> {
    let q = mix(start, end, u);
    return vec3<f32>(q.x, y0 + 4.0 * apex * u * (1.0 - u), q.y);
}
// 1945: salvoes of rockets streaking over from the east, and where they land.
fn rockets(ro: vec3<f32>, d: vec3<f32>, most: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let t = frame.eye.w;
    let a = anchor();
    let way = guns_way();
    let side = vec2<f32>(-way.y, way.x);
    for (var k = 0; k < 16; k++) {
        let kf = f32(k);
        let salvo = floor(kf / 8.0);
        let period = 6.5 + salvo * 2.1;
        let cyc = (t + 2.0 + salvo * 3.3 + hash1(kf * 1.1) * 0.7) / period;
        let age = fract(cyc) * period;
        let sk = salvo * 17.0 + floor(cyc) * 5.3;
        let dur = 4.2 + hash1(kf * 2.3) * 0.6;
        let start = a.xz + way * (3000.0 + hash1(sk) * 600.0) + side * ((hash1(sk + 1.0) - 0.5) * 1400.0 + (kf - salvo * 8.0) * 30.0);
        let lr = select(-1.0, 1.0, hash1(sk + 4.0) > 0.5);
        let to = mix(a.xz, frame.eye.xz, 0.1 + 0.5 * hash1(sk + 2.0)) + side * lr * (700.0 + hash1(kf * 3.7 + sk) * 900.0);
        let apex = 650.0 + hash1(sk + 3.0) * 300.0;
        if age < dur {
            let u = age / dur;
            let head = arc(start, to, a.y, apex, u);
            if dot(head - ro, d) < 1.0 || length(head - ro) > most {
                continue;
            }
            let tail = arc(start, to, a.y, apex, max(u - 0.05, 0.0));
            let smoke = arc(start, to, a.y, apex, max(u - 0.22, 0.0));
            let o1 = seen_seg(ro, d, tail, head);
            let o2 = seen_seg(ro, d, smoke, tail);
            sum += vec3<f32>(1.0, 0.78, 0.5) * (exp(-o1 * o1 / 4.0e-7) * 1.8 + exp(-o2 * o2 / 1.5e-6) * 0.12);
        } else if age < dur + 0.6 {
            // Where it falls: a flash behind the roofs.
            let at = vec3<f32>(to.x, a.y + 20.0, to.y);
            let v = at - ro;
            let s = dot(v, d);
            if s > 0.0 && s < most + 200.0 {
                let off = length(v - d * s);
                sum += vec3<f32>(1.0, 0.7, 0.4) * exp(-(age - dur) * 7.0) * 9000.0 / (off * off + 4000.0);
            }
        }
    }
    return sum;
}
