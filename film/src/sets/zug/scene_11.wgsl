// Scene 11: finale. The whole train runs past a fixed camera beside the
// track: a red electric locomotive and four carriages, pantograph on the
// wire, every wheel turning. It slows as the carriages go by; the last one
// leaves, the wire swings once more, and on the final downbeat all is
// still.

const Z11_CAR: f32 = 13.0;

// how far the train's nose has come: fast at first, rolling out to
// leave the picture by about 80 percent
fn z11_x() -> f32 {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let u = min(k / 0.82, 1.0);
    return -18.0 + 100.0 * (1.0 - (1.0 - u) * (1.0 - u));
}

fn z11_bogie(q: vec3<f32>, th: f32) -> vec2<f32> {
    var res = U2(sd_box(vec3<f32>(q.x, q.y - 0.75, abs(q.z) - 0.95), vec3<f32>(1.5, 0.12, 0.07)), 2.0);
    let wq = vec3<f32>(abs(q.x) - 1.0, q.y - 0.46, abs(q.z) - 0.72);
    let r = length(wq.xy);
    let xy = rot2(th) * wq.xy;
    var w = max(r - 0.46, abs(wq.z) - 0.06);
    w = max(w, -max(length(sector(xy, 5.0) - vec2<f32>(0.26, 0.0)) - 0.07, abs(wq.z) - 0.08));
    res = un(res, U2(w, 7.0));
    return res;
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.2, 6.0);
    // track, sleepers, masts and the wire
    res = un(res, U2(sd_box(vec3<f32>(0.0, p.y + 0.0, abs(p.z) - 0.75), vec3<f32>(200.0, 0.05, 0.04)), 7.0));
    let sx = (fract(p.x / 0.65) - 0.5) * 0.65;
    res = un(res, U2(sd_box(vec3<f32>(sx, p.y + 0.12, p.z), vec3<f32>(0.13, 0.05, 1.3)), 2.0));
    let nose = z11_x();
    let mx = (fract(p.x / 24.0) - 0.5) * 24.0;
    res = un(res, U2(sd_box(vec3<f32>(mx, p.y - 3.2, p.z + 2.6), vec3<f32>(0.14, 3.4, 0.14)), 6.0));
    res = un(res, U2(sd_capsule(vec3<f32>(mx, p.y, p.z), vec3<f32>(0.0, 6.0, -2.6), vec3<f32>(0.0, 5.6, 0.3), 0.05), 6.0));
    // the contact wire: lifted by the pantograph where it passes, then
    // swinging gently down after it
    let pan = nose - 7.0;
    let dpx = p.x - pan;
    let lift = 0.08 * exp(-dpx * dpx * 0.05) + 0.03 * exp(-max(-dpx, 0.0) * 0.08) * sin(dpx * 0.5 - T * 6.0) * step(dpx, 0.0) * (1.0 - smoothstep(0.85, 1.0, T / max(LEN, 1.0)));
    let wz = (abs(fract(p.x / 48.0) - 0.5) * 4.0 - 1.0) * 0.3;
    res = un(res, U2(length(vec2<f32>(p.y - 5.3 - lift, p.z - wz)) - 0.025, 5.0));
    res = un(res, U2(length(vec2<f32>(p.y - 6.0, p.z)) - 0.02, 5.0));

    // the train: locomotive (car 0) and four carriages behind it
    let tail = nose - 5.0 * Z11_CAR;
    // Outside the train's box, step no further than the box itself: a
    // bound that skipped straight to the scenery let rays leap into the
    // carriages (the stripes).
    let bx = sd_box(vec3<f32>(p.x - (nose + tail) * 0.5, p.y - 2.8, p.z), vec3<f32>((nose - tail) * 0.5 + 0.5, 2.8, 1.8));
    if (bx > 0.3) { return vec2<f32>(min(res.x, bx), res.y); }
    let rel = nose - p.x; // distance back from the nose
    let ci = clamp(floor(rel / Z11_CAR), 0.0, 4.0);
    let cx = nose - (ci + 0.5) * Z11_CAR; // this car's centre
    let q = vec3<f32>(p.x - cx, p.y, p.z);
    let len = Z11_CAR * 0.5 - 0.35;
    // the body: a rounded box, red loco, grey carriages; windows glowing warm
    var body = sd_rbox(q - vec3<f32>(0.0, 2.45, 0.0), vec3<f32>(len, 1.35, 1.4), 0.35);
    let win = sd_box(vec3<f32>((fract(q.x / 1.6) - 0.5) * 1.6, q.y - 2.9, abs(q.z) - 1.4), vec3<f32>(0.55, 0.38, 0.05));
    let isloco = ci < 0.5;
    var bm = select(13.0, 3.0, isloco);
    if (!isloco) {
        res = un(res, U2(max(win, abs(q.x) - len + 0.6), 8.0));
        body = max(body, -max(win, abs(q.x) - len + 0.6));
    } else {
        // the loco's cab windows and a slanted nose
        let cw = sd_box(vec3<f32>(abs(q.x) - len + 0.15, q.y - 3.0, q.z), vec3<f32>(0.3, 0.35, 1.1));
        res = un(res, U2(max(cw, -(abs(q.x) - len + 0.05)), 2.0));
        body = max(body, -cw);
        // a pantograph on the roof, up to the wire
        let pq = q - vec3<f32>(len - 4.0 - 3.0 + 4.0 - 0.0 - 1.0, 0.0, 0.0);
        let arm1 = sd_capsule(pq, vec3<f32>(-0.8, 3.95, 0.0), vec3<f32>(0.4, 4.7, 0.0), 0.05);
        let arm2 = sd_capsule(pq, vec3<f32>(0.4, 4.7, 0.0), vec3<f32>(-0.2, 5.25, 0.0), 0.04);
        let head = sd_box(pq - vec3<f32>(-0.2, 5.28, 0.0), vec3<f32>(0.06, 0.03, 0.8));
        res = un(res, U2(min(min(arm1, arm2), head), 0.0));
        bm = select(bm, 4.0, abs(q.y - 1.75) < 0.08);
    }
    res = un(res, U2(body, select(bm, 2.0, q.y > 3.65)));
    // the gangway bellows between cars
    res = un(res, U2(sd_box(vec3<f32>(abs(q.x) - len - 0.18, q.y - 2.4, q.z), vec3<f32>(0.18, 1.1, 0.9)), 2.0));
    // two bogies
    let th = -(nose + 18.0) / 0.46;
    res = un(res, z11_bogie(vec3<f32>(abs(q.x) - len + 2.2, q.y, q.z), th));
    return vec2<f32>(res.x * 0.7, res.y);
}

fn look_11() -> Look {
    var l = look_default(vec3<f32>(-3.0, 1.4, 9.5), vec3<f32>(1.0, 2.4, 0.0));
    l.fov = 1.1;
    l.key = normalize(vec3<f32>(-0.4, 0.7, 0.6));
    l.top = vec3<f32>(0.14, 0.13, 0.12);
    return l;
}
