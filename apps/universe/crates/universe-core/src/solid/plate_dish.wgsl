// Bacteria on a plate: a Petri dish, its agar as bright as the food left,
// D(0); the dish's disc cut into PD_N × PD_N bins, D(16 + j PD_N + i) the
// cells in bin (i, j), each bin a mound of cells as high and wide as its count
// says, so that neighbouring bins melt into colonies.

const PD_N: f32 = 40.0;
const PD_R: f32 = 1.6;

fn pd_count(i: f32, j: f32) -> f32 {
    if (i < 0.0 || j < 0.0 || i > PD_N - 1.0 || j > PD_N - 1.0) { return 0.0; }
    return D(16 + i32(j * PD_N + i));
}

fn map_plate_dish(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.12, 0.0);
    let r = length(p.xz);
    // The dish: a glass wall round a disc of agar.
    o = un(o, U2(max(abs(r - PD_R - 0.04) - 0.02, abs(p.y + 0.04) - 0.1), 13.0));
    o = un(o, U2(max(r - PD_R - 0.04, abs(p.y + 0.09) - 0.03), 13.0));
    o = un(o, U2(max(r - PD_R, abs(p.y + 0.04) - 0.03), 14.0));
    // The colonies: a mound on each bin with cells in it.
    if (r < PD_R + 0.02 && p.y < 0.3) {
        let g = 2.0 * PD_R / PD_N;
        let c = floor((p.xz + PD_R) / g);
        var d = 1e3;
        for (var dj = -1.0; dj <= 1.0; dj += 1.0) {
            for (var di = -1.0; di <= 1.0; di += 1.0) {
                let n = pd_count(c.x + di, c.y + dj);
                if (n > 0.5) {
                    let mid = (vec2<f32>(c.x + di, c.y + dj) + 0.5) * g - PD_R;
                    let w = g * (0.45 + 0.25 * min(sqrt(n), 4.0));
                    let h = 0.01 + 0.012 * sqrt(n);
                    let q = vec3<f32>(p.x - mid.x, p.y + 0.01, p.z - mid.y);
                    d = smin(d, (length(q / vec3<f32>(w, h, w)) - 1.0) * min(w, h), 0.02);
                }
            }
        }
        o = un(o, U2(d, 6.0));
        o.x = min(o.x, max(g * 0.5, 0.01));
    } else {
        o.x = min(o.x, max(r - PD_R - 0.02, p.y - 0.3) + 0.01);
    }
    return o;
}

fn vol_plate_dish(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The agar: amber, dimming as the food runs short.
fn paint_plate_dish(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.55, 0.32, 0.08) * (0.25 + 0.75 * clamp(D(0), 0.0, 1.0));
}
