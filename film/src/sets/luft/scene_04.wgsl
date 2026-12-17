// Scene 04: vergaser. A downdraught carburettor cut through its middle
// (z > 0 removed, cut faces red): the float chamber on the left, its float
// riding the fuel and closing the needle valve; the main jet feeding the
// nozzle in the venturi's throat; the throttle butterfly below, opening
// on the beat. Air comes in at the top, fuel is drawn out at the throat
// where the air is fastest, and the mixture flows down to the engine.

var<private> l04_thr: f32;  // throttle opening 0..1
var<private> l04_lvl: f32;  // fuel level
var<private> l04_flow: f32; // how far the air has gone

fn l04_rv(y: f32) -> f32 {
    // the barrel's radius: wide at the horn, narrow at the venturi throat (y = 0.3)
    return 0.55 - 0.2 * exp(-pow((y - 0.3) / 0.45, 2.0)) + 0.15 * smoothstep(1.0, 1.6, y);
}

fn map_04(p: vec3f) -> vec2f {
    var r = U2(p.y + 2.2, 2.0);
    let bound = sd_box(p - vec3f(-0.5, 0.0, 0.0), vec3f(2.3, 2.0, 0.9));
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    let bx = vec2f(p.x - 0.5, p.z);
    let rb = length(bx);
    // the body: the barrel's casting and the float chamber's
    var body = sd_rbox(p - vec3f(0.5, -0.1, 0.0), vec3f(0.78, 1.45, 0.7), 0.08);
    body = min(body, sd_rbox(p - vec3f(-1.3, -0.45, 0.0), vec3f(0.7, 0.9, 0.62), 0.08));
    body = min(body, sd_box(p - vec3f(-0.4, -1.05, 0.0), vec3f(0.5, 0.18, 0.3)));
    body = min(body, sd_cyl(p - vec3f(0.5, 1.5, 0.0), 0.75, 0.1));
    // the barrel's bore with its venturi
    let bore = (rb - l04_rv(p.y)) * 0.8;
    body = max(body, -max(bore, abs(p.y - 0.1) - 1.8));
    // the float chamber, the passage from its bottom to the jet and up to the nozzle
    let ch = sd_box(p - vec3f(-1.3, -0.45, 0.0), vec3f(0.58, 0.78, 0.5));
    let duct = min(sd_box(p - vec3f(-0.4, -1.05, 0.0), vec3f(0.95, 0.05, 0.05)), sd_box(p - vec3f(0.5, -0.4, 0.0), vec3f(0.05, 0.7, 0.05)));
    let inlet = sd_box(p - vec3f(-1.3, 0.5, 0.0), vec3f(0.04, 0.3, 0.04));
    body = max(body, -min(min(ch, duct), inlet));
    let cut = p.z;
    r = un(r, U2(max(body, cut), select(6.0, 3.0, cut > body - 0.004)));
    // the fuel: in the chamber up to its level, in the passages, up to the nozzle
    let fuel = max(ch, p.y - l04_lvl);
    let fp = max(duct, p.y - select(0.3, l04_lvl, p.x < 0.3));
    r = un(r, U2(max(min(fuel, fp), cut), 11.0));
    // the main jet: a brass plug in the passage
    r = un(r, U2(max(sd_box(p - vec3f(-0.1, -1.05, 0.0), vec3f(0.04, 0.09, 0.09)), -max(abs(p.y + 1.05) - 0.02, abs(p.z) - 0.02)), 1.0));
    // the nozzle at the throat
    let noz = max(length(vec2f(p.x - 0.5, p.z)) - 0.05, abs(p.y + 0.02) - 0.34);
    r = un(r, U2(max(noz, -(length(vec2f(p.x - 0.5, p.z)) - 0.025)), 1.0));
    // the float: a brass drum on a hinged arm, the needle above it
    let fy = l04_lvl - 0.05;
    let fl = sd_rbox(p - vec3f(-1.35, fy, 0.0), vec3f(0.4, 0.17, 0.35), 0.12);
    r = un(r, U2(max(fl, cut + 0.12), 1.0));
    let needle_y = fy + 0.62;
    let needle = sd_capsule(p, vec3f(-1.3, fy + 0.15, 0.0), vec3f(-1.3, needle_y, 0.0), 0.025);
    let tip = max(length(p.xz - vec2f(-1.3, 0.0)) - 0.06 * clamp((needle_y + 0.12 - p.y) / 0.12, 0.0, 1.0), abs(p.y - needle_y - 0.06) - 0.06);
    r = un(r, U2(min(needle, tip), 7.0));
    r = un(r, U2(sd_capsule(p, vec3f(-0.8, fy + 0.05, -0.2), vec3f(-0.75, -0.45, -0.2), 0.02), 0.0));
    // the throttle butterfly on its spindle, with its lever outside
    let tq = vec3f(rot2(-l04_thr * 1.35) * (p.xy - vec2f(0.5, -0.95)), p.z);
    let disc = max(length(tq.xz) - 0.52, abs(tq.y) - 0.02);
    r = un(r, U2(min(disc, max(length(tq.xy) - 0.035, abs(p.z) - 0.85)), 1.0));
    r = un(r, U2(max(sd_capsule(tq, vec3f(0.0, 0.0, -0.85), vec3f(0.45, 0.0, -0.85), 0.04), 0.0), 7.0));
    // the air coming in: white streaks; the mixture: blue droplets below the throat
    let sx = p.x - 0.5;
    let sb = sd_box(vec3f(sx, p.y - 0.1, p.z), vec3f(0.55, 2.1, 0.12));
    if (sb > 0.1) {
        r.x = min(r.x, sb);
    } else {
        let lane = clamp(round(sx / 0.13), -3.0, 3.0);
        let lx = sx - lane * 0.13 * min(l04_rv(p.y) / 0.55, 1.0);
        let ly = fract(p.y * 1.6 + l04_flow + lane * 0.37) - 0.5;
        let dash = length(vec2f(lx, ly / 1.6)) - 0.018;
        let streak = max(length(vec3f(lx, ly / 1.6 * 0.4, p.z)) - 0.02, abs(sx) - l04_rv(p.y) + 0.05);
        r = un(r, U2(select(streak, max(dash, abs(p.z) - 0.03), p.y < 0.3), select(4.0, 9.0, p.y < 0.3)));
    }
    // the fuel spraying from the nozzle
    let spr = length(vec3f(p.x - 0.5, (fract(p.y * 4.0 + l04_flow * 2.5) - 0.5) / 4.0, p.z)) - 0.03 - 0.25 * clamp(0.3 - p.y, 0.0, 1.0) * l04_thr;
    r = un(r, U2(max(spr, max(p.y - 0.32, -0.55 - p.y)) , 9.0));
    return r;
}

fn look_04() -> Look {
    // the throttle opens on each downbeat and eases back over the bar
    let fb = fract(BAR);
    l04_thr = 0.15 + 0.85 * smoothstep(0.0, 0.08, fb) * (1.0 - smoothstep(0.35, 1.0, fb));
    l04_lvl = -0.35 - 0.06 * l04_thr;
    l04_flow = T * 1.2 + BAR * 1.5 + floor(BAR) * 0.0;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(0.25, -0.35, smoothstep(0.0, 1.0, k));
    let at = vec3f(-0.3, -0.2, 0.0);
    let d = mix(6.0, 4.8, k);
    var l = look_default(at + vec3f(d * sin(a), 0.6, d * cos(a)), at);
    l.fov = 0.95;
    l.key = normalize(vec3f(0.3, 0.7, 0.8));
    return l;
}
