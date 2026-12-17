// The fractal sky, hyper-surf's (its six families and their colouring are
// its own maths, kept as they are; the painting is ours). The sky depends
// only on the direction and these numbers, so it is painted into a map of
// every direction (longitude across, latitude down) a band a frame, and
// the scene shows the map wherever nothing nearer than the haze's end was
// met: its cost a frame is one band whatever the fractal costs.

struct Sky {
    // a, b, c, d of the cosine palette; each `w` carries one more number.
    palette_a: vec4<f32>, // w: how bright the folds' edges burn
    palette_b: vec4<f32>, // w: the hue's swing round the world's, turns
    palette_c: vec4<f32>, // w: the fractals' slow morph, turns
    palette_d: vec4<f32>, // w: the drift through them, turns
    horizon: vec4<f32>,   // rgb: the horizon (and fog) colour; w: the speed zoom
    sun: vec4<f32>,       // xyz: toward the sun
    sun_color: vec4<f32>, // rgb: its glow
    travel: vec4<f32>,    // xyz: the way the player travels (or zero)
    shape_a: vec4<f32>,   // the first fractal's parameters, 0 to 1
    shape_b: vec4<f32>,   // the second's, fading out
    layers: vec4<f32>,    // x: first family, y: second family, z: second's weight
}

@group(0) @binding(0) var<uniform> sky: Sky;

const TAU: f32 = 6.28318530718;
const PI: f32 = 3.14159265359;

// What a fractal hands the palette: where on it (`t`), how lit its edges
// are (`glow`), and how much of the palette's colour shows (`body`).
struct Ink {
    t: f32,
    glow: f32,
    body: f32,
}

fn palette(t: f32) -> vec3<f32> {
    return max(
        sky.palette_a.rgb + sky.palette_b.rgb * cos(TAU * (sky.palette_c.rgb * t + sky.palette_d.rgb)),
        vec3<f32>(0.0),
    );
}

fn rot2(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, s, -s, c);
}

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return cmul(a, vec2<f32>(b.x, -b.y)) / max(dot(b, b), 1e-9);
}

// A smooth, loop-free value of a turn: sin and cos of it.
fn circle(turns: f32) -> vec2<f32> {
    let a = TAU * fract(turns);
    return vec2<f32>(cos(a), sin(a));
}

// The dome as a disk: stereographic from the nadir, the zenith at the
// centre and the horizon on the unit circle. Below the horizon is the
// mirror of above. Conformal: shapes keep their angles everywhere.
fn dome(d: vec3<f32>) -> vec2<f32> {
    return d.xz / (1.0 + abs(d.y));
}

// ---------------------------------------------------------------------
// Hash and noise, for the warped field.

fn pcg3d(seed: vec3<u32>) -> vec3<u32> {
    var v = seed * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v;
}

fn lattice(cell: vec3<f32>) -> f32 {
    return f32(pcg3d(bitcast<vec3<u32>>(vec3<i32>(cell))).x >> 8u) * (1.0 / 16777216.0);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(lattice(i), lattice(i + vec3<f32>(1.0, 0.0, 0.0)), u.x);
    let b = mix(lattice(i + vec3<f32>(0.0, 1.0, 0.0)), lattice(i + vec3<f32>(1.0, 1.0, 0.0)), u.x);
    let c = mix(lattice(i + vec3<f32>(0.0, 0.0, 1.0)), lattice(i + vec3<f32>(1.0, 0.0, 1.0)), u.x);
    let e = mix(lattice(i + vec3<f32>(0.0, 1.0, 1.0)), lattice(i + vec3<f32>(1.0, 1.0, 1.0)), u.x);
    return mix(mix(a, b, u.y), mix(c, e, u.y), u.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    var sum = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        sum += amplitude * noise(q);
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 4.1);
        amplitude *= 0.5;
    }
    return sum;
}

// ---------------------------------------------------------------------
// The families.

// A hyperbolic {p, q} tiling of the Poincaré disk laid on the dome, its
// rim at the horizon, translated along a slow loop so the tiles stream out
// of the zenith and pour toward the horizon.
fn hyperbolic(d: vec3<f32>, s: vec4<f32>) -> Ink {
    let q = 3.0 + floor(s.y * 2.99);
    let p = select(5.0 + floor(s.x * 3.99), 7.0 + floor(s.x * 2.99), q < 3.5);
    let pa = PI / p;
    let sa = sin(pa);
    let cb = cos(PI / q);
    let r = sa / sqrt(cb * cb - sa * sa);
    let centre = vec2<f32>(sqrt(1.0 + r * r), 0.0);
    var z = dome(d);
    // The flow: a Möbius translation by a point circling inside the disk,
    // and a slow turn.
    let a = circle(sky.palette_c.w) * (0.25 + 0.3 * s.z) * vec2<f32>(1.0, 0.8);
    z = cdiv(z - a, vec2<f32>(1.0, 0.0) - cmul(vec2<f32>(a.x, -a.y), z));
    z = rot2(TAU * sky.palette_d.w) * z;
    var inversions = 0.0;
    var scale = 1.0;
    for (var i = 0; i < 40; i++) {
        // Into the sector [0, pa] by turns and one mirror.
        let angle = atan2(z.y, z.x);
        let folded = abs(angle - 2.0 * pa * round(angle / (2.0 * pa)));
        z = length(z) * vec2<f32>(cos(folded), sin(folded));
        let w = z - centre;
        let w2 = dot(w, w);
        if w2 >= r * r {
            break;
        }
        z = centre + w * (r * r / w2);
        scale *= r * r / w2;
        inversions += 1.0;
    }
    // Distance to the tile's edge and to its mirror lines, on the dome.
    let edge = (length(z - centre) - r) / scale;
    let spoke = abs(z.y) / scale;
    let inner = length(z) / (centre.x - r);
    // Rings round each tile's centre, its colour stepping out by them.
    let rings = 3.0;
    let ring = abs(fract(inner * rings) - 0.5) * (centre.x - r) / (rings * scale);
    let glow = exp(-edge * 260.0)
        + 0.35 * exp(-spoke * 500.0) * (1.0 - inner)
        + 0.45 * exp(-ring * 420.0) * (1.0 - inner * 0.5);
    let t = inversions * 0.5 + 0.12 * floor(inner * rings) + 0.08 * s.w * inversions;
    return Ink(t, glow, 0.55 + 0.45 * smoothstep(1.0, 0.2, inner));
}

// A mandala: the dome folded into sectors round the zenith, then folded,
// turned and grown again and again (a kaleidoscopic IFS).
fn kaleidoscope(d: vec3<f32>, s: vec4<f32>) -> Ink {
    var z = dome(d) * (1.1 + 0.8 * s.x);
    let sectors = floor(5.0 + s.y * 7.0);
    let sector = TAU / sectors;
    let angle = atan2(z.y, z.x) + TAU * sky.palette_d.w;
    let folded = abs(angle - sector * round(angle / sector));
    z = length(z) * vec2<f32>(cos(folded), sin(folded));
    let wobble = circle(sky.palette_c.w);
    let offset = vec2<f32>(0.5 + 0.25 * s.z, 0.25 + 0.2 * s.w) + 0.04 * wobble;
    let turn = rot2(0.25 + 0.9 * s.w + 0.1 * wobble.y);
    let grow = 1.35 + 0.2 * s.x;
    var scale = 1.0;
    var trap = 1e3;
    var glow = 0.0;
    var weight = 1.0;
    for (var i = 0; i < 7; i++) {
        z = abs(z) - offset;
        z = turn * z;
        z *= grow;
        scale *= grow;
        // Each fold's mirror lines, the shallow folds brightest: a line
        // too fine for a texel is never drawn.
        let line = min(abs(z.x), abs(z.y)) / scale;
        glow += exp(-line * 160.0) * weight;
        weight *= 0.62;
        trap = min(trap, abs(length(z) - 0.7) / scale);
    }
    let ring = exp(-trap * 90.0);
    let t = 0.9 * sqrt(trap * 4.0) + 0.5 * step(0.5, fract(log2(1.0 + trap * 40.0)));
    return Ink(t, glow * 0.6 + ring * 0.5, 0.35 + 0.65 * smoothstep(0.0, 0.25, trap));
}

// A field warped by itself twice (Quilez), its level lines lit: marbled
// rivers of colour.
fn warp(d: vec3<f32>, s: vec4<f32>) -> Ink {
    let m = circle(sky.palette_c.w);
    let p = d * (1.4 + 1.8 * s.x) + vec3<f32>(m * 0.6, sky.palette_d.w * 6.0);
    let q = vec3<f32>(
        fbm(p),
        fbm(p + vec3<f32>(5.2, 1.3, 2.8)),
        fbm(p + vec3<f32>(1.7, 9.2, 4.1)),
    );
    let reach = 3.0 + 2.0 * s.y;
    let r = vec3<f32>(
        fbm(p + reach * q + vec3<f32>(1.7, 9.2, 0.3)),
        fbm(p + reach * q + vec3<f32>(8.3, 2.8, 5.1)),
        fbm(p + reach * q + vec3<f32>(3.1, 7.7, 1.9)),
    );
    let f = fbm(p + reach * r);
    let bands = 5.0 + 7.0 * s.z;
    let level = abs(fract(f * bands) - 0.5) * 2.0;
    let glow = pow(level, 24.0) * (0.4 + 0.6 * length(q));
    let t = f * (1.0 + s.w) + 0.6 * length(r);
    return Ink(t, glow, 0.35 + 0.65 * smoothstep(0.2, 0.8, f + 0.3 * length(q)));
}

// A fractal turned inside out: space inverted in the unit sphere, so the
// whole of a bounded fractal's outside becomes a ball round the viewer and
// its surface a shell that encloses them -- a dome made of it. `de` is the
// fractal's distance estimate at the inverted point; scaled by the
// inversion's stretch it bounds the distance here.

fn mandelbox(p: vec3<f32>, s: vec4<f32>) -> vec2<f32> {
    let box_scale = 2.0 + 0.9 * s.x + 0.08 * circle(sky.palette_c.w).x;
    let min_r2 = 0.15 + 0.3 * s.y;
    var z = p;
    var dr = 1.0;
    var trap = 1e3;
    for (var i = 0; i < 10; i++) {
        z = clamp(z, vec3<f32>(-1.0), vec3<f32>(1.0)) * 2.0 - z;
        let r2 = dot(z, z);
        if r2 < min_r2 {
            z *= 1.0 / min_r2;
            dr *= 1.0 / min_r2;
        } else if r2 < 1.0 {
            z /= r2;
            dr /= r2;
        }
        z = z * box_scale + p;
        dr = dr * box_scale + 1.0;
        trap = min(trap, r2);
    }
    return vec2<f32>(length(z) / abs(dr), trap);
}

fn apollonian(p: vec3<f32>, s: vec4<f32>) -> vec2<f32> {
    let k = 1.1 + 0.25 * s.x + 0.03 * circle(sky.palette_c.w).y;
    var z = p;
    var scale = 1.0;
    var trap = 1e3;
    for (var i = 0; i < 8; i++) {
        z = -1.0 + 2.0 * fract(0.5 * z + 0.5);
        let r2 = dot(z, z);
        trap = min(trap, r2);
        let f = k / r2;
        z *= f;
        scale *= f;
    }
    return vec2<f32>(0.25 * abs(z.y) / scale, trap);
}

// March a ray from the viewer through an inverted fractal. Near misses
// glow, so every fold's rim burns; a hit is coloured by its orbit trap and
// shaded by how hard the ray worked to reach it.
fn inside_out(d: vec3<f32>, s: vec4<f32>) -> Ink {
    // Turning slowly about the vertical; half the regions see it on its
    // side.
    let turned = rot2(TAU * sky.palette_d.w) * d.xz;
    var dir = vec3<f32>(turned.x, d.y, turned.y);
    dir = select(dir, dir.xzy, s.w > 0.5);
    var t = 0.02;
    var glow = 0.0;
    var hit = false;
    var trap = 1.0;
    var steps = 0.0;
    for (var i = 0; i < 72; i++) {
        let p = dir * t;
        let r2 = max(dot(p, p), 1e-6);
        let e = mandelbox(p / r2, s);
        let de = e.x * r2;
        trap = e.y;
        glow += exp(-de / (t * 0.012)) * 0.03;
        if de < t * 0.0015 {
            hit = true;
            break;
        }
        t += de * 0.6;
        steps += 1.0;
        if t > 3.0 {
            break;
        }
    }
    let work = steps / 72.0;
    let body = select(0.1, 0.3 + 0.7 * (1.0 - work), hit);
    return Ink(0.8 * sqrt(trap) + 0.5 * work, min(glow, 2.0), body);
}

// Packed spheres all round (Quilez's Apollonian), seen from a gap among
// them that wanders on a slow loop.
fn gasket(d: vec3<f32>, s: vec4<f32>) -> Ink {
    let loop_at = circle(sky.palette_d.w);
    let wander = circle(sky.palette_c.w * 2.0);
    let eye = vec3<f32>(2.8 * loop_at.x, 0.4 + 0.3 * wander.x + 0.4 * s.z, 2.8 * loop_at.y);
    var t = 0.01;
    var glow = 0.0;
    var trap = 1.0;
    var hit = false;
    var steps = 0.0;
    for (var i = 0; i < 96; i++) {
        let e = apollonian(eye + d * t, s);
        trap = e.y;
        glow += exp(-e.x / (t * 0.01)) * 0.02;
        if e.x < t * 0.0012 {
            hit = true;
            break;
        }
        t += e.x;
        steps += 1.0;
        if t > 20.0 {
            break;
        }
    }
    let work = steps / 96.0;
    let body = select(0.1, (0.3 + 0.7 * (1.0 - work)) * exp(-t * 0.05), hit);
    return Ink(1.2 * sqrt(trap) + 0.3 * work, min(glow, 2.0), body);
}

// Kali's set swept through a tiled volume along the ray: nebulae of folded
// space ("Star Nest"), every step's fold count where it lies on the
// palette.
fn kaliset(d: vec3<f32>, s: vec4<f32>) -> Ink {
    let form = 0.5 + 0.06 * s.x + 0.008 * circle(sky.palette_c.w).x;
    let tile = 0.8 + 0.15 * s.y;
    let start = vec3<f32>(1.0, 0.5, 0.5) + vec3<f32>(circle(sky.palette_d.w) * 0.6, s.z);
    var depth = 0.1;
    var fade = 1.0;
    var total = 0.0;
    var placed = 0.0;
    var peak = 0.0;
    for (var r = 0; r < 14; r++) {
        var p = start + depth * d * 0.5;
        p = abs(vec3<f32>(tile) - (p - 2.0 * tile * floor(p / (2.0 * tile))));
        var last = 0.0;
        var a = 0.0;
        for (var i = 0; i < 11; i++) {
            p = abs(p) / dot(p, p) - form;
            let l = length(p);
            a += abs(l - last);
            last = l;
        }
        let w = a * a * 2e-4 * fade;
        total += w;
        placed += w * depth;
        peak = max(peak, a);
        fade *= 0.78;
        depth += 0.12;
    }
    let body = 1.0 - exp(-total * 0.6);
    let t = placed / max(total, 1e-4) * 1.6 + 0.2 * s.w;
    let glow = smoothstep(10.0, 24.0, peak) * 0.5;
    return Ink(t, glow, 0.15 + 0.85 * body);
}

fn family(kind: f32, d: vec3<f32>, s: vec4<f32>) -> Ink {
    if kind < 0.5 {
        return hyperbolic(d, s);
    }
    if kind < 1.5 {
        return kaleidoscope(d, s);
    }
    if kind < 2.5 {
        return warp(d, s);
    }
    if kind < 3.5 {
        return inside_out(d, s);
    }
    if kind < 4.5 {
        return gasket(d, s);
    }
    return kaliset(d, s);
}

fn colour(ink: Ink) -> vec3<f32> {
    let t = ink.t + sky.palette_b.w;
    let base = palette(t) * ink.body;
    // The folds' edges in the complementary hue: they take the place of
    // the body's colour rather than whitening it, and only burn past it.
    let glow = ink.glow * sky.palette_a.w;
    let accent = palette(t + 0.5) * 1.4;
    return mix(base, accent, saturate(glow)) + accent * max(glow - 1.0, 0.0) * 0.4;
}

// The speed zoom: the sky ahead magnified, as aberration crowds it behind.
fn zoomed(d: vec3<f32>) -> vec3<f32> {
    let beta = sky.horizon.w;
    let ahead = sky.travel.xyz;
    if beta < 1e-4 || dot(ahead, ahead) < 0.5 {
        return d;
    }
    let c = dot(d, ahead);
    let side = d - ahead * c;
    let side_length = length(side);
    if side_length < 1e-5 {
        return d;
    }
    let c2 = (c + beta) / (1.0 + beta * c);
    let s2 = sqrt(max(1.0 - c2 * c2, 0.0));
    return ahead * c2 + side / side_length * s2;
}


@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

// The direction a texel of the map shows: longitude across (a whole turn),
// latitude down (the zenith at the top).
@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / vec2<f32>(SKY_SIZE);
    let lon = (uv.x * 2.0 - 1.0) * PI;
    let lat = (0.5 - uv.y) * PI;
    let view = vec3<f32>(cos(lat) * sin(lon), sin(lat), cos(lat) * cos(lon));
    let d = zoomed(view);
    var rgb = colour(family(sky.layers.x, d, sky.shape_a));
    if sky.layers.z > 0.001 {
        rgb = mix(rgb, colour(family(sky.layers.y, d, sky.shape_b)), sky.layers.z);
    }
    // The sun: a small hot disc and a wide halo in its colour.
    let toward = max(dot(view, sky.sun.xyz), 0.0);
    rgb += sky.sun_color.rgb * (pow(toward, 3000.0) * 12.0 + pow(toward, 24.0) * 0.18);
    // The horizon: the sky settles to the fog's colour, so the far world
    // dissolves into it; below, it deepens toward the nadir.
    let height = view.y;
    let band = 1.0 - smoothstep(0.0, 0.14, abs(height));
    rgb = mix(rgb, sky.horizon.rgb, band * band * band);
    rgb = mix(rgb, sky.horizon.rgb * 0.55, smoothstep(0.0, -0.5, height) * 0.75);
    return vec4<f32>(rgb, 1.0);
}
