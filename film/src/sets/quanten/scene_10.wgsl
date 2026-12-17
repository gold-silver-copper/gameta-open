// Scene 10 (quantencomputer): the million amplitudes of sim/s10.rs as a sea
// of light, 1024 x 1024 cells over world x, z in -6..6, each cell's glow
// log(1 + N |a|^2) (the even superposition glows softly; one entry holding
// it all burns), its colour the amplitude's phase. Twenty Hadamard gates
// split one point into a lattice that doubles until the sea is full; then
// Grover's iterations drain the sea into one cell, whose probability is a
// beam of light rising from it; the measurement strikes it. Behind, twenty
// lamps are the qubits: lit by their gate, then reading out the outcome.
// gstate: amplitudes (re, im) from 0; mips of N |a|^2 from 2097152,
// 2359296, 2424832.

const Z10_W: f32 = 6.0;
const Z10_MARK: u32 = 0xB6E59u;

fn z10_deint(i: u32) -> vec2<u32> {
    var x = 0u;
    var y = 0u;
    for (var b = 0u; b < 10u; b++) {
        x |= ((i >> (2u * b)) & 1u) << b;
        y |= ((i >> (2u * b + 1u)) & 1u) << b;
    }
    return vec2<u32>(x, y);
}
fn z10_cell(c: vec2<u32>) -> u32 {
    var i = 0u;
    for (var b = 0u; b < 10u; b++) {
        i |= ((c.x >> b) & 1u) << (2u * b);
        i |= ((c.y >> b) & 1u) << (2u * b + 1u);
    }
    return i;
}
// The display shifts the sea by a quarter, so the gates' lattice sits even.
fn z10_world(i: u32) -> vec2<f32> {
    let c = (z10_deint(i) + vec2<u32>(256u)) % vec2<u32>(1024u);
    return (vec2<f32>(c) + 0.5) / 1024.0 * 2.0 * Z10_W - Z10_W;
}

fn z10_amp(c: vec2<i32>) -> vec2<f32> {
    let d = vec2<u32>((c + vec2<i32>(1024 - 256)) % vec2<i32>(1024));
    let i = i32(z10_cell(d));
    return vec2<f32>(G(2 * i), G(2 * i + 1));
}
fn z10_mip(level: i32, g: vec2<f32>) -> f32 {
    var base = 2097152;
    var w = 512;
    if (level == 2) { base = 2359296; w = 256; }
    if (level == 3) { base = 2424832; w = 128; }
    if (level == 4) { base = 2441216; w = 64; }
    if (level == 5) { base = 2445312; w = 32; }
    if (level >= 6) { base = 2446336; w = 16; }
    // cells of this level, in the stored (unshifted) layout
    let s = f32(1024 / w);
    let q = g / s - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - vec2<f32>(i);
    let sh = 256 / (1024 / w);
    var v = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k & 1, k >> 1);
        let cc = ((i + o - vec2<i32>(sh)) % vec2<i32>(w) + vec2<i32>(w)) % vec2<i32>(w);
        let wt = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        v += G(base + cc.y * w + cc.x) * wt;
    }
    return v;
}

fn z10_glow(i: f32) -> f32 {
    let l = log2(1.0 + i);
    return l / (l + 6.0);
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    // the sea's frame, alone in the dark
    let fr = max(sd_box(p - vec3<f32>(0.0, -0.03, 0.0), vec3<f32>(Z10_W + 0.25, 0.06, Z10_W + 0.25)), -sd_box(p, vec3<f32>(Z10_W + 0.02, 1.0, Z10_W + 0.02)));
    return U2(fr, 7.0);
}

fn z10_cam() -> array<vec3<f32>, 2> {
    let pl0 = 0.06 * LEN;
    let s0 = 0.32 * LEN;
    let s1 = 0.8 * LEN;
    let me = 0.86 * LEN;
    let spike = vec3<f32>(-3.0, 0.0, -3.0);
    let mk = z10_world(Z10_MARK);
    let mark = vec3<f32>(mk.x, 0.0, mk.y);
    // 1: close over the single point of light, pulling up and back as it splits
    let k1 = smoothstep(pl0, s0 + 1.0, T);
    let a = -0.6 + 0.8 * k1 + 0.25 * smoothstep(s0, s1, T);
    let r = mix(3.4, 15.0, k1 * k1);
    let h = mix(1.9, 10.5, k1);
    var eye = mix(spike, vec3<f32>(0.0), k1) + vec3<f32>(r * sin(a), h, r * cos(a));
    var at = mix(spike, vec3<f32>(0.0, 0.0, 0.0), smoothstep(pl0, s0, T));
    // 2: during the search, down and in towards the marked cell, the beam rising
    let k2 = smoothstep(s0 + 0.2 * (s1 - s0), s1, T);
    let e2 = mark + vec3<f32>(7.5 * sin(a + 0.6), 3.0, 7.5 * cos(a + 0.6));
    eye = mix(eye, e2, k2 * k2 * (3.0 - 2.0 * k2));
    at = mix(at, mark + vec3<f32>(0.0, 2.2, 0.0), k2);
    // 3: the measurement: low, looking up the beam
    let k3 = smoothstep(me - 1.0, LEN, T);
    eye = mix(eye, mark + vec3<f32>(9.5 * sin(a + 1.0), 3.4, 9.5 * cos(a + 1.0)), k3);
    at = mix(at, mark + vec3<f32>(0.0, 2.6, 0.0), k3);
    return array<vec3<f32>, 2>(eye, at);
}

fn look_10() -> Look {
    let c = z10_cam();
    var l = z00_look(c[0], c[1]);
    l.fov = 1.0;
    l.top = vec3<f32>(0.008, 0.01, 0.025);
    l.key_col = vec3<f32>(0.08, 0.085, 0.1);
    return l;
}

fn z10_sea(p: vec3<f32>, foot: f32) -> vec3<f32> {
    let g = (p.xz + Z10_W) / (2.0 * Z10_W) * 1024.0;
    if (any(g < vec2<f32>(0.0)) || any(g >= vec2<f32>(1024.0))) { return vec3<f32>(0.0); }
    let lev = clamp(log2(max(foot, 1e-3)) + 0.7, 0.0, 3.0);
    var col = vec3<f32>(0.0);
    if (lev < 1.0) {
        let c = vec2<i32>(floor(g));
        let a = z10_amp(c);
        let i = dot(a, a) * 1048576.0;
        // the phase: gold for +, violet-red for -, round the wheel between
        let ph = atan2(a.y, a.x);
        let hue = 0.5 + 0.5 * cos(ph + vec3<f32>(0.0, -0.9, -2.0) + 3.6);
        let f = fract(g);
        let edge = smoothstep(0.0, 0.12, min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y)));
        let near = mix(hue * z10_glow(i) * mix(0.35, 1.0, edge), vec3<f32>(0.0), 0.0);
        // and blended into the coarse level as cells shrink below a pixel
        let m = z10_mip(1, g);
        let far = vec3<f32>(0.2, 0.4, 1.0) * z10_glow(m);
        col = mix(near, far, smoothstep(0.4, 1.0, lev));
    } else {
        let l0 = i32(floor(lev));
        let fr = lev - f32(l0);
        let m0 = z10_mip(l0, g);
        let m1 = z10_mip(min(l0 + 1, 3), g);
        col = vec3<f32>(0.2, 0.4, 1.0) * z10_glow(mix(m0, m1, fr));
    }
    return col * 1.6;
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let ev = M().w;
    let phase = M1().y;
    let p_m = M1().x;
    let since = select(99.0, T - 0.86 * LEN, phase > 1.5);
    let l = look_10();
    // the sea: a sheet of light at y = 0, under a glassy sheen
    let ts = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), 0.0);
    if (ts > 0.0 && ts < tmax + 0.05) {
        let p = ro + rd * ts;
        let px = ts * 2.0 * tan(l.fov * 0.5) / (u.res.y * max(abs(rd.y), 0.05));
        var s = z10_sea(p, px / (2.0 * Z10_W / 1024.0));
        let fres = 0.04 + 0.96 * pow(1.0 - abs(rd.y), 5.0);
        s = s * (1.0 - fres) + studio(reflect(rd, vec3<f32>(0.0, 1.0, 0.0)), l) * fres * 0.25;
        // the measurement's shock running out over the sea
        let mk = z10_world(Z10_MARK);
        let dm = length(p.xz - mk);
        if (since < 6.0) {
            s += vec3<f32>(1.0, 0.85, 0.6) * z00_glow(dm - since * 4.0, 0.15 + since * 0.1) * exp(-since * 0.7) * 1.5;
        }
        c += s;
    }
    // the light over the sea: every cell's log-probability as a glow
    // rising from it, tall where an entry holds much (the gates' first
    // points are columns; the even superposition, a low haze)
    let tv = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), 2.4);
    var va = max(select(0.0, tv, ro.y > 2.4), 0.0);
    var vb = min(select(tmax, ts, ts > 0.0), tmax);
    if (vb > va) {
        let n = 40;
        let dv = (vb - va) / f32(n);
        var t = va + dv * hash(vec3<f32>(rd * 733.0 + T));
        for (var i = 0; i < n; i++) {
            let p = ro + rd * t;
            t += dv;
            if (abs(p.x) > Z10_W || abs(p.z) > Z10_W) { continue; }
            let g = (p.xz + Z10_W) / (2.0 * Z10_W) * 1024.0;
            let core = z10_mip(3, g);
            let wide = z10_mip(5, g);
            let lc = log2(1.0 + core);
            let lw = log2(1.0 + wide);
            let e = lc * exp(-p.y / max(0.11 * lc, 0.02)) * 0.05 + lw * exp(-p.y / max(0.09 * lw, 0.02)) * 0.012;
            c += vec3<f32>(0.45, 0.65, 1.3) * e * dv * 6.0;
        }
    }
    // the beam: the marked entry's probability, a column of light 6 high at P = 1
    let mk = z10_world(Z10_MARK);
    let base = vec3<f32>(mk.x, 0.0, mk.y);
    let hb = 6.0 * p_m + 0.01;
    let sb = z00_seg(ro, rd, base, base + vec3<f32>(0.0, hb, 0.0));
    if (sb.y < tmax + 0.1) {
        let flash = 1.0 + 4.0 * exp(-max(since, 0.0) * 2.5) * step(0.0, since);
        let w = 0.015 + 0.03 * sqrt(p_m);
        c += vec3<f32>(1.0, 0.9, 0.7) * (z00_glow(sb.x, w) * 2.0 + 0.002 / (sb.x * sb.x + 0.002) * sqrt(p_m)) * flash;
        c += vec3<f32>(0.4, 0.6, 1.4) * z00_glow(sb.x, w * 5.0) * 0.2 * p_m * flash;
    }
    // its crown
    let dt = z00_rp(ro, rd, base + vec3<f32>(0.0, hb, 0.0), tmax);
    c += vec3<f32>(1.0, 0.9, 0.75) * 0.004 * sqrt(p_m) / (dt * dt + 0.004);
    // Grover's dial: the state turns in the plane of |rest> (level) and
    // |marked> (up) by 2 theta an iteration; its hand is the register's
    // angle asin sqrt(P), its arc the way it came
    let dk = smoothstep(0.3 * LEN, 0.36 * LEN, T);
    if (dk > 0.0) {
        let dc = vec3<f32>(-3.2, 0.6, -Z10_W - 1.8);
        let td = z00_plane(ro, rd, vec3<f32>(0.0, 0.0, 1.0), dc.z);
        if (td > 0.0 && td < tmax) {
            let p = ro + rd * td - dc;
            let r = length(p.xy);
            let ang = atan2(p.y, p.x);
            let phi = asin(sqrt(clamp(p_m, 0.0, 1.0)));
            let rr = 6.0;
            let inq = step(-0.02, ang) * step(ang, 1.5908);
            // the quarter circle and its ticks, one each 10 iterations
            c += vec3<f32>(0.25, 0.35, 0.7) * z00_glow(r - rr, 0.012) * 0.5 * inq * dk;
            let tick = abs(fract(ang / (20.0 * 0.0009765627)) - 0.5);
            c += vec3<f32>(0.3, 0.4, 0.8) * smoothstep(0.42, 0.5, tick) * step(rr, r) * step(r, rr + 0.15) * inq * 0.5 * dk;
            // the way it came, and the hand
            c += vec3<f32>(1.0, 0.85, 0.55) * z00_glow(r - rr, 0.03) * step(0.0, ang) * step(ang, phi) * 0.8 * dk;
            let hd = vec2<f32>(cos(phi), sin(phi));
            let along = clamp(dot(p.xy, hd), 0.0, rr);
            let dh = length(p.xy - hd * along);
            c += vec3<f32>(1.2, 1.0, 0.7) * (z00_glow(dh, 0.03) * 1.2 + z00_glow(dh, 0.15) * 0.15) * dk;
        }
    }
    // the qubits: twenty lamps behind the sea
    let gates = select(M().z, 20.0, phase > 0.5);
    let out = u32(round(max(M1().w, 0.0) * 1048576.0));
    for (var q = 0; q < 20; q++) {
        let lp = vec3<f32>(-5.7 + f32(q) * 0.6, 0.55, -Z10_W - 0.8);
        let d = z00_rp(ro, rd, lp, tmax);
        if (d > 0.3) { continue; }
        // gates run from qubit 19 down: lamp q lights when its H is done
        let lit = step(f32(19 - q) + 0.5, gates);
        var col = vec3<f32>(0.35, 0.6, 1.4) * (0.15 + 0.85 * lit);
        if (phase > 1.5) {
            let bit = (out >> u32(q)) & 1u;
            col = select(vec3<f32>(0.06, 0.08, 0.14), vec3<f32>(1.6, 1.1, 0.5), bit == 1u) * (1.0 + 2.0 * exp(-since * 3.0));
        }
        c += col * (z00_glow(d, 0.06) + 0.0006 / (d * d + 0.001));
    }
    _ = ev;
    return vec4<f32>(c, 0.0);
}
