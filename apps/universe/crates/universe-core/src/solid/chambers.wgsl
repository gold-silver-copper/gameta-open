// A flat glass cell in two halves, x from -D(1) to D(1), y from -D(2) to D(2), z from
// -D(3) to D(3); the wall between them at x = 0 standing in its slot (D(4) = 0) or lifted
// out above the cell (D(4) = 1); D(0) molecules of radius D(5), molecule i at
// (D(16 + 3 i), D(17 + 3 i), D(18 + 3 i)), blue in the left half, orange in the right.

const CHAMBERS_AT: i32 = 16;

fn map_chambers(p: vec3<f32>) -> vec2<f32> {
    let w = D(1);
    let h = D(2);
    let d = D(3);
    // The frame round the glass: its twelve edges.
    let e = 0.012;
    let pa = abs(p) - vec3<f32>(w, h, d) - vec3<f32>(e);
    let qa = abs(pa + vec3<f32>(e)) - vec3<f32>(e);
    let f1 = length(max(vec3<f32>(pa.x, qa.y, qa.z), vec3<f32>(0.0))) + min(max(pa.x, max(qa.y, qa.z)), 0.0);
    let f2 = length(max(vec3<f32>(qa.x, pa.y, qa.z), vec3<f32>(0.0))) + min(max(qa.x, max(pa.y, qa.z)), 0.0);
    let f3 = length(max(vec3<f32>(qa.x, qa.y, pa.z), vec3<f32>(0.0))) + min(max(qa.x, max(qa.y, pa.z)), 0.0);
    var o = U2(min(min(f1, f2), f3), 13.0);
    // The slots for the wall, top and bottom.
    o = un(o, U2(sd_box(vec3<f32>(p.x, abs(p.y) - h - 0.02, p.z), vec3<f32>(0.03, 0.02, d + 0.02)), 0.0));
    // The wall, in its slot or lifted out above.
    let lift = D(4) * (2.0 * h + 0.12);
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, lift, 0.0), vec3<f32>(0.012, h, d)), 13.0));
    // A stand and the floor.
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -h - 0.25, 0.0), vec3<f32>(w * 0.6, 0.2, d * 0.8)), 0.0));
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -h - 0.47, 0.0), vec3<f32>(w + 1.2, 0.02, 1.2)), 0.0));
    return o;
}

fn paint_chambers(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_chambers(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let b = vec3<f32>(D(1), D(2), D(3));
    // The cell's span along the ray.
    let inv = 1.0 / rd;
    let ta = (-b - ro) * inv;
    let tb = (b - ro) * inv;
    let t0 = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), max(min(ta.z, tb.z), 0.0));
    let t1 = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), min(max(ta.z, tb.z), tmax));
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let n = i32(D(0));
    let r = D(5);
    var tg = t1;
    var hit = -1;
    for (var i = 0; i < n; i++) {
        let k = CHAMBERS_AT + 3 * i;
        let g = ball(ro, rd, vec3<f32>(D(k), D(k + 1), D(k + 2)), r);
        if (g.y >= g.x && g.x > t0 && g.x < tg) { tg = g.x; hit = i; }
    }
    // The glass: a faint pane where the ray enters, the halves faintly washed.
    let enter = ro + rd * t0;
    let tint = select(lin(INK_COOL), lin(INK_WARM), enter.x > 0.0);
    let glass = vec3<f32>(0.45, 0.55, 0.7) * 0.05 + tint * 0.03;
    if (hit >= 0) {
        let k = CHAMBERS_AT + 3 * hit;
        let c = vec3<f32>(D(k), D(k + 1), D(k + 2));
        let p = ro + rd * tg;
        let col = select(lin(INK_COOL), lin(INK_WARM), c.x > 0.0);
        let m = Mat(col * 0.85, 0.0, 0.3, col * 0.15, 0.0);
        return vec4<f32>(shade(p, rd, normalize(p - c), m) + glass, 1.0);
    }
    return vec4<f32>(glass, 0.1);
}
