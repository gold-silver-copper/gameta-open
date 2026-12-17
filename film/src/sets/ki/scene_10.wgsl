// Scene 10 (diffusion): a denoising network (sim/s10.rs, on the GPU)
// learns 4096 pictures of machines from fresh weights, then draws 64 new
// ones out of static. A wall of 8x8 LED panels, 32x32 LEDs each, over a
// black mirror floor; the loss's history traced in light beneath it.
// Training: each panel is the network's guess at one picture through the
// noise, sharpening as the loss falls. Sampling: every panel is static,
// clearing step by step into a machine (DDIM). Then the camera flies to the
// one the GPU chose (the crispest of those farthest from anything they were
// shown) and watches it form again from the same static, huge; and out of
// the wall beside it comes the nearest picture it ever saw: not the same.
// gstate: the panels (64 x 3072, x_t or the guesses), the nearest picture,
// the loss history (256), then [loss, chosen, its distance, ...].

const K10_D: i32 = 3072;
const K10_NN: i32 = 196608;
const K10_HIST: i32 = 199680;
const K10_MISC: i32 = 200192;
const K10_PITCH: f32 = 1.14;
const K10_C: vec3<f32> = vec3<f32>(0.0, 5.7, 0.0); // the wall's centre
const K10_HALF: f32 = 4.56; // the wall's half width (8 pitches)

fn k10_f() -> f32 { return clamp(T / max(LEN, 1.0), 0.0, 1.0); }
fn k10_ease(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn k10_sel() -> i32 { return clamp(i32(G(K10_MISC + 1) + 0.5), 0, 63); }

// The centre of panel s (row 0 at the top).
fn k10_panel(s: i32) -> vec3<f32> {
    let c = vec2<f32>(f32(s % 8), f32(s / 8)) - 3.5;
    return K10_C + vec3<f32>(c.x * K10_PITCH, -c.y * K10_PITCH, 0.0);
}

// How far out of the wall the nearest training picture has come (0..1).
fn k10_out() -> f32 { return k10_ease(0.875, 0.92, k10_f()) * step(0.5, G(K10_MISC + 5)); }
// Its panel's centre: out of the wall, right of the chosen one.
fn k10_nnpos() -> vec3<f32> {
    let o = k10_out();
    return k10_panel(k10_sel()) + vec3<f32>(K10_PITCH * mix(1.0, 1.08, o), 0.0, 0.62 * o);
}

fn look_10() -> Look {
    let f = k10_f();
    let ps = k10_panel(k10_sel());
    // training: low on the left, drifting right along the wall
    let a = k10_ease(0.0, 0.42, f);
    var eye = mix(vec3<f32>(-7.2, 2.0, 5.6), vec3<f32>(-2.6, 3.6, 9.6), a);
    var at = mix(vec3<f32>(-1.2, 4.6, 0.0), vec3<f32>(0.4, 5.2, 0.0), a);
    // the grid: back to see all 64
    let w = k10_ease(0.38, 0.6, f);
    eye = mix(eye, vec3<f32>(0.9, 5.2, 13.2 + 1.0 * f), w);
    at = mix(at, K10_C + vec3<f32>(0.0, -0.4, 0.0), w);
    // the chosen one, close; at the reveal, back a little to see both
    let c = k10_ease(0.645, 0.71, f);
    let push = k10_ease(0.71, 0.875, f);
    let r = k10_ease(0.875, 0.95, f);
    let ce = mix(ps + vec3<f32>(-0.4, -0.05, 1.7 - 0.3 * push), ps + vec3<f32>(0.6, -0.12, 2.75), r) + vec3<f32>(0.03 * sin(T * 0.5), 0.02 * sin(T * 0.37), 0.0);
    let ca = mix(ps + vec3<f32>(-0.33, 0.0, 0.0), ps + vec3<f32>(0.62, 0.0, 0.25), r);
    eye = mix(eye, ce, c);
    at = mix(at, ca, c);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.top = vec3<f32>(0.006, 0.008, 0.016);
    l.bottom = vec3<f32>(0.0, 0.0, 0.002);
    l.key_col = vec3<f32>(0.0);
    return focus(l, 0.0, 0.5 * c);
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    // the wall's slab and the floor (for the focus; vol_10 draws them)
    var d = sd_box(p - (K10_C - vec3<f32>(0.0, 0.0, 0.08)), vec3<f32>(K10_HALF + 0.1, K10_HALF + 0.1, 0.08));
    d = min(d, p.y);
    if (k10_out() > 0.0) {
        d = min(d, sd_box(p - k10_nnpos() + vec3<f32>(0.0, 0.0, 0.03), vec3<f32>(0.53, 0.53, 0.03)));
    }
    return U2(d, 2.0);
}

fn k10_px(base: i32, x: i32, y: i32) -> vec3<f32> {
    let i = base + (clamp(y, 0, 31) * 32 + clamp(x, 0, 31)) * 3;
    return clamp(vec3<f32>(G(i), G(i + 1), G(i + 2)) * 0.5 + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
}

// One LED panel's light at l (-0.5..0.5 across it), its picture at base,
// seen with a pixel `ratio` LEDs wide.
fn k10_leds(base: i32, l: vec2<f32>, ratio: f32) -> vec3<f32> {
    let uv = vec2<f32>(l.x + 0.5, 0.5 - l.y) * 32.0;
    let c = k10_px(base, i32(floor(uv.x)), i32(floor(uv.y)));
    // each LED a rounded lit square in a dark seam, fading to its mean far off
    let fr = abs(fract(uv) - 0.5);
    let led = smoothstep(0.5, 0.34, length(max(fr - 0.22, vec2<f32>(0.0))) + max(fr.x, fr.y) * 0.5);
    let m = mix(led, 0.62, smoothstep(0.3, 0.9, ratio));
    return c * c * 1.9 * m + c * 0.04;
}

// The wall's light along a ray: rgb and the distance to it (-1: missed).
fn k10_wall(ro: vec3<f32>, rd: vec3<f32>, foot: f32) -> vec4<f32> {
    if (abs(rd.z) < 1e-4) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let t = (K10_C.z - ro.z) / rd.z;
    if (t <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let p = ro + rd * t;
    let f = k10_f();
    let ev = M().w;
    let phase = M1().x;
    // the loss's history beneath the wall: log loss, a trace of light
    let lb = K10_C.y - K10_HALF;
    if (p.y < lb && p.y > lb - 1.05 && abs(p.x) < K10_HALF) {
        let x = (p.x + K10_HALF) / (2.0 * K10_HALF) * 255.0;
        let seen = select(M1().y * 255.0, 255.0, phase > 0.5);
        let i0 = i32(floor(x));
        let v0 = log2(max(G(K10_HIST + i0), 1e-3));
        let v1 = log2(max(G(K10_HIST + min(i0 + 1, 255)), 1e-3));
        let ly = lb - 0.95 + 0.8 * clamp((mix(v0, v1, fract(x)) + 4.6) / 3.0, 0.0, 1.0);
        let wd = max(0.012, t * foot * 1.2);
        var col = vec3<f32>(0.0);
        if (x <= seen) {
            let glow = exp(-pow((p.y - ly) / wd, 2.0)) + 0.25 * exp(-abs(p.y - ly) / (wd * 6.0));
            col = vec3<f32>(1.0, 0.55, 0.18) * glow * 1.6;
            // the fill under it, faint
            col += vec3<f32>(0.5, 0.25, 0.08) * 0.06 * step(p.y, ly) * smoothstep(lb - 1.05, ly, p.y);
            // the head of the trace, bright while it learns
            col += vec3<f32>(1.0, 0.8, 0.5) * exp(-length(vec2<f32>((x - seen) * 0.02, (p.y - ly) / wd))) * 2.0 * step(phase, 0.5);
        }
        // the axis
        col += vec3<f32>(0.12, 0.16, 0.24) * exp(-pow((p.y - (lb - 0.97)) / wd, 2.0));
        return vec4<f32>(col, -1.0);
    }
    let q = (p.xy - K10_C.xy) / K10_PITCH + 4.0;
    if (q.x < 0.0 || q.y < 0.0 || q.x >= 8.0 || q.y >= 8.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let cell = vec2<i32>(floor(q));
    let s = (7 - cell.y) * 8 + cell.x;
    let l = (fract(q) - 0.5) * K10_PITCH; // -0.57..0.57 in the panel
    let sel = k10_sel();
    let chosen = s == sel && G(K10_MISC + 5) > 0.5;
    var col = vec3<f32>(0.0);
    let edge = max(abs(l.x), abs(l.y));
    if (edge < 0.5) {
        col = k10_leds(s * K10_D, l, t * foot * 32.0);
        // while it learns, the guesses glow dimmer; a flash as each run lands
        col *= mix(0.75, 1.0, step(0.5, phase)) * (1.0 + 0.6 * ev);
        // the rest dim while the camera holds the chosen one
        if (!chosen) { col *= 1.0 - 0.55 * k10_ease(0.66, 0.72, f); }
    } else {
        // the frame: steel blue, the chosen one's white-hot in the close-up
        let fr = smoothstep(0.014, 0.0, abs(edge - 0.52));
        var fc = vec3<f32>(0.1, 0.14, 0.22);
        if (chosen) { fc = mix(fc, vec3<f32>(0.9, 0.95, 1.2), k10_ease(0.64, 0.7, f)); }
        col = fc * fr;
    }
    return vec4<f32>(col, t);
}

// The nearest training picture's panel, out of the wall: rgb, distance.
fn k10_nnpanel(ro: vec3<f32>, rd: vec3<f32>, foot: f32) -> vec4<f32> {
    let o = k10_out();
    if (o <= 0.0 || abs(rd.z) < 1e-4) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let c = k10_nnpos();
    let t = (c.z - ro.z) / rd.z;
    if (t <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let l = (ro + rd * t).xy - c.xy;
    let edge = max(abs(l.x), abs(l.y));
    if (edge > 0.54) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    if (edge < 0.5) {
        // it lights from the top down as it comes out
        let on = smoothstep(0.5 - o * 1.2, 0.6 - o * 1.2, -l.y + 0.1);
        return vec4<f32>(k10_leds(K10_NN, l, t * foot * 32.0) * mix(1.0, on, step(o, 0.999)), t);
    }
    // the frame: amber, the training set's colour (the loss's trace)
    return vec4<f32>(vec3<f32>(1.0, 0.55, 0.18) * 1.4 * smoothstep(0.02, 0.0, abs(edge - 0.52)), t);
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let foot = 2.0 * tan(0.45) / u.res.y;
    // its own night
    var col = mix(vec3<f32>(0.0, 0.0, 0.002), vec3<f32>(0.008, 0.011, 0.022), smoothstep(-0.2, 0.8, rd.y));
    var tm = 1e4;
    let w = k10_wall(ro, rd, foot);
    col += w.rgb;
    if (w.w > 0.0) { tm = w.w; col = w.rgb; }
    let n = k10_nnpanel(ro, rd, foot);
    if (n.w > 0.0 && n.w < tm) { tm = n.w; col = n.rgb; }
    // the black mirror floor: the wall in it, and a faint grid
    if (rd.y < 0.0) {
        let tf = -ro.y / rd.y;
        if (tf > 0.0 && tf < tm) {
            let p = ro + rd * tf;
            let rr = reflect(rd, vec3<f32>(0.0, 1.0, 0.0));
            let r = k10_wall(p, rr, foot);
            var rc = r.rgb;
            let rn = k10_nnpanel(p, rr, foot);
            if (rn.w > 0.0 && (r.w < 0.0 || rn.w < r.w)) { rc = rn.rgb; }
            let fres = 0.12 + 0.3 * pow(1.0 - abs(rd.y), 4.0);
            col = rc * fres + vec3<f32>(0.002, 0.003, 0.005);
            let g = abs(fract(p.xz * 1.0 / K10_PITCH) - 0.5);
            col += vec3<f32>(0.02, 0.035, 0.06) * smoothstep(0.485, 0.5, max(g.x, g.y)) * exp(-tf * 0.08);
            tm = tf;
        }
    }
    // the film's constellation, behind the wall, nearly whole
    let b = brain(ro, rd, tm, K10_C + vec3<f32>(0.0, 0.3, -6.5), 6.6, 10.0 / 11.0, M().w);
    col += b.rgb * 0.7;
    return vec4<f32>(col, 1.0);
}
