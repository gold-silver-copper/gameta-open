// A cell's membrane, outside above and inside below: the lipid bilayer, a K⁺
// channel and an Na⁺ channel through it, and the Na⁺/K⁺ pump while it runs
// (D(6)); K⁺ and Na⁺ on each side as dense as the model's counts (D(0) K⁺ in,
// D(1) K⁺ out, D(2) Na⁺ in, D(3) Na⁺ out, each over 160 mM); the charge on the
// membrane's faces, D(5) marks on each, negative inside when D(4) < 0; the
// channels open as D(7) (Na⁺) and D(8) (K⁺) say, 0 to 1; each only where D(9)
// (Na⁺) or D(10) (K⁺) is 1. The
// places each side has for ions hold K⁺ or Na⁺ with a chance of 0.3 times the
// concentration over 160 mM. Where D(12) is 1, the Na⁺ channel's
// inactivation gate hangs under it on its chain: a ball that swings up into
// the pore as D(11) (the share of the channel's h gates shut, 1 − h) rises.

const MEM_HALF: vec3<f32> = vec3<f32>(2.6, 0.3, 1.5);
const HEAD_GAP: f32 = 0.14;
const ION_GAP: f32 = 0.2;
const MARK_GAP: f32 = 0.32;
const K_AT: vec2<f32> = vec2<f32>(-1.1, 0.2);
const NA_AT: vec2<f32> = vec2<f32>(1.1, -0.2);
const PUMP_AT: vec2<f32> = vec2<f32>(0.0, 0.55);

// A channel: four subunits round a pore, standing through the membrane; `open` 0 to 1
// widens the pore and parts the subunits.
fn channel(q: vec3<f32>, open: f32) -> f32 {
    // Far from it: no nearer than its bounding cylinder.
    let bound = sd_cyl(q, 0.3, 0.5);
    if (bound > 0.1) { return bound; }
    var d = 1e3;
    for (var i = 0; i < 4; i++) {
        let a = f32(i) * 1.5708 + 0.785;
        let c = vec3<f32>(cos(a), 0.0, sin(a)) * (0.09 + 0.08 * open);
        d = smin(d, sd_capsule(q, c - vec3<f32>(0.0, 0.36, 0.0), c + vec3<f32>(0.0, 0.36, 0.0), 0.1), 0.04);
    }
    // the pore
    return max(d, -sd_cyl(q, 0.01 + 0.08 * open, 0.6));
}

// The pump: a body in the membrane and a large part hanging inside.
fn pump(q: vec3<f32>) -> f32 {
    let bound = sd_box(q - vec3<f32>(0.0, -0.3, 0.0), vec3<f32>(0.5, 0.85, 0.45));
    if (bound > 0.1) { return bound; }
    var d = sd_rbox(q, vec3<f32>(0.26, 0.36, 0.2), 0.08);
    d = smin(d, sd_sphere(q - vec3<f32>(0.05, -0.55, 0.0), 0.3), 0.12);
    d = smin(d, sd_sphere(q - vec3<f32>(-0.2, -0.48, 0.12), 0.2), 0.1);
    return d;
}

fn map_membrane(p: vec3<f32>) -> vec2<f32> {
    // The bilayer: heads on both faces, tails between, holes where the proteins stand.
    let slab = sd_rbox(p, MEM_HALF, 0.06);
    var holes = 1e3;
    if (D(10) > 0.5) { holes = length(p.xz - K_AT) - 0.27; }
    if (D(9) > 0.5) { holes = min(holes, length(p.xz - NA_AT) - 0.27); }
    if (D(6) > 0.5) {
        holes = min(holes, sd_box(vec3<f32>(p.x - PUMP_AT.x, 0.0, p.z - PUMP_AT.y), vec3<f32>(0.36, 1.0, 0.3)));
    }
    var o = U2(1e3, 0.0);
    if (slab < 0.2) {
        let cell = round(p.xz / HEAD_GAP);
        let side = select(-1.0, 1.0, p.y > 0.0);
        let head = sd_sphere(vec3<f32>(p.x - cell.x * HEAD_GAP, p.y - side * 0.24, p.z - cell.y * HEAD_GAP), 0.068);
        let tails = sd_box(p, MEM_HALF - vec3<f32>(0.02, 0.08, 0.02));
        let heads = max(head, slab);
        o = un(U2(max(heads, -holes), 6.0), U2(max(tails, -holes), 7.0));
    } else {
        o = U2(slab - 0.1, 6.0);
    }
    if (D(10) > 0.5) {
        o = un(o, U2(channel(p - vec3<f32>(K_AT.x, 0.0, K_AT.y), D(8)), 17.0));
    }
    if (D(9) > 0.5) {
        o = un(o, U2(channel(p - vec3<f32>(NA_AT.x, 0.0, NA_AT.y), D(7)), 17.0));
    }
    if (D(6) > 0.5) {
        o = un(o, U2(pump(p - vec3<f32>(PUMP_AT.x, 0.0, PUMP_AT.y)), 12.0));
    }
    if (D(12) > 0.5) {
        // The inactivation gate: hung from a subunit's foot, up into the pore as it shuts.
        let q = p - vec3<f32>(NA_AT.x, 0.0, NA_AT.y);
        let shut = clamp(D(11), 0.0, 1.0);
        let foot = vec3<f32>(0.17, -0.42, 0.0);
        let ball = mix(vec3<f32>(0.32, -0.82, 0.12), vec3<f32>(0.0, -0.4, 0.0), shut);
        let mid = mix(foot, ball, 0.5) + vec3<f32>(0.08, -0.12, 0.04) * (1.0 - shut);
        let chain = min(sd_capsule(q, foot, mid, 0.022), sd_capsule(q, mid, ball, 0.022));
        o = un(o, U2(min(chain, sd_sphere(q - ball, 0.075)), 2.0));
    }
    // The charge held on the faces: marks on a lattice, as many as the model's.
    let mc = round(p.xz / MARK_GAP);
    if (abs(mc.x) <= 7.0 && abs(mc.y) <= 4.0 && abs(abs(p.y) - 0.36) < 0.2) {
        let lot = hash(vec3<f32>(mc, 5.0));
        if (lot * 135.0 < D(5)) {
            let inside_neg = D(4) < 0.0;
            for (var s = 0; s < 2; s++) {
                let up = s == 0;
                let y = select(-0.36, 0.36, up);
                let neg = up != inside_neg;
                let m = sd_sphere(vec3<f32>(p.x - mc.x * MARK_GAP, p.y - y, p.z - mc.y * MARK_GAP), 0.03);
                o = un(o, U2(m, select(16.0, 15.0, neg)));
            }
        }
    }
    // The ions about: each place of a lattice on either side holds K⁺, Na⁺ or nothing,
    // by its fixed lot against the shares the counts give.
    let side = select(-1.0, 1.0, p.y > 0.0);
    let lo = vec3<f32>(-2.6, 0.5, -1.4);
    let hi = vec3<f32>(2.6, 1.5, 1.4);
    let q = vec3<f32>(p.x, abs(p.y), p.z);
    let outside = sd_box(q - (lo + hi) * 0.5, (hi - lo) * 0.5);
    if (outside > 0.05) { return un(o, U2(outside, 0.0)); }
    let cell = floor((q - lo) / ION_GAP);
    let mid = lo + (cell + 0.5) * ION_GAP;
    let key = vec3<f32>(cell.xy, cell.z + side * 50.0);
    let centre = mid + (hash3(key) - 0.5) * ION_GAP * 0.3;
    let to_edge = ION_GAP * 0.5 - max(max(abs(q.x - mid.x), abs(q.y - mid.y)), abs(q.z - mid.z));
    var m = U2(max(to_edge, 0.0) + 0.02, 0.0);
    // Where the inactivation gate is shown, the ions inside under the Na⁺ channel are cut
    // away, to see it.
    let well = D(12) > 0.5 && side < 0.0 && length(mid.xz - NA_AT) < 1.3;
    let in_box = all(cell >= vec3<f32>(0.0)) && all(lo + (cell + 1.0) * ION_GAP <= hi + 1e-3) && !well;
    if (in_box) {
        let lot = hash(key + vec3<f32>(3.0, 1.0, 7.0));
        let k = select(D(0), D(1), side > 0.0);
        let na = select(D(2), D(3), side > 0.0);
        if (lot < k * 0.3) {
            m = un(m, U2(sd_sphere(q - centre, 0.05), 9.0));
        } else if (lot > 1.0 - na * 0.3) {
            m = un(m, U2(sd_sphere(q - centre, 0.037), 10.0));
        }
    }
    return un(o, m);
}

fn vol_membrane(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The channels glow in their ion's colour as much as they stand open, most in the pore.
fn paint_membrane(p: vec3<f32>) -> vec3<f32> {
    let k = length(p.xz - K_AT);
    let na = length(p.xz - NA_AT);
    let inner = 1.0 - smoothstep(0.05, 0.3, min(k, na));
    let open = select(D(7), D(8), k < na);
    let col = select(lin(vec3<f32>(1.0, 0.62, 0.42)), lin(vec3<f32>(0.45, 0.87, 0.56)), k < na);
    return col * open * (0.35 + 1.6 * inner);
}
