// Scene 02: propeller. A variable-pitch hub cut away: oil pushes the
// piston along the shaft's axis, its yoke carries a pin on each blade's
// crank arm, so all three blades twist together, fine pitch to coarse and
// back, while the propeller turns slowly. Shaft axis z, the nose at +z.

var<private> l02_rot: f32;
var<private> l02_beta: f32;
var<private> l02_zp: f32;

fn map_02(p: vec3f) -> vec2f {
    var r = U2(p.y + 3.0, 2.0);
    let bound = max(length(p.xy) - 2.8, abs(p.z - 0.2) - 1.6);
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    let rr = length(p.xy);
    // the hub barrel and its nose dome, a quarter cut away (x > 0, y > 0)
    let cut = min(p.x, p.y);
    var hub = sd_cyl(p.xzy, 0.75, 0.55);
    hub = smin(hub, sd_cyl((p - vec3f(0.0, 0.0, 0.85)).xzy, 0.5, 0.45), 0.1);
    hub = max(hub, -sd_cyl(p.xzy, 0.62, 0.45));
    hub = max(hub, -sd_cyl((p - vec3f(0.0, 0.0, 0.85)).xzy, 0.4, 0.38));
    // the blade sockets
    let hq = rot2(l02_rot) * p.xy;
    let hs = sector(hq, 3.0);
    hub = max(hub, -(length(vec2f(hs.y, p.z)) - 0.24));
    r = un(r, U2(max(hub, cut), select(0.0, 3.0, cut > hub - 0.004)));
    // the oil behind the piston, the piston and its yoke reaching to the pins
    let oil = max(rr - 0.39, abs(p.z - (l02_zp + 1.23) * 0.5) - max((1.23 - l02_zp) * 0.5 - 0.06, 0.0));
    r = un(r, U2(max(oil, cut), 11.0));
    let pis = sd_cyl((p - vec3f(0.0, 0.0, l02_zp + 0.05)).xzy, 0.39, 0.05);
    let yoke = max(min(rr - 0.18, max(abs(hs.y) - 0.07, hs.x - 0.5)), abs(p.z - l02_zp + 0.25) - 0.03);
    let rodp = max(rr - 0.06, abs(p.z - l02_zp + 0.12) - 0.15);
    r = un(r, U2(min(min(pis, yoke), rodp), 7.0));
    // the shaft behind
    r = un(r, U2(max(rr - 0.2, abs(p.z + 1.1) - 0.6), 0.0));
    r = un(r, U2(max(rr - 0.35, abs(p.z + 0.65) - 0.08), 6.0));
    // one blade: y out along it, the section turned by pitch plus twist
    let q = vec3f(hs.y, hs.x, p.z);
    let bq = vec2f(q.x, q.z);
    // the root: a turning drum with a red index mark, the crank arm and its pin
    let rq = rot2(-l02_beta) * bq;
    var root = max(length(bq) - 0.2, abs(q.y - 0.75) - 0.3);
    let flange = max(length(bq) - 0.27, abs(q.y - 0.55) - 0.04);
    root = min(root, flange);
    r = un(r, U2(root, select(7.0, 3.0, rq.x > 0.17 && abs(q.y - 0.85) < 0.2 && abs(rq.y) < 0.04)));
    let pin = vec2f(0.0, 0.22);
    let pin_w = rot2(l02_beta) * pin;
    let arm = max(sd_capsule(vec3f(bq, 0.0), vec3f(0.0), vec3f(pin_w, 0.0), 0.05), abs(q.y - 0.5) - 0.025);
    let pinb = max(length(bq - pin_w) - 0.035, abs(q.y - 0.42) - 0.1);
    r = un(r, U2(min(arm, pinb), 1.0));
    // the blade itself, twisted, from root to a rounded tip
    let y = q.y;
    let tw = l02_beta + 0.5 * (1.0 - (y - 0.9) / 1.8);
    let sq = rot2(-tw) * bq;
    let ch = mix(0.32, 0.2, clamp((y - 0.9) / 1.8, 0.0, 1.0));
    let th = mix(0.06, 0.02, clamp((y - 0.9) / 1.8, 0.0, 1.0));
    let e = sq.x / ch;
    let blade = (length(vec2f(e, sq.y / th)) - 1.0) * min(ch, th) * 0.8;
    let bl = max(blade, max(y - 2.7, 0.9 - y));
    r = un(r, U2(bl, select(2.0, 12.0, y > 2.45)));
    return r;
}

fn look_02() -> Look {
    // pitch: fine to coarse and back once every three bars, stepping on the beats
    let ph = BAR / 3.0;
    let st = floor(B) + smoothstep(0.0, 0.35, fract(B));
    l02_beta = mix(0.15, 1.0, 0.5 - 0.5 * cos(TAU * st / 12.0));
    l02_zp = 0.6 + 0.22 * sin(l02_beta);
    l02_rot = T * 0.35 + ph * 0.0;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    // far enough back that the hub and the blade roots read whole, the blades cropped
    let a = mix(0.95, 0.5, smoothstep(0.0, 1.0, k));
    let d = mix(5.0, 4.6, smoothstep(0.0, 1.0, k));
    var l = look_default(vec3f(d * sin(a), 1.6, d * cos(a)), vec3f(0.0, 0.15, 0.4));
    l.fov = 0.95;
    l.key = normalize(vec3f(0.6, 0.8, 0.5));
    return l;
}
