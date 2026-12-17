// Scene 00 (titel): a vintage oscilloscope, its green CRT drawing the
// Lissajous figure of the two tones: x = sin 2πφ0, y = sin 2πφ1. The beam
// is traced back over five cycles of v0 (6:5 closes) (the phosphor's persistence), so
// a whole-number ratio stands still and a near one turns slowly, as on a
// real scope. Deflection grows with each voice's amp. The camera pushes in.

const S00_SC: vec3<f32> = vec3<f32>(-0.25, 0.1, 0.62); // the screen's centre
const S00_R: f32 = 0.4; // the screen's radius

fn s00_knob(p: vec3<f32>, c: vec3<f32>, r: f32, a: f32) -> f32 {
    var q = p - c;
    q = vec3<f32>(rot2(a) * q.xy, q.z);
    let body = sd_cyl(q.xzy - vec3<f32>(0.0, 0.03, 0.0), r, 0.03);
    let mark = sd_box(q - vec3<f32>(0.0, r * 0.6, 0.065), vec3<f32>(0.008, r * 0.35, 0.006));
    return min(body, mark);
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    // the bench
    // a dark wooden bench top, ending in the dark
    var res = U2(sd_rbox(p - vec3<f32>(0.0, -0.67, 0.2), vec3<f32>(1.8, 0.05, 1.1), 0.02), 2.0);
    let bound = sd_box(p - vec3<f32>(0.0, 0.0, 0.05), vec3<f32>(0.95, 0.68, 0.72));
    if (bound > res.x) { return res; }
    // the case: black enamel, its front set back round the screen
    var cs = sd_rbox(p - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(0.85, 0.6, 0.6), 0.05);
    let recess = sd_cyl((p - S00_SC - vec3<f32>(0.0, 0.0, 0.05)).xzy, S00_R + 0.03, 0.08);
    cs = max(cs, -recess);
    res = un(res, U2(cs, 2.0));
    // feet
    let fx = vec3<f32>(abs(p.x) - 0.7, p.y + 0.6, abs(p.z) - 0.45);
    res = un(res, U2(sd_cyl(fx, 0.06, 0.03), 6.0));
    // the screen: a slightly bulged dark glass behind a chrome bezel
    let sp = p - S00_SC;
    let glass = max(length(sp - vec3<f32>(0.0, 0.0, -1.6)) - 1.62, sd_cyl(sp.xzy, S00_R + 0.02, 0.2));
    res = un(res, U2(glass, 2.0));
    let bez = length(vec2<f32>(length(sp.xy) - S00_R - 0.035, sp.z + 0.005)) - 0.022;
    res = un(res, U2(bez, 7.0));
    // the panel: four knobs, two switches, a brass name plate
    let k = 0.06;
    res = un(res, U2(s00_knob(p, vec3<f32>(0.42, 0.33, 0.6), k, V0().x * 0.004), 7.0));
    res = un(res, U2(s00_knob(p, vec3<f32>(0.66, 0.33, 0.6), k, V1().x * 0.004), 7.0));
    res = un(res, U2(s00_knob(p, vec3<f32>(0.42, 0.05, 0.6), k * 0.8, 1.0), 1.0));
    res = un(res, U2(s00_knob(p, vec3<f32>(0.66, 0.05, 0.6), k * 0.8, -0.7), 1.0));
    let sw = vec3<f32>(abs(p.x - 0.54) - 0.12, p.y + 0.2, p.z - 0.6);
    res = un(res, U2(sd_capsule(sw, vec3<f32>(0.0), vec3<f32>(0.0, 0.05, 0.06), 0.012), 7.0));
    res = un(res, U2(sd_box(p - vec3<f32>(0.54, -0.42, 0.6), vec3<f32>(0.18, 0.04, 0.008)), 1.0));
    // the two input jacks, red and black
    res = un(res, U2(sd_cyl((p - vec3<f32>(-0.55, -0.45, 0.6)).xzy, 0.03, 0.03), 3.0));
    res = un(res, U2(sd_cyl((p - vec3<f32>(0.05, -0.45, 0.6)).xzy, 0.03, 0.03), 7.0));
    // the handle on top
    let hp = vec3<f32>(abs(p.x) - 0.55, p.y - 0.6, p.z);
    res = un(res, U2(sd_capsule(vec3<f32>(hp.x, hp.y, p.z), vec3<f32>(0.0, 0.0, -0.2), vec3<f32>(0.0, 0.0, 0.2), 0.025), 7.0));
    return res;
}

fn look_00() -> Look {
    let x = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let k = x * x * (3.0 - 2.0 * x);
    let eye = mix(vec3<f32>(1.9, 0.9, 3.6), S00_SC + vec3<f32>(0.04, 0.0, 0.62), k);
    let at = mix(vec3<f32>(0.0, -0.05, 0.0), S00_SC, k);
    var l = look_default(eye, at);
    l.fov = mix(0.9, 1.05, k);
    l.top = vec3<f32>(0.02, 0.025, 0.03);
    l.bottom = vec3<f32>(0.004);
    l.key = normalize(vec3<f32>(-0.6, 0.8, 0.5));
    l.key_col = vec3<f32>(0.32, 0.32, 0.36);
    return l;
}

// The squared distance from p to segment a-b.
fn s00_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-8), 0.0, 1.0);
    let d = pa - ba * h;
    return dot(d, d);
}

// The screen at uv (units of the screen radius): the graticule and the beam.
fn s00_screen(uv: vec2<f32>) -> vec3<f32> {
    let v0 = V0();
    let v1 = V1();
    let green = vec3<f32>(0.25, 1.0, 0.35);
    var c = vec3<f32>(0.004, 0.02, 0.008);
    // the graticule: an 8x8 grid with ticks on the axes
    let g = abs(fract(uv * 4.0 + 0.5) - 0.5) / 4.0;
    let lw = 0.007;
    var grid = smoothstep(lw, 0.0, min(g.x, g.y)) * 0.35;
    let ax = min(abs(uv.x), abs(uv.y));
    let tk = abs(fract(uv * 20.0 + 0.5) - 0.5) / 20.0;
    grid += smoothstep(lw, 0.0, ax) * 0.3 + smoothstep(0.02, 0.0, ax) * smoothstep(lw, 0.0, min(tk.x, tk.y)) * 0.3;
    c += vec3<f32>(0.08, 0.2, 0.12) * grid;
    // the beam, traced back over K cycles of v0
    let K = 5.0;
    let N = 360;
    let r0 = 0.82 * clamp(v0.y / 0.6, 0.0, 1.25);
    let r1 = 0.82 * clamp(v1.y / 0.6, 0.0, 1.25);
    let ratio = select(0.0, v1.x / v0.x, v0.x > 1.0);
    let d0 = -TAU * K / f32(N);
    let d1 = d0 * ratio;
    let a0 = TAU * fract(v0.z);
    let a1 = TAU * fract(v1.z);
    // incremental rotation: one sin/cos pair each, then multiply
    var z0 = vec2<f32>(cos(a0), sin(a0));
    var z1 = vec2<f32>(cos(a1), sin(a1));
    let s0 = vec2<f32>(cos(d0), sin(d0));
    let s1 = vec2<f32>(cos(d1), sin(d1));
    var prev = vec2<f32>(z0.y * r0, z1.y * r1);
    let head = prev;
    var best = 1e9;
    var glow = 0.0;
    for (var i = 1; i <= N; i++) {
        z0 = vec2<f32>(z0.x * s0.x - z0.y * s0.y, z0.x * s0.y + z0.y * s0.x);
        z1 = vec2<f32>(z1.x * s1.x - z1.y * s1.y, z1.x * s1.y + z1.y * s1.x);
        let q = vec2<f32>(z0.y * r0, z1.y * r1);
        let d2 = s00_seg(uv, prev, q);
        // the phosphor fades behind the beam
        let age = f32(i) / f32(N);
        let w = 0.55 + 0.45 * exp(-age * 3.0);
        best = min(best, d2 / (w * w));
        prev = q;
    }
    let d = sqrt(best);
    let core = exp(-d * d / (0.006 * 0.006));
    let halo = exp(-d / 0.045) * 0.35;
    c += green * (core * 2.6 + halo);
    c += vec3<f32>(0.7, 1.0, 0.75) * core * 0.8;
    // the beam's head, brightest
    let hd = length(uv - head);
    c += vec3<f32>(0.8, 1.0, 0.8) * exp(-hd * hd / 0.0004) * 2.0;
    // vignette at the tube's edge
    c *= smoothstep(1.02, 0.85, length(uv));
    return c;
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // the screen plane z = S00_SC.z (the glass bulges a little in front)
    if (rd.z > -1e-4) { return vec4<f32>(0.0); }
    let tp = (S00_SC.z - ro.z) / rd.z;
    let p = ro + rd * tp;
    let uv = (p.xy - S00_SC.xy) / S00_R;
    var col = vec3<f32>(0.0);
    let r = length(uv);
    if (r < 1.0 && tmax > tp - 0.06) {
        col = s00_screen(uv);
    }
    // the tube's green light, a faint bloom in the air before it
    let w = S00_SC - ro;
    let tc = clamp(dot(w, rd), 0.0, tmax);
    let dc = length(ro + rd * tc - S00_SC);
    col += vec3<f32>(0.05, 0.22, 0.08) * exp(-dc * 6.0) * 0.25 * clamp(V0().y + V1().y, 0.0, 1.0);
    return vec4<f32>(col, 0.0);
}
