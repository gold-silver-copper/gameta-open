// Scene 06 (kohonen): a 128x128 self-organising map as a silk veil over a
// marble bust (sim/s06.rs). On the GPU it learns points on the bust's face,
// neck and shoulders and settles over them as its neighbourhood shrinks; a
// second map on the same net learns colours, and the veil's grey noise
// orders itself into a rainbow. The GPU publishes the net (gstate: nodes at
// K06_NODE, eight floats each), rasterises which quad of it each pixel sees
// (K06_VIS) and its shadow from the key light (K06_SHC; the bust's own,
// baked once, at K06_SHB); here the ray meets that quad exactly, and the
// veil is lit as a surface: shadowed, occluded, with the net's threads.

const K06_NODE: i32 = 64;
const K06_N: i32 = 128;
const K06_VIS: i32 = 131136;
const K06_VW: i32 = 1280;
const K06_VH: i32 = 720;
const K06_SHC: i32 = 1052736;
const K06_SHB: i32 = 2101312;
const K06_SW: i32 = 1024;
const K06_LC: vec3<f32> = vec3<f32>(0.0, -0.1, 0.0);
const K06_LR: f32 = 1.7;

// ---- k06 bust: the compute shaders sample the same marble (s06.rs) ----
fn k06_smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn k06_smax(a: f32, b: f32, k: f32) -> f32 { return -k06_smin(-a, -b, k); }
fn k06_ell(p: vec3<f32>, r: vec3<f32>) -> f32 {
    let k0 = length(p / r);
    let k1 = length(p / (r * r));
    return k0 * (k0 - 1.0) / max(k1, 1e-6);
}
fn k06_cap(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - r;
}
fn k06_cone(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r1: f32, r2: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(r1, r2, h);
}
fn k06_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

// The head about its centre, turned a little to its left and down.
fn k06_head(q: vec3<f32>) -> f32 {
    let m = vec3<f32>(abs(q.x), q.y, q.z);
    // skull, forehead, the face's mass, the jaw to the chin
    var d = k06_ell(q - vec3<f32>(0.0, 0.1, -0.03), vec3<f32>(0.3, 0.37, 0.39));
    d = k06_smin(d, k06_ell(q - vec3<f32>(0.0, 0.14, 0.1), vec3<f32>(0.25, 0.24, 0.26)), 0.1);
    d = k06_smin(d, k06_ell(q - vec3<f32>(0.0, -0.12, 0.12), vec3<f32>(0.205, 0.25, 0.24)), 0.1);
    d = k06_smin(d, k06_cap(m, vec3<f32>(0.2, -0.08, -0.06), vec3<f32>(0.065, -0.33, 0.2), 0.05), 0.09);
    d = k06_smin(d, k06_ell(q - vec3<f32>(0.0, -0.345, 0.245), vec3<f32>(0.07, 0.06, 0.065)), 0.05);
    // cheekbones and the brow
    d = k06_smin(d, k06_ell(m - vec3<f32>(0.15, -0.03, 0.24), vec3<f32>(0.075, 0.05, 0.07)), 0.06);
    d = k06_smin(d, k06_cap(m, vec3<f32>(0.0, 0.075, 0.355), vec3<f32>(0.15, 0.07, 0.305), 0.03), 0.04);
    // the face's features, only near the face (they never reach past 0.3)
    if (length(q - vec3<f32>(0.0, -0.08, 0.36)) < 0.3) {
        // the sockets and the blank classical eyes in them
        d = k06_smax(d, -k06_ell(m - vec3<f32>(0.1, 0.01, 0.36), vec3<f32>(0.055, 0.035, 0.05)), 0.035);
        d = k06_smin(d, length(m - vec3<f32>(0.1, 0.0, 0.283)) - 0.05, 0.012);
        // the nose: bridge to tip, its wings, the nostrils under them
        d = k06_smin(d, k06_cone(q, vec3<f32>(0.0, 0.07, 0.372), vec3<f32>(0.0, -0.118, 0.452), 0.018, 0.024), 0.02);
        d = k06_smin(d, k06_ell(q - vec3<f32>(0.0, -0.128, 0.446), vec3<f32>(0.026, 0.022, 0.024)), 0.012);
        d = k06_smin(d, k06_ell(m - vec3<f32>(0.03, -0.128, 0.418), vec3<f32>(0.022, 0.018, 0.024)), 0.012);
        d = k06_smax(d, -k06_ell(m - vec3<f32>(0.016, -0.148, 0.432), vec3<f32>(0.009, 0.006, 0.011)), 0.005);
        // the mouth: its mound, the lips, the line between them
        d = k06_smin(d, k06_ell(q - vec3<f32>(0.0, -0.21, 0.29), vec3<f32>(0.11, 0.085, 0.09)), 0.05);
        d = k06_smin(d, k06_ell(q - vec3<f32>(0.0, -0.198, 0.375), vec3<f32>(0.065, 0.018, 0.028)), 0.012);
        d = k06_smin(d, k06_ell(q - vec3<f32>(0.0, -0.24, 0.367), vec3<f32>(0.055, 0.02, 0.028)), 0.012);
        d = k06_smax(d, -k06_box(q - vec3<f32>(0.0, -0.219 - 0.25 * q.x * q.x, 0.39), vec3<f32>(0.05, 0.0025, 0.03)), 0.006);
    }
    // the ears, hollowed
    if (length(m - vec3<f32>(0.3, 0.0, -0.05)) < 0.16) {
        d = k06_smin(d, k06_ell(m - vec3<f32>(0.3, 0.0, -0.05), vec3<f32>(0.03, 0.09, 0.055)), 0.02);
        d = k06_smax(d, -k06_ell(m - vec3<f32>(0.326, 0.0, -0.045), vec3<f32>(0.014, 0.065, 0.035)), 0.01);
    }
    // hair in curls above a hairline, low over the nape
    let line = mix(-0.22, 0.25, smoothstep(-0.38, 0.3, q.z));
    let hair = smoothstep(0.0, 0.05, q.y - line) * smoothstep(0.42, 0.3, q.z);
    if (hair > 0.0 && d < 0.08) {
        let curl = sin(q.x * 42.0 + 2.0 * sin(q.y * 31.0)) * sin(q.y * 38.0 + 2.0 * sin(q.z * 27.0)) * sin(q.z * 41.0 + q.x * 13.0);
        d -= hair * (0.022 + 0.01 * curl);
    } else {
        d -= hair * 0.022;
    }
    return d;
}

// The bust: head, neck, shoulders and chest cut as a herm, on its socle.
fn k06_bust(p: vec3<f32>) -> f32 {
    var q = p - vec3<f32>(0.0, 0.6, 0.0);
    let yaw = 0.24;
    q = vec3<f32>(q.x * cos(yaw) - q.z * sin(yaw), q.y, q.x * sin(yaw) + q.z * cos(yaw));
    let pitch = 0.07;
    q = vec3<f32>(q.x, q.y * cos(pitch) - q.z * sin(pitch), q.y * sin(pitch) + q.z * cos(pitch));
    // the head only where it can matter: its bound, else its sculpture
    var d = length(q - vec3<f32>(0.0, 0.0, 0.08)) - 0.56;
    if (d < 0.12) { d = k06_head(q); }
    let m = vec3<f32>(abs(p.x), p.y, p.z);
    d = k06_smin(d, k06_cap(p, vec3<f32>(0.0, 0.42, -0.06), vec3<f32>(0.0, -0.25, -0.02), 0.14), 0.08);
    d = k06_smin(d, k06_cap(m, vec3<f32>(0.16, 0.5, -0.08), vec3<f32>(0.04, -0.17, 0.11), 0.04), 0.05);
    d = k06_smin(d, k06_cap(m, vec3<f32>(0.08, 0.05, -0.1), vec3<f32>(0.6, -0.32, -0.08), 0.12), 0.12);
    d = k06_smin(d, k06_ell(p - vec3<f32>(0.0, -0.55, -0.02), vec3<f32>(0.62, 0.38, 0.3)), 0.15);
    d = k06_smin(d, k06_ell(m - vec3<f32>(0.2, -0.47, 0.13), vec3<f32>(0.2, 0.14, 0.12)), 0.08);
    d = k06_smin(d, k06_ell(m - vec3<f32>(0.58, -0.4, -0.05), vec3<f32>(0.15, 0.2, 0.17)), 0.08);
    d = k06_smin(d, k06_cap(m, vec3<f32>(0.05, -0.21, 0.12), vec3<f32>(0.42, -0.24, 0.02), 0.022), 0.03);
    d = k06_smax(d, -(length(p - vec3<f32>(0.0, -0.19, 0.16)) - 0.04), 0.03);
    // the herm's cuts: the arms, a curved base, a flat back
    d = k06_smax(d, abs(p.x) - 0.7, 0.03);
    d = k06_smax(d, -0.86 + 0.3 * p.x * p.x - p.y, 0.03);
    d = k06_smax(d, -p.z - 0.33, 0.03);
    // the socle, waisted
    let s = clamp((-0.86 - p.y) / 0.19, 0.0, 1.0);
    let socle = max(length(p.xz) - (0.15 + 0.1 * s * s), abs(p.y + 0.95) - 0.1);
    return k06_smin(d, socle, 0.04);
}

// What casts the bust's shadow: the bust and its plinth.
fn k06_set(p: vec3<f32>) -> f32 {
    return min(k06_bust(p), k06_box(p - vec3<f32>(0.0, -1.3, 0.0), vec3<f32>(0.6, 0.25, 0.6)) - 0.02);
}
// ---- end k06 bust ----

fn map_06(p: vec3<f32>) -> vec2<f32> {
    // a round of dark polished floor in the gallery's dark (no grazing
    // floor to the horizon: rays past it leave at once), a black plinth
    // with a brass band, the marble
    var r = U2(max(p.y + 1.55, length(p.xz) - 3.2), 2.0);
    r = un(r, U2(sd_box(p - vec3<f32>(0.0, -1.3, 0.0), vec3<f32>(0.6, 0.25, 0.6)) - 0.02, 2.0));
    r = un(r, U2(sd_box(p - vec3<f32>(0.0, -1.12, 0.0), vec3<f32>(0.63, 0.018, 0.63)) - 0.004, 1.0));
    let bb = sd_box(p - vec3<f32>(0.0, -0.02, 0.02), vec3<f32>(0.76, 1.12, 0.62));
    if (bb > r.x) { return r; }
    return un(r, U2(k06_bust(p), 4.0));
}

fn k06_v(i: i32) -> vec3<f32> { return vec3<f32>(G(i), G(i + 1), G(i + 2)); }
fn k06_light() -> vec3<f32> { return normalize(k06_v(8)); }

fn look_06() -> Look {
    var l = look_default(k06_v(0), k06_v(4));
    l.fov = G(3);
    l.top = vec3<f32>(0.022, 0.024, 0.034);
    l.bottom = vec3<f32>(0.002, 0.002, 0.004);
    l.key = k06_light();
    l.key_col = vec3<f32>(0.62, 0.55, 0.45);
    return focus(l, 0.0, G(11));
}

// ---- the veil ----

fn k06_u(i: i32) -> u32 { return bitcast<u32>(G(i)); }
fn k06_np(i: i32) -> vec3<f32> { return k06_v(K06_NODE + i * 8); }

// The ray against quad q of the net (two triangles): (t, s, t') or t < 0.
fn k06_tri(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let pv = cross(rd, e2);
    let det = dot(e1, pv);
    if (abs(det) < 1e-9) { return vec3<f32>(-1.0, 0.0, 0.0); }
    let inv = 1.0 / det;
    let tv = ro - a;
    let u = dot(tv, pv) * inv;
    let qv = cross(tv, e1);
    let v = dot(rd, qv) * inv;
    let t = dot(e2, qv) * inv;
    if (u < 0.0 || v < 0.0 || u + v > 1.0) { return vec3<f32>(-1.0, 0.0, 0.0); }
    return vec3<f32>(t, u, v);
}

fn k06_quad(ro: vec3<f32>, rd: vec3<f32>, q: i32) -> vec3<f32> {
    let x = q % (K06_N - 1);
    let y = q / (K06_N - 1);
    let i = y * K06_N + x;
    let a = k06_np(i);
    let b = k06_np(i + 1);
    let c = k06_np(i + K06_N);
    let d = k06_np(i + K06_N + 1);
    var best = vec3<f32>(-1.0, 0.0, 0.0);
    let h1 = k06_tri(ro, rd, a, b, c);
    if (h1.x > 0.0) { best = h1; }
    let h2 = k06_tri(ro, rd, b, d, c);
    if (h2.x > 0.0 && (best.x < 0.0 || h2.x < best.x)) {
        // b + u (d - b) + v (c - b): in the quad's square, (1 - v, u + v)
        best = vec3<f32>(h2.x, 1.0 - h2.z, h2.y + h2.z);
    }
    return best;
}

// A node's attribute, read across quad q at (s, t).
fn k06_bil(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, st: vec2<f32>) -> vec4<f32> {
    return mix(mix(a, b, st.x), mix(c, d, st.x), st.y);
}
fn k06_col(i: i32) -> vec4<f32> { return unpack4x8unorm(k06_u(K06_NODE + i * 8 + 3)); }
fn k06_nrm(i: i32) -> vec4<f32> { return unpack4x8snorm(k06_u(K06_NODE + i * 8 + 4)); }

// The key light's view: a square map over the set, depth from the light.
fn k06_lspace(p: vec3<f32>, L: vec3<f32>) -> vec3<f32> {
    let lx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), L));
    let ly = cross(L, lx);
    let q = p - K06_LC;
    return vec3<f32>((dot(q, lx) / K06_LR * 0.5 + 0.5) * f32(K06_SW), (dot(q, ly) / K06_LR * 0.5 + 0.5) * f32(K06_SW), 8.0 - dot(q, L));
}

fn k06_lit_in(base: i32, ls: vec3<f32>, bias: f32) -> f32 {
    let f = ls.xy - 0.5;
    let i = vec2<i32>(floor(f));
    let w = f - floor(f);
    var s = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k % 2, k / 2);
        let at = clamp(i + o, vec2<i32>(0), vec2<i32>(K06_SW - 1));
        let dz = bitcast<f32>(k06_u(base + at.y * K06_SW + at.x));
        // (a texel not baked yet reads 0: lit)
        s[k] = select(0.0, 1.0, ls.z <= dz + bias || dz == 0.0);
    }
    return mix(mix(s.x, s.y, w.x), mix(s.z, s.w, w.x), w.y);
}

// 1 lit, 0 in shadow: from the veil, and from the marble.
fn k06_lit(p: vec3<f32>, L: vec3<f32>, bias: f32) -> vec2<f32> {
    let ls = k06_lspace(p, L);
    if (ls.x < 1.0 || ls.y < 1.0 || ls.x > f32(K06_SW - 1) || ls.y > f32(K06_SW - 1)) { return vec2<f32>(1.0); }
    return vec2<f32>(k06_lit_in(K06_SHC, ls, bias), k06_lit_in(K06_SHB, ls, bias * 2.0));
}

// The same with one tap of each map, for the beam's many samples.
fn k06_lit1(p: vec3<f32>, L: vec3<f32>, bias: f32) -> vec2<f32> {
    let ls = k06_lspace(p, L);
    let at = clamp(vec2<i32>(floor(ls.xy)), vec2<i32>(0), vec2<i32>(K06_SW - 1));
    let o = at.y * K06_SW + at.x;
    let c = bitcast<f32>(k06_u(K06_SHC + o));
    let b = bitcast<f32>(k06_u(K06_SHB + o));
    return vec2<f32>(select(0.0, 1.0, ls.z <= c + bias), select(0.0, 1.0, ls.z <= b + bias * 2.0 || b == 0.0));
}

fn k06_key(x: i32, y: i32) -> u32 {
    if (x < 0 || y < 0 || x >= K06_VW || y >= K06_VH) { return 0xffffffffu; }
    return k06_u(K06_VIS + y * K06_VW + x);
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_06();
    let L = l.key;
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let cs = max(dot(rd, fw), 1e-3);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / cs;
    let pix = vec2<f32>(uv.x * f32(K06_VH) + 0.5 * f32(K06_VW), -uv.y * f32(K06_VH) + 0.5 * f32(K06_VH));
    let ip = vec2<i32>(floor(pix));
    // The quad this pixel saw nearest; at an edge, its neighbours'.
    var tc = min(tmax, 60.0);
    var hit = vec3<f32>(-1.0, 0.0, 0.0);
    var hq = -1;
    let k0 = k06_key(ip.x, ip.y);
    var tried = 0xffffffffu;
    if (k0 != 0xffffffffu) {
        let h = k06_quad(ro, rd, i32(k0 & 0x3fffu));
        tried = k0 & 0x3fffu;
        if (h.x > 0.0 && h.x < tc) { hit = h; hq = i32(tried); tc = h.x; }
    }
    if (hq < 0) {
        for (var k = 0; k < 9; k++) {
            if (k == 4) { continue; }
            let kk = k06_key(ip.x + k % 3 - 1, ip.y + k / 3 - 1);
            if (kk == 0xffffffffu || (kk & 0x3fffu) == tried) { continue; }
            tried = kk & 0x3fffu;
            let h = k06_quad(ro, rd, i32(tried));
            if (h.x > 0.0 && h.x < tc) { hit = h; hq = i32(tried); tc = h.x; }
        }
    }
    var col = vec3<f32>(0.0);
    var a = 0.0;
    if (hq >= 0) {
        let x = hq % (K06_N - 1);
        let y = hq / (K06_N - 1);
        let i = y * K06_N + x;
        let st = hit.yz;
        let p = ro + rd * hit.x;
        let nw = k06_bil(k06_nrm(i), k06_nrm(i + 1), k06_nrm(i + K06_N), k06_nrm(i + K06_N + 1), st);
        var n = normalize(nw.xyz + vec3<f32>(0.0, 1e-4, 0.0));
        let ao = clamp(nw.w * 0.5 + 0.5, 0.0, 1.0);
        let back = dot(n, rd) > 0.0;
        if (back) { n = -n; }
        let cw = k06_bil(k06_col(i), k06_col(i + 1), k06_col(i + K06_N), k06_col(i + K06_N + 1), st);
        var alb = cw.rgb * cw.rgb;
        if (back) { alb *= 0.55; }
        // the net's threads, where its quads are big enough on screen to show them
        let qpx = length(k06_np(i + 1) - k06_np(i)) * f * f32(K06_VH) / max(hit.x * cs, 1e-3);
        let e = min(min(st.x, 1.0 - st.x), min(st.y, 1.0 - st.y));
        let thread = (1.0 - smoothstep(0.0, clamp(1.2 / max(qpx, 1e-3), 0.04, 0.5), e)) * smoothstep(2.5, 7.0, qpx);
        alb *= 1.0 - 0.35 * thread;
        // silk: wrapped key in the shadows of veil and marble, sheen, a sharp highlight
        let sh = k06_lit(p + n * 0.012, L, 0.012);
        let shadow = sh.x * sh.y;
        let ndl = dot(n, L);
        let wrap = max((ndl + 0.3) / 1.3, 0.0);
        let v = -rd;
        let hv = normalize(L + v);
        let fres = pow(1.0 - max(dot(n, v), 0.0), 4.0);
        var c = alb * l.key_col * wrap * shadow * 2.1;
        c += alb * (0.55 + 0.45 * n.y) * 0.16 * ao;
        c += mix(alb, vec3<f32>(1.0), 0.35) * fres * (0.25 + 0.6 * shadow) * ao * 0.7;
        c += l.key_col * pow(max(dot(n, hv), 0.0), 60.0) * 0.8 * shadow;
        let kick = normalize(vec3<f32>(-L.x, 0.25, -L.z));
        c += vec3<f32>(0.3, 0.4, 0.6) * pow(max(dot(n, kick), 0.0), 3.0) * 0.35 * ao;
        col = c * ao;
        a = 1.0;
    } else if (tmax < 50.0) {
        // the veil's shadow on the marble, the plinth and the floor
        let p = ro + rd * tmax;
        let s = k06_lit(p, L, 0.02).x;
        if (s < 0.999) {
            let n = calc_normal(p);
            a = (1.0 - s) * 0.75 * smoothstep(0.0, 0.3, dot(n, L));
        }
    }
    // The key's beam through the gallery's dust, with both shadows in it.
    let oc = ro - K06_LC;
    let b = dot(oc, rd);
    let disc = b * b - dot(oc, oc) + 2.4 * 2.4;
    if (disc > 0.0) {
        let t0 = max(-b - sqrt(disc), 0.0);
        let t1 = min(-b + sqrt(disc), tc);
        if (t1 > t0) {
            let steps = 10;
            let dt = (t1 - t0) / f32(steps);
            var t = t0 + dt * hash(vec3<f32>(rd * 731.0 + T));
            var beam = 0.0;
            for (var k = 0; k < steps; k++) {
                let p = ro + rd * t;
                let ls = k06_lit1(p, L, 0.01);
                // a soft-edged spot, round about the light's axis
                let q = p - K06_LC;
                let r = length(q - L * dot(q, L));
                beam += ls.x * ls.y * smoothstep(1.5, 0.7, r) * (0.75 + 0.25 * sin(dot(p, vec3<f32>(3.1, 5.3, 2.7)) + T * 0.4));
                t += dt;
            }
            let ph = 0.4 + 1.2 * pow(max(dot(rd, L), 0.0), 6.0);
            col += l.key_col * beam * dt * 0.03 * ph;
        }
    }
    // the film's thread: the constellation of neurons in the dark above and
    // behind the bust (drawn at 2.5 times the scale, so its stars are fine points)
    let sc = 0.4;
    let br = brain(ro / sc, rd, tc / sc, vec3<f32>(0.75, 1.7, -2.2) / sc, 0.85 / sc, 6.0 / 11.0, M().w);
    col += br.rgb * 0.8;
    return vec4<f32>(col, a);
}
