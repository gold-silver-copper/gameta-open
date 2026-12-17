// Scene 07: a planetary gearbox, exploded along its axis (y): ring gear,
// carrier with three planets and the sun come together on a downbeat and
// run meshed.

fn s07_ring(q: vec3<f32>, n: f32, r: f32, h: f32, a: f32) -> f32 {
    // an internal gear: teeth pointing inward from the pitch circle
    let xz = rot2(a) * q.xz;
    let m = r * 2.0 / n;
    let s = sector(xz, n);
    let tx = r - s.x;
    let w = mix(0.62, 0.32, clamp((tx + m) / (2.0 * m), 0.0, 1.0)) * m;
    let tooth = max(abs(s.y) - w, abs(tx) - m);
    let rr = length(xz);
    let d2 = max(rr - (r + m * 3.0), min(r + m * 0.9 - rr, tooth));
    return max(d2, abs(q.y) - h);
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    // the assembly: spread apart, then closing on the downbeat of bar 4
    let k = 1.0 - smoothstep(2.0, 4.0, BAR);
    let e = k * k * (3.0 - 2.0 * k);
    let run = max(B - 12.0, 0.0) + 0.3 * B;
    let as_ = run * TAU / 8.0;            // sun angle
    // (ns + nr) / 3 is whole, so three equally spaced planets all mesh
    let ns = 18.0; let np = 12.0; let nr = 42.0;
    let rs = 0.9; let rp = 0.6; let rr = 2.1;
    let carr = as_ * ns / (ns + nr);      // ring fixed, carrier turns
    var res = U2(p.y + 3.5, 2.0);
    // (the exploded ring reaches |(2.4, 0.4 * 3.26)| = 2.73: the bound must hold it)
    if (length(p * vec3<f32>(1.0, 0.4, 1.0)) - 2.9 > res.x) { return res; }
    // sun, lifted highest
    let ps = p - vec3<f32>(0.0, 3.0 * e, 0.0);
    let sun = min(sd_gear(ps, ns, rs, 0.25, as_), sd_cyl(ps - vec3<f32>(0.0, 0.8, 0.0), 0.15, 1.0));
    res = un(res, U2(sun, 7.0));
    // planets on the carrier
    let pc = p - vec3<f32>(0.0, 1.4 * e, 0.0);
    let cxz = rot2(carr) * pc.xz;
    let sec = sector(cxz, 3.0);
    let pq = vec3<f32>(sec.x - (rs + rp), pc.y, sec.y);
    // in the carrier's frame: meshed with the sun (and so with the fixed ring)
    let pa = mesh_angle(as_ - carr, ns, np, 0.0);
    res = un(res, U2(sd_gear(pq, np, rp, 0.22, pa), 1.0));
    // the carrier: a tri-lobed plate below the planets and the pins
    let cp = vec3<f32>(sec.x, p.y + 1.6 * e + 0.38, sec.y);
    var carrier = max(length(vec2<f32>(max(cp.x - 0.0, 0.0) - 0.0, cp.z)) - 0.0, 0.0);
    carrier = min(sd_cyl(cp - vec3<f32>(rs + rp, 0.0, 0.0), 0.42, 0.07), sd_cyl(cp, 0.75, 0.07));
    carrier = smin(carrier, sd_box(cp - vec3<f32>(0.7, 0.0, 0.0), vec3<f32>(0.7, 0.07, 0.25)), 0.1);
    carrier = min(carrier, sd_cyl(vec3<f32>(sec.x - (rs + rp), p.y + 1.6 * e + 0.15, sec.y), 0.1, 0.4 + 1.6 * e * 0.5));
    carrier = min(carrier, sd_cyl(p - vec3<f32>(0.0, -1.6 * e - 1.2, 0.0), 0.18, 0.8));
    res = un(res, U2(carrier, 0.0));
    // the ring gear, lowest, fixed
    let pr = p - vec3<f32>(0.0, -3.0 * e, 0.0);
    res = un(res, U2(s07_ring(pr, nr, rr, 0.26, 0.0), 1.0));
    // a polished bolt circle on the ring
    let bs = sector(pr.xz, 12.0);
    res = un(res, U2(sd_cyl(vec3<f32>(bs.x - 2.32, pr.y - 0.26, bs.y), 0.06, 0.03), 7.0));
    return res;
}

fn look_07() -> Look {
    let k = T / max(LEN, 1.0);
    let a = 0.6 + k * 1.4;
    let r = mix(9.5, 6.5, smoothstep(0.0, 0.7, k));
    let eye = vec3<f32>(r * sin(a), mix(2.0, 4.8, k), r * cos(a));
    var l = look_default(eye, vec3<f32>(0.0, mix(0.0, -0.3, k), 0.0));
    l.fov = 0.95;
    l.key = normalize(vec3<f32>(0.4, 1.0, 0.3));
    return l;
}
