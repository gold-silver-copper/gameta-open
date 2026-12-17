// Scene 09: horchgeraet. The bow from below: a horseshoe of hydrophones
// round the keel either side. A ship's noise arrives as rings across the
// sea; each hydrophone lights as the front reaches it, the far ones last.
// Inside, the compensator turns: its brush finds the bearing at which
// the delays line up, a new contact every two bars.

var<private> t09_brg: f32;   // the true bearing
var<private> t09_comp: f32;  // the compensator's, following it

const T09_Y: f32 = -0.5;

// The source: a ship off the bow, a few lengths out at the bearing.
fn t09_src() -> vec3f { return vec3f(sin(t09_brg) * 4.5, T09_Y, cos(t09_brg) * 4.5 + 6.0); }

// The waves: three spherical fronts in flight at once, each growing from
// the source to T09_RMAX; age 0..1.
const T09_RMAX: f32 = 13.0;
fn t09_age(i: i32) -> f32 { return fract(B * 0.05 + f32(i) / 3.0); }

fn map_09(p: vec3f) -> vec2f {
    var r = t00_boat(p, 2.0, 0.75, 0.0);
    let boat = r.x;
    let src = t09_src();
    let bound = sd_box(p - vec3f(0.0, 0.0, 3.0), vec3f(4.0, 1.5, 4.0));
    if (bound < r.x) {
        // the hydrophones: discs in a row each side along the keel
        let k = clamp(round((p.z - 3.0) / 0.16), 0.0, 13.0);
        let z = 3.0 + k * 0.16;
        let rz = t00_rad(z);
        let x = sqrt(max(rz * rz - T09_Y * T09_Y, 0.0));
        let hq = vec3f(abs(p.x) - x, p.y - T09_Y, p.z - z);
        let d = length(hq) - 0.05;
        // lit while a front passes
        let dist = length(vec3f(sign(p.x) * x, T09_Y, z) - src);
        var lit = 1.0;
        for (var i = 0; i < 3; i++) {
            if (abs(dist - t09_age(i) * T09_RMAX) < 0.25) { lit = 9.0; }
        }
        r = un(r, U2(d, lit));
        // the compensator in the opened hull: a disc of contacts, the brush
        let cq = p - vec3f(0.12, -0.15, 2.0);
        let disc = sd_cyl(cq, 0.35, 0.04);
        r = un(r, U2(disc, 4.0));
        let cs = sector(cq.xz, 28.0);
        r = un(r, U2(sd_box(vec3f(cs.x - 0.3, cq.y - 0.045, cs.y), vec3f(0.03, 0.01, 0.012)), 5.0));
        let bq = vec3f(rot2(-t09_comp) * cq.xz, cq.y - 0.07).xzy;
        let brush = sd_box(bq - vec3f(0.0, 0.0, 0.16), vec3f(0.025, 0.02, 0.16));
        r = un(r, U2(min(brush, sd_cyl(bq, 0.05, 0.05)), 1.0));
        r = un(r, U2(sd_cyl(cq - vec3f(0.0, 0.3, 0.0), 0.02, 0.3), 7.0));
        // its handwheel on top and the bearing dial
        let wq = cq - vec3f(0.0, 0.6, 0.0);
        let wr = rot2(t09_comp) * wq.xz;
        r = un(r, U2(min(sd_torus(wq, 0.14, 0.015), max(length(vec2f(sector(wr, 4.0).y, wq.y)) - 0.01, length(wr) - 0.14)), 3.0));
    }
    // the sound: thin spherical shells spreading from the source, thinning
    // as they grow. Drawn where they cross a skin over the boat, so each
    // reads as a ring sweeping over the hull and the boat stays in view.
    let dist = length(p - src);
    var shell = 1e5;
    for (var i = 0; i < 3; i++) {
        let a = t09_age(i);
        shell = min(shell, abs(dist - a * T09_RMAX) - 0.03 * (1.0 - a) * smoothstep(0.0, 0.05, a));
    }
    r = un(r, U2(max(shell, abs(boat) - 0.012), 9.0));
    return r;
}

fn look_09() -> Look {
    let nb = LEN * 125.0 / 60.0;
    let b = B * 32.0 / nb;
    let k = floor(b / 8.0);
    t09_brg = 0.9 * sin(k * 2.1 + 0.5);
    let prev = 0.9 * sin((k - 1.0) * 2.1 + 0.5);
    t09_comp = mix(prev, t09_brg, smoothstep(1.0, 6.0, b - k * 8.0));
    let a = 0.5 + 0.35 * smoothstep(0.0, 32.0, b);
    let at = vec3f(0.0, -0.35, 2.9);
    var l = t00_look(at + vec3f(3.8 * cos(a), -1.6, 3.8 * sin(a) - 1.0), at);
    l.fov = 1.05;
    l.key = normalize(vec3f(0.5, 0.6, 0.6));
    return l;
}
