// Enzymes on a grid, each free, holding a substrate in its site, or blocked
// there by an inhibitor (D(8 + slot): 0, 1, 2), as many of each as the model
// counts (D(0) enzymes); substrate and inhibitor round them, as dense as their
// counts (D(3), D(4): the share of places each fills). State 3: put out of
// work by a molecule bound on its flank, away from the site, the site pinched
// shut (D(5) of them).

const EZ_COLS: f32 = 10.0;
const EZ_ROWS: f32 = 6.0;
const EZ_GAP: f32 = 0.56;
const FLOOR_Y: f32 = -0.24;
// The molecules about: a lattice of places above the enzymes.
const MOL_GAP: f32 = 0.18;
const MOL_LO: vec3<f32> = vec3<f32>(-2.88, 0.36, -1.62);
const MOL_HI: vec3<f32> = vec3<f32>(2.88, 1.08, 1.62);

// One enzyme, its site opening upward at (0, 0.2, 0); `state` what sits in it.
fn enzyme(q: vec3<f32>, state: f32, seed: f32) -> vec2<f32> {
    // A lumpy fold: three lobes melted together, turned its own way.
    let r = rot2(seed * TAU);
    let qx = vec3<f32>((r * q.xz).x, q.y, (r * q.xz).y);
    var d = sd_sphere(qx - vec3<f32>(0.0, 0.0, 0.0), 0.19);
    d = smin(d, sd_sphere(qx - vec3<f32>(0.1, -0.05, 0.06), 0.14), 0.08);
    d = smin(d, sd_sphere(qx - vec3<f32>(-0.09, -0.04, -0.07), 0.13), 0.08);
    d = smin(d, sd_sphere(qx - vec3<f32>(0.02, -0.09, -0.1), 0.11), 0.07);
    let out = state > 2.5;
    // The site: a cleft from the top; pinched to a slit when put out of work.
    let site = select(sd_sphere(q - vec3<f32>(0.0, 0.2, 0.0), 0.085),
                      sd_box(q - vec3<f32>(0.0, 0.2, 0.0), vec3<f32>(0.012, 0.05, 0.06)), out);
    d = smax(d, -site, 0.02);
    let m = select(select(select(1.0, 2.0, state > 0.5), 3.0, state > 1.5), 12.0, out);
    var o = U2(d, m);
    if (out) {
        // The molecule that holds it out of work, on its flank.
        let side = vec3<f32>(0.2, -0.02, 0.0);
        let s = smin(sd_sphere(q - side, 0.055), sd_capsule(q, side, side + vec3<f32>(0.08, 0.05, 0.03), 0.03), 0.02);
        return un(o, U2(s, 5.0));
    }
    if (state > 0.5 && state < 1.5) {
        // The substrate, fitted into the site.
        o = un(o, U2(sd_sphere(q - vec3<f32>(0.0, 0.17, 0.0), 0.066), 4.0));
    } else if (state > 1.5) {
        // The inhibitor in the same site: a different shape, a knob standing out.
        let s = smin(sd_rbox(q - vec3<f32>(0.0, 0.165, 0.0), vec3<f32>(0.06), 0.025),
                     sd_sphere(q - vec3<f32>(0.0, 0.26, 0.0), 0.035), 0.03);
        o = un(o, U2(s, 5.0));
    }
    return o;
}

fn map_enzymes(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y - FLOOR_Y, 0.0);
    // The enzyme whose cell p is in; no nearer than that cell's edge plus the room each
    // enzyme leaves inside its own cell (its lobes reach 0.25 of the 0.28 to the edge).
    let half = vec2<f32>((EZ_COLS - 1.0) * 0.5, (EZ_ROWS - 1.0) * 0.5);
    let c = clamp(round(p.xz / EZ_GAP + half), vec2<f32>(0.0), vec2<f32>(EZ_COLS - 1.0, EZ_ROWS - 1.0));
    let slot = c.y * EZ_COLS + c.x;
    if (p.y < 0.45 && slot < D(0)) {
        let centre = vec3<f32>((c.x - half.x) * EZ_GAP, 0.0, (c.y - half.y) * EZ_GAP);
        let q = p - centre;
        let inner = abs(p.xz / EZ_GAP + half - c);
        let edge = (0.5 - max(inner.x, inner.y)) * EZ_GAP;
        let grid = sd_box(p - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(half.x * EZ_GAP + 0.3, 0.45, half.y * EZ_GAP + 0.3));
        var e = enzyme(q, D(8 + i32(slot)), hash(vec3<f32>(c, 1.0)));
        if (grid < 0.0) { e.x = min(e.x, max(edge, 0.0) + 0.03); }
        o = un(o, e);
    }
    // The molecules about: each place of the lattice holds a substrate, an inhibitor or
    // nothing, by its fixed lot against the shares the model's counts give.
    let lo = MOL_LO;
    let hi = MOL_HI;
    let outside = sd_box(p - (lo + hi) * 0.5, (hi - lo) * 0.5);
    if (outside > 0.05) {
        return un(o, U2(outside, 0.0)) ;
    }
    let cell = floor((p - lo) / MOL_GAP);
    let centre = lo + (cell + 0.5) * MOL_GAP + (hash3(cell) - 0.5) * MOL_GAP * 0.4;
    let lot = hash(cell + vec3<f32>(7.0, 3.0, 1.0));
    let mid = lo + (cell + 0.5) * MOL_GAP;
    let to_edge = MOL_GAP * 0.5 - max(max(abs(p.x - mid.x), abs(p.y - mid.y)), abs(p.z - mid.z));
    // No nearer than the cell's edge plus the room every molecule leaves inside its own cell.
    let bound = max(to_edge, 0.0) + 0.012;
    var m = U2(bound, 0.0);
    let in_box = all(cell >= vec3<f32>(0.0)) && all(lo + (cell + 1.0) * MOL_GAP <= hi + 1e-3);
    if (in_box) {
        if (lot < D(3) * 0.45) {
            m = un(m, U2(sd_sphere(p - centre, 0.033), 4.0));
        } else if (lot > 1.0 - D(4) * 0.45) {
            m = un(m, U2(sd_rbox(p - centre, vec3<f32>(0.03), 0.012), 5.0));
        }
    }
    return un(o, m);
}

fn vol_enzymes(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_enzymes(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
