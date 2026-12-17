// Scene 00's arbor on the GPU (s00.rs): every dendrite segment and every
// attraction point of the space colonisation splatted, additive and fixed
// point, into a 1280x720 picture seen from the scene's camera (gstate: the
// camera at 0, the picture from IMG, 3 u32 a pixel). NODES, ATTS and PARTS
// are prepended by s00.rs.

const IMG: u32 = 64u;
const PW: u32 = 1280u;
const PH: u32 = 720u;

// per segment 12 floats: node xyz, r; parent's xyz, birth; branch, s, parent's s, tip
@group(0) @binding(0) var<storage, read_write> segs: array<f32>;
@group(0) @binding(1) var<storage, read_write> volt: array<f32>;
@group(0) @binding(2) var<storage, read_write> st: array<atomic<u32>>;
// camera (8), grown, morph, u, t, the five weights, still growing
@group(0) @binding(3) var<storage, read_write> par: array<f32>;
@group(0) @binding(4) var<storage, read_write> att: array<vec4<f32>>;
fn touch() { _ = segs[0]; _ = volt[0]; _ = atomicLoad(&st[0]); _ = par[0]; _ = att[0]; }

fn hsh(n: u32) -> f32 {
    var s = n * 747796405u + 2891336453u;
    s = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return f32((s >> 22u) ^ s) / 4294967295.0;
}

struct Cam { eye: vec3<f32>, fw: vec3<f32>, rt: vec3<f32>, up: vec3<f32>, f: f32 };
fn cam() -> Cam {
    let eye = vec3<f32>(par[0], par[1], par[2]);
    let fw = normalize(vec3<f32>(par[4], par[5], par[6]) - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    return Cam(eye, fw, rt, cross(rt, fw), 0.5 / tan(par[3] * 0.5));
}
// A point's pixel (x, y) and depth.
fn proj(c: Cam, p: vec3<f32>) -> vec3<f32> {
    let q = p - c.eye;
    let z = dot(q, c.fw);
    let uv = vec2<f32>(dot(q, c.rt), dot(q, c.up)) * c.f / max(z, 1e-3);
    return vec3<f32>(uv.x * f32(PH) + 0.5 * f32(PW), -uv.y * f32(PH) + 0.5 * f32(PH), z);
}

fn put(x: i32, y: i32, c: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(PW) || y >= i32(PH)) { return; }
    let q = vec3<u32>(clamp(c * 65536.0, vec3<f32>(0.0), vec3<f32>(1e8)));
    if (q.x + q.y + q.z == 0u) { return; }
    let at = IMG + (u32(y) * PW + u32(x)) * 3u;
    atomicAdd(&st[at], q.x);
    atomicAdd(&st[at + 1u], q.y);
    atomicAdd(&st[at + 2u], q.z);
}

// Hidden behind the soma (a sphere of 0.42 at the origin)?
fn behind(c: Cam, p: vec3<f32>) -> bool {
    let d = p - c.eye;
    let l = length(d);
    let rd = d / l;
    let b = dot(c.eye, rd);
    let h = b * b - dot(c.eye, c.eye) + 0.4 * 0.4;
    return h > 0.0 && (-b - sqrt(h)) < l - 0.02 && (-b - sqrt(h)) > 0.0;
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x < PW * PH * 3u) { atomicStore(&st[IMG + id.x], 0u); }
}

fn k_in(k: f32) -> vec3<f32> { return vec3<f32>(-3.0, 1.6 - 0.8 * k, 0.0); }
// A point of branch k at path s, folded onto its input line by the morph.
fn fold(p: vec3<f32>, k: f32, s: f32, m: f32) -> vec3<f32> {
    let tgt = mix(normalize(k_in(k)) * 0.42, k_in(k), s);
    return mix(p, tgt, m);
}

@compute @workgroup_size(64)
fn splat_seg(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x / PARTS;
    let part = id.x % PARTS;
    if (i >= NODES) { return; }
    let b0 = i * 12u;
    let node = vec3<f32>(segs[b0], segs[b0 + 1u], segs[b0 + 2u]);
    let r = segs[b0 + 3u];
    let pp = vec3<f32>(segs[b0 + 4u], segs[b0 + 5u], segs[b0 + 6u]);
    let birth = segs[b0 + 7u];
    let k = segs[b0 + 8u];
    let s1 = segs[b0 + 9u];
    let s0 = segs[b0 + 10u];
    let grown = par[8];
    let f = clamp(grown - birth + 1.0, 0.0, 1.0);
    if (f <= 0.0) { return; }
    let m0 = par[9];
    // the tips fold first, the trunks last
    let mm = smoothstep(0.0, 1.0, clamp(m0 * 1.7 - (1.0 - s1) * 0.7, 0.0, 1.0));
    let c = cam();
    let a = fold(pp, k, s0, mm);
    let b = fold(mix(pp, node, f), k, mix(s0, s1, f), mm);
    let pa = proj(c, a);
    let pb = proj(c, b);
    if (pa.z < 0.06 || pb.z < 0.06) { return; }
    let span = pb.xy - pa.xy;
    let lpx = length(span);
    let z = 0.5 * (pa.z + pb.z);
    let rw = mix(r, 0.006, mm);
    let rpx = rw * c.f * f32(PH) / z;
    let sig = clamp(rpx * 0.8, 0.6, 4.5);
    let gap = max(sig * 0.75, 0.8);
    let n = u32(clamp(ceil(lpx / gap), 1.0, 160.0));
    // colour: the membrane's stain, the voltage's fire, the growth cone's
    // white, then the input's weight (orange adds, blue takes away)
    let v = volt[i];
    let depth = clamp(r / 0.04, 0.0, 1.0);
    let mem = mix(vec3<f32>(0.07, 0.3, 0.55), vec3<f32>(0.25, 0.75, 0.8), depth) * (0.55 + 0.45 * hsh(i));
    let fire = vec3<f32>(1.0, 0.5, 0.15) * (v * v * 2.2) + vec3<f32>(1.0, 0.9, 0.7) * pow(v, 6.0) * 0.8;
    let cone = vec3<f32>(0.85, 0.95, 1.0) * (1.0 - smoothstep(0.0, 1.5, grown - birth)) * 1.4 * par[17];
    let w = par[12u + u32(k)];
    let wc = select(vec3<f32>(0.12, 0.4, 1.0), vec3<f32>(1.0, 0.45, 0.06), w >= 0.0) * (0.5 + 0.6 * min(abs(w), 2.0));
    // folded onto one line, the thousands share it: fade them as they land
    let bio = mem + fire + cone;
    var col = mix(bio, wc, smoothstep(0.0, 0.6, mm)) * (1.0 - 0.94 * smoothstep(0.55, 1.0, mm));
    // nearer is brighter; thin twigs cover less of their pixels
    col *= 2.4 / (z * 0.5 + 1.2) * clamp(rpx * 1.6, 0.25, 1.0) * (gap / (2.5066 * sig));
    let ri = i32(ceil(sig * 2.2));
    for (var j = part; j < n; j += PARTS) {
        let q = (f32(j) + 0.5) / f32(n);
        if (behind(c, mix(a, b, q))) { continue; }
        let px = pa.xy + span * q;
        let cx = i32(floor(px.x));
        let cy = i32(floor(px.y));
        for (var dy = -ri; dy <= ri; dy++) {
            for (var dx = -ri; dx <= ri; dx++) {
                let d = vec2<f32>(f32(cx + dx) + 0.5, f32(cy + dy) + 0.5) - px;
                let g = exp(-dot(d, d) / (2.0 * sig * sig));
                if (g > 0.01) { put(cx + dx, cy + dy, col * g); }
            }
        }
    }
}

// The attraction points: faint motes waiting, a flash when a branch reaches
// them and they are used up.
@compute @workgroup_size(64)
fn splat_att(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= ATTS) { return; }
    let a = att[i];
    let grown = par[8];
    let fade = 1.0 - smoothstep(0.35, 0.6, par[10]);
    if (fade <= 0.0) { return; }
    var col = vec3<f32>(0.3, 0.45, 0.7) * (0.05 + 0.04 * sin(par[11] * 3.0 + f32(i)));
    if (a.w >= 0.0) {
        let since = grown - a.w;
        if (since >= 0.0) {
            col = vec3<f32>(1.0, 0.9, 0.7) * exp(-since * 0.6) * 1.5;
        }
    }
    let c = cam();
    let p = proj(c, a.xyz);
    if (p.z < 0.1 || behind(c, a.xyz)) { return; }
    col *= fade * 2.0 / (p.z * 0.5 + 1.0);
    let fl = floor(p.xy - 0.5);
    let fr = p.xy - 0.5 - fl;
    let x = i32(fl.x);
    let y = i32(fl.y);
    put(x, y, col * (1.0 - fr.x) * (1.0 - fr.y));
    put(x + 1, y, col * fr.x * (1.0 - fr.y));
    put(x, y + 1, col * (1.0 - fr.x) * fr.y);
    put(x + 1, y + 1, col * fr.x * fr.y);
}
