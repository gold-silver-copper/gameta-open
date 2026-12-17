// An air sac (alveolus) with its front cut away, and a capillary round its
// waist, open on top. Oxygen fills the sac as densely as its pressure (D(3),
// over 120 mmHg); the sac's wall and the capillary's are as thick as the
// model's membrane (D(2)). A plug of red cells rides the capillary D(0) of the
// way along its transit, lit from dark to bright red as its haemoglobin fills
// (D(1), the share of sites filled); beside it as many oxygen molecules
// crossing the wall as the pressure difference gives (D(4), over 40).

const AV_C: vec3<f32> = vec3<f32>(0.0, 0.75, 0.0);
const AV_R: f32 = 1.0;
const AV_CAP: f32 = 0.085;

fn av_angle(along: f32) -> f32 { return -2.6 + along * 5.2; }

fn map_alveolus(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.6, 0.0);
    let w = D(2);
    let q = p - AV_C;
    // The sac: a shell, its front quarter cut away.
    let shell = abs(length(q) - AV_R) - w;
    o = un(o, U2(max(shell, min(q.z - 0.1, q.x + 0.3)), 6.0));
    // The capillary round its waist, a trough open on top.
    let ring = vec2<f32>(length(q.xz) - (AV_R + w + AV_CAP + 0.01), q.y);
    let tube = abs(length(ring) - AV_CAP) - w;
    o = un(o, U2(max(tube, ring.y - 0.02), 3.0));
    // The plug of red cells, along the capillary.
    let a0 = av_angle(clamp(D(0), 0.0, 1.0));
    let rc = AV_R + w + AV_CAP + 0.01;
    var cells = 1e3;
    for (var k = -3; k <= 3; k++) {
        let a = a0 + f32(k) * 0.055;
        let c = vec3<f32>(cos(a) * rc, 0.01, sin(a) * rc);
        // Each a disc standing across the capillary.
        let t = vec3<f32>(-sin(a), 0.0, cos(a));
        let rel = q - c;
        let along = dot(rel, t);
        let across = length(rel - t * along);
        let disc = max(abs(along) - 0.018, across - 0.062) - 0.01;
        cells = min(cells, disc);
    }
    o = un(o, U2(cells, 14.0));
    // Oxygen in the sac: places on a lattice inside it, filled by their lot.
    let g = 0.12;
    let cell = floor(q / g);
    let mid = (cell + 0.5) * g;
    let to_edge = g * 0.5 - max(max(abs(q.x - mid.x), abs(q.y - mid.y)), abs(q.z - mid.z));
    if (length(q) < AV_R) {
        var m = U2(max(to_edge, 0.0) + 0.03, 0.0);
        if (length(mid) < AV_R - w - 0.06 && hash(cell + vec3<f32>(1.0, 4.0, 9.0)) < D(3) * 0.12) {
            m = un(m, U2(sd_sphere(q - mid, 0.022), 4.0));
        }
        o = un(o, m);
    }
    // Oxygen crossing the wall beside the plug.
    let n = i32(round(clamp(D(4), 0.0, 1.0) * 40.0));
    let near = length(q.xz) - AV_R;
    if (abs(near) < 0.35 && abs(q.y) < 0.3) {
        for (var k = 0; k < 40; k++) {
            if (k >= n) { break; }
            let h = hash3(vec3<f32>(f32(k), 3.0, 1.0));
            let a = a0 + (h.x - 0.5) * 0.5;
            let r = AV_R - 0.15 + h.y * (0.3 + w * 2.0);
            let c = vec3<f32>(cos(a) * r, (h.z - 0.5) * 0.18, sin(a) * r);
            o = un(o, U2(sd_sphere(q - c, 0.02), 4.0));
        }
    }
    return o;
}

fn vol_alveolus(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The plug's cells: dark red unloaded, bright as their haemoglobin fills.
fn paint_alveolus(p: vec3<f32>) -> vec3<f32> {
    let s = clamp(D(1), 0.0, 1.0);
    return mix(lin(vec3<f32>(0.35, 0.06, 0.16)), lin(vec3<f32>(1.0, 0.25, 0.2)), s) * (0.5 + 0.8 * s);
}
