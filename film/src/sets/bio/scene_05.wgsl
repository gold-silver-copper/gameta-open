// Scene 05 (muskel): the sarcomere (s05.rs). Z-discs at x = +-Z, the
// thick myosin filaments (red) at y = -0.6, 0, 0.6, the thin actin
// filaments (beaded double helix) from the Z-discs at y = +-0.3, +-0.9;
// three such lattices in depth. Every myosin head is its own state:
// detached and cocked it leans away from the M-line, bound it glows and
// reaches the actin, after its stroke it has swung towards the centre.
// Calcium is a faint green fog while it is up.

fn b05_head(p: vec3<f32>, f: i32, side: i32, yf: f32) -> f32 {
    let half = select(0, 1, p.x > 0.0);
    let ax = abs(p.x);
    let k = clamp(i32(round((ax - 0.14) / 0.055)), 0, 11);
    let h = ((f * 2 + side) * 2 + half) * 12 + k;
    let st = D(16 + 2 * h);
    let strain = D(17 + 2 * h);
    let sg = select(-1.0, 1.0, side == 1);
    let bx = 0.14 + f32(k) * 0.055;
    let base = vec3<f32>(bx, yf + sg * 0.05, 0.0);
    // the lever's tip: cocked leans outwards, stroked inwards
    var lean = 0.035;
    if (st > 1.5) { lean = -0.04 + strain * 0.5; }
    let tip = vec3<f32>(bx + lean, yf + sg * select(0.17, 0.24, st > 0.5), 0.0);
    let q = vec3<f32>(ax, p.y, p.z);
    return min(sd_capsule(q, base, tip, 0.012), sd_sphere(q - tip, 0.028));
}

fn map_05(p0: vec3<f32>) -> vec2<f32> {
    var res = U2(p0.y + 1.6, 6.0);
    // three lattices in depth
    let zi = clamp(round(p0.z / 0.9), -1.0, 1.0);
    let p = vec3<f32>(p0.x, p0.y, p0.z - zi * 0.9);
    let bound = sd_box(p, vec3<f32>(1.45, 1.15, 0.3));
    if (bound > res.x) { return res; }
    if (bound > 0.2) { return un(res, U2(bound, 0.0)); }
    let z = D(0);
    // Z-discs and the M-line
    var zd = sd_box(vec3<f32>(abs(p.x) - z, p.y, p.z), vec3<f32>(0.025, 1.1, 0.25));
    res = un(res, U2(zd, 11.0));
    res = un(res, U2(sd_box(p, vec3<f32>(0.012, 0.75, 0.05)), 0.0));
    // thick filaments with their heads (the nearest filament's only)
    let fi = clamp(round(p.y / 0.6), -1.0, 1.0);
    let f = i32(fi) + 1;
    let yf = fi * 0.6;
    let rod = sd_capsule(p - vec3<f32>(0.0, yf, 0.0), vec3<f32>(-0.8, 0.0, 0.0), vec3<f32>(0.8, 0.0, 0.0), 0.045);
    res = un(res, U2(rod, 3.0));
    let half = select(0, 1, p.x > 0.0);
    let k = clamp(i32(round((abs(p.x) - 0.14) / 0.055)), 0, 11);
    for (var s = 0; s < 2; s++) {
        let d = b05_head(p, f, s, yf);
        let st = D(16 + 2 * (((f * 2 + s) * 2 + half) * 12 + k));
        res = un(res, U2(d, select(1.0, 8.0, st > 0.5)));
    }
    // thin filaments: two strands of beads, from each Z-disc inwards 1.0
    let ax = abs(p.x);
    let yl = clamp(round((p.y - 0.3) / 0.6), -2.0, 1.0) * 0.6 + 0.3;
    let q = vec3<f32>(ax, p.y - yl, p.z);
    let inside = max(q.x - z, (z - 1.0) - q.x);
    let ph = q.x * 22.0;
    let strand = length(vec2<f32>(q.y - 0.018 * cos(ph), q.z - 0.018 * sin(ph))) - 0.016;
    let strand2 = length(vec2<f32>(q.y + 0.018 * cos(ph), q.z + 0.018 * sin(ph))) - 0.016;
    let thin = max(min(strand, strand2), inside);
    res = un(res, U2(thin * 0.8, 7.0));
    return res;
}

fn look_05() -> Look {
    let a = 0.45 + 0.25 * sin(T * 0.11);
    var l = look_default(vec3<f32>(3.4 * sin(a), 1.1, 3.4 * cos(a)), vec3<f32>(0.25, 0.0, 0.0));
    l.top = vec3<f32>(0.05, 0.055, 0.07);
    l.bottom = vec3<f32>(0.0, 0.0, 0.01);
    l.fov = 0.95;
    return l;
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // calcium: a faint fog through the lattice while it is up
    let ca = D(1);
    let b = b00_pt(ro, rd, vec3<f32>(0.0));
    let thick = clamp(min(tmax, 8.0) - max(b.y - 1.6, 0.0), 0.0, 3.2) * exp(-b.x * b.x * 0.4);
    return vec4<f32>(vec3<f32>(0.15, 0.7, 0.35) * ca * thick * 0.06, 0.0);
}
