// Scene 01: zugfeder. The mainspring in its open barrel. For four bars the
// arbor winds (the click ticking over the ratchet each beat) and the coils
// pack round the arbor; then the arbor is held, the spring lets go, the
// coils spread back to the wall and the barrel's teeth drive the centre
// pinion a tick a beat.

var<private> u01_arb: f32;  // arbor angle (the spring's inner end)
var<private> u01_drum: f32; // barrel angle (the spring's outer end)
var<private> u01_w: f32;    // how wound, 0..1

fn u01_tick(b: f32) -> f32 {
    let f = fract(b);
    return floor(b) + smoothstep(0.0, 0.18, f) + 0.05 * sin(min(f, 0.5) * 40.0) * exp(-f * 14.0);
}

fn u01_time(b: f32) {
    // wind for 15 beats, then run down for the rest
    let wb = clamp(b - 0.5, 0.0, 15.0);
    let rb = max(b - 16.0, 0.0);
    u01_arb = -u01_tick(wb) * TAU / 6.0;
    u01_drum = -u01_tick(rb) * TAU / 10.0;
    u01_w = clamp(0.1 + (u01_drum - u01_arb) / (2.5 * TAU) * 0.9, 0.0, 1.0);
}

// The barrel at the origin, axis y: the toothed drum, its arbor, and with
// `open` the mainspring showing (else the cover).
fn u01_barrel(q: vec3<f32>, res0: vec2<f32>, open: bool) -> vec2<f32> {
    var res = res0;
    let rr = length(q.xz);
    // the teeth, 80, round the drum's foot
    res = un(res, U2(max(sd_gear(q, 80.0, 1.04, 0.045, u01_drum), 0.85 - rr), 1.0));
    // the drum: wall and floor
    let v = rot2(-u01_drum) * q.xz;
    var drum = max(abs(rr - 0.92) - 0.04, abs(q.y - 0.12) - 0.17);
    drum = min(drum, max(rr - 0.96, abs(q.y + 0.03) - 0.02));
    // a fine engine turning on the wall's top, the hook slot inside
    res = un(res, U2(drum, 1.0));
    if (!open) {
        let cov = max(sd_cyl(q - vec3<f32>(0.0, 0.29, 0.0), 0.9, 0.012), -(rr - 0.2));
        let sun = 0.002 * sin(atan2(v.y, v.x) * 60.0) * smoothstep(0.3, 0.8, rr);
        res = un(res, U2(cov - sun, 1.0));
    }
    // the arbor, steel, with its hook
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 0.15, 0.0), 0.16, 0.2), 7.0));
    if (open && rr - 0.9 < res.x) {
        // the spring: an Archimedean spiral of 12 coils between r_in and
        // r_out, packed at the arbor when wound, at the wall when let down;
        // its inner end turns with the arbor, the outer with the drum
        let n = 12.0;
        let pack = n * 0.024;
        let ri = mix(0.86 - pack, 0.17, u01_w);
        let ro = mix(0.86, 0.17 + pack, u01_w);
        let t = clamp((rr - ri) / (ro - ri), 0.0, 1.0);
        let ang = atan2(q.z, q.x) - mix(u01_arb, u01_drum, t);
        let k = t * n - ang / TAU;
        let sp = (ro - ri) / n;
        var d = (abs(fract(k) - 0.5) * sp - 0.006) * 0.7;
        d = max(d, abs(q.y - 0.12) - 0.13);
        d = max(d, max(rr - ro, ri - rr));
        // the loose outer turn to the wall when wound: a ring
        let loose = max(abs(rr - mix(0.86, 0.62, u01_w * u01_w)) - 0.006, abs(q.y - 0.12) - 0.13);
        d = min(d, max(loose, -(rr - ro - 0.01)));
        res = un(res, U2(d, 11.0));
    }
    return res;
}

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.15 + u03_perlage(p.xz), 0.0);
    if (p.y > 0.75) { return un(res, U2(p.y - 0.65, 0.0)); }
    if (length(p.xz) - 1.15 < res.x) {
        res = u01_barrel(p, res, true);
        // the ratchet wheel on the arbor's square, and the click
        let rq = p - vec3<f32>(0.0, 0.42, 0.0);
        res = un(res, U2(sd_gear(rq, 30.0, 0.22, 0.03, -u01_arb), 7.0));
    }
    // the click: a pawl on the ratchet that lifts each tooth and drops
    let cq = p - vec3<f32>(-0.3, 0.42, 0.2);
    let lift = 0.12 * fract(-u01_arb / (TAU / 30.0));
    let cv = rot2(-0.5 - lift) * cq.xz;
    res = un(res, U2(sd_rbox(vec3<f32>(cv.x - 0.12, cq.y, cv.y), vec3<f32>(0.14, 0.03, 0.03), 0.01), 11.0));
    // the centre pinion and wheel the teeth drive
    let dir = 0.6;
    let cc = vec3<f32>(cos(dir), 0.0, sin(dir)) * 1.17;
    let cq2 = p - cc;
    if (length(cq2.xz) - 0.85 < res.x) {
        let a = u02_mesh(u01_drum, 80.0, 10.0, dir);
        res = un(res, U2(sd_gear(cq2, 10.0, 0.13, 0.06, a), 7.0));
        res = un(res, U2(sd_cyl(cq2, 0.04, 0.4), 7.0));
        res = un(res, U2(sd_gear(cq2 - vec3<f32>(0.0, -0.11, 0.0), 64.0, 0.768, 0.02, a), 1.0));
    }
    return res;
}

fn look_01() -> Look {
    u01_time(B);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(-0.5, 0.5, k);
    let r = mix(2.6, 3.0, k);
    let at = vec3<f32>(0.3 * k, 0.0, 0.25 * k);
    let eye = at + vec3<f32>(sin(a) * r * 0.55, r, -cos(a) * r * 0.75);
    var l = look_default(eye, at);
    l.fov = 0.8;
    l.top = vec3<f32>(0.09, 0.075, 0.06);
    l.bottom = vec3<f32>(0.008, 0.006, 0.004);
    l.key = normalize(vec3<f32>(0.45, 0.85, -0.45));
    l.key_col = vec3<f32>(1.0, 0.93, 0.82) * 1.15;
    return l;
}
