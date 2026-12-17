// Scene 04: rechenschieber. A slide rule multiplying, a problem a bar: the
// slide's 1 moves over a on the lower scale by beat one, the cursor over b
// on the slide by beat three, and under its hairline stands a times b.

const R04_L: f32 = 3.0;
var<private> r04_slide: f32;
var<private> r04_cur: f32;

fn r04_lg(x: f32) -> f32 { return log(x) / log(10.0); }

fn r04_setup() {
    var a = array<f32, 9>(2.0, 1.5, 3.0, 2.5, 4.0, 1.25, 2.0, 3.0, 3.0);
    var b = array<f32, 9>(3.0, 4.0, 3.0, 2.0, 2.0, 6.0, 4.5, 2.5, 2.5);
    let bar = i32(clamp(floor(BAR), 0.0, 7.0));
    let bb = fract(BAR) * 4.0;
    let pa = select(1.0, a[max(bar - 1, 0)], bar > 0);
    let pb = select(1.0, b[max(bar - 1, 0)], bar > 0);
    let s0 = R04_L * r04_lg(pa);
    let s1 = R04_L * r04_lg(a[bar]);
    let e1 = smoothstep(0.0, 1.0, clamp(bb, 0.0, 1.0));
    r04_slide = mix(s0, s1, e1);
    // the cursor rides with the slide, then moves to b on it
    let c0 = s0 + R04_L * r04_lg(pb);
    let c1 = s1 + R04_L * r04_lg(b[bar]);
    let e2 = smoothstep(0.0, 1.0, clamp((bb - 1.6) / 1.4, 0.0, 1.0));
    r04_cur = mix(mix(c0, s1 + (c0 - s0), e1), c1, e2);
}

// Marks of a log scale at scale position xs, `dz` from its edge: black
// ticks for the units, halves and tenths, and a digit over each unit.
fn r04_scale(xs: f32, dz: f32, flip: f32) -> bool {
    if (xs < -0.01 || xs > R04_L + 0.01 || dz < 0.0) { return false; }
    let v = pow(10.0, clamp(xs / R04_L, 0.0, 1.0));
    let n = round(v);
    if (abs(xs - R04_L * r04_lg(n)) < 0.006 && dz < 0.12) { return true; }
    let h = round(v * 2.0) * 0.5;
    if (abs(xs - R04_L * r04_lg(h)) < 0.004 && dz < 0.085) { return true; }
    if (v < 5.0) {
        let t = round(v * 10.0) * 0.1;
        if (abs(xs - R04_L * r04_lg(t)) < 0.003 && dz < 0.05) { return true; }
    }
    let fl = clamp(floor(v + 0.5), 1.0, 10.0);
    let cx = R04_L * r04_lg(fl);
    let c = vec2<f32>(xs - cx, (0.175 - dz) * flip) / 0.075;
    if (abs(c.x) < 0.4 && abs(c.y) < 0.6) {
        return r00_seg7(c, i32(fl) % 10 + select(0, 1, fl > 9.5)) < 0.0;
    }
    return false;
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.3, 2.0);
    let bb = sd_box(p - vec3<f32>(2.4, 0.0, 0.0), vec3<f32>(2.85, 0.2, 0.85));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    // the stock: upper and lower bars, a brass back joining them
    let up = sd_rbox(p - vec3<f32>(1.5, 0.0, -0.45), vec3<f32>(1.8, 0.05, 0.2), 0.01);
    let lo = sd_rbox(p - vec3<f32>(1.5, 0.0, 0.45), vec3<f32>(1.8, 0.05, 0.2), 0.01);
    let st = min(up, lo);
    var ms = 4.0;
    if (st < 0.01 && p.y > 0.04) {
        if (r04_scale(p.x, p.z - 0.25, 1.0)) { ms = 2.0; }
        if (r04_scale(p.x, -0.25 - p.z, -1.0)) { ms = 2.0; }
    }
    res = un(res, U2(st, ms));
    res = un(res, U2(sd_rbox(p - vec3<f32>(1.5, -0.08, 0.0), vec3<f32>(1.82, 0.025, 0.66), 0.01), 1.0));
    // the slide between, moved to the left by the log of a
    let sx = p.x - r04_slide;
    let sl = sd_rbox(vec3<f32>(sx - 1.5, p.y + 0.005, p.z), vec3<f32>(1.8, 0.045, 0.235), 0.008);
    var msl = 4.0;
    if (sl < 0.01 && p.y > 0.03) {
        if (r04_scale(sx, 0.235 - p.z, -1.0)) { msl = 2.0; }
        if (r04_scale(sx, p.z + 0.235, 1.0)) { msl = 3.0; }
    }
    res = un(res, U2(sl, msl));
    // the cursor: chrome end bars over both edges, a red hairline on glass
    let cq = vec3<f32>(p.x - r04_cur, p.y, p.z);
    let ends = sd_rbox(vec3<f32>(cq.x, cq.y - 0.04, abs(cq.z) - 0.7), vec3<f32>(0.2, 0.09, 0.04), 0.015);
    let rails = sd_box(vec3<f32>(abs(cq.x) - 0.19, cq.y - 0.095, cq.z), vec3<f32>(0.012, 0.01, 0.7));
    res = un(res, U2(min(ends, rails), 7.0));
    res = un(res, U2(sd_box(vec3<f32>(cq.x, cq.y - 0.085, cq.z), vec3<f32>(0.0035, 0.003, 0.68)), 3.0));
    return res;
}

fn look_04() -> Look {
    r04_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let x = mix(r04_cur, 1.5, 0.45);
    let eye = vec3<f32>(x - 0.3 + 0.6 * k, 1.9, 1.55);
    var l = r00_look(eye, vec3<f32>(x, -0.05, 0.05));
    l.fov = 0.9;
    l.key = normalize(vec3<f32>(-0.3, 0.9, 0.4));
    return l;
}
