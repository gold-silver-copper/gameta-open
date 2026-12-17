// Scene 06: lochkarte. A punched card stepping a column a beat under eight
// sensing pins; where a hole comes, the pin drops through, closes its
// contact below with a blue spark, and the counter steps on.

const R06_W: f32 = 0.16;
var<private> r06_count: f32;
var<private> r06_cx: f32;
var<private> r06_down: f32;

fn r06_hole(j: f32, i: f32) -> bool { return hash(vec3<f32>(j, i, 6.0)) > 0.62; }

fn r06_setup() {
    let b = max(B, 0.0);
    let f = fract(b);
    r06_cx = -r00_tick(b, 0.35) * R06_W;
    r06_down = smoothstep(0.4, 0.5, f) * (1.0 - smoothstep(0.8, 0.95, f));
    var c = 0.0;
    let n = floor(b);
    for (var j = 0; j < 64; j++) {
        if (f32(j) > n) { break; }
        for (var i = 0; i < 8; i++) {
            if (r06_hole(f32(j), f32(i))) { c += select(1.0, smoothstep(0.45, 0.55, f), f32(j) == n); }
        }
    }
    r06_count = c;
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.5, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.1, -0.1), vec3<f32>(2.2, 0.8, 1.0));
    // the card, white, its holes cut where the hash says; longer than the
    // bound box, so it goes in before the early exit
    let cq = p - vec3<f32>(r06_cx, 0.0, 0.0);
    var card = sd_box(cq, vec3<f32>(8.0, 0.006, 0.66));
    if (card < 0.05) {
        let j = round(cq.x / R06_W);
        let i = clamp(floor(cq.z / 0.15), -4.0, 3.0);
        if (r06_hole(j, i + 4.0)) {
            card = max(card, -sd_box(vec3<f32>(cq.x - j * R06_W, cq.y, cq.z - (i + 0.5) * 0.15), vec3<f32>(0.035, 0.1, 0.05)));
        }
    }
    res = un(res, U2(card, 4.0));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    // the bed under it, a slot under the pins
    let bed = max(sd_box(p - vec3<f32>(0.0, -0.04, 0.0), vec3<f32>(2.0, 0.03, 0.75)), -sd_box(p, vec3<f32>(0.07, 0.2, 0.62)));
    res = un(res, U2(bed, 0.0));
    // the pins: the row under p, dropping through a hole
    let i = clamp(floor(p.z / 0.15), -4.0, 3.0);
    let pq = vec3<f32>(p.x, p.y, p.z - (i + 0.5) * 0.15);
    let jn = round(-r06_cx / R06_W);
    let hole = r06_hole(jn, i + 4.0) && fract(B) > 0.38;
    let dy = 0.012 - select(0.0, 0.16, hole) * r06_down;
    let pin = sd_capsule(pq, vec3<f32>(0.0, dy + 0.02, 0.0), vec3<f32>(0.0, dy + 0.6, 0.0), 0.022);
    res = un(res, U2(pin, 7.0));
    // the pin's collar and its spring housing, the black guide block
    res = un(res, U2(sd_cyl(pq - vec3<f32>(0.0, dy + 0.3, 0.0), 0.04, 0.03), 1.0));
    let blk = max(sd_rbox(p - vec3<f32>(0.0, 0.45, 0.0), vec3<f32>(0.14, 0.08, 0.68), 0.02), -(length(pq.xz) - 0.03));
    res = un(res, U2(blk, 2.0));
    // the contact below each pin, copper, and the spark when it closes
    res = un(res, U2(sd_rbox(pq - vec3<f32>(0.0, -0.2, 0.0), vec3<f32>(0.05, 0.02, 0.05), 0.008), 5.0));
    if (hole && r06_down > 0.95 && fract(B) < 0.62) {
        res = un(res, U2(length(pq - vec3<f32>(0.0, -0.16, 0.0)) - 0.03, 9.0));
    }
    // the counter: three digit wheels at the back
    let wq = p - vec3<f32>(0.9, 0.35, -0.7);
    let u = r06_count;
    let t = floor(u / 10.0) + clamp(fract(u / 10.0) * 10.0 - 9.0, 0.0, 1.0);
    let h = floor(u / 100.0) + clamp(fract(u / 100.0) * 100.0 - 99.0, 0.0, 1.0);
    res = un(res, r00_wheel(wq - vec3<f32>(0.22, 0.0, 0.0), 0.2, 0.09, u, 2.0, 4.0));
    res = un(res, r00_wheel(wq, 0.2, 0.09, t, 2.0, 4.0));
    res = un(res, r00_wheel(wq + vec3<f32>(0.22, 0.0, 0.0), 0.2, 0.09, h, 2.0, 4.0));
    res = un(res, U2(sd_rbox(wq - vec3<f32>(0.0, -0.3, -0.05), vec3<f32>(0.42, 0.14, 0.2), 0.02), 6.0));
    return res;
}

fn look_06() -> Look {
    r06_setup();
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let a = 0.8 - 0.6 * k;
    var l = r00_look(vec3<f32>(2.0 * sin(a), 0.9 - 0.3 * k, 2.0 * cos(a)), vec3<f32>(0.1, 0.05, -0.1));
    l.fov = 0.85;
    l.key = normalize(vec3<f32>(-0.4, 0.8, 0.5));
    return l;
}
