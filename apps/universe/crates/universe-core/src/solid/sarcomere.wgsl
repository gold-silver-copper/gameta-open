// One sarcomere of the fibre, its length along x: the Z-discs at x = ±D(0),
// the M-line at 0. Nine thick (myosin) filaments in a 3 × 3 array across it,
// each with SC_K pairs of heads a half; thin (actin) filaments, beaded double
// strands, from each Z-disc inward between them. Each head's state
// D(SC_HEADS + h): 1 bound to the actin and pulling (lit), 0 detached and
// cocked. Calcium let loose in the fibre (D(1), 0 to 1) a green haze through
// the lattice. The nerve's ending on the fibre above, lit by its voltage D(2).

const SC_GAP: f32 = 0.36;
const SC_K: i32 = 12;
const SC_HEADS: i32 = 16;

fn sc_head(q: vec3<f32>, bx: f32, side: f32, bound: bool) -> f32 {
    let base = vec3<f32>(bx, side * 0.045, 0.0);
    // Bound: reaching the actin and swung toward the M-line; detached: cocked, short.
    let tip = select(vec3<f32>(bx + 0.035, side * 0.115, 0.0), vec3<f32>(bx - 0.03, side * 0.15, 0.0), bound);
    return min(sd_capsule(q, base, tip, 0.012), sd_sphere(q - tip, 0.026));
}

fn map_sarcomere(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 1.1, 0.0);
    let z = D(0);
    let bound = sd_box(p, vec3<f32>(z + 0.1, 0.75, 0.6));
    // The nerve's ending, coming down onto the fibre.
    let nerve = smin(sd_capsule(p, vec3<f32>(-0.4, 2.2, -0.2), vec3<f32>(-0.25, 0.85, 0.0), 0.06),
                     sd_sphere(p - vec3<f32>(-0.25, 0.82, 0.0), 0.13), 0.08);
    o = un(o, U2(nerve, 14.0));
    if (bound > 0.2) { return un(o, U2(bound, 0.0)); }
    // Z-discs and the M-line.
    o = un(o, U2(sd_rbox(vec3<f32>(abs(p.x) - z, p.y, p.z), vec3<f32>(0.025, 0.72, 0.58), 0.01), 11.0));
    o = un(o, U2(sd_box(p, vec3<f32>(0.01, 0.5, 0.5)), 13.0));
    // The nearest thick filament, its rod and its heads.
    let fy = clamp(round(p.y / SC_GAP), -1.0, 1.0);
    let fz = clamp(round(p.z / SC_GAP), -1.0, 1.0);
    let f = i32((fy + 1.0) * 3.0 + fz + 1.0);
    let q = vec3<f32>(p.x, p.y - fy * SC_GAP, p.z - fz * SC_GAP);
    o = un(o, U2(sd_capsule(q, vec3<f32>(-0.8, 0.0, 0.0), vec3<f32>(0.8, 0.0, 0.0), 0.04), 20.0));
    let half = select(0, 1, q.x > 0.0);
    let ax = abs(q.x);
    let k = clamp(i32(round((ax - 0.14) / 0.055)), 0, SC_K - 1);
    let bx = 0.14 + f32(k) * 0.055;
    let qa = vec3<f32>(ax, q.y, q.z);
    for (var s = 0; s < 2; s++) {
        let h = ((f * 2 + s) * 2 + half) * SC_K + k;
        let on = D(SC_HEADS + h) > 0.5;
        let d = sc_head(qa, bx, select(-1.0, 1.0, s == 1), on);
        o = un(o, U2(d, select(20.0, 2.0, on)));
    }
    // The nearest thin filament: two strands of beads, from the Z-disc inward 1.0.
    let ty = clamp(round((p.y - SC_GAP * 0.5) / SC_GAP), -2.0, 1.0) * SC_GAP + SC_GAP * 0.5;
    let t = vec3<f32>(abs(p.x), p.y - ty, p.z - fz * SC_GAP);
    let inside = max(t.x - z, (z - 1.0) - t.x);
    let ph = t.x * 22.0;
    let a = length(vec2<f32>(t.y - 0.016 * cos(ph), t.z - 0.016 * sin(ph))) - 0.015;
    let b = length(vec2<f32>(t.y + 0.016 * cos(ph), t.z + 0.016 * sin(ph))) - 0.015;
    o = un(o, U2(max(min(a, b), inside) * 0.8, 6.0));
    return o;
}

fn vol_sarcomere(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // Calcium: a faint green haze through the lattice, as much as is let loose.
    let ca = clamp(D(1), 0.0, 1.0);
    if (ca <= 0.001) { return vec4<f32>(0.0); }
    let lo = vec3<f32>(-D(0), -0.7, -0.55);
    let hi = vec3<f32>(D(0), 0.7, 0.55);
    let inv = 1.0 / rd;
    let ta = (lo - ro) * inv;
    let tb = (hi - ro) * inv;
    let t0 = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), max(min(ta.z, tb.z), 0.0));
    let t1 = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), min(max(ta.z, tb.z), tmax));
    let thick = max(t1 - t0, 0.0);
    return vec4<f32>(lin(vec3<f32>(0.45, 0.87, 0.56)) * ca * thick * 0.12, 0.0);
}

// The nerve's ending lit by its voltage, cool at rest to hot at the peak.
fn paint_sarcomere(p: vec3<f32>) -> vec3<f32> {
    let t = clamp((D(2) + 80.0) / 130.0, 0.0, 1.0);
    return mix(lin(vec3<f32>(0.44, 0.73, 1.0)), lin(vec3<f32>(1.0, 0.40, 0.36)), t) * (0.15 + 1.5 * t * t);
}
