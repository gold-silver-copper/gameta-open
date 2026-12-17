// Scene 05: walzen. Three wired rotors on one axle stepping like an
// odometer: the right one a step every beat, pushed by its pawl on the
// ratchet; its notch lets the middle pawl drop in and carry the middle one
// on, and on beat three the middle's own notch carries the left one too.

var<private> r05_pos: array<f32, 3>;
var<private> r05_drop: array<f32, 3>;
var<private> r05_push: f32;

fn r05_setup() {
    let b = max(B, 0.0);
    let f = fract(b);
    let e = smoothstep(0.0, 0.3, f);
    let nf = 9.0 + floor(b);
    let nm = 10.0 + floor(nf / 12.0);
    let ns = 4.0 + floor(nm / 12.0);
    r05_pos[2] = nf - 1.0 + e;
    let cm = select(0.0, 1.0, nf % 12.0 == 0.0);
    let cs = select(0.0, 1.0, nm % 12.0 == 0.0 && cm > 0.5);
    r05_pos[1] = nm - cm * (1.0 - e);
    r05_pos[0] = ns - cs * (1.0 - e);
    // pawls: the right one always drops in; the others only into a notch
    r05_drop[2] = 1.0;
    r05_drop[1] = cm;
    r05_drop[0] = cs;
    r05_push = sin(clamp(f / 0.3, 0.0, 1.0) * PI * 0.5) * (1.0 - smoothstep(0.5, 0.9, f));
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.75, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.1, 0.0), vec3<f32>(1.5, 1.05, 0.8));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    let i = clamp(round(p.x / 0.62 + 1.0), 0.0, 2.0);
    let q = vec3<f32>(p.x - (i - 1.0) * 0.62, p.y, p.z);
    let ang = -r05_pos[i32(i)] * TAU / 12.0;
    let yz = rot2(ang) * q.yz;
    let rq = vec3<f32>(q.x, yz);
    // the rotor body, black, with a lettering ring of twelve white marks
    let body = sd_cyl(vec3<f32>(rq.y, rq.x, rq.z), 0.5, 0.16) - 0.02;
    var mb = 2.0;
    let s12 = sector(rq.yz, 12.0);
    if (body < 0.01 && abs(rq.x) < 0.08 && abs(s12.y) < 0.045) {
        mb = select(4.0, 3.0, abs(atan2(rq.z, rq.y)) < 0.2);
    }
    res = un(res, U2(body, mb));
    // contact studs on the right face, spring pins on the left: copper
    let st = vec3<f32>(rq.x - 0.18 * sign(rq.x), s12.x - 0.32, s12.y);
    res = un(res, U2(sd_cyl(vec3<f32>(st.y, st.x, st.z), 0.035, 0.03) - 0.005, 5.0));
    // the ratchet on the right, the notch ring on the left
    let g = sd_gear(vec3<f32>(rq.y, rq.x - 0.23, rq.z), 12.0, 0.42, 0.04, 0.0);
    res = un(res, U2(g, 0.0));
    let nr = sd_cyl(vec3<f32>(rq.y, rq.x + 0.23, rq.z), 0.46, 0.04);
    let notch = sd_box(vec3<f32>(rq.x + 0.23, rq.y - 0.46, rq.z), vec3<f32>(0.06, 0.08, 0.05));
    res = un(res, U2(max(nr, -notch), 1.0));
    // the axle
    res = un(res, U2(sd_cyl(vec3<f32>(p.y, p.x, p.z), 0.06, 1.4), 7.0));
    // the pawl over each ratchet: pivoted behind, its tip on the ratchet,
    // pushed forward each beat; it drops deep only through a notch
    let drop = r05_drop[i32(i)];
    let tip = vec3<f32>(0.23, 0.47 - 0.05 * drop * r05_push, 0.12 + 0.13 * r05_push);
    let piv = vec3<f32>(0.23, 0.95, -0.45);
    res = un(res, U2(sd_capsule(q, piv, tip, 0.03), 11.0));
    res = un(res, U2(sd_cyl(vec3<f32>(q.x - 0.23, q.z + 0.45, q.y - 0.95).xzy, 0.05, 0.06), 7.0));
    // the bar working all three pawls, brass
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, 0.95, -0.45), vec3<f32>(1.2, 0.03, 0.03), 0.01), 1.0));
    // the frame
    let ch = vec3<f32>(abs(p.x) - 1.3, p.y + 0.2, p.z);
    res = un(res, U2(sd_rbox(ch, vec3<f32>(0.05, 0.6, 0.55), 0.03), 6.0));
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, -0.72, 0.0), vec3<f32>(1.4, 0.04, 0.65), 0.02), 6.0));
    return res;
}

fn look_05() -> Look {
    r05_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = 0.6 - 0.9 * k;
    var l = r00_look(vec3<f32>(2.7 * sin(a), 1.3, 2.7 * cos(a)), vec3<f32>(0.0, 0.15, 0.0));
    l.fov = 0.85;
    l.key = normalize(vec3<f32>(0.4, 0.8, 0.6));
    return l;
}
