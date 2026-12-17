// A magnet falling through a coil, upright along y, to the model's scale (D(0) scene
// units a metre): a glass tube cut open in front, a copper coil round its middle (a
// winding drawn for every ten turns), the bar magnet at the model's height (north red
// above, south blue below) with its field's lines in three planes through the axis (a
// small magnet's lines, r = L sin²θ, about its middle), and a meter beside it whose
// needle turns as the voltage round the coil, a gold tick where Faraday's law puts it.
// D(1) the coil's radius, D(2) its half height, D(3) windings drawn, D(4) the magnet's
// middle (y), D(5) its half length, D(6) 1 while it is in the picture, D(8) the needle's
// angle from upright (rad), D(9) the law's tick (rad; below -9 none), D(10) the tube's
// radius, D(11), D(12) the tube's top and bottom.

const COIL_METER: vec3<f32> = vec3<f32>(1.3, 0.3, 0.0);

fn coil_wire(p: vec3<f32>) -> f32 {
    let r = D(1);
    let h = D(2);
    // Far from the coil, its bounding cylinder is near enough.
    let bound = sd_cyl(p, r + 0.06, h + 0.06);
    if (bound > 0.05) { return bound; }
    let n = max(D(3), 1.0);
    let pitch = 2.0 * h / n;
    let wire = min(pitch * 0.42, 0.02);
    // A helix: at angle a round the axis, the winding is a / 2π of a pitch higher.
    let a = atan2(p.z, p.x) / TAU;
    let y = p.y + h - a * pitch;
    let k = clamp(round(y / pitch), 0.0, n - 1.0);
    let dy = y - k * pitch;
    let rho = length(p.xz) - r - wire;
    let d = length(vec2<f32>(rho, dy)) - wire;
    return max(d, abs(p.y) - h - wire * 2.0);
}

fn map_coil(p: vec3<f32>) -> vec2<f32> {
    let tr = D(10);
    // The tube, its near half cut away.
    var tube = abs(length(p.xz) - tr) - 0.012;
    tube = max(tube, max(p.y - D(11), D(12) - p.y));
    tube = max(tube, p.z);
    var o = U2(tube, 13.0);
    o = un(o, U2(coil_wire(p), 2.0));
    // The coil's two leads to the meter.
    let h = D(2);
    let r = D(1);
    let m = COIL_METER;
    o = un(o, U2(sd_capsule(p, vec3<f32>(r + 0.02, h, 0.0), vec3<f32>(m.x - 0.18, m.y - 0.2, 0.0), 0.008), 2.0));
    o = un(o, U2(sd_capsule(p, vec3<f32>(r + 0.02, -h, 0.0), vec3<f32>(m.x + 0.18, m.y - 0.2, 0.0), 0.008), 2.0));
    // The magnet: a bar, north half red above, south half blue below.
    if (D(6) > 0.5) {
        let q = p - vec3<f32>(0.0, D(4), 0.0);
        let half = D(5);
        let w = tr * 0.62;
        let north = sd_rbox(q - vec3<f32>(0.0, half * 0.5, 0.0), vec3<f32>(w, half * 0.5, w), 0.01);
        let south = sd_rbox(q + vec3<f32>(0.0, half * 0.5, 0.0), vec3<f32>(w, half * 0.5, w), 0.01);
        o = un(o, U2(north, 20.0));
        o = un(o, U2(south, 19.0));
    }
    // The meter: a case facing us, its scale, the needle from the pivot at the bottom.
    let c = p - m;
    let box = sd_box(c, vec3<f32>(0.36, 0.3, 0.14));
    if (box > 0.05) { return un(o, U2(box, 0.0)); }
    o = un(o, U2(sd_rbox(c, vec3<f32>(0.3, 0.24, 0.05), 0.03), 0.0));
    let pivot = vec3<f32>(0.0, -0.16, 0.06);
    let up = vec3<f32>(sin(D(8)), cos(D(8)), 0.0);
    o = un(o, U2(sd_capsule(c, pivot, pivot + up * 0.3, 0.008), 18.0));
    o = un(o, U2(sd_sphere(c - pivot, 0.025), 0.0));
    if (D(9) > -9.0) {
        let t = vec3<f32>(sin(D(9)), cos(D(9)), 0.0);
        o = un(o, U2(sd_capsule(c, pivot + t * 0.31, pivot + t * 0.36, 0.012), 2.0));
    }
    // Its scale: an arc of ticks, zero in the middle.
    let arc = c - pivot;
    let ang = atan2(arc.x, arc.y);
    if (abs(ang) < 1.1) {
        let tick = abs(fract(ang / 0.1745 + 0.5) - 0.5) * 0.1745 * length(arc.xy);
        let ring = abs(length(arc.xy) - 0.33);
        o = un(o, U2(max(max(tick - 0.004, ring - 0.025), abs(arc.z) - 0.004), 13.0));
    }
    return o;
}

fn paint_coil(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

// The magnet's field: its lines in three planes through the axis, faint violet.
fn vol_coil(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (D(6) < 0.5) { return vec4<f32>(0.0); }
    var c = vec3<f32>(0.0);
    let mid = vec3<f32>(0.0, D(4), 0.0);
    let violet = lin(INK_VIOLET);
    for (var k = 0; k < 3; k++) {
        let a = f32(k) * PI / 3.0;
        let n = vec3<f32>(-sin(a), 0.0, cos(a));
        let den = dot(rd, n);
        if (abs(den) < 1e-4) { continue; }
        let t = dot(mid - ro, n) / den;
        if (t <= 0.0 || t > tmax) { continue; }
        let q = ro + rd * t - mid;
        let rho = length(q.xz);
        let r = length(q);
        if (r < D(5) * 1.1 || r > 2.6) { continue; }
        // On a line r = L sin²θ, L = r³ / ρ² is the same all along it: lines at L doubling.
        let l = r * r * r / max(rho * rho, 1e-6);
        if (l > 9.0) { continue; }
        let f = log2(l / 0.2);
        // How far from the nearest line: the step in log₂ L over its slope (3/r and 2/ρ).
        let slope = length(vec2<f32>(3.0 / r, 2.0 / max(rho, 1e-3))) / log(2.0);
        let off = abs(fract(f + 0.5) - 0.5) / slope;
        c += violet * exp(-off * off / 0.00003) * 0.55 * smoothstep(2.6, 0.8, r);
    }
    return vec4<f32>(c, 0.0);
}
