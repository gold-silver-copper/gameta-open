// Scene 07: chronograph. An eight-beat cycle: on beat 0 the column wheel
// steps, the clutch lever drops between two columns and swings the
// transmission wheel into the chronograph wheel, the hand runs; on beat 5
// a step lifts the lever and the hand stops; on beat 6 a step frees the
// hammer, which strikes the heart cam and the hand flies back to zero.

var<private> u07_cw: f32;   // column wheel
var<private> u07_ch: f32;   // chronograph wheel and hand
var<private> u07_en: f32;   // clutch engaged 0..1
var<private> u07_hm: f32;   // hammer 0 up .. 1 on the cam
var<private> u07_dr: f32;   // the always-turning driving wheel

const U07_CH: vec2<f32> = vec2<f32>(1.7, 0.2);

fn u07_heart(v: vec2<f32>) -> f32 {
    // a heart cam: radius growing linearly with the angle from its low point
    let a = abs(atan2(v.x, v.y));
    let r = 0.1 + 0.14 * a / PI;
    return (length(v) - r) * 0.8;
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.15 + u03_perlage(p.xz), 0.0);
    if (p.y > 1.0) { return un(res, U2(p.y - 0.9, 0.0)); }
    // the column wheel: 18 ratchet teeth, six columns, a cap
    if (length(p.xz) - 0.5 < res.x) {
        let v = rot2(u07_cw) * p.xz;
        let s18 = sector(v, 18.0);
        let saw = max(s18.x - 0.33 - 0.06 * fract(atan2(v.y, v.x) / (TAU / 18.0) + 0.5), abs(p.y) - 0.04);
        res = un(res, U2(saw, 0.0));
        let s6 = sector(v, 6.0);
        res = un(res, U2(max(length(s6 - vec2<f32>(0.26, 0.0)) - 0.095, abs(p.y - 0.13) - 0.09), 0.0));
        res = un(res, U2(sd_cyl(p - vec3<f32>(0.0, 0.25, 0.0), 0.2, 0.025) - 0.01, 11.0));
    }
    // the chronograph wheel, its heart cam and the long hand
    let cq = p - vec3<f32>(U07_CH.x, 0.0, U07_CH.y);
    if (length(cq.xz) - 1.25 < res.x) {
        res = un(res, U2(sd_gear(cq, 90.0, 0.7, 0.015, u07_ch), 1.0));
        let v = rot2(u07_ch) * cq.xz;
        res = un(res, U2(max(u07_heart(v), abs(cq.y - 0.1) - 0.04), 7.0));
        // the arbor, a collet on it from the cam up, and the hand's boss on
        // the collet, the arbor's tip through it
        res = un(res, U2(sd_cyl(cq, 0.03, 0.29), 7.0));
        res = un(res, U2(sd_cyl(cq - vec3<f32>(0.0, 0.195, 0.0), 0.045, 0.055), 7.0));
        let hand = sd_rbox(vec3<f32>(v.x, cq.y - 0.265, v.y - 0.45), vec3<f32>(0.018 + v.y * 0.006, 0.008, 0.7), 0.004);
        res = un(res, U2(min(hand, sd_cyl(cq - vec3<f32>(0.0, 0.265, 0.0), 0.055, 0.015)), 11.0));
    }
    // the clutch: a lever pivoted on the driving wheel's arbor carrying the
    // transmission wheel; engaged it swings into the chronograph wheel
    let dc = vec2<f32>(1.15, -1.25);
    let dq = p - vec3<f32>(dc.x, 0.0, dc.y);
    let la = 0.95 + 0.12 * (1.0 - u07_en);
    let tc = dc + vec2<f32>(cos(la), sin(la)) * 0.66;
    if (length(p.xz - dc) - 1.2 < res.x) {
        res = un(res, U2(sd_gear(dq, 30.0, 0.38, 0.015, u07_dr), 1.0));
        let tq = p - vec3<f32>(tc.x, 0.0, tc.y);
        res = un(res, U2(sd_gear(tq, 20.0, 0.25, 0.017, -u07_dr * 1.5 * u07_en), 1.0));
        // the lever arm, from the pivot past the transmission wheel to a beak at the columns
        let lv = rot2(-la) * (p.xz - dc);
        res = un(res, U2(sd_rbox(vec3<f32>(lv.x - 0.25, p.y - 0.06, lv.y), vec3<f32>(0.6, 0.015, 0.06), 0.01), 0.0));
    }
    let bq = p.xz - vec2<f32>(0.35, -0.42);
    res = un(res, U2(sd_rbox(vec3<f32>(bq.x - 0.25 * u07_en, p.y - 0.06, bq.y), vec3<f32>(0.12, 0.02, 0.035), 0.01), 0.0));
    // the hammer: pivoted to the left of the cam, its flat face drops on the heart
    let hp = vec2<f32>(1.1, 1.15);
    let hv = rot2(-(-0.35 + 0.35 * u07_hm)) * (p.xz - hp);
    let ham = sd_rbox(vec3<f32>(hv.x - 0.45, p.y - 0.1, hv.y), vec3<f32>(0.5, 0.03, 0.05), 0.01);
    let face = sd_rbox(vec3<f32>(hv.x - 0.75, p.y - 0.1, hv.y + 0.12), vec3<f32>(0.2, 0.03, 0.06), 0.01);
    res = un(res, U2(min(ham, face), 11.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.x - hp.x, p.y, p.z - hp.y), 0.05, 0.15), 7.0));
    return res;
}

fn look_07() -> Look {
    let c = B - floor(B / 8.0) * 8.0;
    let cyc = floor(B / 8.0);
    let st = smoothstep(0.0, 0.1, fract(B));
    // column wheel steps at 0, 5, 6: three a cycle
    var n = cyc * 3.0;
    if (c >= 5.0) { n += 1.0; }
    if (c >= 6.0) { n += 1.0; }
    var step = 0.0;
    if (c < 1.0 || (c >= 5.0 && c < 7.0)) { step = st - 1.0; }
    u07_cw = (n + 1.0 + step) * TAU / 18.0;
    u07_en = smoothstep(0.0, 0.1, c) * (1.0 - smoothstep(5.0, 5.1, c));
    u07_dr = -B * TAU / 6.0;
    let run = clamp(c - 0.1, 0.0, 4.9) * TAU / 5.0 * 0.8;
    u07_hm = smoothstep(6.0, 6.08, c) * (1.0 - smoothstep(7.6, 7.95, c));
    u07_ch = run * (1.0 - smoothstep(6.04, 6.14, c));
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.6, 0.5, k);
    let at = vec3<f32>(1.0, 0.0, 0.0);
    let eye = at + vec3<f32>(sin(a) * 1.8, 3.2, -cos(a) * 2.2);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.top = vec3<f32>(0.08, 0.075, 0.07);
    l.bottom = vec3<f32>(0.006);
    l.key = normalize(vec3<f32>(0.4, 0.9, -0.3));
    l.key_col = vec3<f32>(1.0, 0.95, 0.88) * 1.1;
    return l;
}
