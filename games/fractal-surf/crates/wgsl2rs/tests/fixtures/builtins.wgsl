// Every builtin and operator form the transpiler writes, each behind a
// function of its own.

fn b_round(x: f32) -> f32 { return round(x); }
fn b_sign(v: vec3<f32>) -> vec3<f32> { return sign(v); }
fn b_sign_i(x: i32) -> i32 { return sign(x); }
fn b_fract(x: f32) -> f32 { return fract(x); }
fn b_rem(a: f32, b: f32) -> f32 { return a % b; }
fn b_rem_v(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return a % b; }
fn b_mix(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> { return mix(a, b, t); }
fn b_mix_v(a: vec2<f32>, b: vec2<f32>, t: vec2<f32>) -> vec2<f32> { return mix(a, b, t); }
fn b_smoothstep(low: f32, high: f32, x: f32) -> f32 { return smoothstep(low, high, x); }
fn b_step(edge: vec2<f32>, x: vec2<f32>) -> vec2<f32> { return step(edge, x); }
fn b_clamp(x: f32, low: f32, high: f32) -> f32 { return clamp(x, low, high); }
fn b_clamp_i(x: i32, low: i32, high: i32) -> i32 { return clamp(x, low, high); }
fn b_clamp_v(x: vec3<f32>, low: vec3<f32>, high: vec3<f32>) -> vec3<f32> { return clamp(x, low, high); }
fn b_saturate(v: vec2<f32>) -> vec2<f32> { return saturate(v); }
fn b_select(a: f32, b: f32, c: bool) -> f32 { return select(a, b, c); }
fn b_select_v(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return select(a, b, a < b); }
fn b_minmax(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return min(a, b) + 10.0 * max(a, b); }
fn b_minmax_i(a: vec2<i32>, b: vec2<i32>) -> vec2<i32> { return min(a, b) + 10 * max(a, b); }
fn b_exp(x: f32) -> vec4<f32> { return vec4<f32>(pow(x, 3.0), exp(x), exp2(x), log(x)); }
fn b_roots(x: f32) -> vec3<f32> { return vec3<f32>(log2(x), sqrt(x), inverseSqrt(x)); }
fn b_sqrt_v(v: vec2<f32>) -> vec2<f32> { return sqrt(v); }
fn b_trig(x: f32) -> vec3<f32> { return vec3<f32>(sin(x), cos(x), tan(x)); }
fn b_inverse_trig(x: f32) -> vec3<f32> { return vec3<f32>(asin(x), acos(x), atan(x)); }
fn b_atan2(y: f32, x: f32) -> f32 { return atan2(y, x); }
fn b_hyperbolic(x: f32) -> vec3<f32> { return vec3<f32>(sinh(x), cosh(x), tanh(x)); }
fn b_inverse_hyperbolic(x: f32) -> vec3<f32> { return vec3<f32>(asinh(x), acosh(x + 1.0), atanh(x)); }
fn b_geometry(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return vec3<f32>(length(a), distance(a, b), dot(a, b)); }
fn b_cross(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return cross(a, b); }
fn b_normalize(v: vec3<f32>) -> vec3<f32> { return normalize(v); }
fn b_reflect(i: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return reflect(i, n); }
fn b_refract(i: vec3<f32>, n: vec3<f32>, eta: f32) -> vec3<f32> { return refract(i, n, eta); }
fn b_face_forward(n: vec3<f32>, i: vec3<f32>, nref: vec3<f32>) -> vec3<f32> { return faceForward(n, i, nref); }
fn b_abs(v: vec2<f32>) -> vec2<f32> { return abs(v); }
fn b_floors(x: f32) -> vec3<f32> { return vec3<f32>(floor(x), ceil(x), trunc(x)); }
fn b_fma(a: f32, b: f32, c: f32) -> f32 { return fma(a, b, c); }
fn b_angles(x: f32) -> vec2<f32> { return vec2<f32>(degrees(x), radians(x)); }
fn b_any(v: vec3<f32>) -> bool { return any(v > vec3<f32>(0.0)); }
fn b_all(v: vec3<f32>) -> bool { return all(v > vec3<f32>(0.0)); }
fn b_bits(x: u32) -> vec4<u32> { return vec4<u32>(countOneBits(x), countLeadingZeros(x), countTrailingZeros(x), reverseBits(x)); }
fn b_first_bits(x: i32) -> vec2<i32> { return vec2<i32>(firstLeadingBit(x), firstTrailingBit(x)); }
fn b_first_bits_u(x: u32) -> vec2<u32> { return vec2<u32>(firstLeadingBit(x), firstTrailingBit(x)); }
fn b_extract(x: i32, offset: u32, count: u32) -> i32 { return extractBits(x, offset, count); }
fn b_extract_u(x: u32, offset: u32, count: u32) -> u32 { return extractBits(x, offset, count); }
fn b_insert(x: u32, bits: u32, offset: u32, count: u32) -> u32 { return insertBits(x, bits, offset, count); }
fn b_modf(x: f32) -> vec2<f32> { let r = modf(x); return vec2<f32>(r.fract, r.whole); }
fn b_frexp(x: f32) -> vec2<f32> { let r = frexp(x); return vec2<f32>(r.fract, f32(r.exp)); }
fn b_ldexp(x: f32, e: i32) -> f32 { return ldexp(x, e); }
fn b_transpose(m: mat3x3<f32>) -> mat3x3<f32> { return transpose(m); }
fn b_determinant(m: mat3x3<f32>) -> f32 { return determinant(m); }
fn b_mat_vec(m: mat3x3<f32>, v: vec3<f32>) -> vec3<f32> { return m * v; }
fn b_vec_mat(v: vec3<f32>, m: mat3x3<f32>) -> vec3<f32> { return v * m; }
fn b_mat_mat(a: mat2x2<f32>, b: mat2x2<f32>) -> mat2x2<f32> { return a * b; }
fn b_scalar_vec(s: f32, v: vec3<f32>) -> vec3<f32> { return s * v + v * s - s / v + (v - s); }
fn b_construct(a: f32, v2: vec2<f32>, v3: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(a, v3) + vec4<f32>(v2, v2) + vec4<f32>(v3, a) + vec4<f32>(a) + vec4<f32>(v2, a, a);
}
fn b_convert(v: vec3<f32>) -> vec3<i32> { return vec3<i32>(v); }
fn b_convert_u(v: vec3<i32>) -> vec3<f32> { return vec3<f32>(vec3<u32>(v)); }
fn b_bool(v: vec2<f32>) -> vec2<f32> { return vec2<f32>(vec2<bool>(v)); }
fn b_swizzle(v: vec4<f32>) -> vec4<f32> {
    let a = v.wzyx;
    let b = a.xy;
    return vec4<f32>(b.yx, a.zz);
}
// Members and elements assigned through, plainly and compounded.
fn b_assign(v: vec3<f32>) -> vec3<f32> {
    var w = v;
    w.x = 5.0;
    w.y += 2.0;
    w.z *= w.x;
    var pairs = array<vec2<f32>, 2>(v.xy, v.yz);
    pairs[1].y -= 1.0;
    w.x += pairs[1].y;
    return w;
}
