// A box of gas as the model holds it: D(0) molecules, each at D(64 + 5i..): x, y,
// z (the box's middle at the origin), its ink (0..1 a heat from cold to hot by its
// speed; 2 blue, 3 orange, 4 gold), and a flash (0..1, an event just now). The
// box's half sizes D(1), D(2), D(3); a molecule's radius D(8). A membrane across x
// at D(4) (when D(5) > 0.5); a pinhole of radius D(6) in the middle of the +x wall
// (when D(6) > 0). A panel beside the box (when D(7) > 0): D(7) bars at D(3000 + k),
// each 0..1, with a mark at D(9) (0..1 across), the bars past the mark lit. D(10)
// molecules flying free outside the box (out of the pinhole), each at D(3300 + 7j..):
// x, y, z, ink, and its velocity a picosecond, a faint trail behind it.

const CB_BALLS: i32 = 64;
const CB_BARS: i32 = 3000;
// The molecules are written cell by cell of a D(13)-a-side grid over the box: cell k's
// first slot at D(3100 + 2k), its count at D(3101 + 2k).
const CB_CELLS: i32 = 3100;
const CB_JETS: i32 = 3300;

fn cb_half() -> vec3<f32> { return vec3<f32>(D(1), D(2), D(3)); }

// The panel: a plate standing beside the box, on its left.
fn cb_panel_at() -> vec3<f32> { return vec3<f32>(-D(1) - 2.0, 0.05, -0.2); }
const CB_PANEL: vec3<f32> = vec3<f32>(1.7, 0.95, 0.03);

fn map_chembox(p: vec3<f32>) -> vec2<f32> {
    let h = cb_half();
    var o = U2(p.y + h.y + 0.02, 0.0);
    // The box's frame: bars along its twelve edges.
    let pp = abs(p) - h;
    let e = 0.02;
    let qq = abs(pp + e) - e;
    let frame = min(min(
        length(max(vec3<f32>(pp.x, qq.y, qq.z), vec3<f32>(0.0))) + min(max(pp.x, max(qq.y, qq.z)), 0.0),
        length(max(vec3<f32>(qq.x, pp.y, qq.z), vec3<f32>(0.0))) + min(max(qq.x, max(pp.y, qq.z)), 0.0)),
        length(max(vec3<f32>(qq.x, qq.y, pp.z), vec3<f32>(0.0))) + min(max(qq.x, max(qq.y, pp.z)), 0.0));
    o = un(o, U2(frame, 11.0));
    // The floor plate under the box.
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, -h.y - 0.05, 0.0), vec3<f32>(h.x + 0.25, 0.03, h.z + 0.25), 0.02), 0.0));
    if (D(5) > 0.5) {
        // The membrane: a thin sheet across x with a lattice of pores.
        let m = abs(p.x - D(4)) - 0.012;
        let sheet = max(m, max(abs(p.y) - h.y, abs(p.z) - h.z));
        let cell = fract(vec2<f32>(p.y, p.z) * 6.0) - 0.5;
        let pore = length(cell) - 0.16;
        o = un(o, U2(max(sheet, -pore), 6.0));
    }
    if (D(6) > 0.0) {
        // A plate in the +x wall round the pinhole, the hole in it rimmed in gold.
        let w = abs(p.x - h.x) - 0.01;
        let plate = max(max(w, length(p.yz) - D(6) * 1.8), max(abs(p.y) - h.y, abs(p.z) - h.z));
        let hole = length(p.yz) - D(6);
        o = un(o, U2(max(plate, -hole), 11.0));
        let rim = length(vec2<f32>(length(p.yz) - D(6), p.x - h.x)) - 0.02;
        o = un(o, U2(rim, 18.0));
    }
    if (D(7) > 0.5) {
        o = un(o, U2(sd_box(p - cb_panel_at(), CB_PANEL), 14.0));
    }
    return o;
}

fn cb_ink(c: f32) -> vec3<f32> {
    if (c < 1.5) {
        let t = clamp(c, 0.0, 1.0);
        let cool = lin(vec3<f32>(0.44, 0.73, 1.0));
        let white = lin(vec3<f32>(0.95, 0.95, 0.9));
        let hot = lin(vec3<f32>(1.0, 0.40, 0.36));
        return select(mix(white, hot, t * 2.0 - 1.0), mix(cool, white, t * 2.0), t < 0.5);
    }
    if (c < 2.5) { return lin(vec3<f32>(0.44, 0.73, 1.0)); }
    if (c < 3.5) { return lin(vec3<f32>(1.0, 0.62, 0.42)); }
    return lin(vec3<f32>(1.0, 0.78, 0.35));
}

// The molecules: every one the model holds, found along the ray, lit by the key light;
// a flash round each one that has just had its event.
fn vol_chembox(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let h = cb_half();
    let r = D(8);
    var best = tmax;
    var hit_c = vec3<f32>(0.0);
    var hit_ink = 0.0;
    var hit_flash = 0.0;
    var found = false;
    var glow = vec3<f32>(0.0);
    // Out of the pinhole: the molecules in free flight, each with a trail along its way.
    let jets = i32(D(10));
    for (var j = 0; j < 64; j++) {
        if (j >= jets) { break; }
        let b = CB_JETS + 7 * j;
        let c = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let v = vec3<f32>(D(b + 4), D(b + 5), D(b + 6));
        let ink = cb_ink(D(b + 3));
        for (var s = 1; s < 5; s++) {
            let q = c - v * (0.25 * f32(s));
            let oq = ro - q;
            let a = -dot(oq, rd);
            if (a > 0.0 && a < tmax) {
                let dq = dot(oq, oq) - a * a;
                glow += ink * 0.7 * (1.0 - f32(s) / 5.0) * exp(-dq / (r * r * 2.0));
            }
        }
        let oc = ro - c;
        let along = -dot(oc, rd);
        let d2 = dot(oc, oc) - along * along;
        if (d2 > r * r) { continue; }
        let t = along - sqrt(r * r - d2);
        if (t > 0.0 && t < best) {
            best = t;
            hit_c = c;
            hit_ink = D(b + 3);
            hit_flash = 0.0;
            found = true;
        }
    }
    let box_hit = ball(ro, rd, vec3<f32>(0.0), length(h) + r);
    if (box_hit.y < box_hit.x || box_hit.y < 0.0) {
        if (!found) { return vec4<f32>(glow, 0.0); }
    }
    let g = i32(D(13));
    let side = 2.0 * h / f32(g);
    for (var k = 0; k < 64; k++) {
        if (k >= g * g * g) { break; }
        let count = i32(D(CB_CELLS + 2 * k + 1));
        if (count == 0) { continue; }
        let cc = vec3<f32>(f32(k % g), f32((k / g) % g), f32(k / (g * g)));
        let centre = -h + (cc + 0.5) * side;
        // Skip a cell the ray passes wide of (its ball, with room for a flash's glow).
        let reach = length(side) * 0.5 + r * 3.0;
        let hit = ball(ro, rd, centre, reach);
        if (hit.y < hit.x || hit.y < 0.0 || hit.x > best) { continue; }
        let first = i32(D(CB_CELLS + 2 * k));
        for (var j = 0; j < 600; j++) {
            if (j >= count) { break; }
            let i = first + j;
            let b = CB_BALLS + 5 * i;
            let c = vec3<f32>(D(b), D(b + 1), D(b + 2));
            let oc = ro - c;
            let along = -dot(oc, rd);
            let d2 = dot(oc, oc) - along * along;
            let flash = D(b + 4);
            if (flash > 0.0 && along > 0.0 && along < tmax) {
                glow += lin(vec3<f32>(1.0, 0.78, 0.35)) * flash * 0.6 * exp(-d2 / (r * r * 9.0));
            }
            if (d2 > r * r) { continue; }
            let t = along - sqrt(r * r - d2);
            if (t > 0.0 && t < best) {
                best = t;
                hit_c = c;
                hit_ink = D(b + 3);
                hit_flash = flash;
                found = true;
            }
        }
    }
    if (!found) { return vec4<f32>(glow, 0.0); }
    let p = ro + rd * best;
    let nrm = normalize(p - hit_c);
    let albedo = cb_ink(hit_ink);
    let dif = max(dot(nrm, KEY), 0.0);
    let fill = 0.35 + 0.25 * nrm.y;
    let spec = pow(max(dot(reflect(rd, nrm), KEY), 0.0), 40.0) * 0.6;
    let rim = pow(1.0 - max(dot(nrm, -rd), 0.0), 3.0) * 0.25;
    let col = albedo * (dif * 1.1 + fill * 0.35) + vec3<f32>(spec) + albedo * rim + albedo * hit_flash * 1.5;
    return vec4<f32>(col + glow, 1.0);
}

// The panel's face: bars of the model's histogram, those past the mark lit.
fn paint_chembox(p: vec3<f32>) -> vec3<f32> {
    let q = (p - cb_panel_at()).xy / CB_PANEL.xy;
    let u = q.x * 0.5 + 0.5;
    let v = q.y * 0.5 + 0.5;
    if (u < 0.05 || u > 0.95 || v < 0.08 || v > 0.92) { return vec3<f32>(0.01, 0.012, 0.02); }
    let n = D(7);
    let x = (u - 0.05) / 0.9;
    let k = floor(x * n);
    let height = D(CB_BARS + i32(k));
    let inbar = abs(fract(x * n) - 0.5) < 0.4;
    let mark = D(9);
    var col = vec3<f32>(0.012, 0.016, 0.03);
    if (inbar && (v - 0.08) / 0.84 < height) {
        col = select(lin(vec3<f32>(0.44, 0.73, 1.0)) * 0.35, lin(vec3<f32>(1.0, 0.78, 0.35)) * 1.2, x > mark);
    }
    if (abs(x - mark) < 0.004) { col = lin(vec3<f32>(1.0, 0.40, 0.36)) * 1.5; }
    return col;
}
