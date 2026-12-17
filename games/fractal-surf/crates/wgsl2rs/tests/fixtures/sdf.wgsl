// A small world in the style of the real ones: a folded fractal, balls read
// from a storage buffer, a uniform that places them.

const INF: f32 = 1e30;

struct Sample {
    d: f32,
    tone: f32,
    glow: f32,
}

struct Ball {
    centre: vec3<f32>,
    radius: f32,
}

struct Scene {
    origin: vec3<f32>,
    count: u32,
    turn: mat3x3<f32>,
    weights: array<vec4<f32>, 2>,
}

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<storage, read> balls: array<Ball>;
@group(0) @binding(2) var<storage, read> heights: array<vec4<f32>>;

fn hash_u32(x: u32) -> u32 {
    var h = x;
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return h;
}

// A cell's hash, in [0, 1).
fn hash_cell(c: vec3<i32>, salt: u32) -> f32 {
    let u = bitcast<vec3<u32>>(c);
    let h = hash_u32(u.x ^ hash_u32(u.y ^ hash_u32(u.z ^ salt)));
    return f32(h >> 8u) / 16777216.0;
}

fn float_bits(x: f32) -> u32 {
    return bitcast<u32>(x);
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn rot_y(a: f32) -> mat3x3<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat3x3<f32>(vec3<f32>(c, 0.0, -s), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(s, 0.0, c));
}

fn turned(p: vec3<f32>, a: f32) -> vec3<f32> {
    return rot_y(a) * p;
}

// A fold iterated until the point escapes; `steps` says how often.
fn fold_fractal(p0: vec3<f32>, most: u32, steps: ptr<function, u32>) -> f32 {
    var p = p0;
    var scale = 1.0;
    *steps = 0u;
    for (var i = 0u; i < most; i++) {
        p = abs(p);
        if p.x < p.y {
            p = p.yxz;
        }
        if p.x < p.z {
            p = p.zyx;
        }
        p = p * 2.0 - vec3<f32>(1.0, 1.0, 1.0);
        scale *= 2.0;
        *steps += 1u;
        if dot(p, p) > 64.0 {
            break;
        }
    }
    return (length(p) - 1.0) / scale;
}

// The sum of the odd numbers below `n`, the long way round: a `continue`
// that must still reach the `continuing` part.
fn sum_odd(n: u32) -> u32 {
    var i = 0u;
    var total = 0u;
    loop {
        if i % 2u == 0u {
            continue;
        }
        total += i;
        continuing {
            i++;
            break if i >= n;
        }
    }
    return total;
}

fn shape(kind: i32, p: vec3<f32>) -> Sample {
    var s = Sample(INF, 0.5, 0.0);
    switch kind {
        case 0: {
            s.d = length(p) - 1.0;
        }
        case 1, 2: {
            s.d = max(abs(p.x), max(abs(p.y), abs(p.z))) - 1.0;
            s.tone = 0.25;
        }
        case 3: {
            if p.y > 0.0 {
                break;
            }
            s.d = p.y;
        }
        default: {
            return Sample(-INF, 0.0, 1.0);
        }
    }
    s.glow = f32(kind);
    return s;
}

// The nearest ball, seen from the scene's frame; its index is its tone.
fn nearest_ball(p: vec3<f32>) -> Sample {
    var best = Sample(INF, 0.0, 0.0);
    let n = min(scene.count, arrayLength(&balls));
    for (var i = 0u; i < n; i++) {
        let b = balls[i];
        let d = length(scene.turn * (p - scene.origin) - b.centre) - b.radius;
        if d < best.d {
            best = Sample(d, f32(i), 0.0);
        }
    }
    return best;
}

fn ball_radius(i: u32) -> f32 {
    return balls[i].radius;
}

fn height(i: i32, c: u32) -> f32 {
    return heights[i][c] * scene.weights[i][c];
}

fn field(p: vec3<f32>) -> f32 {
    var steps: u32;
    return smin(nearest_ball(p).d, fold_fractal(p, 6u, &steps), 0.3);
}
