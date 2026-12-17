// Scene 03: stromabnehmer. A single-arm pantograph on a carriage roof
// rises on its insulators to the contact wire; the knee is solved from the
// two arm lengths. The catenary runs past overhead, the contact wire
// zig-zagging from mast to mast so the carbon strip wears evenly; where it
// touches, blue sparks, hardest on the beat.

var<private> z03_h: f32;
var<private> z03_knee: vec2<f32>;

const Z03_WIRE: f32 = 3.4;
const Z03_SPAN: f32 = 12.0;

fn z03_run() -> f32 { return T * 9.0; }
// the stagger: the wire's z at track position x
fn z03_zig(x: f32) -> f32 {
    let f = fract(x / (2.0 * Z03_SPAN));
    return (abs(f - 0.5) * 4.0 - 1.0) * 0.35;
}

fn z03_setup() {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    z03_h = mix(0.75, Z03_WIRE - 0.12, smoothstep(0.06, 0.3, k));
    // knee: circles round the base pivot (1.9) and the head (2.1)
    let pb = vec2<f32>(-1.2, 0.5);
    let hd = vec2<f32>(0.0, z03_h);
    let d = hd - pb;
    let l = length(d);
    let a = (1.9 * 1.9 - 2.1 * 2.1 + l * l) / (2.0 * l);
    let hh = sqrt(max(1.9 * 1.9 - a * a, 0.0));
    let m = pb + d * (a / l);
    z03_knee = m - vec2<f32>(d.y, -d.x) / l * hh;
}

fn z03_bar(p: vec3<f32>, a: vec2<f32>, b: vec2<f32>, z: f32, r: f32) -> f32 {
    return sd_capsule(vec3<f32>(p.xy, abs(p.z) - z), vec3<f32>(a, 0.0), vec3<f32>(b, 0.0), r);
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    let run = z03_run();
    // the carriage roof
    var res = U2(sd_rbox(p - vec3<f32>(0.0, -0.6, 0.0), vec3<f32>(9.0, 0.6, 1.45), 0.3), 13.0);
    // the catenary: contact wire, messenger, droppers, masts
    let xw = p.x + run;
    let wz = z03_zig(xw);
    let wire = length(vec2<f32>(p.y - Z03_WIRE, p.z - wz)) - 0.02;
    let mz = z03_zig(xw) * 0.6;
    let mes = length(vec2<f32>(p.y - 4.6, p.z - mz)) - 0.02;
    let dx = (fract(xw / 1.5) - 0.5) * 1.5;
    let drop = max(length(vec2<f32>(dx, p.z - mix(wz, mz, 0.5))) - 0.01, abs(p.y - 4.0) - 0.6);
    res = un(res, U2(min(min(wire, mes), drop), 5.0));
    let mx = (fract(xw / Z03_SPAN) - 0.5) * Z03_SPAN;
    let mast = sd_box(vec3<f32>(mx, p.y - 2.5, p.z + 3.4), vec3<f32>(0.14, 3.0, 0.14));
    let cant = sd_capsule(vec3<f32>(mx, p.y, p.z), vec3<f32>(0.0, 4.9, -3.4), vec3<f32>(0.0, 4.65, 0.4), 0.05);
    let cant2 = sd_capsule(vec3<f32>(mx, p.y, p.z), vec3<f32>(0.0, 3.6, -3.4), vec3<f32>(0.0, 3.45, 0.4), 0.04);
    res = un(res, U2(min(mast, min(cant, cant2)), 6.0));
    res = un(res, U2(sd_cyl(vec3<f32>(mx, p.z + 2.9, p.y - 4.8), 0.07, 0.25), 4.0));

    let bound = sd_box(p - vec3<f32>(-0.2, 1.8, 0.0), vec3<f32>(1.9, 1.8, 1.3));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    z03_setup();
    // base frame on four insulators
    res = un(res, U2(sd_box(p - vec3<f32>(-0.6, 0.38, 0.0), vec3<f32>(1.2, 0.05, 0.6)), 0.0));
    let iq = vec3<f32>(abs(p.x + 0.6) - 1.0, p.y - 0.17, abs(p.z) - 0.5);
    let ins = sd_cyl(iq, 0.07, 0.17) - 0.03 * smoothstep(0.0, 1.0, sin(iq.y * 60.0));
    res = un(res, U2(ins, 4.0));
    // the lower arm (a pair of tubes), the upper arm, the knee, the head
    let pb = vec2<f32>(-1.2, 0.5);
    let kn = z03_knee;
    let hd = vec2<f32>(0.0, z03_h);
    res = un(res, U2(z03_bar(p, pb, kn, 0.28, 0.05), 0.0));
    res = un(res, U2(sd_capsule(p, vec3<f32>(kn, 0.0), vec3<f32>(hd, 0.0), 0.04), 7.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.x - kn.x, p.z, p.y - kn.y), 0.07, 0.33), 7.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.x - pb.x, p.z, p.y - pb.y), 0.08, 0.35), 7.0));
    // the lifting spring box and the damper
    res = un(res, U2(sd_capsule(p, vec3<f32>(-1.6, 0.5, 0.0), vec3<f32>(mix(pb.x, kn.x, 0.25), mix(pb.y, kn.y, 0.25), 0.0), 0.06), 1.0));
    // head: the pan bar across, carbon strip, horns bent down at the ends
    let hq = p - vec3<f32>(hd, 0.0);
    res = un(res, U2(sd_box(hq - vec3<f32>(0.0, 0.03, 0.0), vec3<f32>(0.06, 0.03, 0.75)), 0.0));
    res = un(res, U2(sd_box(hq - vec3<f32>(0.0, 0.08, 0.0), vec3<f32>(0.04, 0.025, 0.75)), 2.0));
    let horn = sd_capsule(vec3<f32>(hq.x, hq.y, abs(hq.z)), vec3<f32>(0.0, 0.05, 0.75), vec3<f32>(0.0, -0.25, 1.05), 0.03);
    res = un(res, U2(horn, 0.0));
    res = un(res, U2(sd_capsule(hq, vec3<f32>(0.0, 0.0, -0.4), vec3<f32>(0.0, -0.12, 0.0), 0.025), 7.0));
    res = un(res, U2(sd_capsule(hq, vec3<f32>(0.0, 0.0, 0.4), vec3<f32>(0.0, -0.12, 0.0), 0.025), 7.0));
    // sparks where the strip meets the wire
    if (z03_h > Z03_WIRE - 0.14) {
        let wz0 = z03_zig(run);
        let sq = p - vec3<f32>(0.0, Z03_WIRE - 0.02, wz0);
        let beat = pow(1.0 - fract(B), 3.0);
        let flick = hash(vec3<f32>(floor(T * 30.0), 1.0, 2.0));
        var sp = length(sq) - (0.05 + 0.12 * beat + 0.04 * flick);
        for (var i = 0; i < 5; i++) {
            let fi = f32(i);
            let ph = fract(T * 2.5 + fi * 0.21);
            let v = vec3<f32>(-1.5 - fi * 0.3, 0.4 + 0.3 * hash(vec3<f32>(fi, floor(T * 2.5 + fi * 0.21), 0.0)), (fi - 2.0) * 0.4);
            let pos = v * ph - vec3<f32>(0.0, 2.0 * ph * ph, 0.0);
            sp = min(sp, sd_capsule(sq, pos, pos - v * 0.06, 0.02 * (1.0 - ph) + 0.008));
        }
        res = un(res, U2(sp, 9.0));
    }
    return res;
}

fn look_03() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(0.9, 0.35, smoothstep(0.0, 1.0, k));
    var l = look_default(vec3<f32>(6.0 * sin(a), mix(1.6, 2.8, k), 6.0 * cos(a)), vec3<f32>(-0.2, mix(1.3, 2.7, smoothstep(0.0, 0.4, k)), 0.0));
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.3, 0.9, 0.5));
    l.top = vec3<f32>(0.1, 0.12, 0.16);
    return l;
}
