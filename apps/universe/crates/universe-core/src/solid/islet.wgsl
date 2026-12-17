// Sugar held by insulin: the gut on the left (a loop cut open) with the meals'
// sugar in it as dense as D(0) (grams over 100); a vessel running right,
// opened on top, its sugar (gold) as dense as D(1) (mg/dL over 300) and its
// insulin (blue) as dense as D(2) (µU/mL over 150); behind it the pancreas's
// islet in front, its cells glowing as strongly as its share of its most,
// D(3); behind a muscle cell with D(4) sugar carriers in its membrane (one for every
// so much of the uptake: the model's side says how much).

const IS_V: f32 = 0.0;
const IS_GUT: vec3<f32> = vec3<f32>(-2.0, 0.0, 0.0);
const IS_ISLET: vec3<f32> = vec3<f32>(0.9, 0.1, 0.95);
const IS_MUSCLE: vec3<f32> = vec3<f32>(0.6, 0.0, -0.9);

fn is_sugar(p: vec3<f32>, g: f32, share: f32, salt: f32, m: f32) -> vec2<f32> {
    let cell = floor(p / g);
    let mid = (cell + 0.5) * g + (hash3(cell + salt) - 0.5) * g * 0.4;
    var o = U2(max(g * 0.5 - max(max(abs(p.x - (cell.x + 0.5) * g), abs(p.y - (cell.y + 0.5) * g)), abs(p.z - (cell.z + 0.5) * g)), 0.0) + 0.02, 0.0);
    if (hash(cell + vec3<f32>(salt, 1.0, 3.0)) < share) {
        o = un(o, U2(sd_sphere(p - mid, g * 0.2), m));
    }
    return o;
}

fn map_islet(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.4, 0.0);
    // The vessel along x, its upper half cut away, from the gut to past the muscle.
    let vq = vec2<f32>(p.y - IS_V, p.z);
    let along = abs(p.x + 0.35) - 2.15;
    o = un(o, U2(max(max(abs(length(vq) - 0.3) - 0.03, along), p.y - IS_V), 20.0));
    if (length(vq) < 0.27 && along < 0.0 && p.y < IS_V + 0.02) {
        o = un(o, is_sugar(p, 0.09, D(1) * 0.8, 1.0, 18.0));
        o = un(o, is_sugar(p + vec3<f32>(0.045), 0.09, D(2) * 0.6, 7.0, 4.0));
    } else {
        o.x = min(o.x, max(max(length(vq) - 0.27, along), p.y - IS_V - 0.02) + 0.01);
    }
    // The gut: a loop of tube cut open on top, the meal's sugar in it.
    let g = p - IS_GUT;
    let loop_d = sd_torus(g, 0.45, 0.22);
    o = un(o, U2(max(abs(loop_d) - 0.03, g.y), 6.0));
    if (loop_d < -0.03 && g.y < 0.0) {
        o = un(o, is_sugar(p, 0.08, D(0) * 0.9, 4.0, 18.0));
    } else {
        o.x = min(o.x, max(loop_d + 0.03, g.y) + 0.01);
    }
    // The islet: a ball of cells, glowing with what they make.
    let q = p - IS_ISLET;
    if (length(q) < 0.55) {
        var d = 1e3;
        for (var k = 0; k < 9; k++) {
            let c = (hash3(vec3<f32>(f32(k), 5.0, 2.0)) - 0.5) * 0.45;
            d = smin(d, sd_sphere(q - c, 0.14), 0.03);
        }
        o = un(o, U2(d, 14.0));
    } else {
        o.x = min(o.x, length(q) - 0.5);
    }
    // The muscle cell, its carriers in a row along the side facing the vessel.
    let m = p - IS_MUSCLE;
    o = un(o, U2(sd_rbox(m, vec3<f32>(1.0, 0.18, 0.28), 0.16), 1.0));
    let n = D(4);
    let k = clamp(round((m.x + 0.95) / 0.05), 0.0, 38.0);
    if (k < n) {
        let c = vec3<f32>(-0.95 + k * 0.05, 0.05, 0.28);
        o = un(o, U2(sd_capsule(m, c - vec3<f32>(0.0, 0.0, 0.03), c + vec3<f32>(0.0, 0.0, 0.03), 0.018), 11.0));
    }
    return o;
}

fn vol_islet(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_islet(p: vec3<f32>) -> vec3<f32> {
    return lin(INK_GOLD) * (0.05 + 1.6 * clamp(D(3), 0.0, 1.0));
}
