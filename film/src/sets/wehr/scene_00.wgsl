// Scene 00: titel. A tank in side elevation drawn on a blueprint, a pen
// sweeping from tail to muzzle, then turning to gleaming metal as the
// camera comes round to three quarters. Hull, turret, gun, five pairs of
// interleaved road wheels, sprocket, idler and the track, running.

var<private> w00_sweep: f32;
var<private> w00_bp: f32;
var<private> w00_roll: f32; // how far the track has run

// The track loop in the xy plane: a rounded slab round the running gear.
fn w00_loop(xy: vec2<f32>) -> f32 {
    let q = abs(xy - vec2<f32>(0.0, 0.64)) - vec2<f32>(2.85, 0.02);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - 0.47;
}

// A road wheel with axis z: a disc, a rubber tyre, a domed hub.
fn w00_wheel(q: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    let r = length(q.xy);
    let disc = max(r - 0.36, abs(q.z) - 0.05);
    let tyre = max(abs(r - 0.33) - 0.04, abs(q.z) - 0.06);
    let hub = length(q) - 0.11;
    // six lightening holes, turning with the wheel
    let a = rot2(w00_roll / 0.37) * q.xy;
    let holes = length(sector(a, 6.0) - vec2<f32>(0.21, 0.0)) - 0.05;
    res = un(res, U2(max(disc, -holes), 6.0));
    res = un(res, U2(tyre, 0.0));
    res = un(res, U2(hub, 6.0));
    return res;
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    let bound = sd_box(p - vec3<f32>(0.6, 1.25, 0.0), vec3<f32>(4.3, 1.3, 1.6));
    if (bound > 0.3) { return U2(bound, 6.0); }
    var res = U2(1e5, 6.0);
    // the hull: lower tub, upper hull with the sloped glacis and the
    // engine deck, the track guards
    var hull = sd_box(p - vec3<f32>(-0.1, 0.75, 0.0), vec3<f32>(2.9, 0.42, 0.88));
    var up = sd_box(p - vec3<f32>(-0.2, 1.38, 0.0), vec3<f32>(3.0, 0.24, 1.42));
    up = max(up, dot(p - vec3<f32>(2.55, 1.62, 0.0), normalize(vec3<f32>(1.0, 0.75, 0.0))));
    hull = max(hull, dot(p - vec3<f32>(2.8, 0.75, 0.0), normalize(vec3<f32>(1.0, -0.55, 0.0))));
    hull = min(hull, up);
    // the driver's visor and the engine louvres cut in
    let visor = sd_box(p - vec3<f32>(2.18, 1.47, -0.45), vec3<f32>(0.2, 0.05, 0.18));
    let louv = sd_box(vec3<f32>(fract(p.x * 5.0) / 5.0 - 0.1, p.y - 1.62, p.z), vec3<f32>(0.03, 0.03, 0.7));
    hull = max(hull, -min(visor, max(louv, abs(p.x + 2.4) - 0.5)));
    res = un(res, U2(hull, 12.0));
    // the turret, its sloped sides, the cupola, the mantlet
    let tq = p - vec3<f32>(-0.35, 1.95, 0.0);
    var tur = sd_rbox(tq, vec3<f32>(1.05, 0.34, 0.95), 0.05);
    tur = max(tur, abs(tq.z) - 0.95 + (tq.y + 0.34) * 0.35);
    tur = max(tur, dot(tq - vec3<f32>(1.05, 0.0, 0.0), normalize(vec3<f32>(1.0, 0.45, 0.0))));
    let cup = sd_cyl(tq - vec3<f32>(-0.6, 0.42, 0.2), 0.26, 0.12) - 0.02;
    let mant = sd_rbox(tq - vec3<f32>(1.1, -0.02, 0.0), vec3<f32>(0.16, 0.24, 0.32), 0.08);
    res = un(res, U2(min(min(tur, cup), mant), 12.0));
    // the gun: barrel, the recuperator sleeve, the muzzle brake
    let gx = p.x - 1.2;
    let gq = vec2<f32>(p.y - 1.93, p.z);
    let gr = length(gq);
    var gun = max(gr - 0.085 + gx * 0.006, abs(gx - 1.6) - 1.6);
    gun = min(gun, max(gr - 0.14, abs(gx - 0.2) - 0.25));
    gun = min(gun, max(gr - 0.13, abs(gx - 3.15) - 0.13));
    gun = max(gun, -(gr - 0.05));
    res = un(res, U2(gun, 12.0));
    // the running gear on each side
    let s = vec3<f32>(p.x, p.y, abs(p.z));
    // the track: a belt of plates with grousers, running round
    let lp = w00_loop(s.xy);
    let along = select(-s.x, s.x, s.y < 0.64);
    let ph = fract((along + w00_roll) / 0.16);
    let grouser = 0.025 * smoothstep(0.15, 0.3, abs(ph - 0.5));
    let tr = max(abs(lp + 0.035) - 0.035 - grouser, abs(s.z - 1.15) - 0.3) * 0.7;
    res = un(res, U2(tr, 0.0));
    let gb = max(abs(s.z - 1.15) - 0.25, lp);
    if (gb > 0.1) {
        res = un(res, U2(gb, 6.0));
    } else {
        // interleaved road wheels: outer and inner rows on one x pitch,
        // the middle row between them
        let ka = clamp(round((s.x + 2.2) / 0.95), 0.0, 4.0);
        let xa = -2.2 + ka * 0.95;
        let kb = clamp(round((s.x + 1.725) / 0.95), 0.0, 3.0);
        let xb = -1.725 + kb * 0.95;
        res = w00_wheel(vec3<f32>(s.x - xa, s.y - 0.55, s.z - 1.33), res);
        res = w00_wheel(vec3<f32>(s.x - xa, s.y - 0.55, s.z - 0.97), res);
        res = w00_wheel(vec3<f32>(s.x - xb, s.y - 0.55, s.z - 1.15), res);
        // the drive sprocket at the front, the idler at the back
        let sq = vec3<f32>(s.x - 2.85, s.y - 0.64, s.z - 1.15);
        let spr = sd_gear(sq.xzy, 14.0, 0.4, 0.07, -w00_roll / 0.4);
        res = un(res, U2(spr, 6.0));
        let iq = vec3<f32>(s.x + 2.85, s.y - 0.64, s.z - 1.15);
        let idl = max(length(iq.xy) - 0.38, abs(iq.z) - 0.1);
        res = un(res, U2(max(idl, -(length(sector(rot2(w00_roll / 0.38) * iq.xy, 5.0) - vec2<f32>(0.22, 0.0)) - 0.07)), 6.0));
        // return rollers under the top run
        let kr = clamp(round((s.x + 1.2) / 1.2), 0.0, 2.0);
        let rq = vec3<f32>(s.x + 1.2 - kr * 1.2, s.y - 1.02, s.z - 1.15);
        res = un(res, U2(max(length(rq.xy) - 0.08, abs(rq.z) - 0.12), 6.0));
    }
    // the pen: everything behind the sweep is drawn, nothing ahead of it
    if (w00_bp > 0.0) {
        res.x = max(res.x, p.x - w00_sweep);
    }
    return res;
}

fn look_00() -> Look {
    // two bars of drawing, then the metal comes and the camera turns
    w00_sweep = mix(-3.6, 4.8, smoothstep(0.3, 7.0, T));
    w00_bp = 1.0 - smoothstep(7.5, 9.5, T);
    w00_roll = T * 0.9;
    let k = smoothstep(7.0, 14.0, T);
    let a = mix(0.0, 0.85, k);
    let r = mix(15.0, 11.0, k);
    let c = vec3<f32>(0.5, 1.25, 0.0);
    let eye = vec3<f32>(r * sin(a), mix(1.3, 4.2, k), r * cos(a)) + vec3<f32>(c.x, 0.0, 0.0);
    // aim down and left of the tank: it sits upper right, the caption
    // has the lower left
    let fw = normalize(c - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let upv = cross(rt, fw);
    var l = look_default(eye, c - rt * 1.9 - upv * 0.9);
    l.fov = 0.72;
    l.top = vec3<f32>(0.08, 0.085, 0.095);
    l.bottom = vec3<f32>(0.012);
    l.key = normalize(vec3<f32>(0.5, 0.8, 0.6));
    l.key_col = vec3<f32>(1.0, 0.96, 0.9) * 1.3;
    l.blueprint = w00_bp;
    return l;
}
