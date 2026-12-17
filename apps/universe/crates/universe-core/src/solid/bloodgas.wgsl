// Breathing sets the blood's pH: an air sac on the left (its front cut away)
// with carbon dioxide (gold) as dense as D(0) (mmHg over 100) and oxygen (blue)
// as dense as D(1) (mmHg over 150); a beaker of blood on the right, its front
// cut away, holding bicarbonate (blue, charged) and dissolved carbon dioxide
// (gold) on one scale, D(2) and D(3) (mmol/L over 60); a pH electrode in
// it, wired to a meter whose needle stands at D(4), the pH (6.8 to 7.8 across
// the dial).

const BG_SAC: vec3<f32> = vec3<f32>(-1.35, 0.45, 0.0);
const BG_CUP: vec3<f32> = vec3<f32>(0.75, 0.0, 0.2);
const BG_METER: vec3<f32> = vec3<f32>(1.75, 0.55, -0.5);

fn bg_lattice(p: vec3<f32>, g: f32, a: f32, b: f32, ma: f32, mb: f32, salt: f32) -> vec2<f32> {
    let cell = floor(p / g);
    let mid = (cell + 0.5) * g + (hash3(cell + salt) - 0.5) * g * 0.35;
    var o = U2(max(g * 0.5 - max(max(abs(p.x - (cell.x + 0.5) * g), abs(p.y - (cell.y + 0.5) * g)), abs(p.z - (cell.z + 0.5) * g)), 0.0) + 0.02, 0.0);
    let lot = hash(cell + vec3<f32>(salt, 2.0, 5.0));
    if (lot < a) {
        o = un(o, U2(sd_sphere(p - mid, g * 0.2), ma));
    } else if (lot < a + b) {
        o = un(o, U2(sd_sphere(p - mid, g * 0.2), mb));
    }
    return o;
}

fn map_bloodgas(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.3, 0.0);
    // The air sac.
    let s = p - BG_SAC;
    let r = length(s);
    o = un(o, U2(max(abs(r - 0.72) - 0.03, s.z - 0.1), 3.0));
    o = un(o, U2(sd_capsule(s, vec3<f32>(0.0, 0.7, -0.1), vec3<f32>(0.1, 1.2, -0.2), 0.12), 3.0));
    if (r < 0.68 && s.z < 0.1) {
        o = un(o, bg_lattice(p, 0.1, D(0) * 0.35, D(1) * 0.35, 18.0, 4.0, 1.0));
    } else {
        o.x = min(o.x, max(r - 0.68, s.z - 0.1) + 0.01);
    }
    // The beaker and its blood.
    let c = p - BG_CUP;
    let rc = length(c.xz);
    o = un(o, U2(max(max(abs(rc - 0.55) - 0.02, abs(c.y - 0.5) - 0.5), c.z), 13.0));
    o = un(o, U2(sd_cyl(c - vec3<f32>(0.0, 0.0, 0.0), 0.57, 0.02), 13.0));
    if (rc < 0.52 && c.y < 0.75 && c.y > 0.02 && c.z < 0.0) {
        o = un(o, bg_lattice(p, 0.085, D(2), D(3), 15.0, 18.0, 9.0));
    } else {
        o.x = min(o.x, max(max(rc - 0.52, abs(c.y - 0.385) - 0.365), c.z) + 0.01);
    }
    // The electrode, its wire and the meter with its dial and needle.
    let tip = BG_CUP + vec3<f32>(0.15, 0.15, -0.25);
    o = un(o, U2(sd_capsule(p, tip, tip + vec3<f32>(0.0, 1.0, 0.0), 0.035), 13.0));
    o = un(o, U2(sd_capsule(p, tip + vec3<f32>(0.0, 1.0, 0.0), BG_METER + vec3<f32>(-0.3, 0.3, 0.0), 0.012), 13.0));
    let m = p - BG_METER;
    o = un(o, U2(sd_rbox(m, vec3<f32>(0.42, 0.34, 0.1), 0.04), 30.0));
    o = un(o, U2(sd_rbox(m - vec3<f32>(0.0, 0.02, 0.1), vec3<f32>(0.34, 0.25, 0.01), 0.01), 14.0));
    // Ticks every 0.2 of pH, the needle from the dial's foot.
    let pivot = vec3<f32>(0.0, -0.18, 0.12);
    for (var k = 0; k <= 5; k++) {
        let a = -0.9 + 1.8 * f32(k) / 5.0;
        let d = vec3<f32>(sin(a), cos(a), 0.0);
        o = un(o, U2(sd_capsule(m, pivot + d * 0.34, pivot + d * 0.4, 0.008), 13.0));
    }
    let a = -0.9 + 1.8 * clamp((D(4) - 6.8) / 1.0, 0.0, 1.0);
    let d = vec3<f32>(sin(a), cos(a), 0.0);
    o = un(o, U2(sd_capsule(m, pivot, pivot + d * 0.37, 0.012), 5.0));
    return o;
}

fn vol_bloodgas(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The meter's face, lit pale.
fn paint_bloodgas(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.55, 0.55, 0.5); }
