// Ziggurats' field (`ziggurat.rs`): the Multibrot set raised in terraces
// and mirrored below, one to a head of a body-centred lattice. Its block
// is `Temples::gpu`'s.

const ZIGGURAT_OUTERMOST: f32 = 0.6;
const ZIGGURAT_CLOSING: f32 = 0.55;
const ZIGGURAT_RISER: f32 = 0.8;
const ZIGGURAT_BAILOUT: f32 = 1e4;
const ZIGGURAT_ORBIT: u32 = 40u;
const ZIGGURAT_INSIDE: f32 = 1e-3;

// `z^power` for a complex `z` and a small whole power (`power_of`).
fn ziggurat_power_of(z: vec2<f32>, power: u32) -> vec2<f32> {
    var w = z;
    for (var i = 1u; i < power; i++) {
        w = vec2<f32>(w.x * z.x - w.y * z.y, w.x * z.y + w.y * z.x);
    }
    return w;
}

// The terraced Multibrot (`ziggurat::terraces`): (d, terrace), `first`
// the lowest riser of `terraces`.
fn ziggurat_terraces(p: vec3<f32>, power: u32, centre: f32, summit: f32, first: f32, terraces: u32) -> vec2<f32> {
    let c = vec2<f32>(p.x + centre, p.z);
    let height = abs(p.y);
    let fp = f32(power);
    var z = c;
    var dz = vec2<f32>(1.0, 0.0);
    var degree = 1.0;
    var escaped = false;
    var g = 0.0;
    var grad = 0.0;
    for (var i = 0u; i < ZIGGURAT_ORBIT; i++) {
        let r = length(z);
        if r > ZIGGURAT_BAILOUT {
            escaped = true;
            g = log(r) / degree;
            grad = length(dz) / (r * degree);
            break;
        }
        let lower = ziggurat_power_of(z, power - 1u);
        dz = vec2<f32>(lower.x * dz.x - lower.y * dz.y, lower.x * dz.y + lower.y * dz.x) * fp + vec2<f32>(1.0, 0.0);
        z = ziggurat_power_of(z, power) + c;
        degree *= fp;
    }
    if !escaped {
        return vec2<f32>(max(height - summit, -ZIGGURAT_INSIDE), 1.0);
    }
    // The plans the point is inside, outermost first, and the top of the
    // highest of them.
    var equipotential = ZIGGURAT_OUTERMOST;
    var riser = first;
    var top = 0.0;
    var within = 0u;
    while within < terraces && g <= equipotential {
        top += riser;
        riser *= ZIGGURAT_RISER;
        equipotential *= ZIGGURAT_CLOSING;
        within += 1u;
    }
    var inside = INF;
    if within != 0u {
        inside = max(height - top, -ZIGGURAT_INSIDE);
    }
    if within == terraces {
        return vec2<f32>(inside, 1.0);
    }
    // Each plan the point is outside.
    var out = INF;
    for (var k = within; k < terraces; k++) {
        top += riser;
        riser *= ZIGGURAT_RISER;
        let edge = 0.9 * (1.0 - exp(-2.0 * (g - equipotential))) / (4.0 * max(grad, 1e-12));
        out = min(out, max(edge, height - top));
        equipotential *= ZIGGURAT_CLOSING;
    }
    return vec2<f32>(min(inside, out), f32(within) / f32(terraces));
}

fn ziggurat_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = ziggurat_radius(r);
    let unit = ziggurat_unit(r);
    let summit = ziggurat_summit(r);
    let centre = ziggurat_centre(r);
    let first = ziggurat_first(r);
    let terraces = ziggurat_steps(r);
    let salt = ziggurat_salt(r);
    let power = ziggurat_power(r);
    let kit = ziggurat_kit(r);
    let period = regions[r].frames[ZIGGURAT_GRID].size.x;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, ZIGGURAT_GRID, grid, p, period, salt, false, radius);
        let turn = quat_y(hash_cell(h.id, salt ^ 0x7Au) * TAU);
        let t = ziggurat_terraces(quat_rotate(turn, h.local) / unit, power, centre, summit, first, terraces);
        var glow = 0.0;
        if kit == 0u && t.y >= 1.0 {
            glow = 0.5;
        } else if kit == 1u && t.y > 0.5 {
            glow = 0.25 + 0.5 * t.y;
        }
        let s = Sample(max(t.x * unit, length(h.local) - radius), 0.15 + 0.8 * t.y, glow);
        nearest = head_join(nearest, s, h);
    }
    return nearest;
}
