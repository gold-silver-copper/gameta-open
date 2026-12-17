// Scene 03: fahrwerk. A main undercarriage leg folding inward into the
// wing: the jack pulls the oleo strut up about its pivot, the side brace
// breaks at its knee (its red lock released first), the oleo's piston
// slides out unloaded, the wheel ends flat in its well and the door
// closes under it; then it all comes down again and locks on the beat.
// Span x (tip at +x), chord z (leading edge at +z), y up.

const L03_LB: f32 = 0.86;

var<private> l03_k: f32;     // 0 down, 1 up
var<private> l03_door: f32;  // 0 open, 1 closed
var<private> l03_lock: f32;
var<private> l03_ext: f32;

// strut-local (y down along the leg) to world, in the xy plane
fn l03_w(l: vec2f) -> vec2f { return vec2f(1.0, -0.05) + rot2(-l03_k * PI * 0.5) * l; }

fn map_03(p: vec3f) -> vec2f {
    var r = U2(1e5, 2.0);
    let bound = sd_box(p - vec3f(0.3, -0.6, 0.0), vec3f(2.4, 1.3, 1.4));
    if (bound > 0.2) { return U2(bound, 6.0); }
    // the wing: a thick section, its well open below, cut away in front of the spar
    let prof = 0.27 * (1.0 - pow(abs(p.z / 1.35), 2.0)) - 0.01;
    var wing = max(abs(p.y - 0.02) - prof, max(abs(p.z) - 1.35, abs(p.x - 0.3) - 2.2));
    let well = sd_box(p - vec3f(0.0, -0.05, 0.0), vec3f(1.25, 0.21, 0.56));
    wing = max(wing, -well);
    let wcut = -1.0;
    r = un(r, U2(max(wing, wcut), select(13.0, 3.0, wcut > wing - 0.004)));
    let spar = sd_box(p - vec3f(0.3, 0.0, -0.62), vec3f(2.2, 0.24, 0.04));
    r = un(r, U2(spar, 6.0));
    // the leg, in its own frame: l.y = metres down the leg
    let lq = rot2(l03_k * PI * 0.5) * (p.xy - vec2f(1.0, -0.05));
    let lv = vec3f(lq.x, -lq.y, p.z);
    // trunnion, cylinder, chrome piston, fork, axle
    var leg = max(length(vec2f(lv.y, lv.z)) - 0.08, abs(lv.x) - 0.2);
    leg = min(leg, sd_cyl(vec3f(lv.x, lv.y - 0.45, lv.z), 0.09, 0.45));
    r = un(r, U2(leg, 13.0));
    let ext = l03_ext;
    let pis = sd_cyl(vec3f(lv.x, lv.y - (0.95 + ext * 0.5), lv.z), 0.06, 0.25 + ext * 0.5);
    r = un(r, U2(pis, 7.0));
    let ay = 1.35 + ext;
    let fork = sd_capsule(lv, vec3f(0.0, ay - 0.15, 0.0), vec3f(0.14, ay, 0.0), 0.04);
    r = un(r, U2(min(fork, max(length(vec2f(lv.y - ay, lv.z)) - 0.04, abs(lv.x) - 0.17)), 0.0));
    // torque links, front of the leg: a scissor that opens as the piston slides
    let ta = vec3f(0.0, 0.82, 0.1);
    let tb = vec3f(0.0, ay - 0.2, 0.1);
    let tk = (ta + tb) * 0.5 + vec3f(0.0, 0.0, 0.12 + 0.2 * (0.35 - ext));
    r = un(r, U2(min(sd_capsule(lv, ta, tk, 0.025), sd_capsule(lv, tk, tb, 0.025)), 0.0));
    // the wheel: axle along the leg's x, tyre and hub
    let wq = vec3f(lv.x, lv.y - ay, lv.z);
    let tyre = length(vec2f(length(wq.yz) - 0.36, wq.x * 1.3)) - 0.11;
    r = un(r, U2(tyre, 2.0));
    var hubw = max(length(wq.yz) - 0.27, abs(wq.x) - 0.07);
    hubw = max(hubw, -(length(sector(wq.yz, 6.0) - vec2f(0.17, 0.0)) - 0.05));
    r = un(r, U2(hubw, 0.0));
    // the leg fairing: a plate on the leg's outer face
    let fair = sd_box(vec3f(lv.x + 0.13, lv.y - 0.55, lv.z), vec3f(0.012, 0.55, 0.22));
    r = un(r, U2(fair, 13.0));
    // the side brace: two links from the wing to the leg, the knee folding up
    let s = l03_w(vec2f(0.0, -0.7));
    let dv = s - vec2f(-0.55, -0.12);
    let d = length(dv);
    let h = sqrt(max(L03_LB * L03_LB - d * d * 0.25, 0.0));
    let nrm = vec2f(-dv.y, dv.x) / d;
    let k1 = vec2f(-0.55, -0.12) + dv * 0.5 + nrm * h;
    let knee = select(k1, vec2f(-0.55, -0.12) + dv * 0.5 - nrm * h, nrm.y * h < 0.0);
    let bz = -0.18;
    let br = min(sd_capsule(p, vec3f(vec2f(-0.55, -0.12), bz), vec3f(knee, bz), 0.04), sd_capsule(p, vec3f(knee, bz), vec3f(s, bz), 0.04));
    r = un(r, U2(br, 0.0));
    r = un(r, U2(length(p - vec3f(knee, bz)) - 0.06, 7.0));
    // the lock: a red latch closing over the straight knee
    let lockp = vec3f(knee, bz) + vec3f(0.0, 0.12 * (1.0 - l03_lock) + 0.04, 0.0);
    r = un(r, U2(sd_rbox(p - lockp, vec3f(0.1, 0.03, 0.06), 0.015), 3.0));
    // the jack: from the wing outboard to a lug on the leg
    let ja = l03_w(vec2f(0.0, -0.3));
    let jm = mix(vec2f(1.85, 0.08), ja, 0.5);
    r = un(r, U2(sd_capsule(p, vec3f(vec2f(1.85, 0.08), 0.12), vec3f(jm, 0.12), 0.06), 6.0));
    r = un(r, U2(sd_capsule(p, vec3f(jm, 0.12), vec3f(ja, 0.12), 0.03), 7.0));
    // the door: hinged at the well's inboard edge, swinging shut under the wheel
    let dq = rot2(-(1.0 - l03_door) * PI * 0.5) * (p.xy - vec2f(-1.25, -0.27));
    let door = sd_box(vec3f(dq.x - 0.62, dq.y, p.z), vec3f(0.62, 0.015, 0.54));
    r = un(r, U2(door, 13.0));
    return r;
}

fn look_03() -> Look {
    // up over beats 4-12, the door shuts 12-15; it opens at 18, down by 28, locks
    l03_k = smoothstep(4.0, 12.0, B) * (1.0 - smoothstep(19.5, 28.0, B));
    l03_door = smoothstep(12.0, 15.0, B) * (1.0 - smoothstep(18.0, 20.0, B));
    l03_lock = 1.0 - smoothstep(3.0, 4.0, B) + smoothstep(28.0, 28.4, B);
    l03_ext = mix(0.05, 0.3, smoothstep(0.0, 0.25, l03_k));
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = mix(0.15, 0.55, smoothstep(0.0, 1.0, k));
    let at = vec3f(0.35, -0.65, 0.0);
    var l = look_default(at + vec3f(3.3 * sin(a), -1.5, 3.3 * cos(a)), at);
    l.fov = 0.9;
    l.key = normalize(vec3f(0.4, 0.5, 0.8));
    l.top = vec3f(0.12, 0.14, 0.17);
    return l;
}
