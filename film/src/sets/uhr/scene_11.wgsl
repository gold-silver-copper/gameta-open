// Scene 11: finale. The watch from the dial side: an enamel dial with
// blued hands, a gold case, lugs and a knurled crown. The camera pulls from
// the small seconds out to the whole watch; the seconds hand ticks a second
// a beat and stops dead on the last bar's downbeat.

var<private> u11_s: f32;  // seconds hand
var<private> u11_m: f32;  // minute hand
var<private> u11_h: f32;  // hour hand

fn u11_hand(q: vec3<f32>, a: f32, len: f32, w: f32, y: f32) -> f32 {
    let v = rot2(a) * q.xz;
    // a leaf: widest a third out, pointed
    let t = clamp(v.y / len, -0.15, 1.0);
    let wd = w * (1.0 - abs(t - 0.3) / 0.75);
    return sd_box(vec3<f32>(v.x, q.y - y, v.y - len * 0.42), vec3<f32>(max(wd, 0.004), 0.006, len * 0.58));
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    let rr = length(p.xz);
    var res = U2(p.y + 0.6, 2.0);
    // nothing of the watch reaches past 3.5 (the lugs' tips)
    if (rr - 3.5 > res.x) { return res; }
    // the case: a middle, a fluted bezel, lugs, the crown at three
    let mid = max(rr - 2.45, abs(p.y + 0.15) - 0.3) - 0.04;
    let bez = sd_torus(p - vec3<f32>(0.0, 0.16, 0.0), 2.3, 0.12);
    let lq = vec3<f32>(abs(p.x) - 1.5, p.y + 0.12, abs(p.z) - 2.6);
    let lug = sd_rbox(lq, vec3<f32>(0.18, 0.13, 0.45), 0.08);
    let cq = (p - vec3<f32>(2.62, -0.1, 0.0)).yxz;
    let crown = (sd_cyl(cq, 0.3 + 0.012 * sin(atan2(cq.z, cq.x) * 30.0), 0.12) - 0.03) * 0.75;
    let stem = sd_cyl(cq + vec3<f32>(0.0, 0.15, 0.0), 0.08, 0.1);
    res = un(res, U2(min(min(max(mid, -(rr - 2.25)), bez), min(lug, min(crown, stem))), 5.0));
    if (rr > 2.3) { return vec2<f32>(min(res.x, rr - 2.3), res.y); }
    // the dial: enamel, a sunk small seconds at six
    let sc = vec2<f32>(0.0, -1.05);
    let sr = length(p.xz - sc);
    var dial = p.y - 0.0;
    dial = max(dial, -(max(sr - 0.48, -p.y - 0.03)));
    res = un(res, U2(max(dial, rr - 2.3), 4.0));
    // the hour marks: black enamel, double at twelve; the minute track
    let a = atan2(p.x, p.z);
    let s12 = sector(p.xz, 12.0);
    let mk = sd_box(vec3<f32>(s12.x - 1.85, p.y, s12.y), vec3<f32>(0.14, 0.012, 0.022));
    let s60 = sector(p.xz, 60.0);
    let mt = sd_box(vec3<f32>(s60.x - 2.1, p.y, s60.y), vec3<f32>(0.04, 0.008, 0.008));
    let tr = max(abs(abs(rr - 2.07) - 0.07) - 0.004, abs(p.y) - 0.006);
    let s30 = sector(p.xz - sc, 60.0);
    let st = sd_box(vec3<f32>(s30.x - 0.42, p.y + 0.03, s30.y), vec3<f32>(0.03, 0.008, 0.006));
    res = un(res, U2(min(min(mk, mt), min(tr, st)), 2.0));
    // the hands, blued: hour, minute, and the small seconds
    let hq = p;
    var hands = u11_hand(hq, u11_h, 1.25, 0.09, 0.06);
    hands = min(hands, u11_hand(hq, u11_m, 1.95, 0.07, 0.09));
    hands = min(hands, sd_cyl(p - vec3<f32>(0.0, 0.09, 0.0), 0.07, 0.03));
    let sq = p - vec3<f32>(sc.x, 0.0, sc.y);
    hands = min(hands, u11_hand(sq, u11_s, 0.42, 0.025, 0.0));
    hands = min(hands, sd_cyl(sq, 0.035, 0.02));
    res = un(res, U2(hands, 11.0));
    return res;
}

fn look_11() -> Look {
    // the seconds stop dead on the last bar's downbeat
    let stop = LEN * u.bpm / 60.0 - 4.0;
    let b = min(B, stop);
    let f = fract(b);
    let sec = floor(b) + select(smoothstep(0.0, 0.08, f) + 0.04 * sin(f * 60.0) * exp(-f * 20.0), 0.0, B >= stop);
    u11_s = -sec * TAU / 60.0;
    let mins = 8.0 + sec / 60.0;
    u11_m = -mins * TAU / 60.0;
    u11_h = -(10.0 + mins / 60.0) * TAU / 12.0;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let z = smoothstep(0.0, 0.85, k);
    let at = mix(vec3<f32>(0.0, 0.0, -1.05), vec3<f32>(0.0, 0.0, 0.0), z);
    let eye = at + mix(vec3<f32>(0.3, 1.3, -0.6), vec3<f32>(1.6, 7.5, -5.5), z);
    var l = look_default(eye, at);
    l.fov = 0.8;
    l.top = vec3<f32>(0.09, 0.08, 0.07);
    l.bottom = vec3<f32>(0.006);
    l.key = normalize(vec3<f32>(-0.15, 1.0, -0.2));
    l.key_col = vec3<f32>(1.0, 0.96, 0.9) * 1.1;
    return l;
}
