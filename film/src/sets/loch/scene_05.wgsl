// Scene 05 (kerr): a spinning Kerr black hole, a = 0.9 M. Every pixel's
// photon is traced back through the Kerr metric itself: Hamilton's
// equations for a null geodesic in Boyer-Lindquist coordinates (E = 1, L
// and Carter's Q from the pixel's impact coordinates alpha, beta after
// Bardeen), RK4 backwards from a distant eye. The shadow comes out D-shaped,
// flattened on the side where light co-rotates with the hole and shifted
// off centre; the thin disc (from the prograde ISCO, 2.32 M) is beamed and
// redshifted with the Kerr circular-orbit formula
// g = 1 / (u^t (1 - Omega L)), Omega = 1 / (r^1.5 + a).
// A test particle on an eccentric, inclined orbit (integrated on the CPU,
// sim/s05.rs, the same equations with mass) leaves beads along its path,
// lensed like everything else: its orbit precesses (periapsis advance and
// Lense-Thirring nodal precession), and each periapsis it passes is
// marked, stepping round the hole.
// data: [0] beads, [1] periapses; beads [x, y, z, w] from 4 (96); chunk
// bounds [x, y, z, r] from 1024 (24 of 4 beads); periapses [x, y, z, w]
// from 560 (16); the particle now [x, y, z, 1] at 630; the shell they all
// lie in (the least and greatest r, padded by their glow) at 636, the
// periapses' own at 638.
// Cartesian here: x = sqrt(r^2 + a^2) sin(th) cos(ph), y = r cos(th),
// z = sqrt(r^2 + a^2) sin(th) sin(ph); the spin along +y.

const H05_A: f32 = 0.9;
const H05_R0: f32 = 70.0;

fn h05_inc() -> f32 {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    return radians(mix(62.0, 87.0, smoothstep(0.05, 0.6, s)));
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_05() -> Look {
    var l = look_default(vec3<f32>(0.0, 0.0, 10.0), vec3<f32>(0.0));
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    l.fov = mix(0.62, 0.42, smoothstep(0.0, 1.0, s));
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    return l;
}

// The derivative of (r, th, ph) and (p_r, p_th) for a photon of E = 1 and
// angular momentum L (Hamilton's equations, on shell).
struct H05S { x: vec3<f32>, p: vec2<f32> };

fn h05_rhs(s: H05S, L: f32) -> H05S {
    let a = H05_A;
    let r = s.x.x;
    let sn = max(abs(sin(s.x.y)), 1e-3);
    let cs = cos(s.x.y);
    let sg = r * r + a * a * cs * cs;
    let dl = r * r - 2.0 * r + a * a;
    let P = r * r + a * a - a * L;
    var o: H05S;
    o.x = vec3<f32>(dl * s.p.x / sg, s.p.y / sg, ((L - a * sn * sn) / (sn * sn) + a * P / dl) / sg);
    let ar = 2.0 * (r - 1.0) * s.p.x * s.p.x - (4.0 * r * P * dl - P * P * 2.0 * (r - 1.0)) / (dl * dl);
    o.p = vec2<f32>(-ar / (2.0 * sg), cs * (L * L / (sn * sn * sn) - a * a * sn) / sg);
    return o;
}

fn h05_add(s: H05S, d: H05S, h: f32) -> H05S {
    return H05S(s.x + d.x * h, s.p + d.p * h);
}

fn h05_cart(x: vec3<f32>) -> vec3<f32> {
    let q = sqrt(x.x * x.x + H05_A * H05_A) * sin(x.y);
    return vec3<f32>(q * cos(x.z), x.x * cos(x.y), q * sin(x.z));
}

// The Kerr disc at a crossing of radius r, angle ph (photon E = 1, L).
fn h05_disc(r: f32, ph: f32, L: f32) -> vec4<f32> {
    let a = H05_A;
    let risco = 2.3209;
    if (r < risco || r > 17.0) { return vec4<f32>(0.0); }
    let x = sqrt(r);
    let om = 1.0 / (r * x + a);
    let ut = (r * x + a) / (pow(r, 0.75) * sqrt(max(r * x - 3.0 * x + 2.0 * a, 1e-4)));
    let g = 1.0 / (ut * (1.0 - om * L));
    let f = max(pow(r, -3.0) * (1.0 - sqrt(risco / r)), 0.0) / 0.0047;
    let ang = ph - om * T * 14.0;
    let lr = log(r);
    let q = vec3<f32>(cos(ang) * 2.2, sin(ang) * 2.2, lr * 4.0);
    let turb = h00_fbm(q * vec3<f32>(1.0, 1.0, 2.5), 4);
    let dens = 0.3 + 1.5 * turb * turb;
    let tk = 6200.0 * pow(f, 0.25) * g;
    let edge = smoothstep(risco, risco + 0.3, r) * (1.0 - smoothstep(11.0, 17.0, r));
    return vec4<f32>(h00_bb(tk) * g * g * g * g * f * dens * edge, clamp(edge * (0.6 + 0.6 * turb), 0.0, 1.0));
}

// Distance from point c to the segment a..b.
fn h05_seg(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> f32 {
    let ab = b - a;
    let k = clamp(dot(c - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return length(a + ab * k - c);
}

fn h05_beads(a: vec3<f32>, b: vec3<f32>, ra: f32, rb: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let nb = i32(D(0));
    for (var k = 0; k < 24; k++) {
        if (k * 4 >= nb) { break; }
        let cb = vec4<f32>(D(1024 + k * 4), D(1025 + k * 4), D(1026 + k * 4), D(1027 + k * 4));
        if (h05_seg(a, b, cb.xyz) > cb.w + 0.4) { continue; }
        for (var j = 0; j < 4; j++) {
            let i = k * 4 + j;
            if (i >= nb) { break; }
            let bd = vec4<f32>(D(4 + i * 4), D(5 + i * 4), D(6 + i * 4), D(7 + i * 4));
            let d = h05_seg(a, b, bd.xyz);
            c += vec3<f32>(0.55, 0.85, 1.0) * bd.w * exp(-d * d / 0.02) * 0.35;
        }
    }
    // the periapses all lie in a thin shell of their own
    let np = select(0, i32(D(1)), min(ra, rb) < D(639) && max(ra, rb) > D(638));
    for (var i = 0; i < 16; i++) {
        if (i >= np) { break; }
        let pp = vec4<f32>(D(560 + i * 4), D(561 + i * 4), D(562 + i * 4), D(563 + i * 4));
        let d = h05_seg(a, b, pp.xyz);
        c += vec3<f32>(1.0, 0.7, 0.3) * pp.w * exp(-d * d / 0.05) * 1.2;
    }
    let me = vec3<f32>(D(630), D(631), D(632));
    let d = h05_seg(a, b, me);
    c += vec3<f32>(1.0, 0.95, 0.85) * (exp(-d * d / 0.04) * 3.0 + 0.004 / (d * d + 0.02));
    return c;
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_05();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let z = max(dot(rd, fw), 1e-3);
    let al = H05_R0 * dot(rd, rt) / z;
    let be = H05_R0 * dot(rd, up) / z;
    let a = H05_A;
    let th0 = h05_inc();
    // each ray keeps its own L, however small: one near the spin axis turns
    // round the pole in a tight loop the adaptive step follows (or, within
    // a hair of it, passes over the pole, which is the same path)
    let L = -al * sin(th0);
    var s: H05S;
    s.x = vec3<f32>(H05_R0, th0, 0.0);
    let dl0 = H05_R0 * H05_R0 - 2.0 * H05_R0 + a * a;
    let P0 = H05_R0 * H05_R0 + a * a - a * L;
    let W0 = (L - a * sin(th0) * sin(th0)) * (L - a * sin(th0) * sin(th0)) / (sin(th0) * sin(th0));
    let pth = be;
    let pr = sqrt(max(P0 * P0 / dl0 - pth * pth - W0, 0.0) / dl0);
    s.p = vec2<f32>(pr, pth);
    let rh = 1.0 + sqrt(1.0 - a * a);
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    var esc = false;
    var prev = h05_cart(s.x);
    let nb = D(0) > 0.0;
    var dir = vec3<f32>(0.0);
    // the beads and the periapses lie in a shell round the hole: only a
    // segment that comes near it looks at them
    let shell = vec2<f32>(D(636), D(637));
    for (var i = 0; i < 200; i++) {
        let r = s.x.x;
        // backwards in the affine parameter: long steps in the weak field,
        // shorter near the hole, and short enough near the pole that theta
        // and phi move by a fraction of the way to it a step
        var h = -r * mix(0.08, 0.3, smoothstep(5.0, 20.0, r)) * clamp((r - rh) / 1.5, 0.25, 1.0);
        let k1 = h05_rhs(s, L);
        let sn = abs(sin(s.x.y));
        h = -min(-h, min(0.3 * max(sn, 0.003) / max(abs(k1.x.y), 1e-6), 0.35 / max(abs(k1.x.z), 1e-6)));
        let k2 = h05_rhs(h05_add(s, k1, 0.5 * h), L);
        let k3 = h05_rhs(h05_add(s, k2, 0.5 * h), L);
        let k4 = h05_rhs(h05_add(s, k3, h), L);
        var n = s;
        n.x = s.x + h / 6.0 * (k1.x + 2.0 * k2.x + 2.0 * k3.x + k4.x);
        n.p = s.p + h / 6.0 * (k1.p + 2.0 * k2.p + 2.0 * k3.p + k4.p);
        // the disc: a crossing of the equator
        let c0 = s.x.y - 1.5707963;
        let c1 = n.x.y - 1.5707963;
        if (c0 * c1 < 0.0 && tr > 0.01) {
            let f = c0 / (c0 - c1);
            let rc = mix(s.x.x, n.x.x, f);
            let d = h05_disc(rc, mix(s.x.z, n.x.z, f), L);
            col += tr * d.rgb * 1.0;
            tr *= 1.0 - d.a;
        }
        // through the pole: over to the other side
        if (n.x.y < 0.0) { n.x.y = -n.x.y; n.x.z += PI; n.p.y = -n.p.y; }
        if (n.x.y > PI) { n.x.y = TAU - n.x.y; n.x.z += PI; n.p.y = -n.p.y; }
        let pc = h05_cart(n.x);
        if (nb && min(s.x.x, n.x.x) < shell.y && max(s.x.x, n.x.x) > shell.x) {
            col += tr * h05_beads(prev, pc, s.x.x, n.x.x);
        }
        dir = pc - prev;
        prev = pc;
        s = n;
        if (s.x.x < rh * 1.08 || tr < 0.01) { break; }
        // out past the disc and the beads, going away: nothing more to
        // meet; the rest of the way out the path bends only a little, by
        // the weak-field deflection still to come (2M/b (1 - cos), towards
        // the hole), added below
        if (s.x.x > 18.0 && dot(dir, pc) > 0.0) { esc = true; break; }
    }
    if (esc) {
        let d = normalize(dir);
        let along = dot(prev, d);
        let side = prev - d * along;
        let b = max(length(side), 1e-3);
        let tail = 2.0 / b * (1.0 - along / length(prev));
        let out = normalize(d - side / b * tail);
        col += tr * h00_sky(out, h00_px(l) * 2.0) * 0.5;
    }
    let ss = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    return vec4<f32>(col * smoothstep(0.0, 0.05, ss), 1.0);
}
