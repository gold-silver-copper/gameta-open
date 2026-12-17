// Scene 07: weiche. A right-hand set of points. The point motor beside the
// track turns its crank, the drive rod pushes the stretcher bars, both
// switch rails slide across together and the clamp lock closes on the
// curved one. Then a bogie runs in over the toes and its two wheelsets
// follow the diverging road, flanges guided by the switch rail.

const Z07_C: f32 = 0.025;  // curvature of the diverging road
const Z07_HEEL: f32 = 5.0;

fn z07_s() -> f32 { return smoothstep(4.0, 6.0, B) * (1.0 - smoothstep(29.0, 31.0, B)); }

// distance to a rail whose centre line is z = z0 - c x^2 / 2 (x > 0)
fn z07_rail(p: vec3<f32>, z0: f32, c: f32, x0: f32, x1: f32) -> f32 {
    let xc = max(p.x, 0.0);
    let dz = (p.z - (z0 - c * xc * xc * 0.5)) / sqrt(1.0 + c * c * xc * xc);
    let q = vec3<f32>(p.x - 0.5 * (x0 + x1), p.y, dz);
    let head = sd_box(q - vec3<f32>(0.0, 0.1, 0.0), vec3<f32>(0.5 * (x1 - x0), 0.035, 0.035));
    let web = sd_box(q - vec3<f32>(0.0, 0.04, 0.0), vec3<f32>(0.5 * (x1 - x0), 0.04, 0.012));
    return min(head, web);
}

fn z07_wheelset(q: vec3<f32>, th: f32) -> f32 {
    let r = length(q.xy);
    let az = abs(q.z);
    let xy = rot2(th) * q.xy;
    var d = max(r - 0.07, az - 0.95);
    d = min(d, max(r - 0.42, abs(az - 0.72) - 0.05));
    d = min(d, max(r - 0.47, abs(az - 0.66) - 0.012));
    d = max(d, -max(length(sector(xy, 6.0) - vec2<f32>(0.26, 0.0)) - 0.06, abs(az - 0.72) - 0.1));
    return d;
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    let s = z07_s();
    var res = U2(p.y + 0.1, 6.0);
    // sleepers, widening under the turnout
    let sx = (fract(p.x / 0.6) - 0.5) * 0.6;
    let xc = clamp(p.x, 0.0, 16.0);
    let zlo = -1.3 - Z07_C * xc * xc * 0.5;
    let sl = sd_box(vec3<f32>(sx, p.y + 0.05, p.z - (zlo + 1.3) * 0.5), vec3<f32>(0.12, 0.04, 1.3 - (zlo + 1.3) * 0.5));
    res = un(res, U2(sl, 2.0));
    // the stock rails: the left one straight, the right one bends away
    var rails = z07_rail(p, 0.75, 0.0, -20.0, 20.0);
    rails = min(rails, z07_rail(p, -0.75, Z07_C, -20.0, 20.0));
    // beyond the heel: the straight road's right rail and the diverging
    // road's left rail, crossing at the frog
    rails = min(rails, z07_rail(p, -0.75, 0.0, Z07_HEEL, 20.0));
    rails = min(rails, z07_rail(p, 0.75, Z07_C, Z07_HEEL, 20.0));
    res = un(res, U2(rails, 7.0));
    // the switch rails, tapered at the toe; both move with s
    let t = clamp(1.0 - p.x / Z07_HEEL, 0.0, 1.0);
    let open = 0.16 * t;
    let thin = 0.03 * t;
    let ls = z07_rail(p - vec3<f32>(0.0, 0.0, -(open * (1.0 - s)) - 0.0), 0.75 - 0.07, Z07_C, 0.0, Z07_HEEL) + thin;
    let rs = z07_rail(p - vec3<f32>(0.0, 0.0, open * s), -0.75 + 0.07, 0.0, 0.0, Z07_HEEL) + thin;
    res = un(res, U2(min(ls, rs), 0.0));
    // the frog where the inner rails cross
    let fx = sqrt(1.5 * 2.0 / Z07_C);
    res = un(res, U2(sd_box(vec3<f32>(p.x - fx, p.y - 0.05, p.z + 0.75 + 0.0), vec3<f32>(0.9, 0.06, 0.12)), 6.0));
    // stretcher bars and the drive rod from the point motor
    let shift = 0.16 * (s - 0.5);
    let sb = sd_box(vec3<f32>(abs(p.x - 0.55) - 0.35, p.y - 0.06, p.z - shift), vec3<f32>(0.03, 0.02, 0.8));
    res = un(res, U2(sb, 0.0));
    let dr = sd_box(vec3<f32>(p.x - 0.2, p.y - 0.06, p.z + 1.4 - shift), vec3<f32>(0.03, 0.025, 0.6));
    res = un(res, U2(dr, 7.0));
    // the motor: a housing with its lid off, the crank turning while it throws
    let mq = p - vec3<f32>(0.2, 0.2, -2.3);
    var mot = max(sd_rbox(mq, vec3<f32>(0.45, 0.25, 0.35), 0.03), -sd_box(mq - vec3<f32>(0.0, 0.1, 0.0), vec3<f32>(0.4, 0.25, 0.3)));
    res = un(res, U2(mot, 12.0));
    let ca = s * PI;
    let cq = mq - vec3<f32>(0.0, 0.05, 0.05);
    res = un(res, U2(sd_gear(cq, 18.0, 0.22, 0.03, ca), 1.0));
    res = un(res, U2(sd_gear(cq - vec3<f32>(-0.31, 0.0, -0.02), 10.0, 0.12, 0.03, mesh_angle(ca, 18.0, 10.0, PI)), 0.0));
    let pin = vec3<f32>(0.13 * cos(ca), 0.08, 0.13 * sin(ca));
    res = un(res, U2(sd_capsule(cq, pin, vec3<f32>(0.0, 0.08, 0.5 + shift), 0.025), 7.0));
    // the clamp lock: a hook on the stock rail holding the closed switch rail
    let lz = select(-0.75 + 0.11, 0.75 - 0.11, s > 0.5);
    let lockc = sd_box(vec3<f32>(p.x - 0.35, p.y - 0.0, p.z - lz), vec3<f32>(0.08, 0.06, 0.1));
    res = un(res, U2(lockc, 3.0));

    // the bogie, running in over the points on the diverging road
    let bx = -9.0 + max(B - 10.0, 0.0) * 1.3;
    // outside the bogie's slab, step no further than the slab itself
    let bslab = max(abs(p.x - bx) - 3.5, p.y - 1.4);
    if (bslab > 0.0) { return vec2<f32>(min(res.x, bslab), res.y); }
    var bd = 1e5;
    for (var i = 0; i < 2; i++) {
        let ax = bx + 1.2 * (f32(i) * 2.0 - 1.0);
        let axc = max(ax, 0.0);
        let az = -Z07_C * axc * axc * 0.5;
        let yaw = atan(Z07_C * axc);
        var q = p - vec3<f32>(ax, 0.47, az);
        let xz = rot2(yaw) * q.xz;
        q = vec3<f32>(xz.x, q.y, xz.y);
        bd = min(bd, z07_wheelset(q, -(bx + 9.0) / 0.45));
    }
    res = un(res, U2(bd, 0.0));
    // the frame over them
    let mc = max(bx, 0.0);
    let fz = -Z07_C * mc * mc * 0.5;
    var fq = p - vec3<f32>(bx, 0.75, fz);
    let fxz = rot2(atan(Z07_C * mc)) * fq.xz;
    let fr = sd_box(vec3<f32>(fxz.x, fq.y, abs(fxz.y) - 0.95), vec3<f32>(1.7, 0.1, 0.07));
    let cr = sd_box(vec3<f32>(fxz.x, fq.y + 0.02, fxz.y), vec3<f32>(0.2, 0.08, 1.0));
    res = un(res, U2(min(fr, cr), 3.0));
    return res;
}

fn look_07() -> Look {
    let k = T / max(LEN, 1.0);
    let f = smoothstep(0.35, 0.9, k);
    let at = vec3<f32>(mix(1.0, 7.0, f), 0.0, mix(-0.5, -1.0, f));
    var l = look_default(at + vec3<f32>(mix(-3.5, -4.5, f), mix(3.2, 2.4, f), 4.5), at);
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.3, 0.9, 0.5));
    return l;
}
