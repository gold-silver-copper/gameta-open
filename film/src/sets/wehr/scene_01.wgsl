// Scene 01: verschluss. A turn-bolt action in a receiver cut down the
// middle (cut faces signal red), the bolt cut too to show the firing pin
// and its spring. Every two bars: the handle lifts and the bolt turns its
// two front lugs out of their recess, the cocking piece cams back, the
// bolt draws, the extractor pulls the case and the ejector flips it out,
// the follower lifts the stack, the bolt pushes the next round up the
// ramp into the chamber, turns down and locks; then the shot.
// Bore along x, the chamber's rear face at x = 0; we look from +z.

var<private> w01_a: f32;    // the bolt's turn: 0 locked, pi/2 open
var<private> w01_xf: f32;   // the bolt face
var<private> w01_cock: f32; // the cocking piece held back
var<private> w01_c: f32;    // the cycle's phase
var<private> w01_n: f32;    // the cycle

fn w01_setup() {
    let cb = B / 8.0;
    w01_n = floor(cb);
    let c = fract(cb);
    w01_c = c;
    w01_a = 1.5707963 * (smoothstep(0.0, 0.1, c) - smoothstep(0.76, 0.86, c));
    w01_xf = -2.0 * (smoothstep(0.11, 0.36, c) - smoothstep(0.5, 0.75, c));
    w01_cock = 0.13 * smoothstep(0.0, 0.1, c) * (1.0 - step(0.92, c));
}

// A cartridge along +x, its rim at x = 0. With `ball`, the bullet too.
fn w01_round(q: vec3<f32>, ball: bool, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let r = length(q.yz);
    let x = q.x;
    var R = 0.19 - 0.02 * clamp(x / 0.95, 0.0, 1.0);
    R = mix(R, 0.105, smoothstep(0.93, 1.05, x));
    R = R - select(0.0, 0.025, x > 0.05 && x < 0.1);
    let cs = max((r - R) * 0.85, abs(x - 0.62) - 0.62);
    res = un(res, U2(cs, 1.0));
    if (ball) {
        let bx = clamp((x - 1.3) / 0.42, 0.0, 1.0);
        let Rb = 0.104 * sqrt(max(1.0 - bx * bx, 0.0));
        let bl = max((r - Rb) * 0.7, abs(x - 1.46) - 0.27);
        res = un(res, U2(bl, 5.0));
    }
    return res;
}

// A coil spring along x from 0 to `len`: `n` turns of radius R.
fn w01_spring(q: vec3<f32>, len: f32, n: f32, R: f32, w: f32) -> f32 {
    let h = len / n;
    let ang = atan2(q.z, q.y);
    let t = q.x / h - ang / TAU;
    let f = (fract(t) - 0.5) * h;
    let d = length(vec2<f32>(length(q.yz) - R, f)) - w;
    return max(d * 0.8, abs(q.x - len * 0.5) - len * 0.5);
}

// The magazine level L: 0 just under the bolt's path, staggered.
fn w01_level(L: f32, j: f32) -> vec3<f32> {
    let z = select(-0.07, 0.07, fract(j * 0.5) > 0.25);
    return vec3<f32>(-1.72, -0.5 - 0.27 * L, z);
}

fn w01_rounds(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let c = w01_c;
    let n = w01_n;
    let lift = smoothstep(0.38, 0.47, c);
    // the spent case: drawn by the extractor, flipped out by the ejector
    {
        let e = max(c - 0.345, 0.0) * 7.0;
        if (e < 1.3) {
            var q = p - vec3<f32>(w01_xf, 0.0, 0.0);
            q = q - vec3<f32>(0.4 * e, 2.6 * e - 2.6 * e * e, 2.2 * e);
            let xz = rot2(-3.5 * e) * q.xz;
            q = vec3<f32>(xz.x, q.y, xz.y);
            let xy = rot2(-2.0 * e) * q.xy;
            q = vec3<f32>(xy.x, xy.y, q.z);
            res = w01_round(q, false, res);
        }
    }
    // the next round: lifted by the follower, pushed up the ramp and home
    {
        let top = w01_level(1.0 - lift, n + 1.0);
        let rx = max(top.x, w01_xf);
        let k = smoothstep(-1.65, -0.35, rx);
        let pos = vec3<f32>(rx, mix(top.y, 0.0, k), mix(top.z, 0.0, k));
        var q = p - pos;
        let tilt = 0.28 * sin(PI * k);
        let xy = rot2(-tilt) * q.xy;
        q = vec3<f32>(xy.x, xy.y, q.z);
        res = w01_round(q, c < 0.92, res);
    }
    // the rest of the stack, five in the clip
    for (var i = 2.0; i < 6.0; i += 1.0) {
        let j = n + i;
        if (j > 5.0) { break; }
        res = w01_round(p - w01_level(i - lift, j), true, res);
    }
    // the follower and its spring, under the last round
    let last = max(5.0 - n - lift, 0.0);
    let fy = w01_level(last, 0.0).y - 0.24;
    let fol = sd_box(p - vec3<f32>(-0.95, fy, 0.0), vec3<f32>(0.85, 0.04, 0.22));
    res = un(res, U2(fol, 2.0));
    // the follower spring: a zigzag of flat steel
    var zz = 1e5;
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let a = vec3<f32>(-1.75 + fi * 0.4, select(-2.3, fy - 0.06, i % 2 == 1), 0.0);
        let b = vec3<f32>(-1.35 + fi * 0.4, select(-2.3, fy - 0.06, i % 2 == 0), 0.0);
        zz = min(zz, sd_capsule(vec3<f32>(p.x, p.y, 0.0), a, b, 0.025));
    }
    res = un(res, U2(max(zz, abs(p.z) - 0.2), 11.0));
    // the bullet leaving, and the burning powder behind it
    if (c > 0.92) {
        let f = (c - 0.92) * 12.5;
        let g = sd_cyl((p - vec3<f32>(1.4 + f * 1.5, 0.0, 0.0)).yxz, 0.075 + 0.1 * (1.0 - f), 0.3 + f * 1.5);
        res = un(res, U2(max(g, p.z), 8.0));
    }
    return res;
}

fn w01_bolt(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let yz = rot2(w01_a) * p.yz;
    let q = vec3<f32>(p.x - w01_xf, yz.x, yz.y);
    let r = length(q.yz);
    // the body: a tube, solid at the head, a recess in the face for the rim
    var body = max(r - 0.26, abs(q.x + 1.3) - 1.3);
    body = max(body, -max(r - 0.125, abs(q.x + 1.38) - 1.08));
    body = max(body, -max(r - 0.05, abs(q.x + 0.2) - 0.25));
    body = max(body, -max(r - 0.205, -q.x - 0.035));
    // the two locking lugs, top and bottom when locked
    let lug = sd_rbox(vec3<f32>(q.x + 0.19, abs(q.y) - 0.3, q.z), vec3<f32>(0.11, 0.1, 0.11), 0.02);
    body = min(body, lug);
    // the handle at the rear: arm and knob, along local +z
    let hb = vec3<f32>(q.x + 2.5, q.y, q.z);
    let arm = sd_capsule(hb, vec3<f32>(0.0), vec3<f32>(-0.15, -0.05, 1.05), 0.065);
    let knob = length(hb - vec3<f32>(-0.17, -0.06, 1.12)) - 0.17;
    let root = max(r - 0.3, abs(q.x + 2.5) - 0.1);
    let handle = smin(min(arm, root), knob, 0.08);
    // cut the body, never the handle
    let cut = p.z - 0.09;
    let bc = max(body, cut);
    res = un(res, U2(bc, select(7.0, 1.0, cut > body - 0.004)));
    res = un(res, U2(handle, 7.0));
    // the extractor: a long spring claw down the side, its hook at the rim
    let ex = sd_box(p - vec3<f32>(w01_xf - 0.85, 0.2, -0.17), vec3<f32>(0.85, 0.035, 0.03));
    let hook = sd_box(p - vec3<f32>(w01_xf + 0.02, 0.17, -0.15), vec3<f32>(0.04, 0.04, 0.03));
    res = un(res, U2(min(ex, hook), 11.0));
    // firing pin, collar and spring: they do not turn
    let fx = p.x - w01_xf + w01_cock;
    let pr = length(p.yz);
    let pin = max(pr - 0.042, abs(fx + 1.47) - 1.48);
    let collar = max(pr - 0.11, abs(fx + 0.55) - 0.03);
    res = un(res, U2(min(pin, collar), 7.0));
    let s0 = w01_xf - 2.42;
    let sl = (w01_xf - 0.58 - w01_cock) - s0;
    let spr = w01_spring(vec3<f32>(p.x - s0, p.y, p.z), sl, 11.0, 0.085, 0.02);
    res = un(res, U2(spr, 11.0));
    // the cocking piece behind the bolt, riding back on the bolt's cam
    let cq = vec3<f32>(fx + 2.85, p.y, p.z);
    var ck = sd_rbox(cq, vec3<f32>(0.22, 0.2, 0.16), 0.04);
    ck = min(ck, sd_capsule(cq, vec3<f32>(-0.2, 0.0, 0.0), vec3<f32>(-0.5, 0.0, 0.0), 0.1));
    ck = min(ck, sd_rbox(cq - vec3<f32>(0.05, 0.22, 0.0), vec3<f32>(0.08, 0.1, 0.04), 0.02));
    res = un(res, U2(ck, 0.0));
    return res;
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    let bound = sd_box(p - vec3<f32>(-0.6, -0.4, 0.6), vec3<f32>(4.9, 2.1, 2.2));
    if (bound > 0.3) { return U2(bound, 0.0); }
    let r = length(p.yz);
    // the receiver: tube, ring, the barrel's breech, the magazine box below
    var rc = max(r - 0.55, abs(p.x + 1.1) - 1.35);
    rc = min(rc, max(r - 0.64, abs(p.x + 0.05) - 0.35));
    rc = min(rc, max(r - 0.44 + (p.x - 0.3) * 0.02, abs(p.x - 2.0) - 1.7));
    rc = min(rc, sd_box(p - vec3<f32>(-0.95, -0.75, 0.0), vec3<f32>(1.0, 0.5, 0.36)));
    // the bolt way, the raceways for the lugs, the locking recess
    var hole = max(r - 0.27, abs(p.x + 1.5) - 1.15);
    hole = min(hole, max(max(r - 0.4, abs(p.y) - 0.13), abs(p.x + 1.4) - 1.32));
    hole = min(hole, max(r - 0.4, abs(p.x + 0.21) - 0.15));
    // chamber, neck, bore
    hole = min(hole, max(r - 0.2, abs(p.x - 0.47) - 0.53));
    hole = min(hole, max(r - 0.112, abs(p.x - 1.1) - 0.2));
    hole = min(hole, max(r - 0.075, p.x - 3.8));
    // the loading port on top, the magazine well and ramp below
    hole = min(hole, sd_box(p - vec3<f32>(-1.3, 0.55, 0.0), vec3<f32>(0.85, 0.45, 0.6)));
    var well = sd_box(p - vec3<f32>(-0.95, -0.7, 0.0), vec3<f32>(0.93, 0.6, 0.27));
    well = max(well, dot(p - vec3<f32>(-0.05, -0.25, 0.0), normalize(vec3<f32>(1.0, -0.6, 0.0))));
    hole = min(hole, well);
    rc = max(rc, -hole);
    // the magazine: sheet steel, open on top, its floor plate
    var mag = sd_box(p - vec3<f32>(-0.95, -1.5, 0.0), vec3<f32>(1.0, 0.85, 0.36));
    mag = max(mag, -sd_box(p - vec3<f32>(-0.95, -1.4, 0.0), vec3<f32>(0.93, 0.85, 0.27)));
    mag = min(mag, sd_rbox(p - vec3<f32>(-0.95, -2.4, 0.0), vec3<f32>(1.06, 0.06, 0.42), 0.03));
    let cut = p.z;
    var res = U2(max(rc, cut), select(0.0, 3.0, cut > rc - 0.004));
    res = un(res, U2(max(mag, cut), select(2.0, 3.0, cut > mag - 0.004)));
    res = w01_bolt(p, res);
    res = w01_rounds(p, res);
    return res;
}

fn look_01() -> Look {
    w01_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let at = vec3<f32>(mix(-1.9, -0.9, k), -0.55, 0.0);
    let eye = at + vec3<f32>(mix(-1.6, 1.4, k), mix(1.6, 0.9, k), mix(5.6, 5.0, k));
    var l = look_default(eye, at);
    l.fov = 0.95;
    l.top = vec3<f32>(0.08, 0.085, 0.095);
    l.bottom = vec3<f32>(0.01, 0.01, 0.012);
    l.key = normalize(vec3<f32>(-0.4, 0.8, 0.6));
    l.key_col = vec3<f32>(1.0, 0.96, 0.9) * 1.4;
    return l;
}
