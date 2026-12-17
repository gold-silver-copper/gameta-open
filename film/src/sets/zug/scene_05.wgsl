// Scene 05: kupplung. Two automatic centre-buffer couplers meet: each head
// has a guide cone and a funnel, so they centre each other; the tops are
// cut away to show the lock inside, a turning hook plate whose coupling
// link reaches into the other head. As the faces close, the plates are
// pushed round against their springs, then snap back on the beat and
// latch, each link held in the other's plate.

var<private> z05_gap: f32;
var<private> z05_rot: f32;

fn z05_setup() {
    // contact on beat 10, latched on beat 10.5
    z05_gap = max(2.6 * (1.0 - B / 10.0), 0.0) - 0.03 * sin(clamp(B - 10.0, 0.0, 3.0) * 6.0) * exp(-max(B - 10.0, 0.0) * 2.0);
    let push = smoothstep(9.2, 10.0, B) * (1.0 - smoothstep(10.35, 10.5, B));
    let settle = smoothstep(10.35, 10.6, B);
    z05_rot = -0.75 * push + settle * 0.35 * (1.0 + 0.3 * exp(-(B - 10.5) * 3.0) * sin((B - 10.5) * 12.0));
}

// One coupler, its front face at x = 0 facing +x, the carriage behind.
fn z05_head(p: vec3<f32>, rot: f32) -> vec2<f32> {
    let q = p - vec3<f32>(0.0, 1.0, 0.0);
    // the head: a block cut open on top
    var head = sd_rbox(q - vec3<f32>(-0.45, 0.0, 0.0), vec3<f32>(0.45, 0.32, 0.42), 0.04);
    let hollow = sd_box(q - vec3<f32>(-0.42, 0.1, 0.0), vec3<f32>(0.36, 0.3, 0.36));
    // the funnel on the -z side
    let fq = q - vec3<f32>(0.0, 0.0, -0.2);
    let funnel = length(fq.yz) - (0.17 + 0.4 * max(fq.x + 0.05, 0.0)) ;
    head = max(head, -max(funnel, -fq.x - 0.4));
    head = max(max(head, -hollow), q.y - 0.12);
    var res = U2(head, 3.0);
    res = un(res, U2(max(sd_rbox(q - vec3<f32>(-0.45, 0.0, 0.0), vec3<f32>(0.45, 0.32, 0.42), 0.04), max(abs(q.y - 0.11) - 0.01, -hollow)), 2.0));
    // the cone on the +z side, sticking out
    let cq = q - vec3<f32>(0.0, 0.0, 0.2);
    let cone = max(length(cq.yz) - 0.15 * clamp(1.0 - cq.x / 0.42, 0.15, 1.0), max(-cq.x, cq.x - 0.4));
    res = un(res, U2(cone, 7.0));
    // the hook plate: a disc turning on a vertical pin, its link reaching out
    let dq = q - vec3<f32>(-0.3, 0.0, -0.08);
    let dxz = rot2(rot) * dq.xz;
    var plate = max(length(dxz) - 0.2, abs(dq.y) - 0.04);
    plate = max(plate, -(length(dxz - vec2<f32>(0.14, -0.14)) - 0.07));
    res = un(res, U2(plate, 1.0));
    res = un(res, U2(sd_cyl(dq, 0.035, 0.2), 7.0));
    // the coupling link: from the plate through the face into the other head
    let lp = vec3<f32>(dxz.x, dq.y, dxz.y);
    let link = sd_capsule(lp, vec3<f32>(0.12, 0.0, 0.1), vec3<f32>(0.62, 0.0, 0.16), 0.03);
    res = un(res, U2(link, 7.0));
    // the plate's spring
    let sp = sd_capsule(q, vec3<f32>(-0.7, 0.0, 0.25), vec3<f32>(-0.3 + 0.15 * cos(rot + 1.2), 0.0, -0.08 + 0.15 * sin(-rot - 1.2)), 0.025);
    res = un(res, U2(sp, 11.0));
    // the shank to the carriage, the draft gear's rubber springs, the wall
    res = un(res, U2(sd_box(q - vec3<f32>(-1.5, -0.05, 0.0), vec3<f32>(0.6, 0.11, 0.11)), 0.0));
    let rub = sd_box(vec3<f32>((fract((q.x + 2.25) / 0.16) - 0.5) * 0.16, q.y + 0.05, q.z), vec3<f32>(0.05, 0.2, 0.2));
    res = un(res, U2(max(rub, abs(q.x + 2.25) - 0.25), 2.0));
    res = un(res, U2(sd_box(q - vec3<f32>(-2.6, 0.2, 0.0), vec3<f32>(0.1, 0.9, 1.4)), 2.0));
    let gw = max(sd_box(q - vec3<f32>(-2.4, 0.75, 0.0), vec3<f32>(0.12, 0.35, 0.5)), -sd_box(q - vec3<f32>(-2.4, 0.75, 0.0), vec3<f32>(0.2, 0.27, 0.42)));
    res = un(res, U2(gw, 6.0));
    res = un(res, U2(sd_box(vec3<f32>(q.x + 2.48, q.y + 0.55, abs(q.z) - 0.9), vec3<f32>(0.03, 0.2, 0.03)), 1.0));
    // electric contact box under the head and the air pipe port
    res = un(res, U2(sd_box(q - vec3<f32>(-0.15, -0.45, 0.0), vec3<f32>(0.15, 0.1, 0.3)), 2.0));
    res = un(res, U2(sd_cyl(vec3<f32>(q.y + 0.18, q.x + 0.05, q.z - 0.0), 0.05, 0.06), 5.0));
    return res;
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.02, 6.0);
    res = un(res, U2(sd_box(vec3<f32>(p.x, p.y, abs(p.z) - 0.75), vec3<f32>(20.0, 0.05, 0.04)), 7.0));
    let bound = sd_box(p - vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(6.5, 1.5, 1.6));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    z05_setup();
    let g = z05_gap * 0.5;
    // left head faces +x; right head is the same turned half round y
    res = un(res, z05_head(p + vec3<f32>(g, 0.0, 0.0), z05_rot));
    let pr = vec3<f32>(-(p.x - g), p.y, -p.z);
    res = un(res, z05_head(pr, z05_rot));
    return res;
}

fn look_05() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(1.0, 0.55, smoothstep(0.0, 1.0, k));
    var l = look_default(vec3<f32>(3.2 * sin(a * 0.4), mix(3.6, 2.6, k), 3.4 * cos(a * 0.3) + 0.4), vec3<f32>(0.0, 0.95, 0.0));
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.3, 0.9, 0.4));
    return l;
}
