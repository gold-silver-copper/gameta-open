// A block in a glass tank of liquid, to one scale: the tank (its near wall left out),
// the liquid up to the surface at y = 0, as deep a blue as it is dense; the block
// (a cube) where the model has it, coloured by its density; from its middle its weight
// (red, down) and the liquid's push (blue, up, from the middle of what is under), each
// as long as the model's force.
// D(1), D(2) the tank's half width and half depth, D(3) its floor, D(4) the block's
// bottom (y), D(5) half its side, D(6) its density's shade 0..1, D(7) the liquid's
// strength 0..1, D(8), D(9) the weight's and the push's lengths.
// D(0) 2: no block; a tank draining instead, standing on legs to the ground at D(12),
// its water up to D(10), a hole of radius D(13) low in its right wall at the floor, the
// jet leaving it at D(11) (scene units a second) and falling at D(14) (scene units a
// second squared) to the ground, where it lands at x = D(15); the tank's top at D(16).

fn tank_surface() -> f32 { return select(0.0, D(10), D(0) > 1.5); }

// The jet: the path of a thing thrown level from the hole, x = v t, y = −½ g t²; its
// distance in the plane z = 0, thick as the hole.
fn tank_jet(p: vec3<f32>) -> f32 {
    let v = D(11);
    if (v < 1e-3) { return 1e3; }
    let x0 = D(1) + 0.02;
    let y0 = D(3) + D(13);
    let g = D(14);
    let x = p.x - x0;
    let land = D(15) - x0;
    let xc = clamp(x, 0.0, land);
    let k = g / (2.0 * v * v);
    let y = y0 - k * xc * xc;
    let slope = 2.0 * k * xc;
    let dy = (p.y - y) / sqrt(1.0 + slope * slope);
    let dx = x - xc;
    return length(vec3<f32>(dx, dy, p.z)) - D(13) * 0.8;
}

fn tank_block(p: vec3<f32>) -> f32 {
    let h = D(5);
    return sd_rbox(p - vec3<f32>(0.0, D(4) + h, 0.0), vec3<f32>(h), 0.01);
}

fn map_tank(p: vec3<f32>) -> vec2<f32> {
    let hw = D(1);
    let hd = D(2);
    let floor = D(3);
    let top = select(0.55, D(16), D(0) > 1.5);
    let mid = (floor + top) * 0.5;
    let half = (top - floor) * 0.5;
    // The tank: its back wall and floor, and its edges as thin rails (the glass of the
    // other sides is left clear).
    var o = U2(sd_box(p - vec3<f32>(0.0, mid, -hd - 0.01), vec3<f32>(hw + 0.02, half, 0.01)), 13.0);
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, floor - 0.01, 0.0), vec3<f32>(hw + 0.02, 0.01, hd + 0.02)), 13.0));
    let q = abs(p - vec3<f32>(0.0, mid, 0.0)) - vec3<f32>(hw + 0.01, half, hd + 0.01);
    let rail_y = length(vec2<f32>(q.x, q.z));
    let rail_x = length(vec2<f32>(q.y, q.z));
    let rail_z = length(vec2<f32>(q.x, q.y));
    let rails = min(min(max(rail_y, q.y), max(rail_x, q.x)), max(rail_z, q.z)) - 0.012;
    o = un(o, U2(rails, 13.0));
    // A plinth under it.
    if (D(0) > 1.5) {
        // Legs to the ground, the ground, and the jet.
        let leg = vec3<f32>(abs(p.x) - hw + 0.05, p.y, abs(p.z) - hd + 0.05);
        o = un(o, U2(sd_box(leg - vec3<f32>(0.0, (floor + D(12)) * 0.5, 0.0), vec3<f32>(0.03, (floor - D(12)) * 0.5, 0.03)), 0.0));
        o = un(o, U2(sd_box(p - vec3<f32>(0.6, D(12) - 0.03, 0.0), vec3<f32>(hw + 2.2, 0.03, hd + 0.5)), 0.0));
        o = un(o, U2(tank_jet(p), 19.0));
        return o;
    }
    o = un(o, U2(sd_rbox(p - vec3<f32>(0.0, floor - 0.12, 0.0), vec3<f32>(hw + 0.25, 0.1, hd + 0.25), 0.02), 0.0));
    o = un(o, U2(tank_block(p), 14.0));
    // The two forces from the block's middle, each an arrow as long as the model's force.
    let h = D(5);
    let c = vec3<f32>(0.0, D(4) + h, h + 0.04);
    let w = D(8);
    let b = D(9);
    let sub = vec3<f32>(0.18, max(D(4), min(D(4) + 2.0 * h, 0.0) * 0.5 + D(4) * 0.5), h + 0.04);
    if (w > 0.02) {
        let tip = c - vec3<f32>(0.0, w, 0.0);
        o = un(o, U2(sd_capsule(p, c, tip + vec3<f32>(0.0, 0.08, 0.0), 0.022), 20.0));
        o = un(o, U2(sd_capsule(p, tip, tip + vec3<f32>(0.0, 0.1, 0.0), 0.05) * 0.8, 20.0));
    }
    if (b > 0.02) {
        let base = sub;
        let tip = base + vec3<f32>(0.0, b, 0.0);
        o = un(o, U2(sd_capsule(p, base, tip - vec3<f32>(0.0, 0.08, 0.0), 0.022), 19.0));
        o = un(o, U2(sd_capsule(p, tip - vec3<f32>(0.0, 0.1, 0.0), tip, 0.05) * 0.8, 19.0));
    }
    return o;
}

// The block's wood, lighter as it is less dense.
fn paint_tank(p: vec3<f32>) -> vec3<f32> {
    let s = clamp(D(6), 0.0, 1.0);
    let grain = 0.85 + 0.15 * sin((p.x + p.y * 0.3) * 60.0);
    return mix(lin(INK_GOLD), lin(INK_WARM) * 0.6, s) * 0.32 * grain;
}

// The liquid: tinting what is seen through it, and its surface's sheen.
fn vol_tank(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let lo = vec3<f32>(-D(1), D(3), -D(2));
    let hi = vec3<f32>(D(1), tank_surface(), D(2));
    let inv = 1.0 / rd;
    let t0 = (lo - ro) * inv;
    let t1 = (hi - ro) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let tf = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    let a = max(tn, 0.0);
    let b = min(tf, tmax);
    if (b <= a) { return vec4<f32>(0.0); }
    let len = b - a;
    let k = 0.35 + 0.9 * D(7);
    let alpha = 1.0 - exp(-len * k * 0.45);
    var c = lin(INK_COOL) * 0.16 * alpha;
    // The surface, where the ray enters through it from above.
    if (abs(tn - t0.y) < 1e-4 || abs(tn - t1.y) < 1e-4) {
        c += lin(INK_COOL) * 0.06;
    }
    return vec4<f32>(c, alpha * 0.55);
}
