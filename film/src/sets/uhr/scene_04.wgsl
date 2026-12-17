// Scene 04: unruh. The balance wheel swinging one vibration a beat, its
// blued hairspring breathing: the inner end turns with the staff, the outer
// end is pinned in the stud, so the coils open and close. Under it the
// roller's impulse jewel kicks the pallet fork across at every beat.

// The balance, q relative to its staff, turned by b. Roller and jewel at
// the fork's level, the rim above, the hairspring over the arms.
fn u04_balance(q: vec3<f32>, b: f32, res0: vec2<f32>, hair: bool) -> vec2<f32> {
    var res = res0;
    let v = rot2(-b) * q.xz;
    let rr = length(v);
    // the staff and the roller with its ruby impulse pin pointing at the fork
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 0.2, 0.0), 0.022, 0.32), 7.0));
    let roll = max(sd_cyl(q - vec3<f32>(0.0, 0.06, 0.0), 0.13, 0.014), -(length(v - vec2<f32>(-0.13, 0.0)) - 0.04));
    res = un(res, U2(roll, 0.0));
    let pin = sd_cyl(vec3<f32>(v.x + U03_RR, q.y - 0.04, v.y), 0.017, 0.035);
    res = un(res, U2(pin, 3.0));
    // the rim, the two arms, eight gold timing screws
    let y = q.y - 0.22;
    let rim = sd_rbox(vec3<f32>(rr - 0.55, y, 0.0), vec3<f32>(0.035, 0.03, 1.0), 0.008);
    let s2 = sector(v, 2.0);
    let arm = sd_rbox(vec3<f32>(s2.x - 0.28, y, s2.y), vec3<f32>(0.28, 0.012, 0.03), 0.006);
    let hub = sd_cyl(vec3<f32>(v.x, y, v.y), 0.07, 0.02);
    res = un(res, U2(min(min(rim, arm), hub), 5.0));
    let s8 = sector(v, 8.0);
    let sc = vec3<f32>(s8.x - 0.6, y, s8.y).yxz;
    let screw = max(sd_cyl(sc, 0.026, 0.028), -sd_box(sc - vec3<f32>(0.0, 0.03, 0.0), vec3<f32>(0.006, 0.01, 0.03)));
    res = un(res, U2(screw, 1.0));
    if (hair) {
        // the hairspring: the inner end turns with the staff, the outer
        // end is fixed; the coils between share the twist and breathe
        let h = q.y - 0.32;
        let ri = 0.07;
        let ro = 0.4;
        let ar = length(q.xz);
        let t = clamp((ar - ri) / (ro - ri), 0.0, 1.0);
        let n = 11.0;
        let tw = b * 2.2 * (1.0 - t);
        let ang = atan2(q.z, q.x) - tw;
        let k = t * n - ang / TAU;
        let sp = (ro - ri) / (n - b * 2.2 / TAU);
        var hs = (abs(fract(k) - 0.5) * abs(sp) - 0.004) * 0.7;
        hs = max(hs, abs(h) - 0.018);
        hs = max(hs, max(ar - ro, ri - ar));
        res = un(res, U2(hs, 11.0));
        // the collet on the staff
        res = un(res, U2(sd_cyl(vec3<f32>(q.x, h, q.z), 0.05, 0.018), 7.0));
    }
    return res;
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    // the balance cock above (out of the frame), the plate below, perlage
    var res = U2(p.y + 0.12 + u03_perlage(p.xz), 0.0);
    if (p.y > 0.7) { return un(res, U2(p.y - 0.6, 0.0)); }
    // the stud holding the spring's outer end and the regulator's pins
    let sq = p - vec3<f32>(U03_BX + 0.4, 0.32, 0.0);
    res = un(res, U2(sd_rbox(sq, vec3<f32>(0.04, 0.05, 0.04), 0.01), 11.0));
    res = un(res, U2(sd_cyl(sq - vec3<f32>(-0.01, 0.1, 0.0), 0.012, 0.1), 7.0));
    res = u03_esc_all(p, res, true);
    return res;
}

fn look_04() -> Look {
    u03_time(B);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.8, 0.6, k);
    let r = mix(1.6, 2.1, smoothstep(0.0, 1.0, k));
    let at = vec3<f32>(U03_BX - 0.15 * k, 0.15, 0.0);
    let eye = at + vec3<f32>(sin(a) * r * 0.6, r * 0.95, -cos(a) * r * 0.6);
    var l = look_default(eye, at);
    l.fov = 0.8;
    l.top = vec3<f32>(0.06, 0.07, 0.09);
    l.bottom = vec3<f32>(0.005, 0.006, 0.01);
    l.key = normalize(vec3<f32>(0.5, 0.9, -0.3));
    l.key_col = vec3<f32>(1.0, 0.95, 0.88) * 1.15;
    return l;
}
