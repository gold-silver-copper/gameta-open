// Scene 03's GPU: the black hole's image as a telescope sees it. Every
// pixel of a 256x256 image (impact coordinates alpha, beta over +-FOV M,
// the eye 17 degrees off the spin axis, like M87*) is a photon traced back
// through the Schwarzschild metric (x'' = -3/2 h^2 x / r^5, M = 1),
// collecting the light of an optically thin, turbulent, rotating hot flow
// along the way: emissivity j times g^3 (g the redshift src0 the gas's
// orbit and gravity). Rays that skim the photon sphere pass through the
// glow again and again: the bright photon ring round the dark shadow.
// Then a separable Gaussian blur of sigma pixels (the telescope's beam).
//
// st: [0..16) header (t, sigma in pixels, fov in M, inclination, ...);
// src0 IMG the sharp image, src0 TMP the half-blurred one, src0 OUT the
// one shown (N x N floats each).

const N: u32 = 256u;
const IMG: u32 = 16u;
const TMP: u32 = 65552u;
const OUT: u32 = 131088u;

@group(0) @binding(0) var<storage, read_write> st: array<f32>;
fn touch() { _ = st[0]; }

fn hash(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453); }
fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), w.x);
    let b = mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), w.x);
    let c = mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), w.x);
    let d = mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), w.x);
    return mix(mix(a, b, w.y), mix(c, d, w.y), w.z);
}

fn acc(x: vec3<f32>, h2: f32) -> vec3<f32> {
    let r2 = dot(x, x);
    let r = sqrt(r2);
    return -1.5 * h2 * x / (r2 * r2 * r);
}

// The hot flow: a thick torus round +y, falling off as r^-2.5, its
// clumps sheared round at the orbital rate.
fn emit(x: vec3<f32>, l_y: f32, tm: f32) -> f32 {
    let r = length(x);
    if (r < 2.05 || r > 26.0) { return 0.0; }
    let rc = max(length(x.xz), 0.3);
    let hgt = x.y / (0.42 * r);
    var om = pow(max(rc, 6.0), -1.5);
    if (rc < 6.0) { om = pow(6.0, -1.5) * pow(6.0 / rc, 1.6) * 0.9; }
    // the gas's four-velocity: u^t = 1 / sqrt(1 - 2/r - rc^2 om^2)
    let k = 1.0 - 2.0 / r - rc * rc * om * om;
    if (k <= 0.02) { return 0.0; }
    let ut = 1.0 / sqrt(k);
    let g = 1.0 / (ut * (1.0 + om * l_y));
    let ang = atan2(x.x, x.z) - om * tm;
    let q = vec3<f32>(cos(ang) * 2.0, sin(ang) * 2.0, log(r) * 4.0 + x.y * 0.5);
    let clump = 0.35 + 1.3 * noise(q) * noise(q * 2.1 + 5.0);
    let rho = pow(r, -3.5) * exp(-r / 4.5) * exp(-0.5 * hgt * hgt) * smoothstep(2.05, 3.5, r);
    return rho * clump * g * g * g;
}

@compute @workgroup_size(8, 8)
fn render(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N || id.y >= N) { return; }
    let tm = st[0] * 10.0;
    let fov = st[2];
    let inc = st[3];
    let o = vec3<f32>(sin(inc), cos(inc), 0.0);
    let eb = normalize(vec3<f32>(0.0, 1.0, 0.0) - o * cos(inc));
    let ea = cross(eb, o);
    let ab = ((vec2<f32>(id.xy) + 0.5) / f32(N) * 2.0 - 1.0) * fov * vec2<f32>(1.0, -1.0);
    var x = o * 60.0 + ea * ab.x + eb * ab.y;
    var v = -o;
    let lv = cross(x, v);
    let h2 = dot(lv, lv);
    var a = acc(x, h2);
    var sum = 0.0;
    var dl = 0.5;
    for (var s = 0; s < 900; s++) {
        let r = length(x);
        dl = 0.07 * clamp(r * r / 8.0, 1.0, 16.0);
        v += a * (0.5 * dl);
        x += v * dl;
        a = acc(x, h2);
        v += a * (0.5 * dl);
        if (r < 30.0) { sum += emit(x, lv.y, tm) * dl; }
        if (r < 2.0 || (r > 62.0 && dot(x, v) > 0.0)) { break; }
    }
    st[IMG + id.y * N + id.x] = sum;
}

fn kernel(src0: u32, to: u32, horiz: bool, id: vec2<u32>) {
    let sig = st[1];
    var c = 0.0;
    if (sig < 0.3) {
        c = st[src0 + id.y * N + id.x];
    } else {
        let rad = min(i32(ceil(sig * 3.0)), 64);
        var wsum = 0.0;
        for (var k = -rad; k <= rad; k++) {
            let w = exp(-0.5 * f32(k * k) / (sig * sig));
            var p = vec2<i32>(id);
            if (horiz) { p.x += k; } else { p.y += k; }
            if (p.x >= 0 && p.y >= 0 && p.x < i32(N) && p.y < i32(N)) {
                c += w * st[src0 + u32(p.y) * N + u32(p.x)];
            }
            wsum += w;
        }
        c /= wsum;
    }
    st[to + id.y * N + id.x] = c;
}

@compute @workgroup_size(8, 8)
fn blur_h(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N || id.y >= N) { return; }
    kernel(IMG, TMP, true, id.xy);
}

@compute @workgroup_size(8, 8)
fn blur_v(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= N || id.y >= N) { return; }
    kernel(TMP, OUT, false, id.xy);
}
