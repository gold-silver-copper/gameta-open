// Scene 02: raederwerk. The going train in a line on the gilt plate:
// barrel (80) -> centre pinion 10 / wheel 64 -> third 8 / 60 -> fourth
// 8 / 60 -> escape pinion 8 and the escape wheel, then fork and balance.
// Each arbor turns 7.5 to 8 times faster than the one before; the escape
// wheel steps half a tooth a beat and the whole train ticks with it.
// u02_movement is the movement for scenes 00 and 11 too.

var<private> u02_c: array<vec3<f32>, 5>; // arbor centres (x, z) and angle
const U02_M: array<f32, 4> = array<f32, 4>(0.026, 0.024, 0.02, 0.016);
const U02_NW: array<f32, 4> = array<f32, 4>(80.0, 64.0, 60.0, 60.0);
const U02_NP: array<f32, 4> = array<f32, 4>(10.0, 8.0, 8.0, 8.0);
const U02_Y: array<f32, 4> = array<f32, 4>(0.0, -0.12, 0.0, -0.12); // wheel levels
const U02_DIR: array<f32, 4> = array<f32, 4>(0.25, -0.35, 0.4, -0.2);
const U02_EY: f32 = 0.06; // the escapement's level

fn u02_time(b: f32) {
    u03_time(b);
    var nw = U02_NW;
    var np = U02_NP;
    var m = U02_M;
    var dir = U02_DIR;
    var c = vec2<f32>(0.0);
    var a = (u03_esc - radians(35.0)) / 3600.0;
    u01_drum = a;
    u02_c[0] = vec3<f32>(c, a);
    for (var i = 0; i < 4; i++) {
        let d = (nw[i] + np[i]) * m[i] * 0.5;
        c += vec2<f32>(cos(dir[i]), sin(dir[i])) * d;
        a = u02_mesh(a, nw[i], np[i], dir[i]);
        u02_c[i + 1] = vec3<f32>(c, a);
    }
}

// One arbor: its pinion at the level of the wheel before, its own wheel.
fn u02_arbor(p: vec3<f32>, i: i32, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    var nw = U02_NW;
    var np = U02_NP;
    var m = U02_M;
    var ly = U02_Y;
    let g = u02_c[i];
    let q = p - vec3<f32>(g.x, 0.0, g.y);
    let pr = np[i - 1] * m[i - 1] * 0.5;
    res = un(res, U2(sd_gear(q - vec3<f32>(0.0, ly[i - 1], 0.0), np[i - 1], pr, 0.07, g.z), 7.0));
    res = un(res, U2(sd_cyl(q - vec3<f32>(0.0, 0.05, 0.0), 0.03, 0.27), 7.0));
    // the jewel at the arbor's top, a ruby in a gold chaton
    let jq = q - vec3<f32>(0.0, 0.3, 0.0);
    res = un(res, U2(max(sd_cyl(jq, 0.075, 0.015) - 0.006, -(length(jq.xz) - 0.04)), 5.0));
    res = un(res, U2(length(jq) - 0.042, 3.0));
    if (i < 4) {
        let wr = nw[i] * m[i] * 0.5;
        res = un(res, U2(sd_gear(q - vec3<f32>(0.0, ly[i] - 0.03, 0.0), nw[i], wr, 0.022, g.z), 1.0));
    }
    return res;
}

// The movement: plate, barrel, train, escapement. Arbors are near the line
// from the barrel to the balance; each is tried only near its own wheel.
fn u02_movement(p: vec3<f32>, res0: vec2<f32>) -> vec2<f32> {
    var res = res0;
    if (length(p.xz) - 1.2 < res.x) {
        res = u01_barrel(p, res, false);
    }
    for (var i = 1; i < 5; i++) {
        let g = u02_c[i];
        if (length(p.xz - g.xy) - 0.85 < res.x) {
            res = u02_arbor(p, i, res);
        }
    }
    let e = u02_c[4];
    let eq = p - vec3<f32>(e.x, U02_EY, e.y);
    if (length(eq.xz - vec2<f32>(0.75, 0.0)) - 1.6 < res.x) {
        res = u03_esc_all(eq, res, true);
    }
    return res;
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    // the gilt plate, Geneva stripes as fine ribs across it
    let sd = (p.x * 0.8 + p.z * 0.6) / 0.3;
    let sv = abs(fract(sd) - 0.5) * 2.0;
    var res = U2(p.y + 0.2 - 0.004 * (1.0 - sv * sv), 0.0);
    if (p.y > 0.75) { return un(res, U2(p.y - 0.65, 0.0)); }
    return u02_movement(p, res);
}

fn look_02() -> Look {
    u02_time(B);
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    // a slow track along the train, from the barrel to the balance
    let x = mix(0.6, 3.6, smoothstep(0.0, 1.0, k));
    let at = vec3<f32>(x, 0.0, mix(0.0, 0.5, k));
    let eye = at + vec3<f32>(-1.0, 2.9, -2.4);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.top = vec3<f32>(0.09, 0.075, 0.06);
    l.bottom = vec3<f32>(0.008, 0.006, 0.004);
    l.key = normalize(vec3<f32>(0.5, 0.85, -0.4));
    l.key_col = vec3<f32>(1.0, 0.93, 0.82) * 1.1;
    return l;
}

// The phase a gear of n teeth (sd_gear's convention) needs to mesh with one
// of n0 teeth turned by a0, its centre at angle `dir` from the first's.
// (core's mesh_angle has the sign of the dir term flipped.)
fn u02_mesh(a0: f32, n0: f32, n: f32, dir: f32) -> f32 {
    return -a0 * n0 / n - dir * (1.0 + n0 / n) + PI / n + PI;
}
