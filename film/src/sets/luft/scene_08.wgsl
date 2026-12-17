// Scene 08: steuerung. The control runs inside a skeleton fuselage: the
// stick tilts fore and aft (two crossed cables over pulleys to the
// elevator's horns: stick forward, elevator down) and side to side (a
// cable to a bellcrank in each wing, a pushrod to the aileron, one up and
// one down); the rudder bar turns the rudder. Pulleys turn with their
// cables. x forward, y up, z to the right; the tail at x = -5.

var<private> l08_sp: f32; // stick pitch: top forward
var<private> l08_sr: f32; // stick roll: top right
var<private> l08_ry: f32; // rudder bar: right foot forward

fn l08_cab(p: vec3f, a: vec3f, b: vec3f) -> f32 { return sd_capsule(p, a, b, 0.026); }

// the stick's lower arm and upper horn, through pitch and roll
fn l08_st(l: vec3f) -> vec3f {
    let a = vec3f(l.x, rot2(l08_sr) * l.yz);
    return vec3f(rot2(-l08_sp) * a.xy, a.z);
}

fn l08_pulley(p: vec3f, c: vec3f, rad: f32, a: f32) -> f32 {
    let q = p - c;
    let s = sector(rot2(a) * q.xy, 4.0);
    var d = max(length(q.xy) - rad, abs(q.z) - 0.03);
    d = max(d, -max(length(q.xy) - rad + 0.02, 0.02 - abs(q.z) + 0.01 * 0.0));
    d = max(d, -(length(s - vec2f(rad * 0.55, 0.0)) - rad * 0.2));
    return d;
}

fn map_08(p: vec3f) -> vec2f {
    var r = U2(p.y + 1.6, 2.0);
    let bound = sd_box(p - vec3f(-2.4, 0.0, 0.0), vec3f(3.6, 1.4, 4.7));
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    // the skeleton: formers round the fuselage, a floor, the wing's spar and ribs
    let fx = clamp(round((p.x + 0.0) / 0.9), -6.0, 1.0);
    let lx = p.x - fx * 0.9;
    let fr = mix(0.85, 0.4, clamp(-fx / 6.0, 0.0, 1.0));
    let former = max(length(vec2f(length(vec2f(p.y - 0.2, p.z)) - fr, lx)) - 0.025, p.z - 0.0 + 1e3 * 0.0);
    r = un(r, U2(max(former, -p.y - 0.5), 13.0));
    r = un(r, U2(sd_box(p - vec3f(0.3, -0.12, 0.0), vec3f(0.9, 0.02, 0.6)), 6.0));
    // wings: a spar, ribs, the fixed trailing part and the ailerons
    let az = abs(p.z);
    r = un(r, U2(sd_box(vec3f(p.x - 0.1, p.y + 0.55, az - 2.6), vec3f(0.06, 0.08, 1.9)), 13.0));
    let rz = az - 0.75 - 0.6 * clamp(round((az - 0.75) / 0.6), 0.0, 6.0);
    r = un(r, U2(sd_box(vec3f(p.x + 0.05, p.y + 0.55, rz), vec3f(0.6, 0.06, 0.01)), 13.0));
    let side = sign(p.z);
    let ail = select(l08_sr, -l08_sr, p.z > 0.0) * 0.7;
    let aq = rot2(ail) * vec2f(p.x + 0.65, p.y + 0.55);
    let aileron = sd_box(vec3f(aq.x + 0.25, aq.y, az - 3.4), vec3f(0.25, 0.035 * (1.0 - (aq.x + 0.25) * 0.0), 0.9));
    r = un(r, U2(aileron, 12.0));
    let horn = sd_box(vec3f(aq.x + 0.02, aq.y - 0.15, az - 2.7), vec3f(0.03, 0.15, 0.015));
    r = un(r, U2(horn, 0.0));
    // the aileron bellcrank in the wing, pivot on y; cable in, pushrod out
    let bc = ail * 1.2;
    let bp = vec3f(-0.2, -0.45, 2.3 * 1.0);
    let bq = vec3f(p.x, p.y, az) - bp;
    let bqr = vec3f(rot2(bc) * bq.xz, bq.y).xzy;
    let crank = min(sd_capsule(bqr, vec3f(0.0), vec3f(0.0, 0.0, -0.3), 0.03), sd_capsule(bqr, vec3f(0.0), vec3f(-0.3, 0.0, 0.0), 0.03));
    r = un(r, U2(min(crank, max(length(bq.xz) - 0.06, abs(bq.y) - 0.04)), 1.0));
    let e1 = bp + vec3f(rot2(-bc) * vec2f(0.0, -0.3), 0.0).xzy * vec3f(1.0, 0.0, 1.0);
    let e2 = bp + vec3f(rot2(-bc) * vec2f(-0.3, 0.0), 0.0).xzy * vec3f(1.0, 0.0, 1.0);
    let hornp = vec3f(vec2f(-0.65, -0.55) + rot2(-ail) * vec2f(-0.02, 0.28), 2.7);
    r = un(r, U2(sd_capsule(vec3f(p.x, p.y, az), e2, hornp, 0.026), 7.0));
    // the stick on its universal joint, its grip and button
    let sq0 = p - vec3f(0.4, -0.05, 0.0);
    let sq1 = vec3f(rot2(l08_sp) * sq0.xy, sq0.z);
    let sq = vec3f(sq1.x, rot2(-l08_sr) * vec2f(sq1.y, sq1.z));
    let stick = sd_capsule(sq, vec3f(0.0, -0.3, 0.0), vec3f(0.0, 0.85, 0.0), 0.03);
    let grip = sd_capsule(sq, vec3f(0.0, 0.8, 0.0), vec3f(0.0, 1.0, 0.0), 0.055);
    r = un(r, U2(stick, 0.0));
    r = un(r, U2(grip, 2.0));
    r = un(r, U2(length(sq - vec3f(0.05, 1.0, 0.0)) - 0.025, 3.0));
    r = un(r, U2(sd_capsule(sq, vec3f(0.0, 0.2, 0.0), vec3f(0.0, 0.2, 0.0) + vec3f(0.0, 0.0, 0.0), 0.06), 1.0));
    r = un(r, U2(sd_capsule(sq, vec3f(0.0, -0.3, -0.12), vec3f(0.0, -0.3, 0.12), 0.03), 1.0));
    // the stick's ends in world space
    let lo = vec3f(0.4, -0.05, 0.0) + l08_st(vec3f(0.0, -0.3, 0.0));
    let hi = vec3f(0.4, -0.05, 0.0) + l08_st(vec3f(0.0, 0.2, 0.0));
    let lo_l = vec3f(0.4, -0.05, 0.0) + l08_st(vec3f(0.0, -0.3, -0.12));
    let lo_r = vec3f(0.4, -0.05, 0.0) + l08_st(vec3f(0.0, -0.3, 0.12));
    // the elevator: tailplane, elevator on its hinge, horn up and down
    let el = -l08_sp * 0.9;
    let tp = vec3f(-5.0, 0.35, 0.0);
    r = un(r, U2(sd_box(vec3f(p.x - tp.x, p.y - tp.y, p.z), vec3f(0.35, 0.03, 1.5 - 0.15 * (p.x - tp.x))), 13.0));
    let eq = rot2(el) * (p.xy - vec2f(-5.4, 0.35));
    r = un(r, U2(sd_box(vec3f(eq.x + 0.3, eq.y, p.z), vec3f(0.3, 0.025, 1.4)), 12.0));
    r = un(r, U2(sd_box(vec3f(eq.x, eq.y, p.z - 0.12), vec3f(0.02, 0.3, 0.015)), 0.0));
    let hu = vec3f(vec2f(-5.4, 0.35) + rot2(-el) * vec2f(0.0, 0.3), 0.12);
    let hd = vec3f(vec2f(-5.4, 0.35) + rot2(-el) * vec2f(0.0, -0.3), 0.12);
    // the elevator cables: stick's horn to the elevator's lower horn, its lower arm to the upper, over pulleys
    let pa = vec3f(-2.6, -0.05, 0.12);
    let pb = vec3f(-2.6, 0.35, 0.12);
    var cab = l08_cab(p, vec3f(hi.x, hi.y, 0.12), pa - vec3f(0.0, 0.1, 0.0));
    cab = min(cab, l08_cab(p, pa - vec3f(0.0, 0.1, 0.0), hd));
    cab = min(cab, l08_cab(p, vec3f(lo.x, lo.y, 0.12), pb + vec3f(0.0, 0.1, 0.0)));
    cab = min(cab, l08_cab(p, pb + vec3f(0.0, 0.1, 0.0), hu));
    // the aileron cables: the stick's lower ends out to the bellcranks
    cab = min(cab, l08_cab(vec3f(p.x, p.y, az), vec3f(lo_r.x, lo_r.y, 0.12), vec3f(-0.2, -0.45, 1.0)));
    cab = min(cab, l08_cab(vec3f(p.x, p.y, az), vec3f(-0.2, -0.45, 1.0), vec3f(e1.x, -0.45, e1.z)));
    // the rudder: fin, rudder turning about y, the rudder bar and its cables
    let rd = l08_ry * 0.8;
    r = un(r, U2(sd_box(vec3f(p.x + 5.0, p.y - 0.85, p.z), vec3f(0.35 - 0.2 * (p.y - 0.85), 0.5, 0.03)), 13.0));
    let rq = rot2(rd) * vec2f(p.x + 5.4, p.z);
    r = un(r, U2(sd_box(vec3f(rq.x + 0.25, p.y - 0.8, rq.y), vec3f(0.25, 0.45, 0.025)), 12.0));
    r = un(r, U2(sd_box(vec3f(rq.x, p.y - 0.45, rq.y), vec3f(0.02, 0.015, 0.3)), 0.0));
    let rhl = vec3f(-5.4 + 0.3 * sin(rd), 0.45, -0.3 * cos(rd));
    let rhr = vec3f(-5.4 - 0.3 * sin(rd), 0.45, 0.3 * cos(rd));
    let bar = rot2(l08_ry) * vec2f(p.x - 1.0, p.z);
    r = un(r, U2(sd_box(vec3f(bar.x, p.y + 0.02, bar.y), vec3f(0.04, 0.03, 0.4)), 6.0));
    r = un(r, U2(sd_box(vec3f(bar.x, p.y - 0.1, abs(bar.y) - 0.35), vec3f(0.03, 0.12, 0.08)), 2.0));
    let pl = vec3f(1.0, -0.02, 0.0) + vec3f(rot2(-l08_ry) * vec2f(0.0, -0.4), 0.0).xzy * vec3f(1.0, 0.0, 1.0) + vec3f(0.0, 0.0, 0.0);
    let pr = vec3f(1.0, -0.02, 0.0) + vec3f(rot2(-l08_ry) * vec2f(0.0, 0.4), 0.0).xzy * vec3f(1.0, 0.0, 1.0);
    cab = min(cab, l08_cab(p, pl, vec3f(-1.5, 0.0, -0.3)));
    cab = min(cab, l08_cab(p, vec3f(-1.5, 0.0, -0.3), rhl));
    cab = min(cab, l08_cab(p, pr, vec3f(-1.5, 0.0, 0.3)));
    cab = min(cab, l08_cab(p, vec3f(-1.5, 0.0, 0.3), rhr));
    r = un(r, U2(cab, 4.0));
    // the pulleys, each turned by its cable's travel
    let travel = (hi.x - 0.4) / 0.1;
    var pul = l08_pulley(p, pa, 0.1, travel);
    pul = min(pul, l08_pulley(p, pb, 0.1, -travel));
    r = un(r, U2(pul, 1.0));
    return r;
}

fn look_08() -> Look {
    // the pilot's hand: pitch on the half bar, roll on the bar, rudder slower
    l08_sp = 0.32 * sin(B * PI * 0.5);
    l08_sr = 0.35 * sin(B * PI * 0.25 + 1.0);
    l08_ry = 0.3 * sin(B * PI * 0.125 + 2.0);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.6, 0.4, smoothstep(0.0, 1.0, k));
    let at = vec3f(-2.0, -0.1, 0.4);
    var l = look_default(at + vec3f(6.5 * sin(a) + 2.5, 3.6, 6.5 * cos(a)), at);
    l.fov = 0.95;
    l.key = normalize(vec3f(0.4, 0.9, 0.4));
    return l;
}
