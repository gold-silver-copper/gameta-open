// Scene 10: kalender. The perpetual calendar, one bar a day: at each
// downbeat ("midnight") the date, the day and, at a month's end, the month
// jump. It starts on Wednesday the 26th of February in a common year: on the
// fourth downbeat the date jumps from 28 straight to 1, because the grand
// lever's feeler sits in February's deep notch of the 48-month program
// wheel. Hands on three enamel subdials, the levers and stars in view.

var<private> u10_date: f32;  // date position, 0 = the 1st
var<private> u10_day: f32;
var<private> u10_mon: f32;   // months from the cycle's start

fn u10_pos(d: f32) -> vec3<f32> {
    // the date, the day and the month after d days
    if (d < 3.0) { return vec3<f32>(25.0 + d, 2.0 + d, 1.0); }
    return vec3<f32>(31.0 + d - 3.0, 2.0 + d, 2.0);
}

// A subdial at c: an enamel disc, n raised black marks, a blued hand.
fn u10_sub(p: vec3<f32>, c: vec2<f32>, r: f32, n: f32, a: f32, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let q = p - vec3<f32>(c.x, 0.0, c.y);
    let out = length(q.xz) - r - 0.1;
    if (out > 0.0) { return vec2<f32>(min(res.x, out), res.y); }
    let s = sector(q.xz, n);
    let mk = sd_box(vec3<f32>(s.x - r * 0.85, q.y - 0.105, s.y), vec3<f32>(r * 0.08, 0.008, 0.012));
    res = un(res, U2(mk, 2.0));
    res = un(res, U2(max(abs(length(q.xz) - r) - 0.02, abs(q.y - 0.1) - 0.02), 5.0));
    let v = rot2(a) * q.xz;
    let hand = sd_rbox(vec3<f32>(v.x - r * 0.35, q.y - 0.16, v.y), vec3<f32>(r * 0.45, 0.008, 0.022 - v.x * 0.02), 0.004);
    res = un(res, U2(min(hand, sd_cyl(q - vec3<f32>(0.0, 0.16, 0.0), 0.05, 0.02)), 11.0));
    return res;
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.3 + u03_perlage(p.xz), 0.0);
    if (p.y > 0.6) { return un(res, U2(p.y - 0.5, 0.0)); }
    // the dial, enamel, over the left; the works open on the right
    // the full dial, cut away over the works on the right, a window on the date star
    var dial = max(abs(p.y - 0.06) - 0.035, length(p.xz) - 2.8);
    dial = max(dial, -(length(p.xz - vec2<f32>(2.7, -0.3)) - 1.3));
    dial = max(dial, -(length(p.xz - vec2<f32>(1.4, 0.9)) - 0.45));
    res = un(res, U2(dial, 4.0));
    res = u10_sub(p, vec2<f32>(-1.3, 0.75), 0.6, 31.0, -u10_date * TAU / 31.0 - PI * 0.5, res);
    res = u10_sub(p, vec2<f32>(-1.3, -0.75), 0.6, 7.0, -u10_day * TAU / 7.0 - PI * 0.5, res);
    res = u10_sub(p, vec2<f32>(-0.2, 0.0), 0.45, 12.0, -u10_mon * TAU / 12.0 - PI * 0.5, res);
    // the works: the 31-tooth date star, the 7-point day star, the
    // 48-month program wheel, and the grand lever with its feeler
    if (0.7 - p.x < res.x) {
        let dq = p - vec3<f32>(1.4, -0.1, 0.9);
        res = un(res, U2(sd_gear(dq, 31.0, 0.6, 0.025, u10_date * TAU / 31.0), 0.0));
        let yq = p - vec3<f32>(1.3, -0.1, -0.7);
        let ys = sector(rot2(u10_day * TAU / 7.0) * yq.xz, 7.0);
        res = un(res, U2(max(max(ys.x - 0.42 + abs(ys.y) * 1.2, length(yq.xz) - 0.42), abs(yq.y) - 0.025), 0.0));
        // the program wheel: notches cut to the month's length
        let pq = p - vec3<f32>(2.55, -0.1, 0.0);
        let pv = rot2(u10_mon * TAU / 48.0) * pq.xz;
        let pa = atan2(pv.y, pv.x);
        let mi = floor((pa + PI) / (TAU / 48.0) + 0.5);
        let m = mi - floor(mi / 12.0) * 12.0;
        var depth = 0.0;
        if (m == 1.0) { depth = 0.12; }
        if (m == 3.0 || m == 5.0 || m == 8.0 || m == 10.0) { depth = 0.05; }
        let s48 = sector(pv, 48.0);
        let notch = max(abs(s48.y) - 0.03, -(s48.x - 0.7 + depth));
        res = un(res, U2(max(max(length(pv) - 0.7, -notch), abs(pq.y) - 0.025), 1.0));
        res = un(res, U2(sd_cyl(pq, 0.04, 0.12), 7.0));
        // the grand lever from its pivot down to the feeler in the notch
        let curm = u10_mon - floor(u10_mon / 12.0) * 12.0;
        var fd = 0.0;
        if (abs(curm - 1.0) < 0.5) { fd = 0.12; }
        let lp = vec2<f32>(1.8, -1.2);
        let la = 0.58 + fd * 0.5;
        let lv = rot2(-la) * (p.xz - lp);
        res = un(res, U2(sd_rbox(vec3<f32>(lv.x - 0.6, p.y - 0.04, lv.y), vec3<f32>(0.62, 0.02, 0.05), 0.01), 0.0));
        res = un(res, U2(sd_cyl(vec3<f32>(p.x - lp.x, p.y, p.z - lp.y), 0.06, 0.1), 7.0));
    }
    return res;
}

fn look_10() -> Look {
    let d = floor(BAR);
    let e = smoothstep(0.0, 0.05, fract(BAR));
    let a = u10_pos(d - 1.0);
    let b = u10_pos(d);
    let c = mix(a, b, e);
    u10_date = c.x;
    u10_day = c.y;
    u10_mon = c.z;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let an = mix(-0.5, 0.3, k);
    let r = mix(4.6, 4.0, k);
    let at = vec3<f32>(0.3, 0.0, 0.0);
    let eye = at + vec3<f32>(sin(an) * r * 0.5, r, -cos(an) * r * 0.5);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.top = vec3<f32>(0.08, 0.075, 0.07);
    l.bottom = vec3<f32>(0.006);
    l.key = normalize(vec3<f32>(-0.4, 0.9, -0.3));
    l.key_col = vec3<f32>(1.0, 0.95, 0.88) * 1.1;
    return l;
}
