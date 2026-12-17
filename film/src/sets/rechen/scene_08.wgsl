// Scene 08: addierwerk. An eight-bit adder of relays: the lamps of A and B
// at the top, a carry relay and a sum relay in each column, the sum lamps
// at the bottom. A new pair each bar; the carry ripples right to left, a
// column a third of a beat, each relay clicking in as its carry arrives.

var<private> r08_a: i32;
var<private> r08_b: i32;
var<private> r08_t: f32;

fn r08_setup() {
    var a = array<i32, 6>(45, 127, 99, 85, 255, 60);
    var b = array<i32, 6>(27, 1, 29, 170, 1, 68);
    let bar = i32(clamp(floor(BAR), 0.0, 5.0));
    r08_a = a[bar];
    r08_b = b[bar];
    r08_t = fract(max(BAR, 0.0)) * 4.0;
}

// The carry into bit i, once the ripple has reached it.
fn r08_carry(i: i32) -> i32 {
    var c = 0;
    for (var k = 0; k < 8; k++) {
        if (k >= i) { break; }
        let ak = (r08_a >> u32(k)) & 1;
        let bk = (r08_b >> u32(k)) & 1;
        c = (ak & bk) | (c & (ak ^ bk));
    }
    return c;
}

// A small relay standing on the panel: coil along z, armature on its
// front, pulled in by `on`.
fn r08_relay(q: vec3<f32>, on: f32, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    res = un(res, U2(sd_cyl(vec3<f32>(q.x, q.z - 0.1, q.y), 0.07, 0.1), 5.0));
    res = un(res, U2(sd_box(q - vec3<f32>(0.0, 0.1, 0.1), vec3<f32>(0.03, 0.012, 0.12)), 0.0));
    let a = rot2(0.25 * (1.0 - on)) * vec2<f32>(q.z - 0.22, q.y - 0.1);
    let arm = sd_box(vec3<f32>(q.x, a.y + 0.08, a.x + 0.012), vec3<f32>(0.06, 0.09, 0.008));
    res = un(res, U2(arm, 11.0));
    return res;
}

fn r08_lamp(q: vec3<f32>, on: bool, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    res = un(res, U2(sd_torus(vec3<f32>(q.x, q.z - 0.02, q.y), 0.075, 0.015), 7.0));
    res = un(res, U2(length(q - vec3<f32>(0.0, 0.0, 0.02)) - 0.06, select(4.0, 8.0, on)));
    return res;
}

fn map_08(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.z + 0.06, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.85, 0.15), vec3<f32>(2.4, 1.25, 0.3));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    // the column under p: bit 0 at the right, the carry out lamp at 8
    let ci = clamp(round((2.0 - p.x) / 0.5), 0.0, 8.0);
    let i = i32(ci);
    let q = vec3<f32>(p.x - (2.0 - ci * 0.5), p.y, p.z);
    // when the ripple reaches this column: the carry in arrives
    let reach = 1.0 + ci / 3.0;
    let arrived = r08_t >= reach;
    let cin = select(0, r08_carry(i), arrived);
    if (i < 8) {
        let ab = (r08_a >> u32(i)) & 1;
        let bb2 = (r08_b >> u32(i)) & 1;
        res = r08_lamp(q - vec3<f32>(0.0, 1.75, 0.0), ab == 1 && r08_t > 0.1, res);
        res = r08_lamp(q - vec3<f32>(0.0, 1.5, 0.0), bb2 == 1 && r08_t > 0.3, res);
        let s = (ab ^ bb2 ^ cin) == 1 && r08_t > 0.5;
        let cout = select(0, r08_carry(i + 1), r08_t >= reach + 0.333);
        let click = smoothstep(0.0, 0.08, r08_t - reach);
        res = r08_relay(q - vec3<f32>(0.0, 1.05, 0.0), f32(cout) * smoothstep(0.0, 0.08, r08_t - reach - 0.333), res);
        res = r08_relay(q - vec3<f32>(0.0, 0.6, 0.0), select(0.0, 1.0, s) * select(1.0, click, cin == 1), res);
        res = r08_lamp(q - vec3<f32>(0.0, 0.2, 0.0), s, res);
        // the carry wire to the next column: copper, glowing when it carries
        let w = sd_capsule(q, vec3<f32>(-0.12, 1.05, 0.06), vec3<f32>(-0.38, 1.05, 0.06), 0.012);
        res = un(res, U2(w, select(5.0, 8.0, cout == 1)));
    } else {
        res = r08_lamp(q - vec3<f32>(0.0, 0.2, 0.0), r08_carry(8) == 1 && r08_t >= reach, res);
    }
    // the panel, black, a brass rail for each row
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, 0.95, -0.05), vec3<f32>(2.35, 1.1, 0.03), 0.01), 2.0));
    let ry = min(min(abs(p.y - 1.62), abs(p.y - 0.83)), abs(p.y - 0.4));
    res = un(res, U2(sd_box(vec3<f32>(p.x, ry, p.z - 0.0), vec3<f32>(2.3, 0.012, 0.02)), 1.0));
    return res;
}

fn look_08() -> Look {
    r08_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = 0.35 - 0.7 * k;
    var l = r00_look(vec3<f32>(3.1 * sin(a), 1.3, 3.1 * cos(a)), vec3<f32>(0.0, 0.95, 0.0));
    l.fov = 0.85;
    l.key = normalize(vec3<f32>(0.3, 0.7, 0.8));
    return l;
}
