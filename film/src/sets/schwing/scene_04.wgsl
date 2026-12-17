// Scene 04 (orgelpfeife): an open tin flue pipe cut away lengthwise in a
// dark organ loft, a rank of facade pipes behind. The air in the bore is
// drawn by the volume pass: harmonic h = V0.param stands between the two
// open ends (the mouth at the bottom, the top), so the pressure is
//   p(x, t) = sin(h pi x / L) sin(2 pi h phase)       (a node at each open end)
// and each layer of air moves by xi = cos(h pi x / L) sin(2 pi h phase):
// crowded, warm layers are compression, sparse blue ones rarefaction. On
// the cut face the pressure envelope |sin| and the instant's profile are
// drawn as lines; at the mouth the breath leaves the flue past the
// languid and flaps across the upper lip at the pipe's own note.

const S04_R: f32 = 0.42;   // the bore
const S04_W: f32 = 0.028;  // the wall
const S04_TOP: f32 = 4.0;  // the open top
const S04_Y0: f32 = 0.16;  // the mouth: the open lower end of the air column
const S04_L: f32 = 3.84;   // the sounding length, mouth to top

fn s04_h() -> f32 { return max(V0().w, 1.0); }
// The harmonic's phase in cycles, slowed for the eye (h times the
// fundamental's, which V0.phase counts).
fn s04_ph() -> f32 { return fract(V0().z / 250.0) * s04_h(); }

// A tube shell of mean radius r along y from y0 to y1.
fn s04_tube(p: vec3<f32>, r: f32, w: f32, y0: f32, y1: f32) -> f32 {
    let shell = abs(length(p.xz) - r) - w;
    return max(shell, abs(p.y - 0.5 * (y0 + y1)) - 0.5 * (y1 - y0));
}
// A cone (solid when w < 0 is not wanted: shell of half width w) from
// radius r0 at y0 to r1 at y1.
fn s04_cone(p: vec3<f32>, r0: f32, r1: f32, y0: f32, y1: f32, w: f32, solid: bool) -> f32 {
    let k = clamp((p.y - y0) / (y1 - y0), 0.0, 1.0);
    let r = mix(r0, r1, k);
    let c = (y1 - y0) / length(vec2<f32>(y1 - y0, r1 - r0));
    var d = (length(p.xz) - r) * c;
    if (!solid) { d = abs(d) - w; }
    return max(d, abs(p.y - 0.5 * (y0 + y1)) - 0.5 * (y1 - y0));
}

// The hero pipe, its front half cut away (z > 0): body, mouth, languid, foot.
fn s04_pipe(p: vec3<f32>) -> vec2<f32> {
    let rm = S04_R + S04_W;
    var body = s04_tube(p, rm, S04_W, 0.0, S04_TOP);
    // the mouth: a window in the wall at +x between lower and upper lip
    body = max(body, -sd_box(p - vec3<f32>(rm, 0.16, 0.0), vec3<f32>(0.1, 0.16, 0.3)));
    // the upper lip is bevelled inwards
    let bev = max(dot(p - vec3<f32>(rm - 0.01, 0.32, 0.0), normalize(vec3<f32>(-1.0, -0.55, 0.0))),
        sd_box(p - vec3<f32>(rm, 0.4, 0.0), vec3<f32>(0.08, 0.1, 0.32)));
    body = max(body, -bev);
    let foot = s04_cone(p, 0.07, rm, -1.3, 0.0, S04_W, false);
    // the languid: a plate closing the foot but for the flue slit at +x,
    // its front edge bevelled
    var lang = max(sd_cyl(p - vec3<f32>(0.0, -0.025, 0.0), S04_R, 0.028), p.x - (S04_R - 0.055));
    lang = max(lang, dot(p - vec3<f32>(S04_R - 0.055, 0.0, 0.0), normalize(vec3<f32>(1.0, 0.8, 0.0))));
    var d = min(min(body, foot), lang);
    // collars: two bands of brass round the foot's top and the body
    let collar = max(abs(length(p.xz) - rm) - 0.05, abs(p.y + 0.06) - 0.05);
    d = max(d, p.z);
    let col = max(collar, p.z);
    return un(U2(d, 0.0), U2(col, 1.0));
}

// The facade rank behind: polished tin pipes, tallest in the middle.
fn s04_rank(p: vec3<f32>) -> vec2<f32> {
    let q0 = p - vec3<f32>(0.0, 0.0, -3.0);
    let i = clamp(round(q0.x / 1.1), -6.0, 6.0);
    let q = vec3<f32>(q0.x - i * 1.1, q0.y, q0.z);
    let hgt = 5.6 - abs(i) * 0.42;
    let r = 0.3 - abs(i) * 0.014;
    var body = sd_cyl(q - vec3<f32>(0.0, hgt * 0.5, 0.0), r, hgt * 0.5);
    let foot = s04_cone(q, 0.06, r, -1.3, 0.0, 0.0, true);
    body = min(body, foot);
    // the mouth: a dark slot with its upper lip
    let mouth = sd_box(q - vec3<f32>(0.0, 0.12, r), vec3<f32>(r * 0.45, 0.1, 0.08));
    body = max(body, -mouth);
    let slot = sd_cyl(q - vec3<f32>(0.0, 0.12, 0.0), r - 0.03, 0.1);
    return un(U2(body, 0.0), U2(slot, 2.0));
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    // the wind chest everything stands on, and the loft floor
    var res = U2(sd_rbox(p - vec3<f32>(0.0, -1.9, -1.5), vec3<f32>(8.0, 0.6, 2.3), 0.03), 12.0);
    res = un(res, U2(p.y + 2.5, 2.0));
    // the loft's back wall: dark panelling
    res = un(res, U2(p.z + 4.6, 2.0));
    // the toe board: a dark strip with a brass rail
    res = un(res, U2(sd_box(p - vec3<f32>(0.0, -1.29, -1.5), vec3<f32>(7.9, 0.02, 2.2)), 2.0));
    let bp = sd_box(p - vec3<f32>(0.0, 1.35, -0.05), vec3<f32>(0.62, 2.75, 0.62));
    if (bp < res.x) { res = un(res, s04_pipe(p)); }
    let br = sd_box(p - vec3<f32>(0.0, 1.5, -3.0), vec3<f32>(7.0, 4.2, 0.4));
    if (br < res.x) { res = un(res, s04_rank(p)); }
    return res;
}

fn look_04() -> Look {
    let k = smoothstep(0.0, 1.0, clamp(T / max(LEN, 1.0), 0.0, 1.0));
    let a = mix(0.26, -0.18, k);
    let at = vec3<f32>(mix(0.7, 0.5, k), mix(1.3, 1.6, k), -0.6);
    let d = mix(8.0, 7.5, k);
    let eye = at + vec3<f32>(d * sin(a), mix(-0.2, 0.5, k), d * cos(a));
    var l = look_default(eye, at);
    l.top = vec3<f32>(0.05, 0.035, 0.03);
    l.bottom = vec3<f32>(0.008, 0.006, 0.006);
    l.key = normalize(vec3<f32>(0.7, 0.8, 0.55));
    l.key_col = vec3<f32>(1.0, 0.86, 0.66);
    return l;
}

// The ray's interval inside the half-cylinder of air (z < 0, in the bore).
fn s04_air_span(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec2<f32> {
    let a = dot(rd.xz, rd.xz);
    let b = dot(ro.xz, rd.xz);
    let c = dot(ro.xz, ro.xz) - S04_R * S04_R;
    let disc = b * b - a * c;
    if (disc <= 0.0 || a < 1e-6) { return vec2<f32>(1.0, 0.0); }
    let sq = sqrt(disc);
    var t0 = (-b - sq) / a;
    var t1 = (-b + sq) / a;
    if (abs(rd.z) > 1e-5) {
        let tz = -ro.z / rd.z;
        if (rd.z < 0.0) { t0 = max(t0, tz); } else { t1 = min(t1, tz); }
    } else if (ro.z > 0.0) { return vec2<f32>(1.0, 0.0); }
    if (abs(rd.y) > 1e-5) {
        let ta = (S04_Y0 - ro.y) / rd.y;
        let tb = (S04_TOP - ro.y) / rd.y;
        t0 = max(t0, min(ta, tb));
        t1 = min(t1, max(ta, tb));
    }
    return vec2<f32>(max(t0, 0.0), min(t1, tmax));
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let v = V0();
    let amp = clamp(v.y, 0.0, 1.0);
    let h = s04_h();
    let tc = sin(TAU * s04_ph());
    let kk = h * PI / S04_L;
    // layers move by up to half their compression's worth
    let xa = 0.45 / kk;
    var rgb = vec3<f32>(0.0);
    var alpha = 0.0;
    let jit = hash(vec3<f32>(rd.xy * 913.0, T));
    let span = s04_air_span(ro, rd, tmax);
    if (span.y > span.x) {
        let n = 36;
        let dt = (span.y - span.x) / f32(n);
        for (var i = 0; i < n; i++) {
            let p = ro + rd * (span.x + (f32(i) + jit) * dt);
            let x = p.y - S04_Y0;
            let pr = sin(kk * x) * tc;                 // pressure, -1..1
            let xi = xa * cos(kk * x) * tc * amp;      // the layer's displacement
            let x0 = x - xi;                           // where it rests
            let layer = pow(0.5 + 0.5 * cos(TAU * x0 * 11.0), 10.0);
            let dens = 1.0 + pr * amp * 0.9;           // the local crowding
            let e = abs(pr) * amp;
            let warm = vec3<f32>(1.0, 0.48, 0.14);
            let cool = vec3<f32>(0.16, 0.42, 1.0);
            var c = select(cool, warm, pr > 0.0) * (e * e * 1.6 + 0.04);
            c += vec3<f32>(0.85, 0.9, 1.0) * layer * dens * dens * 0.22;
            rgb += c * dt * 1.6;
            alpha += (0.05 + e * 0.5) * dt;
        }
    }
    // The cut face (z = 0): the pressure envelope and this instant's profile.
    if (abs(rd.z) > 1e-4) {
        let t = -ro.z / rd.z;
        if (t > 0.0 && t < tmax + 0.02) {
            let q = ro + rd * t;
            let x = q.y - S04_Y0;
            if (x > 0.0 && x < S04_L && abs(q.x) < S04_R) {
                let s = sin(kk * x);
                let env = 0.9 * S04_R * abs(s);
                let w = 0.006 + 0.0012 * t;
                let le = exp(-pow((abs(q.x) - env) / w, 2.0)) * 0.35;
                let prof = 0.9 * S04_R * s * tc * amp;
                let lp = exp(-pow((q.x - prof) / w, 2.0));
                // the nodes, ticked across the bore
                let nx = fract(x * h / S04_L + 0.5) - 0.5;
                let tick = exp(-pow(nx * S04_L / h / w, 2.0)) * step(abs(q.x), 0.16) * 0.5;
                rgb += vec3<f32>(0.55, 0.7, 1.0) * (le + tick) + vec3<f32>(1.0, 0.75, 0.4) * lp * 0.9;
            }
        }
    }
    // The breath: a jet from the flue up across the mouth, flapping in and
    // out at the note, and the puffs it sheds outside the lip.
    let bmin = vec3<f32>(S04_R - 0.14, -0.02, -0.34);
    let bmax = vec3<f32>(S04_R + 0.34, 0.5, 0.0);
    let inv = 1.0 / rd;
    let ta = (bmin - ro) * inv;
    let tb = (bmax - ro) * inv;
    let t0 = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), max(min(ta.z, tb.z), 0.0));
    let t1 = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), min(max(ta.z, tb.z), tmax));
    if (t1 > t0) {
        let n = 20;
        let dt = (t1 - t0) / f32(n);
        for (var i = 0; i < n; i++) {
            let p = ro + rd * (t0 + (f32(i) + jit) * dt);
            let y = p.y;
            let up = clamp(y / 0.32, 0.0, 1.0);
            let xj = S04_R - 0.03 + 0.07 * tc * pow(up, 1.5);
            let dj = p.x - xj;
            let wj = 0.012 + 0.03 * up;
            let turb = 0.6 + 0.4 * sin(y * 60.0 - T * 9.0 + p.z * 23.0);
            var g = exp(-dj * dj / (wj * wj)) * smoothstep(0.0, 0.03, y) * smoothstep(0.4, 0.28, y) * turb;
            // what spills out past the lip and curls away
            let o = p - vec3<f32>(S04_R + 0.1 + 0.08 * up, 0.34, -0.17);
            let curl = exp(-dot(o, o) * 60.0) * max(tc, 0.0) * (0.5 + 0.5 * sin(T * 5.0 + y * 40.0));
            g += curl * 0.6;
            rgb += vec3<f32>(0.75, 0.85, 1.0) * g * dt * 9.0 * (0.25 + amp);
            alpha += g * dt * 2.0;
        }
    }
    return vec4<f32>(rgb, clamp(alpha, 0.0, 0.7));
}
