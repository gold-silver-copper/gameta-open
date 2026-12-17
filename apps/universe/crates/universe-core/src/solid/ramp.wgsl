// A block on a ramp, to one scale: a wedge of slope D(0) rad, its top at the left,
// D(1) long along the slope, standing on the floor at y = 0 with its foot at x = 0 (the
// slope runs down toward +x); the block, a cube of half side D(2), D(3) down the slope
// from the top; its forces as the model adds them, each an arrow from its middle, in
// the slope's plane (x, y): D(8 + 2 i), D(9 + 2 i) for force i of D(4) (weight red, the
// ramp's push blue, rubbing gold, a stop's push grey), scene units.

fn ramp_dir() -> vec2<f32> { return vec2<f32>(cos(D(0)), -sin(D(0))); }

fn ramp_top() -> vec2<f32> { return -ramp_dir() * D(1); }

fn ramp_arrow(p: vec3<f32>, a: vec3<f32>, d: vec3<f32>) -> f32 {
    let l = length(d);
    if (l < 0.02) { return 1e3; }
    let u = d / l;
    let head = min(0.12, l * 0.45);
    let neck = a + d - u * head;
    let shaft = sd_capsule(p, a, neck, 0.018);
    let q = p - neck;
    let h = dot(q, u);
    let across = length(q - u * h);
    let cone = max(across - 0.055 * (1.0 - clamp(h / head, 0.0, 1.0)), max(-h, h - head));
    return min(shaft, cone * 0.7);
}

fn map_ramp(p: vec3<f32>) -> vec2<f32> {
    let a = D(0);
    let top = ramp_top();
    // The wedge: under the slope, above the floor, left of its foot, right of its back.
    let n = vec2<f32>(sin(a), cos(a));
    let slope = dot(p.xy, n);
    var wedge = max(max(slope, -p.y), max(p.x, top.x - p.x));
    wedge = max(wedge, abs(p.z) - 0.32);
    var o = U2(wedge, 13.0);
    // The floor.
    o = un(o, U2(sd_box(p - vec3<f32>(-1.2, -0.04, 0.0), vec3<f32>(3.4, 0.04, 1.2)), 0.0));
    // The block, turned with the slope, sitting on it.
    let d = ramp_dir();
    let h = D(2);
    let c2 = top + d * (D(3) + h) + n * h;
    let c = vec3<f32>(c2, 0.0);
    var q = p - c;
    let r = vec2<f32>(q.x * d.x + q.y * d.y, -q.x * d.y + q.y * d.x);
    q = vec3<f32>(r.x, r.y, q.z);
    o = un(o, U2(sd_rbox(q, vec3<f32>(h), 0.015), 19.0));
    // Its forces, from its middle, drawn just in front of the wedge.
    let start = c + vec3<f32>(0.0, 0.0, 0.4);
    let m = i32(D(4));
    for (var i = 0; i < 4; i++) {
        if (i >= m) { break; }
        let v = vec3<f32>(D(8 + 2 * i), D(9 + 2 * i), 0.0);
        let mat = select(select(select(13.0, 18.0, i == 2), 19.0, i == 1), 20.0, i == 0);
        o = un(o, U2(ramp_arrow(p, start, v), mat));
    }
    return o;
}

fn paint_ramp(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_ramp(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
