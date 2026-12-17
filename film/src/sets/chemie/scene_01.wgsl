// Scene 01 (orbitale): the atom s01.rs builds, electron by electron: every
// occupied orbital's hydrogen-like |psi|^2 with its Slater Z_eff, s blue,
// p orange, d green, summed and marched as glowing clouds; the newest one
// flares. A ring of thirty beads counts the electrons.

fn c01_rad(n: i32, l: i32, x: f32) -> f32 {
    // hydrogen-like radial functions in x = Z r (unit Z^(3/2) dropped: put back below)
    if (n == 1) { return 2.0 * exp(-x); }
    if (n == 2 && l == 0) { return 0.35355 * (2.0 - x) * exp(-x * 0.5); }
    if (n == 2) { return 0.20412 * x * exp(-x * 0.5); }
    if (n == 3 && l == 0) { return 0.01426 * (27.0 - 18.0 * x + 2.0 * x * x) * exp(-x / 3.0); }
    if (n == 3 && l == 1) { return 0.02016 * (6.0 * x - x * x) * exp(-x / 3.0); }
    if (n == 3) { return 0.009016 * x * x * exp(-x / 3.0); }
    // 4s, rho = x / 2
    let r = x * 0.5;
    return 0.010417 * (24.0 - 36.0 * r + 12.0 * r * r - r * r * r) * exp(-r);
}

// |psi|^2 by type at p (bohr): s, p, d, and the newest orbital's own.
fn c01_dens(p: vec3<f32>) -> vec4<f32> {
    let r = max(length(p), 1e-4);
    let u = p / r;
    var s = 0.0;
    var pp = 0.0;
    var dd = 0.0;
    var nw = 0.0;
    let newest = i32(D(34));
    for (var i = 0; i < 15; i++) {
        let occ = D(i);
        if (occ < 0.5) { continue; }
        let z = D(16 + i);
        var n = 1;
        var l = 0;
        var ang = 0.28209;
        if (i == 1) { n = 2; }
        else if (i >= 2 && i <= 4) { n = 2; l = 1; }
        else if (i == 5) { n = 3; }
        else if (i >= 6 && i <= 8) { n = 3; l = 1; }
        else if (i == 9) { n = 4; }
        else if (i >= 10) { n = 3; l = 2; }
        if (l == 1) {
            let k = (i - 2) % 3;
            let c = select(select(u.z, u.y, k == 1), u.x, k == 0);
            ang = 0.48860 * c;
        } else if (l == 2) {
            let k = i - 10;
            if (k == 0) { ang = 1.09255 * u.x * u.y; }
            else if (k == 1) { ang = 1.09255 * u.y * u.z; }
            else if (k == 2) { ang = 1.09255 * u.x * u.z; }
            else if (k == 3) { ang = 0.54627 * (u.x * u.x - u.y * u.y); }
            else { ang = 0.31539 * (3.0 * u.z * u.z - 1.0); }
        }
        let rr = c01_rad(n, l, z * r) * pow(z, 1.5);
        let d = occ * rr * rr * ang * ang;
        if (l == 0) { s += d; } else if (l == 1) { pp += d; } else { dd += d; }
        if (i == newest) { nw = d / occ; }
    }
    return vec4<f32>(s, pp, dd, nw);
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 2.2, 2.0);
    // the counting ring: thirty beads, lit up to Z
    let q = p - vec3<f32>(0.0, -1.9, 0.0);
    if (abs(q.y) < 0.3 && abs(length(q.xz) - 2.4) < 0.3) {
        let a = atan2(q.z, q.x);
        let k = round(a / (TAU / 30.0));
        let b = k * TAU / 30.0;
        let c = vec3<f32>(cos(b) * 2.4, 0.0, sin(b) * 2.4);
        let idx = (k + 30.0) % 30.0;
        res = un(res, U2(length(q - c) - 0.07, select(2.0, 9.0, idx < D(32))));
    } else {
        res = un(res, U2(sd_torus(q, 2.4, 0.08), 2.0));
    }
    res = un(res, U2(length(p) - 0.05, 8.0));
    return res;
}

fn look_01() -> Look {
    let a = T * 0.12;
    var l = look_default(vec3<f32>(5.4 * sin(a), 2.2, 5.4 * cos(a)), vec3<f32>(0.0, -0.1, 0.0));
    l.fov = 0.95;
    l.top = vec3<f32>(0.018, 0.02, 0.03);
    l.bottom = vec3<f32>(0.003, 0.003, 0.004);
    return l;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let R = 1.8;
    let b = dot(ro, rd);
    let cc = dot(ro, ro) - R * R;
    let h = b * b - cc;
    if (h < 0.0) { return vec4<f32>(0.0); }
    let sq = sqrt(h);
    let t0 = max(-b - sq, 0.0);
    let t1 = min(-b + sq, tmax);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    // world units to bohr: the outermost subshell's mean radius at 1.2 world
    let scale = D(33) / 1.2;
    let steps = 56;
    let dt = (t1 - t0) / f32(steps);
    var c = vec3<f32>(0.0);
    var tr = 1.0;
    let flare = M().w;
    for (var i = 0; i < steps; i++) {
        let t = t0 + (f32(i) + hash(rd * 91.0 + vec3<f32>(f32(i))) ) * dt;
        let p = (ro + rd * t) * scale;
        let d = c01_dens(p) * scale * scale * scale;
        let e = vec3<f32>(0.25, 0.55, 1.6) * d.x + vec3<f32>(1.7, 0.6, 0.12) * d.y + vec3<f32>(0.35, 1.5, 0.35) * d.z + vec3<f32>(1.2, 1.1, 0.9) * d.w * (1.5 + 3.0 * flare);
        let tot = d.x + d.y + d.z;
        // compressed: the inner shells are thousands of times denser
        c += tr * e / (0.25 + tot + d.w) * (1.0 - exp(-(tot + d.w) * dt * 1.5)) * 0.8;
        tr *= exp(-tot * dt * 0.15);
    }
    return vec4<f32>(c, 1.0 - tr);
}
