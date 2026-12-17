// Scene 05: tourbillon. The steel cage carries the whole escapement round
// once a bar, ticking a quarter turn each beat. Inside it the escapement
// ticks as in scene 03: the escape wheel steps half a tooth a beat with the
// pallets rocking across, the balance at the cage's centre swings a
// vibration a beat. The escape pinion, on the escape wheel's arbor, stays
// meshed with the fourth wheel under the cage, which turns to follow it.

var<private> u05_cage: f32;
const U05_EY: f32 = 0.0;

fn u05_cagef(q: vec3<f32>) -> f32 {
    // two rings, three pillars, a lyre-shaped three-armed bridge on top
    let rr = length(q.xz);
    let rings = min(sd_torus(q - vec3<f32>(0.0, -0.32, 0.0), 1.92, 0.035), sd_torus(q - vec3<f32>(0.0, 0.72, 0.0), 1.92, 0.035));
    let s3 = sector(q.xz, 3.0);
    let pillar = max(length(s3 - vec2<f32>(1.92, 0.0)) - 0.045, abs(q.y - 0.2) - 0.52);
    let w = 0.06 + 0.04 * (1.0 - s3.x / 1.9);
    let arm = sd_rbox(vec3<f32>(s3.x - 0.95, q.y - 0.74, s3.y), vec3<f32>(0.97, 0.02, w), 0.012);
    let arm2 = sd_rbox(vec3<f32>(s3.x - 0.95, q.y + 0.34, s3.y), vec3<f32>(0.97, 0.02, w), 0.012);
    let hub = sd_cyl(q - vec3<f32>(0.0, 0.74, 0.0), 0.14, 0.035) - 0.01;
    return min(min(rings, pillar), min(min(arm, arm2), hub));
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    // the dial plate's aperture rim below, black polished
    var res = U2(max(sd_cyl(p - vec3<f32>(0.0, -0.75, 0.0), 3.5, 0.08), -(length(p.xz) - 2.25)), 2.0);
    res = un(res, U2(p.y + 1.3, 2.0));
    if (length(p.xz) > 2.4 || p.y > 1.0) { return un(res, U2(max(length(p.xz) - 2.2, p.y - 0.9), 2.0)); }
    // the escape pinion turns with the escape wheel (u03_esc, in the cage
    // frame) and the cage; sd_gear turns the other way to u03_wheel
    let ap = -(u05_cage + u03_esc);
    // the fourth wheel under the cage, gilt, meshed with the pinion
    let fq = p - vec3<f32>(0.0, -0.45, 0.0);
    if (abs(fq.y) - 0.1 < res.x) {
        res = un(res, U2(sd_gear(fq, 60.0, 1.085, 0.03, u02_mesh(ap, 8.0, 60.0, u05_cage)), 1.0));
    }
    // into the cage's frame
    let v = rot2(-u05_cage) * p.xz;
    let q = vec3<f32>(v.x, p.y, v.y);
    res = un(res, U2(u05_cagef(q), 7.0));
    res = un(res, U2(length(q - vec3<f32>(0.0, 0.79, 0.0)) - 0.07, 3.0));
    // the escape pinion on the fourth wheel
    let pq = p - vec3<f32>(cos(u05_cage + PI), 0.0, sin(u05_cage + PI)) * 1.23 - vec3<f32>(0.0, -0.45, 0.0);
    if (length(pq.xz) - 0.25 < res.x) {
        res = un(res, U2(sd_gear(pq, 8.0, 0.1447, 0.05, ap), 7.0));
        res = un(res, U2(sd_cyl(pq - vec3<f32>(0.0, 0.3, 0.0), 0.025, 0.35), 7.0));
    }
    // the escapement in the cage frame, timed by u03_time
    res = u03_esc_all(q + vec3<f32>(1.23, 0.0, 0.0), res, true);
    return res;
}

fn look_05() -> Look {
    u03_time(B);
    let f = fract(B);
    u05_cage = -(floor(B) + smoothstep(0.0, 0.3, f)) * TAU / 4.0;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.3, 0.4, k);
    let r = mix(4.2, 3.0, k);
    let eye = vec3<f32>(sin(a) * r * 0.7, r * 0.8, -cos(a) * r * 0.7);
    var l = look_default(eye, vec3<f32>(0.0, -0.1, 0.0));
    l.fov = 0.85;
    l.top = vec3<f32>(0.07, 0.07, 0.08);
    l.bottom = vec3<f32>(0.006);
    l.key = normalize(vec3<f32>(0.4, 0.9, -0.3));
    l.key_col = vec3<f32>(1.0, 0.95, 0.88) * 1.15;
    return l;
}
