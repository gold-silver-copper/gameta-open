// Scene 07 (zerreissung): a tidal disruption, ray-traced. The star is 49152
// particles on the GPU (sim/s07_tde.wgsl) binned into a density grid; each
// pixel's photon is bent by the hole (the Schwarzschild orbit equation,
// h06_acc) and marched through that grid as an emitting, absorbing medium
// (S (1 - exp(-k rho dl))), so the star, its stream and their secondary
// images are lensed for real. The flare is the debris coming back: what
// returns to pericentre is shocked into a ring (colour code 1.5) that
// shines with the luminosity the compute measures (the orbital energy the
// shock takes away), hot and blue-white, and lights the gas round the hole.

const H07_NX: i32 = 192;
const H07_NY: i32 = 24;
const H07_NZ: i32 = 192;
const H07_EXT: vec3<f32> = vec3<f32>(56.0, 7.0, 56.0);
const H07_OFF: i32 = 96;
const H07_CELLS: i32 = 884736;

// Coordinate time (M): slow through the disruption, faster while the
// debris comes back (sim/s07.rs, clock).
fn h07_time() -> f32 {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    return 1300.0 * s * (0.06 + s * (0.3 + 0.64 * s));
}

fn h07_at(i: vec3<i32>) -> f32 {
    if (any(i < vec3<i32>(0)) || i.x >= H07_NX || i.y >= H07_NY || i.z >= H07_NZ) { return 0.0; }
    return G(H07_OFF + (i.z * H07_NY + i.y) * H07_NX + i.x);
}

// Is the coarse cell round p empty of particles?
fn h07_empty(p: vec3<f32>) -> bool {
    let f = (p + H07_EXT) / (2.0 * H07_EXT) * vec3<f32>(24.0, 3.0, 24.0);
    let i = vec3<i32>(floor(f));
    if (any(i < vec3<i32>(0)) || i.x >= 24 || i.y >= 3 || i.z >= 24) { return true; }
    return G(H07_OFF + 2 * H07_CELLS + (i.z * 3 + i.y) * 24 + i.x) < 0.5;
}

// Density (trilinear) and colour code (nearest) at p.
fn h07_dens(p: vec3<f32>) -> vec2<f32> {
    let q = (p + H07_EXT) / (2.0 * H07_EXT) * vec3<f32>(f32(H07_NX), f32(H07_NY), f32(H07_NZ)) - 0.5;
    let i = vec3<i32>(floor(q));
    let f = q - floor(q);
    let a = mix(h07_at(i), h07_at(i + vec3<i32>(1, 0, 0)), f.x);
    let b = mix(h07_at(i + vec3<i32>(0, 1, 0)), h07_at(i + vec3<i32>(1, 1, 0)), f.x);
    let c = mix(h07_at(i + vec3<i32>(0, 0, 1)), h07_at(i + vec3<i32>(1, 0, 1)), f.x);
    let d = mix(h07_at(i + vec3<i32>(0, 1, 1)), h07_at(i + vec3<i32>(1, 1, 1)), f.x);
    let rho = mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
    let n = vec3<i32>(floor(q + 0.5));
    let w = h07_at(n);
    var code = 0.5;
    if (w > 0.0) {
        let k = (n.z * H07_NY + n.y) * H07_NX + n.x;
        code = G(H07_OFF + H07_CELLS + k) / w;
    }
    return vec2<f32>(rho, code);
}

// The luminosity the compute measures, 1 about the flare's peak.
fn h07_flare() -> f32 { return clamp(G(8) * 3500.0, 0.0, 2.0); }

fn map_07(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, 7.0);
}

fn look_07() -> Look {
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let star = vec3<f32>(G(0), G(1), G(2));
    let k1 = smoothstep(0.08, 0.32, s);
    let k2 = smoothstep(0.42, 0.85, s);
    let r = mix(mix(46.0, 34.0, k1), 62.0, k2);
    let el = mix(mix(0.32, 0.5, k1), 0.75, k2);
    let az = -1.2 + 0.9 * s;
    let eye = vec3<f32>(r * cos(el) * cos(az), r * sin(el), r * cos(el) * sin(az));
    let follow = clamp(length(star) / 40.0, 0.0, 1.0);
    let at = mix(star * 0.45 * (1.0 - k1) + vec3<f32>(3.0, 0.0, -2.0) * k1, vec3<f32>(-6.0, 0.0, -2.0), k2);
    var l = look_default(eye, at * follow + at * (1.0 - follow) * 0.5);
    l.fov = mix(mix(1.0, 1.15, k1), 1.05, k2);
    return l;
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let tm = h07_time();
    let pix = h06_pix();
    let fl = h07_flare();
    var x = ro;
    var v = rd;
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    let jit = hash(rd * 733.0 + vec3<f32>(fract(T * 5.0)));
    var first = true;
    var r = length(x);
    var captured = false;
    for (var i = 0; i < 360; i++) {
        r = length(x);
        if (r < 2.0) { captured = true; break; }
        if (r > 95.0 && dot(x, v) > 0.0) { break; }
        var dl = clamp(0.07 * r, 0.02, 5.0);
        let inside = all(abs(x) < H07_EXT);
        var full = false;
        if (inside) {
            full = !h07_empty(x);
            dl = min(dl, select(1.7, 0.4, full));
        }
        if (first) { dl *= 0.3 + jit; first = false; }
        let vh = v + 0.5 * dl * h06_acc(x, v, 1.0, 0.0);
        let xn = x + dl * vh;
        let vn = vh + 0.5 * dl * h06_acc(xn, vh, 1.0, 0.0);
        if (full) {
            let d = h07_dens(xn);
            if (d.x > 0.0) {
                // the colour by what it is: unbound (thin, blue-white), the
                // intact star, bound debris (cooling, red), the shocked ring
                // (hot, and as bright as the luminosity measured)
                let temp = mix(mix(mix(9000.0, 6200.0, smoothstep(0.0, 0.5, d.y)), 3600.0, smoothstep(0.5, 1.0, d.y)), 7000.0 + 9000.0 * min(fl, 1.0), smoothstep(1.0, 1.5, d.y));
                let pc = h06_planck(temp);
                let pn = pc / max(dot(pc, vec3<f32>(0.3, 0.5, 0.2)), 1e-3);
                let hot = 1.0 + 7.0 * fl * smoothstep(1.0, 1.5, d.y);
                let src = pow(pn, vec3<f32>(1.4)) * 1.1 * hot;
                let ab = 1.0 - exp(-d.x * 0.1 * dl);
                col += tr * src * ab;
                tr *= 1.0 - ab;
            }
        }
        // the flare's glow: hot gas shocked round the hole
        if (fl > 0.002 && r < 24.0) {
            col += tr * vec3<f32>(0.7, 0.8, 1.4) * fl * dl * 0.05 * exp(-r * 0.22);
        }
        x = xn;
        v = vn;
        if (tr < 0.01) { break; }
    }
    if (!captured && tr > 0.01) {
        col += tr * h06_sky(normalize(v), pix, 1.0);
    }
    return vec4<f32>(col, 1.0);
}
