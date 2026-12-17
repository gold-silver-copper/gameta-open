// Scene 05: lader. A gear-driven centrifugal supercharger: the engine's
// gear drives a layshaft pinion, the layshaft's big gear drives the
// impeller's pinion, nine to one; the impeller flings the air outward
// through the diffuser vanes into the spiral volute, which is cut open.
// Impeller axis z, the eye (intake) facing +z.

var<private> l05_a0: f32; // engine gear
var<private> l05_a1: f32; // layshaft
var<private> l05_a2: f32; // impeller

const L05_C0: vec2f = vec2f(-0.72, -1.96);
const L05_C1: vec2f = vec2f(0.0, -1.0);

fn l05_gear(p: vec3f, c: vec2f, z: f32, n: f32, rad: f32, h: f32, a: f32) -> f32 {
    let q = p - vec3f(c, z);
    return sd_gear(vec3f(q.x, q.z, q.y), n, rad, h, a);
}

fn map_05(p: vec3f) -> vec2f {
    var r = U2(p.y + 3.4, 2.0);
    let bound = sd_box(p - vec3f(-0.2, -0.7, -0.5), vec3f(2.3, 2.5, 1.6));
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    let rr = length(p.xy);
    let ang = atan2(p.y, p.x);
    // the volute: a scroll growing round the impeller, cut open in front
    let grow = fract((ang + PI) / TAU);
    let vr = 0.18 + 0.22 * grow;
    var vol = length(vec2f(rr - 1.55 - vr * 0.5, p.z)) - vr - 0.05;
    vol = min(vol, max(rr - 1.5, abs(p.z) - 0.2));
    vol = max(vol, -(length(vec2f(rr - 1.55 - vr * 0.5, p.z)) - vr));
    vol = max(vol, -max(rr - 1.5, abs(p.z) - 0.15));
    // the eye and its intake bell in front
    var eye = max(abs(rr - 0.55) - 0.04, abs(p.z - 0.6) - 0.4);
    eye = min(eye, max(abs(length(vec2f(rr - 1.0, p.z - 1.0)) - 0.45) - 0.04, max(p.z - 1.0, -rr + 0.55)));
    vol = min(vol, eye);
    let cut = min(p.z, p.x + 0.3);
    r = un(r, U2(max(vol, cut), select(6.0, 3.0, cut > vol - 0.004)));
    // the back plate and gear case behind
    let plate = max(rr - 1.3, abs(p.z + 0.4) - 0.06);
    r = un(r, U2(plate, 6.0));
    // the diffuser vanes, fixed
    let ds = sector(rot2(0.13) * p.xy, 16.0);
    let vane = max(max(abs(ds.y + (ds.x - 1.15) * 0.4) - 0.02, abs(ds.x - 1.25) - 0.2), abs(p.z) - 0.1);
    r = un(r, U2(vane, 1.0));
    // the impeller: a hub, a back disc, radial vanes curving into the eye
    let iq = rot2(-l05_a2) * p.xy;
    let is = sector(iq, 12.0);
    let hgt = mix(0.45, 0.08, smoothstep(0.2, 1.05, is.x));
    let curl = select(0.0, (0.6 - is.x) * (p.z - 0.0) * 0.6, is.x < 0.6);
    let ivane = max(max(abs(is.y - curl) - 0.025, abs(is.x - 0.6) - 0.45), max(p.z - hgt, -p.z - 0.1));
    let idisc = max(rr - 1.05, abs(p.z + 0.12) - 0.03);
    let ihub = sd_cyl(p.xzy - vec3f(0.0, 0.15, 0.0), 0.2 - p.z * 0.15, 0.3);
    r = un(r, U2(min(min(ivane * 0.8, idisc), ihub), 7.0));
    // the shafts and the gear train behind, nine to one
    r = un(r, U2(max(rr - 0.08, abs(p.z + 0.8) - 0.6), 7.0));
    r = un(r, U2(max(length(p.xy - L05_C1) - 0.08, abs(p.z + 1.1) - 0.4), 7.0));
    r = un(r, U2(max(length(p.xy - L05_C0) - 0.12, abs(p.z + 1.6) - 0.5), 7.0));
    let gb = p.z + 0.8;
    if (gb > 0.1) {
        r.x = min(r.x, gb);
    } else {
        r = un(r, U2(l05_gear(p, vec2f(0.0), -0.9, 10.0, 0.25, 0.07, l05_a2), 1.0));
        r = un(r, U2(l05_gear(p, L05_C1, -0.9, 30.0, 0.75, 0.07, l05_a1), 0.0));
        r = un(r, U2(l05_gear(p, L05_C1, -1.3, 12.0, 0.3, 0.08, l05_a1 + 0.1), 1.0));
        r = un(r, U2(l05_gear(p, L05_C0, -1.3, 36.0, 0.9, 0.08, l05_a0), 11.0));
    }
    // the air: blue streaks drawn in at the eye, flung out along spirals
    let ab = max(max(0.25 - rr, rr - 2.0), abs(p.z) - 0.5);
    if (ab > 0.1) {
        r.x = min(r.x, ab);
    } else {
        let arm = ang - 0.9 * log(rr) - l05_a2 * 0.25;
        let n = 9.0;
        let k = round(arm * n / TAU);
        let da = (arm - k * TAU / n) * rr;
        let dr = fract(rr * 2.5 - T * 2.0 + k * 0.31) - 0.5;
        let streak = length(vec3f(da, dr * 0.25, p.z - 0.25 * smoothstep(1.0, 0.3, rr))) - 0.022;
        r = un(r, U2(streak, 9.0));
    }
    let eb = max(rr - 0.5, abs(p.z - 0.9) - 0.9);
    if (eb > 0.1) {
        r.x = min(r.x, eb);
    } else {
        let sq = sector(p.xy, 6.0);
        let dz = fract(p.z * 2.0 + T * 2.0) - 0.5;
        r = un(r, U2(length(vec3f(sq.x - 0.32, sq.y, dz * 0.25)) - 0.02, 9.0));
    }
    return r;
}

fn look_05() -> Look {
    // the engine gear turns a quarter turn a bar; the layshaft three times, the impeller nine
    l05_a0 = BAR * TAU * 0.25;
    let d01 = atan2(L05_C1.y - L05_C0.y, L05_C1.x - L05_C0.x);
    l05_a1 = mesh_angle(l05_a0, 36.0, 12.0, d01) - 0.1;
    let d12 = atan2(-L05_C1.y, -L05_C1.x);
    l05_a2 = mesh_angle(l05_a1, 30.0, 10.0, d12);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(1.15, 0.45, smoothstep(0.0, 1.0, k));
    let at = vec3f(-0.1, -0.5, -0.3);
    let d = mix(6.8, 5.2, k);
    var l = look_default(at + vec3f(d * sin(a), 1.8, d * cos(a)), at);
    l.fov = 0.95;
    l.key = normalize(vec3f(0.5, 0.8, 0.6));
    return l;
}
