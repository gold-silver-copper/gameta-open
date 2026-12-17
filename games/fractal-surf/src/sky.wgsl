// Fractal families adapted from hyper-surf (crates/game/assets/shaders/sky.wgsl).
// MIT License
//
// Copyright (c) 2026 zombkit
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

// A still sky painted into the longitude/latitude map.
struct Sky {
    palette_a: vec4<f32>,
    palette_b: vec4<f32>, // w: SkyFractal::code
    palette_c: vec4<f32>,
    palette_d: vec4<f32>,
    horizon: vec4<f32>,
    sun: vec4<f32>,
    sun_color: vec4<f32>,
    shape: vec4<f32>,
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
// A hyperbolic {p, q} tiling of the Poincaré disk laid on the dome, its
// rim at the horizon, translated off centre so the tiles stream out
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
    // A Möbius translation by a point inside the disk,
    // and a turn.
    let a = circle(sky.shape.z) * (0.25 + 0.3 * s.z) * vec2<f32>(1.0, 0.8);
    z = cdiv(z - a, vec2<f32>(1.0, 0.0) - cmul(vec2<f32>(a.x, -a.y), z));
    z = rot2(TAU * sky.shape.w) * z;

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
    let t = 0.24 * inner + 0.06 * log2(scale);
    return Ink(t, glow, 0.55 + 0.45 * (1.0 - smoothstep(0.2, 1.0, inner)));
}

// A mandala: the dome folded into sectors round the zenith, then folded,
// turned and grown again and again (a kaleidoscopic IFS).
fn kaleidoscope(d: vec3<f32>, s: vec4<f32>) -> Ink {
    var z = dome(d) * (1.1 + 0.8 * s.x);
    let sectors = floor(5.0 + s.y * 7.0);
    let sector = TAU / sectors;
    let angle = atan2(z.y, z.x) + TAU * sky.shape.w;
    let folded = abs(angle - sector * round(angle / sector));
    z = length(z) * vec2<f32>(cos(folded), sin(folded));
    let wobble = circle(sky.shape.z);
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
    let t = 0.6 * sqrt(trap * 4.0);
    return Ink(t, glow * 0.6 + ring * 0.5, 0.35 + 0.65 * smoothstep(0.0, 0.25, trap));
}

// A warped Julia set. Trace the brush radius alongside z -> z²+c
// so that the last visible curls fade out rather than breaking into noise.
fn whirl(d: vec3<f32>, s: vec4<f32>) -> Ink {
    let p = rot2(TAU * s.w) * dome(d);
    var z = p * (1.22 + 0.55 * s.x) + 0.12 * sin(4.0 * p.yx + s.z * 6.0);
    var c = vec2<f32>(-0.745, 0.113);
    if s.y > 0.33 { c = vec2<f32>(-0.4, 0.6); }
    if s.y > 0.67 { c = vec2<f32>(0.285, 0.01); }
    var scale = 2.0;
    var light = vec2<f32>(0.0);
    var weight = 0.56;
    for (var i = 0; i < 28; i++) {
        let r = length(z);
        if r > 2.5 || scale > 100.0 { break; }
        let fade = 1.0 - smoothstep(20.0, 100.0, scale);
        let dist = abs(r - 0.84);
        let t = dist / max(0.026, scale * PI / SKY_SIZE.y);
        light += weight * fade * vec2<f32>(exp(-4.0 * dist), 1.0 / (1.0 + t * t));
        scale *= 2.0 * r;
        z = cmul(z, z) + c;
        weight *= 0.84;
    }
    return Ink(light.x * 0.26, light.y, 0.62 * light.x);
}

fn mandelbox(p: vec3<f32>, s: vec4<f32>) -> vec2<f32> {
    let box_scale = 2.0 + 0.9 * s.x + 0.08 * circle(s.z).x;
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
    let k = 1.1 + 0.25 * s.x + 0.03 * circle(s.z).y;
    var z = p;
    var scale = 1.0;
    var trap = 1e3;
    for (var i = 0; i < 8; i++) {
        z = -1.0 + 2.0 * fract(0.5 * z + 0.5);
        let r2 = dot(z, z);
        trap = min(trap, r2);
        let f = k / max(r2, 1e-6);
        z *= f;
        scale *= f;
    }
    return vec2<f32>(0.25 * abs(z.y) / scale, trap);
}

// March a ray from the viewer through an inverted fractal. Near misses
// glow, so every fold's rim burns; a hit is coloured by its orbit trap and
// shaded by how hard the ray worked to reach it.
fn inside_out(d: vec3<f32>, s: vec4<f32>) -> Ink {
    // Rotate the dome once per visit, not as the player moves.
    let turned = rot2(TAU * s.w) * d.xz;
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
// them chosen for this visit.
fn gasket(d: vec3<f32>, s: vec4<f32>) -> Ink {
    let loop_at = circle(s.w);
    let wander = circle(s.z * 2.0);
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
    let form = 0.5 + 0.06 * s.x + 0.008 * circle(s.z).x;
    let tile = 0.8 + 0.15 * s.y;
    let start = vec3<f32>(1.0, 0.5, 0.5) + vec3<f32>(circle(s.w) * 0.6, s.z);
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
            p = abs(p) / max(dot(p, p), 1e-6) - form;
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
        return whirl(d, s);
    }
    if kind < 3.5 {
        return inside_out(d, s);
    }
    if kind < 4.5 {
        return gasket(d, s);
    }
    return kaliset(d, s);
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / SKY_SIZE;
    let lon = (uv.x * 2.0 - 1.0) * PI;
    let lat = (0.5 - uv.y) * PI;
    let d = vec3<f32>(cos(lat) * sin(lon), sin(lat), cos(lat) * cos(lon));
    let ink = family(sky.palette_b.w, d, sky.shape);
    let t = 0.32 + 0.18 * sky.shape.y + ink.t;
    let cloud = palette(t) * (0.24 + min(ink.body, 1.0) * 0.53);
    let rim = palette(t + 0.5) * sky.palette_a.w * min(ink.glow, 1.25);
    // Keep the fractal quieter than the banks and let the underside fall away.
    let colour = mix(cloud * 0.67 + rim, sky.palette_a.rgb, 0.08);
    let height = abs(d.y);
    let rgb = colour * select(0.44, 1.0, d.y > 0.0);
    return vec4<f32>(mix(sky.horizon.rgb, rgb, smoothstep(0.0, 0.24, height)), 1.0);
}
