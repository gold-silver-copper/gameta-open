// The newest generation of a population, one individual a place on a grid of
// D(2) columns by D(4) rows, D(3) apart: D(16 + place) 0 empty, 1 AA, 2 Aa, 3 aa, 4 AA and
// 5 aa that did not live to breed. D(1) the organism: 0 flowers (AA red, Aa
// pink, aa white: neither form hides the other); 1 ladybirds, each wing case
// one of its two alleles (A red, a yellow); 2 snails (AA dark shells, Aa
// banded, aa pale; those that did not breed an empty shell on its side).

fn gd_flower(q: vec3<f32>, kind: f32) -> vec2<f32> {
    var o = U2(sd_capsule(q, vec3<f32>(0.0), vec3<f32>(0.0, 0.17, 0.0), 0.007), 9.0);
    let c = vec3<f32>(0.0, 0.18, 0.0);
    let a = atan2(q.z, q.x);
    let k = round(a / (TAU / 5.0)) * (TAU / 5.0);
    let pc = c + vec3<f32>(cos(k), 0.0, sin(k)) * 0.035;
    let r = q - pc;
    let petal = (length(r * vec3<f32>(1.0, 3.0, 1.4)) - 0.03) / 3.0;
    o = un(o, U2(petal, select(select(6.0, 3.0, kind > 1.5 && kind < 2.5), 5.0, kind < 1.5)));
    o = un(o, U2(sd_sphere(q - c - vec3<f32>(0.0, 0.006, 0.0), 0.016), 2.0));
    return o;
}

fn gd_ladybird(q: vec3<f32>, kind: f32) -> vec2<f32> {
    // Wing cases: left one allele, right the other; A red, a yellow. A domed oval
    // (head toward +x), the black seam between the cases and three black spots on
    // each, the black shield behind the head with its two white patches, six legs.
    let rad = vec3<f32>(0.105, 0.08, 0.088);
    let e = (q - vec3<f32>(-0.012, 0.0, 0.0)) / rad;
    let dome = max((length(e) - 1.0) * 0.08, -q.y);
    let left = select(5.0, 2.0, kind > 2.5);
    let right = select(5.0, 2.0, kind > 1.5);
    var m = select(right, left, q.z < 0.0);
    let s = vec2<f32>(q.x, abs(q.z));
    let spot = min(min(length(s - vec2<f32>(0.03, 0.045)), length(s - vec2<f32>(-0.025, 0.06))),
        length(s - vec2<f32>(-0.07, 0.03)));
    if (abs(q.z) < 0.005 || spot < 0.018) { m = 0.0; }
    if (q.x > 0.06) {
        // The shield: black, its sides white.
        m = select(0.0, 30.0, abs(q.z) > 0.04);
    }
    var o = U2(dome, m);
    o = un(o, U2(sd_sphere(q - vec3<f32>(0.1, 0.012, 0.0), 0.028), 0.0));
    var legs = 1e3;
    for (var i = 0; i < 3; i++) {
        let x = 0.04 - 0.045 * f32(i);
        let tip = vec3<f32>(x + 0.02 * f32(1 - i), 0.004, 0.112);
        legs = min(legs, sd_capsule(vec3<f32>(q.x, q.y, abs(q.z)), vec3<f32>(x, 0.02, 0.06), tip, 0.006));
    }
    o = un(o, U2(legs, 0.0));
    return o;
}

fn gd_snail(q0: vec3<f32>, kind: f32) -> vec2<f32> {
    let lost = kind > 3.5;
    var q = q0;
    if (lost) {
        // An empty shell on its side.
        q = vec3<f32>(q0.x, q0.z + 0.05, -(q0.y - 0.05));
    }
    let sc = q - vec3<f32>(-0.01, 0.075, 0.0);
    let shell = smin(sd_sphere(sc, 0.07), sd_capsule(sc, vec3<f32>(0.0), vec3<f32>(-0.02, 0.06, 0.0), 0.03), 0.03);
    let dark = kind < 1.5 || (kind > 3.5 && kind < 4.5);
    let pale = (kind > 2.5 && kind < 3.5) || kind > 4.5;
    let band = sin(length(sc) * 140.0) > 0.0;
    var m = select(select(select(21.0, 2.0, band), 2.0, pale), 21.0, dark);
    if (lost) { m = 13.0; }
    var o = U2(shell, m);
    if (!lost) {
        var b = sd_capsule(q, vec3<f32>(-0.08, 0.018, 0.0), vec3<f32>(0.08, 0.018, 0.0), 0.02);
        b = min(b, sd_capsule(q, vec3<f32>(0.075, 0.025, 0.01), vec3<f32>(0.1, 0.07, 0.02), 0.005));
        b = min(b, sd_capsule(q, vec3<f32>(0.075, 0.025, -0.01), vec3<f32>(0.1, 0.07, -0.02), 0.005));
        o = un(o, U2(b, 6.0));
    }
    return o;
}

fn map_garden(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    if (p.y > 0.3) { return un(o, U2(p.y - 0.25, 0.0)); }
    let cols = max(D(2), 1.0);
    let gap = max(D(3), 0.05);
    let rows = max(D(4), 1.0);
    let half = vec2<f32>((cols - 1.0) * 0.5, (rows - 1.0) * 0.5);
    let c = clamp(round(p.xz / gap + half), vec2<f32>(0.0), vec2<f32>(cols - 1.0, rows - 1.0));
    let slot = c.y * cols + c.x;
    let kind = D(16 + i32(slot));
    if (kind > 0.5) {
        let centre = vec3<f32>((c.x - half.x) * gap, 0.0, (c.y - half.y) * gap);
        let jit = (hash3(vec3<f32>(c, 7.0)).xz - 0.5) * gap * 0.15;
        let r = rot2(hash(vec3<f32>(c, 5.0)) * TAU);
        let q0 = p - centre - vec3<f32>(jit.x, 0.0, jit.y);
        let q = vec3<f32>((r * q0.xz).x, q0.y, (r * q0.xz).y);
        var m = U2(1e3, 0.0);
        if (D(1) < 0.5) {
            m = gd_flower(q, kind);
        } else if (D(1) < 1.5) {
            m = gd_ladybird(q / (gap * 0.42 / 0.12), kind);
            m.x *= gap * 0.42 / 0.12;
        } else {
            m = gd_snail(q, kind);
        }
        o = un(o, m);
    }
    let inner = abs(p.xz / gap + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * gap;
    let field = sd_box(p, vec3<f32>(half.x * gap + gap * 0.5, 0.3, half.y * gap + gap * 0.5));
    if (field < 0.0) { o.x = min(o.x, max(edge, 0.0) + 0.03); }
    return o;
}

fn vol_garden(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_garden(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
