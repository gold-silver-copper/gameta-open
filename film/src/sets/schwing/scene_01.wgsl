// Scene 01 (pendel): first a precision regulator's open movement, its
// pendulum swinging at θ = V0.amp · sin 2πφ0, the anchor rocking with it
// through the crutch and the escape wheel dropping one half tooth each
// swing (the tick you hear). Then a tall Foucault pendulum over a compass
// rose, its plane at V1.param, knocking the ring of pins over as the
// Earth turns the floor beneath it.

const S01_PIV: vec3<f32> = vec3<f32>(0.0, 1.5, 0.0); // the suspension
const S01_L: f32 = 2.4; // the pendulum's length to the bob's centre
const S01_EW: vec3<f32> = vec3<f32>(0.0, 2.05, 0.12); // the escape wheel's arbor
const S01_PINS: f32 = 28.0;
const S01_RP: f32 = 2.3; // the pins' ring
const S01_FL: f32 = 10.6; // the Foucault pendulum's length

fn s01_foucault() -> bool { return T > LEN * 0.5; }

fn s01_theta() -> f32 {
    let v = V0();
    return v.y * sin(TAU * v.z);
}

// The clock: back plate, pillars, escape wheel, anchor, pendulum.
fn s01_clock(p: vec3<f32>) -> vec2<f32> {
    // the case's back board (dark) and the floor of the case
    var res = U2(p.z + 0.35, 2.0);
    res = un(res, U2(p.y + 1.4, 2.0));
    let bound = sd_box(p - vec3<f32>(0.0, 0.55, 0.0), vec3<f32>(1.3, 2.1, 0.5));
    if (bound > res.x) { return res; }
    // the brass back plate of the movement, with pillars
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, 2.05, -0.12), vec3<f32>(0.55, 0.42, 0.02), 0.01), 1.0));
    let pl = vec3<f32>(abs(p.x) - 0.45, abs(p.y - 2.05) - 0.32, p.z);
    res = un(res, U2(sd_cyl(pl.xzy, 0.025, 0.12), 1.0));
    // the escape wheel: 30 teeth, a half tooth a swing
    let th = s01_theta();
    let ticks = floor(V0().z * 2.0 + 0.25);
    let fr = fract(V0().z * 2.0 + 0.25);
    let drop = smoothstep(0.0, 0.05, fr);
    let wa = -(ticks - 1.0 + drop) * (TAU / 30.0) * 0.5;
    let ew = p - S01_EW;
    res = un(res, U2(sd_gear(ew.xzy, 30.0, 0.26, 0.012, wa), 1.0));
    res = un(res, U2(sd_cyl(ew.xzy - vec3<f32>(0.0, -0.06, 0.0), 0.02, 0.1), 7.0));
    // the anchor: a bridge over the wheel, two pallets, rocking about its
    // arbor above the wheel with the pendulum (through the crutch)
    let ap = S01_EW + vec3<f32>(0.0, 0.36, 0.03);
    var q = p - ap;
    q = vec3<f32>(rot2(-th * 0.45) * q.xy, q.z);
    let arm_l = sd_capsule(q, vec3<f32>(0.0), vec3<f32>(-0.2, -0.18, 0.0), 0.022);
    let arm_r = sd_capsule(q, vec3<f32>(0.0), vec3<f32>(0.2, -0.18, 0.0), 0.022);
    let pal_l = sd_box(vec3<f32>(rot2(0.5) * (q.xy - vec2<f32>(-0.2, -0.22)), q.z), vec3<f32>(0.018, 0.05, 0.014));
    let pal_r = sd_box(vec3<f32>(rot2(-0.5) * (q.xy - vec2<f32>(0.2, -0.22)), q.z), vec3<f32>(0.018, 0.05, 0.014));
    var anchor = min(min(arm_l, arm_r), min(pal_l, pal_r));
    anchor = min(anchor, sd_cyl(q.xzy, 0.04, 0.02));
    res = un(res, U2(anchor, 11.0));
    // the crutch: a rod from the anchor arbor down to the pendulum rod
    let cr = sd_capsule(q, vec3<f32>(0.0, 0.0, 0.05), vec3<f32>(0.0, -0.75, 0.05), 0.012);
    res = un(res, U2(cr, 0.0));
    // the pendulum: suspension spring, a steel rod, a brass lens bob
    var pp = p - S01_PIV - vec3<f32>(0.0, 0.0, 0.08);
    pp = vec3<f32>(rot2(-th) * pp.xy, pp.z);
    res = un(res, U2(sd_box(pp - vec3<f32>(0.0, 0.08, 0.0), vec3<f32>(0.03, 0.08, 0.004)), 11.0));
    res = un(res, U2(sd_cyl(pp + vec3<f32>(0.0, S01_L * 0.5, 0.0), 0.014, S01_L * 0.5), 0.0));
    let bob = pp + vec3<f32>(0.0, S01_L, 0.0);
    let lens = max(length(bob - vec3<f32>(0.0, 0.0, -0.5)) - 0.56, length(bob + vec3<f32>(0.0, 0.0, -0.5)) - 0.56);
    res = un(res, U2(max(lens, length(bob.xy) - 0.3), 1.0));
    // the rating nut under the bob
    res = un(res, U2(sd_cyl(bob + vec3<f32>(0.0, 0.36, 0.0), 0.035, 0.03), 7.0));
    // a beat scale (degrees) under the bob, white with black ticks
    let sc = p - vec3<f32>(0.0, S01_PIV.y - S01_L - 0.45, 0.0);
    let arc = max(abs(length(sc.xy + vec2<f32>(0.0, -S01_L - 0.45)) - S01_L - 0.45) - 0.03, abs(sc.x) - 0.6);
    res = un(res, U2(max(arc, abs(sc.z + 0.05) - 0.01), 4.0));
    return res;
}

// The compass rose's inlay: brass and black points (each point split
// light and dark down its ridge, as on a chart), white marble, brass
// rings with a degree scale, polished black stone beyond.
fn s01_star(xz: vec2<f32>, R: f32, ri: f32, off: f32) -> f32 {
    // which side of its point's ridge, or 0 outside the point
    let a = atan2(xz.y, xz.x) - off;
    let s = PI * 0.5;
    let b = a - round(a / s) * s;
    let q = vec2<f32>(cos(abs(b)), sin(abs(b))) * length(xz);
    let A = vec2<f32>(R, 0.0);
    let C = vec2<f32>(cos(PI * 0.25), sin(PI * 0.25)) * ri;
    let e = C - A;
    let inside = e.x * (q.y - A.y) - e.y * (q.x - A.x) > 0.0;
    if (!inside) { return 0.0; }
    return select(1.0, 2.0, b > 0.0);
}

fn s01_floor_mat(xz: vec2<f32>) -> f32 {
    let r = length(xz);
    let a = atan2(xz.y, xz.x);
    if (r > 3.4) { return 2.0; }
    let ring = abs(r - 3.15) < 0.035 || abs(r - S01_RP) < 0.012 || abs(r - 3.33) < 0.02 || abs(r - 0.55) < 0.02;
    let tick = abs(r - 3.24) < 0.07 && abs(fract(a / (TAU / 72.0) + 0.5) - 0.5) < 0.1;
    if (ring || tick) { return 1.0; }
    let c = s01_star(xz, 3.0, 0.42, 0.0);
    if (c > 0.0) { return select(2.0, 1.0, c > 1.5); }
    let d = s01_star(xz, 1.9, 0.3, PI * 0.25);
    if (d > 0.0) { return select(6.0, 5.0, d > 1.5); }
    return 4.0;
}

fn s01_bob_pos() -> vec3<f32> {
    let pl = V1().w;
    // its swing: V1's amp (rad) and phase (a 16 s period, a long wire)
    let v = V1();
    let psi = select(asin(2.55 / S01_FL) * sin(TAU * T / 16.0), v.y * sin(TAU * v.z), v.x > 0.0);
    let dir = vec3<f32>(cos(pl), 0.0, sin(pl));
    return vec3<f32>(0.0, S01_FL + 0.4, 0.0) + dir * S01_FL * sin(psi) - vec3<f32>(0.0, S01_FL * cos(psi), 0.0);
}

fn s01_foucault_map(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y, s01_floor_mat(p.xz));
    // the pins: one in each sector, felled once the plane has passed it
    let pb = max(abs(length(p.xz) - S01_RP) - 0.55, p.y - 0.6);
    if (pb < res.x) {
        let a = atan2(p.z, p.x);
        let s = TAU / S01_PINS;
        let k = round(a / s);
        let ak = k * s;
        let local = rot2(-ak) * p.xz; // x radial, y tangential
        // the plane sweeps both ends of its line: the pin falls when the
        // angle mod π has been passed (the plane starts at 0, turning on)
        let am = ak - floor(ak / PI) * PI;
        let fell = clamp((V1().w - am) / 0.06, 0.0, 1.0);
        let fa = fell * fell * 1.45;
        var q = vec3<f32>(local.x - S01_RP, p.y, local.y);
        // topple outward about the base's outer edge
        q = vec3<f32>(q.x - 0.04, q.y, q.z);
        let rq = rot2(fa) * vec2<f32>(q.x, q.y);
        q = vec3<f32>(rq.x + 0.04, rq.y, q.z);
        let pin = sd_capsule(q, vec3<f32>(0.0, 0.04, 0.0), vec3<f32>(0.0, 0.36, 0.0), 0.04);
        let band = abs(q.y - 0.27) < 0.035;
        res = un(res, U2(pin, select(4.0, 3.0, band)));
    }
    // the wire and the bob
    let b = s01_bob_pos();
    let top = vec3<f32>(0.0, S01_FL + 0.4, 0.0);
    res = un(res, U2(sd_capsule(p, top, b, 0.008), 0.0));
    let bq = p - b;
    let bob = smin(length(bq) - 0.32, sd_capsule(bq, vec3<f32>(0.0), vec3<f32>(0.0, -0.45, 0.0), 0.02), 0.08);
    res = un(res, U2(bob, 1.0));
    return res;
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    if (s01_foucault()) { return s01_foucault_map(p); }
    return s01_clock(p);
}

fn look_01() -> Look {
    var l: Look;
    if (s01_foucault()) {
        let x = (T - LEN * 0.5) / max(LEN * 0.5, 1.0);
        let a = 0.6 + x * 0.5;
        l = look_default(vec3<f32>(6.5 * sin(a), 4.2 - x * 1.2, 6.5 * cos(a)), vec3<f32>(0.0, 0.5, 0.0));
        l.fov = 1.0;
        l.key = normalize(vec3<f32>(0.3, 1.0, 0.25));
        l.top = vec3<f32>(0.05, 0.055, 0.07);
        l.bottom = vec3<f32>(0.006);
        l.key_col = vec3<f32>(0.75, 0.75, 0.8);
    } else {
        let x = clamp(T / max(LEN * 0.5, 1.0), 0.0, 1.0);
        let k = x * x * (3.0 - 2.0 * x);
        let eye = mix(vec3<f32>(1.5, 0.45, 5.8), vec3<f32>(-0.5, 2.3, 1.6), k);
        l = look_default(eye, mix(vec3<f32>(0.0, 0.3, 0.0), vec3<f32>(0.0, 2.0, 0.0), k));
        l.fov = 0.95;
        l.key = normalize(vec3<f32>(0.5, 0.7, 0.8));
        l.top = vec3<f32>(0.04, 0.035, 0.03);
        l.bottom = vec3<f32>(0.005);
        l.key_col = vec3<f32>(0.8, 0.72, 0.6);
    }
    return l;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (!s01_foucault()) { return vec4<f32>(0.0); }
    // a shaft of skylight down the stairwell onto the rose, and the plane
    // of swing drawn faintly as a sheet of light along the floor
    var acc = vec3<f32>(0.0);
    let n = 32;
    let tm = min(tmax, 20.0);
    let dt = tm / f32(n);
    var t = dt * hash(vec3<f32>(rd * 97.0 + T));
    let pl = V1().w;
    let nrm = vec2<f32>(-sin(pl), cos(pl));
    for (var i = 0; i < n; i++) {
        let p = ro + rd * t;
        let r = length(p.xz);
        let shaft = smoothstep(3.6, 2.4, r) * smoothstep(0.0, 1.5, p.y) * 0.025;
        let sheet = exp(-abs(dot(p.xz, nrm)) * 40.0) * exp(-p.y * 6.0) * smoothstep(3.2, 2.0, r) * 3.0;
        acc += (vec3<f32>(0.9, 0.85, 0.7) * shaft + vec3<f32>(1.0, 0.55, 0.15) * sheet) * dt;
        t += dt;
    }
    return vec4<f32>(acc, 0.0);
}
