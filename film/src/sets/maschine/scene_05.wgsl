// Scene 05: the driving gear of a big steam locomotive. Three coupled
// wheels, side rods, the main rod to the crosshead, Walschaerts valve gear,
// steam from the cylinder cocks on every beat. The track runs past.

fn s05_th() -> f32 { return B * TAU / 4.0; }

fn s05_wheel(q0: vec3<f32>, th: f32) -> vec2<f32> {
    // q0: wheel centre at origin, axis z
    let r = length(q0.xy);
    if (r > 1.15 || abs(q0.z - 0.55) > 0.3) { return U2(max(r - 1.1, abs(q0.z - 0.55) - 0.25), 3.0); }
    let xy = rot2(th) * q0.xy;
    let q = vec3<f32>(xy, q0.z);
    // steel tyre with flange, red centre
    let tyre = max(abs(r - 0.98) - 0.08, abs(q.z - 0.55) - 0.1);
    let flange = max(abs(r - 1.04) - 0.04, abs(q.z - 0.42) - 0.03);
    var res = U2(min(tyre, flange), 0.0);
    let rim = max(abs(r - 0.86) - 0.05, abs(q.z - 0.55) - 0.07);
    let s = sector(xy, 16.0);
    let spoke = max(max(abs(s.y) - 0.035 - 0.02 * (0.9 - s.x), abs(q.z - 0.55) - 0.045), max(0.2 - s.x, s.x - 0.88));
    let hub = sd_cyl(q.xzy - vec3<f32>(0.0, 0.55, 0.0), 0.24, 0.09);
    // the counterweight: a crescent opposite the crank pin
    let cw = max(max(r - 0.84, 0.35 - r), max(-xy.x - 0.0 + 0.15, abs(q.z - 0.55) - 0.06));
    var red = min(min(rim, spoke), min(hub, cw));
    res = un(res, U2(red, 3.0));
    // crank boss and pin at +x of the turned frame
    let boss = sd_cyl(vec3<f32>(xy.x + 0.45, q.z - 0.66, xy.y), 0.13, 0.05);
    res = un(res, U2(boss, 3.0));
    res = un(res, U2(sd_cyl(vec3<f32>(xy.x, q.z - 0.62, xy.y), 0.09, 0.08), 7.0));
    return res;
}

fn s05_rod(p: vec3<f32>, a: vec2<f32>, b: vec2<f32>, z: f32, w: f32) -> f32 {
    let d = b - a;
    let l = length(d);
    let dir = d / l;
    let q = p.xy - a;
    let lx = dot(q, dir);
    let ly = dot(q, vec2<f32>(-dir.y, dir.x));
    let taper = w * (1.0 - 0.25 * sin(clamp(lx / l, 0.0, 1.0) * PI));
    var r = sd_box(vec3<f32>(lx - 0.5 * l, ly, p.z - z), vec3<f32>(0.5 * l, taper, 0.035));
    r = min(r, sd_cyl(vec3<f32>(q.x, p.z - z, q.y), w * 1.7, 0.045));
    r = min(r, sd_cyl(vec3<f32>(p.x - b.x, p.z - z, p.y - b.y), w * 1.7, 0.045));
    return r;
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    let th = s05_th();
    // rails and sleepers, moving past at the wheels' rolling speed
    let run = th * 1.0;
    var res = U2(p.y + 0.15, 6.0);
    let rail = sd_box(vec3<f32>(0.0, p.y + 0.0, p.z - 0.42), vec3<f32>(40.0, 0.06, 0.06));
    res = un(res, U2(min(rail, sd_box(vec3<f32>(0.0, p.y + 0.09, p.z - 0.42), vec3<f32>(40.0, 0.03, 0.12))), 7.0));
    let sx = (fract((p.x + run) / 1.1) - 0.5) * 1.1;
    res = un(res, U2(sd_box(vec3<f32>(sx, p.y + 0.12, p.z), vec3<f32>(0.22, 0.05, 1.4)), 2.0));

    let bound = sd_box(p - vec3<f32>(1.0, 2.4, 0.4), vec3<f32>(9.0, 2.3, 2.0));
    if (bound > res.x) { return res; }
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }

    // frame, running board and boiler: black enamel
    var body = sd_box(p - vec3<f32>(1.2, 1.25, 0.15), vec3<f32>(5.6, 0.32, 0.12));
    body = min(body, sd_box(p - vec3<f32>(1.2, 2.25, 0.4), vec3<f32>(6.0, 0.04, 0.95)));
    body = min(body, sd_cyl(vec3<f32>(p.y - 3.25, p.x - 1.0, p.z + 0.4), 1.0, 5.8));
    // boiler bands in brass
    let band = max(sd_cyl(vec3<f32>(p.y - 3.25, p.x - 1.0, p.z + 0.4), 1.02, 5.8), abs((fract((p.x - 1.0) / 1.6) - 0.5) * 1.6) - 0.04);
    res = un(res, U2(body, 2.0));
    res = un(res, U2(band, 1.0));

    // the cylinder and valve chest, front at x 6.2
    let cyl = sd_cyl(vec3<f32>(p.y - 1.15, p.x - 5.9, p.z - 0.85), 0.5, 0.75);
    let chest = sd_rbox(p - vec3<f32>(5.9, 1.95, 0.85), vec3<f32>(0.7, 0.28, 0.32), 0.05);
    res = un(res, U2(min(cyl, chest), 2.0));
    let cover = sd_cyl(vec3<f32>(p.y - 1.15, abs(p.x - 5.9) - 0.76, p.z - 0.85), 0.54, 0.04);
    res = un(res, U2(cover, 7.0));

    // the wheels
    let xs = array<f32, 3>(-2.2, 0.0, 2.2);
    for (var i = 0; i < 3; i++) {
        res = un(res, s05_wheel(p - vec3<f32>(xs[i], 1.0, 0.0), th));
    }
    // crank pins (wheel frame +x turned by th)
    let cr = vec2<f32>(cos(th), -sin(th)) * -0.45;
    let pins = cr + vec2<f32>(0.0, 1.0);
    // side rod: coupling all three pins
    let side = s05_rod(p, vec2<f32>(-2.2, 0.0) + pins, vec2<f32>(2.2, 0.0) + pins, 0.76, 0.07);
    res = un(res, U2(side, 0.0));
    // main rod from the middle pin to the crosshead
    let L = 3.6;
    let xc = pins.x + sqrt(L * L - (pins.y - 1.15) * (pins.y - 1.15));
    let ch = vec2<f32>(xc, 1.15);
    res = un(res, U2(s05_rod(p, pins, ch, 0.88, 0.085), 7.0));
    // crosshead in its guides, piston rod into the cylinder
    res = un(res, U2(sd_box(p - vec3<f32>(xc, 1.15, 0.86), vec3<f32>(0.22, 0.15, 0.08)), 0.0));
    let guides = sd_box(vec3<f32>(p.x - 3.95, abs(p.y - 1.15) - 0.2, p.z - 0.86), vec3<f32>(1.25, 0.04, 0.06));
    res = un(res, U2(guides, 7.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y - 1.15, p.x - (xc + 2.0) * 0.5 - 0.05, p.z - 0.86), 0.05, (5.2 - xc) * 0.5), 7.0));

    // Walschaerts gear: return crank, eccentric rod, expansion link,
    // radius rod, combination lever and union link
    let rc = pins + vec2<f32>(sin(th), cos(th)) * 0.32 * vec2<f32>(-1.0, 1.0) * 0.0 + vec2<f32>(-sin(th + 1.2), -cos(th + 1.2)) * 0.25;
    res = un(res, U2(s05_rod(p, pins, rc, 0.98, 0.04), 0.0));
    let lk = vec2<f32>(2.9, 2.0);
    let phi = 0.35 * sin(th + 1.6);
    let foot = lk + vec2<f32>(sin(phi), -cos(phi)) * 0.42;
    res = un(res, U2(s05_rod(p, rc, foot, 1.02, 0.04), 0.0));
    // the link: a curved slot (an arc), shown as two bars
    let lq = rot2(-phi) * (p.xy - lk);
    res = un(res, U2(sd_box(vec3<f32>(lq.x, lq.y, p.z - 1.02), vec3<f32>(0.07, 0.46, 0.05)), 6.0));
    let blk = lk + vec2<f32>(sin(phi), -cos(phi)) * -0.25;
    let topl = vec2<f32>(xc + 0.2 + 0.0, 1.95);
    let comb_top = vec2<f32>(5.0 + 0.25 * sin(th + 1.6) * 0.5 + (xc - 4.0) * 0.12, 1.98);
    res = un(res, U2(s05_rod(p, blk, comb_top, 1.06, 0.04), 0.0));
    let comb_bot = vec2<f32>(xc + 0.05, 0.85);
    res = un(res, U2(s05_rod(p, comb_bot, comb_top, 1.1, 0.04), 7.0));
    res = un(res, U2(s05_rod(p, vec2<f32>(xc, 1.0), comb_bot, 1.0, 0.03), 0.0));

    // steam: soft puffs from the cylinder cocks on every beat
    let ph = fract(B);
    let grow = smoothstep(0.0, 0.6, ph);
    let sp = p - vec3<f32>(6.1 + ph * 2.2, 0.7 + ph * 0.8, 1.0 + ph * 0.6);
    let wob = sin(p.x * 7.0 + B) * sin(p.y * 6.0) * sin(p.z * 8.0 + B * 2.0) * 0.025;
    let puff = length(sp * vec3<f32>(0.7, 1.0, 1.0)) - (0.2 + 0.8 * grow) * (1.0 - smoothstep(0.75, 1.0, ph)) + wob;
    let sp2 = p - vec3<f32>(5.6 - ph * 1.6, 0.6 + ph * 0.7, 1.1 + ph * 0.5);
    let puff2 = length(sp2) - 0.55 * grow * (1.0 - smoothstep(0.7, 1.0, ph)) + wob;
    res = un(res, U2(smin(puff, puff2, 0.3), 4.0));
    return res;
}

fn look_05() -> Look {
    let k = T / max(LEN, 1.0);
    let ex = mix(-3.5, 5.5, smoothstep(0.0, 1.0, k));
    let eye = vec3<f32>(ex, 0.45, 5.2 - 1.0 * sin(k * PI));
    var l = look_default(eye, vec3<f32>(ex * 0.6 + 1.2, 1.3, 0.4));
    l.fov = 1.05;
    l.key = normalize(vec3<f32>(-0.4, 0.8, 0.8));
    l.top = vec3<f32>(0.09, 0.085, 0.08);
    return l;
}
