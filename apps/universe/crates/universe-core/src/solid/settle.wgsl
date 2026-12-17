// Grains settling in water, seen in a glass column: the water from the floor y = 0 up to
// D(5), radius D(4); D(0) grains of radius D(1), grain i at (D(16 + 3 i), D(17 + 3 i),
// D(18 + 3 i)) (its height the model's, its place across its own); a rule beside the
// column with a mark every D(2) up, and a gold ring at D(3), the height over which the
// law says the grains thin by e.

const SETTLE_AT: i32 = 16;

fn map_settle(p: vec3<f32>) -> vec2<f32> {
    let r = D(4);
    let top = D(5);
    // The column's base and its rim at the top (the glass itself is drawn with the light).
    var o = U2(sd_cyl(p - vec3<f32>(0.0, -0.06, 0.0), r + 0.1, 0.06), 0.0);
    o = un(o, U2(sd_torus(p - vec3<f32>(0.0, top + 0.02, 0.0), r + 0.01, 0.012), 13.0));
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -0.14, 0.0), vec3<f32>(2.4, 0.02, 1.6)), 0.0));
    // The rule: a rod beside the column, a mark every step given, the law's height in gold.
    let x = r + 0.16;
    o = un(o, U2(sd_capsule(p, vec3<f32>(x, 0.0, 0.0), vec3<f32>(x, top, 0.0), 0.008), 13.0));
    let step = D(2);
    let my = clamp(round(p.y / step) * step, 0.0, top);
    o = un(o, U2(sd_box(p - vec3<f32>(x - 0.025, my, 0.0), vec3<f32>(0.025, 0.004, 0.004)), 13.0));
    o = un(o, U2(sd_box(p - vec3<f32>(x - 0.04, D(3), 0.0), vec3<f32>(0.05, 0.007, 0.007)), 18.0));
    return o;
}

fn paint_settle(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_settle(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let r = D(4);
    let top = D(5);
    // Where the ray is inside the column: the cylinder's two walls, cut by floor and surface.
    let o2 = ro.xz;
    let d2 = rd.xz;
    let a = dot(d2, d2);
    let b = dot(o2, d2);
    let c = dot(o2, o2) - r * r;
    let h = b * b - a * c;
    if (h < 0.0 || a < 1e-8) { return vec4<f32>(0.0); }
    let s = sqrt(h);
    var t0 = (-b - s) / a;
    var t1 = (-b + s) / a;
    // Cut by the floor and the surface.
    if (abs(rd.y) > 1e-6) {
        let ta = (0.0 - ro.y) / rd.y;
        let tb = (top - ro.y) / rd.y;
        t0 = max(t0, min(ta, tb));
        t1 = min(t1, max(ta, tb));
    } else if (ro.y < 0.0 || ro.y > top) {
        return vec4<f32>(0.0);
    }
    t0 = max(t0, 0.0);
    t1 = min(t1, tmax);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    // The nearest grain on the ray inside.
    let n = i32(D(0));
    let gr = D(1);
    var tg = t1;
    var hit = -1;
    for (var i = 0; i < n; i++) {
        let k = SETTLE_AT + 3 * i;
        let g = ball(ro, rd, vec3<f32>(D(k), D(k + 1), D(k + 2)), gr);
        if (g.y >= g.x && g.x > t0 && g.x < tg) { tg = g.x; hit = i; }
    }
    // The water: a faint blue, more of it the longer the ray stays in it.
    let deep = tg - t0;
    let water = lin(vec3<f32>(0.35, 0.6, 0.9)) * 0.06 * deep;
    // The glass: bright where the ray grazes the wall it comes in through.
    let q = ro + rd * t0;
    let nrm = normalize(vec3<f32>(q.x, 0.0, q.z));
    let graze = 1.0 - abs(dot(nrm, rd));
    let glass = vec3<f32>(0.5, 0.6, 0.75) * (0.02 + 0.3 * pow(graze, 4.0));
    if (hit >= 0) {
        let k = SETTLE_AT + 3 * hit;
        let cg = vec3<f32>(D(k), D(k + 1), D(k + 2));
        let p = ro + rd * tg;
        let m = Mat(lin(INK_GOLD) * 0.8, 0.0, 0.35, lin(INK_GOLD) * 0.08, 0.3);
        let col = shade(p, rd, normalize(p - cg), m);
        return vec4<f32>(col * 0.9 + water + glass, 1.0);
    }
    return vec4<f32>(water + glass, min(0.12 + 0.05 * deep, 0.3));
}
