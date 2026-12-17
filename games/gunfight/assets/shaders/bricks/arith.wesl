// ---- Rust's arithmetic ----

fn rround(x: f32) -> f32 {
    return sign(x) * floor(abs(x) + 0.5);
}

fn rem_euclid(a: i32, b: i32) -> i32 {
    let r = a % b;
    return select(r, r + b, r < 0);
}

fn div_euclid(a: i32, b: i32) -> i32 {
    let q = a / b;
    return select(q, q - 1, (a % b) < 0);
}

fn hash_3d(i: i32, j: i32, k: i32) -> f32 {
    var h: u32 = (bitcast<u32>(i) * 0x8da6b343u) ^ (bitcast<u32>(j) * 0xd8163841u)
        ^ (bitcast<u32>(k) * 0xcb1ab31fu);
    h = h ^ (h >> 15u);
    h = h * 0x2c1b3c6du;
    h = h ^ (h >> 12u);
    h = h * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h >> 8u) / 16777216.0;
}

fn noise(p: vec2<f32>, seed: i32) -> f32 {
    let i = floor(p);
    let f = p - i;
    let x = i32(i.x);
    let y = i32(i.y);
    let s = f * f * (vec2<f32>(3.0) - 2.0 * f);
    let a = hash_3d(x, y, seed);
    let b = hash_3d(x + 1, y, seed);
    let c = hash_3d(x, y + 1, seed);
    let dd = hash_3d(x + 1, y + 1, seed);
    let top = a + (b - a) * s.x;
    let bottom = c + (dd - c) * s.x;
    return top + (bottom - top) * s.y;
}

// ---- the eye's ray (sim::voxels::ray, its twin: the same sums in 32 bits) ----

// ---- seen (sim::sight::seen, its twin) ----

// ---- the air (stage 20) ----

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let k = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(k, vec3<f32>(1.0 / 2.4)) - 0.055, k * 12.92, k <= vec3<f32>(0.0031308));
}

// OKLab from linear sRGB, and back.
fn oklab(c: vec3<f32>) -> vec3<f32> {
    let l = pow(max(0.41222147 * c.r + 0.53633254 * c.g + 0.05144599 * c.b, 0.0), 1.0 / 3.0);
    let m = pow(max(0.21190350 * c.r + 0.68069955 * c.g + 0.10739696 * c.b, 0.0), 1.0 / 3.0);
    let s = pow(max(0.08830246 * c.r + 0.28171885 * c.g + 0.62997870 * c.b, 0.0), 1.0 / 3.0);
    return vec3<f32>(
        0.21045426 * l + 0.79361779 * m - 0.00407205 * s,
        1.97799850 * l - 2.42859221 * m + 0.45059371 * s,
        0.02590404 * l + 0.78277177 * m - 0.80867577 * s,
    );
}

fn from_oklab(c: vec3<f32>) -> vec3<f32> {
    let l0 = c.x + 0.39633778 * c.y + 0.21580376 * c.z;
    let m0 = c.x - 0.10556135 * c.y - 0.06385417 * c.z;
    let s0 = c.x - 0.08948418 * c.y - 1.29148555 * c.z;
    let l = l0 * l0 * l0;
    let m = m0 * m0 * m0;
    let s = s0 * s0 * s0;
    return vec3<f32>(
        4.07674166 * l - 3.30771159 * m + 0.23096993 * s,
        -1.26843800 * l + 2.60975740 * m - 0.34131940 * s,
        -0.00419609 * l - 0.70341861 * m + 1.70761470 * s,
    );
}
