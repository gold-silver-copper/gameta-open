// Scene 04: the differential, cut away. Ring gear and pinion drive the
// carrier; the spider gears on its cross pin roll between the side gears
// whenever the car turns, so the half-shafts run at different speeds.

// A bevel gear: axis y, its cone's apex at the origin, teeth on the cone
// between axial distances d - w and d, pitch radius k * y (k = tan of the
// pitch angle). Worked in cone coordinates: L along the pitch cone's
// generatrix, h normal to it; the tooth profile shrinks toward the apex, so
// every tooth is a clean wedge, and a blank of root depth carries them.
fn s04_bevel(q: vec3<f32>, n: f32, k: f32, d: f32, w: f32, a: f32) -> f32 {
    let sec = sqrt(1.0 + k * k);
    let sa = k / sec;            // sin of the pitch angle
    let ca = 1.0 / sec;          // cos
    let l0 = d * sec;            // the outer cone distance
    let wl = w * sec;            // the face width along the cone
    let m0 = 2.0 * k * d / n;    // the module at the outer end
    let sc = sector(rot2(a) * q.xz, n);
    let l = sc.x * sa + q.y * ca;
    let h = sc.x * ca - q.y * sa;
    let s = clamp(l / l0, 0.3, 1.0);
    let m = m0 * s;
    // the arc across the tooth, measured on the pitch cone
    let arc = sc.y * clamp(l * sa / max(sc.x, 1e-4), 0.0, 1.5);
    let tw = mix(0.6, 0.3, clamp((h + m) / (2.0 * m), 0.0, 1.0)) * m;
    let tooth = max(abs(arc) - tw, abs(h) - m);
    let body = max(min(h + 0.9 * m, tooth), -h - 3.0 * m0);
    return max(body, abs(l - (l0 - 0.5 * wl)) - 0.5 * wl) * 0.85;
}

fn s04_turn() -> f32 {
    // the car takes a left, then a right bend: the shafts' difference
    return 2.2 * sin(BAR * PI / 4.0) * smoothstep(0.5, 2.0, BAR);
}

fn s04_shaft(q: vec3<f32>, a: f32) -> vec2<f32> {
    // q: x along the shaft outward from 0.55
    var r = U2(sd_cyl(q.yxz - vec3<f32>(0.0, 2.3, 0.0), 0.16, 1.75), 0.0);
    let yz = rot2(a) * q.yz;
    // splines and a keyed flange with bolts, so its turning shows
    let fl = sd_cyl(vec3<f32>(yz.x, q.x - 3.9, yz.y), 0.55, 0.06);
    let bolts = sd_cyl(vec3<f32>(sector(yz, 6.0).x - 0.42, q.x - 3.97, sector(yz, 6.0).y), 0.05, 0.05);
    r = un(r, U2(min(fl, bolts), 7.0));
    let key = sd_box(vec3<f32>(q.x - 2.0, yz.x - 0.16, yz.y), vec3<f32>(1.2, 0.03, 0.03));
    r = un(r, U2(key, 1.0));
    return r;
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    let c = B * TAU / 8.0;           // carrier and ring gear
    let d = s04_turn();              // differential
    var res = U2(p.y + 2.4, 2.0);
    let bound = sd_box(p - vec3<f32>(0.0, 0.0, 0.6), vec3<f32>(4.7, 2.2, 2.8));
    if (bound > res.x) { return res; }
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }

    // half shafts
    res = un(res, s04_shaft(vec3<f32>(p.x - 0.55, p.y, p.z), c + d));
    res = un(res, s04_shaft(vec3<f32>(-p.x - 0.55, p.y, -p.z), -(c - d)));

    // the housing's bound: its shell and the pinion's neck
    let hbound = min(length(p * vec3<f32>(0.8, 1.0, 1.0)) - 2.3, sd_cyl(vec3<f32>(p.x + 0.45, p.z - 2.4, p.y), 0.8, 0.9));
    if (hbound > res.x) { return res; }

    // the housing: cast iron, a quarter cut away, the cut faces red
    let hp = p - vec3<f32>(-0.3, 0.0, 0.0);
    let shell = abs(length(hp * vec3<f32>(0.85, 1.0, 1.0)) - 2.05) - 0.07;
    let neckp = vec3<f32>(p.x + 0.45, p.z - 2.4, p.y);
    let neck = max(abs(length(neckp.xz) - 0.62) - 0.06, abs(neckp.y) - 0.7);
    var house = smin(shell, neck, 0.15);
    let cut = sd_box(p - vec3<f32>(1.3, 2.0, 2.6), vec3<f32>(2.6, 2.0, 2.6));
    let tubes = max(abs(length(p.yz) - 0.3) - 0.05, -(abs(p.x) - 1.6));
    house = max(house, -sd_cyl(p.yxz, 0.24, 3.0));
    house = min(house, max(tubes, abs(p.x) - 2.6));
    let hd = max(house, -cut);
    res = un(res, U2(hd, select(6.0, 3.0, -cut > house - 0.004)));

    if (length(p - vec3<f32>(-0.4, 0.0, 0.0)) - 2.05 > res.x && sd_capsule(p, vec3<f32>(-0.45, 0.0, 1.3), vec3<f32>(-0.45, 0.0, 3.3), 0.7) > res.x) { return res; }

    // ring gear: axis x, teeth facing +x, apex shared with the pinion
    let rq = vec3<f32>(p.y, p.x + 0.444, p.z);
    let rqr = vec3<f32>(rq.x, -rq.y, rq.z);
    var ring = s04_bevel(vec3<f32>(rq.x, 0.444 + (-0.9 - p.x) + 0.444 - 0.444, rq.z), 36.0, 3.6, 0.49, 0.1, c);
    ring = min(ring, max(sd_cyl(vec3<f32>(p.y, p.x + 1.0, p.z), 1.45, 0.07), -sd_cyl(vec3<f32>(p.y, p.x + 1.0, p.z), 0.9, 0.2)));
    res = un(res, U2(ring, 1.0));
    // the bolt circle that holds the ring to the carrier
    let ryz = rot2(c) * p.yz;
    let rs = sector(ryz, 12.0);
    res = un(res, U2(sd_cyl(vec3<f32>(rs.x - 1.15, p.x + 1.1, rs.y), 0.06, 0.06), 7.0));

    // pinion: axis z, apex at (-0.444, 0, 0), teeth near z = 1.6
    let pq = vec3<f32>(p.x + 0.456, p.z, p.y);
    let pin = s04_bevel(pq, 10.0, 1.0 / 3.6, 1.75, 0.32, -c * 3.6 + PI / 10.0);
    let pshaft = sd_cyl(pq - vec3<f32>(0.0, 2.5, 0.0), 0.17, 0.75);
    res = un(res, U2(min(pin, pshaft), 0.0));

    // the carrier: a cage turning with the ring, cut open so we see in
    let cp = vec3<f32>(p.x, ryz.x, ryz.y);
    let cage = max(abs(length(cp) - 0.98) - 0.05, -(length(cp.yz) - 0.62 + 0.0));
    let cage2 = max(cage, -max(abs(cp.z) - 0.5, -0.0 + abs(cp.x) - 0.3));
    let cagec = max(cage2, cp.z - 0.1 * 0.0 - 0.05 + 10.0 * step(0.0, cp.z) * 0.0);
    res = un(res, U2(max(cagec, -max(cp.z, -cp.y + 0.0) ), 0.0));
    // cross pin along carrier y
    res = un(res, U2(sd_cyl(cp.xyz, 0.09, 1.02), 7.0));

    // side gears on the shafts
    let sl = vec3<f32>(rot2(c + d) * p.yz, 0.0);
    let sr = vec3<f32>(rot2(-(c - d)) * p.yz, 0.0);
    let g1 = s04_bevel(vec3<f32>(sl.x, p.x, sl.y), 14.0, 1.4, 0.5, 0.18, 0.0);
    let g2 = s04_bevel(vec3<f32>(sr.x, -p.x, sr.y), 14.0, 1.4, 0.5, 0.18, PI / 14.0);
    let hub = sd_cyl(vec3<f32>(p.y, abs(p.x) - 0.62, p.z), 0.3, 0.1);
    res = un(res, U2(min(min(g1, g2), hub), 1.0));
    // spider gears on the pin, rolling as the shafts differ
    let sp = d * 1.4;
    let s1 = s04_bevel(vec3<f32>(cp.x, cp.y, cp.z), 10.0, 1.0 / 1.4, 0.7, 0.2, sp);
    let s2 = s04_bevel(vec3<f32>(cp.x, -cp.y, cp.z), 10.0, 1.0 / 1.4, 0.7, 0.2, -sp + PI / 10.0);
    res = un(res, U2(min(s1, s2), 0.0));
    return res;
}

fn look_04() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(0.25, 1.05, k);
    let r = mix(6.4, 5.0, smoothstep(0.0, 1.0, k));
    let eye = vec3<f32>(0.6 + r * sin(a), mix(3.2, 2.2, k), r * cos(a));
    var l = look_default(eye, vec3<f32>(-0.2, -0.1, 0.4));
    l.fov = 0.9;
    l.key = normalize(vec3<f32>(0.25, 1.0, 0.85));
    l.top = vec3<f32>(0.22, 0.22, 0.24);
    l.bottom = vec3<f32>(0.03);
    return l;
}
