// Where WGSL's integers and indices differ from Rust's.

fn add(a: i32, b: i32) -> i32 { return a + b; }
fn sub_u(a: u32, b: u32) -> u32 { return a - b; }
fn mul(a: i32, b: i32) -> i32 { return a * b; }
fn neg(a: i32) -> i32 { return -a; }
fn abs_i(a: i32) -> i32 { return abs(a); }
fn div(a: i32, b: i32) -> i32 { return a / b; }
fn rem(a: i32, b: i32) -> i32 { return a % b; }
fn div_u(a: u32, b: u32) -> u32 { return a / b; }
fn rem_u(a: u32, b: u32) -> u32 { return a % b; }
fn shl(a: u32, n: u32) -> u32 { return a << n; }
fn shr(a: i32, n: u32) -> i32 { return a >> n; }
fn shr_u(a: u32, n: u32) -> u32 { return a >> n; }
fn vec_ops(a: vec3<i32>, b: vec3<i32>) -> vec3<i32> { return a * b + a / b; }
fn scalar_vec(a: i32, b: vec2<i32>) -> vec2<i32> { return a * b - a; }
fn dot_i(a: vec2<i32>, b: vec2<i32>) -> i32 { return dot(a, b); }

fn to_int(x: f32) -> i32 { return i32(x); }
fn to_uint(x: f32) -> u32 { return u32(x); }
fn reinterpret(x: i32) -> u32 { return u32(x); }
fn bits(x: f32) -> i32 { return bitcast<i32>(x); }
fn unbits(x: u32) -> f32 { return bitcast<f32>(x); }

const TABLE: array<i32, 4> = array<i32, 4>(10, 20, 30, 40);
var<private> seed: u32 = 7u;

fn table(i: i32) -> i32 { return TABLE[i]; }
fn seeded(x: u32) -> u32 { return x ^ seed; }

// A write past the end lands on the last element.
fn local_table(i: u32, v: i32) -> i32 {
    var t = array<i32, 3>(1, 2, 3);
    t[i] = v;
    return t[0] + t[1] * 10 + t[2] * 100;
}

fn component(v: vec3<f32>, i: u32) -> f32 { return v[i]; }
fn column(m: mat2x2<f32>, i: i32) -> vec2<f32> { return m[i]; }

// Counts up from just under the greatest i32.
fn counter(n: i32) -> i32 {
    var c = 2147483646;
    for (var i = 0; i < n; i++) {
        c++;
    }
    return c;
}

fn nudge(v: ptr<function, vec3<i32>>, i: u32) {
    (*v)[i] += 1;
    (*v).x -= 5;
}

fn nudged(v: vec3<i32>, i: u32) -> vec3<i32> {
    var w = v;
    nudge(&w, i);
    return w;
}
