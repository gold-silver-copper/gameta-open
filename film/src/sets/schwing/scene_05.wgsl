// Scene 05 (fourier): a Kelvin harmonic synthesiser. Four brass crank
// gears in a row, linked by steel idlers so they all turn the same way,
// with teeth in the ratio of the partials (n_i = 48 f0 / f_i): gear i
// turns once per cycle of voice i, slowed for the eye, and its crank pin
// sits at radius amp_i. Each pin drives a Scotch yoke, so its rod rises
// by amp_i sin(2 pi phase_i). The rods carry pulleys; one cord runs over
// each moving pulley and under a fixed one, so the cord's free end, and
// the pen hanging from it, moves by twice the sum. The pen writes on a
// paper strip pulled to the right: the curve on the paper is
//   y(x) = 2 K sum_i amp_i sin(2 pi (phase_i - f_i k (x - x_pen) / v))
// exactly the history of what you hear.

const S05_K: f32 = 0.5;          // pin radius per unit of amplitude
const S05_SLOW: f32 = 0.0025;    // slowed cycles per heard cycle
const S05_M: f32 = 0.0065;       // pitch radius per tooth
const S05_N0: f32 = 105.0;       // the first gear's teeth: 3, 5 and 7 divide it
const S05_Y: f32 = 0.0;          // the gear row's axis height
const S05_PENX: f32 = 0.95;      // the pen's x
const S05_PENY: f32 = 0.2;       // the pen's rest height
const S05_PAPER: f32 = 0.42;     // the paper's speed, units a second
const S05_PZ: f32 = 0.02;        // the paper's front face

fn s05_v(i: i32) -> vec4<f32> { return u.v[i]; }

struct S05Train {
    x: array<f32, 4>,     // crank gear centres
    n: array<f32, 4>,     // their teeth
    a: array<f32, 4>,     // their tooth angles (sd_gear's turn)
    ix: array<f32, 3>,    // idler centres
    ia: array<f32, 3>,    // idler angles
    ni: array<f32, 3>,    // idler teeth (spacing the row; they set no ratio)
    th: array<f32, 4>,    // the crank pins' angles (world, ccw)
    rp: array<f32, 4>,    // the crank radii
};

fn s05_teeth(i: i32) -> f32 {
    let f0 = max(s05_v(0).x, 1.0);
    let fi = s05_v(i).x;
    if (fi <= 0.0) { return S05_N0; }
    return clamp(round(S05_N0 * f0 / fi), 8.0, 160.0);
}

// Gear B right of gear A (teeth nA, turn aA): B's turn so a gap of B meets
// a tooth of A on the line between them, both rolling.
fn s05_next(aA: f32, nA: f32, nB: f32) -> f32 {
    return -aA * nA / nB - PI + PI / nB;
}

fn s05_train() -> S05Train {
    var t: S05Train;
    var want = array<f32, 4>(-3.3, -2.2, -1.15, -0.2);
    for (var i = 0; i < 4; i++) {
        let v = s05_v(i);
        t.n[i] = s05_teeth(i);
        t.th[i] = TAU * fract(v.z * S05_SLOW);
        t.rp[i] = S05_K * clamp(v.y, 0.0, 1.0);
    }
    t.a[0] = -t.th[0];
    t.x[0] = want[0];
    for (var i = 0; i < 3; i++) {
        let r = t.n[i] * S05_M;
        let rn = t.n[i + 1] * S05_M;
        let ni = max(round(0.5 * (want[i + 1] - t.x[i] - r - rn) / S05_M), 10.0);
        let ri = ni * S05_M;
        t.ni[i] = ni;
        t.ix[i] = t.x[i] + r + ri;
        t.ia[i] = s05_next(t.a[i], t.n[i], ni);
        t.x[i + 1] = t.ix[i] + ri + rn;
        t.a[i + 1] = s05_next(t.ia[i], ni, t.n[i + 1]);
    }
    return t;
}

// The pen's height after tau seconds back, from the voices alone.
fn s05_pen(tau: f32) -> vec2<f32> {
    var y = 0.0;
    var dy = 0.0;
    for (var i = 0; i < 4; i++) {
        let v = s05_v(i);
        let w = TAU * v.x * S05_SLOW;
        let ph = TAU * fract(v.z * S05_SLOW) - w * tau;
        let a = 2.0 * S05_K * clamp(v.y, 0.0, 1.0);
        y += a * sin(ph);
        dy += -a * w * cos(ph);   // d/dtau
    }
    return vec2<f32>(S05_PENY + y, dy);
}

// A gear with its axis along z, centred at c.
fn s05_gear(p: vec3<f32>, c: vec2<f32>, n: f32, a: f32, h: f32) -> f32 {
    let q = p - vec3<f32>(c, 0.0);
    return sd_gear(vec3<f32>(q.x, q.z, q.y), n, n * S05_M, h, a);
}
// A disc (cylinder along z).
fn s05_disc(p: vec3<f32>, c: vec3<f32>, r: f32, h: f32) -> f32 {
    let q = p - c;
    return sd_cyl(vec3<f32>(q.x, q.z, q.y), r, h);
}
// A grooved pulley on axis z.
fn s05_sheave(p: vec3<f32>, c: vec3<f32>, r: f32) -> f32 {
    let q = p - c;
    let d = sd_cyl(vec3<f32>(q.x, q.z, q.y), r, 0.035);
    let groove = length(vec2<f32>(length(q.xy) - r, q.z)) - 0.022;
    return max(d, -groove);
}

fn s05_cord_pts(t0: S05Train, i: i32) -> vec2<f32> {
    var t = t0;
    // the cord's path: anchor, over M0, under F0, over M1, ... over M3, over E
    let ym = S05_Y + 2.05;
    let yf = S05_Y + 1.45;
    if (i == 0) { return vec2<f32>(t.x[0] - 0.6, yf); }
    if (i == 8) { return vec2<f32>(S05_PENX + 0.14, ym + 0.55); }
    let k = (i - 1) / 2;
    if ((i - 1) % 2 == 0) {
        return vec2<f32>(t.x[k], ym + t.rp[k] * sin(t.th[k]));
    }
    return vec2<f32>(0.5 * (t.x[k] + t.x[k + 1]), yf);
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    // the bed and the black back plate
    var res = U2(sd_rbox(p - vec3<f32>(-0.4, -1.05, -0.1), vec3<f32>(5.6, 0.12, 0.9), 0.03), 6.0);
    res = un(res, U2(sd_rbox(p - vec3<f32>(-1.9, 1.05, -0.32), vec3<f32>(2.2, 2.0, 0.06), 0.02), 2.0));
    res = un(res, U2(p.y + 1.17, 2.0));
    var t = s05_train();
    // the gear row
    let brow = sd_box(p - vec3<f32>(-1.6, S05_Y, 0.0), vec3<f32>(2.5, 0.85, 0.32));
    if (brow < res.x) {
        for (var i = 0; i < 4; i++) {
            let c = vec2<f32>(t.x[i], S05_Y);
            let g = s05_gear(p, c, t.n[i], t.a[i], 0.05);
            res = un(res, U2(g, 1.0));
            // the axle and its collar
            res = un(res, U2(s05_disc(p, vec3<f32>(c, -0.05), 0.035, 0.24), 0.0));
            res = un(res, U2(s05_disc(p, vec3<f32>(c, 0.07), 0.07, 0.025), 7.0));
            // the crank arm, the pin
            let pin = c + t.rp[i] * vec2<f32>(cos(t.th[i]), sin(t.th[i]));
            res = un(res, U2(sd_capsule(p, vec3<f32>(c, 0.1), vec3<f32>(pin, 0.1), 0.028), 11.0));
            res = un(res, U2(s05_disc(p, vec3<f32>(pin, 0.16), 0.022, 0.07), 7.0));
            // the Scotch yoke: a slotted crosshead riding the pin
            let yy = S05_Y + t.rp[i] * sin(t.th[i]);
            let hw = t.rp[i] + 0.09;
            var yoke = sd_box(p - vec3<f32>(c.x, yy, 0.2), vec3<f32>(hw, 0.05, 0.022));
            yoke = max(yoke, -sd_box(p - vec3<f32>(c.x, yy, 0.2), vec3<f32>(hw - 0.05, 0.024, 0.05)));
            res = un(res, U2(yoke, 0.0));
        }
        for (var i = 0; i < 3; i++) {
            let c = vec2<f32>(t.ix[i], S05_Y);
            res = un(res, U2(s05_gear(p, c, t.ni[i], t.ia[i], 0.045), 0.0));
            res = un(res, U2(s05_disc(p, vec3<f32>(c, 0.0), 0.04, 0.12), 7.0));
        }
    }
    // the rods, the guide beam, the pulleys and the cord
    let bup = sd_box(p - vec3<f32>(-1.25, 1.55, 0.15), vec3<f32>(2.75, 1.25, 0.25));
    if (bup < res.x) {
        res = un(res, U2(sd_rbox(p - vec3<f32>(-1.6, S05_Y + 1.0, 0.2), vec3<f32>(2.4, 0.06, 0.08), 0.015), 6.0));
        res = un(res, U2(sd_rbox(p - vec3<f32>(-1.6, S05_Y + 1.45, -0.12), vec3<f32>(2.4, 0.05, 0.15), 0.015), 6.0));
        for (var i = 0; i < 4; i++) {
            let yy = S05_Y + t.rp[i] * sin(t.th[i]);
            let top = yy + 2.05;
            res = un(res, U2(sd_capsule(p, vec3<f32>(t.x[i], yy + 0.05, 0.2), vec3<f32>(t.x[i], top - 0.12, 0.2), 0.022), 7.0));
            // the fork carrying the moving pulley
            res = un(res, U2(sd_box(p - vec3<f32>(t.x[i], top - 0.12, 0.1), vec3<f32>(0.03, 0.03, 0.1)), 0.0));
            res = un(res, U2(s05_sheave(p, vec3<f32>(t.x[i], top, 0.0), 0.11), 1.0));
            res = un(res, U2(s05_disc(p, vec3<f32>(t.x[i], top, 0.0), 0.03, 0.06), 0.0));
        }
        for (var i = 0; i < 3; i++) {
            let fx = 0.5 * (t.x[i] + t.x[i + 1]);
            res = un(res, U2(s05_sheave(p, vec3<f32>(fx, S05_Y + 1.45, 0.0), 0.08), 1.0));
        }
        var cord = 1e9;
        for (var i = 0; i < 8; i++) {
            cord = min(cord, sd_capsule(p, vec3<f32>(s05_cord_pts(t, i), 0.0), vec3<f32>(s05_cord_pts(t, i + 1), 0.0), 0.009));
        }
        res = un(res, U2(cord, 4.0));
    }
    // the pen: its last pulley, the cord down, the carriage on two rails
    let pen = s05_pen(0.0).x;
    let bpen = sd_box(p - vec3<f32>(S05_PENX, 0.9, 0.08), vec3<f32>(0.32, 2.0, 0.2));
    if (bpen < res.x) {
        let e = vec3<f32>(S05_PENX, S05_Y + 2.6, 0.0);
        res = un(res, U2(s05_sheave(p, e, 0.14), 1.0));
        res = un(res, U2(sd_box(p - vec3<f32>(S05_PENX, S05_Y + 2.6, -0.1), vec3<f32>(0.05, 0.05, 0.08)), 6.0));
        res = un(res, U2(sd_capsule(p, vec3<f32>(S05_PENX + 0.14, S05_Y + 2.6, 0.0), vec3<f32>(S05_PENX + 0.14, pen + 0.08, 0.1), 0.009), 4.0));
        for (var s = -1.0; s <= 1.0; s += 2.0) {
            res = un(res, U2(sd_capsule(p, vec3<f32>(S05_PENX + 0.17 * s, -1.0, 0.13), vec3<f32>(S05_PENX + 0.17 * s, 2.35, 0.13), 0.018), 7.0));
        }
        res = un(res, U2(sd_rbox(p - vec3<f32>(S05_PENX, pen, 0.13), vec3<f32>(0.17, 0.06, 0.05), 0.012), 1.0));
        res = un(res, U2(sd_capsule(p, vec3<f32>(S05_PENX, pen, 0.1), vec3<f32>(S05_PENX, pen, S05_PZ + 0.003), 0.012), 2.0));
        res = un(res, U2(sd_box(p - vec3<f32>(S05_PENX, 2.38, 0.13), vec3<f32>(0.22, 0.03, 0.04)), 6.0));
    }
    // the paper between two rollers, and the ink on it
    let bpap = sd_box(p - vec3<f32>(2.85, 0.2, -0.1), vec3<f32>(2.15, 1.75, 0.25));
    if (bpap < res.x) {
        let paper = sd_box(p - vec3<f32>(2.85, 0.2, S05_PZ - 0.004), vec3<f32>(1.95, 1.45, 0.004));
        res = un(res, U2(paper, 4.0));
        for (var s = -1.0; s <= 1.0; s += 2.0) {
            let rx = 2.85 + 1.98 * s;
            res = un(res, U2(sd_cyl(p - vec3<f32>(rx, 0.2, -0.1), 0.12, 1.55), 2.0));
            res = un(res, U2(sd_cyl(p - vec3<f32>(rx, 0.2, -0.1), 0.05, 1.7), 1.0));
        }
        // the ink: the pen's history, the paper moving right
        if (abs(p.z - S05_PZ) < 0.05 && p.x > S05_PENX && p.x < 4.8) {
            let tau = (p.x - S05_PENX) / S05_PAPER;
            let g = s05_pen(tau);
            let slope = g.y / S05_PAPER;
            let dl = abs(p.y - g.x) / sqrt(1.0 + slope * slope);
            let ink = max(dl - 0.011, abs(p.z - S05_PZ) - 0.002);
            res = un(res, U2(ink, 3.0));
            // the zero line, and the time ticks moving with the paper
            let tk = fract((p.x - S05_PENX + 0.0) / 0.5 - T * S05_PAPER / 0.5) - 0.5;
            let base = min(abs(p.y - S05_PENY) - 0.003, max(abs(tk * 0.5) - 0.003, abs(p.y - S05_PENY) - 0.05));
            res = un(res, U2(max(base, abs(p.z - S05_PZ) - 0.001), 2.0));
        }
    }
    return res;
}

fn look_05() -> Look {
    let k = smoothstep(0.0, 1.0, clamp(T / max(LEN, 1.0), 0.0, 1.0));
    let at = mix(vec3<f32>(-0.6, 0.6, 0.0), vec3<f32>(1.2, 0.4, 0.0), k);
    let eye = mix(vec3<f32>(-2.6, 1.9, 6.4), vec3<f32>(3.2, 1.2, 4.6), k);
    var l = look_default(eye, at);
    l.fov = 1.05;
    l.top = vec3<f32>(0.07, 0.07, 0.075);
    l.bottom = vec3<f32>(0.012, 0.012, 0.014);
    l.key = normalize(vec3<f32>(-0.45, 0.85, 0.55));
    return l;
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    return vec4<f32>(0.0);
}
