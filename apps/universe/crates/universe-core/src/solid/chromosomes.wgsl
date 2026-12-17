// The latest meioses, a row each (CH_N rows, newest in front): a pair of
// chromatids, one from each parent (blue and orange), along x, gene A at
// CR_A and gene B at D(1) (as far from A as the genes are apart). D(16 + r)
// crossovers between the genes in row r (−1: no meiosis yet), evenly spaced
// between them: at each the two chromatids meet and swap, so past an odd
// number the chromatid carries the other parent's B.

const CR_N: i32 = 8;
const CR_A: f32 = -1.6;
const CR_X1: f32 = 2.2;
const CR_DZ: f32 = 0.42;

fn map_chromosomes(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.3, 0.0);
    let field = sd_box(p, vec3<f32>(2.5, 0.2, f32(CR_N) * CR_DZ * 0.5 + 0.1));
    if (field > 0.05) { return un(o, U2(field, 0.0)); }
    let r = clamp(round(p.z / CR_DZ + f32(CR_N - 1) * 0.5), 0.0, f32(CR_N - 1));
    let k = D(16 + i32(r));
    if (k < -0.5) { return un(o, U2(max(abs(p.z - (r - f32(CR_N - 1) * 0.5) * CR_DZ) - CR_DZ * 0.5, 0.0) + 0.05, 0.0)); }
    let q = vec3<f32>(p.x, p.y, p.z - (r - f32(CR_N - 1) * 0.5) * CR_DZ);
    let b = D(1);
    let n = i32(round(k));
    // The crossovers to the left of x, and the distance to the nearest.
    var left = 0;
    var near = 1e3;
    for (var i = 0; i < 9; i++) {
        if (i >= n) { break; }
        let x = CR_A + (b - CR_A) * (f32(i) + 0.5) / f32(n);
        if (q.x > x) { left += 1; }
        near = min(near, abs(q.x - x));
    }
    let apart = 0.075 * smoothstep(0.0, 0.16, near);
    let x = clamp(q.x, -2.4, CR_X1);
    for (var s = 0; s < 2; s++) {
        let side = select(-1.0, 1.0, s == 0);
        let tube = (length(vec2<f32>(q.y - side * apart, q.z)) - 0.05) * 0.7;
        let d = max(tube, max(-2.4 - q.x, q.x - CR_X1));
        let d2 = min(d, length(vec3<f32>(q.x - x, q.y - side * apart, q.z)) - 0.05);
        // Blue for the first parent's, orange for the second's, swapped past each crossover.
        let first = (s == 0) == (left % 2 == 0);
        o = un(o, U2(d2, select(1.0, 4.0, first)));
    }
    // The genes' places, a white band round both.
    for (var g = 0; g < 2; g++) {
        let gx = select(b, CR_A, g == 0);
        o = un(o, U2(sd_box(q - vec3<f32>(gx, 0.0, 0.0), vec3<f32>(0.02, 0.15, 0.065)), 13.0));
    }
    o.x = min(o.x, max(CR_DZ * 0.5 - abs(q.z), 0.0) + 0.03);
    return o;
}

fn vol_chromosomes(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_chromosomes(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
