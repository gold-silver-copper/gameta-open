// Coins lying on a table, D(1) columns by D(2) rows, CN_GAP apart. Coin k is
// D(16 + k): 0 tails up, 1 heads up, 2 heads up and the newest throw, 3 tails
// up and the newest, -1 no coin. Heads is gold with a raised head; tails is
// silver with a raised ring. The newest stands a little proud, ringed with light.
// D(0) = 1 adds, in front of the coins, stacks of coins on a line from share 0
// to share 1 of heads: D(3) places, stack j D(D(4) + j) coins tall (j < D(3)).
// D(0) = 2: no table; each place holds a stack of D(16 + k) coins instead (a
// person's wealth, say), D(5) the tallest.
// Nothing here moves with time: only the model's numbers move it, through D.

const CN_GAP: f32 = 0.25;
const CN_R: f32 = 0.1;
const CN_H: f32 = 0.012;
const CN_STACKS: i32 = 41;

// One coin lying flat at q (its middle at the origin), face up `heads`.
fn cn_coin(q: vec3<f32>, heads: bool) -> vec2<f32> {
    var body = sd_cyl(q, CN_R, CN_H);
    // A milled rim.
    body = smax(body, -sd_cyl(q - vec3<f32>(0.0, CN_H, 0.0), CN_R - 0.012, 0.004), 0.003);
    var relief: f32;
    if (heads) {
        // A head in profile: a skull, a face and a neck, low on the face.
        let f = q - vec3<f32>(0.0, CN_H - 0.002, 0.0);
        let skull = sd_sphere(vec3<f32>(f.x * 1.0, f.y * 4.0, f.z) - vec3<f32>(0.0, 0.0, -0.005), 0.042) / 4.0;
        let nose = sd_sphere(vec3<f32>(f.x, f.y * 4.0, f.z) - vec3<f32>(0.04, 0.0, 0.0), 0.012) / 4.0;
        relief = smin(skull, nose, 0.004);
    } else {
        relief = sd_torus(q - vec3<f32>(0.0, CN_H, 0.0), 0.05, 0.006);
    }
    let m = select(13.0, 2.0, heads);
    return U2(smin(body, relief, 0.003), m);
}

fn cn_stacks(p: vec3<f32>, z0: f32, width: f32) -> vec2<f32> {
    let n = i32(D(3));
    let step = width / f32(max(n - 1, 1));
    let x = clamp(round((p.x + width * 0.5) / step), 0.0, f32(n - 1));
    let j = i32(x);
    let tall = D(i32(D(4)) + j);
    let c = vec3<f32>(x * step - width * 0.5, 0.0, z0);
    let q = p - c;
    let r = min(step * 0.45, CN_R);
    var o = U2(1e3, 0.0);
    if (tall > 0.5) {
        let h = tall * CN_H * 2.0;
        // The stack: coins one on another, a groove between each.
        var s = sd_cyl(q - vec3<f32>(0.0, h * 0.5, 0.0), r, h * 0.5);
        let ring = abs(fract(q.y / (CN_H * 2.0)) - 0.5) * CN_H * 2.0;
        s = max(s, -(min(ring - 0.003, length(q.xz) - r + 0.003)));
        o = U2(s, 2.0);
    }
    // No nearer than the next stack's place.
    if (abs(p.x) < width * 0.5) {
        let edge = step * 0.5 - abs(q.x) + abs(q.z) - r;
        o.x = min(o.x, max(edge, 0.02));
    }
    return o;
}

// Stacks of coins on a grid, place k D(16 + k) coins tall.
fn cn_wealth(p: vec3<f32>) -> vec2<f32> {
    let cols = max(D(1), 1.0);
    let rows = max(D(2), 1.0);
    var o = U2(p.y, 0.0);
    let half = vec2<f32>((cols - 1.0) * 0.5, (rows - 1.0) * 0.5);
    let tallest = D(5) * CN_H * 2.0 + 0.05;
    if (p.y > tallest) { return un(o, U2(p.y - tallest + 0.02, 0.0)); }
    let c = clamp(round(p.xz / CN_GAP + half), vec2<f32>(0.0), vec2<f32>(cols - 1.0, rows - 1.0));
    let n = floor(D(16 + i32(c.y * cols + c.x)));
    let centre = vec3<f32>((c.x - half.x) * CN_GAP, 0.0, (c.y - half.y) * CN_GAP);
    let q = p - centre;
    var h = U2(1e3, 0.0);
    if (n > 0.5) {
        let top = n * CN_H * 2.0;
        var st = sd_cyl(q - vec3<f32>(0.0, top * 0.5, 0.0), CN_R * 0.9, top * 0.5);
        let ring = abs(fract(q.y / (CN_H * 2.0)) - 0.5) * CN_H * 2.0;
        st = max(st, -(min(ring - 0.003, length(q.xz) - CN_R * 0.9 + 0.003)));
        h = U2(st, 2.0);
    }
    let inner = abs(p.xz / CN_GAP + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * CN_GAP;
    let grid = sd_box(p, vec3<f32>(half.x * CN_GAP + 0.13, tallest, half.y * CN_GAP + 0.13));
    if (grid < 0.0) { h.x = min(h.x, max(edge, 0.0) + 0.02); }
    return un(o, h);
}

fn map_coins(p: vec3<f32>) -> vec2<f32> {
    if (D(0) > 1.5) { return cn_wealth(p); }
    let cols = max(D(1), 1.0);
    let rows = max(D(2), 1.0);
    var o = U2(p.y, 0.0);
    let half = vec2<f32>((cols - 1.0) * 0.5, (rows - 1.0) * 0.5);
    // The table top under the coins.
    let top = sd_rbox(p - vec3<f32>(0.0, -0.02, 0.0), vec3<f32>(half.x * CN_GAP + 0.25, 0.02, half.y * CN_GAP + 0.25), 0.015);
    o = un(o, U2(top, 21.0));
    if (p.y < 0.12) {
        let c = clamp(round(p.xz / CN_GAP + half), vec2<f32>(0.0), vec2<f32>(cols - 1.0, rows - 1.0));
        let k = D(16 + i32(c.y * cols + c.x));
        if (k > -0.5) {
            let newest = k > 1.5;
            let heads = k > 0.5 && k < 2.5;
            let lift = select(0.0, 0.03, newest);
            let centre = vec3<f32>((c.x - half.x) * CN_GAP, CN_H + lift, (c.y - half.y) * CN_GAP);
            var h = cn_coin(p - centre, heads);
            if (newest) {
                h = un(h, U2(sd_torus(p - centre + vec3<f32>(0.0, CN_H + lift - 0.002, 0.0), CN_R + 0.03, 0.006), 18.0));
            }
            let inner = abs(p.xz / CN_GAP + half - c);
            let edge = (0.5 - max(inner.x, inner.y)) * CN_GAP;
            let grid = sd_box(p, vec3<f32>(half.x * CN_GAP + 0.13, 0.12, half.y * CN_GAP + 0.13));
            if (grid < 0.0) { h.x = min(h.x, max(edge, 0.0) + 0.02); }
            o = un(o, h);
        }
    } else {
        o = un(o, U2(p.y - 0.1, 0.0));
    }
    if (D(0) > 0.5) {
        let z0 = half.y * CN_GAP + 0.55;
        let width = cols * CN_GAP + 0.4;
        let line = sd_box(p - vec3<f32>(0.0, 0.003, z0), vec3<f32>(width * 0.5 + 0.06, 0.003, 0.006));
        o = un(o, U2(line, 13.0));
        o = un(o, cn_stacks(p, z0, width));
    }
    return o;
}

fn vol_coins(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_coins(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
