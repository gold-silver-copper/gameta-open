// Scene 06 (topologie): Möbius's strip with a bug walking it, Klein's
// bottle cut open, and a sphere everted through itself (sim/s06.rs). The
// surfaces are dense parametric point clouds splatted on the GPU into a
// visibility buffer (gstate: the header at 0, then depth, normal and
// (surface, u, v) per pixel of 1280 x 720); here each pixel is shaded
// from it: gold where the surface's outside faces us, blue its inside,
// with a fine net of its parameter lines.
//
// The m06_ helpers (reading and shading the buffer) serve scene 07 too.

const M06_W: i32 = 1280;
const M06_H: i32 = 720;
const M06_DEP: i32 = 64;
const M06_NRM: i32 = 921664;
const M06_INF: i32 = 1843264;

struct M06Hit { hit: bool, z: f32, n: vec3<f32>, mat: u32, uv: vec2<f32>, edge: f32 };

fn m06_look() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = max(G(3), 0.3);
    l.top = vec3<f32>(0.012, 0.016, 0.03);
    l.bottom = vec3<f32>(0.002, 0.002, 0.005);
    return l;
}

fn m06_dep(x: i32, y: i32) -> f32 {
    return G(M06_DEP + clamp(y, 0, M06_H - 1) * M06_W + clamp(x, 0, M06_W - 1));
}

fn m06_unoct(e: u32) -> vec3<f32> {
    let p = vec2<f32>(f32(e >> 16u), f32(e & 65535u)) / 65535.0 * 2.0 - 1.0;
    var n = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

// The pixel of the visibility buffer the ray rd looks through.
fn m06_px(rd: vec3<f32>, l: Look) -> vec2<f32> {
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    return vec2<f32>(uv.x * f32(M06_H) + 0.5 * f32(M06_W), -uv.y * f32(M06_H) + 0.5 * f32(M06_H));
}

fn m06_hit(rd: vec3<f32>, l: Look) -> M06Hit {
    let px = m06_px(rd, l);
    let ip = vec2<i32>(floor(px));
    var h = M06Hit(false, 0.0, vec3<f32>(0.0, 1.0, 0.0), 0u, vec2<f32>(0.0), 0.0);
    if (ip.x < 0 || ip.y < 0 || ip.x >= M06_W || ip.y >= M06_H) { return h; }
    let z = m06_dep(ip.x, ip.y);
    // the outline: where depth jumps between neighbours
    var e = 0.0;
    let far = 1e30;
    for (var j = 0; j < 4; j++) {
        let o = select(vec2<i32>(0, select(-1, 1, j == 3)), vec2<i32>(select(-1, 1, j == 1), 0), j < 2);
        let zn = m06_dep(ip.x + o.x, ip.y + o.y);
        let zz = min(z, zn);
        if (zz < far) { e = max(e, clamp((abs(zn - z) / max(zz, 1e-3) - 0.03) * 12.0, 0.0, 1.0)); }
    }
    h.edge = e;
    if (z > far) { return h; }
    let at = M06_NRM - M06_DEP + M06_DEP + ip.y * M06_W + ip.x;
    let nb = bitcast<u32>(G(at));
    let inf = bitcast<u32>(G(M06_INF + ip.y * M06_W + ip.x));
    if (nb == 0u && inf == 0u) { return h; }
    h.hit = true;
    h.z = z;
    h.n = m06_unoct(nb);
    h.mat = inf >> 28u;
    h.uv = vec2<f32>(f32((inf >> 14u) & 16383u), f32(inf & 16383u)) / 16383.0;
    return h;
}

// Gold outside, blue inside, lit by a key and a cool rim; `net` lines
// every 1/nu, 1/nv of the parameters.
fn m06_side(h: M06Hit, rd: vec3<f32>, net: vec2<f32>, glow: f32) -> vec3<f32> {
    let front = dot(h.n, -rd) > 0.0;
    let n = select(-h.n, h.n, front);
    let gold = vec3<f32>(1.0, 0.68, 0.28);
    let blue = vec3<f32>(0.18, 0.42, 1.0);
    let base = select(blue, gold, front);
    let key = normalize(vec3<f32>(0.5, 0.8, 0.3));
    let dif = max(dot(n, key), 0.0);
    let hl = normalize(key - rd);
    let spec = pow(max(dot(n, hl), 0.0), 60.0);
    let fres = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
    var c = base * (0.06 + 0.75 * dif) + vec3<f32>(1.0, 0.95, 0.9) * spec * 0.7;
    c += mix(vec3<f32>(0.35, 0.5, 1.0), base, 0.4) * fres * 0.6;
    // the parameter net: thin lit lines
    if (net.x > 0.0) {
        let g = abs(fract(h.uv * net) - 0.5);
        let line = max(smoothstep(0.43, 0.5, g.x), smoothstep(0.4, 0.5, g.y));
        c += base * line * (0.35 + glow);
    }
    return c;
}

fn m06_backdrop(rd: vec3<f32>) -> vec3<f32> {
    let g = 0.5 + 0.5 * rd.y;
    var c = mix(vec3<f32>(0.002, 0.002, 0.006), vec3<f32>(0.012, 0.018, 0.04), g);
    // a faint far shell of points: the space the surfaces live in
    let q = rd * 90.0;
    let cell = floor(q);
    let r = hash(cell);
    let d = length(fract(q) - 0.5);
    c += vec3<f32>(0.5, 0.6, 1.0) * step(0.985, r) * smoothstep(0.25, 0.0, d) * 0.5;
    return c;
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_06() -> Look {
    return m06_look();
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = m06_look();
    let h = m06_hit(rd, l);
    var c = m06_backdrop(rd);
    let stage = G(12);
    let ev = M().w;
    if (h.hit) {
        if (h.mat == 1u) {
            // the bug: signal red enamel
            let n = select(-h.n, h.n, dot(h.n, -rd) > 0.0);
            let key = normalize(vec3<f32>(0.5, 0.8, 0.3));
            let spec = pow(max(dot(n, normalize(key - rd)), 0.0), 80.0);
            c = vec3<f32>(0.9, 0.06, 0.04) * (0.1 + 0.9 * max(dot(n, key), 0.0)) + vec3<f32>(spec) + vec3<f32>(1.0, 0.2, 0.1) * 0.15;
        } else if (stage < 0.5) {
            c = m06_side(h, rd, vec2<f32>(48.0, 6.0), 0.2 + ev * 0.8);
            // the middle line the bug walks, glowing
            let mid = smoothstep(0.012, 0.0, abs(h.uv.y - 0.5));
            c += vec3<f32>(1.0, 0.9, 0.7) * mid * 0.8;
        } else if (stage < 1.5) {
            c = m06_side(h, rd, vec2<f32>(24.0, 32.0), 0.15);
        } else {
            c = m06_side(h, rd, vec2<f32>(64.0, 24.0), 0.1 + 0.3 * sin(PI * G(11)));
        }
        // depth haze toward the backdrop
        c = mix(c, m06_backdrop(rd), smoothstep(4.0, 9.0, h.z));
    }
    c += vec3<f32>(0.9, 0.95, 1.0) * h.edge * 0.55;
    return vec4<f32>(c, 1.0);
}
