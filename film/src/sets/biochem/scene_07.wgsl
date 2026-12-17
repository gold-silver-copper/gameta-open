// Scene 07 (atpsynthase): the motor (s07.rs) in its membrane. Below, the
// P side crowded with protons (red); each crossing glows up the a-subunit
// half-channels and turns the copper c-ring a tenth. The ring carries the
// brass gamma shaft round inside the alpha3-beta3 head: alpha white, beta
// by its site: open grey, loose yellow, tight red. Released ATP rises.

fn q07_ang() -> f32 { return D(0) * TAU / 10.0; }

fn map_07(p: vec3<f32>) -> vec2<f32> {
    // the membrane, with the motor's hole
    var res = U2(100.0, 0.0);
    let b = sd_cyl(p - vec3<f32>(0.0, 2.3, 0.0), 2.6, 3.6);
    if (b > 0.5) { return U2(b, 0.0); }
    // the c-ring
    let q = vec3<f32>((rot2(q07_ang()) * p.xz).x, p.y, (rot2(q07_ang()) * p.xz).y);
    let s = sector(q.xz, 10.0);
    res = un(res, U2(sd_capsule(vec3<f32>(s.x, p.y, s.y), vec3<f32>(1.2, -0.85, 0.0), vec3<f32>(1.2, 0.85, 0.0), 0.27), 5.0));
    // the stator: a-subunit and the peripheral stalk to the top
    res = un(res, U2(sd_rbox(p - vec3<f32>(1.95, 0.0, 0.0), vec3<f32>(0.32, 0.95, 0.75), 0.15), 13.0));
    res = un(res, U2(min(sd_capsule(p, vec3<f32>(2.1, 0.9, 0.0), vec3<f32>(2.0, 4.7, 0.0), 0.15), sd_capsule(p, vec3<f32>(2.0, 4.7, 0.0), vec3<f32>(0.0, 5.0, 0.0), 0.15)), 13.0));
    res = un(res, U2(sd_sphere(p - vec3<f32>(0.0, 5.0, 0.0), 0.45), 13.0));
    // the gamma shaft with its eccentric cam
    let cam = vec3<f32>(0.35 * cos(-q07_ang()), 1.7, 0.35 * sin(-q07_ang()));
    res = un(res, U2(smin(sd_capsule(p, vec3<f32>(0.0, 0.6, 0.0), vec3<f32>(0.0, 4.1, 0.0), 0.22), sd_sphere(p - cam, 0.42), 0.2), 1.0));
    // the head: six lobes, alpha and beta in turn
    let a = atan2(p.z, p.x);
    let k = i32(round(a / (TAU / 6.0)) + 6.0) % 6;
    let ca = f32(k) * TAU / 6.0;
    let lc = vec3<f32>(1.15 * cos(ca), 3.75, 1.15 * sin(ca));
    let lobe = length((p - lc) * vec3<f32>(1.0, 0.8, 1.0)) - 0.68;
    var m = 4.0;
    if ((k & 1) == 1) {
        let site = (k - 1) / 2;
        let g = i32(floor(D(1) * 3.0 / 10.0));
        let st = ((site - g) % 3 + 3) % 3;
        m = select(select(3.0, 12.0, st == 1), 13.0, st == 0);
    }
    res = un(res, U2(lobe, m));
    return res;
}

// The membrane, translucent: its lipid heads two sheets of dots, its tails
// a warm haze; the motor's hole left open.
fn q07_membrane(ro: vec3<f32>, rd: vec3<f32>, hole: f32) {
    if (abs(rd.y) < 1e-4) { return; }
    for (var s = -1; s <= 1; s += 2) {
        let t = (f32(s) * 0.95 - ro.y) / rd.y;
        if (t > 0.0 && t < q00_t) {
            let q = (ro + rd * t).xz;
            if (length(q) > hole && max(abs(q.x), abs(q.y)) < 8.0) {
                let g = fract(q * 3.0) - 0.5;
                let dd = smoothstep(0.32, 0.18, length(g));
                q00_g += vec3<f32>(0.9, 0.75, 0.45) * (0.02 + 0.12 * dd);
            }
        }
    }
    let t0 = max(min((-0.95 - ro.y) / rd.y, (0.95 - ro.y) / rd.y), 0.0);
    let t1 = min(max((-0.95 - ro.y) / rd.y, (0.95 - ro.y) / rd.y), q00_t);
    if (t1 > t0) { q00_g += vec3<f32>(0.2, 0.12, 0.05) * (1.0 - exp(-(t1 - t0) * 0.25)); }
}

fn look_07() -> Look {
    let a = 0.7 + T * 0.07;
    var l = q00_look(vec3<f32>(7.5 * sin(a), 0.6 + 1.2 * sin(T * 0.2), 7.5 * cos(a)), vec3<f32>(0.0, 1.6, 0.0), vec3<f32>(0.07, 0.06, 0.1), vec3<f32>(0.03, 0.0, 0.0));
    l.fov = 1.05;
    return l;
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let red = vec3<f32>(1.0, 0.25, 0.12);
    for (var i = 0; i < 330; i++) {
        let o = 130 + i * 4;
        let c = vec3<f32>(D(o), D(o + 1), D(o + 2));
        if (q00_near(ro, rd, c) > 0.12) { continue; }
        q00_sph(ro, rd, c, 0.1, red, 0.5);
    }
    let na = i32(D(5));
    for (var i = 0; i < 30; i++) {
        if (i >= na) { break; }
        let c = vec3<f32>(D(30 + i * 3), D(31 + i * 3), D(32 + i * 3));
        q00_sph(ro, rd, c, 0.2, vec3<f32>(1.0, 0.85, 0.3), 0.6);
        q00_cap(ro, rd, c, c + vec3<f32>(0.0, 0.0, 0.45), 0.08, vec3<f32>(1.0, 0.6, 0.2), 0.4);
    }
    // the protons on the ring's c-subunits, and those in flight
    let ang = q07_ang();
    for (var j = 0; j < 10; j++) {
        let a = f32(j) * TAU / 10.0 - ang;
        let c = vec3<f32>(1.5 * cos(a), 0.0, 1.5 * sin(a));
        if (length(c - vec3<f32>(1.5, 0.0, 0.0)) > 0.6) { q00_glow(ro, rd, c, 0.12, red * 1.5); }
    }
    let nc = i32(D(4));
    for (var k = 0; k < 8; k++) {
        if (k >= nc) { break; }
        let age = D(8 + k * 2);
        let dir = D(9 + k * 2);
        let y = mix(-1.3, 1.3, clamp(age / 0.6, 0.0, 1.0)) * dir;
        q00_glow(ro, rd, vec3<f32>(1.65, y, 0.4), 0.25, red * 3.0 * (1.0 - age / 1.2));
    }
    q00_glow(ro, rd, vec3<f32>(0.0, 3.75, 0.0), 1.2, vec3<f32>(1.0, 0.8, 0.3) * M().w);
    q07_membrane(ro, rd, 1.75);
    return q00_end(rd, vec3<f32>(0.02, 0.01, 0.02), 0.04);
}
