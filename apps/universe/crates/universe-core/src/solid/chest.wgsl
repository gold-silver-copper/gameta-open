// A breath: the windpipe (glass, cut open in front, as wide as the airway's
// radius D(1) in the model's mm), the two lungs on their bronchi, the diaphragm
// under them, the ribs behind. D(0) the air in above rest, L (at most 3): each
// lung's size grows by CH_GROW of itself a litre and the diaphragm's dome sinks
// CH_SINK a litre (the drawing's scale); the air in the windpipe moved down by
// CH_FLOW a litre, so it moves exactly as the volume the lungs take in.

const CH_GROW: f32 = 0.12;
const CH_SINK: f32 = 0.22;
const CH_FLOW: f32 = 0.9;
const CH_TOP: f32 = 1.55;
const CH_FORK: f32 = 0.75;

fn ch_lung(q: vec3<f32>, side: f32, s: f32) -> f32 {
    // A lung: tall, rounded at the apex, flat against the middle, its base cupped
    // on the diaphragm; the left one with a notch for the heart.
    var c = q / s;
    // Narrow at the apex, broad at the base.
    c = vec3<f32>(c.x / (0.8 + 0.25 * clamp(-c.y, -0.8, 0.8)), c.y, c.z);
    var d = length(c / vec3<f32>(0.42, 0.8, 0.42)) - 1.0;
    d *= 0.42;
    d = smax(d, -(length(c - vec3<f32>(0.0, -1.05, 0.0)) - 0.5), 0.08);
    d = smax(d, side * c.x - 0.38, 0.1);
    if (side > 0.0) {
        d = smax(d, -(length(c - vec3<f32>(0.42, -0.4, 0.22)) - 0.28), 0.06);
    }
    return d * s;
}

fn map_chest(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 1.2, 0.0);
    let v = clamp(D(0), 0.0, 3.0);
    let s = 1.0 + CH_GROW * v;
    let r = 0.035 + 0.035 * D(1);
    // The windpipe, open in front, and its two bronchi.
    let pipe = max(max(abs(length(p.xz) - r) - 0.012, abs(p.y - (CH_TOP + CH_FORK) * 0.5) - (CH_TOP - CH_FORK) * 0.5), p.z);
    o = un(o, U2(pipe, 13.0));
    let ry = p.y - (floor(p.y / 0.09) + 0.5) * 0.09;
    let ring = max(length(vec2<f32>(length(p.xz) - r - 0.01, ry)) - 0.018, max(abs(p.y - (CH_TOP + CH_FORK) * 0.5) - (CH_TOP - CH_FORK) * 0.5 + 0.03, p.z + 0.4 * r));
    o = un(o, U2(ring, 6.0));
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        let tip = vec3<f32>(side * 0.42 * s, 0.35, 0.0);
        o = un(o, U2(sd_capsule(p, vec3<f32>(0.0, CH_FORK, 0.0), tip, r * 0.8), 13.0));
        o = un(o, U2(ch_lung(p - vec3<f32>(side * (0.5 * s + 0.08), 0.1 - 0.5 * CH_SINK * v, 0.0), side, s), 3.0));
    }
    // The air in the windpipe: rings of molecules moved down with the volume taken in.
    if (length(p.xz) < r && p.y < CH_TOP && p.y > CH_FORK) {
        let g = 0.07;
        let y = p.y + CH_FLOW * v;
        let k = floor(y / g);
        let a = hash(vec3<f32>(k, 1.0, 2.0)) * TAU;
        let c = vec3<f32>(cos(a) * r * 0.5, (k + 0.5) * g - CH_FLOW * v, sin(a) * r * 0.5);
        o = un(o, U2(sd_sphere(p - c, 0.014), 4.0));
        o.x = min(o.x, 0.02);
    } else {
        o.x = min(o.x, max(length(p.xz) - r, abs(p.y - (CH_TOP + CH_FORK) * 0.5) - (CH_TOP - CH_FORK) * 0.5) + 0.01);
    }
    // The diaphragm: a dome of muscle under the lungs, sunk as they fill.
    let dome_y = -0.85 - CH_SINK * v;
    let dq = p - vec3<f32>(0.0, dome_y, 0.0);
    let dome = max(abs(length(dq / vec3<f32>(0.98, 0.42, 0.5)) - 1.0) * 0.38 - 0.03, -dq.y);
    o = un(o, U2(max(dome, -dq.y - 0.4), 20.0));
    // The ribs behind: arcs round the back of the chest.
    if (p.z < 0.05) {
        for (var k = 0; k < 6; k++) {
            let y = 1.0 - f32(k) * 0.3;
            let w = vec2<f32>(0.85 + 0.07 * f32(min(k, 3)), 0.62);
            let e = (length(p.xz / w) - 1.0) * min(w.x, w.y);
            let rib = length(vec2<f32>(e, p.y - y + 0.12 * p.x * p.x)) - 0.026;
            o = un(o, U2(max(rib, p.z), 13.0));
        }
    }
    return o;
}

fn vol_chest(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_chest(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
