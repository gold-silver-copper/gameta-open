// Scene 07: relais. One telephone-type relay, huge: the coil on its iron
// core, the L-shaped heel piece, the armature hinged at its front corner.
// On each beat the coil pulls the armature in; its arm lifts the stud, the
// lower spring rises and its contact meets the upper one with a spark;
// half a beat later the return spring pulls it back.

const R07_PIV: vec2<f32> = vec2<f32>(0.78, 0.62);
var<private> r07_th: f32;
var<private> r07_lift: f32;
var<private> r07_spark: f32;

fn r07_setup() {
    let f = fract(max(B, 0.0));
    let pull = smoothstep(0.0, 0.07, f) * (1.0 - smoothstep(0.5, 0.64, f));
    r07_th = 0.06 * (1.0 - pull);
    // the stud on the arm 0.8 behind the pivot
    r07_lift = 0.8 * (sin(0.06) - sin(r07_th));
    r07_spark = select(0.0, 1.0, f > 0.06 && f < 0.16);
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.62, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.3, 0.0), vec3<f32>(1.75, 0.95, 0.55));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    // the coil: copper windings between black flanges, on the iron core
    let cx = vec3<f32>(p.y, p.x + 0.22, p.z);
    var coil = sd_cyl(cx, 0.36, 0.8);
    coil += 0.004 * sin(p.x * 260.0) * smoothstep(0.02, 0.0, abs(coil));
    res = un(res, U2(coil, 5.0));
    let fl = sd_cyl(vec3<f32>(p.y, abs(p.x + 0.22) - 0.82, p.z), 0.44, 0.025) - 0.008;
    res = un(res, U2(fl, 2.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y, p.x + 0.2, p.z), 0.14, 0.945), 6.0));
    // the heel piece: up the back, along the top
    let hb = sd_rbox(p - vec3<f32>(-1.17, 0.07, 0.0), vec3<f32>(0.04, 0.48, 0.28), 0.01);
    let ht = sd_rbox(p - vec3<f32>(-0.23, 0.5, 0.0), vec3<f32>(0.98, 0.03, 0.28), 0.01);
    res = un(res, U2(min(hb, ht), 0.0));
    // the armature, turned about the pivot
    let a = rot2(-r07_th) * (p.xy - R07_PIV);
    let plate = sd_rbox(vec3<f32>(a.x, a.y + 0.5, p.z), vec3<f32>(0.03, 0.55, 0.3), 0.01);
    let arm = sd_rbox(vec3<f32>(a.x + 0.45, a.y, p.z), vec3<f32>(0.47, 0.025, 0.24), 0.01);
    res = un(res, U2(min(plate, arm), 11.0));
    // the hinge pin and the stud lifting the springs
    res = un(res, U2(sd_cyl(vec3<f32>(p.x - R07_PIV.x, p.z, p.y - R07_PIV.y), 0.035, 0.32), 7.0));
    let stud = sd_cyl(vec3<f32>(a.x + 0.8, a.y - 0.085, p.z), 0.03, 0.05);
    res = un(res, U2(stud, 2.0));
    // the springs: the lower one bent up by the stud, the upper fixed;
    // each carries a silver contact near its free end
    let bend = r07_lift * smoothstep(-1.0, -0.05, p.x);
    let s1 = sd_box(vec3<f32>(p.x + 0.3, p.y - 0.72 - bend, p.z), vec3<f32>(0.78, 0.007, 0.07));
    let s2 = sd_box(vec3<f32>(p.x + 0.3, p.y - 0.84, p.z), vec3<f32>(0.78, 0.007, 0.07));
    res = un(res, U2(min(s1, s2), 0.0));
    let c1 = length(vec3<f32>(p.x - 0.32, (p.y - 0.735 - r07_lift) * 1.6, p.z)) - 0.035;
    let c2 = length(vec3<f32>(p.x - 0.32, (p.y - 0.825) * 1.6, p.z)) - 0.035;
    res = un(res, U2(min(c1, c2), 7.0));
    if (r07_spark > 0.5) {
        res = un(res, U2(length(vec3<f32>(p.x - 0.32, p.y - 0.78, p.z)) - 0.028, 9.0));
    }
    // the spring stack's clamp: black insulators and screws
    res = un(res, U2(sd_rbox(p - vec3<f32>(-1.0, 0.75, 0.0), vec3<f32>(0.12, 0.17, 0.12), 0.015), 2.0));
    res = un(res, U2(sd_cyl(p - vec3<f32>(-1.0, 0.75, 0.0), 0.03, 0.2), 7.0));
    // terminals at the back: solder tags, tinned
    let tq = vec3<f32>(p.x + 1.28, p.y - 0.75, abs(p.z) - 0.0);
    res = un(res, U2(sd_box(tq, vec3<f32>(0.12, 0.005, 0.04)), 1.0));
    // the return spring: a helix from the armature's foot to a post
    let fx = R07_PIV.x + 0.03 + 1.05 * sin(r07_th);
    let x0 = fx + 0.0;
    let x1 = 1.45;
    let sq = vec3<f32>(p.x, p.y + 0.3, p.z);
    if (sq.x > x0 - 0.1 && sq.x < x1 + 0.1 && length(sq.yz) < 0.15) {
        let len = x1 - x0;
        let cell = len / 9.0;
        let u = clamp(sq.x - x0, 0.0, len);
        let lx = u - cell * (floor(u / cell) + 0.5);
        let ring = sd_torus(vec3<f32>(sq.y, lx * 2.2, sq.z), 0.055, 0.011);
        res = un(res, U2(max(ring, max(x0 - sq.x, sq.x - x1)) * 0.6, 7.0));
    }
    res = un(res, U2(sd_rbox(p - vec3<f32>(1.5, -0.3, 0.0), vec3<f32>(0.05, 0.3, 0.08), 0.01), 6.0));
    // the base plate
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, -0.58, 0.0), vec3<f32>(1.65, 0.04, 0.5), 0.02), 6.0));
    return res;
}

fn look_07() -> Look {
    r07_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = 0.75 - 0.6 * k;
    let d = mix(2.4, 3.3, k);
    var l = r00_look(vec3<f32>(d * sin(a) + 0.2, 1.1, d * cos(a)), vec3<f32>(0.15, 0.2, 0.0));
    l.fov = 0.9;
    l.key = normalize(vec3<f32>(0.3, 0.85, 0.6));
    return l;
}
