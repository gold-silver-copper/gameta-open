// Protein chains on a floor (D(0) of them, a grid of CH_COLS), each folded or
// undone (D(16 + slot): 1 folded, 0 undone), as many of each as the model
// counts. Folded: three helices packed side by side (D(1) = 0, blue) or, for an
// enzyme (D(1) = 1), the enzymes scene's fold with its site. Undone: a loose
// strand of beads across its place (pink for plain chains, dark for enzymes). A thermometer behind them, its column
// D(2) of the way from 290 K to 370 K, a tick every 10 K. For enzymes, the product made: a band
// of molecules above, as dense as the rate D(3) (0 to 1), carried along by the
// amount made so far D(4).

const CH_COLS: f32 = 25.0;
const CH_ROWS: f32 = 24.0;
const CH_GAP: f32 = 0.22;

fn ch_strand(q: vec3<f32>, seed: vec2<f32>) -> f32 {
    // Eight beads meandering across the place, joined.
    var d = 1e3;
    var prev = vec3<f32>(-0.07, 0.02, (hash(vec3<f32>(seed, 0.0)) - 0.5) * 0.08);
    for (var i = 1; i < 8; i++) {
        let f = f32(i);
        let h = hash3(vec3<f32>(seed, f));
        let next = vec3<f32>(-0.07 + f * 0.02, 0.015 + h.y * 0.025, (h.z - 0.5) * 0.1);
        d = min(d, sd_capsule(q, prev, next, 0.011));
        d = min(d, sd_sphere(q - next, 0.017));
        prev = next;
    }
    return d;
}

fn ch_fold(q: vec3<f32>) -> f32 {
    // Three helices side by side, up and down, with the turns of each coil standing out.
    var d = 1e3;
    for (var i = 0; i < 3; i++) {
        let a = f32(i) * 2.094;
        let c = vec3<f32>(cos(a) * 0.033, 0.0, sin(a) * 0.033);
        let lo = c + vec3<f32>(0.0, 0.02, 0.0);
        let hi = c + vec3<f32>(0.0, 0.13, 0.0);
        let s = q - c;
        let coil = 0.004 * sin((q.y * 95.0) + atan2(s.z, s.x) * select(1.0, -1.0, i == 1));
        d = smin(d, sd_capsule(q, lo, hi, 0.024) + coil, 0.012);
    }
    return d;
}

fn map_chains(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    let half = vec2<f32>((CH_COLS - 1.0) * 0.5, (CH_ROWS - 1.0) * 0.5);
    // The thermometer, behind the chains' far corner.
    let tx = vec3<f32>(half.x * CH_GAP - 0.3, 0.0, -half.y * CH_GAP - 0.4);
    let tq = p - tx;
    let board = sd_rbox(tq - vec3<f32>(0.0, 0.62, -0.08), vec3<f32>(0.13, 0.62, 0.03), 0.02);
    o = un(o, U2(board, 13.0));
    let col = 0.12 + 1.0 * clamp(D(2), 0.0, 1.0);
    let mercury = min(sd_sphere(tq - vec3<f32>(0.0, 0.12, 0.0), 0.075),
                      sd_capsule(tq, vec3<f32>(0.0, 0.12, 0.0), vec3<f32>(0.0, col, 0.0), 0.03));
    o = un(o, U2(mercury, 8.0));
    // Ticks every 10 K.
    let ty = clamp(round((tq.y - 0.12) / 0.125), 0.0, 8.0) * 0.125 + 0.12;
    o = un(o, U2(sd_box(tq - vec3<f32>(0.075, ty, -0.04), vec3<f32>(0.03, 0.006, 0.012)), 0.0));
    // The chains.
    let c = clamp(round(p.xz / CH_GAP + half), vec2<f32>(0.0), vec2<f32>(CH_COLS - 1.0, CH_ROWS - 1.0));
    let slot = c.y * CH_COLS + c.x;
    let grid = sd_box(p, vec3<f32>(half.x * CH_GAP + 0.12, 0.3, half.y * CH_GAP + 0.12));
    if (p.y < 0.3 && slot < D(0)) {
        let centre = vec3<f32>((c.x - half.x) * CH_GAP, 0.0, (c.y - half.y) * CH_GAP);
        let r = rot2(hash(vec3<f32>(c, 4.0)) * TAU);
        let q0 = p - centre;
        let q = vec3<f32>((r * q0.xz).x, q0.y, (r * q0.xz).y);
        var m = U2(1e3, 0.0);
        if (D(16 + i32(slot)) > 0.5) {
            if (D(1) > 0.5) {
                m = enzyme((q - vec3<f32>(0.0, 0.08, 0.0)) * 2.5, 0.0, hash(vec3<f32>(c, 1.0)));
                m.x *= 0.4;
            } else {
                m = U2(ch_fold(q), 19.0);
            }
        } else {
            m = U2(ch_strand(q, c), select(3.0, 11.0, D(1) > 0.5));
        }
        let inner = abs(p.xz / CH_GAP + half - c);
        let edge = (0.5 - max(inner.x, inner.y)) * CH_GAP;
        if (grid < 0.0) { m.x = min(m.x, max(edge, 0.0) + 0.01); }
        o = un(o, m);
    } else if (p.y < 0.3) {
        o = un(o, U2(max(grid, 0.01), 0.0));
    }
    // The product, for enzymes: places in a band above, each filled by its lot against the rate.
    if (D(1) > 0.5) {
        let lo = vec3<f32>(-half.x * CH_GAP, 0.55, -half.y * CH_GAP);
        let hi = vec3<f32>(half.x * CH_GAP, 0.85, half.y * CH_GAP);
        let outside = sd_box(p - (lo + hi) * 0.5, (hi - lo) * 0.5);
        if (outside > 0.05) { return un(o, U2(outside, 0.0)); }
        let pp = p - vec3<f32>(D(4) * 0.15, 0.0, 0.0);
        let cell = floor((pp - lo) / 0.15);
        let mid = lo + (cell + 0.5) * 0.15;
        let to_edge = 0.075 - max(max(abs(pp.x - mid.x), abs(pp.y - mid.y)), abs(pp.z - mid.z));
        var m = U2(max(to_edge, 0.0) + 0.012, 0.0);
        let inside = abs(mid.y - 0.7) < 0.1 && outside < 0.0;
        if (inside && hash(cell + vec3<f32>(5.0, 9.0, 2.0)) < D(3) * 0.5) {
            m = un(m, U2(sd_sphere(pp - mid - (hash3(cell) - 0.5) * 0.04, 0.026), 9.0));
        }
        o = un(o, m);
    }
    return o;
}

fn vol_chains(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_chains(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
