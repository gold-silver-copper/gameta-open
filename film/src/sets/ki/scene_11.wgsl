// Scene 11 (finale): life, and the brain it lives in. LENIA with Orbium's
// published rule runs on a 512x512 torus on the GPU (sim/s11.rs): a shoal
// of 72 Orbia migrates across a square world, four strays swim against it,
// and where they meet one eats the other or both die. gstate holds the field at 0 and, at 2N, the growth
// G(K*A) each cell got in the last step: where it grows (the creatures'
// leading edges, gold) and where it fades (their trailing edges, violet).
//
// That world is tiny: 0.12 wide, lying on the crown of the film's brain
// (radius 3), on its first-born neuron. The camera starts low among the
// creatures, the other neurons standing as stars on their horizon; then it
// pulls back a factor of three hundred, the world shrinking until it is one
// neuron of the great brain, fully grown. As it goes the brain relights in
// the order it grew over the film, crown to base, each neuron in the colour
// of the scene it was born in, its synapses after it. dt eases to nothing,
// the camera and the sparks stop: all of it is still on the last downbeat.

const K11_N: i32 = 512;
const K11_NN: i32 = 262144;
const K11_S: f32 = 0.06; // the world's half width
const K11_RB: f32 = 3.0; // the brain's radius
const K11_CB: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);

fn k11_f() -> f32 { return clamp(T / max(LEN, 1.0), 0.0, 1.0); }

// The brain's neuron i (of 128, grown), where gstate.wgsl's brain() puts it.
fn k11_neuron(i: i32) -> vec3<f32> {
    let fi = f32(i);
    let y = 1.0 - 2.0 * (fi + 0.5) / 128.0;
    let rr = sqrt(max(1.0 - y * y, 0.0));
    let a = fi * 2.39996;
    return K11_CB + vec3<f32>(rr * cos(a), y, rr * sin(a)) * K11_RB * (0.85 + 0.15 * hash(vec3<f32>(fi, 1.0, 2.0)));
}

// The world's centre: on neuron 0, the brain's first.
fn k11_home() -> vec3<f32> { return k11_neuron(0); }

// The pull-back 0..1 (eased at both ends).
fn k11_zoom() -> f32 {
    let x = smoothstep(0.46, 0.88, k11_f());
    return x * x * (3.0 - 2.0 * x);
}

// The migration's heading on the world (cells x, y -> world x, z).
const K11_GO: vec3<f32> = vec3<f32>(0.980067, 0.0, 0.198669);

// The camera: low among the creatures at first, drifting with the shoal at
// half its pace; then the pull-back, its distance growing exponentially (a
// factor of ~300) while it climbs to look straight down on the world, so
// it never brushes another neuron, and settles at last a little above the
// brain, the world-neuron on its crown. The anchor slides from the world
// to the brain in proportion to the distance. All of it stops at the end.
fn look_11() -> Look {
    let f = k11_f();
    let q = k11_zoom();
    let h = k11_home() + K11_GO * (0.0022 * LEN * min(f, 0.5));
    let d0 = K11_S * 0.4;
    let d1 = 11.5;
    let dist = d0 * exp(q * log(d1 / d0));
    let az = 2.2 + 0.7 * sin(min(f / 0.95, 1.0) * PI * 0.5);
    let el = mix(0.4, 0.42, q) + 0.08 * smoothstep(0.0, 0.42, f) * (1.0 - q) + 0.85 * pow(sin(PI * min(q * 1.15, 1.0)), 1.5);
    let dir = vec3<f32>(cos(el) * sin(az), sin(el), cos(el) * cos(az));
    let w = clamp((dist - d0) / (d1 - d0), 0.0, 1.0);
    let anchor = mix(h, K11_CB + vec3<f32>(0.0, 0.3, 0.0), w);
    let eye = anchor + dir * dist;
    // the subject right of centre: the caption has the lower left
    let side = normalize(vec3<f32>(cos(az), 0.0, -sin(az)));
    let at = anchor - side * dist * mix(0.16, 0.2, q) - vec3<f32>(0.0, dist * 0.06, 0.0) * (1.0 - q);
    var l = look_default(eye, at);
    l.fov = mix(0.9, 0.85, q);
    l.top = vec3<f32>(0.004, 0.006, 0.014);
    l.bottom = vec3<f32>(0.001, 0.001, 0.003);
    l.key_col = vec3<f32>(0.0);
    // close, the world is a miniature: shallow focus, opening as it recedes
    return focus(l, 0.0, 0.35 * (1.0 - smoothstep(0.0, 0.3, q)));
}

// The world as a thin slab, so the focus knows how far it is (vol_11 draws it).
fn map_11(p: vec3<f32>) -> vec2<f32> {
    let h = k11_home();
    return U2(sd_box(p - h + vec3<f32>(0.0, K11_S * 0.02, 0.0), vec3<f32>(K11_S, K11_S * 0.02, K11_S)), 2.0);
}

// Where the newest field lies (0 or N: the GPU steps back and forth).
fn k11_new() -> i32 { return i32(G(3 * K11_NN)); }

fn k11_cell(off: i32, x: i32, y: i32) -> f32 {
    let q = (vec2<i32>(x, y) % K11_N + K11_N) % K11_N;
    return G(off + q.y * K11_N + q.x);
}
// A field (off: 0 the life, 2N its growth) at cell coordinates g, bilinear.
fn k11_at(off: i32, g0: vec2<f32>) -> f32 {
    let g = g0 - 0.5;
    let i = vec2<i32>(floor(g));
    let fr = fract(g);
    let a = k11_cell(off, i.x, i.y);
    let b = k11_cell(off, i.x + 1, i.y);
    let c = k11_cell(off, i.x, i.y + 1);
    let d = k11_cell(off, i.x + 1, i.y + 1);
    return mix(mix(a, b, fr.x), mix(c, d, fr.x), fr.y);
}

// The colour of a cell of life v growing at g: the body a cold
// bioluminescent cyan to a white-hot core, its growing edge gold, its
// fading edge violet.
fn k11_life(v: f32, g: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    c = mix(c, vec3<f32>(0.0, 0.07, 0.12), smoothstep(0.0, 0.12, v));
    c = mix(c, vec3<f32>(0.02, 0.4, 0.55), smoothstep(0.12, 0.45, v));
    c = mix(c, vec3<f32>(0.12, 0.65, 0.85), smoothstep(0.45, 0.85, v));
    c = mix(c, vec3<f32>(1.5, 1.3, 1.0), smoothstep(0.93, 1.0, v));
    let live = smoothstep(0.01, 0.15, v);
    c += vec3<f32>(1.8, 0.85, 0.12) * smoothstep(0.05, 0.6, g) * live;
    c += vec3<f32>(0.6, 0.1, 1.0) * smoothstep(0.05, 0.6, -g) * live * 0.7;
    return c;
}

// The scene a neuron was born in (0..10): brain() grows 8 + 120 x grow.
fn k11_born(i: i32) -> f32 { return clamp(ceil((f32(i) - 7.5) / 120.0 * 11.0), 0.0, 10.0); }
fn k11_hue(s: f32) -> vec3<f32> {
    let h = fract(s / 11.0 * 0.85 + 0.52);
    let c = clamp(abs(fract(h + vec3<f32>(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
    return mix(vec3<f32>(0.6, 0.8, 1.0), c, 0.85);
}

// The ray's nearest distance to the segment a-b (only in front, before tmax),
// and where along it.
fn k11_seg(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let ba = b - a;
    let oa = ro - a;
    let d = dot(rd, ba);
    let e = dot(ba, ba);
    let den = max(e - d * d, 1e-5);
    let s = clamp((dot(oa, ba) - d * dot(oa, rd)) / den, 0.0, 1.0);
    let p = a + ba * s;
    let t = clamp(dot(p - ro, rd), 0.0, tmax);
    return vec2<f32>(length(ro + rd * t - p), s);
}

// When neuron i relights: the brain's growth replayed, crown to base.
fn k11_lit_at(i: i32) -> f32 { return mix(0.6, 0.85, f32(i) / 127.0); }

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let f = k11_f();
    let q = k11_zoom();
    let h = k11_home();
    var col = vec3<f32>(0.0);
    var tm = tmax;
    var hit = false;
    // the world: the plane through its centre, inside the square
    if (rd.y < 0.0 && ro.y > h.y) {
        let tp = (h.y - ro.y) / rd.y;
        let p = ro + rd * tp;
        let w = (p.xz - h.xz) / K11_S; // -1..1
        if (max(abs(w.x), abs(w.y)) < 1.0) {
            hit = true;
            tm = tp;
            let g = (w * 0.5 + 0.5) * f32(K11_N);
            let o = k11_new();
            let v = k11_at(o, g);
            let gr = k11_at(2 * K11_NN, g);
            let vx = k11_at(o, g + vec2<f32>(1.0, 0.0)) - k11_at(o, g - vec2<f32>(1.0, 0.0));
            let vz = k11_at(o, g + vec2<f32>(0.0, 1.0)) - k11_at(o, g - vec2<f32>(0.0, 1.0));
            // relief: life as a glassy landscape, lit from above
            let n = normalize(vec3<f32>(-vx * 2.2, 1.0, -vz * 2.2));
            let key = normalize(vec3<f32>(-0.4, 0.8, -0.45));
            let dif = max(dot(n, key), 0.0);
            let spec = pow(max(dot(reflect(rd, n), key), 0.0), 40.0);
            let fres = pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
            let body = k11_life(v, gr);
            col = body * (0.2 + 0.65 * dif);
            col += vec3<f32>(0.7, 0.85, 1.0) * spec * smoothstep(0.03, 0.3, v) * 0.9;
            col += vec3<f32>(0.08, 0.14, 0.3) * fres * smoothstep(0.02, 0.2, v);
            // the floor between them: dark glass and the lattice of cells,
            // drawn where a cell is wider than a few pixels
            let px = tp * 2.0 * tan(0.45) / u.res.y;
            let cellw = 2.0 * K11_S / f32(K11_N);
            let lat = abs(fract(g) - 0.5);
            let lines = smoothstep(0.42, 0.5, max(lat.x, lat.y)) * smoothstep(2.0, 6.0, cellw / px);
            let ten = abs(fract(g / 32.0) - 0.5);
            let major = smoothstep(0.485, 0.5, max(ten.x, ten.y)) * smoothstep(0.3, 1.5, cellw * 32.0 / px * 0.1);
            let empty = 1.0 - smoothstep(0.0, 0.12, v);
            col += (vec3<f32>(0.008, 0.02, 0.04) * lines + vec3<f32>(0.01, 0.025, 0.05) * major + vec3<f32>(0.002, 0.004, 0.009)) * empty;
            // the world's edge: a fine line of light
            let edge = 1.0 - max(abs(w.x), abs(w.y));
            col += vec3<f32>(0.25, 0.5, 1.0) * smoothstep(px * 2.5 / K11_S, 0.0, edge) * 1.5;
        }
    }
    // the brain: fully grown, lit by the life's pulse
    let b = brain(ro, rd, tm, K11_CB, K11_RB, 1.0, M().w);
    // neuron 0 is the world itself: take brain()'s glow of it out while the
    // camera is close (it would fill the frame), and give it back as the
    // world recedes into a point
    var host = vec3<f32>(0.0);
    {
        let oc = ro - K11_CB;
        let bb = dot(oc, rd);
        let hh = bb * bb - dot(oc, oc) + K11_RB * K11_RB * 1.2;
        if (hh > 0.0) {
            let sh = sqrt(hh);
            let t0 = max(-bb - sh, 0.0);
            let t1 = min(-bb + sh, tm);
            let tp = clamp(dot(h - ro, rd), t0, t1);
            let d = length(ro + rd * tp - h);
            let fire = 0.4 + 0.6 * M().w * step(0.6, hash(vec3<f32>(0.0, floor(B), 3.0)));
            host = vec3<f32>(0.5, 0.8, 1.0) * fire * 0.0009 / (d * d + 0.0006);
        }
    }
    let far = smoothstep(0.45, 0.75, q);
    var glow = b.rgb - host * (1.0 - far);
    // the brain relit in the order it grew, each neuron in its scene's
    // colour, and its synapses (to its Fibonacci neighbours) after it
    let reveal = smoothstep(0.58, 0.66, f);
    if (reveal > 0.0) {
        let oc = ro - K11_CB;
        let bb = dot(oc, rd);
        let hh = bb * bb - dot(oc, oc) + K11_RB * K11_RB * 1.3;
        if (hh > 0.0) {
            let still = 1.0 - smoothstep(0.86, 0.95, f);
            for (var i = 0; i < 128; i++) {
                let at = k11_lit_at(i);
                if (f < at) { break; }
                let p = k11_neuron(i);
                let age = f - at;
                let hue = k11_hue(k11_born(i));
                let flash = exp(-age * 40.0);
                let tp = clamp(dot(p - ro, rd), 0.0, tm);
                let d = length(ro + rd * tp - p);
                // (neuron 0 is the world itself: its light comes as it recedes)
                let near = smoothstep(0.1, 0.8, length(p - ro)) * select(1.0, far, i == 0);
                glow += hue * (0.9 + 6.0 * flash) * 0.0011 / (d * d + 0.0009) * near;
                for (var k = 0; k < 2; k++) {
                    let j = i + select(13, 21, k == 1);
                    if (j >= 128) { continue; }
                    let grow = smoothstep(0.0, 0.035, age);
                    if (grow <= 0.0) { continue; }
                    let qn = k11_neuron(j);
                    let ds = k11_seg(ro, rd, tm, p, qn);
                    if (ds.y > grow) { continue; }
                    let wv = 0.0001 / (ds.x * ds.x + 0.0002);
                    let ph = fract(B * 0.5 + hash(vec3<f32>(f32(i), f32(k), 5.0)));
                    let spark = smoothstep(0.07, 0.0, abs(ds.y - ph)) * still;
                    let front = smoothstep(0.08, 0.0, abs(ds.y - grow)) * (1.0 - smoothstep(0.03, 0.05, age));
                    glow += mix(vec3<f32>(0.35, 0.6, 1.0), hue, 0.5) * wv * (0.45 + 2.5 * spark + 3.0 * front) * reveal;
                }
            }
        }
    }
    // the brain comes into view as the camera leaves the world
    col += max(glow, vec3<f32>(0.0)) * smoothstep(0.42, 0.68, q);
    // the world's own light, a neuron's glow once it is a point
    if (!hit) {
        let tp = max(dot(h - ro, rd), 0.0);
        let d = length(ro + rd * tp - h);
        let beat = 1.0 + 0.8 * M().w;
        col += vec3<f32>(1.0, 0.8, 0.45) * far * beat * 0.0022 / (d * d + 0.0006);
    }
    return vec4<f32>(col, select(0.0, 1.0, hit));
}
