// A liquid in a pipe, cut open along its length: sheets of dye laid straight across
// it, each carried along by every shell of the liquid as far as that shell has gone,
// so the sheets stretch into the bullet shape of the flow. All one scale.
// D(0) the bore's radius, D(1) scene units a millimetre, D(2) sheets laid, D(3)
// shells, D(4) where the sheets were laid (x), D(5) the pipe's half length.
// D(8 + i) shell i's speed over the fastest the law allows (axis outward).
// D(48 + 40 k + i) how far shell i of sheet k has gone, mm.

const PIPE_SHELLS: i32 = 40;

fn pipe_r() -> f32 { return D(0); }

// Shell i's travel for sheet k, mm, read between shells at radius r.
fn pipe_travel(k: i32, r: f32) -> f32 {
    let f = clamp(r / pipe_r() * f32(PIPE_SHELLS) - 0.5, 0.0, f32(PIPE_SHELLS - 1));
    let i = i32(floor(f));
    let j = min(i + 1, PIPE_SHELLS - 1);
    let a = D(48 + 40 * k + i);
    let b = D(48 + 40 * k + j);
    // Past the last shell the wall holds the liquid still.
    let edge = select(1.0, clamp((pipe_r() - r) / (pipe_r() / f32(PIPE_SHELLS) * 0.5), 0.0, 1.0), f > f32(PIPE_SHELLS - 1) - 0.01);
    return mix(a, b, fract(f)) * edge;
}

fn pipe_speed(r: f32) -> f32 {
    let f = clamp(r / pipe_r() * f32(PIPE_SHELLS) - 0.5, 0.0, f32(PIPE_SHELLS - 1));
    let i = i32(floor(f));
    let j = min(i + 1, PIPE_SHELLS - 1);
    return mix(D(8 + i), D(8 + j), fract(f));
}

fn pipe_sheet(p: vec3<f32>, k: i32) -> f32 {
    let r = length(p.yz);
    let rr = min(r, pipe_r());
    let e = pipe_r() / f32(PIPE_SHELLS);
    let x = D(4) + D(1) * pipe_travel(k, rr);
    let slope = D(1) * (pipe_travel(k, rr + e) - pipe_travel(k, max(rr - e, 0.0))) / (2.0 * e);
    let d = abs(p.x - x) / sqrt(1.0 + slope * slope) - 0.008;
    // Cut open with the wall, so the sheets laid later show inside the earlier ones.
    return max(max(d, r - pipe_r()), p.z);
}

fn map_pipe(p: vec3<f32>) -> vec2<f32> {
    let r = length(p.yz);
    let rb = pipe_r();
    let half = D(5);
    // The wall, its near half cut away; flanges at the ends.
    var wall = abs(r - rb - 0.03) - 0.03;
    wall = max(wall, p.z);
    wall = max(wall, abs(p.x) - half);
    var o = U2(wall, 13.0);
    let fl = vec3<f32>(abs(p.x) - half, p.y, p.z);
    o = un(o, U2(sd_torus(fl.yxz, rb + 0.07, 0.035), 13.0));
    // A stand under each end.
    let st = vec3<f32>(abs(p.x) - half * 0.8, p.y + rb + 0.06, p.z);
    o = un(o, U2(sd_box(st - vec3<f32>(0.0, -0.45, 0.0), vec3<f32>(0.04, 0.45, 0.18)), 0.0));
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -rb - 1.0, 0.0), vec3<f32>(half + 0.3, 0.04, 0.6)), 0.0));
    // The dye sheets.
    // Each sheet lies between where it was laid and as far as the axis has carried it.
    let n = i32(D(2));
    let near = r - rb;
    for (var k = 0; k < 4; k++) {
        if (k >= n) { break; }
        let lo = D(4) - 0.03;
        let hi = D(4) + D(1) * D(48 + 40 * k) + 0.03;
        let out = max(max(lo - p.x, p.x - hi), near);
        if (out > 0.02) {
            o = un(o, U2(out, 14.0));
        } else {
            o = un(o, U2(pipe_sheet(p, k), 14.0));
        }
    }
    return o;
}

// A dye sheet glows in its shell's speed: cool at the wall, warm on the axis.
fn paint_pipe(p: vec3<f32>) -> vec3<f32> {
    let s = clamp(pipe_speed(length(p.yz)), 0.0, 1.0);
    let cool = lin(INK_COOL);
    let warm = lin(INK_WARM);
    return mix(cool, warm, s) * (0.35 + 0.5 * s);
}

// The liquid itself, faintly blue inside the bore.
fn vol_pipe(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let rb = pipe_r();
    let a = dot(rd.yz, rd.yz);
    if (a < 1e-6) { return vec4<f32>(0.0); }
    let b = dot(ro.yz, rd.yz);
    let c = dot(ro.yz, ro.yz) - rb * rb;
    let disc = b * b - a * c;
    if (disc <= 0.0) { return vec4<f32>(0.0); }
    let s = sqrt(disc);
    var t0 = max((-b - s) / a, 0.0);
    var t1 = min((-b + s) / a, tmax);
    // Only along the pipe.
    let half = D(5);
    if (abs(rd.x) > 1e-6) {
        let ta = (-half - ro.x) / rd.x;
        let tb = (half - ro.x) / rd.x;
        t0 = max(t0, min(ta, tb));
        t1 = min(t1, max(ta, tb));
    } else if (abs(ro.x) > half) {
        return vec4<f32>(0.0);
    }
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let len = t1 - t0;
    return vec4<f32>(lin(INK_COOL) * 0.05 * len, 0.0);
}
