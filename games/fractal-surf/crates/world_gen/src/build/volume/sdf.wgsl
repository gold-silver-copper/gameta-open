// The signed distance bounds, folds and fractals the worlds' fields are
// built from (`docs/gpu-fields.md`): on the GPU only. What the CPU needs of
// them too -- a cell's hash and turn, a honeycomb's mirrors, a tree's
// growth, a labyrinth's surface -- is `sdf.rs`, which agrees with the
// hashes here bit for bit and with the rest to rounding.
//
// Tuples come back as vectors: `(d, tone)` as `.xy`, `(d, tone, edge)` as
// `.xyz`.

const INF: f32 = 1e30;
const PI: f32 = 3.14159265358979;
const TAU: f32 = 6.28318530717959;

// --- Samples --------------------------------------------------------------

// A field's value at a point (`sdf::Sample`).
struct Sample {
    d: f32,
    tone: f32,
    glow: f32,
}

const AIR: Sample = Sample(INF, 0.5, 0.0);

fn sample_new(d: f32, tone: f32) -> Sample {
    return Sample(d, tone, 0.0);
}

fn glowing(s: Sample, glow: f32) -> Sample {
    return Sample(s.d, s.tone, glow);
}

// The union: whichever is nearer, its paint with it (`Sample::or`).
fn sample_or(a: Sample, b: Sample) -> Sample {
    if b.d < a.d {
        return b;
    }
    return a;
}

// The intersection with a bound `d` (`Sample::and`).
fn sample_and(s: Sample, d: f32) -> Sample {
    return Sample(max(s.d, d), s.tone, s.glow);
}

// --- Small helpers --------------------------------------------------------

fn max3(v: vec3<f32>) -> f32 {
    return max(v.x, max(v.y, v.z));
}

fn min3(v: vec3<f32>) -> f32 {
    return min(v.x, min(v.y, v.z));
}

// `f32::round`: halves away from zero (WGSL's `round` takes them to even).
fn round_away(x: f32) -> f32 {
    return sign(x) * floor(abs(x) + 0.5);
}

// `f32::rem_euclid`: the remainder in `[0, m)`.
fn rem_euclid(x: f32, m: f32) -> f32 {
    let r = x % m;
    return select(r, r + abs(m), r < 0.0);
}

fn rem_euclid3(v: vec3<f32>, m: f32) -> vec3<f32> {
    return vec3<f32>(rem_euclid(v.x, m), rem_euclid(v.y, m), rem_euclid(v.z, m));
}

// The remainder of a truncating division, `i32 % i32` as Rust takes it.
// Never WGSL's own `%` on a signed integer: with wgpu 29 on an NVIDIA GPU
// it comes out as if both were unsigned (`-1 % 10` is 5), which put every
// region past the origin's west, south or under it in another's slot.
fn rem_i32(a: i32, b: i32) -> i32 {
    return a - b * (a / b);
}

// `i32::div_euclid` for a positive divisor: floor division.
fn div_floor(a: i32, b: i32) -> i32 {
    let q = a / b;
    return select(q, q - 1, rem_i32(a, b) != 0 && ((a < 0) != (b < 0)));
}

fn rem_floor(a: i32, b: i32) -> i32 {
    return a - div_floor(a, b) * b;
}

// `world_num::cell_index`: the cell `x` falls in among `len`, clamped.
fn cell_index(x: f32, len: u32) -> u32 {
    return min(u32(max(floor(x), 0.0)), max(len, 1u) - 1u);
}

// `Vec3::normalize_or`: unit, or `fallback` where it has no length.
fn normalize_or(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if l > 0.0 && l < INF {
        return v / l;
    }
    return fallback;
}

// --- Quaternions (glam's), as vec4 (xyz, w) -------------------------------

fn quat_axis_angle(axis: vec3<f32>, angle: f32) -> vec4<f32> {
    return vec4<f32>(axis * sin(angle * 0.5), cos(angle * 0.5));
}

fn quat_y(angle: f32) -> vec4<f32> {
    return vec4<f32>(0.0, sin(angle * 0.5), 0.0, cos(angle * 0.5));
}

fn quat_x(angle: f32) -> vec4<f32> {
    return vec4<f32>(sin(angle * 0.5), 0.0, 0.0, cos(angle * 0.5));
}

fn quat_z(angle: f32) -> vec4<f32> {
    return vec4<f32>(0.0, 0.0, sin(angle * 0.5), cos(angle * 0.5));
}

fn quat_mul(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(
        a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz),
        a.w * b.w - dot(a.xyz, b.xyz),
    );
}

fn quat_inverse(q: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(-q.xyz, q.w);
}

// `Quat * Vec3`.
fn quat_rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let b = q.xyz;
    let w = q.w;
    return v * (w * w - dot(b, b)) + b * (dot(v, b) * 2.0) + cross(b, v) * (w * 2.0);
}

// `Quat::from_rotation_arc` for unit `start` and `end`.
fn quat_arc(start: vec3<f32>, end: vec3<f32>) -> vec4<f32> {
    let d = dot(start, end);
    if d < -1.0 + 2e-7 {
        // Opposite: a half turn about any axis square to `start`.
        let axis = any_orthonormal(start);
        return vec4<f32>(axis, 0.0);
    }
    let c = cross(start, end);
    let w = d + 1.0;
    let l = sqrt(dot(c, c) + w * w);
    return vec4<f32>(c / l, w / l);
}

// `Vec3::any_orthonormal_vector`, as glam works it out.
fn any_orthonormal(v: vec3<f32>) -> vec3<f32> {
    let sign = select(-1.0, 1.0, v.z >= 0.0);
    let a = -1.0 / (sign + v.z);
    let b = v.x * v.y * a;
    return vec3<f32>(b, sign + v.y * v.y * a, -v.y);
}

// --- Cells and hashes -----------------------------------------------------

// How far a point local to a cell's centre is from its faces, the cell
// `half` across (`sdf::to_faces`).
fn to_faces(local: vec3<f32>, half: f32) -> f32 {
    return half - max3(abs(local));
}

// A stable hash of a cell, salted (`sdf::hash_bits`), bit for bit.
fn hash_bits(c: vec3<i32>, salt: u32) -> u32 {
    var h = (bitcast<u32>(c.x) * 0x8DA6B343u) ^ (bitcast<u32>(c.y) * 0xD8163841u)
        ^ (bitcast<u32>(c.z) * 0xCB1AB31Fu) ^ (salt * 0x27D4EB2Fu);
    h ^= h >> 15u;
    h *= 0x2C1B3C6Du;
    h ^= h >> 12u;
    h *= 0x297A2D39u;
    return h ^ (h >> 15u);
}

// The hash to `[0, 1)` (`sdf::hash_cell`), bit for bit.
fn hash_cell(c: vec3<i32>, salt: u32) -> f32 {
    return f32(hash_bits(c, salt) >> 8u) / 16777216.0;
}

// A stable turn for a cell (`sdf::turn_of`).
fn turn_of(c: vec3<i32>, salt: u32) -> vec4<f32> {
    let axis = normalize_or(vec3<f32>(
        hash_cell(c, salt) - 0.5,
        hash_cell(c, salt ^ 0x51u) - 0.5,
        hash_cell(c, salt ^ 0xA2u) - 0.5,
    ), vec3<f32>(0.0, 1.0, 0.0));
    return quat_axis_angle(axis, hash_cell(c, salt ^ 0xF3u) * TAU);
}

// --- Shapes ---------------------------------------------------------------

fn sphere(p: vec3<f32>, r: f32) -> f32 {
    return length(p) - r;
}

fn cuboid(p: vec3<f32>, half: vec3<f32>) -> f32 {
    let q = abs(p) - half;
    return length(max(q, vec3<f32>(0.0))) + min(max3(q), 0.0);
}

fn cylinder_y(p: vec3<f32>, r: f32, h: f32) -> f32 {
    let d = vec2<f32>(length(p.xz) - r, abs(p.y) - h);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

fn torus_y(p: vec3<f32>, big: f32, small: f32) -> f32 {
    return length(vec2<f32>(length(p.xz) - big, p.y)) - small;
}

fn segment(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
    return length(p - (a + ab * t));
}

// --- Fractals -------------------------------------------------------------

const INSIDE: f32 = 1e-5;

// `volume::iterations_for`: the folds a fractal of `scale` needs for
// features down to `cell` in a structure `size` across, built `grow` times
// its authored size (its world's growth, `Interior::grow`). The folds are
// counted as for the authored size, and the folds the larger size needs
// added (`grown_levels`), so its finest feature is no larger than the
// authored world's. (Counted on the larger size alone, the rounding up
// often gave no more folds, and every feature grew.)
fn iterations_for(size: f32, cell: f32, scale: f32, grow: f32) -> u32 {
    let authored = size / max(grow, 1.0);
    return u32(ceil(log(max(authored / max(cell, 1e-3), 1.0)) / log(max(scale, 1.01))))
        + 1u + grown_levels(grow, scale);
}

// The folds that take a fractal shrinking by `scale` a fold from its
// world's larger size (`grow` times authored) back to its authored one. A
// fractal whose folds are capped takes its cap this much higher.
//
// None at all at the authored size, whatever a GPU's `log(1.0)` returns
// (WGSL lets it be off by 2^-21; a hair over 0 would ceil to a fold the
// CPU's field does not take).
fn grown_levels(grow: f32, scale: f32) -> u32 {
    if grow <= 1.0 {
        return 0u;
    }
    return u32(ceil(log(grow) / log(max(scale, 1.01))));
}

// The folds a world's fractal takes (`iterations_for`), no fewer than
// `least` and no more than its cap `most` raised by what its growth needs
// (`grown_levels`): a world says only its own floor and cap.
fn folds_for(size: f32, cell: f32, scale: f32, grow: f32, least: u32, most: u32) -> u32 {
    return clamp(iterations_for(size, cell, scale, grow), least, most + grown_levels(grow, scale));
}

// A bound `d`, metres, to a set with no thickness of its own -- a fold's
// sheet or axis, the strands of an escape-time set -- made a solid
// `thick` metres across: its world's own, never the cell's (the cell only
// decides which folds are resolved). `safety` is how short `d` runs: where
// it is that share of the true distance the part stands `thick` across,
// where it runs truer, thinner, never thicker. `d` must also never change
// faster than the point moves (slope at most 1, as an unfolded distance
// estimate's is): then `d` less a constant is a bound on its own zero
// surface. A bound that is only short, not that smooth, is not enough.
fn thickened(d: f32, safety: f32, thick: f32) -> f32 {
    return d - safety * thick * 0.5;
}

// An Apollonian packing's folded sheets, no thickness of their own: (d,
// trap), `d` a quarter of the sheets' distance (`thickened`, safety 0.25).
fn apollonian(p: vec3<f32>, inversion: f32, iterations: u32) -> vec2<f32> {
    var z = p;
    var scale = 1.0;
    var trap = 3.4e38;
    for (var i = 0u; i < iterations; i++) {
        z = fract(z * 0.5 + vec3<f32>(0.5)) * 2.0 - vec3<f32>(1.0);
        let r2 = max(dot(z, z), 1e-6);
        trap = min(trap, r2);
        let k = inversion / r2;
        z *= k;
        scale *= k;
    }
    let d = 0.25 * abs(z.y) / scale;
    return vec2<f32>(d, clamp(sqrt(trap), 0.0, 1.0));
}

// The triply periodic surfaces (`sdf::Tpms`), by number.
const TPMS_GYROID: u32 = 0u;
const TPMS_PRIMITIVE: u32 = 1u;
const TPMS_DIAMOND: u32 = 2u;

// `sdf::tpms`: (d, tone).
fn tpms(p: vec3<f32>, period: f32, wall: f32, level: f32, kind: u32) -> vec2<f32> {
    let k = TAU / period;
    let q = p * k;
    let s = sin(q);
    let c = cos(q);
    var g: f32;
    var half: f32;
    var steepest: f32;
    switch kind {
        case 1u: {
            g = c.x + c.y + c.z;
            half = 3.0;
            steepest = 1.75;
        }
        case 2u: {
            g = s.x * s.y * s.z + s.x * c.y * c.z + c.x * s.y * c.z + c.x * c.y * s.z;
            half = 1.42;
            steepest = 2.45;
        }
        default: {
            g = s.x * c.y + s.y * c.z + s.z * c.x;
            half = 1.0;
            steepest = 1.75;
        }
    }
    let d = (abs(g - level) - wall * k * 0.5) / (steepest * k);
    return vec2<f32>(d, clamp(g / half * 0.5 + 0.5, 0.0, 1.0));
}

// `sdf::mandelbox`: (d, trap).
fn mandelbox(p: vec3<f32>, s: f32, iterations: u32) -> vec2<f32> {
    var z = p;
    var dr = 1.0;
    var trap = 3.4e38;
    for (var i = 0u; i < iterations; i++) {
        z = clamp(z, vec3<f32>(-1.0), vec3<f32>(1.0)) * 2.0 - z;
        let r2 = dot(z, z);
        trap = min(trap, r2);
        if r2 < 0.25 {
            z *= 4.0;
            dr *= 4.0;
        } else if r2 < 1.0 {
            let f = 1.0 / r2;
            z *= f;
            dr *= f;
        }
        z = z * s + p;
        dr = dr * abs(s) + 1.0;
        if dot(z, z) > 1e4 {
            return vec2<f32>(length(z) / abs(dr) * 0.5, min(sqrt(trap) * 0.5, 1.0));
        }
    }
    return vec2<f32>(-INSIDE, min(sqrt(trap) * 0.5, 1.0));
}

// Tetrahedron distance, orbit trap and outer cube of the final fold.
fn sierpinski(p: vec3<f32>, iterations: u32, fold: f32) -> vec3<f32> {
    var z = p;
    var scale = 1.0;
    var trap = 0.0;
    var nearest = INF;
    for (var k = 0u; k < iterations; k++) {
        if z.x + z.y < 0.0 {
            z = vec3<f32>(-z.y, -z.x, z.z);
        }
        if z.x + z.z < 0.0 {
            z = vec3<f32>(-z.z, z.y, -z.x);
        }
        if z.y + z.z < 0.0 {
            z = vec3<f32>(z.x, -z.z, -z.y);
        }
        z = z * fold - vec3<f32>(fold - 1.0);
        scale *= fold;
        if dot(z, z) < nearest {
            nearest = dot(z, z);
            trap = f32(k) / f32(iterations);
        }
    }
    let third = 1.0 / sqrt(3.0);
    var d = -3.4e38;
    d = max(d, dot(z, vec3<f32>(1.0, 1.0, -1.0)) * third - third);
    d = max(d, dot(z, vec3<f32>(1.0, -1.0, 1.0)) * third - third);
    d = max(d, dot(z, vec3<f32>(-1.0, 1.0, 1.0)) * third - third);
    d = max(d, dot(z, vec3<f32>(-1.0, -1.0, -1.0)) * third - third);
    return vec3<f32>(d / scale, trap, max3(abs(z)) / scale);
}

// `sdf::julia4`: (d, trap).
fn julia4(p: vec3<f32>, c: vec4<f32>, w: f32, tilt: f32, iterations: u32) -> vec2<f32> {
    var z = vec4<f32>(p, w + tilt * p.y);
    var dz2 = 1.0;
    var m2 = dot(z, z);
    var trap = 3.4e38;
    for (var i = 0u; i < iterations; i++) {
        dz2 *= 4.0 * m2;
        z = vec4<f32>(
            z.x * z.x - z.y * z.y - z.z * z.z - z.w * z.w,
            2.0 * z.x * z.y,
            2.0 * z.x * z.z,
            2.0 * z.x * z.w,
        ) + c;
        m2 = dot(z, z);
        trap = min(trap, m2);
        if m2 > 1024.0 {
            let d = 0.25 * sqrt(m2) * log(m2) / sqrt(dz2);
            return vec2<f32>(d / (1.0 + abs(tilt)), min(sqrt(trap), 1.0));
        }
    }
    if m2 > 4.0 {
        let d = 0.25 * sqrt(m2) * log(m2) / sqrt(dz2);
        return vec2<f32>(d / (1.0 + abs(tilt)), min(sqrt(trap), 1.0));
    }
    return vec2<f32>(-INSIDE, min(sqrt(trap), 1.0));
}

// The Mandelbulb's step (`sdf::mandelbulb`, `sdf::hybrid`): `z` to the
// `power`, plus `p`.
fn bulb_step(z: vec3<f32>, r: f32, power: f32, p: vec3<f32>) -> vec3<f32> {
    let theta = acos(clamp(z.z / max(r, 1e-6), -1.0, 1.0)) * power;
    let phi = atan2(z.y, z.x) * power;
    return vec3<f32>(sin(theta) * cos(phi), sin(phi) * sin(theta), cos(theta)) * pow(r, power) + p;
}

// `sdf::mandelbulb`: (d, trap).
fn mandelbulb(p: vec3<f32>, power: f32, iterations: u32) -> vec2<f32> {
    var z = p;
    var dr = 1.0;
    var trap = 3.4e38;
    for (var i = 0u; i < iterations; i++) {
        let r = length(z);
        trap = min(trap, r);
        if r > 2.0 {
            return vec2<f32>(0.5 * log(r) * r / dr, min(trap, 1.0));
        }
        dr = pow(r, power - 1.0) * power * dr + 1.0;
        z = bulb_step(z, r, power, p);
    }
    return vec2<f32>(-INSIDE, min(trap, 1.0));
}

// `sdf::sponge`: (d, tone, edge).
fn sponge(p: vec3<f32>, levels: u32, hole: f32, corners: bool, lit: u32) -> vec3<f32> {
    var d = -3.4e38;
    var tone = 0.0;
    var edge = 3.4e38;
    var s = 1.0;
    for (var level = 0u; level < levels; level++) {
        let u = abs(rem_euclid3(p * s + vec3<f32>(1.0), 2.0) - vec3<f32>(1.0));
        var air: f32;
        if corners {
            air = min(hole - min3(u), max3(u) - hole);
        } else {
            air = min(max(u.y, u.z) - hole, min(max(u.z, u.x) - hole, max(u.x, u.y) - hole));
        }
        air = air / s;
        if -air > d {
            d = -air;
            tone = f32(level) / f32(max(levels, 1u));
        }
        let edges = min(
            length(vec2<f32>(u.y - hole, u.z - hole)),
            min(length(vec2<f32>(u.z - hole, u.x - hole)), length(vec2<f32>(u.x - hole, u.y - hole))),
        );
        if level < lit {
            edge = min(edge, edges / s);
        }
        s *= 3.0;
    }
    return vec3<f32>(d, tone, edge);
}

// The kinds of box fractal (`sdf::BoxKind`), two bits each in `kinds`.
const BOX_DUST: u32 = 0u;
const BOX_CROSS: u32 = 1u;
const BOX_DIAMOND: u32 = 2u;

// `sdf::boxes`: (d, tone), level `k`'s kind in bits `2k` of `kinds`.
fn boxes(p: vec3<f32>, kinds: u32, count: u32) -> vec2<f32> {
    var d = -3.4e38;
    var tone = 0.0;
    var s = 1.0;
    let third = 1.0 / 3.0;
    let levels = f32(max(count, 1u));
    for (var level = 0u; level < count; level++) {
        let u = abs(rem_euclid3(p * s + vec3<f32>(1.0), 2.0) - vec3<f32>(1.0));
        var kept: f32;
        switch (kinds >> (2u * level)) & 3u {
            case 1u: {
                kept = min(max(u.y, u.z), min(max(u.z, u.x), max(u.x, u.y))) - third;
            }
            case 2u: {
                kept = (min(u.y + u.z, min(u.z + u.x, u.x + u.y)) - 0.5) * 0.70710678;
            }
            default: {
                kept = third - min3(u);
            }
        }
        kept = kept / s;
        if kept > d {
            d = kept;
            tone = f32(level) / levels;
        }
        s *= 3.0;
    }
    return vec2<f32>(d, tone);
}

// `sdf::vaults`: (d, tone).
fn vaults(p: vec3<f32>, levels: u32, radius: f32) -> vec2<f32> {
    var d = -3.4e38;
    var tone = 0.0;
    var s = 1.0;
    for (var level = 0u; level < levels; level++) {
        let u = rem_euclid3(p * s + vec3<f32>(1.0), 2.0) - vec3<f32>(1.0);
        let air = min(length(u.yz), min(length(vec2<f32>(u.z, u.x)), length(u.xy))) - radius;
        let solid = -air / s;
        if solid > d {
            d = solid;
            tone = f32(level) / f32(max(levels, 1u));
        }
        s *= 3.0;
    }
    return vec2<f32>(d, tone);
}

// How a tree grows (`sdf::Growth`).
struct Growth {
    spread: f32,
    ratio: f32,
    girth: f32,
    twist: f32,
    four: bool,
    square: bool,
}

// `sdf::tree`: (d, tone, tip).
fn tree(p: vec3<f32>, levels: u32, growth: Growth, least: f32) -> vec3<f32> {
    var q = p;
    var s = 1.0;
    var d = 3.4e38;
    var tone = 0.0;
    var tilt: vec4<f32>;
    if growth.four {
        tilt = quat_axis_angle(normalize(vec3<f32>(1.0, 0.0, -1.0)), growth.spread);
    } else {
        tilt = quat_z(-growth.spread);
    }
    tilt = quat_mul(tilt, quat_y(growth.twist));
    let untilt = quat_inverse(tilt);
    for (var level = 0u; level < levels; level++) {
        let r = max(growth.girth * (1.0 - 0.35 * clamp(q.y, 0.0, 1.0)), least / s);
        var limb: f32;
        if growth.square {
            let girth = max(growth.girth, least / s);
            limb = cuboid(q - vec3<f32>(0.0, 0.5, 0.0), vec3<f32>(girth, 0.5, girth)) * s;
        } else {
            limb = (segment(q, vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0)) - r) * s;
        }
        if limb < d {
            d = limb;
            tone = f32(level) / f32(max(levels, 1u));
        }
        q.y -= 1.0;
        q.x = abs(q.x);
        if growth.four {
            q.z = abs(q.z);
        }
        q = quat_rotate(untilt, q) / growth.ratio;
        s *= growth.ratio;
    }
    return vec3<f32>(d, tone, length(q) * s);
}

// A regular hyperbolic honeycomb in the Poincaré ball (`sdf::Honeycomb`):
// its numbers worked out in Rust (`Honeycomb::gpu`), eight vec4s of them.
struct Honeycomb {
    planes: array<vec3<f32>, 3>,
    centre: vec3<f32>,
    radius: f32,
    edge_centre: vec3<f32>,
    edge_radius: f32,
    face: vec3<f32>,
    vertex: vec3<f32>,
}

// The honeycomb packed by `Honeycomb::gpu` from float slot `i` on: the
// planes, the sphere, the edge's circle, the face and the vertex, each a
// vec4.
fn honeycomb_at_slot(r: u32, i: u32) -> Honeycomb {
    let a = param4(r, i);
    let b = param4(r, i + 4u);
    let c = param4(r, i + 8u);
    let s = param4(r, i + 12u);
    let e = param4(r, i + 16u);
    let f = param4(r, i + 20u);
    let v = param4(r, i + 24u);
    return Honeycomb(array<vec3<f32>, 3>(a.xyz, b.xyz, c.xyz), s.xyz, s.w, e.xyz, e.w, f.xyz, v.xyz);
}

// `Honeycomb::sizes`: (face, vertex).
fn honeycomb_sizes(h: Honeycomb) -> vec2<f32> {
    return vec2<f32>(length(h.face), length(h.vertex - h.face));
}

// `Honeycomb::fold`: the point folded into the fundamental domain (xyz)
// and how much the folding magnified it (w).
fn honeycomb_fold(h: Honeycomb, x: vec3<f32>) -> vec4<f32> {
    var z = x;
    var magnified = 1.0;
    for (var i = 0; i < 40; i++) {
        var moved = false;
        for (var k = 0; k < 3; k++) {
            let n = h.planes[k];
            let d = dot(z, n);
            if d < 0.0 {
                z -= 2.0 * d * n;
                moved = true;
            }
        }
        let to = z - h.centre;
        let r2 = dot(to, to);
        if r2 < h.radius * h.radius {
            let k = h.radius * h.radius / max(r2, 1e-12);
            z = h.centre + to * k;
            magnified *= k;
            moved = true;
        }
        if !moved {
            break;
        }
    }
    return vec4<f32>(z, magnified);
}

// `Honeycomb::at`: (d, vertex, size).
fn honeycomb_at(h: Honeycomb, x: vec3<f32>, beam0: f32, panel0: f32, window: f32, least: f32) -> vec3<f32> {
    let folded = honeycomb_fold(h, x);
    let z = folded.xyz;
    let magnified = folded.w;
    let beam = max(beam0, least * magnified);
    let panel_t = max(panel0, least * magnified * 0.5);
    let q = z - h.edge_centre;
    let n = h.planes[2];
    let ht = dot(q, n);
    let across = length(q - n * ht);
    let edge = length(vec2<f32>(across - h.edge_radius, ht)) - beam;
    let shell = abs(length(z - h.centre) - h.radius) - panel_t;
    let panel = max(shell, window - length(z - h.face));
    let d = min(edge, panel) / magnified * 0.8;
    let vertex = length(z - h.vertex) / magnified;
    let size = max(1.0 - dot(x, x), 0.0);
    return vec3<f32>(d, vertex, size);
}

// How many times the Hilbert curve halves the tile (`sdf::HILBERT_ORDER`).
const HILBERT_ORDER: u32 = 4u;

// The cell at `place` along the order-4 curve (`HilbertTables::axes`:
// Skilling's transpose to axes).
fn hilbert_axes(place: u32) -> vec3<u32> {
    var x0 = 0u;
    var x1 = 0u;
    var x2 = 0u;
    for (var level = 0u; level < HILBERT_ORDER; level++) {
        let bits = place >> (3u * level);
        x0 |= ((bits >> 2u) & 1u) << level;
        x1 |= ((bits >> 1u) & 1u) << level;
        x2 |= (bits & 1u) << level;
    }
    let t = x2 >> 1u;
    x2 ^= x1;
    x1 ^= x0;
    x0 ^= t;
    var q = 2u;
    while q != (1u << HILBERT_ORDER) {
        let p = q - 1u;
        if (x2 & q) != 0u {
            x0 ^= p;
        } else {
            let t2 = (x0 ^ x2) & p;
            x0 ^= t2;
            x2 ^= t2;
        }
        if (x1 & q) != 0u {
            x0 ^= p;
        } else {
            let t1 = (x0 ^ x1) & p;
            x0 ^= t1;
            x1 ^= t1;
        }
        if (x0 & q) != 0u {
            x0 ^= p;
        }
        q <<= 1u;
    }
    return vec3<u32>(x0, x1, x2);
}

// The place along the curve of a cell (`HilbertTables::places`: the
// inverse of `hilbert_axes`, Skilling's axes to transpose).
fn hilbert_place(cell: vec3<u32>) -> u32 {
    var x0 = cell.x;
    var x1 = cell.y;
    var x2 = cell.z;
    // Undo the excess turns, from the top bit down.
    var q = 1u << (HILBERT_ORDER - 1u);
    while q > 1u {
        let p = q - 1u;
        if (x0 & q) != 0u {
            x0 ^= p;
        }
        if (x1 & q) != 0u {
            x0 ^= p;
        } else {
            let t1 = (x0 ^ x1) & p;
            x0 ^= t1;
            x1 ^= t1;
        }
        if (x2 & q) != 0u {
            x0 ^= p;
        } else {
            let t2 = (x0 ^ x2) & p;
            x0 ^= t2;
            x2 ^= t2;
        }
        q >>= 1u;
    }
    // Gray encode.
    x1 ^= x0;
    x2 ^= x1;
    var t = 0u;
    q = 1u << (HILBERT_ORDER - 1u);
    while q > 1u {
        if (x2 & q) != 0u {
            t ^= q - 1u;
        }
        q >>= 1u;
    }
    x0 ^= t;
    x1 ^= t;
    x2 ^= t;
    var place = 0u;
    for (var level = 0u; level < HILBERT_ORDER; level++) {
        let bits = (((x0 >> level) & 1u) << 2u) | (((x1 >> level) & 1u) << 1u) | ((x2 >> level) & 1u);
        place |= bits << (3u * level);
    }
    return place;
}

// The cell of `level` holding `place`'s block (`HilbertTables::around`).
fn hilbert_cell(place: u32, level: u32) -> vec3<i32> {
    let shift = HILBERT_ORDER - level;
    return vec3<i32>(hilbert_axes(place << (3u * shift)) >> vec3<u32>(shift));
}

// `sdf::hilbert` for levels `lo..=hi`: (d, along, to_turn).
fn hilbert(p: vec3<f32>, lo: u32, hi: u32, radius: f32, square: bool, least: f32) -> vec3<f32> {
    let side = 1u << HILBERT_ORDER;
    let finest = clamp(floor(p * f32(side)), vec3<f32>(0.0), vec3<f32>(f32(side - 1u)));
    let place = hilbert_place(vec3<u32>(finest));
    var reach = 1.0;
    if square {
        reach = sqrt(2.0);
    }
    var nearest = vec3<f32>(INF, 0.0, INF);
    for (var level = lo; level <= min(hi, HILBERT_ORDER); level++) {
        let cells = 1u << level;
        let h = 1.0 / f32(cells);
        let r = min(max(radius * h, least), h * 0.3);
        let block = place >> (3u * (HILBERT_ORDER - level));
        let last = (1u << (3u * level)) - 1u;
        let at = hilbert_cell(block, level);
        var before = at - vec3<i32>(1, 0, 0);
        if block != 0u {
            before = hilbert_cell(block - 1u, level);
        }
        var after = at + vec3<i32>(1, 0, 0);
        if block < last {
            after = hilbert_cell(block + 1u, level);
        }
        let middle = (vec3<f32>(at) + vec3<f32>(0.5)) * h;
        let end_back = (vec3<f32>(before) + vec3<f32>(0.5)) * h;
        let end_ahead = (vec3<f32>(after) + vec3<f32>(0.5)) * h;
        var back: f32;
        var ahead: f32;
        if square {
            back = cuboid(p - (middle + end_back) * 0.5, abs(end_back - middle) * 0.5 + vec3<f32>(r));
            ahead = cuboid(p - (middle + end_ahead) * 0.5, abs(end_ahead - middle) * 0.5 + vec3<f32>(r));
        } else {
            back = segment(p, middle, end_back) - r;
            ahead = segment(p, middle, end_ahead) - r;
        }
        let others = to_faces(p - middle, h * 0.5) + h * 0.5 - r * reach;
        let d = min(back, ahead);
        if d < nearest.x {
            var to_turn = INF;
            if any((after - at) != (at - before)) {
                to_turn = length(p - middle) / r;
            }
            var offset: f32;
            if ahead < back {
                offset = clamp(dot(p - middle, vec3<f32>(after - at)) / h, 0.0, 1.0);
            } else {
                offset = -clamp(dot(p - middle, vec3<f32>(before - at)) / h, 0.0, 1.0);
            }
            let along = (f32(block) + 0.5 + offset) / f32(cells * cells * cells);
            nearest = vec3<f32>(d, along, to_turn);
        }
        nearest.x = min(nearest.x, others);
    }
    return nearest;
}

// The bubbles a foam bubble holds (`sdf::FOAM_CHILDREN`): centre and
// radius, in its radii.
fn foam_child(i: u32) -> vec4<f32> {
    let big = 0.4494903;
    let out = (1.0 - big) * 0.5773503;
    let gap = 0.289898;
    let inn = -(1.0 - gap) * 0.5773503;
    switch i {
        case 0u: { return vec4<f32>(out, out, out, big); }
        case 1u: { return vec4<f32>(out, -out, -out, big); }
        case 2u: { return vec4<f32>(-out, out, -out, big); }
        case 3u: { return vec4<f32>(-out, -out, out, big); }
        case 4u: { return vec4<f32>(inn, inn, inn, gap); }
        case 5u: { return vec4<f32>(inn, -inn, -inn, gap); }
        case 6u: { return vec4<f32>(-inn, inn, -inn, gap); }
        case 7u: { return vec4<f32>(-inn, -inn, inn, gap); }
        default: { return vec4<f32>(0.0, 0.0, 0.0, 1.0 - big - big); }
    }
}

// `sdf::foam`: (d, generation, height).
fn foam(p: vec3<f32>, levels: u32, film: f32, least: f32) -> vec3<f32> {
    var q = p;
    var size = 1.0;
    var d = INF;
    var nearest = vec2<f32>(0.0);
    for (var level = 0u; level <= levels; level++) {
        let r = length(q);
        let t = max(film * size, least);
        let shell = max(r - size, size - t - r);
        if shell < d {
            d = shell;
            nearest = vec2<f32>(f32(level) / f32(max(levels, 1u)), clamp(q.y / max(r, 1e-6), -1.0, 1.0));
        }
        if level == levels || r > size {
            break;
        }
        var inside = false;
        var inside_child = vec4<f32>(0.0);
        var others = INF;
        for (var i = 0u; i < 9u; i++) {
            let child = foam_child(i);
            let centre = child.xyz * size;
            let radius = child.w * size;
            if radius < least * 4.0 {
                continue;
            }
            let to = length(q - centre) - radius;
            if to < 0.0 && !inside {
                inside = true;
                inside_child = vec4<f32>(centre, radius);
            } else {
                others = min(others, max(to, 0.0));
            }
        }
        d = min(d, others);
        if !inside {
            break;
        }
        let local = q - inside_child.xyz;
        q = vec3<f32>(-local.z, local.y, local.x);
        size = inside_child.w;
    }
    return vec3<f32>(d, nearest.x, nearest.y);
}

// `sdf::hybrid`: (d, tone).
fn hybrid_tone(box_trap: f32, bulb_trap: f32) -> f32 {
    if box_trap < bulb_trap {
        return 0.45 * min(sqrt(box_trap), 1.0);
    }
    return 0.55 + 0.45 * min(sqrt(bulb_trap), 1.0);
}

fn hybrid(p: vec3<f32>, power: f32, box_scale: f32, iterations: u32) -> vec2<f32> {
    var z = p;
    var dr = 1.0;
    var box_trap = 3.4e38;
    var bulb_trap = 3.4e38;
    for (var k = 0u; k < iterations; k++) {
        let r = length(z);
        if r > 16.0 {
            return vec2<f32>(0.25 * log(r) * r / dr, hybrid_tone(box_trap, bulb_trap));
        }
        if k % 2u == 0u {
            z = clamp(z, vec3<f32>(-1.0), vec3<f32>(1.0)) * 2.0 - z;
            let r2 = dot(z, z);
            box_trap = min(box_trap, r2);
            var f = 1.0;
            if r2 < 0.25 {
                f = 4.0;
            } else if r2 < 1.0 {
                f = 1.0 / r2;
            }
            z = z * f * box_scale + p;
            dr = dr * f * abs(box_scale) + 1.0;
        } else {
            bulb_trap = min(bulb_trap, r * r);
            dr = pow(r, power - 1.0) * power * dr + 1.0;
            z = bulb_step(z, r, power, p);
        }
    }
    return vec2<f32>(-INSIDE, hybrid_tone(box_trap, bulb_trap));
}

// `sdf::fold_cube`: into `x >= y >= z >= 0`.
fn fold_cube(p: vec3<f32>) -> vec3<f32> {
    var q = abs(p);
    if q.x < q.y {
        q = vec3<f32>(q.y, q.x, q.z);
    }
    if q.y < q.z {
        q = vec3<f32>(q.x, q.z, q.y);
    }
    if q.x < q.y {
        q = vec3<f32>(q.y, q.x, q.z);
    }
    return q;
}
