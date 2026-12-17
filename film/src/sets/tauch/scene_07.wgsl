// Scene 07: kreisel. A gyrocompass: the rotor spinning fast in its case,
// hung in two gimbals so the ship's roll does not reach it; it holds
// north while the ship turns. The follow-up motor's pinion drives the
// azimuth gear so the phantom ring and the compass card keep up with the
// gyro, the card turning against the lubber line on each change of course.

var<private> t07_hd: f32;    // the ship's heading change: the card turns by -hd
var<private> t07_roll: f32;
var<private> t07_spin: f32;

fn map_07(p: vec3f) -> vec2f {
    let bound = sd_cyl(p - vec3f(0.0, 0.0, 0.0), 1.8, 2.0);
    if (bound > 0.3) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    // the binnacle: a bowl and a base, open on the camera's side
    let bw = max(abs(length(p - vec3f(0.0, -0.2, 0.0)) - 1.55) - 0.04, p.y + 0.2 - 0.0);
    let bcut = max(bw, -max(p.z - 0.0, p.x));
    r = un(r, U2(max(bw, -max(-p.z, -p.x)), 1.0));
    r = un(r, U2(sd_cyl(p - vec3f(0.0, -1.85, 0.0), 0.9, 0.12) + 0.0 * bcut, 6.0));
    // the sensitive element, rotated with the card: it holds north
    let az = -t07_hd;
    let pa = vec3f(rot2(az) * p.xz, p.y).xzy;
    let q = vec3f(pa.x, pa.y, pa.z);
    // the phantom ring frame and the azimuth gear below
    r = un(r, U2(sd_gear(q - vec3f(0.0, -1.0, 0.0), 64.0, 1.15, 0.05, 0.0), 1.0));
    r = un(r, U2(sd_capsule(q, vec3f(1.05, -1.0, 0.0), vec3f(1.05, 0.9, 0.0), 0.04), 0.0));
    r = un(r, U2(sd_capsule(q, vec3f(-1.05, -1.0, 0.0), vec3f(-1.05, 0.9, 0.0), 0.04), 0.0));
    // the follow-up motor on the binnacle, its pinion meshing the gear
    let mq = p - vec3f(-0.75, -1.0, -0.75);
    let pin_a = mesh_angle(az, 64.0, 12.0, atan2(-0.75, -0.75));
    let pin = sd_gear(vec3f(rot2(0.0) * p.xz - vec2f(-0.802, -0.802), p.y + 1.0).xzy, 12.0, 0.22, 0.05, pin_a);
    r = un(r, U2(sd_gear(vec3f(p.x + 0.802, p.y + 1.0, p.z + 0.802), 12.0, 0.22, 0.05, pin_a), 7.0));
    r = un(r, U2(sd_cyl(p - vec3f(-0.802, -1.35, -0.802), 0.16, 0.25) + 0.0 * (pin + mq.x), 5.0));
    // the outer gimbal: a ring about the fore-and-aft axis (rolls)
    let g1 = vec3f(q.x, rot2(t07_roll) * q.yz);
    r = un(r, U2(max(abs(length(g1.xy) - 0.95) - 0.04, abs(g1.z) - 0.05), 0.0));
    r = un(r, U2(max(length(g1.xy) - 0.035, abs(abs(g1.z) - 0.0) - 0.05) + max(0.0, abs(g1.x) - 1.05), 7.0));
    // the inner gimbal: a ring about the athwartship axis
    let g2yx = rot2(-t07_roll * 0.6) * g1.yz;
    let g2 = vec3f(g1.x, g2yx);
    r = un(r, U2(max(abs(length(g2.yz) - 0.82) - 0.035, abs(g2.x) - 0.05), 11.0));
    // the rotor case: a sphere cut open, the rotor inside, axle north-south
    var case_ = abs(length(g2) - 0.62) - 0.025;
    case_ = max(case_, -max(-g2.x, -g2.y + 0.15));
    r = un(r, U2(case_, 7.0));
    r = un(r, U2(max(length(g2.xy) - 0.04, abs(g2.z) - 0.8), 7.0));
    let rq = vec3f(rot2(t07_spin) * g2.xy, g2.z);
    let rr = length(rq.xy);
    var rotor = max(abs(rr - 0.45) - 0.08, abs(rq.z) - 0.12);
    rotor = min(rotor, max(rr - 0.12, abs(rq.z) - 0.15));
    let s = sector(rq.xy, 5.0);
    rotor = min(rotor, max(sd_box(vec3f(s.x - 0.25, s.y, rq.z), vec3f(0.14, 0.04, 0.04)), rr - 0.4));
    r = un(r, U2(rotor, 0.0));
    // the compass card on top: white with ticks, north red
    let cq = q - vec3f(0.0, 1.2, 0.0);
    let card = sd_cyl(cq, 1.0, 0.02);
    r = un(r, U2(card, 4.0));
    let ts = sector(cq.xz, 72.0);
    let tick = sd_box(vec3f(ts.x - 0.92, cq.y - 0.025, ts.y), vec3f(0.06, 0.008, 0.005));
    let ts2 = sector(cq.xz, 8.0);
    let big = sd_box(vec3f(ts2.x - 0.8, cq.y - 0.025, ts2.y), vec3f(0.17, 0.01, 0.012));
    r = un(r, U2(min(tick, big), 2.0));
    let nq = vec3f(cq.x, cq.y - 0.03, cq.z - 0.55);
    let north = max(max(abs(nq.x) + nq.z * 0.4 - 0.1, abs(nq.z) - 0.25), abs(nq.y) - 0.012);
    r = un(r, U2(north, 3.0));
    r = un(r, U2(sd_cyl(cq - vec3f(0.0, 0.06, 0.0), 0.1, 0.05), 1.0));
    r = un(r, U2(sd_capsule(q, vec3f(0.0, 0.66, 0.0), vec3f(0.0, 1.2, 0.0), 0.03), 7.0));
    // the lubber line: fixed to the ship, at the bow (+z)
    r = un(r, U2(sd_box(p - vec3f(0.0, 1.3, 1.1), vec3f(0.015, 0.12, 0.08)), 3.0));
    r = un(r, U2(max(abs(length(p.xz) - 1.08) - 0.03, abs(p.y - 1.2) - 0.05), 1.0));
    return r;
}

fn look_07() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 32.0 / nb;
    // a change of course each bar
    let bar = floor(b / 4.0);
    let f = smoothstep(0.0, 3.0, b - bar * 4.0);
    let c0 = 0.6 * sin(bar * 2.3);
    let c1 = 0.6 * sin((bar + 1.0) * 2.3);
    t07_hd = mix(c0, c1, f);
    t07_roll = 0.18 * sin(B * PI / 4.0);
    t07_spin = T * 9.0;
    let a = 0.6 + 0.3 * sin(T * 0.2);
    var l = t00_look(vec3f(4.6 * cos(a), 2.6, 4.6 * sin(a)), vec3f(0.0, 0.1, 0.0));
    l.fov = 0.95;
    return l;
}
