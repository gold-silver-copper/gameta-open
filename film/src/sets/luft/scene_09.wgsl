// Scene 09: kreisel. The artificial horizon cut open: an air-driven
// rotor spinning on a vertical axis in its inner gimbal (pitch pivots),
// carried by the outer gimbal (roll pivots, front and back of the case).
// The rotor's rigidity holds the horizon bar level while the case and
// its little aircraft bank around it, rocking on the beat; air jets keep
// the rotor going. Case axis z (the dial faces +z).

var<private> l09_bank: f32;
var<private> l09_spin: f32;

fn map_09(p: vec3f) -> vec2f {
    var r = U2(p.y + 2.2, 2.0);
    let bound = max(length(p.xy) - 1.55, abs(p.z + 0.5) - 1.0);
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    // the case, in its own (banking) frame, cut open on its right half
    let cq = vec3f(rot2(-l09_bank) * p.xy, p.z);
    var cs = max(abs(length(cq.xy) - 1.25) - 0.05, abs(cq.z + 0.55) - 0.75);
    cs = min(cs, max(length(cq.xy) - 1.25, abs(cq.z + 1.3) - 0.04));
    let bez = length(vec2f(length(cq.xy) - 1.3, cq.z - 0.22)) - 0.08;
    let cut = min(cq.x - 0.1, -cq.z - 0.05);
    let cmat = select(2.0, 3.0, cut > cs - 0.004);
    r = un(r, U2(max(cs, cut), cmat));
    r = un(r, U2(bez, 2.0));
    // the bank scale on the bezel: white ticks every ten, long at thirty
    let ang = atan2(cq.x, cq.y);
    let tk = round(ang / 0.1745);
    let tl = select(0.05, 0.12, abs(tk) % 3.0 == 0.0);
    let tick = max(max(abs(ang - tk * 0.1745) * length(cq.xy) - 0.012, abs(length(cq.xy) - 1.16 + tl * 0.5) - tl * 0.5), abs(cq.z - 0.2) - 0.02);
    r = un(r, U2(max(tick, max(abs(tk) - 6.0, -cq.y)), 4.0));
    // the little aircraft on the case, fixed to it
    let ac = min(sd_capsule(cq, vec3f(-0.55, -0.05, 0.3), vec3f(-0.12, -0.05, 0.3), 0.03), sd_capsule(cq, vec3f(0.12, -0.05, 0.3), vec3f(0.55, -0.05, 0.3), 0.03));
    let dot0 = length(cq - vec3f(0.0, -0.05, 0.3)) - 0.06;
    r = un(r, U2(min(ac, dot0), 12.0));
    r = un(r, U2(sd_capsule(cq, vec3f(0.0, -0.05, 0.3), vec3f(0.0, -1.2, 0.3), 0.025), 12.0));
    // the outer gimbal: a ring in the xy plane, pivots front and back on the case axis
    let og = max(abs(length(p.xy) - 0.95) - 0.035, abs(p.z + 0.5) - 0.05);
    let opiv = max(length(p.xy) - 0.05, abs(p.z + 0.5) - 0.82);
    r = un(r, U2(min(og, opiv), 1.0));
    // the inner gimbal: the rotor housing on pivots across x, a cut ring
    let ig = max(abs(length(vec2f(p.x, p.y)) - 0.6) - 0.03, abs(p.z + 0.5) - 0.32);
    let ipiv = max(length(vec2f(p.y, p.z + 0.5)) - 0.04, abs(p.x) - 0.95);
    r = un(r, U2(min(max(ig, -(abs(p.y) - 0.2)), ipiv), 7.0));
    // the rotor: a heavy drum spinning on y, buckets round its rim
    let rq = p - vec3f(0.0, 0.0, -0.5);
    let rs = sector(rot2(l09_spin) * rq.xz, 24.0);
    var rot = sd_cyl(rq, 0.48, 0.16);
    rot = max(rot, -(length(rs - vec2f(0.5, 0.0)) - 0.035));
    r = un(r, U2(rot, 0.0));
    r = un(r, U2(max(length(rq.xz) - 0.04, abs(rq.y) - 0.58), 7.0));
    // the air jet driving it: blue from a nozzle at the case wall
    let jet = sd_capsule(p, vec3f(-0.9, 0.0, -0.1), vec3f(-0.5, 0.0, -0.1), 0.03 + 0.02 * fract(-T * 6.0 + p.x * 4.0));
    r = un(r, U2(jet, 9.0));
    // the horizon bar on its arm from the gimbal: level, always
    let hb = sd_rbox(p - vec3f(0.0, 0.0, 0.12), vec3f(0.95, 0.02, 0.02), 0.01);
    let arm = sd_capsule(p, vec3f(0.62, 0.0, -0.5), vec3f(0.85, 0.0, 0.12), 0.025);
    r = un(r, U2(min(hb, arm), 4.0));
    // the sky and ground card behind the gyro, carried level with it
    let card = max(abs(p.z + 1.15) - 0.015, length(p.xy) - 1.2);
    r = un(r, U2(card, select(6.0, 11.0, p.y > 0.0)));
    return r;
}

fn look_09() -> Look {
    l09_spin = T * 14.0;
    // the aircraft rolls on the beat: a step every two beats, swinging over the bars
    let st = floor(B * 0.5) + smoothstep(0.0, 0.5, fract(B * 0.5));
    l09_bank = 0.55 * sin(st * PI * 0.25) + 0.08 * sin(T * 1.3);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(0.8, 0.25, smoothstep(0.0, 1.0, k));
    let d = mix(4.6, 3.4, k);
    var l = look_default(vec3f(d * sin(a), 0.9, d * cos(a)), vec3f(0.0, 0.0, -0.4));
    l.fov = 0.95;
    l.key = normalize(vec3f(0.5, 0.8, 0.7));
    return l;
}
