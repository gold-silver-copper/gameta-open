// Scene 02: bremse. The automatic air brake. The brake pipe runs along the
// top; on every downbeat its pressure drops (the gauge needle falls, air
// vents), the triple valve's piston moves and lets the auxiliary
// reservoir's air into the brake cylinder: its piston pushes out, the
// lever turns, the hanger swings the cast block onto the tread. Pressure
// back up, the block lets go. Pipes are cut open so the air shows.

var<private> z02_app: f32;
var<private> z02_vent: f32;

fn z02_setup() {
    let f = fract(BAR);
    z02_app = smoothstep(0.0, 0.12, f) * (1.0 - smoothstep(0.6, 0.76, f));
    z02_vent = smoothstep(0.0, 0.04, f) * (1.0 - smoothstep(0.08, 0.3, f));
}

// A pipe along x at (y, z), cut open on the near side, with air dashes
// inside moving at `flow` (units a second, signed).
fn z02_pipe(p: vec3<f32>, x0: f32, x1: f32, y: f32, z: f32, r: f32, flow: f32, pos: f32) -> vec2<f32> {
    let c = 0.5 * (x0 + x1);
    let h = 0.5 * (x1 - x0);
    let q = vec3<f32>(p.y - y, p.x - c, p.z - z);
    let tube = max(max(sd_cyl(q, r, h), -sd_cyl(q, r * 0.7, h + 0.1)), q.z - r * 0.2);
    var res = U2(tube, 5.0);
    let cut = max(max(sd_cyl(q, r * 1.01, h), r * 0.7 - length(q.xz)), max(q.z - r * 0.2, -q.z + r * 0.15));
    res = un(res, U2(cut, 3.0));
    if (abs(flow) > 0.01) {
        let sx = (fract((p.x - pos) / 0.3) - 0.5) * 0.3;
        let dash = max(sd_box(vec3<f32>(sx, q.x, q.z), vec3<f32>(0.04 + 0.03 * min(abs(flow), 2.0), 0.025, 0.025)), abs(q.y) - h);
        res = un(res, U2(dash, 9.0));
    }
    return res;
}

fn z02_gauge(p: vec3<f32>, c: vec3<f32>, a: f32) -> vec2<f32> {
    let q = p - c;
    var res = U2(sd_cyl(q.xzy, 0.32, 0.05), 1.0);
    res = un(res, U2(sd_cyl(q.xzy - vec3<f32>(0.0, 0.03, 0.0), 0.28, 0.03), 4.0));
    let n = rot2(a) * q.xy;
    res = un(res, U2(sd_box(vec3<f32>(n.x, n.y - 0.11, q.z - 0.07), vec3<f32>(0.012, 0.13, 0.01)), 3.0));
    let s = sector(q.xy, 10.0);
    res = un(res, U2(sd_box(vec3<f32>(s.x - 0.24, s.y, q.z - 0.065), vec3<f32>(0.03, 0.006, 0.005)), 2.0));
    return res;
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.02, 6.0);
    res = un(res, U2(sd_box(vec3<f32>(p.x, p.y + 0.0, p.z), vec3<f32>(30.0, 0.05, 0.05)), 7.0));
    let bound = sd_box(p - vec3<f32>(0.0, 2.0, 0.0), vec3<f32>(6.2, 2.3, 0.8));
    if (bound > 0.3) { return un(res, U2(bound, 2.0)); }
    z02_setup();
    let app = z02_app;
    // the wheel, turning; a red centre and a steel tyre
    let wq = p - vec3<f32>(4.0, 0.95, 0.0);
    let wr = length(wq.xy);
    let wxy = rot2(-T * 1.6) * wq.xy;
    var wheel = max(abs(wr - 0.88) - 0.07, abs(wq.z) - 0.1);
    wheel = min(wheel, max(abs(wr - 0.97) - 0.03, abs(wq.z + 0.08) - 0.025));
    res = un(res, U2(wheel, 0.0));
    let ws = sector(wxy, 6.0);
    let disc = min(max(max(wr - 0.82, abs(wq.z) - 0.04), -(length(ws - vec2<f32>(0.5, 0.0)) - 0.14)), max(wr - 0.2, abs(wq.z) - 0.15));
    res = un(res, U2(disc, 3.0));
    // the hanger from the bogie frame, the block on its lower end
    let hb = mix(-0.06, 0.085, app);
    let h = vec2<f32>(2.95, 2.05);
    let hd = vec2<f32>(sin(hb), -cos(hb));
    let hq = p.xy - h;
    let ha = dot(hq, hd);
    let hp = dot(hq, vec2<f32>(-hd.y, hd.x));
    res = un(res, U2(sd_box(vec3<f32>(hp, ha - 0.55, p.z), vec3<f32>(0.04, 0.55, 0.04)), 0.0));
    let blk = h + hd * 1.1;
    // the block: a curved shoe following the tread
    let bq = p.xy - vec2<f32>(4.0, 0.95) - (blk - vec2<f32>(3.05, 0.95));
    let br = length(bq);
    let shoe = max(max(abs(br - 1.02) - 0.07, abs(p.z) - 0.11), abs(atan2(bq.y, -bq.x)) - 0.32);
    res = un(res, U2(shoe, 6.0));
    // the brake beam bracket and the frame above
    res = un(res, U2(sd_box(p - vec3<f32>(1.2, 2.55, -0.25), vec3<f32>(4.6, 0.12, 0.25)), 2.0));
    // the lever: pivot at the foot, cylinder rod at the top, the pull rod
    // near the pivot (big stroke in, short strong stroke out)
    let g = hb * 3.0;
    let pv = vec2<f32>(1.9, 0.75);
    let ld = vec2<f32>(sin(g), cos(g));
    let lq = p.xy - pv;
    let la = dot(lq, ld);
    let lp = dot(lq, vec2<f32>(ld.y, -ld.x));
    res = un(res, U2(sd_box(vec3<f32>(lp, la - 0.72, p.z), vec3<f32>(0.05, 0.75, 0.04)), 3.0));
    res = un(res, U2(sd_cyl(vec3<f32>(lq.x, p.z, lq.y), 0.08, 0.08), 7.0));
    let top = pv + ld * 1.45;
    let mid = pv + ld * 0.5;
    let hm = h + hd * 0.75;
    let pr = hm - mid;
    let prl = length(pr);
    let prq = p.xy - mid;
    let pa = dot(prq, pr / prl);
    let pp = dot(prq, vec2<f32>(-pr.y, pr.x) / prl);
    res = un(res, U2(sd_box(vec3<f32>(pa - prl * 0.5, pp, p.z - 0.06), vec3<f32>(prl * 0.5, 0.03, 0.025)), 7.0));
    // the brake cylinder, cut open: piston, return spring, rod to the lever top
    let cq = vec3<f32>(p.y - top.y, p.x - 0.8, p.z);
    let cyl = max(max(sd_cyl(cq, 0.4, 0.65), -sd_cyl(cq, 0.34, 0.6)), p.z);
    res = un(res, U2(cyl, 6.0));
    res = un(res, U2(max(sd_cyl(cq, 0.41, 0.65), max(0.34 - length(cq.xz), abs(p.z) - 0.01)), 3.0));
    let pxp = top.x - 0.95;
    res = un(res, U2(sd_cyl(vec3<f32>(p.y - top.y, p.x - pxp, p.z), 0.33, 0.05), 7.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y - top.y, p.x - (pxp + top.x) * 0.5, p.z), 0.05, (top.x - pxp) * 0.5), 7.0));
    // the return spring, squeezed between piston and the front cover
    let sl = 1.45 - pxp;
    let sq = vec3<f32>(p.y - top.y, p.x - pxp - sl * 0.5, p.z);
    let sa = atan2(sq.z, sq.x);
    let pitch = sl / 6.0;
    let sy = sq.y - sa / TAU * pitch;
    let coil = max(length(vec2<f32>(length(sq.xz) - 0.22, sy - pitch * round(sy / pitch))) - 0.025, abs(sq.y) - sl * 0.5);
    res = un(res, U2(coil, 11.0));
    // air in the cylinder behind the piston, glowing as it fills
    let air = max(max(sd_cyl(cq, 0.3, 0.6), p.x - pxp + 0.06), p.z - 0.05);
    res = un(res, U2(air + 0.3 * (1.0 - app), 9.0));

    // the auxiliary reservoir, the triple valve, the brake pipe
    let rq = vec3<f32>(p.y - 1.4, p.x + 3.4, p.z);
    res = un(res, U2(sd_capsule(p, vec3<f32>(-4.5, 1.4, 0.0), vec3<f32>(-2.3, 1.4, 0.0), 0.55), 2.0));
    res = un(res, U2(max(sd_cyl(rq, 0.57, 1.3), abs((fract(p.x / 0.7) - 0.5) * 0.7) - 0.03), 1.0));
    let tvq = p - vec3<f32>(-1.3, 2.3, 0.0);
    let tvin = sd_box(tvq, vec3<f32>(0.25, 0.33, 0.24));
    let tv = max(sd_rbox(tvq, vec3<f32>(0.32, 0.4, 0.3), 0.05), -tvin);
    res = un(res, U2(max(tv, p.z - 0.1), 6.0));
    res = un(res, U2(max(tv, abs(p.z - 0.1) - 0.01), 3.0));
    // the triple valve's piston and slide: up when the pipe pressure falls
    let tvy = 2.3 + mix(-0.15, 0.15, app);
    res = un(res, U2(sd_box(p - vec3<f32>(-1.3, tvy, 0.0), vec3<f32>(0.22, 0.05, 0.2)), 1.0));
    res = un(res, U2(sd_box(p - vec3<f32>(-1.3, tvy - 0.17, 0.0), vec3<f32>(0.03, 0.15, 0.03)), 7.0));
    let flow = app * (1.0 - smoothstep(0.3, 0.5, fract(BAR)));
    res = un(res, z02_pipe(p, -6.0, 6.0, 3.3, 0.0, 0.1, -z02_vent * 3.0, -T * 6.0));
    res = un(res, z02_pipe(p, -2.4, -1.6, 2.1, 0.0, 0.08, flow, T * 2.0));
    res = un(res, z02_pipe(p, -1.0, top.x - 1.55, 2.1, 0.0, 0.08, flow, T * 2.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.x + 1.3, p.y - 2.95, p.z), 0.06, 0.32), 5.0));
    // the hose and coupling cock at the pipe's end
    res = un(res, U2(sd_capsule(p, vec3<f32>(5.9, 3.3, 0.0), vec3<f32>(6.1, 2.6, 0.2), 0.09), 2.0));
    // gauges: brake pipe 5 bar down to 3.5; cylinder 0 up to 3.8
    res = un(res, z02_gauge(p, vec3<f32>(-3.3, 3.0, 0.1), 2.0 - 2.4 * (0.5 - 0.15 * app) * 2.0));
    res = un(res, z02_gauge(p, vec3<f32>(-0.2, 3.85, 0.1), 2.2 - 3.4 * app));
    return res;
}

fn look_02() -> Look {
    let k = T / max(LEN, 1.0);
    let a = mix(-0.18, 0.22, k);
    var l = look_default(vec3<f32>(0.6 + 8.5 * sin(a), 2.4, 8.5 * cos(a)), vec3<f32>(0.6, 2.0, 0.0));
    l.fov = 1.05;
    l.key = normalize(vec3<f32>(0.4, 0.8, 0.8));
    return l;
}
