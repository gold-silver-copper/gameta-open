// Amino acid molecules (glycine's frame: N, Cα, the carboxyl C with its two
// O), one a place of AM_COLS × AM_ROWS, D(0) of them. D(16 + i): + 1 when its
// carboxyl has given up its proton (COO⁻, a negative mark), + 2 when its amino
// group holds one (NH₃⁺, a positive mark); else COOH and NH₂. Carbon dark,
// nitrogen blue, oxygen red, hydrogen white. D(4), D(5) 1
// while the carboxyl and the amino group are there. In front, the pH scale
// from 1 to 13 in an indicator's colours, the pH now D(1) a white pointer,
// the two pKa D(2), D(3) gold ticks.

const AM_COLS: f32 = 25.0;
const AM_ROWS: f32 = 16.0;
const AM_GAP: f32 = 0.24;
// The pH scale's half length.
const AM_SCALE: f32 = 1.5;

fn am_at(ph: f32, sx: f32) -> f32 { return -sx + (ph - 1.0) / 12.0 * 2.0 * sx; }

fn am_bond(q: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> f32 { return sd_capsule(q, a, b, 0.009); }

fn am_molecule(q: vec3<f32>, state: f32) -> vec2<f32> {
    let given = (i32(state) & 1) == 1;
    let holds = (i32(state) & 2) == 2;
    let n = vec3<f32>(-0.075, 0.05, 0.0);
    let ca = vec3<f32>(0.0, 0.07, 0.0);
    let c = vec3<f32>(0.075, 0.05, 0.0);
    var bonds = am_bond(q, n, ca);
    var o = U2(sd_sphere(q - ca, 0.03), 21.0);
    // Cα's hydrogens.
    let h1 = ca + vec3<f32>(0.0, 0.035, 0.035);
    let h2 = ca + vec3<f32>(0.0, 0.035, -0.035);
    bonds = min(bonds, min(am_bond(q, ca, h1), am_bond(q, ca, h2)));
    var hs = min(sd_sphere(q - h1, 0.016), sd_sphere(q - h2, 0.016));
    if (D(4) > 0.5) {
        let o1 = c + vec3<f32>(0.045, 0.0, 0.045);
        let o2 = c + vec3<f32>(0.045, 0.0, -0.045);
        bonds = min(bonds, min(am_bond(q, ca, c), min(am_bond(q, c, o1), am_bond(q, c, o2))));
        o = un(o, U2(sd_sphere(q - c, 0.03), 21.0));
        o = un(o, U2(min(sd_sphere(q - o1, 0.029), sd_sphere(q - o2, 0.029)), 5.0));
        if (given) {
            o = un(o, U2(sd_sphere(q - o2 - vec3<f32>(0.0, 0.045, 0.0), 0.016), 15.0));
        } else {
            let ho = o2 + vec3<f32>(0.03, 0.0, -0.03);
            bonds = min(bonds, am_bond(q, o2, ho));
            hs = min(hs, sd_sphere(q - ho, 0.016));
        }
    }
    if (D(5) > 0.5) {
        let a = n + vec3<f32>(-0.035, -0.012, 0.035);
        let b = n + vec3<f32>(-0.035, -0.012, -0.035);
        bonds = min(bonds, min(am_bond(q, n, a), am_bond(q, n, b)));
        hs = min(hs, min(sd_sphere(q - a, 0.016), sd_sphere(q - b, 0.016)));
        o = un(o, U2(sd_sphere(q - n, 0.03), 4.0));
        if (holds) {
            let t = n + vec3<f32>(-0.01, 0.045, 0.0);
            bonds = min(bonds, am_bond(q, n, t));
            hs = min(hs, sd_sphere(q - t, 0.016));
            o = un(o, U2(sd_sphere(q - n - vec3<f32>(-0.05, 0.065, 0.0), 0.016), 16.0));
        }
    }
    o = un(o, U2(hs, 6.0));
    return un(o, U2(bonds, 13.0));
}

fn map_amino(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    let half = vec2<f32>((AM_COLS - 1.0) * 0.5, (AM_ROWS - 1.0) * 0.5);
    // The pH scale in front.
    let sx = AM_SCALE;
    let sz = half.y * AM_GAP + 0.3;
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, 0.03, sz), vec3<f32>(sx, 0.03, 0.08), 0.01), 14.0));
    let x = am_at(D(1), sx);
    o = un(o, U2(sd_capsule(p, vec3<f32>(x, 0.07, sz), vec3<f32>(x, 0.2, sz), 0.025), 13.0));
    for (var k = 2; k <= 3; k++) {
        o = un(o, U2(sd_box(p - vec3<f32>(am_at(D(k), sx), 0.07, sz + 0.1), vec3<f32>(0.01, 0.04, 0.02)), 18.0));
    }
    if (p.y > 0.2) { return un(o, U2(p.y - 0.15, 0.0)); }
    let c = clamp(round(p.xz / AM_GAP + half), vec2<f32>(0.0), vec2<f32>(AM_COLS - 1.0, AM_ROWS - 1.0));
    let slot = c.y * AM_COLS + c.x;
    if (slot < D(0)) {
        let centre = vec3<f32>((c.x - half.x) * AM_GAP, 0.0, (c.y - half.y) * AM_GAP);
        let r = rot2(hash(vec3<f32>(c, 8.0)) * TAU);
        let q0 = p - centre;
        let q = vec3<f32>((r * q0.xz).x, q0.y, (r * q0.xz).y);
        o = un(o, am_molecule(q, D(16 + i32(slot))));
    }
    let inner = abs(p.xz / AM_GAP + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * AM_GAP;
    let field = sd_box(p, vec3<f32>(half.x * AM_GAP + 0.12, 0.2, half.y * AM_GAP + 0.12));
    if (field < 0.0) { o.x = min(o.x, max(edge, 0.0) + 0.01); }
    return o;
}

fn vol_amino(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The pH scale in a universal indicator's colours: red, orange, yellow, green, blue, violet.
fn paint_amino(p: vec3<f32>) -> vec3<f32> {
    let sx = AM_SCALE;
    let t = clamp((p.x + sx) / (2.0 * sx), 0.0, 1.0) * 5.0;
    var cols = array<vec3<f32>, 6>(
        vec3<f32>(0.9, 0.15, 0.12), vec3<f32>(0.95, 0.5, 0.1), vec3<f32>(0.95, 0.85, 0.2),
        vec3<f32>(0.3, 0.75, 0.3), vec3<f32>(0.2, 0.4, 0.9), vec3<f32>(0.45, 0.2, 0.7));
    let i = i32(floor(min(t, 4.999)));
    return lin(mix(cols[i], cols[i + 1], fract(t))) * 0.8;
}
