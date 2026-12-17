// Scene 04: drehgestell. A two-axle bogie under a carriage, seen from above
// the cut-away floor. The camera rides with the body; the track ahead bends
// one way, then the other, and the bogie turns under its bolster pivot to
// follow, its two wheelsets rolling, the coil springs on the axle boxes.

var<private> z04_psi: f32;
var<private> z04_c: f32;

fn z04_setup() {
    // the bogie's yaw against the body; the curve's curvature (bogie pivot
    // 6 m behind the body's centre: psi = 6 / R)
    z04_psi = 0.16 * sin(T * 0.45 - 0.8) * smoothstep(0.0, 2.0, T);
    z04_c = z04_psi / 6.0;
}

fn z04_coil(q: vec3<f32>, r: f32, w: f32, pitch: f32, h: f32) -> f32 {
    let a = atan2(q.z, q.x);
    let y = q.y - a / TAU * pitch;
    let yf = y - pitch * round(y / pitch);
    return max(length(vec2<f32>(length(q.xz) - r, yf)) - w, abs(q.y) - h);
}

fn z04_wheelset(q: vec3<f32>, th: f32) -> vec2<f32> {
    // centre at origin, axle along z
    let r = length(q.xy);
    let az = abs(q.z);
    var d = max(r - 0.08, az - 1.15);
    let xy = rot2(th) * q.xy;
    let disc = max(r - 0.42, abs(az - 0.72) - 0.03);
    let tread = max(abs(r - 0.43) - 0.035, abs(az - 0.75) - 0.065);
    let flange = max(abs(r - 0.47) - 0.02, abs(az - 0.67) - 0.015);
    var res = U2(min(tread, flange), 7.0);
    let holes = length(sector(xy, 5.0) - vec2<f32>(0.25, 0.0)) - 0.07;
    res = un(res, U2(min(d, max(disc, -holes)), 0.0));
    // axle boxes outside the wheels
    res = un(res, U2(sd_cyl(vec3<f32>(q.x, az - 1.08, q.y), 0.14, 0.09), 6.0));
    return res;
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    z04_setup();
    let run = T * 3.0;
    // into the bogie's frame: turned by psi round the pivot
    let bq = vec3<f32>(rot2(z04_psi) * p.xz, p.y);
    let b = vec3<f32>(bq.x, p.y, bq.y);
    // the track in the bogie's frame: centre line z = c x^2 / 2
    let tz = b.z - z04_c * b.x * b.x * 0.5;
    var res = U2(p.y + 0.18, 6.0);
    let rail = min(sd_box(vec3<f32>(b.x, p.y + 0.04, abs(tz) - 0.75), vec3<f32>(30.0, 0.04, 0.035)),
                   sd_box(vec3<f32>(b.x, p.y + 0.1, abs(tz) - 0.75), vec3<f32>(30.0, 0.04, 0.012)));
    res = un(res, U2(rail, 7.0));
    let sx = (fract((b.x + run) / 0.65) - 0.5) * 0.65;
    res = un(res, U2(sd_box(vec3<f32>(sx, p.y + 0.15, tz), vec3<f32>(0.13, 0.04, 1.3)), 6.0));
    let bound = sd_box(p - vec3<f32>(0.0, 0.75, 0.0), vec3<f32>(2.2, 0.85, 1.6));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    res = un(res, U2(sd_box(p - vec3<f32>(0.0, 1.38, 0.0), vec3<f32>(0.35, 0.1, 1.3)), 2.0));
    // the pivot: a pin and bowl between body bolster and bogie bolster
    res = un(res, U2(sd_cyl(p - vec3<f32>(0.0, 1.2, 0.0), 0.2, 0.1), 7.0));
    // the bogie bolster on two secondary springs
    res = un(res, U2(sd_box(b - vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.3, 0.1, 1.1)), 3.0));
    res = un(res, U2(z04_coil(vec3<f32>(b.x, b.y - 0.8, abs(b.z) - 0.95), 0.16, 0.035, 0.08, 0.12), 11.0));
    // the frame: two side members and two cross members
    var fr = sd_box(vec3<f32>(b.x, b.y - 0.78, abs(b.z) - 1.08), vec3<f32>(1.85, 0.09, 0.08));
    fr = min(fr, sd_box(vec3<f32>(abs(b.x) - 0.45, b.y - 0.72, b.z), vec3<f32>(0.08, 0.08, 1.08)));
    fr = min(fr, sd_box(vec3<f32>(abs(b.x) - 1.3, b.y - 0.86, abs(b.z) - 1.08), vec3<f32>(0.22, 0.05, 0.12)));
    res = un(res, U2(fr, 3.0));
    // primary springs on the axle boxes; brake discs; dampers
    res = un(res, U2(z04_coil(vec3<f32>(abs(b.x) - 1.3, b.y - 0.68, abs(b.z) - 1.08), 0.09, 0.025, 0.06, 0.12), 11.0));
    res = un(res, U2(sd_capsule(vec3<f32>(abs(b.x), b.y, abs(b.z)), vec3<f32>(1.05, 0.55, 1.12), vec3<f32>(0.6, 0.85, 1.12), 0.035), 1.0));
    // the two wheelsets
    let th = run / 0.45;
    res = un(res, z04_wheelset(vec3<f32>(abs(b.x) - 1.3, b.y - 0.45, b.z), -th));
    return res;
}

fn look_04() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(0.6, 1.4, smoothstep(0.0, 1.0, k));
    var l = look_default(vec3<f32>(5.2 * cos(a), mix(4.2, 2.6, k), 5.2 * sin(a)), vec3<f32>(0.0, 0.5, 0.0));
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.4, 0.9, 0.3));
    return l;
}
