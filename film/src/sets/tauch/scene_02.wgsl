// Scene 02: tauchzellen. The boat in cross-section: the round pressure
// hull and, round it inside the outer skin, the saddle ballast tanks. The
// vents on top snap open on the beat, the air escapes as bubbles and the
// sea comes in through the flood holes at the bottom, the water rising in
// the tanks; then compressed air from the bottles blows them, the water
// pushed back out the bottom.

var<private> t02_b: f32;
var<private> t02_lev: f32;   // the water level in the tanks
var<private> t02_vent: f32;  // the vents: 0 shut, 1 open
var<private> t02_blow: f32;  // blowing: 0..1

const T02_PH: f32 = 1.0;
const T02_OH: f32 = 1.6;
const T02_Z: f32 = 0.8;      // the section's cut face

fn t02_cut(d: vec2f, p: vec3f) -> vec2f {
    let c = max(p.z - T02_Z, -p.z - 4.0);
    return U2(max(d.x, c), select(d.y, 3.0, p.z - T02_Z > d.x - 0.004));
}

// The tank space: between the hulls, below the tank tops, either side of
// the keel.
fn t02_tank(p: vec3f) -> f32 {
    let rr = length(p.xy);
    var d = max(T02_PH + 0.03 - rr, length(p.xy - vec2f(0.0, 0.05)) - T02_OH + 0.03);
    d = max(d, p.y - 0.85);
    d = max(d, 0.04 - abs(p.x));
    return d;
}

// A column of bubbles rising from x0 at y0, while `on`.
fn t02_bubbles(p: vec3f, x0: f32, y0: f32, on: f32, top: f32) -> f32 {
    if (on < 0.01) { return 1e5; }
    let q = vec3f(p.x - x0, p.y - y0, p.z + 1.6);
    // the column's box clips the bubbles; past it, step to the box
    let col = sd_box(q - vec3f(0.0, (top - 0.1) * 0.5, 0.0), vec3f(0.5, (top + 0.1) * 0.5, 2.6));
    if (col > 0.3) { return col; }
    let sp = q.y - B * 0.9;
    let k = round(sp / 0.22);
    let ly = sp - k * 0.22;
    let h = hash(vec3f(k, x0, y0));
    let zc = (fract(h * 13.7) - 0.5) * 4.0;
    let w = vec2f(sin(k * 1.7 + q.y * 3.0) * 0.08, 0.0);
    let rad = (0.04 + 0.06 * h) * on;
    return max(length(vec3f(q.x - w.x, ly, q.z - zc)) - rad, col);
}

fn map_02(p: vec3f) -> vec2f {
    let bound = max(length(p.xy) - 2.1, max(p.z - 1.0, -p.z - 4.2));
    if (bound > 0.3 && p.y < 1.2) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    let rr = length(p.xy);
    // pressure hull, outer skin with flood holes, keel, tank tops
    let ph = abs(rr - T02_PH) - 0.04;
    r = un(r, t02_cut(U2(ph, 6.0), p));
    let fz = p.z + 1.6 - 0.8 * round((p.z + 1.6) / 0.8);
    var skin = abs(length(p.xy - vec2f(0.0, 0.05)) - T02_OH) - 0.03;
    skin = max(skin, -max(abs(fz) - 0.18, p.y + 1.25));
    skin = max(skin, p.y - 1.1);
    let keel = max(max(abs(p.x) - 0.03, p.y + T02_PH - 0.1), -p.y - 1.62);
    let tops = max(max(abs(p.y - 0.87) - 0.025, T02_PH - rr), length(p.xy) - T02_OH);
    r = un(r, t02_cut(U2(min(min(skin, keel), tops), 6.0), p));
    // the deck casing above, free flooding
    let cas = max(abs(sd_box(p - vec3f(0.0, 1.3, -1.6), vec3f(0.9, 0.22, 2.7))) - 0.02, -(p.y - 1.08));
    r = un(r, t02_cut(U2(cas, 6.0), p));
    // the water in the tanks
    let water = max(t02_tank(p), p.y - t02_lev);
    r = un(r, U2(max(water, max(p.z - T02_Z, -p.z - 4.0)), 11.0));
    // the vents: a pipe up through the tank top, a valve disc that lifts
    let vq = vec3f(abs(p.x) - 1.28, p.y - 0.98, p.z + 1.6);
    let lift = t02_vent * 0.14;
    let pipe = max(abs(length(vq.xz) - 0.09) - 0.015, abs(vq.y) - 0.12);
    let disc = sd_cyl(vq - vec3f(0.0, 0.14 + lift, 0.0), 0.12, 0.018);
    let stem = sd_cyl(vq - vec3f(0.0, 0.25 + lift, 0.0), 0.012, 0.12);
    r = un(r, U2(min(pipe, stem), 7.0));
    r = un(r, U2(disc, 1.0));
    // the vent's lever and its rod down into the boat
    r = un(r, U2(sd_capsule(vec3f(abs(p.x), p.y, p.z), vec3f(1.28, 1.36 + lift, -1.6), vec3f(0.85, 1.25, -1.6), 0.02), 0.0));
    // the air bottles in the bilge and the blowing pipes up to the tanks
    let bq = vec3f(abs(p.x) - 0.35, p.y + 0.72, p.z + 1.6);
    r = un(r, t02_cut(U2(sd_capsule(bq, vec3f(0.0, 0.0, -2.0), vec3f(0.0, 0.0, 1.0), 0.13), 7.0), p));
    let pm = select(5.0, 9.0, t02_blow > 0.02 && t02_blow < 0.98);
    let ap = sd_capsule(vec3f(abs(p.x), p.y, p.z + 0.4), vec3f(0.35, -0.58, 0.0), vec3f(0.62, 0.55, 0.0), 0.025);
    let ap2 = sd_capsule(vec3f(abs(p.x), p.y, p.z + 0.4), vec3f(0.62, 0.55, 0.0), vec3f(1.15, 0.8, 0.0), 0.025);
    r = un(r, U2(min(ap, ap2), pm));
    // the deck inside and a crewman's handwheels for the vents
    r = un(r, t02_cut(U2(max(abs(p.y + 0.45) - 0.025, rr - T02_PH), 2.0), p));
    let hw = vec3f(abs(p.x) - 0.62, p.y - 0.25, p.z + 0.6);
    let wa = t02_vent * 4.0;
    let hwr = rot2(wa * sign(p.x)) * hw.xy;
    let wheel = min(sd_torus(vec3f(hwr.x, hw.z, hwr.y), 0.12, 0.014), max(length(vec2f(sector(hwr, 3.0).y, hw.z)) - 0.01, length(hwr) - 0.12));
    r = un(r, U2(wheel, 3.0));
    // bubbles: out of the vents while flooding, out the flood holes and up
    // the sides while blowing
    let vb = t02_vent * (1.0 - smoothstep(0.8, 0.86, t02_lev));
    r = un(r, U2(t02_bubbles(vec3f(abs(p.x), p.y, p.z), 1.28, 1.25, vb, 4.0), 7.0));
    let ob = smoothstep(0.0, 0.1, t02_blow) * (1.0 - smoothstep(0.9, 1.0, t02_blow));
    r = un(r, U2(t02_bubbles(vec3f(abs(p.x), p.y, p.z), 1.85, -1.4, ob, 5.5), 7.0));
    return r;
}

fn look_02() -> Look {
    let b = B * 24.0 / (LEN * 125.0 / 60.0);
    t02_b = b;
    // vents snap open on beats 2 and 3, shut on 13; blowing from 16
    t02_vent = smoothstep(2.0, 2.2, b) * (1.0 - smoothstep(13.0, 13.3, b));
    let fill = smoothstep(2.5, 12.5, b);
    t02_blow = smoothstep(15.5, 21.5, b);
    t02_lev = mix(-1.62, 0.9, fill * (1.0 - t02_blow));
    let a = 0.35 * sin(T * 0.25) + 0.25;
    var l = t00_look(vec3f(5.6 * sin(a), 0.7 + 0.3 * sin(T * 0.3), 5.6 * cos(a)), vec3f(0.0, 0.1, -0.3));
    l.fov = 0.95;
    return l;
}
