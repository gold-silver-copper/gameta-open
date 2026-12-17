// KOSMOS 06..11's GPU kit: the bindings every compute pass shares, a hash,
// the camera the CPU flies (P[0..8]: eye, fov, at, spare) and the splat
// that projects a point through that camera into the picture in S (four
// u32 fixed-point channels a pixel: glow rgb and column, from IMG).

@group(0) @binding(0) var<storage, read_write> P: array<f32>;
@group(0) @binding(1) var<storage, read_write> S: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> MT: array<f32>;
@group(0) @binding(3) var<storage, read_write> A: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> V: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> W: array<atomic<i32>>;
@group(0) @binding(6) var<storage, read_write> X: array<f32>;

fn touch() { _ = P[0]; _ = atomicLoad(&S[0]); _ = MT[0]; _ = A[0]; _ = V[0]; _ = atomicLoad(&W[0]); _ = X[0]; }

const PW: u32 = 960u;
const PH: u32 = 540u;
const IMG: u32 = 64u;
const KPI: f32 = 3.14159265;
const KTAU: f32 = 6.2831853;
// the picture's fixed point: 4096 a unit of glow
const FIX: f32 = 4096.0;

fn hsh(x0: u32) -> u32 {
    var x = x0 * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
fn rnd(i: u32, s: u32) -> f32 { return f32(hsh(i * 1013u + hsh(s + 17u)) >> 8u) / 16777216.0; }
fn gss(i: u32, s: u32) -> f32 {
    let a = max(rnd(i, s), 1e-6);
    let b = rnd(i, s + 7919u);
    return sqrt(-2.0 * log(a)) * cos(KTAU * b);
}

// Writes a float into the state header (the fragment shader reads it, G(i)).
fn hput(i: u32, v: f32) { atomicStore(&S[i], bitcast<u32>(v)); }

struct Cam { eye: vec3<f32>, fw: vec3<f32>, rt: vec3<f32>, up: vec3<f32>, f: f32 };

fn cam() -> Cam {
    let eye = vec3<f32>(P[0], P[1], P[2]);
    let at = vec3<f32>(P[4], P[5], P[6]);
    let fw = normalize(at - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    return Cam(eye, fw, rt, up, 0.5 / tan(P[3] * 0.5));
}

fn kput(x: i32, y: i32, c: vec4<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 4u;
    let q = vec4<u32>(clamp(c, vec4<f32>(0.0), vec4<f32>(64.0)) * FIX);
    if (q.x > 0u) { atomicAdd(&S[at], q.x); }
    if (q.y > 0u) { atomicAdd(&S[at + 1u], q.y); }
    if (q.z > 0u) { atomicAdd(&S[at + 2u], q.z); }
    if (q.w > 0u) { atomicAdd(&S[at + 3u], q.w); }
}

// The point p, glowing col, with column `tau` (what it hides behind it), a
// ball of world radius `size`: a bilinear dot when small, a soft disc up to
// a few pixels when near.
fn splat(c: Cam, p0: vec3<f32>, col: vec3<f32>, tau: f32, size: f32) {
    let p = p0 - c.eye;
    let z = dot(p, c.fw);
    if (z < 0.02) { return; }
    let uv = vec2<f32>(dot(p, c.rt), dot(p, c.up)) * c.f / z;
    let px = vec2<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH));
    if (px.x < -6.0 || px.y < -6.0 || px.x > f32(PW) + 6.0 || px.y > f32(PH) + 6.0) { return; }
    let v = vec4<f32>(col, tau);
    let rad = size * f32(PH) * c.f / z;
    if (rad < 0.9) {
        let fl = floor(px - 0.5);
        let fr = px - 0.5 - fl;
        let x = i32(fl.x);
        let y = i32(fl.y);
        kput(x, y, v * (1.0 - fr.x) * (1.0 - fr.y));
        kput(x + 1, y, v * fr.x * (1.0 - fr.y));
        kput(x, y + 1, v * (1.0 - fr.x) * fr.y);
        kput(x + 1, y + 1, v * fr.x * fr.y);
    } else {
        let r = min(rad, 3.0);
        let cx = i32(floor(px.x));
        let cy = i32(floor(px.y));
        let ri = i32(ceil(r));
        let norm = 1.0 / (KPI * r * r * 0.5 + 0.3);
        for (var dy = -ri; dy <= ri; dy++) {
            for (var dx = -ri; dx <= ri; dx++) {
                let d = vec2<f32>(f32(cx + dx) + 0.5, f32(cy + dy) + 0.5) - px;
                let w = exp(-dot(d, d) / (r * r * 0.5));
                if (w > 0.02) { kput(cx + dx, cy + dy, v * w * norm); }
            }
        }
    }
}
