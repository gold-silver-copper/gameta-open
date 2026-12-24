// The raymarcher's core: the uniform, the state, the shapes. Each scene is one
// file defining
//   fn map_NAME(p: vec3<f32>) -> vec2<f32>                    distance, material
//   fn vol_NAME(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32>
//                                    glow along the ray (premultiplied), opacity
//   fn paint_NAME(p: vec3<f32>) -> vec3<f32>   the light of material 14 at p
// reading the model's state with D(i). Nothing in a scene moves with time: the
// model moves it, through D.

struct U {
    res: vec2<f32>,
    scene: f32,
    still: f32,
    jit: vec2<f32>,
    pad: vec2<f32>,
    eye: vec4<f32>,
    // xyz the point looked at, w the field of view (radians, vertical)
    at: vec4<f32>,
    // the backdrop's tint (sRGB), the level's colour
    tint: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
// DATA floats, four to a slot: as many as a WebGL2 uniform holds (it has no
// storage buffers).
@group(0) @binding(1) var<uniform> data: array<vec4<f32>, 1024>;
fn D(i: i32) -> f32 { let k = clamp(i, 0, 4095); return data[k / 4][k % 4]; }

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;

// ---------- shapes ----------

fn rot2(a: f32) -> mat2x2<f32> { let c = cos(a); let s = sin(a); return mat2x2<f32>(c, s, -s, c); }
fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}
fn sd_rbox(p: vec3<f32>, b: vec3<f32>, r: f32) -> f32 { return sd_box(p, b - vec3<f32>(r)) - r; }
fn sd_sphere(p: vec3<f32>, r: f32) -> f32 { return length(p) - r; }
// A cylinder along y: radius r, half height h.
fn sd_cyl(p: vec3<f32>, r: f32, h: f32) -> f32 {
    let d = abs(vec2<f32>(length(p.xz), p.y)) - vec2<f32>(r, h);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0)));
}
// A torus in the xz plane.
fn sd_torus(p: vec3<f32>, R: f32, r: f32) -> f32 { return length(vec2<f32>(length(p.xz) - R, p.y)) - r; }
fn sd_capsule(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - r;
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn smax(a: f32, b: f32, k: f32) -> f32 { return -smin(-a, -b, k); }
fn U2(d: f32, m: f32) -> vec2<f32> { return vec2<f32>(d, m); }
fn un(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return select(b, a, a.x < b.x); }
fn hash(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453); }
fn hash3(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(hash(p), hash(p + vec3<f32>(17.3, 5.1, 2.9)), hash(p + vec3<f32>(3.7, 29.1, 11.3)));
}
// The ray's entry and exit of a ball at c, radius r (exit < entry: missed).
fn ball(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, r: f32) -> vec2<f32> {
    let oc = ro - c;
    let b = dot(oc, rd);
    let h = b * b - dot(oc, oc) + r * r;
    if (h < 0.0) { return vec2<f32>(1.0, -1.0); }
    let s = sqrt(h);
    return vec2<f32>(-b - s, -b + s);
}
