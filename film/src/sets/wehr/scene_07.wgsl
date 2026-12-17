// Scene 07: ruecklauf. A field gun's recoil system, cut away. On the
// downbeat the gun fires; the barrel runs a long way back, its piston
// pushing oil past the throttling grooves of the buffer, which narrow as
// the stroke goes on so the barrel slows; the compressed recuperator
// spring then pushes it back out to battery. One shot every two bars,
// the recoil in slow motion. The split-trail carriage stands behind.

fn w07_b() -> f32 { return fract(BAR * 0.5) * 8.0; }
fn w07_recoil(b: f32) -> f32 {
    let k = 1.0 - clamp(b / 2.2, 0.0, 1.0);
    return 1.4 * (1.0 - k * k * k) * (1.0 - smoothstep(2.6, 6.8, b));
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y, 2.0);
    let bound = sd_box(p - vec3<f32>(-0.5, 1.2, -1.2), vec3<f32>(6.5, 1.3, 2.2));
    if (bound > res.x) { return res; }
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    let b = w07_b();
    let rec = w07_recoil(b);
    let cut = -p.z;

    // the barrel, recoiling along x: axis at y 1.6
    let q = p + vec3<f32>(rec, 0.0, 0.0);
    let rb = length(q.yz - vec2<f32>(1.6, 0.0));
    let zb = abs(p.z) - 0.3;
    if (zb > 0.1) {
        res = un(res, U2(zb, 0.0));
    } else {
        var bar = max(rb - mix(0.2, 0.13, clamp(q.x / 5.0, 0.0, 1.0)), max(-1.0 - q.x, q.x - 5.0));
        bar = min(bar, max(rb - 0.17, abs(q.x - 5.0) - 0.14));
        bar = min(bar, sd_rbox(q - vec3<f32>(-1.2, 1.6, 0.0), vec3<f32>(0.3, 0.26, 0.24), 0.03));
        res = un(res, U2(bar, 0.0));
        // the lug under the breech that holds the buffer and spring rods
        res = un(res, U2(sd_box(q - vec3<f32>(-0.9, 1.15, 0.0), vec3<f32>(0.1, 0.5, 0.06)), 6.0));
    }
    // the cradle: a fixed trough the barrel slides in, cut open
    var cr = max(abs(sd_box(p - vec3<f32>(1.2, 1.15, 0.0), vec3<f32>(1.75, 0.65, 0.3))) - 0.03, p.y - 1.55);
    cr = min(cr, max(abs(rb - 0.26) - 0.03, abs(p.x - 2.6) - 0.3));
    res = un(res, U2(max(cr, -cut), select(6.0, 3.0, -cut > cr - 0.004)));

    // the buffer: a cylinder of oil at y 1.15; the piston head on its rod,
    // grooves in the wall that get shallower towards the back
    let by = vec2<f32>(p.y - 1.15, p.z);
    let br = length(by);
    let px = 2.55 - rec;
    let groove = max(abs(p.z) - 0.035, 0.0) + 0.0;
    let gdep = 0.035 * smoothstep(1.1, 2.6, p.x);
    let inner = max(min(br - 0.15, max(abs(by.x) - 0.15 - gdep, groove)), abs(p.x - 1.35) - 1.3);
    let wall = max(max(br - 0.2, abs(p.x - 1.35) - 1.42), -inner);
    res = un(res, U2(max(wall, -cut), select(0.0, 3.0, -cut > wall - 0.004)));
    let head = max(br - 0.148, abs(p.x - px) - 0.08);
    let rod = max(br - 0.045, max(p.x - px, -0.95 - rec - p.x));
    let pr = max(min(head, rod), -cut);
    res = un(res, U2(pr, select(7.0, 3.0, -cut > min(head, rod) - 0.004)));
    // the oil: the back half of what the piston leaves; the moving oil
    // glows faintly where it is forced through the grooves
    let oil = max(max(inner, abs(p.x - px) - 0.081 + 0.0 * 0.0), 0.0);
    let oild = max(max(inner + 0.006, -(abs(p.x - px) - 0.082)), p.z + 0.02);
    let jet = rec * (1.0 - smoothstep(0.0, 2.2, b)) * step(b, 2.2);
    res = un(res, U2(max(oild, -cut), select(11.0, 9.0, jet > 0.3 && abs(by.x) > 0.13)));
    let _o = oil;

    // the recuperator at y 0.75: a spring between the fixed back end and
    // a plate on the rod, squeezed as the barrel runs back
    let sy = vec2<f32>(p.y - 0.72, p.z);
    let sr = length(sy);
    let sx0 = -0.25;
    let sx1 = 2.6 - rec;
    let rwall = max(max(sr - 0.24, abs(p.x - 1.35) - 1.6), -max(sr - 0.2, abs(p.x - 1.35) - 1.55));
    res = un(res, U2(max(rwall, -cut), select(6.0, 3.0, -cut > rwall - 0.004)));
    let n = 11.0;
    let pitch = (sx1 - sx0) / n;
    let th = atan2(sy.y, sy.x) / TAU;
    let uu = (p.x - sx0) / pitch - th;
    let coil = max(length(vec2<f32>(sr - 0.15, (fract(uu + 0.5) - 0.5) * pitch)) - 0.028, max(sx0 - p.x, p.x - sx1));
    res = un(res, U2(coil, 11.0));
    let plate = max(sr - 0.19, abs(p.x - sx1 - 0.03) - 0.03);
    let srod = max(sr - 0.04, max(p.x - sx1, -0.95 - rec - p.x));
    res = un(res, U2(max(min(plate, srod), -cut), 7.0));

    // the muzzle flash, on the downbeat
    let fl = 1.0 - smoothstep(0.0, 0.5, b);
    if (fl > 0.0) {
        let fq = p - vec3<f32>(5.3 - rec + 0.9 * (1.0 - fl), 1.6, 0.0);
        let fd = length(fq * vec3<f32>(0.6, 1.0, 1.0)) - 0.55 * fl * (0.8 + 0.2 * sin(fq.y * 30.0) * sin(fq.z * 27.0));
        res = un(res, U2(fd, 8.0));
    }

    // the carriage: the axle, the far wheel and the split trail
    let ax = max(length(p.xy - vec2<f32>(0.6, 0.85)) - 0.09, abs(p.z + 0.6) - 0.9);
    res = un(res, U2(ax, 6.0));
    let wq = p - vec3<f32>(0.6, 0.85, -1.5);
    let wr = length(wq.xy);
    let tyre = max(abs(wr - 0.8) - 0.06, abs(wq.z) - 0.1);
    let ws = sector(wq.xy, 12.0);
    let spoke = max(max(abs(ws.y) - 0.03, abs(wq.z) - 0.04), max(ws.x - 0.76, 0.1 - ws.x));
    res = un(res, U2(min(tyre, max(wr - 0.15, abs(wq.z) - 0.12)), 6.0));
    res = un(res, U2(spoke, 0.0));
    // two trail legs splayed back to their spades
    for (var i = 0; i < 2; i++) {
        let zs = select(0.35, -1.5, i == 1);
        let a = vec3<f32>(0.3, 0.85, -0.25);
        let e = vec3<f32>(-5.0, 0.15, zs);
        let leg = sd_capsule(p, a, e, 0.11);
        res = un(res, U2(leg, 2.0));
        res = un(res, U2(sd_box(p - e - vec3<f32>(-0.1, -0.1, 0.0), vec3<f32>(0.04, 0.25, 0.3)), 6.0));
    }
    // the cradle's trunnion bracket down to the axle
    res = un(res, U2(sd_box(p - vec3<f32>(0.6, 0.6, -0.35), vec3<f32>(0.3, 0.6, 0.06)), 2.0));
    return res;
}

fn look_07() -> Look {
    let k = smoothstep(0.0, 1.0, T / max(LEN, 1.0));
    let eye = vec3<f32>(mix(2.6, -0.6, k), mix(1.9, 1.5, k), mix(5.6, 4.6, k));
    var l = look_default(eye, vec3<f32>(mix(1.4, 0.8, k), 1.1, -0.2));
    l.fov = 1.05;
    l.key = normalize(vec3<f32>(0.3, 0.9, 0.7));
    l.top = vec3<f32>(0.1, 0.1, 0.11);
    return l;
}
