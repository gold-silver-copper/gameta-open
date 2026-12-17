// Scene 04: laufwerk. A tank's running gear from the side: the drive
// sprocket's teeth mesh with the track's links, the track runs round
// sprocket, interleaved road wheels and rear idler, and the wheels ride
// over a bump on trailing swing arms whose torsion bars, across the
// cut-away hull floor, twist as they rise.

const W04_P: f32 = 0.287979;   // link pitch: 12 links round the sprocket
const W04_R: f32 = 0.55;       // sprocket and idler pitch radius
const W04_L: f32 = 3.6;        // half the run between them (50 links)
const W04_Y0: f32 = 0.62;      // their axle height
const W04_RW: f32 = 0.38;      // road wheel radius

// how far the track has run: two links a beat
fn w04_s() -> f32 { return W04_P * 2.0 * B; }

// the bump's place: it comes in at the front and runs out at the back
fn w04_xb() -> f32 { return 4.8 - (w04_s() % 9.216); }

fn w04_bell(x: f32, w: f32) -> f32 {
    let t = clamp((x - w04_xb()) / w, -1.0, 1.0);
    return 0.5 + 0.5 * cos(t * PI);
}
fn w04_lift(x: f32) -> f32 { return 0.19 * w04_bell(x, 1.1); }

// the camera (look_04's), so the links can drop small detail far away
fn w04_eye() -> vec3<f32> {
    let k = smoothstep(0.0, 1.0, T / max(LEN, 1.0));
    return vec3<f32>(mix(5.2, 1.6, k), mix(0.35, 3.3, k), mix(3.4, 4.6, k));
}

// one link in its own frame: a along the track, v outward, z across;
// f (0 near, 1 far) closes the knuckles' gaps and thickens the thin parts
// so far links read as solid shapes and don't alias into speckle
fn w04_link(a: f32, v: f32, z: f32, f: f32) -> f32 {
    let plate = sd_rbox(vec3<f32>(a, v, z), vec3<f32>(W04_P * 0.4, 0.035, 0.32), 0.012);
    // pin knuckles at the link's ends, apart where the sprocket teeth go
    let kz = abs(abs(z) - 0.12);
    let kn = max(length(vec2<f32>(abs(a) - W04_P * 0.42, v)) - mix(0.032, 0.04, f), max((0.05 - kz) * (1.0 - f) - f, abs(z) - 0.3));
    let grouser = sd_box(vec3<f32>(a, v - 0.04, z), vec3<f32>(mix(0.022, 0.045, f), mix(0.014, 0.02, f), 0.3));
    // the guide horn, inward, running between the wheel discs
    let hv = v + 0.1;
    let horn = sd_rbox(vec3<f32>(a, hv, z), vec3<f32>(0.075 - 0.25 * max(-hv, 0.0), 0.07, mix(0.03, 0.045, f)), 0.01);
    return min(min(plate, kn), min(grouser, horn));
}

fn w04_track(p: vec3<f32>) -> f32 {
    let L = W04_L; let R = W04_R;
    var u = 0.0;
    var v = 0.0;
    if (abs(p.x) <= L) {
        if (p.y < W04_Y0) {
            u = L - p.x;
            v = (W04_Y0 - R + w04_lift(p.x)) - p.y;
        } else {
            u = 3.0 * L + PI * R + p.x;
            v = p.y - (W04_Y0 + R);
        }
    } else if (p.x < -L) {
        let d = vec2<f32>(p.x + L, p.y - W04_Y0);
        let phi = atan2(d.y, d.x);
        u = 2.0 * L + R * (((-0.5 * PI - phi) % TAU + TAU) % TAU);
        v = length(d) - R;
    } else {
        let d = vec2<f32>(p.x - L, p.y - W04_Y0);
        u = 4.0 * L + PI * R + R * (0.5 * PI - atan2(d.y, d.x));
        v = length(d) - R;
    }
    let a = (fract((u - w04_s()) / W04_P) - 0.5) * W04_P;
    let f = smoothstep(3.0, 7.0, length(p - w04_eye()));
    return w04_link(a, v, p.z, f);
}

// a road wheel: centre q at the hub, axis z, z0 the disc's plane
fn w04_wheel(q: vec3<f32>, z0: f32, ang: f32) -> vec2<f32> {
    let r = length(q.xy);
    let qz = q.z - z0;
    let tyre = max(abs(r - W04_RW + 0.035) - 0.035, abs(qz) - 0.045);
    var res = U2(tyre, 2.0);
    // the dished steel disc
    let dish = abs(qz + 0.03 * (1.0 - r / W04_RW) * sign(z0)) - 0.012;
    let disc = max(dish, r - W04_RW + 0.06);
    let hub = max(r - 0.09, abs(qz) - 0.07);
    res = un(res, U2(min(disc, hub), 0.0));
    // eight bolts round the hub cap: the wheel's turning shows
    let s = sector(rot2(ang) * q.xy, 8.0);
    let bolt = sd_cyl(vec3<f32>(s.x - 0.14, qz - 0.025 * sign(z0), s.y), 0.018, 0.025);
    res = un(res, U2(bolt, 7.0));
    return res;
}

// one wheel station: wheel at x, swing arm forward to its pivot, the
// torsion bar from the pivot across the hull floor
fn w04_station(p: vec3<f32>, x: f32, z0: f32) -> vec2<f32> {
    let lift = w04_lift(x);
    let hub = vec2<f32>(x, W04_Y0 - W04_R + 0.035 + W04_RW + lift);
    let piv = vec2<f32>(x + 0.34, 0.87);
    let q = p - vec3<f32>(hub, 0.0);
    var res = U2(1e5, 0.0);
    let wb = length(q.xy) - W04_RW;
    if (wb < 0.1) {
        res = w04_wheel(q, z0, -w04_s() / W04_RW);
    } else {
        res = U2(wb, 0.0); // never step further than the wheel's rim
    }
    // the axle from the arm to the disc
    res = un(res, U2(sd_cyl(vec3<f32>(q.x, (q.z - (z0 - 0.45) * 0.5) , q.y), 0.045, abs(z0 + 0.45) * 0.5), 7.0));
    // the swing arm, its plane just outside the hull
    let ab = piv - hub;
    let h = clamp(dot(p.xy - hub, ab) / dot(ab, ab), 0.0, 1.0);
    let arm = max(length(p.xy - hub - ab * h) - 0.06 + 0.015 * h, abs(p.z + 0.46) - 0.035);
    res = un(res, U2(min(arm, sd_cyl(vec3<f32>(p.x - piv.x, p.z + 0.46, p.y - piv.y), 0.08, 0.045)), 6.0));
    // the torsion bar: fixed at the far wall, turned at the arm by the
    // arm's swing, so it twists along its length (a brass stripe shows it)
    let rest = atan2(0.87 - 0.525, 0.34);
    let tw = atan2(ab.y, ab.x) - rest;
    let zt = clamp((-p.z - 0.46) / 2.0, 0.0, 1.0);
    let bq = rot2(tw * 4.0 * (1.0 - zt)) * (p.xy - piv);
    let barz = abs(p.z + 1.48) - 1.02;
    let bar = max(length(bq) - 0.042, barz);
    res = un(res, U2(bar, 7.0));
    let stripe = max(max(length(bq) - 0.046, abs(bq.x) - 0.012), max(-bq.y, barz));
    res = un(res, U2(stripe, 1.0));
    return res;
}

fn w04_ground(x: f32) -> f32 {
    // the mound under the bump, and ruts sliding past with the ground
    let g = x + w04_s();
    return 0.19 * w04_bell(x, 0.95) - 0.005 + 0.006 * sin(g * 23.0) * sin(g * 3.1);
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    var res = un(U2(max(p.y - w04_ground(p.x), abs(p.z) - 0.9), 6.0), U2(p.y + 0.35, 2.0));
    let bound = sd_box(p - vec3<f32>(0.0, 1.05, -1.15), vec3<f32>(4.35, 1.05, 1.6));
    if (bound > res.x) { return res; }
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }

    // the track, near the stadium round sprocket and idler
    let ex = max(abs(p.x) - W04_L, 0.0);
    let sd = length(vec2<f32>(ex, max(abs(p.y - W04_Y0) - W04_R, -W04_R)));
    let zb = abs(p.z) - 0.33; // track, sprocket and idler all lie within
    if (zb > res.x) {
    } else if (zb > 0.07) {
        res = un(res, U2(zb, 6.0));
    } else {
        res = un(res, U2(w04_track(p), 6.0));
        // the drive sprocket at the front: two toothed rings on a hub
        let sq = p - vec3<f32>(W04_L, W04_Y0, 0.0);
        let sb = length(sq.xy) - 0.65;
        if (sb > 0.1) {
            res = un(res, U2(sb, 0.0));
        } else {
            let sa = w04_s() / W04_R - 5.0 * PI / 12.0;
            let ring = sd_gear(vec3<f32>(sq.x, abs(sq.z) - 0.12, sq.y), 12.0, W04_R, 0.03, sa);
            let hubd = max(length(sq.xy) - 0.3, abs(sq.z) - 0.2);
            let web = max(abs(length(sq.xy) - 0.36) - 0.06, abs(sq.z) - 0.1);
            let s = sector(rot2(sa) * sq.xy, 10.0);
            let nut = sd_cyl(vec3<f32>(s.x - 0.22, sq.z - 0.21, s.y), 0.025, 0.02);
            res = un(res, U2(ring, 0.0));
            res = un(res, U2(min(hubd, web), 2.0));
            res = un(res, U2(nut, 7.0));
        }
        // the rear idler: two plain discs
        let iq = p - vec3<f32>(-W04_L, W04_Y0, 0.0);
        let ib = length(iq.xy) - 0.51;
        if (ib > 0.1) {
            res = un(res, U2(ib, 0.0));
        } else {
            let ir = length(iq.xy);
            let idl = max(ir - (W04_R - 0.045), abs(abs(iq.z) - 0.17) - 0.05);
            let ih = max(ir - 0.12, abs(iq.z) - 0.25);
            let ia = rot2(-w04_s() / (W04_R - 0.045)) * iq.xy;
            let sp = sector(ia, 6.0);
            let hole = length(vec2<f32>(sp.x - 0.3, sp.y)) - 0.08;
            res = un(res, U2(max(idl, -hole), 0.0));
            res = un(res, U2(ih, 7.0));
        }
    }
    // the road wheels: inner row (z -0.2) and outer row (z 0.2), interleaved
    let ki = clamp(round((p.x + 2.7) / 1.2), 0.0, 4.0);
    res = un(res, w04_station(p, -2.7 + 1.2 * ki, -0.2));
    let ko = clamp(round((p.x + 2.1) / 1.2), 0.0, 4.0);
    res = un(res, w04_station(p, -2.1 + 1.2 * ko, 0.2));

    // the hull: a shell, cut away down to its floor, the cut faces red
    let hb = p - vec3<f32>(0.0, 1.37, -1.48);
    let shell = abs(sd_box(hb, vec3<f32>(3.95, 0.63, 1.1))) - 0.03;
    let cut = sd_box(p - vec3<f32>(0.9, 2.0, -1.1), vec3<f32>(3.9, 1.2, 1.32));
    let hull = max(shell, -cut);
    res = un(res, U2(hull, select(2.0, 3.0, -cut > shell - 0.004)));
    // the bars' anchor blocks on the far wall
    let ax = (fract((p.x + 2.36) / 0.6 + 0.5) - 0.5) * 0.6;
    let anc = max(sd_box(vec3<f32>(ax, p.y - 0.87, p.z + 2.47), vec3<f32>(0.08, 0.08, 0.04)), abs(p.x + 0.04) - 2.75);
    res = un(res, U2(anc, 6.0));
    return res;
}

fn look_04() -> Look {
    let k = smoothstep(0.0, 1.0, T / max(LEN, 1.0));
    // low at the sprocket, then up and along so we see into the hull
    let eye = w04_eye();
    let at = vec3<f32>(mix(2.6, -0.4, k), mix(0.6, 0.7, k), mix(0.0, -0.9, k));
    var l = look_default(eye, at);
    l.fov = mix(0.95, 1.05, k);
    l.key = normalize(vec3<f32>(0.35, 0.9, 0.6));
    l.top = vec3<f32>(0.11, 0.105, 0.1);
    l.bottom = vec3<f32>(0.03, 0.028, 0.025);
    return l;
}
