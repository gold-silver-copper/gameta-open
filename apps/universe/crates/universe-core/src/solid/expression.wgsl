// Two dozen rod-shaped cells, cut open (6 × 4), each with its gene (violet),
// its mRNAs (gold strands, D(16 + 3k) of them, up to 16 drawn), and its
// protein as dense as D(17 + 3k) (the share of its places filled, green); for
// the lac operon (D(1) = 1) the gene is the operon (operator, lacZ, lacY, lacA),
// its repressor (pink, two lobes) clamped on the operator while D(18 + 3k) is 1
// and lifted off it holding an inducer while it is 0, and the inducer fills the
// medium about as dense as D(2).

const EX_COLS: f32 = 6.0;
const EX_ROWS: f32 = 4.0;
const EX_DX: f32 = 0.9;
const EX_DZ: f32 = 0.6;

fn xp_rod(q: vec3<f32>) -> f32 {
    let x = clamp(q.x, -0.25, 0.25);
    return length(vec2<f32>(q.x - x, q.z)) - 0.17;
}

fn map_expression(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    if (p.y > 0.3) { return un(o, U2(p.y - 0.25, 0.0)); }
    let half = vec2<f32>((EX_COLS - 1.0) * 0.5, (EX_ROWS - 1.0) * 0.5);
    let c = clamp(round(p.xz / vec2<f32>(EX_DX, EX_DZ) + half), vec2<f32>(0.0), vec2<f32>(EX_COLS - 1.0, EX_ROWS - 1.0));
    let k = i32(c.y * EX_COLS + c.x);
    let q = p - vec3<f32>((c.x - half.x) * EX_DX, 0.0, (c.y - half.y) * EX_DZ);
    let rod = xp_rod(q);
    // The cell's wall and floor.
    o = un(o, U2(max(abs(rod) - 0.012, abs(q.y - 0.05) - 0.05), 6.0));
    o = un(o, U2(max(rod, abs(q.y - 0.004) - 0.004), 13.0));
    // The gene, and the repressor on it.
    if (D(1) > 0.5) {
        // The operon along the DNA: the operator (white), then lacZ (blue), lacY (violet)
        // and lacA (red).
        o = un(o, U2(sd_capsule(q, vec3<f32>(-0.25, 0.03, 0.0), vec3<f32>(-0.15, 0.03, 0.0), 0.012), 30.0));
        o = un(o, U2(sd_capsule(q, vec3<f32>(-0.13, 0.03, 0.0), vec3<f32>(-0.01, 0.03, 0.0), 0.02), 19.0));
        o = un(o, U2(sd_capsule(q, vec3<f32>(0.01, 0.03, 0.0), vec3<f32>(0.11, 0.03, 0.0), 0.02), 12.0));
        o = un(o, U2(sd_capsule(q, vec3<f32>(0.13, 0.03, 0.0), vec3<f32>(0.21, 0.03, 0.0), 0.02), 20.0));
        // The repressor (two lobes): clamped on the operator, or lifted off it holding an
        // inducer.
        let on = D(18 + 3 * k) > 0.5;
        let y = select(0.115, 0.06, on);
        let lobes = min(sd_sphere(q - vec3<f32>(-0.2, y, -0.028), 0.032), sd_sphere(q - vec3<f32>(-0.2, y, 0.028), 0.032));
        o = un(o, U2(lobes, 3.0));
        if (!on) {
            o = un(o, U2(sd_sphere(q - vec3<f32>(-0.2, 0.155, 0.0), 0.016), 4.0));
        }
    } else {
        o = un(o, U2(sd_capsule(q, vec3<f32>(-0.08, 0.03, 0.0), vec3<f32>(0.08, 0.03, 0.0), 0.018), 12.0));
    }
    // Its mRNAs, two rows of up to eight short strands.
    let m = i32(round(D(16 + 3 * k)));
    let col = clamp(round((q.x + 0.24) / 0.065), 0.0, 7.0);
    let side = select(0.0, 1.0, q.z > 0.0);
    let slot = i32(side * 8.0 + col);
    if (slot < m) {
        let x = -0.24 + col * 0.065;
        let z = select(-0.1, 0.1, side > 0.5);
        let w = 0.008 * sin(q.z * 90.0);
        o = un(o, U2(sd_capsule(q - vec3<f32>(w, 0.0, 0.0), vec3<f32>(x, 0.025, z - 0.04), vec3<f32>(x, 0.025, z + 0.04), 0.007), 2.0));
    }
    // Its protein on a lattice inside it.
    if (rod < 0.0 && q.y < 0.09) {
        let g = 0.03;
        let cell = floor(q / g);
        let mid = (cell + 0.5) * g;
        if (xp_rod(mid) < -0.02 && mid.y > 0.012 && mid.y < 0.08 && hash(cell + vec3<f32>(c, 3.0)) < D(17 + 3 * k)) {
            o = un(o, U2(sd_sphere(q - mid, 0.009), 9.0));
        }
        let to_edge = g * 0.5 - max(max(abs(q.x - mid.x), abs(q.y - mid.y)), abs(q.z - mid.z));
        o.x = min(o.x, max(to_edge, 0.0) + 0.006);
    }
    // The inducer in the medium about the cells.
    if (D(1) > 0.5 && rod > 0.03 && abs(p.x) < 2.8 && abs(p.z) < 1.3) {
        let g = 0.12;
        let cell = floor(p / g);
        let mid = (cell + 0.5) * g;
        if (mid.y > 0.02 && mid.y < 0.2 && xp_rod(mid - vec3<f32>((c.x - half.x) * EX_DX, 0.0, (c.y - half.y) * EX_DZ)) > 0.04 && hash(cell + vec3<f32>(1.0, 8.0, 2.0)) < D(2)) {
            o = un(o, U2(sd_sphere(p - mid, 0.016), 4.0));
        }
        let to_edge = g * 0.5 - max(max(abs(p.x - mid.x), abs(p.y - mid.y)), abs(p.z - mid.z));
        o.x = min(o.x, max(to_edge, 0.0) + 0.04);
    }
    // Neighbouring cells are no nearer than this cell's edge.
    let inner = abs(p.xz / vec2<f32>(EX_DX, EX_DZ) + half - c);
    let edge = min((0.5 - inner.x) * EX_DX, (0.5 - inner.y) * EX_DZ);
    if (abs(p.x) < half.x * EX_DX + 0.45 && abs(p.z) < half.y * EX_DZ + 0.3) { o.x = min(o.x, max(edge, 0.0) + 0.02); }
    return o;
}

fn vol_expression(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_expression(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
