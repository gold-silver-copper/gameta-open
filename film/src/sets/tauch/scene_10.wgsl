// Scene 10: druckluke. A pressure hatch in section: the cover swings down
// on its hinge onto the rubber gasket of the coaming; the handwheel turns,
// a notch a beat, and its spindle's cam drives six dogs out under the
// coaming's lip. Then the sea comes over the top, and its pressure only
// presses the cover harder onto its seat.

var<private> t10_close: f32;
var<private> t10_lock: f32;
var<private> t10_sea: f32;

const T10_R: f32 = 0.7;

fn t10_cut(d: vec2f, p: vec3f) -> vec2f {
    return U2(max(d.x, p.z), select(d.y, 3.0, p.z > d.x - 0.004));
}

fn map_10(p: vec3f) -> vec2f {
    let bound = sd_box(p - vec3f(0.0, 0.4, -0.8), vec3f(2.6, 2.0, 2.6));
    if (bound > 0.3) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    let rr = length(p.xz);
    // the hull plate, the coaming ring and its lip below
    let plate = max(sd_box(p - vec3f(0.0, -0.3, -0.8), vec3f(2.4, 0.06, 2.4)), T10_R - rr);
    let coam = max(abs(rr - T10_R - 0.04) - 0.04, abs(p.y + 0.05) - 0.28);
    let lip = max(max(abs(rr - T10_R + 0.04) - 0.08, abs(p.y + 0.28) - 0.03), 0.0);
    r = un(r, t10_cut(U2(min(min(plate, coam), lip), 6.0), p));
    // the hinge, at -x
    let hc = vec3f(-T10_R - 0.15, 0.3, 0.0);
    r = un(r, t10_cut(U2(max(length((p - hc).xy) - 0.06, abs(p.z) - 0.25), 7.0), p));
    // the cover and everything on it, swung about the hinge
    let ang = (1.0 - t10_close) * 1.9;
    let hq = p - hc;
    let xy = rot2(ang) * hq.xy;
    let push = 0.012 * t10_sea;
    let q = vec3f(xy.x - T10_R - 0.15, xy.y + 0.3 - 0.28 + push, hq.z); // cover frame: y = 0 its seat
    let qr = length(q.xz);
    var cover = max(length(q - vec3f(0.0, -1.2, 0.0)) - 1.36, max(qr - T10_R - 0.06, -q.y + 0.02));
    cover = min(cover, max(length(q.xy - vec2f(-T10_R - 0.15, 0.06)) - 0.07, abs(q.z) - 0.2));
    r = un(r, t10_cut(U2(cover, 6.0), q));
    let gasket = length(vec2f(qr - T10_R - 0.04, q.y - 0.0)) - 0.03 + 0.008 * t10_sea;
    r = un(r, t10_cut(U2(gasket, 2.0), q));
    // the spindle, the handwheel below, the cam disc
    let wa = t10_lock * TAU * 1.5;
    r = un(r, U2(sd_cyl(q - vec3f(0.0, -0.25, 0.0), 0.035, 0.27), 7.0));
    let wq = q - vec3f(0.0, -0.5, 0.0);
    let wr = rot2(wa) * wq.xz;
    let wheel = min(sd_torus(wq, 0.28, 0.025), max(length(vec2f(sector(wr, 5.0).y, wq.y)) - 0.016, length(wr) - 0.28));
    r = un(r, U2(wheel, 3.0));
    let cq = q - vec3f(0.0, -0.2, 0.0);
    let cr = rot2(wa * 0.15) * cq.xz;
    r = un(r, U2(sd_cyl(cq, 0.16, 0.025), 1.0));
    // six dogs sliding out in guides, each driven by a link from the cam
    let s = sector(q.xz, 6.0);
    let ext = t10_lock * 0.2;
    let dog = sd_box(vec3f(s.x - 0.45 - ext, q.y + 0.2, s.y), vec3f(0.12, 0.022, 0.035));
    let guide = sd_box(vec3f(s.x - 0.48, q.y + 0.155, s.y), vec3f(0.14, 0.02, 0.06));
    r = un(r, t10_cut(U2(dog, 0.0), q));
    r = un(r, t10_cut(U2(guide, 6.0), q));
    let cs = sector(cr, 6.0);
    let pin = vec2f(0.12, 0.0);
    let lk = sd_capsule(vec3f(cs.x, cq.y + 0.0, cs.y), vec3f(pin.x, 0.0, pin.y + 0.06 * (1.0 - t10_lock)), vec3f(0.33 + ext, 0.0, 0.0), 0.014);
    r = un(r, U2(lk, 7.0));
    // the sea over the top: a moving surface, bright where the waves
    // focus the light; under it the hatch stays in view
    if (t10_sea > 0.01) {
        let lev = mix(-0.2, 0.75, t10_sea);
        let wv = 0.03 * sin(p.x * 4.0 + T * 2.0) + 0.025 * sin(p.z * 5.0 - T * 1.6 + p.x * 2.0);
        let surf = max((abs(p.y - lev - wv) - 0.008) * 0.8, max(sd_box(p - vec3f(0.0, 0.4, -0.8), vec3f(2.4, 1.5, 2.4)), p.z));
        // chrome, so from below it mirrors the sea's blue-green (the
        // studio's bottom, set in look_10); the flecks glow
        let ca = sin(p.x * 9.0 + T * 2.0 + sin(p.z * 7.0)) * sin(p.z * 8.0 - T * 1.7 + sin(p.x * 6.0));
        r = un(r, U2(surf, select(7.0, 10.0, ca > 0.8)));
    }
    return r;
}

fn look_10() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 32.0 / nb;
    let c = smoothstep(0.0, 6.0, b);
    t10_close = c * c + 0.04 * sin(clamp(b - 6.0, 0.0, PI)) * 0.0;
    let bb = clamp(b - 8.0, 0.0, 8.0);
    t10_lock = (floor(bb) + smoothstep(0.0, 0.4, fract(bb))) / 8.0;
    t10_sea = smoothstep(18.0, 28.0, b);
    let a = 0.9 + 0.3 * sin(T * 0.2);
    let at = vec3f(0.0, -0.15, -0.3);
    var l = t00_look(at + vec3f(2.9 * cos(a), mix(1.3, -0.9, smoothstep(6.0, 14.0, b)), 2.9 * sin(a) + 0.8), at);
    l.fov = 1.05;
    // under the sea: the water below the surface is blue-green, what the
    // surface mirrors from beneath, and the key comes in low from the open
    // section side so the surface does not shade the hatch under it
    l.bottom = mix(l.bottom, vec3f(0.06, 0.5, 0.45), t10_sea);
    l.key = normalize(mix(l.key, vec3f(0.35, 0.4, 0.9), t10_sea));
    l.key_col = l.key_col * (1.0 + 0.4 * t10_sea);
    return l;
}
