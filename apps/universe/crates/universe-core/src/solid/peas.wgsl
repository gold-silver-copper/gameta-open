// Peas, each one offspring of a cross. D(1) 0: one gene, the latest offspring
// in open pods, eight a pod, PS_PODS of them: D(16 + i) 0 none, 1 aa (green),
// 2 Aa, 3 AA (yellow); a carrier is yellow where one A is enough (D(2) = 1),
// in between where it is not. D(1) 1: two genes, the latest offspring sorted
// into four dishes by look (yellow round, yellow wrinkled, green round, green
// wrinkled), each place of a dish's grid filled where D(16 + dish * 361 +
// place) is 1, filled from the middle out.

const PS_COLS: i32 = 6;
const PS_ROWS: i32 = 5;
const PS_DX: f32 = 0.95;
const PS_DZ: f32 = 0.5;
const PS_GAP: f32 = 0.085;
const DS_GAP: f32 = 0.064;
const DS_R: f32 = 0.64;

fn ps_wrinkled(q: vec3<f32>, r: f32) -> f32 {
    let w = sin(q.x * 160.0) * sin(q.y * 150.0 + 1.0) * sin(q.z * 170.0 + 2.0);
    return (length(q) - r + 0.004 * w) * 0.8;
}

fn ps_pods(p: vec3<f32>) -> vec2<f32> {
    var o = U2(1e3, 0.0);
    let ci = clamp(round(p.x / PS_DX + f32(PS_COLS - 1) * 0.5), 0.0, f32(PS_COLS - 1));
    let ri = clamp(round(p.z / PS_DZ + f32(PS_ROWS - 1) * 0.5), 0.0, f32(PS_ROWS - 1));
    let c = vec3<f32>((ci - f32(PS_COLS - 1) * 0.5) * PS_DX, 0.07, (ri - f32(PS_ROWS - 1) * 0.5) * PS_DZ);
    let q = p - c;
    // The pod: a shell open on top.
    let half = PS_GAP * 3.5 + 0.04;
    let outer = sd_capsule(q, vec3<f32>(-half, 0.0, 0.0), vec3<f32>(half, 0.0, 0.0), 0.065);
    let shell = max(abs(outer) - 0.006, q.y - 0.015);
    o = un(o, U2(shell, 6.0));
    // Its peas.
    let pod = i32(ri) * PS_COLS + i32(ci);
    let k = clamp(round(q.x / PS_GAP + 3.5), 0.0, 7.0);
    let kind = D(16 + pod * 8 + i32(k));
    if (kind > 0.5) {
        let pc = vec3<f32>((k - 3.5) * PS_GAP, 0.0, 0.0);
        let m = select(select(select(2.0, 9.0, kind < 1.5), 17.0, kind > 1.5 && kind < 2.5 && D(2) < 0.5), 2.0, kind > 2.5);
        o = un(o, U2(sd_sphere(q - pc, 0.036), m));
    }
    let inner = abs(p.xz - c.xz) - vec2<f32>(PS_DX * 0.5, PS_DZ * 0.5);
    o.x = min(o.x, max(-max(inner.x, inner.y), 0.0) + 0.02);
    return o;
}

fn ps_dishes(p: vec3<f32>) -> vec2<f32> {
    var o = U2(1e3, 0.0);
    let di = clamp(round((p.x + 2.1) / 1.4), 0.0, 3.0);
    let c = vec3<f32>(-2.1 + di * 1.4, 0.0, 0.0);
    let q = p - c;
    // The dish: a base and a rim.
    o = un(o, U2(sd_cyl(q - vec3<f32>(0.0, 0.008, 0.0), DS_R, 0.008), 13.0));
    o = un(o, U2(sd_torus(q - vec3<f32>(0.0, 0.03, 0.0), DS_R, 0.018), 13.0));
    // The peas on its grid.
    let g = clamp(round(q.xz / DS_GAP + 9.0), vec2<f32>(0.0), vec2<f32>(18.0));
    let filled = D(16 + i32(di) * 361 + i32(g.y * 19.0 + g.x));
    if (filled > 0.5) {
        let pc = vec3<f32>((g.x - 9.0) * DS_GAP, 0.045, (g.y - 9.0) * DS_GAP);
        let yellow = di < 1.5;
        let wrinkled = di > 0.5 && di < 1.5 || di > 2.5;
        let d = select(sd_sphere(q - pc, 0.029), ps_wrinkled(q - pc, 0.029), wrinkled);
        o = un(o, U2(d, select(9.0, 2.0, yellow)));
    }
    let inner = abs(q.xz / DS_GAP + 9.0 - g);
    let edge = (0.5 - max(inner.x, inner.y)) * DS_GAP;
    if (length(q.xz) < DS_R) { o.x = min(o.x, max(edge, 0.0) + 0.008); }
    o.x = min(o.x, max(abs(q.x) - 0.7, 0.0) + 0.02);
    return o;
}

fn map_peas(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    if (p.y > 0.2) { return un(o, U2(p.y - 0.15, 0.0)); }
    if (D(1) > 0.5) {
        return un(o, ps_dishes(p));
    }
    return un(o, ps_pods(p));
}

fn vol_peas(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// A carrier where one A is not enough: between green and yellow.
fn paint_peas(p: vec3<f32>) -> vec3<f32> { return lin(vec3<f32>(1.0, 0.78, 0.35)) * 0.35; }
