// A synapse in section: the nerve's ending above (a dome cut in half, its
// vesicles inside), the cleft, the next cell's membrane below. D(1) places
// where a packet can leave, in a row along the ending's floor, each with a
// vesicle docked; at the latest impulse those with D(16 + i) = 1 let theirs go:
// the vesicle opened into the cleft and its transmitter spread below it. The
// next cell's membrane glows as strongly as the answer, D(2) (its mV over 5).
// Vesicles held back are lipid; each place a dark pad with its docked vesicle
// (gold); opposite each place a cluster of receptors, holding (gold) where
// that place let go, free (orange) where it did not.

const SY_TOP: f32 = 0.6;
const SY_CELL: f32 = 0.25;

fn sy_place(i: i32, n: f32) -> f32 { return -1.1 + 2.2 * (f32(i) + 0.5) / n; }

fn map_synapse(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.6, 0.0);
    // The ending: a dome, its near half cut away to see inside.
    let e = p - vec3<f32>(0.0, SY_TOP, 0.0);
    let dome = length(e * vec3<f32>(0.75, 1.0, 1.0)) - 1.15;
    if (length(e) > 1.7 && p.y > SY_CELL + 0.1) { return un(o, U2(length(e) - 1.6, 0.0)); }
    let shell = max(max(abs(dome) - 0.04, -e.y), e.z);
    o = un(o, U2(shell * 0.75, 6.0));
    o = un(o, U2(max(sd_box(e - vec3<f32>(0.0, 0.02, 0.0), vec3<f32>(1.5, 0.02, 1.2)), dome), 6.0));
    // Vesicles held back inside (part of the ending).
    if (dome < 0.0 && e.y > 0.15) {
        let g = 0.26;
        let cell = floor(e / g);
        let mid = (cell + 0.5) * g + (hash3(cell) - 0.5) * 0.08;
        if (hash(cell + vec3<f32>(2.0, 2.0, 9.0)) < 0.45 && length(mid * vec3<f32>(0.75, 1.0, 1.0)) < 1.0 && mid.y > 0.2) {
            o = un(o, U2(sd_sphere(e - mid, 0.07), 6.0));
        }
        let to_edge = g * 0.5 - max(max(abs(e.x - (cell.x + 0.5) * g), abs(e.y - (cell.y + 0.5) * g)), abs(e.z - (cell.z + 0.5) * g));
        o.x = min(o.x, max(to_edge, 0.0) + 0.05);
    }
    // The places along the floor, each a vesicle docked or let go.
    let n = max(D(1), 1.0);
    let i = clamp(i32(floor((e.x + 1.1) / 2.2 * n)), 0, i32(n) - 1);
    let x = sy_place(i, n);
    let gone = D(16 + i) > 0.5;
    o = un(o, U2(sd_rbox(e - vec3<f32>(x, 0.0, -0.1), vec3<f32>(0.13, 0.03, 0.13), 0.02), 11.0));
    // Its receptors on the next cell, across the cleft.
    let rq = vec3<f32>(p.x - x, p.y - SY_CELL, p.z + 0.1);
    let rr = vec2<f32>(rq.x - clamp(round(rq.x / 0.07), -1.0, 1.0) * 0.07, rq.z - clamp(round(rq.z / 0.07), -1.0, 1.0) * 0.07);
    o = un(o, U2(sd_capsule(vec3<f32>(rr.x, rq.y, rr.y), vec3<f32>(0.0), vec3<f32>(0.0, 0.05, 0.0), 0.024), select(1.0, 2.0, gone)));
    if (gone) {
        // Opened into the cleft: a cup, and the transmitter spread beneath it.
        let cup = max(abs(length(e - vec3<f32>(x, 0.02, -0.1)) - 0.075) - 0.012, e.y - 0.02);
        o = un(o, U2(cup, 2.0));
        let c = vec3<f32>(x, 0.5 * (SY_CELL - SY_TOP) + 0.03, -0.1);
        for (var k = 0; k < 9; k++) {
            let h = hash3(vec3<f32>(f32(k), f32(i), 3.0)) - 0.5;
            o = un(o, U2(sd_sphere(e - c - h * vec3<f32>(0.3, 0.22, 0.3), 0.02), 8.0));
        }
    } else {
        o = un(o, U2(sd_sphere(e - vec3<f32>(x, 0.11, -0.1), 0.075), 2.0));
    }
    // The next cell, below the cleft.
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, 0.5 * (SY_CELL - 0.6), 0.0), vec3<f32>(1.8, 0.5 * (SY_CELL + 0.6), 1.2), 0.04), 14.0));
    return o;
}

fn vol_synapse(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The next cell's membrane, lit by the answer.
fn paint_synapse(p: vec3<f32>) -> vec3<f32> {
    let top = 0.2 + 0.8 * smoothstep(SY_CELL - 0.1, SY_CELL, p.y);
    return lin(vec3<f32>(0.44, 0.73, 1.0)) * (0.08 + 1.2 * clamp(D(2), 0.0, 1.0)) * top;
}
