// LERNEN's core (SCHWINGUNG's, with the learning's metrics in the uniform,
// its live state in a storage buffer, and a
// volume pass for fields, waves and clouds: each scene may also define
//   fn vol_NN(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32>
// returning glow (rgb, premultiplied) and opacity (a) along the ray up to
// the surface it hit, tmax). Metrics: M(), M1(); state: D(i).
// MASCHINE's core: the raymarcher, the studio light and the materials.
// Each scene is its own file, scene_NN.wgsl, defining:
//   fn map_NN(p: vec3<f32>) -> vec2<f32>   distance, material id
//   fn look_NN() -> Look                   the camera and the studio
// T is the shot's seconds, B its beats (125 bpm), BAR its bars; LEN the
// shot's length. Materials (the second component of a map):
//   0 steel   1 brass   2 black enamel   3 signal red   4 white ceramic
//   5 copper  6 cast iron   7 chrome   8 glowing hot (orange)   9 electric (blue)
//   10 blueprint white line   11 blued steel (screws, hands)
//   12 dark yellow paint (armour)   13 field grey paint

struct U {
    res: vec2<f32>,
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    // This frame's subpixel offset (the film's temporal anti-aliasing).
    jit: vec2<f32>,
    // The learning's numbers now (ki::Metrics): x loss, y accuracy, z
    // step, w event (a pulse 0..1 on each update); m1: free per scene.
    m: vec4<f32>,
    m1: vec4<f32>,
};
// The algorithm's live state, laid out by each scene (ki::Sim::data):
// weights, points, centroids, a field... read with D(i).
@group(0) @binding(1) var<storage, read> data: array<f32>;
fn D(i: i32) -> f32 { return data[clamp(i, 0, i32(arrayLength(&data)) - 1)]; }
@group(0) @binding(0) var<uniform> u: U;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

var<private> T: f32;
var<private> B: f32;
var<private> BAR: f32;
var<private> LEN: f32;

const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;

struct Look {
    eye: vec3<f32>,
    at: vec3<f32>,
    fov: f32,
    // The studio: the backdrop's top and bottom colour, the key light's
    // direction and colour, and how blueprint the picture is (0..1).
    top: vec3<f32>,
    bottom: vec3<f32>,
    key: vec3<f32>,
    key_col: vec3<f32>,
    blueprint: f32,
};

// Depth of field, a convention any scene may opt into: look_NN returns
// focus(l, dist, blur), sharp at `dist` along the view (0: at l.at) and
// `blur` (0..1, 1 the widest) out of focus elsewhere. Unset, all is sharp.
var<private> DOF: vec2<f32>;
fn focus(l: Look, dist: f32, blur: f32) -> Look {
    DOF = vec2<f32>(select(dist, length(l.at - l.eye), dist <= 0.0), blur);
    return l;
}

fn look_default(eye: vec3<f32>, at: vec3<f32>) -> Look {
    return Look(eye, at, 1.0, vec3<f32>(0.06, 0.065, 0.075), vec3<f32>(0.01), normalize(vec3<f32>(0.6, 0.9, 0.4)), vec3<f32>(1.0, 0.97, 0.92), 0.0);
}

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
// The angle of p in the xz plane, folded into one of n sectors (centred on 0).
fn sector(p: vec2<f32>, n: f32) -> vec2<f32> {
    let a = atan2(p.y, p.x);
    let s = TAU / n;
    let k = round(a / s);
    let b = a - k * s;
    return vec2<f32>(cos(b), sin(b)) * length(p);
}
// A spur gear lying in the xz plane (axis y): `n` teeth, pitch radius r,
// half thickness h, turned by `a` radians. Teeth are trapezoids, a bore
// and four lightening holes are cut.
fn sd_gear(p0: vec3<f32>, n: f32, r: f32, h: f32, a: f32) -> f32 {
    let xz = rot2(a) * p0.xz;
    let m = r * 2.0 / n; // the module: tooth size
    let s = sector(xz, n);
    // a tooth: a trapezoid from the root circle out past the pitch circle
    let tx = s.x - r;
    let w = mix(0.62, 0.32, clamp((tx + m) / (2.0 * m), 0.0, 1.0)) * m;
    let tooth = max(abs(s.y) - w, abs(tx) - m);
    let rr = length(xz);
    var d2 = min(rr - (r - m * 0.9), tooth);
    // the bore and five lightening holes
    d2 = max(d2, -(rr - r * 0.12));
    if (r > 0.25) {
        d2 = max(d2, -(length(sector(xz, 5.0) - vec2<f32>(r * 0.55, 0.0)) - r * 0.17));
    }
    var d = max(d2, abs(p0.y) - h);
    // the web is thinner than rim and hub: a pocket on each face
    let ring = max(rr - (r - m * 2.2), r * 0.25 - rr);
    let pocket = max(ring, h * 0.45 - abs(p0.y));
    return max(d, -pocket);
}
// The phase a gear of n teeth needs to mesh with one of n0 teeth turned by
// a0, its centre in direction `dir` (radians) from the first: both turn at
// pitch speed, the second backwards.
fn mesh_angle(a0: f32, n0: f32, n: f32, dir: f32) -> f32 {
    return -a0 * n0 / n + PI / n + dir * (1.0 + n0 / n);
}
fn U2(d: f32, m: f32) -> vec2<f32> { return vec2<f32>(d, m); }
fn un(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return select(b, a, a.x < b.x); }

fn hash(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453); }

fn M() -> vec4<f32> { return u.m; }
fn M1() -> vec4<f32> { return u.m1; }
