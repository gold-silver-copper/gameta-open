// Scene 01: steuerung. Heusinger (Walschaerts) valve gear, every link
// solved from the wheel: the eccentric (return) crank, the eccentric rod
// rocking the expansion link, the die block in the link, the radius rod,
// the combination lever mixing in the crosshead, the valve spindle and the
// piston valve in its cut-open chest. Mid-scene the reverser is wound back:
// the die block climbs toward the link's middle and the valve travel, the
// cut-off, shrinks.

var<private> z01_j: array<vec2<f32>, 10>;
var<private> z01_s: f32;
var<private> z01_phi: f32;
var<private> z01_th: f32;

fn z01_setup() {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let th = -B * TAU / 4.0;
    z01_th = th;
    let w = vec2<f32>(0.0, 1.0);
    let c = w + vec2<f32>(cos(th), sin(th)) * 0.45;                  // crank pin
    let e = w + vec2<f32>(cos(th + PI * 0.5), sin(th + PI * 0.5)) * 0.3; // return crank end
    let xc = c.x + sqrt(3.2 * 3.2 - (c.y - 1.0) * (c.y - 1.0));      // crosshead
    let lk = vec2<f32>(1.7, 2.05);                                    // link trunnion
    // the eccentric rod (2.1) holds the link's foot, 0.5 below the trunnion
    let fy = lk.y - 0.5;
    let fx = e.x + sqrt(max(2.1 * 2.1 - (fy - e.y) * (fy - e.y), 0.0));
    let phi = asin(clamp((fx - lk.x - 0.31) / 0.5, -0.9, 0.9));
    z01_phi = phi;
    let d = vec2<f32>(sin(phi), -cos(phi));
    let foot = lk + d * 0.5;
    // the reverser: full forward gear, then notched up toward mid gear
    let s = mix(-0.4, -0.1, smoothstep(0.38, 0.6, k));
    z01_s = s;
    let die = lk + d * s;
    let r = vec2<f32>(die.x + 1.6, 1.95);                             // radius rod to the lever
    let lb = vec2<f32>(xc - 0.25, 0.55);                              // lever foot
    let v = lb + (r - lb) * ((2.2 - lb.y) / (r.y - lb.y));            // valve spindle pin
    z01_j = array<vec2<f32>, 10>(w, c, e, vec2<f32>(xc, 1.0), lk, foot, die, r, lb, v);
}


// value noise in 0..1, for the billow of steam and smoke
fn z01_vn(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(1.0, 0.0);
    let a = mix(mix(hash(i), hash(i + e.xyy), u.x), mix(hash(i + e.yxy), hash(i + e.xxy), u.x), u.y);
    let b = mix(mix(hash(i + e.yyx), hash(i + e.xyx), u.x), mix(hash(i + e.yxx), hash(i + e.xxx), u.x), u.y);
    return mix(a, b, u.z);
}

// A plume of soft puffs leaving o: six overlapping spheres at staggered
// ages, each born small at o, rising by `up` and drifting by `drift` (with
// age squared, so it leans over), growing as it ages and shrinking away at
// the end; smin-blended and noise-displaced. `rate` is puffs' lives a beat.
fn z01_plume(p: vec3<f32>, o: vec3<f32>, up: vec3<f32>, drift: vec3<f32>, r0: f32, rate: f32) -> f32 {
    // a sphere round the whole plume: step no further than it
    let span = up + drift;
    let bs = length(p - o - span * 0.5) - (length(span) * 0.5 + r0 * 1.9 + 0.3);
    if (bs > 0.2) { return bs; }
    var d = 1e5;
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let a = fract(B * rate + fi / 6.0);
        let sway = vec3<f32>(sin(B * 1.3 + fi * 2.1), 0.0, cos(B * 1.1 + fi * 1.7)) * 0.1 * a;
        let c = o + up * a + drift * a * a + sway;
        let rad = r0 * (0.3 + 1.3 * a) * (1.0 - smoothstep(0.7, 1.0, a));
        d = smin(d, length(p - c) - rad, r0 * (0.25 + 0.35 * a));
    }
    let q = (p - o) / max(r0, 0.05) * 1.6 - vec3<f32>(0.0, B * 0.9, 0.0);
    d += (z01_vn(q) - 0.5) * 0.35 * r0 + (z01_vn(q * 2.3 + 7.0) - 0.5) * 0.15 * r0;
    return d * 0.7;
}

fn z01_rod(p: vec3<f32>, a: vec2<f32>, b: vec2<f32>, z: f32, w: f32) -> f32 {
    let dd = b - a;
    let l = max(length(dd), 1e-3);
    let dir = dd / l;
    let q = p.xy - a;
    let lx = dot(q, dir);
    let ly = dot(q, vec2<f32>(-dir.y, dir.x));
    var r = sd_box(vec3<f32>(lx - 0.5 * l, ly, p.z - z), vec3<f32>(0.5 * l, w, 0.03));
    r = min(r, sd_cyl(vec3<f32>(q.x, p.z - z, q.y), w * 1.6, 0.04));
    r = min(r, sd_cyl(vec3<f32>(p.x - b.x, p.z - z, p.y - b.y), w * 1.6, 0.04));
    return r;
}

fn z01_wheel(q0: vec3<f32>, th: f32) -> vec2<f32> {
    let r = length(q0.xy);
    let xy = rot2(-th) * q0.xy;
    let tyre = max(abs(r - 0.93) - 0.07, abs(q0.z - 0.2) - 0.1);
    let flange = max(abs(r - 1.0) - 0.03, abs(q0.z - 0.07) - 0.03);
    var res = U2(min(tyre, flange), 0.0);
    let s = sector(xy, 16.0);
    let spoke = max(max(abs(s.y) - 0.035, abs(q0.z - 0.2) - 0.045), max(0.2 - s.x, s.x - 0.88));
    let rim = max(abs(r - 0.84) - 0.05, abs(q0.z - 0.2) - 0.07);
    let hub = max(r - 0.24, abs(q0.z - 0.2) - 0.1);
    let cw = max(max(r - 0.82, 0.3 - r), max(xy.x + 0.15, abs(q0.z - 0.2) - 0.06));
    res = un(res, U2(min(min(spoke, rim), min(hub, cw)), 3.0));
    return res;
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.02, 6.0);
    let rail = sd_box(vec3<f32>(p.x, p.y - 0.0, p.z - 0.12), vec3<f32>(30.0, 0.04, 0.05));
    res = un(res, U2(rail, 7.0));
    // steam from the drain cocks at both cylinder ends on every beat
    // (white), and smoke from the chimney on the boiler above (iron)
    var st = z01_plume(p, vec3<f32>(5.35, 0.6, 0.6), vec3<f32>(0.8, -0.3, 0.9), vec3<f32>(0.3, 0.1, 0.3), 0.2, 1.0);
    st = min(st, z01_plume(p, vec3<f32>(3.95, 0.6, 0.6), vec3<f32>(-0.5, -0.3, 0.9), vec3<f32>(-0.3, 0.1, 0.3), 0.18, 1.0));
    res = un(res, U2(st, 4.0));
    // the boiler barrel and the chimney, so the smoke has somewhere to start
    let boiler = sd_cyl(vec3<f32>(p.y - 3.3, p.x - 0.8, p.z + 0.3), 0.45, 4.8);
    let chim = min(sd_cyl(p - vec3<f32>(5.0, 3.85, -0.3), 0.17, 0.15), sd_cyl(p - vec3<f32>(5.0, 4.0, -0.3), 0.22, 0.04));
    res = un(res, U2(min(boiler, chim), 2.0));
    res = un(res, U2(z01_plume(p, vec3<f32>(5.0, 4.0, -0.3), vec3<f32>(-0.4, 0.45, 0.2), vec3<f32>(-3.0, 0.1, 0.1), 0.25, 0.5), 6.0));
    let bound = sd_box(p - vec3<f32>(1.2, 1.6, 0.2), vec3<f32>(5.2, 1.7, 0.9));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    z01_setup();
    let w = z01_j[0]; let c = z01_j[1]; let e = z01_j[2]; let x = z01_j[3]; let lk = z01_j[4];
    let foot = z01_j[5]; let die = z01_j[6]; let r = z01_j[7]; let lb = z01_j[8]; let v = z01_j[9];

    // frame and the boiler's underside, black
    var blk = sd_box(p - vec3<f32>(0.8, 2.75, -0.2), vec3<f32>(5.0, 0.1, 0.5));
    blk = min(blk, sd_box(p - vec3<f32>(1.0, 1.55, -0.25), vec3<f32>(4.6, 0.25, 0.08)));
    res = un(res, U2(blk, 2.0));
    res = un(res, z01_wheel(vec3<f32>(p.xy - w, p.z), z01_th));
    // crank pin, return crank, main rod, crosshead, slide bars
    res = un(res, U2(sd_cyl(vec3<f32>(p.x - c.x, p.z - 0.4, p.y - c.y), 0.09, 0.15), 7.0));
    res = un(res, U2(z01_rod(p, c, e, 0.58, 0.05), 11.0));
    res = un(res, U2(z01_rod(p, c, x, 0.45, 0.08), 7.0));
    res = un(res, U2(sd_box(p - vec3<f32>(x.x, 1.0, 0.45), vec3<f32>(0.22, 0.14, 0.07)), 0.0));
    res = un(res, U2(sd_box(vec3<f32>(p.x - 3.0, abs(p.y - 1.0) - 0.19, p.z - 0.45), vec3<f32>(0.95, 0.04, 0.05)), 7.0));
    // the cylinder, cut open: piston and rod
    let cylp = vec3<f32>(p.y - 1.0, p.x - 4.65, p.z - 0.45);
    let cyl = max(max(sd_cyl(cylp, 0.42, 0.7), -sd_cyl(cylp, 0.36, 0.64)), p.z - 0.45);
    res = un(res, U2(cyl, 3.0));
    res = un(res, U2(max(sd_cyl(cylp, 0.43, 0.7), max(0.36 - length(cylp.xz), p.z - 0.44)), 6.0));
    let px = x.x + 1.55;
    res = un(res, U2(sd_cyl(vec3<f32>(p.y - 1.0, p.x - px, p.z - 0.45), 0.35, 0.07), 7.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y - 1.0, p.x - (x.x + px) * 0.5, p.z - 0.45), 0.05, (px - x.x) * 0.5), 7.0));
    // the valve chest above, cut open, and the piston valve's two heads
    let chp = vec3<f32>(p.y - 2.2, p.x - 4.65, p.z - 0.45);
    let chest = max(max(sd_cyl(chp, 0.3, 0.75), -sd_cyl(chp, 0.24, 0.7)), p.z - 0.45);
    res = un(res, U2(chest, 3.0));
    res = un(res, U2(max(sd_cyl(chp, 0.31, 0.75), max(0.24 - length(chp.xz), p.z - 0.44)), 6.0));
    // ports: steam passages from chest to both cylinder ends
    let port = sd_box(vec3<f32>(abs(p.x - 4.65) - 0.55, p.y - 1.6, p.z - 0.3), vec3<f32>(0.06, 0.3, 0.12));
    res = un(res, U2(port, 6.0));
    let vx = v.x + 1.6;
    let heads = sd_cyl(vec3<f32>(p.y - 2.2, abs(p.x - vx) - 0.42, p.z - 0.45), 0.23, 0.07);
    res = un(res, U2(heads, 1.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y - 2.2, p.x - (v.x + vx + 0.42) * 0.5, p.z - 0.45), 0.035, (vx + 0.42 - v.x) * 0.5), 7.0));
    // live steam glows inside the chest between the heads
    let steam = max(max(sd_cyl(chp, 0.2, 0.68), abs(p.x - vx) - 0.36), p.z - 0.5);
    res = un(res, U2(steam + 0.02, 8.0));
    // the eccentric rod and the expansion link with its slot
    res = un(res, z01_rod(p, e, foot, 0.62, 0.045) * vec2<f32>(1.0, 0.0) + vec2<f32>(0.0, 7.0));
    let d = vec2<f32>(sin(z01_phi), -cos(z01_phi));
    let q = p.xy - lk;
    let la = dot(q, d);
    let lp = dot(q, vec2<f32>(-d.y, d.x));
    var link = sd_box(vec3<f32>(lp, la, p.z - 0.66), vec3<f32>(0.11, 0.56, 0.04));
    link = max(link, -sd_box(vec3<f32>(lp, la, p.z - 0.66), vec3<f32>(0.045, 0.46, 0.1)));
    res = un(res, U2(link, 6.0));
    res = un(res, U2(sd_cyl(vec3<f32>(q.x, p.z - 0.6, q.y), 0.08, 0.12), 7.0));
    res = un(res, U2(sd_box(vec3<f32>(lp, la - z01_s, p.z - 0.68), vec3<f32>(0.05, 0.08, 0.05)), 1.0));
    // radius rod, combination lever, union link, crosshead arm
    res = un(res, U2(z01_rod(p, die, r, 0.74, 0.045), 7.0));
    res = un(res, U2(z01_rod(p, lb, v, 0.8, 0.045), 7.0));
    res = un(res, U2(z01_rod(p, vec2<f32>(x.x, 0.55), lb, 0.72, 0.035), 0.0));
    res = un(res, U2(sd_box(p - vec3<f32>(x.x, 0.78, 0.55), vec3<f32>(0.05, 0.24, 0.04)), 0.0));
    // the reverser: weigh shaft above the link, lifting link to the die,
    // reach rod back to the cab's lever
    let ws = vec2<f32>(1.0, 2.6);
    let la2 = vec2<f32>(die.x - 0.15, die.y + 0.0);
    let arm = ws + normalize(vec2<f32>(0.85, (la2.y + 0.55) - ws.y)) * 0.85;
    res = un(res, U2(z01_rod(p, ws, arm, 0.86, 0.04), 11.0));
    res = un(res, U2(z01_rod(p, arm, la2, 0.82, 0.03), 11.0));
    let top = ws + vec2<f32>(-(arm.y - ws.y), arm.x - ws.x) * 0.6;
    res = un(res, U2(z01_rod(p, top, vec2<f32>(-2.6, top.y), 0.86, 0.03), 7.0));
    let lev = vec2<f32>(-2.6, top.y);
    res = un(res, U2(z01_rod(p, vec2<f32>(-2.9, 1.7), lev + (lev - vec2<f32>(-2.9, 1.7)) * 0.5, 0.86, 0.04), 3.0));
    return res;
}

fn look_01() -> Look {
    let k = T / max(LEN, 1.0);
    let ex = mix(0.0, 3.0, smoothstep(0.0, 1.0, k));
    var l = look_default(vec3<f32>(ex, 1.9, 6.6), vec3<f32>(1.4 + ex * 0.15, 1.5, 0.3));
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(-0.3, 0.8, 0.9));
    return l;
}
