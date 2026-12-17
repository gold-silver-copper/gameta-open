// A gas of hard spheres in its vessel, every sphere where the model has it.
// D(0) the vessel: 0 a cell whose opposite faces are one (no walls), 1 a
// sealed glass box, 2 a glass cylinder closed by a piston. D(1..4) the inner
// walls' low corner, D(4..7) the high corner (for the piston, x is the
// piston's face), D(13) the far end of the piston's stroke. D(7) spheres,
// D(8) their radius, D(9) 1 to draw each sphere's velocity as an arrow.
// Thermometers j = 0, 1 at D(20 + 4j): 1 red or 2 blue liquid (0 none), the
// column's fill 0 to 1, the law's mark 0 to 1 (below 0 none), its x.
// A panel when D(40) > 0 bins: its low corner D(41), D(42), width D(43),
// height D(44), at z = D(45); bars D(48 + i), the law's curve D(80 + i), 0 to 1,
// coloured as the spheres are by speed. Spheres from D(120), 7 floats each:
// x, y, z, colour code (below 1 the speed's heat; 2 blue, 3 orange, 4 red;
// 10 more while it is lit by an event the model marks), and the arrow's x, y, z.

const GAS_AT: i32 = 120;
const GAS_STRIDE: i32 = 7;

fn gas_lo() -> vec3<f32> { return vec3<f32>(D(1), D(2), D(3)); }
fn gas_hi() -> vec3<f32> { return vec3<f32>(D(4), D(5), D(6)); }
// The vessel's far end along x: the piston's stroke, or the high wall.
fn gas_end() -> f32 { return select(D(4), D(13), D(0) > 1.5); }

fn gas_heat(t: f32) -> vec3<f32> {
    let cool = vec3<f32>(0.44, 0.73, 1.0);
    let white = vec3<f32>(0.95, 0.95, 0.9);
    let hot = vec3<f32>(1.0, 0.40, 0.36);
    let s = clamp(t, 0.0, 1.0);
    return lin(select(mix(white, hot, s * 2.0 - 1.0), mix(cool, white, s * 2.0), s < 0.5));
}

fn gas_ink(code: f32) -> vec3<f32> {
    let c = code - 10.0 * floor(code / 10.0);
    if (c < 1.0) { return gas_heat(c); }
    if (c < 2.5) { return lin(vec3<f32>(0.44, 0.73, 1.0)); }
    if (c < 3.5) { return lin(vec3<f32>(1.0, 0.62, 0.42)); }
    return lin(vec3<f32>(1.0, 0.40, 0.36));
}

// The edges of a box of half size b, as bars of half thickness e (after Quilez).
fn gas_frame(p: vec3<f32>, b: vec3<f32>, e: f32) -> f32 {
    let p1 = abs(p) - b;
    let q = abs(p1 + e) - e;
    return min(min(
        length(max(vec3<f32>(p1.x, q.y, q.z), vec3<f32>(0.0))) + min(max(p1.x, max(q.y, q.z)), 0.0),
        length(max(vec3<f32>(q.x, p1.y, q.z), vec3<f32>(0.0))) + min(max(q.x, max(p1.y, q.z)), 0.0)),
        length(max(vec3<f32>(q.x, q.y, p1.z), vec3<f32>(0.0))) + min(max(q.x, max(q.y, p1.z)), 0.0));
}

// A thermometer standing at x on the plinth: its card, the tube, the liquid, the bulb,
// a tick every tenth of its scale and a gold ring where the law says the liquid should be.
fn gas_thermometer(p: vec3<f32>, j: i32) -> vec2<f32> {
    let kind = D(20 + 4 * j);
    if (kind < 0.5) { return U2(1e3, 0.0); }
    let lo = gas_lo();
    let hi = gas_hi();
    let h = hi.y - lo.y;
    let base = vec3<f32>(D(23 + 4 * j), lo.y + 0.08, 0.0);
    let q = p - base;
    let bound = sd_box(q - vec3<f32>(0.0, h * 0.5, 0.0), vec3<f32>(0.2, h * 0.5 + 0.25, 0.2));
    if (bound > 0.1) { return U2(bound, 0.0); }
    var o = U2(sd_rbox(q - vec3<f32>(0.0, h * 0.5, -0.09), vec3<f32>(0.13, h * 0.5 + 0.12, 0.025), 0.02), 0.0);
    let top = h * clamp(D(21 + 4 * j), 0.0, 1.05);
    let liquid = select(4.0, 5.0, kind < 1.5);
    o = un(o, U2(sd_sphere(q, 0.075), liquid));
    o = un(o, U2(sd_capsule(q, vec3<f32>(0.0), vec3<f32>(0.0, top, 0.0), 0.032), liquid));
    o = un(o, U2(sd_capsule(q, vec3<f32>(0.0, top, 0.0), vec3<f32>(0.0, h, 0.0), 0.022), 6.0));
    let tick = round(q.y / (h * 0.1));
    if (tick >= 0.0 && tick <= 10.0) {
        let w = select(0.035, 0.055, tick == 0.0 || tick == 5.0 || tick == 10.0);
        o = un(o, U2(sd_box(q - vec3<f32>(0.06 + w, tick * h * 0.1, -0.06), vec3<f32>(w, 0.006, 0.01)), 6.0));
    }
    let law = D(22 + 4 * j);
    if (law >= 0.0) {
        o = un(o, U2(sd_torus(q - vec3<f32>(0.0, h * law, 0.0), 0.06, 0.014), 18.0));
    }
    return o;
}

fn map_gas(p: vec3<f32>) -> vec2<f32> {
    let lo = gas_lo();
    let hi = gas_hi();
    let kind = D(0);
    var o = U2(1e3, 0.0);
    if (kind > 0.5) {
        let end = gas_end();
        let c = vec3<f32>((lo.x + end) * 0.5, (lo.y + hi.y) * 0.5, (lo.z + hi.z) * 0.5);
        let half = vec3<f32>((end - lo.x) * 0.5, (hi.y - lo.y) * 0.5, (hi.z - lo.z) * 0.5);
        // The plinth, and the frame that holds the glass.
        let right = select(end + 0.3, D(23 + 4 * select(0, 1, D(24) > 0.5)) + 0.35, D(20) > 0.5);
        let pl_lo = vec3<f32>(lo.x - 0.3, lo.y - 0.2, lo.z - 0.35);
        var pl_hi = vec3<f32>(right, lo.y - 0.04, hi.z + 0.35);
        if (D(40) > 0.5) {
            // The panel's board, standing on the plinth.
            pl_hi.x = max(pl_hi.x, D(41) + D(43) + 0.2);
            let bc = vec3<f32>(D(41) + D(43) * 0.5, D(42) + D(44) * 0.5, D(45) - 0.04);
            o = U2(sd_rbox(p - bc, vec3<f32>(D(43) * 0.5 + 0.1, D(44) * 0.5 + 0.12, 0.025), 0.02), 0.0);
            o = un(o, U2(sd_box(p - vec3<f32>(bc.x, (lo.y + D(42)) * 0.5 - 0.06, bc.z), vec3<f32>(0.04, max((D(42) - lo.y) * 0.5, 0.0) + 0.06, 0.02)), 0.0));
        }
        o = un(o, U2(sd_rbox(p - (pl_lo + pl_hi) * 0.5, (pl_hi - pl_lo) * 0.5, 0.03), 0.0));
        o = un(o, U2(gas_frame(p - c, half + vec3<f32>(0.03), 0.018), 0.0));
        if (kind > 1.5) {
            // The piston: a plate filling the bore at the model's lid, its rod and knob.
            let x = hi.x;
            o = un(o, U2(sd_rbox(p - vec3<f32>(x + 0.07, c.y, c.z), vec3<f32>(0.07, half.y - 0.004, half.z - 0.004), 0.015), 11.0));
            let rod = sd_capsule(p, vec3<f32>(x + 0.1, c.y, c.z), vec3<f32>(end + 0.55, c.y, c.z), 0.05);
            o = un(o, U2(rod, 13.0));
            o = un(o, U2(sd_sphere(p - vec3<f32>(end + 0.62, c.y, c.z), 0.12), 11.0));
            // The cap the rod passes through.
            o = un(o, U2(max(sd_rbox(p - vec3<f32>(end + 0.03, c.y, c.z), vec3<f32>(0.03, half.y + 0.03, half.z + 0.03), 0.01),
                -sd_capsule(p, vec3<f32>(end - 1.0, c.y, c.z), vec3<f32>(end + 1.0, c.y, c.z), 0.065)), 0.0));
        }
    }
    o = un(o, gas_thermometer(p, 0));
    o = un(o, gas_thermometer(p, 1));
    return o;
}

fn paint_gas(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

// Where a ray meets the box from lo to hi: entry and exit (exit < entry: missed).
fn gas_slab(ro: vec3<f32>, rd: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> vec2<f32> {
    let inv = 1.0 / rd;
    let a = (lo - ro) * inv;
    let b = (hi - ro) * inv;
    let t0 = min(a, b);
    let t1 = max(a, b);
    return vec2<f32>(max(max(t0.x, t0.y), t0.z), min(min(t1.x, t1.y), t1.z));
}

// A pane of glass met at q on the box lo..hi: a faint sheen, brighter edges.
fn gas_pane(q: vec3<f32>, rd: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> vec4<f32> {
    let e = min(q - lo, hi - q);
    // Distance to the nearest edge of the face: the second smallest of the three.
    let s = vec3<f32>(min(e.x, e.y), min(e.y, e.z), min(e.x, e.z));
    let edge = max(max(s.x, s.y), s.z);
    let rim = exp(-edge * 40.0);
    let sheen = 0.03 + 0.05 * pow(1.0 - abs(rd.y), 4.0);
    return vec4<f32>(lin(vec3<f32>(0.6, 0.8, 1.0)) * (sheen + rim * 0.25), 0.07 + rim * 0.2);
}

fn gas_over(front: vec4<f32>, back: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(front.rgb + (1.0 - front.a) * back.rgb, front.a + (1.0 - front.a) * back.a);
}

// The panel standing beside the vessel: the speeds' bars, coloured as the spheres, and
// the law's curve over them.
fn gas_panel(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let bins = D(40);
    if (bins < 0.5 || abs(rd.z) < 1e-4) { return vec4<f32>(0.0); }
    let t = (D(45) - ro.z) / rd.z;
    if (t <= 0.0 || t > tmax) { return vec4<f32>(0.0); }
    let w = ro + rd * t;
    let h = (w.xy - vec2<f32>(D(41), D(42))) / vec2<f32>(D(43), D(44));
    if (h.x < -0.02 || h.x > 1.02 || h.y < -0.02 || h.y > 1.05) { return vec4<f32>(0.0); }
    var c = vec3<f32>(0.012, 0.016, 0.03);
    let fi = clamp(h.x * bins, 0.0, bins - 0.001);
    let i = i32(fi);
    let bar = D(48 + i);
    if (h.x >= 0.0 && h.x <= 1.0 && h.y >= 0.0 && h.y < bar && fract(fi) > 0.1 && fract(fi) < 0.9) {
        c += gas_heat((f32(i) + 0.5) / bins) * 0.55;
    }
    // The law's curve, joined between bin centres.
    let x = clamp(fi - 0.5, 0.0, bins - 1.001);
    let j = i32(x);
    let law = mix(D(80 + j), D(80 + j + 1), fract(x));
    let dy = (h.y - law) * D(44);
    c += lin(vec3<f32>(0.91, 0.90, 0.85)) * 1.6 * exp(-dy * dy / 0.00012);
    let axis = min(abs(h.x) * D(43), abs(h.y) * D(44));
    c += vec3<f32>(0.35) * (1.0 - smoothstep(0.004, 0.012, axis));
    return vec4<f32>(c, 0.9);
}

fn vol_gas(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let lo = gas_lo();
    let hi = gas_hi();
    let n = i32(D(7));
    let r = D(8);
    // The nearest sphere the ray meets before anything solid.
    var tb = tmax;
    var hit = -1;
    let reach = gas_slab(ro, rd, lo - vec3<f32>(0.3), vec3<f32>(gas_end(), hi.y, hi.z) + vec3<f32>(0.3));
    var glow = vec3<f32>(0.0);
    if (reach.y >= max(reach.x, 0.0)) {
        for (var i = 0; i < n; i++) {
            let b = GAS_AT + i * GAS_STRIDE;
            let c = vec3<f32>(D(b), D(b + 1), D(b + 2));
            let s = ball(ro, rd, c, r);
            if (s.y >= s.x && s.x > 0.0 && s.x < tb) { tb = s.x; hit = i; }
        }
        // Each sphere's velocity as a thin arrow, as long as its travel in the time given.
        if (D(9) > 0.5) {
            for (var i = 0; i < n; i++) {
                let b = GAS_AT + i * GAS_STRIDE;
                let a = vec3<f32>(D(b), D(b + 1), D(b + 2));
                let v = vec3<f32>(D(b + 4), D(b + 5), D(b + 6));
                // The closest points of the ray and the shaft.
                let w0 = ro - a;
                let bb = dot(rd, v);
                let cc = dot(v, v);
                let dd = dot(rd, w0);
                let ee = dot(v, w0);
                let den = max(cc - bb * bb, 1e-6);
                let sv = clamp((ee - bb * dd) / den, 0.0, 1.0);
                let tr = max(dot(a + v * sv - ro, rd), 0.0);
                let d = length(ro + rd * tr - (a + v * sv));
                if (tr < tb && sv > 0.0) {
                    let head = smoothstep(0.7, 1.0, sv);
                    let width = 0.008 + 0.018 * head * (1.0 - sv) * 3.0;
                    glow += lin(vec3<f32>(0.91, 0.90, 0.85)) * 0.9 * exp(-d * d / (width * width));
                }
            }
        }
    }
    var out = vec4<f32>(glow, 0.0);
    if (hit >= 0) {
        let b = GAS_AT + hit * GAS_STRIDE;
        let c = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let code = D(b + 3);
        let p = ro + rd * tb;
        let nrm = normalize(p - c);
        let col = gas_ink(code);
        let lit = select(0.0, 1.0, code >= 10.0);
        let gold = lin(vec3<f32>(1.0, 0.85, 0.3));
        let m = Mat(mix(col * 0.85, gold, lit * 0.7), 0.0, 0.3, mix(col * 0.12, gold * 2.2, lit), 0.0);
        out = vec4<f32>(glow + shade(p, rd, nrm, m), 1.0);
    }
    // The glass: the panes behind the spheres, then the panes in front.
    if (D(0) > 0.5) {
        let g_lo = lo - vec3<f32>(0.03);
        let g_hi = vec3<f32>(gas_end(), hi.y, hi.z) + vec3<f32>(0.03);
        let g = gas_slab(ro, rd, g_lo, g_hi);
        if (g.y >= g.x && g.y > 0.0) {
            if (g.y < min(tb, tmax) && hit < 0) {
                out = gas_over(out, gas_pane(ro + rd * g.y, rd, g_lo, g_hi));
            }
            if (g.x > 0.0 && g.x < min(tb, tmax)) {
                out = gas_over(gas_pane(ro + rd * g.x, rd, g_lo, g_hi), out);
            }
        }
    } else {
        // A cell with no walls: its edges drawn faint, as lines of light.
        let g = gas_slab(ro, rd, lo, hi);
        for (var f = 0; f < 2; f++) {
            let t = select(g.x, g.y, f == 1);
            if (g.y >= g.x && t > 0.0 && t < min(tb, tmax)) {
                let q = ro + rd * t;
                let e = min(q - lo, hi - q);
                let s = vec3<f32>(min(e.x, e.y), min(e.y, e.z), min(e.x, e.z));
                let edge = max(max(s.x, s.y), s.z);
                out = vec4<f32>(out.rgb + lin(vec3<f32>(0.44, 0.73, 1.0)) * 0.5 * exp(-edge * 120.0), out.a);
            }
        }
    }
    return gas_over(gas_panel(ro, rd, min(tb, tmax)), out);
}
