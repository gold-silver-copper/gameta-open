// A strand of DNA being copied: the template's D(0) bases along a double helix on
// the x axis (D(8 + i): 0..3, the base), the copy grown along it to D(1) bases
// (D(60 + i): its base; D(110 + i): 1 where it is the wrong one, which glows); the
// polymerase sitting where the copy grows. Ten and a half pairs to a turn, a
// rise of D(2) a pair, a radius of D(3).

const HX_TEMPLATE: i32 = 8;
const HX_COPY: i32 = 60;
const HX_WRONG: i32 = 110;
// The two strands' backbones at a pair, apart round the axis (the minor groove side).
const HX_APART: f32 = 2.4;

fn hx_x(i: f32) -> f32 { return (i - (D(0) - 1.0) * 0.5) * D(2); }
fn hx_at(i: f32, strand: f32) -> vec3<f32> {
    let a = i * TAU / 10.5 + strand * HX_APART;
    return vec3<f32>(hx_x(i), cos(a) * D(3), sin(a) * D(3));
}
fn hx_base_mat(b: f32) -> f32 {
    if (b < 0.5) { return 19.0; }
    if (b < 1.5) { return 9.0; }
    if (b < 2.5) { return 2.0; }
    return 1.0;
}

fn map_helix(p: vec3<f32>) -> vec2<f32> {
    let r = D(3);
    var o = U2(p.y + 60.0, 0.0);
    let half = (D(0) - 1.0) * 0.5 * D(2);
    let bound = max(abs(p.x) - half - 0.3, length(p.yz) - r * 1.4);
    let n = D(0);
    let copied = D(1);
    // The polymerase: a lumpy protein over the pair where the copy grows.
    if (copied > 0.5 && copied < n - 0.5) {
        let c = vec3<f32>(hx_x(copied - 0.5) + D(2) * 1.5, r * 0.4, r * 1.1);
        var e = sd_sphere(p - c, r * 1.15);
        e = smin(e, sd_sphere(p - c - vec3<f32>(D(2) * 3.0, r * 0.5, -r * 0.3), r * 0.8), r * 0.4);
        e = smin(e, sd_sphere(p - c - vec3<f32>(-D(2) * 2.0, -r * 0.6, r * 0.2), r * 0.7), r * 0.4);
        o = un(o, U2(e, 3.0));
    }
    if (bound > 0.2) { return un(o, U2(bound, 0.0)); }
    let k0 = clamp(round(p.x / D(2) + (n - 1.0) * 0.5), 0.0, n - 1.0);
    for (var dk = -1; dk <= 1; dk++) {
        let i = k0 + f32(dk);
        if (i < 0.0 || i > n - 1.0) { continue; }
        let a = hx_at(i, 0.0);
        let b = hx_at(i, 1.0);
        let mid = mix(a, b, 0.5);
        // The template: its backbone bead, the link to the next, and its base reaching in.
        var d = sd_sphere(p - a, r * 0.17);
        if (i < n - 1.0) { d = min(d, sd_capsule(p, a, hx_at(i + 1.0, 0.0), r * 0.08)); }
        o = un(o, U2(d, 6.0));
        let tb = D(HX_TEMPLATE + i32(i));
        o = un(o, U2(sd_capsule(p, a, mix(a, b, 0.48), r * 0.11), hx_base_mat(tb)));
        if (i < copied - 0.5) {
            var e = sd_sphere(p - b, r * 0.17);
            if (i < copied - 1.5) { e = min(e, sd_capsule(p, b, hx_at(i + 1.0, 1.0), r * 0.08)); }
            o = un(o, U2(e, 12.0));
            let wrong = D(HX_WRONG + i32(i)) > 0.5;
            // A wrong base does not meet its partner: it bends away from the axis.
            let end = select(mix(b, a, 0.48), mid + vec3<f32>(0.0, r * 0.35, 0.0), wrong);
            let cb = D(HX_COPY + i32(i));
            o = un(o, U2(sd_capsule(p, b, end, select(r * 0.11, r * 0.14, wrong)), select(hx_base_mat(cb), 16.0, wrong)));
        }
    }
    return o;
}

fn vol_helix(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_helix(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
