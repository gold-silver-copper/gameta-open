// A sample of nuclei on its holder, one bead a nucleus in a square lattice of
// D(1) a side, D(2) apart: D(0) nuclei; nucleus i's kind at D(16 + 2i) (1 the
// parent, still there; 2 the daughter, still there; 3 decayed for good) and
// D(17 + 2i) how far through the flash of its last decay it is (0 just now, 1
// and more: over), on a lead dish under a counter's tube. D(5) how brightly the
// counter's tube glows, 0 to 1.

const NUC_AT: i32 = 16;

fn nuc_half() -> f32 { return D(1) * D(2) * 0.5; }

fn nuc_kind(cell: vec2<f32>) -> f32 {
    let side = D(1);
    if (cell.x < 0.0 || cell.y < 0.0 || cell.x >= side || cell.y >= side) { return 0.0; }
    let i = i32(cell.y * side + cell.x);
    if (i >= i32(D(0))) { return 0.0; }
    return D(NUC_AT + 2 * i);
}

fn nuc_flash(cell: vec2<f32>) -> f32 {
    let side = D(1);
    if (cell.x < 0.0 || cell.y < 0.0 || cell.x >= side || cell.y >= side) { return 9.0; }
    let i = i32(cell.y * side + cell.x);
    if (i >= i32(D(0))) { return 9.0; }
    return D(NUC_AT + 2 * i + 1);
}

fn map_nuclei(p: vec3<f32>) -> vec2<f32> {
    let h = nuc_half();
    let g = D(2);
    var o = U2(1e3, 0.0);
    // The holder: a lead dish with a rim.
    let dish = sd_rbox(p - vec3<f32>(0.0, -0.12, 0.0), vec3<f32>(h + 0.25, 0.1, h + 0.25), 0.06);
    let well = sd_box(p - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(h + 0.12, 0.05, h + 0.12));
    o = un(o, U2(max(dish, -well), 0.0));
    // The counter's tube above the sample, its window facing down.
    let t = p - vec3<f32>(0.0, h * 0.9 + 0.6, 0.0);
    o = un(o, U2(sd_capsule(t, vec3<f32>(-h * 0.5, 0.0, 0.0), vec3<f32>(h * 0.5, 0.0, 0.0), 0.16), 13.0));
    o = un(o, U2(sd_capsule(t, vec3<f32>(h * 0.5, 0.0, 0.0), vec3<f32>(h * 0.5 + 0.6, 0.0, 0.0), 0.05), 0.0));
    o = un(o, U2(sd_cyl(t - vec3<f32>(0.0, -0.12, 0.0), 0.11, 0.06), 14.0));
    // The beads: one per cell, its kind from the model.
    let q = vec2<f32>(p.x + h, p.z + h) / g;
    let cell = floor(q);
    let k = nuc_kind(cell);
    if (k > 0.5 && abs(p.x) < h + g && abs(p.z) < h + g) {
        let c = vec3<f32>((cell.x + 0.5) * g - h, g * 0.3, (cell.y + 0.5) * g - h);
        let r = select(g * 0.32, g * 0.2, k > 2.5);
        let m = select(select(18.0, 9.0, k < 1.5), 21.0, k > 2.5);
        // No nearer than the edge of its cell, so the march does not skip a neighbour.
        let edge = g * 0.5 - max(abs(q.x - cell.x - 0.5), abs(q.y - cell.y - 0.5)) * g;
        o = un(o, U2(min(sd_sphere(p - c, r), max(edge, 0.0) + 0.01), m));
    } else if (abs(p.x) < h + g && abs(p.z) < h + g) {
        let edge = g * 0.5 - max(abs(q.x - cell.x - 0.5), abs(q.y - cell.y - 0.5)) * g;
        o = un(o, U2(max(max(edge, 0.0) + 0.01, p.y - g), 0.0));
    }
    return o;
}

// The counter's window, as bright as it is counting.
fn paint_nuclei(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(1.6, 0.5, 0.25) * clamp(D(5), 0.0, 1.0) * 2.0 + vec3<f32>(0.02); }

// Each decay as it happens: a white flash on its nucleus and a ring going out from it.
fn vol_nuclei(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let g = D(2);
    let h = nuc_half();
    if (abs(rd.y) < 1e-4) { return vec4<f32>(0.0); }
    let t = (g * 0.3 - ro.y) / rd.y;
    if (t <= 0.0 || t > tmax + g) { return vec4<f32>(0.0); }
    let w = ro + rd * t;
    if (abs(w.x) > h + g * 2.0 || abs(w.z) > h + g * 2.0) { return vec4<f32>(0.0); }
    let q = vec2<f32>(w.x + h, w.z + h) / g;
    let cell = floor(q);
    var c = vec3<f32>(0.0);
    for (var dy = -2; dy <= 2; dy++) {
        for (var dx = -2; dx <= 2; dx++) {
            let n = cell + vec2<f32>(f32(dx), f32(dy));
            let f = nuc_flash(n);
            if (f >= 1.0) { continue; }
            let r = length(q - (n + 0.5));
            let fade = 1.0 - f;
            c += vec3<f32>(1.6, 1.5, 1.3) * exp(-r * r * 6.0) * fade * fade * 2.0;
            let ring = abs(r - f * 2.4);
            c += vec3<f32>(0.6, 0.8, 1.0) * exp(-ring * ring * 30.0) * fade * 0.8;
        }
    }
    return vec4<f32>(c, 0.0);
}
