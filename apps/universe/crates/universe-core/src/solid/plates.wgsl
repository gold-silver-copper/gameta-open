// An electron fired between two charged plates, D(0) scene units a centimetre: the plates
// from x = 0 to D(2), the negative one above at y = D(1), the positive one below at -D(1)
// (coloured while charged, D(3) = 1, the field's lines between them pointing from + to
// −); an electron gun behind x = 0; a screen at x = D(7) glowing where the electron
// struck it, y = D(9), when D(8) = 1; the electron at (D(4), D(5)) when D(6) = 1, its path
// through D(10) points D(16 + 2 i), D(17 + 2 i), all in the plane z = 0.

fn plates_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>, tmax: f32) -> f32 {
    // The closest the ray comes to segment a b, before tmax (far when it passes after).
    let ab = b - a;
    let w0 = ro - a;
    let bb = dot(rd, ab);
    let cc = dot(ab, ab);
    let dd = dot(rd, w0);
    let ee = dot(ab, w0);
    let den = max(cc - bb * bb, 1e-8);
    let sv = clamp((ee - bb * dd) / den, 0.0, 1.0);
    let q = a + ab * sv;
    let tr = dot(q - ro, rd);
    if (tr <= 0.0 || tr >= tmax) { return 1e3; }
    return length(ro + rd * tr - q);
}

fn map_plates(p: vec3<f32>) -> vec2<f32> {
    let g = D(1);
    let len = D(2);
    let on = D(3) > 0.5;
    // The plates, their stands, the floor.
    let half = vec3<f32>(len * 0.5, 0.012, 0.55);
    let top = sd_rbox(p - vec3<f32>(len * 0.5, g + 0.012, 0.0), half, 0.004);
    let bottom = sd_rbox(p - vec3<f32>(len * 0.5, -g - 0.012, 0.0), half, 0.004);
    var o = U2(top, select(13.0, 19.0, on));
    o = un(o, U2(bottom, select(13.0, 20.0, on)));
    let foot = -1.1;
    let stand = vec3<f32>(len * 0.5, (foot - g) * 0.5, -0.5);
    o = un(o, U2(sd_box(p - stand, vec3<f32>(0.02, (g - foot) * 0.5 - g, 0.02)), 0.0));
    o = un(o, U2(sd_box(p - vec3<f32>(len * 0.5, -1.12, 0.0), vec3<f32>(3.2, 0.02, 1.4)), 0.0));
    // The field's lines' heads, pointing from the positive plate to the negative.
    if (on) {
        let cx = clamp(round((p.x - len / 14.0) / (len / 7.0)), 0.0, 6.0) * (len / 7.0) + len / 14.0;
        let cz = clamp(round(p.z / 0.35), -1.0, 1.0) * 0.35;
        let q = p - vec3<f32>(cx, g * 0.35, cz);
        let cone = max(length(q.xz) - 0.028 * (1.0 - clamp(q.y / 0.07, 0.0, 1.0)), max(-q.y, q.y - 0.07));
        o = un(o, U2(cone * 0.7, 13.0));
    }
    // The gun: a tube ending at x = −0.3 units, its cathode glowing at the back.
    let gun = p - vec3<f32>(-0.75, 0.0, 0.0);
    o = un(o, U2(sd_cyl(gun.yxz, 0.11, 0.42), 0.0));
    o = un(o, U2(sd_cyl((gun + vec3<f32>(0.44, 0.0, 0.0)).yxz, 0.07, 0.02), 8.0));
    // The screen.
    o = un(o, U2(sd_box(p - vec3<f32>(D(7) + 0.02, 0.0, 0.0), vec3<f32>(0.02, 0.95, 0.75)), 14.0));
    return o;
}

fn paint_plates(p: vec3<f32>) -> vec3<f32> {
    var c = lin(INK_GREEN) * 0.03;
    if (D(8) > 0.5) {
        let d = length(vec2<f32>(p.y - D(9), p.z));
        c += lin(INK_GREEN) * (2.5 * exp(-d * d / 0.0012) + 0.4 * exp(-d * d / 0.02));
    }
    return c;
}

fn vol_plates(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var g = vec3<f32>(0.0);
    let gap = D(1);
    let len = D(2);
    // The field's lines, upright between the plates.
    if (D(3) > 0.5) {
        for (var i = 0; i < 7; i++) {
            for (var j = -1; j <= 1; j++) {
                let x = (f32(i) + 0.5) * len / 7.0;
                let z = f32(j) * 0.35;
                let d = plates_seg(ro, rd, vec3<f32>(x, -gap, z), vec3<f32>(x, gap, z), tmax);
                g += lin(INK_MUTED) * 0.25 * exp(-d * d / 0.00004);
            }
        }
    }
    // The path flown, and the electron.
    let n = i32(D(10));
    var near = 1e3;
    for (var i = 0; i < 63; i++) {
        if (i + 1 >= n) { break; }
        let a = vec3<f32>(D(16 + 2 * i), D(17 + 2 * i), 0.0);
        let b = vec3<f32>(D(18 + 2 * i), D(19 + 2 * i), 0.0);
        near = min(near, plates_seg(ro, rd, a, b, tmax));
    }
    g += lin(INK_GOLD) * (0.9 * exp(-near * near / 0.00006) + 0.15 * exp(-near * near / 0.002));
    if (D(6) > 0.5) {
        let e = plates_seg(ro, rd, vec3<f32>(D(4), D(5), 0.0), vec3<f32>(D(4) + 1e-3, D(5), 0.0), tmax);
        g += vec3<f32>(1.0, 0.9, 0.6) * (0.0009 / (e * e + 0.0004));
    }
    return vec4<f32>(g, 0.0);
}
