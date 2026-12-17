// Scene 04: antrieb. Diesel-electric drive on one shaft: a six-cylinder
// diesel, cut open (pistons, rods and crank turning), the clutch, the
// motor-generator and the shaft aft. On the surface the diesel turns all
// of it and the motor charges the battery; then the clutch lets go, the
// diesel runs down and stops, and the battery drives the motor: blue on
// the cables.

var<private> t04_ad: f32;   // the crank's angle
var<private> t04_as: f32;   // the shaft's
var<private> t04_cl: f32;   // the clutch: 0 in, 1 out
var<private> t04_el: f32;   // the battery feeding the motor

const T04_Y: f32 = 0.0;

fn t04_cut(d: vec2f, p: vec3f) -> vec2f {
    return U2(max(d.x, p.x), select(d.y, 3.0, p.x > d.x - 0.004));
}

fn map_04(p: vec3f) -> vec2f {
    let bound = sd_box(p - vec3f(-0.6, 0.2, -0.6), vec3f(1.6, 1.3, 4.3));
    if (bound > 0.3) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    // the bedplate
    r = un(r, U2(sd_box(p - vec3f(0.0, -0.75, -0.6), vec3f(0.7, 0.08, 4.0)), 6.0));
    // the diesel block, its bores, cut at x = 0
    let dz = p.z + 2.75;
    let iz = clamp(round((dz + 1.25) / 0.5), 0.0, 5.0);
    let cz = dz - (iz * 0.5 - 1.25);
    var blk = sd_rbox(vec3f(p.x, p.y - 0.25, dz), vec3f(0.42, 0.75, 1.5), 0.05);
    blk = max(blk, -max(length(vec2f(p.x, cz)) - 0.17, abs(p.y - 0.62) - 0.42));
    blk = max(blk, -sd_box(vec3f(p.x, p.y, dz), vec3f(0.32, 0.3, 1.45)));
    r = un(r, t04_cut(U2(blk, 6.0), p));
    // the rocker covers on top
    r = un(r, t04_cut(U2(sd_rbox(vec3f(p.x, p.y - 1.07, cz), vec3f(0.3, 0.07, 0.2), 0.04), 6.0), p));
    // crank, rods, pistons: phases of a six in pairs
    let ph = array<f32, 6>(0.0, 4.18879, 2.0944, 2.0944, 4.18879, 0.0);
    let a = t04_ad + ph[u32(iz)];
    let pin = vec3f(0.12 * sin(a), 0.12 * cos(a), 0.0);
    let py = 0.12 * cos(a) + sqrt(0.45 * 0.45 - pow(0.12 * sin(a), 2.0));
    let q = vec3f(p.x, p.y, cz);
    let piston = sd_cyl(q - vec3f(0.0, py + 0.12, 0.0), 0.16, 0.11);
    r = un(r, U2(piston, 7.0));
    let rod = sd_capsule(q, pin, vec3f(0.0, py + 0.08, 0.0), 0.035);
    let web = sd_box(vec3f(rot2(-a) * q.xy - vec2f(0.0, 0.05), q.z - sign(q.z) * 0.07), vec3f(0.1, 0.12, 0.03));
    let jour = max(length(p.xy) - 0.05, abs(dz) - 1.5);
    let pinr = max(length(q.xy - pin.xy) - 0.04, abs(q.z) - 0.08);
    r = un(r, U2(min(min(rod, pinr), min(web, jour)), 0.0));
    // combustion: a flash over the piston at the top of its stroke
    let fire = smoothstep(0.85, 1.0, cos(a)) * (1.0 - t04_cl);
    if (fire > 0.01) {
        r = un(r, U2(sd_cyl(q - vec3f(0.0, 0.96, 0.0), 0.15 * fire, 0.06 * fire), 8.0));
    }
    // the shaft through to the stern
    let sq = rot2(t04_as) * p.xy;
    r = un(r, U2(max(length(p.xy) - 0.07, abs(p.z - 1.2) - 2.9), 7.0));
    // flanges with their bolts: they show the shaft turning
    let fz = p.z - 2.7;
    let fl = max(length(p.xy) - 0.2, abs(fz) - 0.04);
    let bs = sector(sq, 6.0);
    let bolt = length(vec3f(bs.x - 0.15, bs.y, fz)) - 0.03;
    r = un(r, U2(min(fl, bolt), 1.0));
    // the clutch: driving plate on the crank, driven plate slides away
    let c1 = max(length(p.xy) - 0.32, abs(p.z + 1.1) - 0.05);
    let cdz = p.z + 0.98 - t04_cl * 0.22;
    var c2 = max(length(p.xy) - 0.3, abs(cdz) - 0.05);
    let lug = sector(sq, 8.0);
    c2 = min(c2, length(vec3f(lug.x - 0.24, lug.y, cdz - 0.07)) - 0.03);
    r = un(r, U2(c1, 6.0));
    r = un(r, U2(c2, 1.0));
    // the motor-generator: stator cut open, copper windings, the rotor
    let mz = p.z - 0.65;
    var st = max(abs(length(p.xy) - 0.55) - 0.1, abs(mz) - 0.75);
    r = un(r, t04_cut(U2(st, 6.0), p));
    let ws = sector(p.xy, 18.0);
    let wnd = max(sd_box(vec3f(ws.x - 0.4, ws.y, mz), vec3f(0.045, 0.03, 0.8)), p.x - 0.0);
    r = un(r, U2(wnd, 5.0));
    let rs = sector(sq, 12.0);
    var rot = max(length(p.xy) - 0.32, abs(mz) - 0.7);
    rot = max(rot, -max(sd_box(vec3f(rs.x - 0.32, rs.y, 0.0), vec3f(0.05, 0.025, 1.0)), abs(mz) - 0.6));
    r = un(r, U2(rot, 0.0));
    r = un(r, U2(sd_box(p - vec3f(0.0, -0.62, 0.65), vec3f(0.5, 0.06, 0.6)), 6.0));
    // the terminal box on top and the battery behind, the cables between
    r = un(r, U2(sd_rbox(p - vec3f(-0.2, 0.75, 0.65), vec3f(0.15, 0.1, 0.2), 0.03), 2.0));
    let cq = vec3f(p.x + 1.6, p.y + 0.35, p.z - 0.8 * clamp(round(p.z / 0.8), -3.0, 2.0));
    r = un(r, U2(sd_rbox(cq, vec3f(0.28, 0.4, 0.33), 0.03), 2.0));
    r = un(r, U2(length(vec3f(abs(cq.x) - 0.12, cq.y - 0.44, cq.z)) - 0.05, 1.0));
    let cm = select(5.0, 9.0, t04_el > 0.5);
    let cy = vec2f(p.y - 0.8, p.z - 0.65 - 0.08 * sign(p.z - 0.65));
    let cab1 = max(length(vec2f(p.x + 0.85, abs(p.z - 0.65) - 0.1) - vec2f(0.0, 0.0)), 0.0);
    let ca = sd_capsule(vec3f(p.x, p.y, abs(p.z - 0.65)), vec3f(-0.25, 0.8, 0.1), vec3f(-0.95, 0.8, 0.1), 0.03);
    let cb = sd_capsule(vec3f(p.x, p.y, abs(p.z - 0.65)), vec3f(-0.95, 0.8, 0.1), vec3f(-1.48, 0.1, 0.1), 0.03);
    let bus = sd_capsule(p, vec3f(-1.48, 0.1, -2.4), vec3f(-1.48, 0.1, 1.7), 0.03);
    r = un(r, U2(min(min(ca, cb), bus) + 0.0 * (cab1 + cy.x), cm));
    return r;
}

fn look_04() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 32.0 / nb;
    let w = PI * 1.5;
    t04_cl = smoothstep(14.0, 15.0, b);
    t04_el = step(15.5, b);
    // the shaft keeps its speed; the diesel, let go, runs down and stops
    t04_as = w * b;
    t04_ad = w * min(b, 14.5) + w * 1.6 * (1.0 - exp(-max(b - 14.5, 0.0) / 1.6));
    let a = 0.55 + 0.4 * smoothstep(0.0, 32.0, b);
    let at = vec3f(-0.2, 0.2, mix(-1.8, 0.2, smoothstep(0.0, 24.0, b)));
    var l = t00_look(at + vec3f(4.8 * cos(a), 1.7, 4.8 * sin(a)), at);
    l.fov = 1.0;
    return l;
}
