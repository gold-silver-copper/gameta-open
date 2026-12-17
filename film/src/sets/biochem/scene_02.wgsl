// Scene 02 (replikation): the fork (s02.rs). Right of the fork the parental
// duplex; left of it two daughters, each one old strand (grey backbone)
// and one new: the leading strand (gold backbone) continuous, the lagging
// strand in Okazaki fragments (alternating copper and teal backbones). The
// helicase ring sits on the fork, the polymerases are glassy shells where
// they are adding bases now.

fn q02_ends(i: f32, y0: f32) -> array<vec3<f32>, 2> {
    let a = i * Q01_TWIST;
    let x = (i - 55.0) * Q01_RISE;
    return array<vec3<f32>, 2>(vec3<f32>(x, y0 + cos(a), sin(a)), vec3<f32>(x, y0 + cos(a + Q01_GROOVE), sin(a + Q01_GROOVE)));
}
// How far daughter pair i sits off the axis, the fork at f.
fn q02_off(i: f32, f: f32) -> f32 {
    return 1.35 * smoothstep(0.0, 6.0, f - i);
}
fn q02_x(i: f32) -> f32 { return (i - 55.0) * Q01_RISE; }

fn map_02(p: vec3<f32>) -> vec2<f32> {
    return q00_none();
}

fn look_02() -> Look {
    let xf = q02_x(D(0));
    let a = 0.5 + 0.25 * sin(T * 0.2);
    var l = q00_look(vec3<f32>(xf - 3.0 + 7.5 * sin(a) * 0.5, 2.6, 7.5 * cos(a)), vec3<f32>(xf - 2.0, 0.0, 0.0), vec3<f32>(0.03, 0.05, 0.12), vec3<f32>(0.0, 0.01, 0.02));
    l.fov = 1.1;
    return l;
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let f = D(0);
    let lead = D(1);
    let lagc = D(2);
    let xf = q02_x(f);
    let old = Q01_BB;
    let gold = vec3<f32>(1.0, 0.78, 0.3);
    let teal = vec3<f32>(0.2, 0.85, 0.8);
    let copper = vec3<f32>(0.95, 0.5, 0.3);
    // pairs within 22 of the fork
    let i0 = max(i32(f) - 24, 0);
    for (var k = 0; k < 44; k++) {
        let i = i0 + k;
        if (i >= 109) { break; }
        let fi = f32(i);
        let o = 4 + i * 4;
        let b = D(o);
        if (fi >= f) {
            let c = vec3<f32>(q02_x(fi), 0.0, 0.0);
            if (q00_near(ro, rd, c) > 1.45) { continue; }
            q01_pair(ro, rd, q02_ends(fi, 0.0), q02_ends(fi + 1.0, 0.0), b, 3.0 - b, 0.0, true, true, 0.0, old, old);
        } else {
            let y = q02_off(fi, f);
            let yn = q02_off(fi + 1.0, f);
            let ln = D(o + 1);
            let lg = D(o + 2);
            let fr = D(o + 3);
            // the lagging daughter above: old strand 1 and its new partner
            let ct = vec3<f32>(q02_x(fi), y, 0.0);
            if (q00_near(ro, rd, ct) < 1.45) {
                let e = q02_ends(fi, y);
                let n = q02_ends(fi + 1.0, yn);
                let nb = select(copper, teal, (i32(fr) & 1) == 1);
                q01_pair(ro, rd, e, n, b, lg, 0.0, true, lg >= 0.0, 0.0, old, nb);
            }
            let cb = vec3<f32>(q02_x(fi), -y, 0.0);
            if (q00_near(ro, rd, cb) < 1.45) {
                let e = q02_ends(fi, -y);
                let n = q02_ends(fi + 1.0, -yn);
                q01_pair(ro, rd, e, n, ln, 3.0 - b, 0.0, ln >= 0.0, true, 0.0, gold, old);
            }
        }
    }
    // the helicase: a ring of six round the parental duplex at the fork
    for (var j = 0; j < 6; j++) {
        let a = f32(j) * TAU / 6.0 + T * 2.0;
        let a1 = a + TAU / 6.0;
        q00_cap(ro, rd, vec3<f32>(xf + 0.45, 1.65 * cos(a), 1.65 * sin(a)), vec3<f32>(xf + 0.45, 1.65 * cos(a1), 1.65 * sin(a1)), 0.32, vec3<f32>(0.55, 0.35, 0.9), 0.1);
    }
    // the polymerases where they work, and the fresh primer's flash
    q00_ghost(ro, rd, vec3<f32>(q02_x(lead), -q02_off(lead, f), 0.0), 2.0, vec3<f32>(0.5, 0.42, 0.15));
    if (lagc >= 0.0) {
        q00_ghost(ro, rd, vec3<f32>(q02_x(lagc), q02_off(lagc, f), 0.0), 2.0, vec3<f32>(0.15, 0.4, 0.42));
    }
    q00_glow(ro, rd, vec3<f32>(xf, 0.0, 0.0), 0.6, vec3<f32>(1.0, 0.9, 0.7) * M().w * 2.0);
    return q00_end(rd, vec3<f32>(0.01, 0.02, 0.05), 0.05);
}
