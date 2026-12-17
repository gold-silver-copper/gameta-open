// Scene 06: keilverschluss. A tank gun's sliding vertical wedge breech,
// cut open along the bore. One cycle a bar: fire on the downbeat (the
// shot leaves, hot gas fills the bore), the barrel and breech ring recoil
// in the fixed cradle; on run-out the crank's roller meets the cradle's
// cam, the crank turns and pulls the wedge down, the wedge kicks the
// extractors and they throw the spent case out of the back; a new round
// slides in and the wedge rises to seal it.

fn w06_b() -> f32 { return fract(BAR) * 4.0; }
fn w06_recoil(b: f32) -> f32 { return 0.42 * (smoothstep(0.0, 0.07, b) - smoothstep(0.2, 1.3, b)); }

// The crank lever's roller and the cam. The crank turns about W06_PIV (in the
// recoiling frame); its lever (W06_LR long) carries the roller, whose angle is
// the arm's angle minus 1.7. Closed, the arm's angle is W06_PHC; open, it is 0.
// The cam's face stands where the open roller sits at rest, so on run-out the
// cam holds the roller back while the barrel runs forward: that turns the
// crank and pulls the wedge down. A pawl lets the closing spring lift the
// wedge without the lever, which springs back once recoil takes it clear.
const W06_PIV: vec2<f32> = vec2<f32>(-1.15, -0.53);
const W06_LR: f32 = 0.38;
const W06_RR: f32 = 0.055;
const W06_PHC: f32 = 0.5986; // asin(0.48 / 0.85)

// the cam face's x (world), touching the open roller at rest
fn w06_face() -> f32 { return W06_PIV.x + W06_LR * cos(-1.7) + W06_RR; }

// the roller lever's angle this beat
fn w06_lever(b: f32, rec: f32) -> f32 {
    let tc = W06_PHC - 1.7;
    if (b < 0.6) { return mix(-1.7, tc, smoothstep(0.07, 0.5, b)); }
    if (b >= 3.0) { return -1.7; }
    // on the cam: the roller's centre stays a roller radius off its face
    let c = (w06_face() - W06_RR - W06_PIV.x + rec) / W06_LR;
    return min(tc, -acos(clamp(c, -1.0, 1.0)));
}

// the wedge's travel (0 shut, 1 open): the crank while the cam drives it,
// then the closing spring
fn w06_open(b: f32, rec: f32) -> f32 {
    if (b >= 3.0) { return 1.0 - smoothstep(3.0, 3.35, b); }
    if (b < 0.6) { return 0.0; }
    let phi = w06_lever(b, rec) + 1.7;
    return clamp((0.48 - 0.85 * sin(phi)) / 0.48, 0.0, 1.0);
}

// a round: base at the origin, along +x; with or without its shot
fn w06_case(q: vec3<f32>, shot: bool) -> vec2<f32> {
    let r = length(q.yz);
    let rad = mix(0.15, 0.125, smoothstep(0.82, 0.9, q.x));
    let body = max(max(r - rad, -q.x + 0.03), q.x - 1.02);
    let rim = max(max(r - 0.18, abs(q.x - 0.015) - 0.015), -(r - 0.03 + 0.0) * 0.0 - 1.0);
    var res = U2(min(body, rim), 1.0);
    res = un(res, U2(max(r - 0.04, abs(q.x + 0.002) - 0.006), 5.0));
    if (shot) {
        let sx = q.x - 1.0;
        let nose = r - 0.122 * clamp(1.0 - pow(max(sx - 0.25, 0.0) / 0.45, 2.0), 0.0, 1.0);
        let proj = max(nose, max(-sx, sx - 0.7));
        res = un(res, U2(proj, 0.0));
        res = un(res, U2(max(r - 0.128, abs(sx - 0.12) - 0.03), 5.0));
    }
    return res;
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.6, 2.0);
    let bound = sd_box(p - vec3<f32>(0.0, -0.3, 0.0), vec3<f32>(4.5, 1.3, 0.9));
    if (bound > res.x) { return res; }
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    let b = w06_b();
    let rec = w06_recoil(b);
    let op = w06_open(b, rec);
    // the breech frame: everything that recoils
    let q = p + vec3<f32>(rec, 0.0, 0.0);
    // the cut: the near half (z > 0) of ring, barrel and cradle is gone
    let cut = -p.z;
    let rb = length(q.yz);

    // the breech ring with its vertical mortise and the bore
    var ring = sd_rbox(q - vec3<f32>(-0.2, -0.2, 0.0), vec3<f32>(0.42, 0.62, 0.5), 0.04);
    ring = max(ring, -sd_box(q - vec3<f32>(-0.27, -0.3, 0.0), vec3<f32>(0.18, 1.0, 0.39)));
    ring = max(ring, -(rb - 0.16));
    // the barrel
    var bar = max(rb - mix(0.34, 0.27, clamp((q.x - 0.2) / 4.0, 0.0, 1.0)), max(0.2 - q.x, q.x - 5.0));
    bar = max(bar, -(rb - 0.155));
    let rg = min(ring, bar);
    res = un(res, U2(max(rg, -cut), select(0.0, 3.0, -cut > rg - 0.004)));

    // the fixed cradle round the barrel, cut the same way
    var cr = max(abs(length(p.yz) - 0.42) - 0.05, abs(p.x - 1.7) - 1.3);
    cr = min(cr, sd_box(p - vec3<f32>(1.7, -0.6, 0.0), vec3<f32>(1.3, 0.16, 0.3)));
    res = un(res, U2(max(cr, -cut), select(6.0, 3.0, -cut > cr - 0.004)));
    // the cam on the cradle's flank: an arm from the cradle and the block
    // whose rear face the crank roller meets on run-out
    let cf = w06_face();
    let cam = sd_rbox(p - vec3<f32>(cf + 0.1, -0.88, 0.62), vec3<f32>(0.1, 0.09, 0.04), 0.015);
    let camarm = sd_box(p - vec3<f32>(-0.61, -0.95, 0.62), vec3<f32>(0.39, 0.06, 0.04));
    res = un(res, U2(min(min(cam, camarm), sd_box(p - vec3<f32>(-0.2, -0.85, 0.62), vec3<f32>(0.05, 0.12, 0.04))), 6.0));

    // the wedge: up seals the bore, down clears it; its front face slants
    let wy = -0.48 * op;
    let wq = q - vec3<f32>(-0.27, wy, 0.0);
    var wedge = sd_rbox(wq, vec3<f32>(0.17 + 0.03 * wq.y / 0.3, 0.3, 0.37), 0.02);
    // the firing pin hole and the loading groove on top
    wedge = max(wedge, -max(length(wq.yz) - 0.03, wq.x - 0.2));
    wedge = max(wedge, -(length(vec2<f32>(wq.y - 0.36, wq.z)) - 0.16));
    // the side lug and its slot for the crank pin
    let lug = max(sd_box(wq - vec3<f32>(-0.17, -0.05, 0.42), vec3<f32>(0.2, 0.08, 0.05)), -sd_box(wq - vec3<f32>(-0.17, -0.05, 0.47), vec3<f32>(0.17, 0.03, 0.04)));
    res = un(res, U2(min(wedge, lug), 7.0));
    // the firing pin inside the wedge: snaps forward on the downbeat
    let fp = sd_cyl(vec3<f32>(wq.y, wq.x + 0.05 - 0.04 * (1.0 - smoothstep(0.0, 0.2, b)), wq.z), 0.025, 0.14);
    res = un(res, U2(fp, 1.0));

    // the crank: shaft behind the ring, its arm's pin in the wedge's slot
    let piv = vec2<f32>(-1.15, -0.53);
    let tipy = wy - 0.05;
    let phi = asin(clamp((tipy - piv.y) / 0.85, -1.0, 1.0));
    let tip = piv + 0.85 * vec2<f32>(cos(phi), sin(phi));
    let armd = max(sd_capsule(vec3<f32>(q.xy, 0.0), vec3<f32>(piv, 0.0), vec3<f32>(tip, 0.0), 0.04), abs(q.z - 0.54) - 0.025);
    let pin = sd_cyl(vec3<f32>(q.x - tip.x, q.z - 0.5, q.y - tip.y), 0.028, 0.06);
    let shaft = sd_cyl(vec3<f32>(q.x - piv.x, q.z - 0.3, q.y - piv.y), 0.06, 0.3);
    let bracket = sd_box(q - vec3<f32>(-0.85, -0.53, 0.0), vec3<f32>(0.25, 0.08, 0.3));
    // the crank's own lever down to its roller
    let th = w06_lever(b, rec);
    let rl = piv + W06_LR * vec2<f32>(cos(th), sin(th));
    let lever = max(sd_capsule(vec3<f32>(q.xy, 0.0), vec3<f32>(piv, 0.0), vec3<f32>(rl, 0.0), 0.035), abs(q.z - 0.62) - 0.025);
    let roller = sd_cyl(vec3<f32>(q.x - rl.x, q.z - 0.62, q.y - rl.y), W06_RR, 0.045);
    res = un(res, U2(min(min(armd, lever), min(shaft, bracket)), 0.0));
    res = un(res, U2(min(pin, roller), 7.0));

    // the extractors either side of the bore: kicked back by the falling wedge
    let kick = 0.55 * (smoothstep(1.18, 1.3, b) - smoothstep(1.5, 2.4, b));
    let ep = rot2(kick) * (q.xy - vec2<f32>(-0.07, -0.3));
    let ez = abs(q.z) - 0.2;
    let ext = min(sd_box(vec3<f32>(ep.x, ep.y - 0.16, ez), vec3<f32>(0.025, 0.18, 0.025)), sd_box(vec3<f32>(ep.x + 0.05, ep.y - 0.3, ez), vec3<f32>(0.05, 0.03, 0.025)));
    res = un(res, U2(ext, 7.0));

    // the round: loaded on beat 2, fired on the downbeat, the case thrown out at 1.25
    let rzb = abs(p.z) - 0.19;
    if (rzb > 0.06) {
        res = un(res, U2(rzb, 1.0));
    } else {
        if (b >= 2.0) {
            let ld = -2.6 * (1.0 - smoothstep(2.0, 2.9, b));
            res = un(res, w06_case(q - vec3<f32>(-0.1 + ld, 0.0, 0.0), true));
        } else if (b < 1.25) {
            res = un(res, w06_case(q - vec3<f32>(-0.1, 0.0, 0.0), false));
        } else {
            let e = b - 1.25;
            let cq = p - vec3<f32>(-0.1 - 3.2 * e - 3.0 * e * e, -2.2 * e * e, 0.0);
            let cr2 = vec3<f32>(rot2(-e * 2.5) * cq.xy, cq.z);
            res = un(res, w06_case(cr2, false));
        }
    }
    // the shot leaving and the hot gas behind it
    if (b < 0.5) {
        let sx = 0.9 + b * 30.0;
        let fade = 1.0 - smoothstep(0.0, 0.45, b);
        let gas = sd_capsule(q, vec3<f32>(0.95, 0.0, 0.0), vec3<f32>(min(sx, 5.2), 0.0, 0.0), 0.15 * fade + 0.003);
        res = un(res, U2(gas, 8.0));
        if (sx < 5.0) { res = un(res, U2(sd_capsule(q, vec3<f32>(sx, 0.0, 0.0), vec3<f32>(sx + 0.45, 0.0, 0.0), 0.12), 0.0)); }
    }
    return res;
}

fn look_06() -> Look {
    let k = smoothstep(0.0, 1.0, T / max(LEN, 1.0));
    let eye = vec3<f32>(mix(-2.0, -1.2, k), mix(0.8, 0.45, k), mix(2.2, 1.9, k));
    var l = look_default(eye, vec3<f32>(mix(0.1, -0.3, k), -0.25, 0.0));
    l.fov = 0.95;
    l.key = normalize(vec3<f32>(-0.3, 0.9, 0.7));
    l.top = vec3<f32>(0.1, 0.1, 0.11);
    return l;
}
