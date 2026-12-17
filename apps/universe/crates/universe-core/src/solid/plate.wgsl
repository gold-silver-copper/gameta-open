// Samples measured by their colour. D(1) 0: six cuvettes of haemoglobin in a
// row, each liquid from dark purple-red (no oxygen held) to bright red (every
// site filled) as D(16 + k), the share of its sites filled. D(1) 1: a
// microplate, two rows of five wells (competitive inhibitor behind, enzymes
// put out of work in front, [S] rising to the right), each liquid turning
// yellow as its product builds up: D(16 + k), the product over PL_FULL.

const CV_GAP: f32 = 0.55;
const WL_DX: f32 = 0.5;
const WL_DZ: f32 = 0.55;

fn pl_cuvettes(p: vec3<f32>) -> vec2<f32> {
    let k = clamp(round(p.x / CV_GAP + 2.5), 0.0, 5.0);
    let q = p - vec3<f32>((k - 2.5) * CV_GAP, 0.0, 0.0);
    // The cuvette's frame: a base, four corner posts and a cap; the liquid inside.
    var o = U2(sd_rbox(q - vec3<f32>(0.0, 0.03, 0.0), vec3<f32>(0.17, 0.03, 0.17), 0.01), 13.0);
    let c = vec3<f32>(abs(q.x) - 0.15, q.y - 0.55, abs(q.z) - 0.15);
    o = un(o, U2(sd_box(c, vec3<f32>(0.015, 0.5, 0.015)), 13.0));
    o = un(o, U2(sd_rbox(q - vec3<f32>(0.0, 1.07, 0.0), vec3<f32>(0.17, 0.03, 0.17), 0.01), 0.0));
    o = un(o, U2(sd_box(q - vec3<f32>(0.0, 0.45, 0.0), vec3<f32>(0.14, 0.39, 0.14)), 14.0));
    if (abs(p.z) < 0.3 && p.y < 1.2 && abs(p.x) < 1.7) {
        o.x = min(o.x, max(abs(p.x - (k - 2.5) * CV_GAP) - 0.2, 0.0) + 0.02);
    }
    return o;
}

fn pl_plate(p: vec3<f32>) -> vec2<f32> {
    let body = sd_rbox(p - vec3<f32>(0.0, 0.12, 0.0), vec3<f32>(1.45, 0.12, 0.65), 0.03);
    let cx = clamp(round(p.x / WL_DX + 2.0), 0.0, 4.0);
    let cz = select(0.0, 1.0, p.z > 0.0);
    let q = p - vec3<f32>((cx - 2.0) * WL_DX, 0.0, (cz - 0.5) * WL_DZ);
    let well = sd_cyl(q - vec3<f32>(0.0, 0.2, 0.0), 0.17, 0.2);
    var o = U2(max(body, -well), 13.0);
    o = un(o, U2(sd_cyl(q - vec3<f32>(0.0, 0.17, 0.0), 0.165, 0.16), 14.0));
    return o;
}

fn map_plate(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    if (D(1) > 0.5) { return un(o, pl_plate(p)); }
    return un(o, pl_cuvettes(p));
}

fn vol_plate(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }

// Each sample's colour from its own number.
fn paint_plate(p: vec3<f32>) -> vec3<f32> {
    if (D(1) > 0.5) {
        let cx = clamp(round(p.x / WL_DX + 2.0), 0.0, 4.0);
        let cz = select(0.0, 1.0, p.z > 0.0);
        let k = i32(cz * 5.0 + cx);
        let y = clamp(D(16 + k), 0.0, 1.0);
        return mix(lin(vec3<f32>(0.8, 0.86, 0.95)) * 0.45, lin(vec3<f32>(1.0, 0.8, 0.05)) * 1.1, y);
    }
    let k = i32(clamp(round(p.x / CV_GAP + 2.5), 0.0, 5.0));
    let s = clamp(D(16 + k), 0.0, 1.0);
    return mix(lin(vec3<f32>(0.32, 0.04, 0.2)), lin(vec3<f32>(0.95, 0.12, 0.1)), s) * (0.45 + 0.4 * s);
}
