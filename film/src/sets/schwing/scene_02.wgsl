// Scene 02 (stimmgabel): a steel tuning fork on its resonator box. The
// prongs bend in and out at V0.freq slowed S02_SLOW times for the eye, and
// the box mouth sends out spherical pressure waves at the true wavelength
// λ = 343 m/s / freq (one unit is 20 cm), travelling at the same slowed
// rate; their strength follows V0.amp and falls as 1/r.

const S02_SLOW: f32 = 200.0;
const S02_M: vec3<f32> = vec3<f32>(1.32, 0.3, 0.0); // the box's mouth
const S02_FX: f32 = -0.35; // the fork's stem
const S02_UNIT: f32 = 0.2; // metres a unit

fn s02_swing() -> f32 {
    let v = V0();
    return v.y * sin(TAU * v.z / S02_SLOW);
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    // the table: dark felt
    var res = U2(sd_rbox(p - vec3<f32>(0.6, -0.05, 0.0), vec3<f32>(3.0, 0.05, 1.6), 0.02), 2.0);
    let bound = sd_box(p - vec3<f32>(0.0, 1.1, 0.0), vec3<f32>(1.45, 1.15, 0.5));
    if (bound > res.x) { return res; }
    // the resonator box: a quarter-wave tube of wood, open at +x
    let bp = p - vec3<f32>(0.0, 0.3, 0.0);
    var box = sd_rbox(bp, vec3<f32>(1.3, 0.3, 0.4), 0.02);
    box = max(box, -sd_box(bp - vec3<f32>(0.1, 0.0, 0.0), vec3<f32>(1.3, 0.24, 0.34)));
    res = un(res, U2(box, 12.0));
    // its feet, little brass blocks
    let fp = vec3<f32>(abs(p.x) - 1.1, p.y - 0.01, abs(p.z) - 0.3);
    res = un(res, U2(sd_box(fp, vec3<f32>(0.06, 0.012, 0.06)), 1.0));
    // the fork: stem in a brass socket, a U bend, two prongs
    var q = p - vec3<f32>(S02_FX, 0.0, 0.0);
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 0.66, 0.0), 0.09, 0.06), 1.0));
    let s = s02_swing();
    // the stem rides up and down a little as the prongs open and close:
    // that is what drives the box
    let lift = -0.006 * s;
    q.y -= lift;
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 0.86, 0.0), 0.035, 0.2), 0.0));
    let bend = q - vec3<f32>(0.0, 1.16, 0.0);
    let ub = max(sd_torus(bend.xzy, 0.12, 0.034), bend.y);
    res = un(res, U2(ub, 0.0));
    // a prong: its tip moves 0.07·swing (much exaggerated), the bend as a
    // cantilever's, growing with the square of the height
    let h = clamp((q.y - 1.16) / 1.0, 0.0, 1.0);
    let dx = 0.07 * s * h * h;
    let px = vec3<f32>(abs(q.x) - 0.12 - dx, q.y - 1.66, q.z);
    let prong = sd_rbox(px, vec3<f32>(0.034, 0.5, 0.04), 0.012);
    res = un(res, U2(prong, 0.0));
    return res;
}

fn look_02() -> Look {
    let x = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    var l: Look;
    if (x < 0.5) {
        let a = -0.5 + x * 0.6;
        l = look_default(vec3<f32>(S02_FX + 2.6 * sin(a), 1.7, 2.6 * cos(a)), vec3<f32>(S02_FX + 0.3, 1.2, 0.0));
        l.fov = 0.9;
    } else {
        let k = (x - 0.5) * 2.0;
        l = look_default(vec3<f32>(0.5 + 1.5 * k, 2.6 + 1.6 * k, 6.0 + 2.5 * k), vec3<f32>(2.4 + k, 0.7, 0.0));
        l.fov = 1.0;
    }
    l.key = normalize(vec3<f32>(-0.5, 0.8, 0.6));
    l.top = vec3<f32>(0.03, 0.04, 0.06);
    l.bottom = vec3<f32>(0.004, 0.005, 0.008);
    l.key_col = vec3<f32>(0.7, 0.68, 0.64);
    return l;
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let v = V0();
    if (v.y < 0.005 || v.x < 1.0) { return vec4<f32>(0.0); }
    // the sphere the waves fill
    let RV = 14.0;
    let w = ro - S02_M;
    let b = dot(w, rd);
    let c = dot(w, w) - RV * RV;
    let disc = b * b - c;
    if (disc < 0.0) { return vec4<f32>(0.0); }
    let sq = sqrt(disc);
    let t0 = max(-b - sq, 0.0);
    let t1 = min(-b + sq, tmax);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let lam = 343.0 / v.x / S02_UNIT; // wavelength in units
    let ph = v.z / S02_SLOW; // the slowed cycles since the scene began
    let front = ph * lam; // how far the first wave has gone
    let n = 56;
    let dt = (t1 - t0) / f32(n);
    var t = t0 + dt * hash(vec3<f32>(rd * 131.0 + fract(T)));
    var acc = vec3<f32>(0.0);
    for (var i = 0; i < n; i++) {
        let p = ro + rd * t;
        let d = p - S02_M;
        let r = length(d);
        if (p.y > 0.0 && r < front) {
            // the pressure: a sine in r - c·t, compression bright
            let pr = sin(TAU * (r / lam - ph));
            let band = pow(0.5 + 0.5 * pr, 30.0);
            let fall = v.y / (1.0 + 0.45 * r) * smoothstep(RV, RV * 0.6, r) * smoothstep(0.0, 0.4, r);
            // the mouth radiates more forward than back
            let fwd = 0.6 + 0.4 * d.x / max(r, 1e-3);
            // brightest in a sheet at the mouth's height, as in a schlieren slice
            let sheet = 1.0 + 5.0 * exp(-abs(p.y - S02_M.y) * 3.0);
            acc += vec3<f32>(0.45, 0.7, 1.0) * band * fall * fwd * sheet * dt * 0.35;
        }
        t += dt;
    }
    return vec4<f32>(acc, 0.0);
}
