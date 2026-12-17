// Scene 06: triebwerk. An axial-flow jet seen from the side, its casing
// cut away along its whole length (z > 0 removed, the cut red): the
// intake bullet, nine compressor stages of rotor (steel) and stator
// (brass) rows squeezing the air, the burner cans glowing with each beat,
// two turbine stages, the exhaust cone. One shaft turns it all.
// Axis x, intake at x = -4.6.

var<private> l06_spin: f32;

fn l06_row(q: vec3f, n: f32, r0: f32, r1: f32, w: f32, twist: f32, a: f32) -> f32 {
    let yz = rot2(a) * q.yz;
    let s = sector(yz, n);
    let t = twist * (s.x - r0) / (r1 - r0) + 0.7;
    let bq = rot2(t) * vec2f(q.x, s.y);
    let blade = max(sd_box(vec3f(bq, 0.0), vec3f(w, 0.012 + 0.012 * (r1 - s.x), 1.0)), abs(s.x - 0.5 * (r0 + r1)) - 0.5 * (r1 - r0));
    return blade * 0.7;
}

fn l06_pulse() -> f32 { return exp(-fract(B) * 3.0); }

fn map_06(p: vec3f) -> vec2f {
    var r = U2(p.y + 2.2, 2.0);
    let rr = length(p.yz);
    let bound = max(rr - 1.55, abs(p.x) - 4.9);
    if (bound > 0.2) { return un(r, U2(bound, 6.0)); }
    // the casing: inlet lip, compressor case tapering, burner bulge, jet pipe
    let x = p.x;
    let rc = 1.25 - 0.3 * smoothstep(-3.6, -0.6, x) + 0.25 * smoothstep(-0.8, 0.0, x) - 0.3 * smoothstep(1.6, 2.4, x) - 0.1 * smoothstep(3.0, 4.6, x);
    var cas = max(abs(rr - rc - 0.08) - 0.05, abs(x) - 4.6);
    cas = min(cas, length(vec2f(rr - 1.33, x + 4.6)) - 0.1);
    // flanges between the sections
    let fx = abs(abs(x - 0.5) - 1.1);
    cas = min(cas, max(max(abs(rr - rc - 0.13) - 0.06, fx - 0.04), 0.0));
    let cut = p.z;
    r = un(r, U2(max(cas, cut), select(6.0, 3.0, cut > cas - 0.004)));
    // the shaft, the intake bullet, the drum and the exhaust cone (spinning parts in chrome)
    var hub = max(rr - 0.14, abs(x) - 4.0);
    let nose = length(vec2f(rr, (x + 4.25) * 0.6)) - 0.42;
    hub = min(hub, max(nose, x + 4.25));
    let rh = mix(0.42, 0.66, smoothstep(-3.6, -0.6, x));
    hub = min(hub, max(rr - rh, max(-x - 4.25, x + 0.6)));
    let cone = max(rr - 0.55 * clamp((4.4 - x) / 1.6, 0.0, 1.0), max(2.6 - x, x - 4.4));
    r = un(r, U2(min(hub, cone), 7.0));
    // compressor: rotor rows on even stages, stator rows on odd
    let cx = x + 3.6;
    let cb = abs(cx - 1.5) - 1.65;
    if (cb > 0.1) {
        r.x = min(r.x, cb);
    } else {
        let k = clamp(round(cx / 0.18), 0.0, 17.0);
        let lx = cx - k * 0.18;
        let rotor = (i32(k) % 2) == 0;
        let r0 = mix(0.42, 0.66, k / 17.0);
        let r1 = mix(1.22, 0.93, k / 17.0);
        let a = select(0.11 * k, l06_spin + k, rotor);
        let row = l06_row(vec3f(lx, p.y, p.z), 22.0 + k * 2.0, r0, r1, 0.045, select(-0.5, 0.5, rotor), a);
        r = un(r, U2(select(max(row, cut), row, rotor), select(1.0, 0.0, rotor)));
    }
    // the burner: cans round the shaft, each a liner with a flame inside
    let bq = vec3f(x - 0.75, sector(p.yz, 8.0));
    let can = length(vec2f(bq.y - 0.95, bq.z)) - 0.22 + 0.1 * smoothstep(0.5, 0.9, abs(bq.x));
    let liner = max(abs(can) - 0.02, abs(bq.x) - 0.9);
    let holes = length(vec2f(fract(bq.x * 6.0) - 0.5, (atan2(bq.z, bq.y - 0.95) / 0.8)) ) - 0.25;
    r = un(r, U2(max(max(liner, -holes), cut), 5.0));
    let fl = l06_pulse();
    // the flame: a tongue from the injector, widest near it, its edge flickering
    let fu = clamp((bq.x + 0.8) / 1.6, 0.0, 1.0);
    let flick = 0.025 * sin(bq.x * 23.0 - T * 31.0 + bq.z * 17.0) * sin(bq.y * 19.0 + T * 23.0);
    let fr = (0.15 + 0.05 * fl) * sqrt(fu) * (1.0 - 0.6 * fu) + flick;
    let flame = (length(vec2f(bq.y - 0.95, bq.z)) - fr) * 0.7;
    r = un(r, U2(max(max(flame, abs(bq.x) - 0.8), cut + 0.05), 8.0));
    r = un(r, U2(sd_capsule(bq, vec3f(-0.95, 0.95, 0.0), vec3f(-1.2, 0.95, 0.0), 0.04), 1.0));
    // the turbine: two stages, stubby, roots glowing
    let tx = x - 2.05;
    let tb = abs(tx - 0.275) - 0.475;
    if (tb > 0.1) {
        r.x = min(r.x, tb);
    } else {
        let k = clamp(round(tx / 0.18), 0.0, 3.0);
        let lx = tx - k * 0.18;
        let rotor = (i32(k) % 2) == 1;
        let row = l06_row(vec3f(lx, p.y, p.z), 34.0, 0.55, 0.98, 0.05, select(0.6, -0.6, rotor), select(0.05, -l06_spin * 1.0, rotor));
        r = un(r, U2(select(max(row, cut), row, rotor), select(1.0, 5.0, rotor)));
    }
    // the hot jet leaving, pulsing
    let jf = 0.03 * sin(x * 13.0 - T * 37.0 + atan2(p.z, p.y) * 5.0) * sin(x * 7.0 - T * 21.0);
    let jet = (rr - (0.38 + 0.05 * fl) * clamp((4.8 - x) / 1.6, 0.0, 1.0) - jf) * 0.7;
    r = un(r, U2(max(jet, max(3.0 - x, x - 4.8)), 8.0));
    return r;
}

fn look_06() -> Look {
    l06_spin = T * 5.0;
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let x = mix(-3.2, 2.4, smoothstep(0.0, 1.0, k));
    let a = mix(0.15, 0.9, smoothstep(0.4, 1.0, k));
    let at = vec3f(x * 0.6, -0.1, 0.0);
    var l = look_default(at + vec3f(-4.0 * sin(a) + 0.5, 1.6, 5.4 * cos(a)), at);
    l.fov = 1.0;
    l.key = normalize(vec3f(0.3, 0.9, 0.5));
    return l;
}
