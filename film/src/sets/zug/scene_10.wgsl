// Scene 10: radsatz. A wheelset on its rails, seen low from in front: two
// coned treads (the cone drawn steeper than life) on one rigid axle. In
// the curve the axle slides outward, the outer wheel now rolls on its
// bigger radius, the inner on its smaller, and the pair steers itself
// round without the flanges touching. Bright contact patches show where
// each tread meets its rail; marks on the wheels show them turning.

var<private> z10_y: f32;
var<private> z10_yaw: f32;

fn z10_setup() {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    // curve to the left, then right, with a little hunting on top
    let c = smoothstep(0.15, 0.35, k) - 2.0 * smoothstep(0.55, 0.75, k) + smoothstep(0.85, 1.0, k);
    z10_y = 0.05 * c + 0.008 * sin(T * 3.0);
    z10_yaw = -0.04 * c + 0.01 * cos(T * 3.0);
}

fn z10_wheel(q: vec3<f32>, th: f32) -> vec2<f32> {
    // q: centre on the wheel's hub, axis z, z points outward
    let r = length(q.xy);
    let xy = rot2(th) * q.xy;
    // tread: coned, r = 0.5 at its middle, shrinking outward (1:10)
    let tr = 0.5 - 0.1 * q.z;
    var w = max(r - tr, abs(q.z) - 0.075);
    let flange = max(r - 0.56 + 0.3 * max(-q.z - 0.075, 0.0), abs(q.z + 0.095) - 0.025);
    w = min(w, flange);
    w = max(w, -max(r - 0.42, abs(q.z) - 0.04));
    var res = U2(w, 7.0);
    // the disc, red, with marks showing its turn
    let disc = max(r - 0.43, abs(q.z + 0.02) - 0.03);
    res = un(res, U2(disc, 3.0));
    let m = sector(xy, 4.0);
    res = un(res, U2(max(max(abs(m.y) - 0.025, abs(m.x - 0.3) - 0.1), abs(q.z - 0.02) - 0.02), 4.0));
    return res;
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    z10_setup();
    // track coordinates: the rails curve sideways ahead (x is along)
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let curv = (smoothstep(0.1, 0.3, k) - 2.0 * smoothstep(0.5, 0.7, k) + smoothstep(0.8, 0.95, k)) * 0.02;
    let tz = p.z - curv * p.x * abs(p.x) * 0.5 * select(0.0, 1.0, p.x < 0.0);
    var res = U2(p.y + 0.3, 6.0);
    // rails in section: head, web, foot, inclined inward as real rails are
    let rz = abs(tz) - 0.75;
    let head = sd_rbox(vec3<f32>(0.0, p.y + 0.05, rz), vec3<f32>(40.0, 0.04, 0.035), 0.012);
    let web = sd_box(vec3<f32>(0.0, p.y + 0.14, rz), vec3<f32>(40.0, 0.06, 0.01));
    let foot = sd_box(vec3<f32>(0.0, p.y + 0.21, rz), vec3<f32>(40.0, 0.012, 0.07));
    res = un(res, U2(min(min(head, web), foot), 0.0));
    let run = T * 4.0;
    let sx = (fract((p.x - run) / 0.65) - 0.5) * 0.65;
    res = un(res, U2(sd_box(vec3<f32>(sx, p.y + 0.26, tz), vec3<f32>(0.13, 0.04, 1.3)), 2.0));
    let bound = sd_box(p - vec3<f32>(0.0, 0.45, 0.0), vec3<f32>(0.8, 0.8, 1.3));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    // the wheelset frame: shifted sideways by y, turned by yaw
    var q = p - vec3<f32>(0.0, 0.5, z10_y);
    let xz = rot2(z10_yaw) * q.xz;
    q = vec3<f32>(xz.x, q.y, xz.y);
    res = un(res, U2(max(length(q.xy) - 0.09, abs(q.z) - 1.05), 0.0));
    res = un(res, U2(sd_cyl(vec3<f32>(q.x, abs(q.z) - 1.0, q.y), 0.14, 0.08), 6.0));
    // each wheel turns by its own rolling radius (the same axle angle; the
    // radius difference is what steers)
    let th = run / 0.5;
    let zw = abs(q.z) - 0.79;
    res = un(res, z10_wheel(vec3<f32>(q.x, q.y, zw), -th));
    // contact patches: where each tread meets its railhead
    let left = 0.75 + z10_y;
    let cpl = length(p - vec3<f32>(0.0, -0.005, 0.75)) - 0.03 - 10.0 * max(z10_y, 0.0) * 0.1;
    let cpr = length(p - vec3<f32>(0.0, -0.005, -0.75)) - 0.03 - 10.0 * max(-z10_y, 0.0) * 0.1;
    res = un(res, U2(min(cpl, cpr) + 0.0 * left, 8.0));
    return res;
}

fn look_10() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(-0.25, 0.25, smoothstep(0.0, 1.0, k));
    var l = look_default(vec3<f32>(3.2 * cos(a), mix(0.05, 0.35, k), 3.2 * sin(a)), vec3<f32>(0.0, 0.25, 0.0));
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.6, 0.8, 0.3));
    return l;
}
