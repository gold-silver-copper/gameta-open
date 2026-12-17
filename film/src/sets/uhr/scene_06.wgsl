// Scene 06: mondphase. The moon disc, blued steel with two gold moons and
// gold stars, 59 teeth; a finger on the 24-hour wheel pushes it one tooth a
// beat and the jumper's roller drops it into place. The enamel dial over
// its left half has the moon window with the two hills the moons set behind.

var<private> u06_a: f32;   // disc angle
var<private> u06_fg: f32;  // finger angle

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.3 + u03_perlage(p.xz), 0.0);
    if (p.y > 0.4) { return un(res, U2(p.y - 0.3, 0.0)); }
    // the disc
    let dq = p;
    if (length(p.xz) - 1.7 < res.x) {
        res = un(res, U2(sd_gear(dq, 59.0, 1.55, 0.02, u06_a), 11.0));
        let v = rot2(u06_a) * p.xz;
        // two moons, opposite, raised gold, and stars
        let s2 = sector(v, 2.0);
        let moon = max(length(s2 - vec2<f32>(1.0, 0.0)) - 0.34, abs(p.y - 0.02) - 0.012);
        let s9 = sector(rot2(0.35) * v, 9.0);
        let star = max(length(s9 - vec2<f32>(1.25, 0.0)) - 0.03, abs(p.y - 0.02) - 0.01);
        let s7 = sector(rot2(0.9) * v, 7.0);
        let star2 = max(length(s7 - vec2<f32>(0.72, 0.0)) - 0.022, abs(p.y - 0.02) - 0.01);
        res = un(res, U2(min(moon, min(star, star2)), 5.0));
        res = un(res, U2(sd_cyl(p, 0.06, 0.06), 7.0));
    }
    // the dial over the left half, with the moon window
    let wq = p.xz - vec2<f32>(0.0, 0.0);
    var win = max(max(length(wq) - 1.4, 0.62 - length(wq)), -wq.x + 0.25);
    win = max(win, -(length(wq - vec2<f32>(0.25, 0.75)) - 0.36));
    win = max(win, -(length(wq - vec2<f32>(0.25, -0.75)) - 0.36));
    // the full dial, the bow-shaped window cut, its right edge cut away
    var dial = max(abs(p.y - 0.09) - 0.03, length(p.xz) - 2.6);
    dial = max(dial, -win);
    dial = max(dial, -(length(p.xz - vec2<f32>(2.9, -0.2)) - 1.25));
    res = un(res, U2(dial, 4.0));
    // a gold bevel round the window
    res = un(res, U2(max(abs(win) - 0.02, abs(p.y - 0.12) - 0.012), 5.0));
    // the 24-hour wheel and its finger, right of the disc
    let hq = p - vec3<f32>(2.25, 0.0, -0.4);
    if (length(hq.xz) - 0.8 < res.x) {
        res = un(res, U2(sd_gear(hq, 40.0, 0.55, 0.02, u06_fg), 1.0));
        let fv = rot2(u06_fg) * hq.xz;
        res = un(res, U2(sd_rbox(vec3<f32>(fv.x + 0.45, hq.y - 0.04, fv.y), vec3<f32>(0.25, 0.015, 0.03), 0.01), 0.0));
    }
    // the jumper: a blued spring arm ending in a roller between two teeth
    let jq = p - vec3<f32>(1.25, 0.04, 1.4);
    let jv = rot2(0.75) * jq.xz;
    let jl = sd_rbox(vec3<f32>(jv.x - 0.5, jq.y, jv.y), vec3<f32>(0.5, 0.015, 0.03), 0.01);
    res = un(res, U2(jl, 11.0));
    res = un(res, U2(sd_cyl(jq, 0.05, 0.03), 7.0));
    return res;
}

fn look_06() -> Look {
    let f = fract(B);
    // the finger engages in the last fifth of the beat and the jumper
    // snaps the disc the rest of the way on the beat
    let push = smoothstep(0.8, 1.0, f);
    u06_a = -(floor(B) + push) * TAU / 59.0 + 0.6;
    u06_fg = -(B * TAU / 1.0) * 0.0 - (floor(B) + smoothstep(0.0, 1.0, f)) * TAU / 4.0;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(1.2, 0.0, smoothstep(0.0, 0.8, k));
    let r = mix(4.2, 3.0, k);
    let at = vec3<f32>(mix(0.9, 0.2, k), 0.0, 0.0);
    let eye = at + vec3<f32>(sin(a) * r * 0.6, r, -cos(a) * r * 0.6 - 0.3);
    var l = look_default(eye, at);
    l.fov = 0.85;
    l.top = vec3<f32>(0.05, 0.06, 0.09);
    l.bottom = vec3<f32>(0.004, 0.005, 0.01);
    l.key = normalize(vec3<f32>(-0.4, 0.85, -0.4));
    l.key_col = vec3<f32>(1.0, 0.95, 0.88) * 1.1;
    return l;
}
