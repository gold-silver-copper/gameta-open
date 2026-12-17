// Scene 06: sehrohr. The periscope cut in half: the mast slides up
// through its gland in the hull; light from the target comes in at the
// head window, the top prism turns it down the tube, the lens train
// relays it (the rays crossing between lenses), and the bottom prism turns
// it out through the eyepiece. The light is traced, a segment a bar.

var<private> t06_rise: f32;
var<private> t06_ray: f32;   // how far the light has come, 0..1

const T06_TOP: f32 = 2.6;    // the head prism, in the mast's frame
const T06_BOT: f32 = -2.4;   // the bottom prism
const T06_LENS: f32 = 1.0;   // lens spacing

fn t06_cut(d: vec2f, p: vec3f) -> vec2f {
    return U2(max(d.x, p.x), select(d.y, 3.0, p.x > d.x - 0.004));
}

// A biconvex lens, axis y, at the origin.
fn t06_lens(q: vec3f, rad: f32) -> f32 {
    let c = rad * 2.2;
    return max(max(length(q - vec3f(0.0, c, 0.0)) - c - 0.035, length(q + vec3f(0.0, c, 0.0)) - c - 0.035), length(q.xz) - rad);
}

// The two marginal rays' offset at height y: they cross half way between
// lenses (each lens images the last focus onto the next).
fn t06_w(y: f32) -> f32 {
    return 0.1 * cos(PI * (y - T06_BOT - 0.4) / T06_LENS);
}

fn map_06(p0: vec3f) -> vec2f {
    let bound = sd_box(p0 - vec3f(0.0, 0.5, 0.3), vec3f(1.5, 4.5, 3.8));
    if (bound > 0.3) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    // the hull plate and the gland, fixed; cut too
    let gy = p0.y + 1.0;
    var hp = max(sd_box(vec3f(p0.x, gy, p0.z), vec3f(1.4, 0.05, 1.8)), -(length(p0.xz) - 0.24));
    let gl = max(abs(length(p0.xz) - 0.3) - 0.07, abs(gy - 0.15) - 0.25);
    r = un(r, t06_cut(U2(min(hp, gl), 6.0), p0));
    let p = p0 - vec3f(0.0, t06_rise, 0.0);
    let rr = length(p.xz);
    // the tube and its head with the window facing +z
    var tube = max(abs(rr - 0.21) - 0.02, abs(p.y - 0.15) - 2.8);
    let head = max(abs(sd_rbox(p - vec3f(0.0, T06_TOP, 0.0), vec3f(0.24, 0.3, 0.24), 0.08)) - 0.02, -(length(p.xy - vec2f(0.0, T06_TOP)) - 0.15 + 0.0 * p.z));
    tube = min(max(tube, -(length(vec2f(p.x, p.y - T06_TOP)) - 0.15)), head);
    // the eyepiece box at the bottom, facing -z, with its handles
    let eb = max(abs(sd_rbox(p - vec3f(0.0, T06_BOT, -0.1), vec3f(0.26, 0.3, 0.34), 0.06)) - 0.02, -(length(p.xy - vec2f(0.0, T06_BOT)) - 0.1));
    tube = min(tube, eb);
    r = un(r, t06_cut(U2(tube, 6.0), p));
    let hdl = max(length(vec2f(p.y - T06_BOT, p.z + 0.1)) - 0.035, abs(abs(p.x) - 0.45) - 0.15);
    r = un(r, U2(hdl, 2.0));
    let eye = max(length(p.xy - vec2f(0.0, T06_BOT)) - 0.09, abs(p.z + 0.5) - 0.08);
    r = un(r, t06_cut(U2(max(eye, -(length(p.xy - vec2f(0.0, T06_BOT)) - 0.06)), 2.0), p));
    // the prisms: half cubes with the 45 degree face
    let tq = p - vec3f(0.0, T06_TOP, 0.0);
    let pr1 = max(sd_box(tq, vec3f(0.13)), dot(tq, normalize(vec3f(0.0, 1.0, -1.0))));
    let bq = p - vec3f(0.0, T06_BOT, 0.0);
    let pr2 = max(sd_box(bq, vec3f(0.13)), dot(bq, normalize(vec3f(0.0, -1.0, -1.0))));
    r = un(r, U2(min(pr1, pr2), 7.0));
    // the lens train and the cells holding each lens
    let ly = p.y - T06_BOT - 0.4 - T06_LENS * 0.5;
    let k = clamp(round(ly / T06_LENS), 0.0, 3.0);
    let lq = vec3f(p.x, ly - k * T06_LENS, p.z);
    r = un(r, U2(t06_lens(lq, 0.15), 4.0));
    r = un(r, t06_cut(U2(max(abs(length(lq.xz) - 0.17) - 0.02, abs(lq.y) - 0.05), 1.0), p));
    // the light: in through the window, down, out the eyepiece
    let L = t06_ray * 9.0;
    var ray = 1e5;
    // in: along -z from z = 3 to the prism
    let s1 = clamp(3.0 - p.z, 0.0, min(L, 3.0));
    ray = min(ray, length(vec3f(p.x, p.y - T06_TOP + 0.0, p.z - (3.0 - s1))) - 0.02);
    if (L > 3.0) {
        let ylo = max(T06_TOP - (L - 3.0), T06_BOT);
        let yc = clamp(p.y, ylo, T06_TOP);
        let w = t06_w(yc);
        let m = min(length(vec3f(p.x, p.y - yc, p.z - w)), length(vec3f(p.x, p.y - yc, p.z + w))) - 0.014;
        ray = min(ray, m * 0.8);
    }
    if (L > 8.0) {
        let s3 = clamp(-p.z, 0.0, (L - 8.0) * 1.5);
        ray = min(ray, length(vec3f(p.x, p.y - T06_BOT, p.z + s3)) - 0.02);
    }
    r = un(r, U2(ray, 10.0));
    return r;
}

fn look_06() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 32.0 / nb;
    t06_rise = mix(-1.6, 0.0, smoothstep(0.0, 8.0, b));
    t06_ray = smoothstep(8.0, 28.0, b);
    let a = 0.2 + 0.45 * smoothstep(0.0, 32.0, b);
    let at = vec3f(0.0, mix(1.0, -0.4, smoothstep(10.0, 26.0, b)), 0.0);
    var l = t00_look(at + vec3f(6.0 * cos(a), 0.8, 6.0 * sin(a) - 1.0), at);
    l.fov = 1.0;
    return l;
}
