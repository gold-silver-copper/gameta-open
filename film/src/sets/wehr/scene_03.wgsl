// Scene 03: mg. A belt-fed, recoil-operated gun with a roller-locked
// bolt, cut down the middle. Each shot (a sixteenth note): barrel and
// barrel extension recoil, the rollers cam in out of their recesses and
// free the bolt head, the bolt flies back, the feed arm steps the belt one
// link across, the case drops out below, the bolt strips the next round
// and runs home, the rollers lock out. A big flash on every beat.
// Bore along x, the chamber's rear face at x = 0; we look from +z.

const W03_PITCH: f32 = 0.42; // the belt's link pitch

var<private> w03_c: f32;
var<private> w03_n: f32;
var<private> w03_rec: f32;  // barrel recoil
var<private> w03_xb: f32;   // bolt face
var<private> w03_ry: f32;   // the rollers' reach
var<private> w03_feed: f32;

fn w03_setup() {
    let cp = B * 4.0;
    w03_n = floor(cp);
    let c = fract(cp);
    w03_c = c;
    w03_rec = 0.22 * (smoothstep(0.0, 0.12, c) - smoothstep(0.75, 0.95, c));
    let unlock = smoothstep(0.08, 0.16, c) * (1.0 - smoothstep(0.84, 0.94, c));
    w03_ry = 0.31 - 0.09 * unlock;
    w03_xb = -w03_rec - 1.8 * (smoothstep(0.14, 0.38, c) - smoothstep(0.55, 0.84, c));
    w03_feed = smoothstep(0.2, 0.45, c);
}

fn w03_round(q: vec3<f32>, ball: bool, res0: vec2<f32>) -> vec2<f32> {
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

fn w03_spring(q: vec3<f32>, len: f32, n: f32, R: f32, w: f32) -> f32 {
    let h = len / n;
    let t = q.x / h - atan2(q.z, q.y) / TAU;
    let f = (fract(t) - 0.5) * h;
    let d = length(vec2<f32>(length(q.yz) - R, f)) - w;
    return max(d * 0.8, abs(q.x - len * 0.5) - len * 0.5);
}

// The belt: links across z, a round in each until it is stripped.
fn w03_belt(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let out = sd_box(vec3<f32>(p.x + 0.8, p.y - 0.85, p.z), vec3<f32>(1.1, 0.4, 3.2));
    if (out > 0.0) { return vec2<f32>(min(res.x, out), res.y); }
    let zq = p.z / W03_PITCH + w03_n + w03_feed;
    let i = round(zq);
    let q = vec3<f32>(p.x + 1.6, p.y - 0.85, (zq - i) * W03_PITCH);
    // the link: two bands round the case and a tab
    let r = length(q.yz);
    let band = max(abs(r - 0.215) - 0.022, abs(abs(q.x - 0.65) - 0.32) - 0.08);
    let tab = sd_box(q - vec3<f32>(0.65, 0.2, 0.0), vec3<f32>(0.3, 0.03, 0.2));
    res = un(res, U2(min(band, tab), 6.0));
    let full = i > w03_n + 1.5 || (i > w03_n + 0.5 && w03_c < 0.45);
    if (full) { res = w03_round(q, true, res); }
    return res;
}

fn w03_ammo(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let c = w03_c;
    // the spent case: drawn back by the bolt, kicked down through the port
    {
        let e = max(c - 0.36, 0.0) * 5.0;
        if (e < 1.6) {
            var q = p - vec3<f32>(w03_xb, -2.4 * e * e - 0.8 * e, 0.3 * e);
            let xy = rot2(3.0 * e) * q.xy;
            res = w03_round(vec3<f32>(xy.x, xy.y, q.z), false, res);
        }
    }
    // the next round: pulled down out of its link, pushed home
    if (c > 0.45) {
        let d = smoothstep(0.45, 0.55, c);
        let rx = max(-1.6, w03_xb);
        let k = smoothstep(-1.5, -0.35, rx);
        let y = mix(mix(0.85, 0.33, d), 0.0, k);
        let q = p - vec3<f32>(rx, y, 0.0);
        let xy = rot2(-0.2 * sin(PI * k)) * q.xy;
        res = w03_round(vec3<f32>(xy.x, xy.y, q.z), true, res);
    }
    // the shot: a flash at the muzzle, the big one on the beat
    let beat = fract(w03_n * 0.25) < 0.1;
    let f = exp(-c * 9.0) * select(0.55, 1.3, beat);
    if (f > 0.12) {
        let q = p - vec3<f32>(7.3 - w03_rec, 0.0, 0.0);
        let s = sector(q.yz, 5.0);
        let star = length(vec3<f32>(q.x * 0.35, s.x * 0.9, s.y * 2.2)) - 0.5 * f;
        let core = length(q * vec3<f32>(0.5, 1.0, 1.0)) - 0.35 * f;
        res = un(res, U2(min(star, core), 8.0));
    }
    return res;
}

fn w03_works(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let r = length(p.yz);
    let cut = p.z;
    // barrel and barrel extension, recoiling together
    let bx = p.x + w03_rec;
    var bar = max(r - 0.3 + bx * 0.012, abs(bx - 3.5) - 3.5);
    bar = min(bar, max(r - 0.4, abs(bx - 7.0) - 0.12));
    var ext = max(r - 0.42, abs(bx + 0.3) - 0.3);
    bar = min(bar, ext);
    var bh = max(r - 0.075, -bx + 1.3);
    bh = min(bh, max(r - 0.2, abs(bx - 0.6) - 0.6));
    bh = min(bh, max(r - 0.26, abs(bx + 0.33) - 0.33));
    // the roller recesses in the extension
    bh = min(bh, max(length(vec2<f32>(bx + 0.27, abs(p.y) - 0.31)) - 0.1, abs(p.z) - 0.14));
    bar = max(bar, -bh);
    res = un(res, U2(max(bar, cut), select(11.0, 3.0, cut > bar - 0.004)));
    // the bolt head, its rollers, the locking piece's wedge, the bolt body
    let hx = p.x - w03_xb;
    var head = max(r - 0.24, abs(hx + 0.27) - 0.27);
    head = max(head, -max(r - 0.2, -hx - 0.035));
    head = max(head, -max(abs(abs(p.y) - 0.2) - 0.1, abs(hx + 0.27) - 0.1));
    res = un(res, U2(max(head, cut - 0.08), select(7.0, 3.0, cut - 0.08 > head - 0.004)));
    let roll = max(length(vec2<f32>(hx + 0.27, abs(p.y) - w03_ry)) - 0.09, abs(p.z) - 0.13);
    res = un(res, U2(roll, 0.0));
    let wedge = sd_box(vec3<f32>(hx + 0.42 + (w03_ry - 0.22), p.y, p.z), vec3<f32>(0.18, 0.13 + (0.22 - abs(hx + 0.45)) * 0.5 - 0.1, 0.1));
    res = un(res, U2(wedge, 1.0));
    let body = sd_rbox(vec3<f32>(hx + 1.1, p.y, p.z), vec3<f32>(0.5, 0.3, 0.3), 0.04);
    res = un(res, U2(max(body, cut - 0.05), select(0.0, 3.0, cut - 0.05 > body - 0.004)));
    // the return spring behind the bolt
    let s0 = -3.85;
    let sl = (w03_xb - 1.6) - s0;
    res = un(res, U2(w03_spring(vec3<f32>(p.x - s0, p.y, p.z), sl, 10.0, 0.17, 0.03), 11.0));
    // the feed arm: pivoting over the tray, its pawl stepping the belt
    let pz = W03_PITCH * (0.5 - w03_feed + smoothstep(0.55, 0.9, w03_c));
    let piv = vec3<f32>(-2.6, 1.32, 0.0);
    let paw = vec3<f32>(-1.0, 1.32, pz);
    var arm = sd_capsule(p, piv, paw, 0.06);
    arm = min(arm, sd_cyl(p - piv, 0.12, 0.08));
    arm = min(arm, sd_box(p - paw + vec3<f32>(0.0, 0.13, 0.0), vec3<f32>(0.08, 0.13, 0.04)));
    res = un(res, U2(arm, 1.0));
    return res;
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    let bound = sd_box(p - vec3<f32>(1.8, 0.0, 0.0), vec3<f32>(6.3, 2.6, 3.4));
    if (bound > 0.3) { return U2(bound, 0.0); }
    let cut = p.z;
    // the receiver: a box, hollow, open below for the cases, the tray and
    // its cover above, the perforated jacket round the barrel
    var rc = sd_rbox(p - vec3<f32>(-1.65, 0.05, 0.0), vec3<f32>(2.45, 0.55, 0.45), 0.04);
    rc = max(rc, -sd_box(p - vec3<f32>(-1.65, 0.0, 0.0), vec3<f32>(2.35, 0.45, 0.36)));
    rc = max(rc, -sd_box(p - vec3<f32>(-1.1, -0.5, 0.0), vec3<f32>(0.6, 0.2, 0.25)));
    rc = max(rc, -sd_box(p - vec3<f32>(-1.0, 0.55, 0.0), vec3<f32>(0.9, 0.2, 0.3)));
    var jk = max(abs(length(p.yz) - 0.48) - 0.04, abs(p.x - 3.6) - 2.9);
    let hq = vec3<f32>(p.x - 0.5 * round(p.x / 0.5), sector(p.yz, 6.0));
    jk = max(jk, -max(length(hq.xz) - 0.12, abs(p.x - 3.6) - 2.6));
    rc = min(rc, jk);
    rc = min(rc, sd_rbox(p - vec3<f32>(-4.35, -0.35, 0.0), vec3<f32>(0.3, 0.75, 0.3), 0.08));
    var res = U2(max(rc, cut), select(6.0, 3.0, cut > rc - 0.004));
    // the feed tray across the top, cut too, and the cover over it
    var tray = sd_box(p - vec3<f32>(-0.8, 0.6, 0.0), vec3<f32>(1.0, 0.04, 1.4));
    tray = max(tray, -sd_box(p - vec3<f32>(-1.0, 0.6, 0.0), vec3<f32>(0.9, 0.1, 0.24)));
    res = un(res, U2(tray, 0.0));
    let cover = sd_rbox(p - vec3<f32>(-1.6, 1.42, -0.2), vec3<f32>(1.9, 0.05, 0.25), 0.03);
    res = un(res, U2(cover, 2.0));
    res = w03_works(p, res);
    res = w03_belt(p, res);
    res = w03_ammo(p, res);
    return res;
}

fn look_03() -> Look {
    w03_setup();
    let k = smoothstep(0.15, 0.9, T / max(LEN, 1.0));
    let at = mix(vec3<f32>(-1.0, 0.7, 0.0), vec3<f32>(1.4, 0.2, 0.0), k);
    let eye = at + mix(vec3<f32>(-1.6, 1.5, 2.6), vec3<f32>(-2.0, 2.6, 10.5), k);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.top = vec3<f32>(0.08, 0.085, 0.095);
    l.bottom = vec3<f32>(0.01, 0.01, 0.012);
    l.key = normalize(vec3<f32>(-0.3, 0.85, 0.6));
    l.key_col = vec3<f32>(1.0, 0.96, 0.9) * 1.4;
    return l;
}
