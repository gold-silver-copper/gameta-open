// Scene 05: turm. A turret's traverse and elevation, cut away. The hull
// carries a fixed internal toothed ring; the traverse pinion on the turret
// rolls round it, driven through a two-gear box by the gunner's handwheel,
// and the turret steps round on the beat. The gun swings on its trunnions,
// raised and lowered by a toothed elevation arc and a second handwheel.

// the turret's heading (radians in the xz plane): a step every beat,
// sixteen steps one way, sixteen back
fn w05_ang() -> f32 {
    let n = floor(B) + smoothstep(0.0, 0.45, fract(B));
    let tri = 16.0 - abs((n % 32.0) - 16.0);
    return 190.0 / 180.0 * PI + tri * PI / 24.0;
}
// the gun's elevation
fn w05_elev() -> f32 { return 0.07 + 0.16 * sin(B * PI / 8.0 - 0.6); }

// an internal ring gear (teeth pointing in), axis y
fn w05_ring(q: vec3<f32>, n: f32, r: f32, h: f32, a: f32) -> f32 {
    let xz = rot2(a) * q.xz;
    let m = r * 2.0 / n;
    let s = sector(xz, n);
    let tx = r - s.x;
    let w = mix(0.62, 0.32, clamp((tx + m) / (2.0 * m), 0.0, 1.0)) * m;
    let tooth = max(abs(s.y) - w, abs(tx) - m);
    let rr = length(xz);
    let d2 = max(rr - (r + m * 4.0), min(r + m * 0.9 - rr, tooth));
    return max(d2, abs(q.y) - h);
}

fn w05_handwheel(q: vec3<f32>, a: f32) -> vec2<f32> {
    // q: hub at origin, axis y; a rim, four spokes and a crank knob
    let xz = rot2(a) * q.xz;
    let r = length(xz);
    let rim = length(vec2<f32>(r - 0.2, q.y)) - 0.022;
    let s = sector(xz, 4.0);
    let spoke = max(length(vec2<f32>(s.y, q.y)) - 0.012, s.x - 0.2);
    let hub = sd_cyl(q, 0.035, 0.04);
    var res = U2(min(rim, min(spoke, hub)), 2.0);
    let knob = sd_capsule(vec3<f32>(xz.x - 0.2, q.y, xz.y), vec3<f32>(0.0), vec3<f32>(0.0, 0.13, 0.0), 0.022);
    res = un(res, U2(knob, 4.0));
    return res;
}

// everything carried by the turret, in its frame (gun along +x)
fn w05_turret(q: vec3<f32>, ang: f32, wq: vec3<f32>) -> vec2<f32> {
    var res = U2(1e5, 0.0);
    // the rotating race and the ring of balls it rides on
    let rr = length(q.xz);
    let race = max(abs(rr - 1.66) - 0.1, abs(q.y - 0.02) - 0.05);
    res = un(res, U2(race, 0.0));
    let bs = sector(rot2(ang * 0.5) * q.xz, 60.0);
    res = un(res, U2(length(vec3<f32>(bs.x - 1.66, q.y + 0.06, bs.y)) - 0.045, 7.0));

    // the shell: a cast cylinder with a sloped roof, the near half cut
    // away in world space (its faces red), a mantlet slot for the gun
    let sy = q.y - 0.72;
    var shell = max(length(q.xz) - 1.72, abs(sy) - 0.62);
    shell = max(shell, q.y + 0.06 * q.x - 1.32);
    shell = max(shell, -max(max(length(q.xz) - 1.6, q.y + 0.06 * q.x - 1.24), -1.0 - q.y));
    shell = max(shell, -sd_box(q - vec3<f32>(1.6, 0.95, 0.0), vec3<f32>(0.3, 0.32, 0.3)));
    let cut = max(-wq.z - 0.15, 0.1 - wq.y);
    let hs = max(shell, -cut);
    res = un(res, U2(hs, select(6.0, 3.0, -cut > shell - 0.004)));
    // the cupola on the roof, the same cut
    let cq = q - vec3<f32>(-0.9, 1.35, -0.55);
    let cup = max(abs(sd_cyl(cq, 0.32, 0.14)) - 0.035, -cut);
    res = un(res, U2(cup, select(6.0, 3.0, -cut > abs(sd_cyl(cq, 0.32, 0.14)) - 0.039)));

    // traverse: the pinion in the hull's ring, its shaft up to the gearbox
    let pa = 6.0 * ang + PI / 12.0;
    let pq = q - vec3<f32>(0.0, -0.15, 1.2);
    let pb = max(length(pq.xz) - 0.3, abs(pq.y - 0.27) - 0.4);
    if (pb > 0.1) {
        res = un(res, U2(pb, 0.0));
    } else {
        res = un(res, U2(sd_gear(pq, 12.0, 0.24, 0.08, pa), 0.0));
        res = un(res, U2(sd_cyl(pq - vec3<f32>(0.0, 0.3, 0.0), 0.04, 0.32), 7.0));
        res = un(res, U2(sd_gear(pq - vec3<f32>(0.0, 0.52, 0.0), 24.0, 0.24, 0.04, pa), 1.0));
    }
    let ia = mesh_angle(pa, 24.0, 12.0, -0.5 * PI);
    let iq = q - vec3<f32>(0.0, 0.37, 0.84);
    let ib = max(length(iq.xz) - 0.16, abs(iq.y - 0.2) - 0.3);
    if (ib > 0.1) {
        res = un(res, U2(ib, 0.0));
    } else {
        res = un(res, U2(sd_gear(iq, 12.0, 0.12, 0.04, ia), 0.0));
        res = un(res, U2(sd_cyl(iq - vec3<f32>(0.0, 0.2, 0.0), 0.03, 0.25), 7.0));
    }
    // the gearbox casing, open on top so the stage shows
    let gq = q - vec3<f32>(0.0, 0.33, 1.06);
    let gbox = abs(sd_rbox(gq, vec3<f32>(0.34, 0.12, 0.5), 0.04)) - 0.02;
    res = un(res, U2(max(max(gbox, gq.y - 0.04), -sd_cyl(gq + vec3<f32>(0.0, 0.2, 0.22), 0.06, 0.3)), 6.0));
    // the bevel box and the gunner's traverse handwheel, axis along x
    let bq = q - vec3<f32>(0.0, 0.7, 0.84);
    res = un(res, U2(sd_rbox(bq, vec3<f32>(0.09, 0.08, 0.09), 0.03), 6.0));
    res = un(res, U2(sd_cyl(vec3<f32>(bq.y, bq.x - 0.16, bq.z), 0.025, 0.12), 7.0));
    res = un(res, w05_handwheel(vec3<f32>(bq.y, bq.x - 0.3, bq.z), -ia));

    // the gun on its trunnions (axis z at x 0.4, y 0.95)
    let tq = q - vec3<f32>(0.4, 0.95, 0.0);
    let tb0 = max(length(tq.xy) - 3.6, abs(tq.z) - 0.7);
    if (tb0 > 0.1) {
        res = un(res, U2(tb0, 0.0));
    } else {
        let e = w05_elev();
        let g2 = rot2(-e) * tq.xy;
        let g = vec3<f32>(g2, tq.z);
        // barrel, a muzzle brake, the breech ring and block
        let br = sd_cyl(vec3<f32>(g.y, g.x - 1.75, g.z), 0.085 - 0.012 * clamp(g.x / 3.0, 0.0, 1.0), 1.75);
        let mb = sd_cyl(vec3<f32>(g.y, g.x - 3.45, g.z), 0.13, 0.1);
        res = un(res, U2(min(br, mb), 0.0));
        let breech = sd_rbox(g - vec3<f32>(-0.4, 0.0, 0.0), vec3<f32>(0.38, 0.17, 0.15), 0.02);
        res = un(res, U2(breech, 0.0));
        // the cradle and recoil cylinders over the barrel
        let cr = sd_cyl(vec3<f32>(g.y, g.x - 0.45, g.z), 0.15, 0.55);
        let rc = sd_cyl(vec3<f32>(g.y - 0.2, g.x - 0.4, abs(g.z) - 0.08), 0.06, 0.55);
        res = un(res, U2(min(cr, rc), 6.0));
        // the trunnions and their bearings
        let tr = sd_cyl(vec3<f32>(tq.x, abs(tq.z) - 0.25, tq.y), 0.07, 0.1);
        res = un(res, U2(tr, 7.0));
        let tb = max(sd_box(vec3<f32>(tq.x, tq.y + 0.25, abs(tq.z) - 0.3), vec3<f32>(0.12, 0.35, 0.04)), -(length(tq.xy) - 0.075));
        res = un(res, U2(tb, 6.0));
        // the mantlet, moving with the gun
        let ml = max(sd_cyl(vec3<f32>(g.y, g.x - 1.25, g.z), 0.3, 0.12), -(length(g.yz) - 0.09));
        res = un(res, U2(ml, 6.0));
        // the elevation arc: a toothed sector under the breech, on the gun
        let sa = sector(g.xy, 1.0);
        let wa = atan2(g.y, g.x);
        let wedge = abs(wa + 0.5 * PI + 0.05) - 0.55;
        let arc = sd_gear(vec3<f32>(g.x, g.z, g.y), 60.0, 0.62, 0.025, 0.0);
        let arcd = max(max(arc, wedge * length(g.xy)), 0.3 - length(g.xy));
        let arm = max(sd_box(vec3<f32>(g.x + 0.1, g.y + 0.3, g.z), vec3<f32>(0.04, 0.28, 0.02)), 0.0);
        res = un(res, U2(min(arcd, arm), 1.0));
        // the elevation pinion below it, fixed to the turret, and its handwheel
        let ea = mesh_angle(e * -1.0, 60.0, 12.0, -0.5 * PI);
        let eq = tq - vec3<f32>(0.0, -0.744, 0.0);
        res = un(res, U2(sd_gear(vec3<f32>(eq.x, eq.z, eq.y), 12.0, 0.124, 0.03, ea), 0.0));
        res = un(res, U2(sd_cyl(vec3<f32>(eq.x, eq.z + 0.25, eq.y), 0.025, 0.25), 7.0));
        res = un(res, U2(sd_rbox(eq - vec3<f32>(0.0, 0.0, -0.3), vec3<f32>(0.08, 0.1, 0.06), 0.02), 6.0));
        res = un(res, w05_handwheel(vec3<f32>(eq.x, eq.z + 0.5, eq.y), ea * 2.0));
        let _u = sa;
    }
    return res;
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.2, 2.0);
    let bound = sd_box(p - vec3<f32>(0.0, 0.4, 0.0), vec3<f32>(3.8, 1.2, 3.8));
    if (bound > res.x) { return res; }
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }

    // the hull roof round the ring, cut away like the turret
    let roof = max(max(sd_box(p - vec3<f32>(0.0, -0.1, 0.0), vec3<f32>(2.8, 0.05, 2.8)), 1.78 - length(p.xz)), -(-p.z - 0.15));
    res = un(res, U2(roof, select(2.0, 3.0, p.z > -0.16)));
    // the fixed internal ring gear under it
    let ring = w05_ring(p - vec3<f32>(0.0, -0.15, 0.0), 72.0, 1.44, 0.08, 0.0);
    res = un(res, U2(ring, 0.0));
    let flange = max(abs(length(p.xz) - 1.66) - 0.12, abs(p.y + 0.09) - 0.04);
    res = un(res, U2(max(flange, -(-p.z - 0.15)), 6.0));

    let ang = w05_ang();
    let tq = vec3<f32>(rot2(-ang) * p.xz, 0.0);
    res = un(res, w05_turret(vec3<f32>(tq.x, p.y, tq.y), ang, p));
    return res;
}

fn look_05() -> Look {
    let k = smoothstep(0.0, 1.0, T / max(LEN, 1.0));
    let a = mix(0.35, -0.25, k);
    let r = mix(4.6, 3.9, k);
    let eye = vec3<f32>(r * sin(a), mix(2.2, 1.4, k), r * cos(a));
    var l = look_default(eye, vec3<f32>(0.0, 0.45, -0.3));
    l.fov = 1.0;
    l.key = normalize(vec3<f32>(0.4, 1.0, 0.55));
    l.top = vec3<f32>(0.12, 0.12, 0.13);
    return l;
}
