// Scene 05: schnorchel. The boat at periscope depth, the top of her hull
// and the tower; the snorkel mast swings up from its well on the deck
// until its head breaks the surface. Air runs down the mast to the
// diesels; a wave rolls over, the float in the head valve rises with it
// and shuts the intake, and lets go again as the trough comes.

var<private> t05_up: f32;    // the mast's raise: 0 down, 1 up
var<private> t05_wc: f32;    // the wave crest's z
var<private> t05_fl: f32;    // the float's lift: 1 shut

const T05_HZ: f32 = -1.2;    // the hinge
const T05_LEN: f32 = 2.9;
const T05_SURF: f32 = 2.9;

fn t05_wave(z: f32, x: f32) -> f32 {
    let dz = z - t05_wc;
    return T05_SURF + 0.06 * sin(z * 2.1 - T * 2.5 + x * 0.7) + 0.55 * exp(-dz * dz / 1.4);
}

fn map_05(p: vec3f) -> vec2f {
    let bound = sd_box(p - vec3f(0.0, 1.0, 0.0), vec3f(6.0, 3.0, 9.0));
    if (bound > 0.3) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    // the hull top, the casing, the tower
    let hull = length(p.xy - vec2f(0.0, -1.9)) - 2.0;
    r = un(r, U2(max(hull, abs(p.z) - 8.0), 6.0));
    let cas = sd_box(p - vec3f(0.0, 0.15, 0.0), vec3f(0.5, 0.12, 8.0));
    let well = sd_box(p - vec3f(0.0, 0.22, T05_HZ - 1.45), vec3f(0.14, 0.1, 1.5));
    r = un(r, U2(max(cas, -well), 6.0));
    let tq = p - vec3f(0.0, 0.9, 1.4);
    r = un(r, U2(max(sd_rbox(tq, vec3f(0.42, 0.7, 1.1), 0.2), -sd_box(tq - vec3f(0.0, 0.7, 0.0), vec3f(0.34, 0.2, 0.95))), 6.0));
    r = un(r, U2(max(length(p.xz - vec2f(0.0, 1.7)) - 0.05, abs(p.y - 1.8) - 0.5), 7.0));
    // the mast: hinged at the deck, swung by angle; cut open on x > 0
    let ang = (1.0 - t05_up) * 1.5708;
    let hq = p - vec3f(0.0, 0.3, T05_HZ);
    let myz = rot2(-ang) * hq.yz;
    let m = vec3f(hq.x, myz.x, myz.y); // y along the mast
    let mr = length(m.xz);
    var tube = max(max(abs(mr - 0.09) - 0.015, abs(m.y - T05_LEN * 0.5) - T05_LEN * 0.5), -m.x * 0.0 - 1.0);
    let tc = max(tube, m.x);
    r = un(r, U2(min(tc, max(tube, -m.x + 0.0) + 1e5 * 0.0), 0.0));
    r = un(r, U2(max(sd_cyl(m - vec3f(0.0, 0.0, 0.0), 0.11, 0.1), 0.0), 6.0));
    // the hinge pin and the ram that raises it
    r = un(r, U2(max(length(hq.yz) - 0.06, abs(hq.x) - 0.2), 7.0));
    let rp = vec3f(0.0, 0.3, T05_HZ + 0.9);
    let tip = vec3f(0.0, 0.3, T05_HZ) + vec3f(0.0, sin(1.5708 - ang) * 0.7, -cos(1.5708 - ang) * 0.7);
    r = un(r, U2(sd_capsule(p, rp, tip, 0.04), 7.0));
    // the head: a cage, the float inside, the seat it shuts on
    let hy = m.y - T05_LEN;
    let cage = max(max(abs(length(m.xz) - 0.17) - 0.012, abs(hy - 0.22) - 0.22), -max(abs(sector(m.xz, 6.0).y) - 0.05, abs(hy - 0.22) - 0.15));
    r = un(r, U2(cage, 7.0));
    let seat = length(vec2f(length(m.xz) - 0.11, hy - 0.4)) - 0.025;
    r = un(r, U2(seat, 2.0));
    let ball = length(vec3f(m.x, hy - 0.12 - t05_fl * 0.17, m.z)) - 0.11;
    r = un(r, U2(ball, 3.0));
    // the air going down the mast while the valve is open
    let open = (1.0 - t05_fl) * smoothstep(0.85, 1.0, t05_up);
    if (open > 0.05 && mr - 0.04 * open < r.x) {
        let k = m.y + B * 0.8;
        let ly = k - 0.25 * round(k / 0.25);
        let a = max(length(vec3f(m.x, ly, m.z)) - 0.04 * open, abs(m.y - T05_LEN * 0.5) - T05_LEN * 0.5);
        r = un(r, U2(a, 9.0));
    }
    // the sea surface, seen from below: a silver skin
    let surf = (abs(p.y - t05_wave(p.z, p.x)) - 0.01) * 0.6;
    r = un(r, U2(max(surf, max(abs(p.x) - 6.0, abs(p.z) - 9.0)), 7.0));
    return r;
}

fn look_05() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 24.0 / nb;
    t05_up = smoothstep(1.0, 8.0, b);
    t05_wc = mix(8.0, -9.0, smoothstep(9.0, 22.0, b));
    // the float follows the water at the head
    let head = vec3f(0.0, 0.3 + T05_LEN * t05_up + 0.3, T05_HZ - T05_LEN * (1.0 - t05_up));
    t05_fl = clamp((t05_wave(head.z, 0.0) - head.y - 0.2) / 0.25, 0.0, 1.0) * step(0.95, t05_up);
    // follow the head up, then hold it in close-up as the wave passes
    let th = t05_up * 1.5708;
    let at = vec3f(0.0, 0.3, T05_HZ) + vec3f(0.0, sin(th), -cos(th)) * (T05_LEN + 0.2);
    let a = 0.15 + 0.3 * smoothstep(0.0, 24.0, b);
    let d = mix(3.6, 1.9, smoothstep(6.0, 10.0, b));
    var l = t00_look(at + vec3f(d * cos(a), -0.35 * d, d * sin(a)), at);
    l.fov = 1.0;
    return l;
}
