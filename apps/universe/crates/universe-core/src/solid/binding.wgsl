// A cell's membrane seen from outside with its receptors standing in it, one
// a place of BD_COLS × BD_ROWS (D(0) of them), each a bundle of seven helices
// round a pocket: D(16 + place) 1 where the drug sits in the pocket (the
// receptor gold, holding). The
// drug in the fluid above, as dense as D(1) (the dose's place on a log scale
// from 0.01 to 100 µM).

const BD_COLS: f32 = 20.0;
const BD_ROWS: f32 = 15.0;
const BD_GAP: f32 = 0.24;

fn bd_receptor(q: vec3<f32>) -> f32 {
    let bound = sd_cyl(q - vec3<f32>(0.0, 0.03, 0.0), 0.09, 0.11);
    if (bound > 0.02) { return bound; }
    var d = 1e3;
    for (var i = 0; i < 7; i++) {
        let a = f32(i) * 0.8976;
        let c = vec3<f32>(cos(a), 0.0, sin(a)) * 0.05;
        d = smin(d, sd_capsule(q, c - vec3<f32>(0.0, 0.05, 0.0), c + vec3<f32>(0.0, 0.11, 0.0), 0.024), 0.015);
    }
    // The pocket, open to the outside.
    return smax(d, -sd_sphere(q - vec3<f32>(0.0, 0.12, 0.0), 0.04), 0.01);
}

fn map_binding(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.06, 7.0);
    let half = vec2<f32>((BD_COLS - 1.0) * 0.5, (BD_ROWS - 1.0) * 0.5);
    let c = clamp(round(p.xz / BD_GAP + half), vec2<f32>(0.0), vec2<f32>(BD_COLS - 1.0, BD_ROWS - 1.0));
    let slot = c.y * BD_COLS + c.x;
    if (p.y < 0.25 && slot < D(0)) {
        let q = p - vec3<f32>((c.x - half.x) * BD_GAP, 0.0, (c.y - half.y) * BD_GAP);
        let held = D(16 + i32(slot)) > 0.5;
        o = un(o, U2(bd_receptor(q), select(11.0, 2.0, held)));
        if (held) {
            o = un(o, U2(sd_rbox(q - vec3<f32>(0.0, 0.12, 0.0), vec3<f32>(0.025), 0.012), 5.0));
        }
        let inner = abs(p.xz / BD_GAP + half - c);
        let edge = (0.5 - max(inner.x, inner.y)) * BD_GAP;
        if (abs(p.x) < half.x * BD_GAP + 0.12 && abs(p.z) < half.y * BD_GAP + 0.12) {
            o.x = min(o.x, max(edge, 0.0) + 0.02);
        }
    }
    // The drug above.
    let lo = vec3<f32>(-2.4, 0.3, -1.8);
    let hi = vec3<f32>(2.4, 1.0, 1.8);
    let outside = sd_box(p - (lo + hi) * 0.5, (hi - lo) * 0.5);
    if (outside > 0.05) { return un(o, U2(outside, 0.0)); }
    let g = 0.16;
    let cell = floor((p - lo) / g);
    let mid = lo + (cell + 0.5) * g;
    var m = U2(max(g * 0.5 - max(max(abs(p.x - mid.x), abs(p.y - mid.y)), abs(p.z - mid.z)), 0.0) + 0.03, 0.0);
    if (outside < 0.0 && hash(cell + vec3<f32>(3.0, 5.0, 1.0)) < D(1) * 0.35) {
        m = un(m, U2(sd_rbox(p - mid, vec3<f32>(0.022), 0.01), 5.0));
    }
    return un(o, m);
}

fn vol_binding(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_binding(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
