// Scene 09: aufzug. The automatic rotor swings with the wrist, one swing a
// beat, on its ball bearing (the balls roll round at half its speed). Its
// hub gear turns the first reversing wheel both ways; the second reversing
// wheel only ever turns one way (its click wheels let the backswing slip),
// so the ratchet wheel on the barrel arbor winds on, a click at each turn.

var<private> u09_rot: f32;   // rotor angle
var<private> u09_tv: f32;    // how far it has swung in all (one way)

fn map_09(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.3 + u03_perlage(p.xz), 0.0);
    if (p.y > 0.7) { return un(res, U2(p.y - 0.6, 0.0)); }
    // the rotor: a half disc, its heavy gold rim, on the bearing
    let v = rot2(u09_rot) * p.xz;
    if (length(p.xz) - 2.3 < res.x) {
        let rr = length(v);
        let half = -v.y;
        let body = max(max(rr - 2.2, -half - 0.25), abs(p.y - 0.42) - 0.02);
        // three windows cut through the body
        let s = sector(rot2(-PI * 0.5) * v, 7.0);
        let win = max(length(s - vec2<f32>(1.3, 0.0)) - 0.32, -half + 0.4);
        // the body red gold; the heavy rim, yellow gold, stands proud of it
        // with a cut groove between, so its edge reads
        let groove = max(abs(rr - 1.86) - 0.012, abs(p.y - 0.44) - 0.01);
        res = un(res, U2(max(max(body, -win), -groove), 5.0));
        let rim = max(max(abs(rr - 2.05) - 0.17, -half + 0.05), abs(p.y - 0.4) - 0.07);
        res = un(res, U2(max(rim - 0.01, -groove), 1.0));
        // the bearing: outer race, nine balls rolling at half the speed, hub
        let bq = p - vec3<f32>(0.0, 0.3, 0.0);
        res = un(res, U2(max(abs(length(bq.xz) - 0.36) - 0.05, abs(bq.y) - 0.05), 7.0));
        let bv = rot2(u09_rot * 0.5) * bq.xz;
        let s9 = sector(bv, 9.0);
        res = un(res, U2(length(vec3<f32>(s9.x - 0.26, bq.y, s9.y)) - 0.05, 0.0));
        res = un(res, U2(sd_cyl(bq, 0.17, 0.08), 11.0));
        // the hub gear under it
        res = un(res, U2(sd_gear(p - vec3<f32>(0.0, 0.13, 0.0), 30.0, 0.45, 0.025, -u09_rot), 1.0));
    }
    // the reversing wheels and the reduction train to the ratchet
    let c1 = vec2<f32>(0.0, -0.6);
    let a1 = u02_mesh(-u09_rot, 30.0, 10.0, -PI * 0.5);
    let r1 = p - vec3<f32>(c1.x, 0.13, c1.y);
    res = un(res, U2(sd_gear(r1, 10.0, 0.15, 0.03, a1), 7.0));
    res = un(res, U2(sd_gear(r1 - vec3<f32>(0.0, -0.08, 0.0), 36.0, 0.45, 0.02, a1), 1.0));
    // the second reversing wheel turns one way only
    let c2 = c1 + vec2<f32>(0.62, -0.62) * (0.9 / 0.8768);
    let r2 = p - vec3<f32>(c2.x, 0.05, c2.y);
    res = un(res, U2(sd_gear(r2, 36.0, 0.45, 0.02, u09_tv * 0.8), 1.0));
    res = un(res, U2(sd_cyl(r2, 0.04, 0.2), 7.0));
    // the ratchet wheel, steel, big, sunray, with its click
    let c3 = vec2<f32>(-1.1, -1.5);
    let r3 = p - vec3<f32>(c3.x, 0.0, c3.y);
    let ra = -u09_tv * 0.12;
    res = un(res, U2(sd_gear(r3, 60.0, 0.8, 0.04, ra), 7.0));
    let cl = rot2(-0.4 - 0.08 * fract(-ra / (TAU / 60.0))) * (p.xz - (c3 + vec2<f32>(0.95, 0.3)));
    res = un(res, U2(sd_rbox(vec3<f32>(cl.x + 0.15, p.y - 0.0, cl.y), vec3<f32>(0.18, 0.035, 0.035), 0.01), 11.0));
    return res;
}

fn look_09() -> Look {
    let A = 1.4;
    let ph = B * PI;
    u09_rot = A * sin(ph) + 0.3;
    // how far it has swung in all: the total of |d rot|
    let n = floor(ph / PI + 0.5);
    let sg = select(1.0, -1.0, n % 2.0 != 0.0);
    u09_tv = A * (2.0 * n + sg * sin(ph));
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.4, 0.5, k);
    let r = mix(5.4, 4.4, k);
    let at = vec3<f32>(-0.2, 0.0, -0.4);
    let eye = at + vec3<f32>(sin(a) * r * 0.6, r * 0.85, -cos(a) * r * 0.6);
    var l = look_default(eye, at);
    l.fov = 0.85;
    l.top = vec3<f32>(0.085, 0.075, 0.065);
    l.bottom = vec3<f32>(0.006);
    l.key = normalize(vec3<f32>(0.5, 0.85, -0.3));
    l.key_col = vec3<f32>(1.0, 0.94, 0.85) * 1.15;
    return l;
}
