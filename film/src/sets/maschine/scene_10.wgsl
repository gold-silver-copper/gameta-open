// Scene 10: der Kreiskolbenmotor. A rotary engine, its front plate cut
// away in signal red: the three-flanked rotor orbits in the epitrochoid
// housing, its internal gear rolling round the fixed pinion, so the
// eccentric shaft turns three times for each turn of the rotor. Each beat
// a chamber reaches its smallest at the plugs, and fires.

const S10_E: f32 = 0.14;  // eccentricity
const S10_R: f32 = 1.0;   // generating radius

// The shaft angle: one turn a beat, top dead centre at the plugs (-y) on it.
fn s10_shaft() -> f32 { return B * TAU - PI * 0.5; }

// The epitrochoid's signed distance (inside negative), by a few steps
// toward the curve parameter whose point lies in q's direction.
fn s10_trochoid(q: vec2<f32>, R: f32) -> f32 {
    let aq = atan2(q.y, q.x);
    var t = aq;
    var pt = vec2<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        pt = vec2<f32>(S10_E * cos(3.0 * t) + R * cos(t), S10_E * sin(3.0 * t) + R * sin(t));
        let ap = atan2(pt.y, pt.x);
        var da = aq - ap;
        da = da - TAU * round(da / TAU);
        t += da;
    }
    pt = vec2<f32>(S10_E * cos(3.0 * t) + R * cos(t), S10_E * sin(3.0 * t) + R * sin(t));
    return (length(q) - length(pt)) * 0.85;
}

// A spur gear's outline in 2D.
fn s10_gear2d(xz: vec2<f32>, n: f32, r: f32) -> f32 {
    let m = r * 2.0 / n;
    let s = sector(xz, n);
    let tx = s.x - r;
    let w = mix(0.62, 0.32, clamp((tx + m) / (2.0 * m), 0.0, 1.0)) * m;
    let tooth = max(abs(s.y) - w, abs(tx) - m);
    return min(length(xz) - (r - m * 0.9), tooth);
}

// The rotor's outline in its own frame: three shallow arcs between apexes.
fn s10_rotor2d(q: vec2<f32>) -> f32 {
    let s = sector(rot2(-PI / 3.0) * q, 3.0);
    return length(s - vec2<f32>(-2.565 * 0.97, 0.0)) - 3.185 * 0.97;
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    let bound = sd_box(p - vec3<f32>(0.0, -0.15, 0.25), vec3<f32>(1.75, 1.75, 1.0));
    var r = U2(p.y + 1.85, 2.0);
    if (bound > 0.2) {
        return un(r, U2(bound, 0.0));
    }
    let th = s10_shaft();
    let ph = th / 3.0;
    let c = S10_E * vec2<f32>(cos(th), sin(th));
    let q = p.xy;
    let cav = s10_trochoid(q, S10_R + 0.01);

    // the housing ring and the back plate
    let outer = sd_rbox(vec3<f32>(q, 0.0), vec3<f32>(1.5, 1.22, 1.0), 0.18);
    let ring = max(max(outer, -cav), abs(p.z) - 0.3);
    let back = max(outer, abs(p.z + 0.4) - 0.1);
    // the upper half of the housing cut away down to its mid plane: the
    // section red
    let cutp = max(0.05 - p.z, 0.02 - p.y);
    let hs = max(min(ring, back), -cutp);
    r = un(r, U2(hs, select(0.0, 3.0, -cutp > min(ring, back) - 0.004)));
    // bolts round the housing
    let bq = vec2<f32>(abs(q.x) - 1.32, abs(q.y) - 1.04);
    r = un(r, U2(sd_cyl(vec3<f32>(bq.x, p.z - 0.5, bq.y), 0.07, 0.04), 7.0));

    // the rotor, in its own frame
    let qr = rot2(-ph) * (q - c);
    var rot = s10_rotor2d(qr);
    let sq = sector(qr, 3.0);
    let sf = sector(rot2(-PI / 3.0) * qr, 3.0);
    // a combustion recess in each flank
    rot = max(rot, -sd_box(vec3<f32>(sf.x - 0.6, sf.y, p.z), vec3<f32>(0.04, 0.28, 0.16)));
    var rotor = max(rot, abs(p.z) - 0.28);
    // the internal gear's recess on the front face and the bearing bore
    let ig = s10_gear2d(qr, 30.0, 3.0 * S10_E);
    rotor = max(rotor, -max(ig, 0.12 - p.z));
    rotor = max(rotor, -(length(q - c) - 0.31));
    r = un(r, U2(rotor, 6.0));
    // apex seals
    let seal = sd_box(vec3<f32>(sq.x - 0.955, sq.y, p.z), vec3<f32>(0.02, 0.014, 0.285));
    r = un(r, U2(seal, 7.0));

    // the fixed pinion, the eccentric lobe and the shaft
    let pin = max(max(s10_gear2d(q, 20.0, 2.0 * S10_E), -(length(q) - 0.15)), abs(p.z - 0.24) - 0.1);
    r = un(r, U2(pin, 1.0));
    let lobe = max(length(q - c) - 0.3, abs(p.z + 0.08) - 0.18);
    r = un(r, U2(lobe, 0.0));
    let shaft = max(length(q) - 0.12, abs(p.z - 0.3) - 0.85);
    r = un(r, U2(shaft, 7.0));
    // the counterweight out front turns with the shaft: three times the rotor
    let cw = rot2(-th) * q;
    var wt = max(length(q) - 0.36, abs(p.z - 1.05) - 0.045);
    wt = max(wt, cw.x - 0.12);
    r = un(r, U2(wt, 3.0));
    r = un(r, U2(sd_cyl(vec3<f32>(q.x, p.z - 1.05, q.y), 0.17, 0.07), 7.0));

    // the spark plugs below, at the minor axis
    let pl = vec3<f32>(abs(p.x) - 0.2, p.y + 1.35, p.z);
    let plug = min(sd_cyl(pl, 0.07, 0.22), sd_cyl(pl + vec3<f32>(0.0, 0.3, 0.0), 0.045, 0.1));
    r = un(r, U2(plug, 4.0));
    r = un(r, U2(sd_cyl(pl - vec3<f32>(0.0, 0.17, 0.0), 0.09, 0.05), 7.0));
    // the spark and the burning charge, each beat
    let f = fract(B);
    if (f < 0.45) {
        let spark = length(vec3<f32>(abs(p.x) - 0.2, p.y + 0.87, p.z)) - 0.03 - 0.12 * (1.0 - f / 0.45);
        // the charge burning in the chamber between housing and flank (not
        // inside the rotor), its front spreading out from the plugs
        let inset = 0.015;
        var fire = max(max(cav + inset, -rot + inset), abs(p.z) - 0.27);
        fire = max(fire, length(p.xy - vec2<f32>(0.0, -0.9)) - 0.35 - 1.6 * f);
        r = un(r, U2(min(spark, fire), select(8.0, 9.0, spark < fire)));
    }
    return r;
}

fn look_10() -> Look {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.55, 0.45, smoothstep(0.0, 1.0, k));
    let d = mix(3.6, 4.4, k);
    let at = vec3<f32>(0.0, -0.2, 0.2);
    let eye = at + vec3<f32>(sin(a) * d, mix(1.0, 0.4, k), cos(a) * d);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.key = normalize(vec3<f32>(0.4, 0.8, 0.6));
    return l;
}
