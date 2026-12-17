// Scene 08: repetition. The minute repeater: two steel gongs wound round
// the movement from one foot, two hammers beside it. On each downbeat the
// rack falls onto the snail and then the gathering pallet takes it back a
// tooth a beat; each tooth lifts a hammer and lets it strike: the low gong
// on the beat, the high one on the off-beat, and the struck gong rings,
// its wire visibly vibrating and dying away.

var<private> u08_lo: f32;   // time since the low gong was struck (beats)
var<private> u08_hi: f32;
var<private> u08_hl: f32;   // hammer lifts 0..1
var<private> u08_hh: f32;
var<private> u08_rack: f32;
var<private> u08_snail: f32;

const U08_FOOT: f32 = -2.2; // the gong foot's angle

fn u08_gong(p: vec3<f32>, r: f32, y: f32, age: f32) -> f32 {
    // the wire runs from the foot round almost the whole movement
    let a = atan2(p.z, p.x);
    var s = a - U08_FOOT;
    s = s - floor(s / TAU) * TAU; // 0 at the foot, growing round
    let free = clamp(s / 5.9, 0.0, 1.0);
    // the vibration: a standing wave along the wire, more at the free end
    let amp = 0.07 * exp(-age * 2.2) * sin(age * 40.0) * sin(free * PI * 2.5) * free;
    let d = length(vec2<f32>(length(p.xz) - r - amp, p.y - y)) - 0.025;
    return max(d, -min(s - 0.05, 5.95 - s) * r);
}

fn map_08(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.2 + u03_perlage(p.xz), 0.0);
    if (p.y > 0.6 || length(p.xz) > 2.7) { return un(res, U2(max(p.y - 0.5, length(p.xz) - 2.6), 6.0)); }
    // the movement's edge ring under the gongs
    res = un(res, U2(max(abs(length(p.xz) - 2.05) - 0.12, abs(p.y + 0.1) - 0.1), 1.0));
    if (2.15 - length(p.xz) < res.x) {
        res = un(res, U2(u08_gong(p, 2.3, 0.1, u08_lo), 7.0));
        res = un(res, U2(u08_gong(p, 2.42, 0.22, u08_hi), 7.0));
        let fq = p - vec3<f32>(cos(U08_FOOT), 0.0, sin(U08_FOOT)) * 2.36;
        res = un(res, U2(sd_rbox(fq - vec3<f32>(0.0, 0.05, 0.0), vec3<f32>(0.14, 0.2, 0.14), 0.03), 1.0));
    }
    // the two hammers, pivoted inside the ring near the foot
    for (var i = 0; i < 2; i++) {
        let fi = f32(i);
        let ang = U08_FOOT + 0.45 + 0.3 * fi;
        let pv = vec2<f32>(cos(ang), sin(ang)) * 1.6;
        let lift = select(u08_hl, u08_hh, i == 1);
        let v = rot2(-(ang + 1.2 + 0.35 * lift)) * (p.xz - pv);
        let y = p.y - 0.1 - 0.12 * fi;
        let arm = sd_rbox(vec3<f32>(v.x - 0.32, y, v.y), vec3<f32>(0.32, 0.02, 0.035), 0.01);
        let head = sd_rbox(vec3<f32>(v.x - 0.62, y, v.y + 0.06), vec3<f32>(0.06, 0.05, 0.1), 0.02);
        res = un(res, U2(min(arm, head), 11.0));
        res = un(res, U2(sd_cyl(vec3<f32>(p.x - pv.x, p.y, p.z - pv.y), 0.05, 0.2 + 0.12 * fi), 7.0));
    }
    // the snail: twelve steps, on the hour wheel
    let sq = p - vec3<f32>(-0.5, 0.0, 0.5);
    if (length(sq.xz) - 0.65 < res.x) {
        let v = rot2(u08_snail) * sq.xz;
        let a = atan2(v.y, v.x) + PI;
        let step = floor(a / (TAU / 12.0));
        res = un(res, U2(max((length(v) - 0.3 - step * 0.025) * 0.9, abs(sq.y) - 0.04), 0.0));
        res = un(res, U2(sd_cyl(sq, 0.05, 0.1), 7.0));
    }
    // the rack: a toothed arc on a lever pivoted at the right, its tail on the snail
    let rp = vec2<f32>(0.9, -0.3);
    let rq = p - vec3<f32>(rp.x, 0.05, rp.y);
    if (length(rq.xz) - 1.6 < res.x) {
        let v = rot2(-(2.6 + u08_rack)) * rq.xz;
        let arc = max(abs(length(v) - 1.1) - 0.06, abs(atan2(v.y, v.x)) - 0.35);
        let tth = max(abs(fract(atan2(v.y, v.x) / 0.05) - 0.5) * 0.055 - 0.012, abs(length(v) - 1.18) - 0.04);
        let arc2 = min(arc, max(tth, abs(atan2(v.y, v.x)) - 0.33));
        let arm = sd_box(vec3<f32>(v.x - 0.5, 0.0, v.y), vec3<f32>(0.55, 1.0, 0.04));
        res = un(res, U2(max(min(arc2, arm), abs(rq.y) - 0.025), 0.0));
        res = un(res, U2(sd_cyl(rq, 0.05, 0.1), 7.0));
    }
    return res;
}

fn look_08() -> Look {
    // low gong on each beat, high on each off-beat
    let h = B + 0.5;
    u08_lo = fract(B) + select(0.0, 100.0, B < 0.0);
    u08_hi = fract(h) + select(0.0, 100.0, h < 1.0);
    u08_hl = smoothstep(0.35, 0.97, fract(B)) * (1.0 - smoothstep(0.97, 1.0, fract(B)));
    u08_hh = smoothstep(0.35, 0.97, fract(h)) * (1.0 - smoothstep(0.97, 1.0, fract(h)));
    // the rack falls on the downbeat, comes back a tooth a beat
    let bb = fract(BAR) * 4.0;
    u08_rack = -0.2 * (1.0 - smoothstep(0.0, 0.15, bb)) * 0.0 + 0.06 * (4.0 - floor(bb) - smoothstep(0.0, 0.2, fract(bb))) * smoothstep(0.0, 0.05, fract(BAR));
    u08_snail = -BAR * 0.15;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-1.5, -0.6, k);
    let r = mix(3.6, 4.6, k);
    let at = vec3<f32>(cos(U08_FOOT) * 0.6, 0.0, sin(U08_FOOT) * 0.6);
    let eye = at + vec3<f32>(sin(a) * r * 0.7, r * 0.75, -cos(a) * r * 0.7);
    var l = look_default(eye, at);
    l.fov = 0.85;
    l.top = vec3<f32>(0.07, 0.07, 0.075);
    l.bottom = vec3<f32>(0.006);
    l.key = normalize(vec3<f32>(0.4, 0.9, 0.3));
    l.key_col = vec3<f32>(1.0, 0.95, 0.88) * 1.15;
    return l;
}
