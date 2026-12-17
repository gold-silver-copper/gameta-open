// Scene 02: gasdruck. A gas-operated self-loader cut down the middle:
// the shot flashes in the chamber, the bullet passes the gas port near the
// muzzle, the gas drives the piston and the operating rod back; the bolt
// carrier's helical cam track turns the bolt and unlocks its lugs, then
// takes it back; the case flies out, the stack rises, the return spring
// drives it all home and the cam turns the bolt to lock. One cycle a
// beat; every fourth bar runs one cycle slow.
// Bore along x, the chamber's rear face at x = 0; we look from +z.

const W02_FREE: f32 = 0.35; // the carrier's free travel: the unlocking

var<private> w02_c: f32;
var<private> w02_s: f32;  // the carrier's travel
var<private> w02_xb: f32; // the bolt face
var<private> w02_a: f32;  // the bolt's turn

fn w02_setup() {
    let k = floor(BAR);
    let slow = k - 4.0 * floor(k / 4.0) > 2.5;
    let base = 4.0 * k - 3.0 * floor(k / 4.0);
    let cp = base + select(fract(BAR) * 4.0, fract(BAR), slow);
    let c = fract(cp);
    w02_c = c;
    w02_s = 1.9 * (smoothstep(0.03, 0.3, c) - smoothstep(0.42, 0.88, c));
    w02_xb = -max(w02_s - W02_FREE, 0.0);
    w02_a = 1.5707963 * clamp(w02_s / W02_FREE, 0.0, 1.0);
}

fn w02_round(q: vec3<f32>, ball: bool, res0: vec2<f32>) -> vec2<f32> {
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

fn w02_spring(q: vec3<f32>, len: f32, n: f32, R: f32, w: f32) -> f32 {
    let h = len / n;
    let t = q.x / h - atan2(q.z, q.y) / TAU;
    let f = (fract(t) - 0.5) * h;
    let d = length(vec2<f32>(length(q.yz) - R, f)) - w;
    return max(d * 0.8, abs(q.x - len * 0.5) - len * 0.5);
}

fn w02_level(L: f32) -> vec3<f32> {
    return vec3<f32>(-1.5, -0.5 - 0.27 * L, 0.0);
}

fn w02_moving(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let s = w02_s;
    let r = length(p.yz);
    let cut = p.z - 0.09;
    // the bolt: body, two lugs, the cam pin on top, turned by a
    let yz = rot2(w02_a) * p.yz;
    let q = vec3<f32>(p.x - w02_xb, yz.x, yz.y);
    let qr = length(q.yz);
    var bolt = max(qr - 0.24, abs(q.x + 0.75) - 0.75);
    bolt = max(bolt, -max(qr - 0.2, -q.x - 0.035));
    bolt = min(bolt, sd_rbox(vec3<f32>(q.x + 0.19, abs(q.y) - 0.29, q.z), vec3<f32>(0.11, 0.1, 0.11), 0.02));
    let pin = max(length(q.xz - vec2<f32>(-1.2, 0.0)) - 0.07, abs(q.y - 0.36) - 0.14);
    res = un(res, U2(max(bolt, cut), select(7.0, 1.0, cut > bolt - 0.004)));
    res = un(res, U2(pin, 1.0));
    // the carrier: a sleeve round the bolt, its helical cam track cut
    // through the wall, the hump that takes the operating rod
    let cx = p.x + 0.45 + s; // 0 at the carrier's front
    var car = max(max(r - 0.42, -(r - 0.26)), abs(cx + 1.0) - 1.0);
    car = min(car, sd_rbox(vec3<f32>(cx + 0.25, p.y - 0.55, p.z), vec3<f32>(0.4, 0.18, 0.16), 0.04));
    let v = cx + 0.75;
    let phi = atan2(-p.z, p.y);
    let want = 1.5707963 * clamp(v / W02_FREE, 0.0, 1.0);
    let track = max(abs(phi - want) * r - 0.075, abs(v - 0.17) - 0.3);
    car = max(car, -track);
    // the carrier's cut sits behind the bolt's, so the track shows
    let cc = p.z - 0.02;
    res = un(res, U2(max(car, cc), select(0.0, 4.0, cc > car - 0.004)));
    // operating rod and piston
    let rod = max(length(p.yz - vec2<f32>(0.62, 0.0)) - 0.07, abs(p.x + s - 2.1) - 2.5);
    let pis = max(length(p.yz - vec2<f32>(0.62, 0.0)) - 0.145, abs(p.x + s - 4.72) - 0.13);
    res = un(res, U2(rod, 0.0));
    res = un(res, U2(pis, 5.0));
    // the return spring on its guide, from the carrier back to the stop
    let s0 = -4.3;
    let sl = (-2.45 - s) - s0;
    res = un(res, U2(w02_spring(vec3<f32>(p.x - s0, p.y, p.z), sl, 13.0, 0.17, 0.03), 11.0));
    res = un(res, U2(max(r - 0.06, abs(p.x + 3.4) - 1.0), 7.0));
    return res;
}

fn w02_ammo(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let c = w02_c;
    let lift = smoothstep(0.3, 0.4, c);
    // the spent case, drawn back and flung up and out
    {
        let e = max(c - 0.27, 0.0) * 6.0;
        if (e < 1.5) {
            var q = p - vec3<f32>(w02_xb, 0.0, 0.0);
            q = q - vec3<f32>(0.6 * e, 3.2 * e - 2.2 * e * e, 2.4 * e);
            let xz = rot2(-4.0 * e) * q.xz;
            q = vec3<f32>(xz.x, q.y, xz.y);
            let xy = rot2(-2.5 * e) * q.xy;
            res = w02_round(vec3<f32>(xy.x, xy.y, q.z), false, res);
        }
    }
    // the next round, stripped off the stack and pushed home
    {
        let top = w02_level(1.0 - lift);
        let rx = max(top.x, w02_xb);
        let k = smoothstep(-1.4, -0.3, rx);
        var q = p - vec3<f32>(rx, mix(top.y, 0.0, k), 0.0);
        let xy = rot2(-0.25 * sin(PI * k)) * q.xy;
        res = w02_round(vec3<f32>(xy.x, xy.y, q.z), true, res);
    }
    for (var i = 2.0; i < 4.0; i += 1.0) {
        res = w02_round(p - w02_level(i - lift), true, res);
    }
    // the shot: the flash in the chamber, the bullet up the bore, the gas
    // through the port into the cylinder ahead of the piston
    if (c < 0.3) {
        let bx = 1.2 + c * 110.0;
        if (bx < 7.5) { res = un(res, U2(sd_capsule(p, vec3<f32>(bx - 0.05, 0.0, 0.0), vec3<f32>(bx + 0.3, 0.0, 0.0), 0.075), 5.0)); }
        let f = exp(-c * 14.0);
        if (f > 0.05) {
            let burn = max(max(length(p.yz) - 0.06 - 0.06 * f, abs(p.x - (1.2 + min(bx, 7.0)) * 0.5) - (min(bx, 7.0) - 1.2) * 0.5), p.z - 0.05);
            res = un(res, U2(burn, 8.0));
        }
        let g = smoothstep(0.03, 0.05, c) * exp(-max(c - 0.05, 0.0) * 18.0);
        if (g > 0.08 && bx > 5.0) {
            let port = max(length(p.xz - vec2<f32>(5.05, 0.0)) - 0.035 - 0.02 * g, abs(p.y - 0.42) - 0.38);
            let x0 = 4.85 - w02_s;
            let cyl = max(max(length(p.yz - vec2<f32>(0.62, 0.0)) - 0.13 * g, abs(p.x - (x0 + 5.2) * 0.5) - (5.2 - x0) * 0.5), p.z - 0.05);
            res = un(res, U2(min(port, cyl), 8.0));
        }
        // the muzzle flash as the bullet leaves
        let m = smoothstep(0.05, 0.06, c) * exp(-max(c - 0.06, 0.0) * 12.0);
        if (m > 0.05) {
            let mq = p - vec3<f32>(7.35, 0.0, 0.0);
            let fl = length(mq * vec3<f32>(0.6, 1.4, 1.4)) - 0.45 * m;
            res = un(res, U2(fl, 8.0));
        }
    }
    return res;
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    let bound = sd_box(p - vec3<f32>(1.5, 0.0, 0.8), vec3<f32>(6.6, 2.3, 2.4));
    if (bound > 0.3) { return U2(bound, 0.0); }
    let r = length(p.yz);
    // receiver, barrel, gas block and cylinder, magazine housing
    var rc = max(r - 0.55, abs(p.x + 1.95) - 2.65);
    rc = min(rc, max(r - 0.36 + (p.x - 0.7) * 0.012, abs(p.x - 3.6) - 3.6));
    rc = min(rc, sd_rbox(p - vec3<f32>(5.1, 0.33, 0.0), vec3<f32>(0.22, 0.6, 0.3), 0.04));
    let gc = max(length(p.yz - vec2<f32>(0.62, 0.0)) - 0.23, abs(p.x - 3.85) - 1.45);
    rc = min(rc, gc);
    rc = min(rc, sd_box(p - vec3<f32>(-0.95, -0.75, 0.0), vec3<f32>(0.95, 0.5, 0.36)));
    // the carrier's way, the locking recess, chamber and bore
    var hole = max(r - 0.44, abs(p.x + 2.4) - 2.04);
    hole = min(hole, max(r - 0.4, abs(p.x + 0.21) - 0.15));
    hole = min(hole, sd_box(p - vec3<f32>(-1.4, 0.6, 0.0), vec3<f32>(2.9, 0.3, 0.17)));
    hole = min(hole, max(r - 0.2, abs(p.x - 0.47) - 0.53));
    hole = min(hole, max(r - 0.112, abs(p.x - 1.1) - 0.2));
    hole = min(hole, r - 0.075);
    // the gas port and the cylinder's bore
    hole = min(hole, max(length(p.xz - vec2<f32>(5.05, 0.0)) - 0.035, abs(p.y - 0.42) - 0.3));
    hole = min(hole, max(length(p.yz - vec2<f32>(0.62, 0.0)) - 0.15, abs(p.x - 3.7) - 1.5));
    // the ejection port, the magazine well
    hole = min(hole, sd_box(p - vec3<f32>(-1.1, 0.6, 0.0), vec3<f32>(0.9, 0.5, 0.6)));
    var well = sd_box(p - vec3<f32>(-0.95, -0.7, 0.0), vec3<f32>(0.88, 0.6, 0.27));
    well = max(well, dot(p - vec3<f32>(-0.1, -0.25, 0.0), normalize(vec3<f32>(1.0, -0.6, 0.0))));
    hole = min(hole, well);
    rc = max(rc, -hole);
    var mag = sd_box(p - vec3<f32>(-0.95, -1.35, 0.0), vec3<f32>(0.95, 0.7, 0.36));
    mag = max(mag, -sd_box(p - vec3<f32>(-0.95, -1.25, 0.0), vec3<f32>(0.88, 0.7, 0.27)));
    let cut = p.z;
    var res = U2(max(rc, cut), select(0.0, 3.0, cut > rc - 0.004));
    res = un(res, U2(max(mag, cut), select(2.0, 3.0, cut > mag - 0.004)));
    res = w02_moving(p, res);
    res = w02_ammo(p, res);
    return res;
}

fn look_02() -> Look {
    w02_setup();
    let k = smoothstep(0.0, max(LEN, 1.0), T);
    let at = vec3<f32>(mix(3.6, 0.2, k), mix(0.2, -0.2, k), 0.0);
    let eye = at + vec3<f32>(mix(-1.5, 0.8, k), mix(2.0, 1.6, k), mix(5.2, 9.5, k));
    var l = look_default(eye, at);
    l.fov = 0.95;
    l.top = vec3<f32>(0.08, 0.085, 0.095);
    l.bottom = vec3<f32>(0.01, 0.01, 0.012);
    l.key = normalize(vec3<f32>(0.3, 0.85, 0.6));
    l.key_col = vec3<f32>(1.0, 0.96, 0.9) * 1.4;
    return l;
}
