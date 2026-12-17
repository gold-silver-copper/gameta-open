// Scene 11: finale. A whole aircraft on a turning plinth; its skin
// panels slide away one after another (the cowling, the fuselage sides,
// the wing tops) to show what is inside: the radial engine turning its
// propeller, the fuel tank, the pilot's seat and stick, the control
// cables running aft to the tail, spars and ribs, the gear folded in the
// wings. On the downbeat of the last bar everything stops.
// Nose at +x, y up, span z.

var<private> l11_tt: f32;   // the clock that stops
var<private> l11_cowl: f32; // cowling off 0..1
var<private> l11_side: f32; // fuselage panels off 0..1
var<private> l11_wing: f32; // wing tops off 0..1
var<private> l11_yaw: f32;

fn l11_rad(x: f32) -> f32 {
    return mix(0.12, 0.46, smoothstep(-4.2, -0.6, x)) * (1.0 - 0.25 * smoothstep(1.9, 2.5, x));
}

fn l11_wingy(q: vec3f, span: f32, c0: f32, c1: f32, x0: f32) -> f32 {
    let t = clamp(abs(q.z) / span, 0.0, 1.0);
    let c = mix(c0, c1, t);
    let u = (q.x - x0 + c * 0.6) / c;
    let th = 0.07 * c * (1.0 - t * 0.4) * sqrt(max(u, 0.0)) * (1.0 - u) * 2.2;
    return max(max(abs(q.y) - th - 0.005, max(-u, u - 1.0) * c), abs(q.z) - span);
}

const L11_WP: f32 = 3.4 / 3.0; // a wing panel's span

// a skin bay's ends along x: four on the fuselage, then the cowling
fn l11_bay(j: f32) -> vec2f {
    return select(vec2f(-4.2 + 1.3 * j, -2.9 + 1.3 * j), vec2f(1.0, 2.5), j > 3.5);
}

// the four quarter panels of bay j, each moved off along its own way:
// the top straight up, the sides out and up clear of the wings, the
// bottom down short of the plinth; one bay after another, front first
fn l11_panels(p: vec3f, j: f32) -> vec2f {
    let e = l11_bay(j);
    let m = 3.0 - j;
    let o = select(smoothstep(m * 0.22, m * 0.22 + 0.34, l11_side), l11_cowl, j > 3.5);
    var res = U2(1e5, 13.0);
    for (var i = 0; i < 4; i++) {
        let c = vec2f(cos(f32(i) * PI * 0.5), sin(f32(i) * PI * 0.5));
        let way = array<vec2f, 4>(vec2f(0.8, 0.0), vec2f(0.6, 0.9), vec2f(0.45, 0.0), vec2f(0.6, 0.9))[i];
        // way: (y, z) as out along the quarter's middle, then up for the sides
        let mv = select(c * way.x, vec2f(way.y, c.y * way.x), i % 2 == 1);
        let sq = vec3f(p.x, p.yz - mv * o);
        let srr = length(sq.yz);
        let qa = atan2(c.x * sq.z - c.y * sq.y, c.x * sq.y + c.y * sq.z);
        var d = abs(srr - l11_rad(sq.x)) - 0.015;
        d = max(d, (abs(qa) - PI * 0.25 + 0.03) * min(srr, 0.5));
        d = max(d, abs(sq.x - 0.5 * (e.x + e.y)) - 0.5 * (e.y - e.x) + 0.012);
        if (i == 0) {
            // the cockpit opening, in the top panels it falls in
            d = max(d, -max(length(sq.yz - vec2f(0.45, 0.0)) - 0.28, abs(sq.x + 0.2) - 0.5));
        }
        res = un(res, U2(d, select(13.0, 0.0, j > 3.5)));
    }
    return res;
}

fn map_11(p0: vec3f) -> vec2f {
    // the plinth, turning
    var r = U2(p0.y + 1.6, 2.0);
    let pl = sd_cyl(p0 - vec3f(0.0, -1.35, 0.0), 3.0, 0.25);
    r = un(r, U2(pl, 6.0));
    r = un(r, U2(sd_cyl(p0 - vec3f(0.0, -1.08, 0.0), 2.9, 0.02), 7.0));
    let p = vec3f(rot2(l11_yaw) * p0.xz, p0.y).xzy;
    let bound = sd_box(p - vec3f(-0.8, 0.25, 0.0), vec3f(3.6, 1.3, 4.4));
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    let x = p.x;
    let rr = length(p.yz);
    let rx = l11_rad(x);
    // the fuselage skin: five bays along it (four on the fuselage, the
    // cowling ahead), each in four quarter panels, each panel lifting off
    // on its own; the two nearest bays are looked at, all four quarters
    let ang = atan2(p.z, p.y);
    let jx = clamp(floor((x + 4.2) / 1.3), 0.0, 4.0);
    let jn = clamp(jx + select(-1.0, 1.0, x > l11_bay(jx).x + 0.5 * (l11_bay(jx).y - l11_bay(jx).x)), 0.0, 4.0);
    for (var b = 0; b < 2; b++) {
        let j = select(jn, jx, b == 0);
        r = un(r, l11_panels(p, j));
    }
    // the frame: formers and longerons
    let fx = x - 0.6 * clamp(round(x / 0.6), -7.0, 1.0);
    let former = max(max(abs(rr - rx + 0.04) - 0.025, abs(fx) - 0.02), x - 1.0);
    let lon = length(vec2f(rr - rx + 0.04, abs(ang) * rx - 0.62)) - 0.02;
    r = un(r, U2(min(former, max(lon, max(-4.0 - x, x - 1.0))), 6.0));
    // the canopy
    let can = length((p - vec3f(-0.2, 0.42, 0.0)) * vec3f(0.45, 1.0, 1.0)) - 0.24;
    r = un(r, U2(max(can, 0.4 - p.y), 7.0));
    // the engine: a seven-cylinder radial, the propeller ahead of it
    let ex = x - 1.6;
    let eyz = rot2(l11_tt * 6.0) * p.yz;
    let es = sector(p.yz, 7.0);
    var cyl = max(length(vec2f(ex, es.y)) - 0.1 - select(0.0, 0.025, fract(es.x * 20.0) < 0.5), abs(es.x - 0.32) - 0.14);
    cyl = min(cyl, max(rr - 0.2, abs(ex) - 0.14));
    r = un(r, U2(cyl, 6.0));
    let pb = sector(rot2(l11_tt * 30.0) * p.yz, 3.0);
    let blade = max(sd_box(vec3f(x - 2.55, pb.y, pb.x - 0.7), vec3f(0.03 + 0.04 * (1.0 - pb.x), 0.07, 0.62)), 0.0);
    r = un(r, U2(blade, 2.0));
    let spin = length((p - vec3f(2.5, 0.0, 0.0)) * vec3f(0.6, 1.0, 1.0)) - 0.16;
    r = un(r, U2(spin, 3.0));
    // behind the firewall: the fuel tank, the seat, the stick
    r = un(r, U2(sd_rbox(p - vec3f(0.65, 0.02, 0.0), vec3f(0.3, 0.26, 0.28), 0.12), 5.0));
    r = un(r, U2(sd_cyl((p - vec3f(1.05, 0.0, 0.0)).yxz, rx - 0.02, 0.02), 6.0));
    let seat = min(sd_box(p - vec3f(-0.35, -0.12, 0.0), vec3f(0.18, 0.03, 0.18)), sd_box(p - vec3f(-0.52, 0.08, 0.0), vec3f(0.03, 0.22, 0.18)));
    r = un(r, U2(seat, 2.0));
    let sa = 0.25 * sin(l11_tt * PI * 125.0 / 120.0);
    let st = sd_capsule(p, vec3f(-0.05, -0.2, 0.0), vec3f(-0.05 + 0.3 * sin(sa), -0.2 + 0.3 * cos(sa), 0.0), 0.02);
    r = un(r, U2(st, 2.0));
    // the control cables to the tail and the elevator they move
    let cz = abs(p.z) - 0.08;
    let cab = length(vec2f(p.y + 0.25 + 0.04 * sin(sa), cz)) - 0.012;
    r = un(r, U2(max(cab, max(-3.9 - x, x + 0.05)), 7.0));
    // the tail: fin, rudder, tailplane, elevator
    let tq = p - vec3f(-3.9, 0.05, 0.0);
    r = un(r, U2(l11_wingy(vec3f(tq.x, tq.z, tq.y - 0.0), 0.7, 0.7, 0.4, 0.0) + max(-tq.y, 0.0), 13.0));
    let tp = l11_wingy(tq, 1.3, 0.65, 0.4, 0.0);
    r = un(r, U2(tp, 13.0));
    let eq = rot2(-sa * 1.2) * (tq.xy - vec2f(-0.4, 0.0));
    r = un(r, U2(sd_box(vec3f(eq.x + 0.13, eq.y, tq.z), vec3f(0.13, 0.02, 1.15)), 12.0));
    // the wings: lower skin, the spar, ribs, the upper skin lifting off in panels
    let wq = p - vec3f(0.1, -0.25, 0.0);
    let wing = l11_wingy(wq, 3.8, 1.5, 0.75, 0.0);
    let lower = max(wing, wq.y - 0.0);
    // the upper skin in three even panels a side, root first
    let wj = clamp(floor((abs(wq.z) - 0.4) / L11_WP), 0.0, 2.0);
    let wn = clamp(wj + select(-1.0, 1.0, abs(wq.z) - 0.4 > (wj + 0.5) * L11_WP), 0.0, 2.0);
    for (var b = 0; b < 2; b++) {
        let j = select(wn, wj, b == 0);
        let upq = wq - vec3f(0.0, 0.6 * smoothstep(j * 0.25, j * 0.25 + 0.4, l11_wing), 0.0);
        let upper = max(max(l11_wingy(upq, 3.8, 1.5, 0.75, 0.0), -upq.y), abs(abs(wq.z) - 0.4 - (j + 0.5) * L11_WP) - 0.5 * L11_WP + 0.012);
        r = un(r, U2(upper, 13.0));
    }
    r = un(r, U2(max(lower, -(abs(wq.z) - 0.4)), 13.0));
    let inside = max(wing, -(abs(wq.z) - 0.4));
    let spar = max(max(inside, abs(wq.x + 0.2) - 0.04), wq.y - 0.15);
    let rz = abs(wq.z) - 0.5 * round(abs(wq.z) / 0.5);
    let rib = max(inside, abs(rz) - 0.012);
    r = un(r, U2(min(spar, rib), 0.0));
    // the gear folded inward in each wing: a wheel lying flat
    let gw = vec3f(wq.x - 0.1, wq.y - 0.02, abs(wq.z) - 1.15);
    r = un(r, U2(length(vec2f(length(gw.xz) - 0.22, gw.y * 1.3)) - 0.07, 2.0));
    r = un(r, U2(sd_capsule(gw, vec3f(0.0), vec3f(0.0, 0.0, 0.65), 0.04), 7.0));
    // ailerons
    let ail = select(-sa, sa, p.z > 0.0) * 0.8;
    let aq = rot2(ail) * (wq.xy - vec2f(-0.62, 0.0));
    r = un(r, U2(max(sd_box(vec3f(aq.x + 0.15, aq.y, abs(wq.z) - 3.0), vec3f(0.15, 0.025, 0.7)), 0.0), 12.0));
    return r;
}

fn look_11() -> Look {
    let bar = 60.0 / 125.0 * 4.0;
    let stop = (round(LEN / bar) - 1.0) * bar;
    l11_tt = min(T, stop);
    l11_yaw = l11_tt * 0.3 + 0.5;
    l11_cowl = smoothstep(1.0 * bar, 2.0 * bar, T);
    l11_side = smoothstep(3.0 * bar, 4.0 * bar, T);
    l11_wing = smoothstep(5.0 * bar, 6.0 * bar, T);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let d = mix(7.5, 9.0, smoothstep(0.0, 1.0, k));
    let a = 0.6;
    var l = look_default(vec3f(d * sin(a), 2.8 + 1.2 * k, d * cos(a)), vec3f(-0.4, -0.3, 0.0));
    l.fov = 0.95;
    l.key = normalize(vec3f(0.5, 0.85, 0.4));
    return l;
}
