// Scene 08: die Drehbank. A precision lathe in macro: the three-jaw chuck
// grips a spinning bar, the tool feeds along it, a spiral chip curls off
// the cutting edge and hot sparks fly on every beat. The turned surface
// gleams, the bar stock beyond the tool is dull mill scale.

// The spindle's angle: one turn a beat.
fn s08_spin() -> f32 { return B * TAU; }
// Where the tool's edge is along the bar (x).
fn s08_feed() -> f32 { return mix(1.7, -0.4, clamp(T / max(LEN, 1.0), 0.0, 1.0)); }

// A spiral chip: a ribbon wound on a widening helix along local y.
fn s08_chip(q: vec3<f32>, len: f32, turn: f32) -> f32 {
    let along = clamp(q.y / len, 0.0, 1.0);
    let rad = 0.05 + 0.09 * along;
    let pitch = 0.075;
    let a = atan2(q.z, q.x) + turn;
    let y = q.y - pitch * a / TAU;
    let dy = y - pitch * round(y / pitch);
    let dr = length(q.xz) - rad;
    let rib = length(max(abs(vec2<f32>(dr, dy)) - vec2<f32>(0.004, 0.018), vec2<f32>(0.0))) - 0.002;
    let cap = max(-q.y, q.y - len);
    return max(rib * 0.6, cap);
}

fn map_08(p: vec3<f32>) -> vec2<f32> {
    let a = s08_spin();
    let xf = s08_feed();
    // the bed and its ways
    var r = U2(p.y + 1.25, 6.0);
    let ways = sd_rbox(vec3<f32>(p.x, p.y + 1.05, abs(p.z) - 0.55), vec3<f32>(6.0, 0.08, 0.12), 0.02);
    r = un(r, U2(ways, 7.0));
    // the headstock casting
    r = un(r, U2(sd_rbox(p - vec3<f32>(-3.2, -0.25, 0.0), vec3<f32>(1.1, 0.95, 0.9), 0.08), 3.0));

    // the spinning parts, in the spindle's frame (axis x)
    var q = p;
    let yz = rot2(a) * p.yz;
    q = vec3<f32>(p.x, yz.x, yz.y);
    let rq = length(q.yz);
    let bspin = max(rq - 1.0, abs(p.x - 0.2) - 2.4);
    if (bspin > 0.1) {
        r = un(r, U2(bspin, 0.0));
    } else {
        // the chuck body, a key hole and the scroll face
        let body = sd_cyl(vec3<f32>(rq, p.x + 1.75, 0.0), 0.92, 0.3);
        if (p.x > -1.0) {
            r = un(r, U2(p.x + 1.14, 0.0)); // the jaw screws reach x = -1.145
        } else {
            r = un(r, U2(body - 0.01, 0.0));
            r = un(r, U2(sd_cyl(vec3<f32>(rq, p.x + 2.1, 0.0), 0.7, 0.08), 6.0));
            // three stepped jaws
            let s = sector(q.yz, 3.0);
            let j1 = sd_rbox(vec3<f32>(p.x + 1.32, s.x - 0.62, s.y), vec3<f32>(0.14, 0.24, 0.1), 0.015);
            let j2 = sd_rbox(vec3<f32>(p.x + 1.22, s.x - 0.52, s.y), vec3<f32>(0.1, 0.14, 0.1), 0.015);
            r = un(r, U2(min(j1, j2), 7.0));
            // jaw screws
            r = un(r, U2(length(vec3<f32>(s.x - 0.74, s.y, p.x + 1.18)) - 0.035, 2.0));
        }
        // the bar: dull stock behind the tool, bright turned steel ahead
        let cut = smoothstep(xf - 0.015, xf + 0.015, p.x);
        let rad = mix(0.34, 0.3, cut);
        var bar = max(rq - rad, abs(p.x - 0.4) - 2.1);
        // a centre drilled in the end, a chamfer
        bar = max(bar, (p.x - 2.5) + rq * 0.7 - 0.24);
        bar = max(bar, -(length(vec2<f32>(rq, p.x - 2.5)) - 0.06));
        r = un(r, U2(bar * 0.8, select(6.0, 7.0, p.x > xf)));
    }

    // the tool post and the cross slide follow the feed
    let tp = p - vec3<f32>(xf, 0.0, 0.0);
    let btool = sd_box(tp - vec3<f32>(0.14, -0.25, 0.78), vec3<f32>(0.75, 0.8, 0.97));
    if (btool > 0.1) {
        r = un(r, U2(btool, 2.0));
    } else {
        // the tool bit: a shank with a ground edge at the bar
        var bit = sd_box(tp - vec3<f32>(0.1, -0.02, 0.81), vec3<f32>(0.07, 0.07, 0.5));
        bit = max(bit, (tp.z - 0.31) * 0.7 - (tp.x - 0.02) * 0.7 - 0.0);
        bit = max(bit, 0.31 - tp.z);
        r = un(r, U2(bit, 0.0));
        let post = sd_rbox(tp - vec3<f32>(0.14, 0.05, 1.25), vec3<f32>(0.24, 0.26, 0.24), 0.03);
        r = un(r, U2(post, 2.0));
        let screws = length(vec2<f32>(abs(tp.z - 1.25) - 0.11, tp.x - 0.14)) - 0.04;
        r = un(r, U2(max(screws, abs(tp.y - 0.4) - 0.1), 7.0));
        let slide = sd_rbox(tp - vec3<f32>(0.14, -0.4, 1.0), vec3<f32>(0.45, 0.2, 0.75), 0.03);
        r = un(r, U2(slide, 6.0));
        r = un(r, U2(sd_rbox(tp - vec3<f32>(0.14, -0.8, 0.55), vec3<f32>(0.7, 0.2, 0.7), 0.03), 3.0));
    }

    // the chip and the sparks at the edge
    let tip = vec3<f32>(xf + 0.03, 0.04, 0.3);
    let lp = p - tip;
    let bchip = length(lp) - 2.0; // the sparks fly out to 1.91
    if (bchip > 0.1) {
        r = un(r, U2(bchip, 8.0));
    } else {
        // the chip leaves up and out; it breaks off every two bars
        let ay = normalize(vec3<f32>(0.35, 1.0, 0.55));
        let ax = normalize(cross(ay, vec3<f32>(0.0, 0.0, 1.0)));
        let az = cross(ax, ay);
        let cl = vec3<f32>(dot(lp, ax), dot(lp, ay), dot(lp, az));
        let grow = fract(B / 8.0);
        let clen = 0.08 + 0.8 * grow;
        let cb = max(length(cl.xz) - 0.17, abs(cl.y - clen * 0.5) - clen * 0.5 - 0.02);
        if (cb > 0.05) {
            r = un(r, U2(cb, 5.0));
        } else {
            r = un(r, U2(s08_chip(cl, clen, -a * 0.35), select(5.0, 8.0, cl.y < 0.1)));
        }
        // sparks thrown on the beat
        let f = fract(B);
        let fall = vec3<f32>(0.0, -1.6 * f * f, 0.0);
        // every spark lies within (1.6 + h) * f <= 2.6 * f of the tip, fallen
        let sb = length(lp - fall) - 2.65 * f - 0.05;
        if (f < 0.55 && sb > 0.05) {
            r = un(r, U2(sb, 8.0));
        } else if (f < 0.55) {
            var sd = 1e9;
            for (var i = 0; i < 6; i++) {
                let fi = f32(i);
                let h = hash(vec3<f32>(fi, floor(B), 3.0));
                let v = normalize(vec3<f32>(0.4 + h, 0.6 + fract(h * 7.3) * 1.2, 0.6 + fract(h * 13.1)));
                let sp = (1.6 + h) * f;
                let pos = v * sp + vec3<f32>(0.0, -1.6 * f * f, 0.0);
                let back = v * max(sp - 0.12, 0.0) + vec3<f32>(0.0, -1.6 * f * f, 0.0);
                sd = min(sd, sd_capsule(lp, pos, back, 0.011 * (1.0 - f)));
            }
            r = un(r, U2(sd, 8.0));
        }
    }
    return r;
}

fn look_08() -> Look {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let xf = s08_feed();
    let a = mix(0.55, 0.15, k);
    let d = mix(2.4, 3.3, smoothstep(0.0, 1.0, k));
    let at = vec3<f32>(xf - 0.3, 0.2, 0.3);
    let eye = at + vec3<f32>(sin(a) * d, 2.0 + 0.4 * k, -cos(a) * d * 0.55);
    var l = look_default(eye, at);
    l.fov = 0.8;
    l.key = normalize(vec3<f32>(-0.3, 0.9, 0.5));
    l.top = vec3<f32>(0.07, 0.075, 0.085);
    return l;
}
