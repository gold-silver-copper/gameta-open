// The films' picture after the march: the resolve (temporal anti-aliasing
// and the scale up) and the finish (focus, bloom, the readout).

struct P {
    // The picture's size and the part of the march texture drawn this frame.
    out: vec2<f32>,
    src: vec2<f32>,
    // This frame's jitter (march pixels), and how much of the new frame
    // the history takes (1: a fresh start).
    jit: vec2<f32>,
    fresh: f32,
    // The widest blur, in picture pixels.
    dof: f32,
    // How much the readout shows (0..1), the sparkline's points, the bar.
    readout: f32,
    spark_n: f32,
    pad: vec2<f32>,
    // The readout's three rows of twelve glyphs: seven-segment masks (bits
    // 0..6 a..g), bit 7 a point after, bit 8 a dim label.
    glyph: array<vec4<u32>, 9>,
    // The recent loss, 0..1 of its range, oldest first.
    spark: array<vec4<f32>, 16>,
};
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var hist: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }

// ---------- the resolve ----------

fn ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.25 * c.r + 0.5 * c.g + 0.25 * c.b, 0.5 * c.r - 0.5 * c.b, -0.25 * c.r + 0.5 * c.g - 0.25 * c.b);
}
fn rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

// The march at `x` (march pixels, unjittered), kept inside what was drawn.
fn cur(x: vec2<f32>) -> vec4<f32> {
    let dims = vec2<f32>(textureDimensions(pic));
    let c = clamp(x, vec2<f32>(0.5), p.src - 0.5);
    return textureSampleLevel(pic, smp, c / dims, 0.0);
}

@fragment
fn resolve(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let x = frag.xy * p.src / p.out - p.jit;
    let c = cur(x);
    // The history may only be what the new frame round this pixel could
    // be (its mean give or take a deviation, in luma and chroma): what
    // moved does not leave a ghost.
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var lo = c;
    var hi = c;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let s = cur(x + vec2<f32>(f32(i), f32(j)));
            let y = ycocg(s.rgb);
            m1 += y;
            m2 += y * y;
            lo = min(lo, s);
            hi = max(hi, s);
        }
    }
    let mean = m1 / 9.0;
    let dev = sqrt(max(m2 / 9.0 - mean * mean, vec3<f32>(0.0)));
    let h0 = textureLoad(hist, vec2<i32>(frag.xy), 0);
    // Inside both the deviation and the neighbourhood's bounds; where the
    // history had to be pulled in far, it was wrong: trust the new frame.
    let h = clamp(vec4<f32>(rgb(clamp(ycocg(h0.rgb), mean - dev, mean + dev)), h0.a), lo, hi);
    let wrong = clamp(length(h0.rgb - h.rgb) * 6.0, 0.0, 1.0);
    return mix(h, c, mix(p.fresh, 1.0, wrong));
}

// ---------- the finish ----------

fn seg(q: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = q - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}

// How much of glyph `g` covers `q` (pixels from its top left; cell h high).
fn glyph(q: vec2<f32>, g: u32, h: f32) -> f32 {
    let w = h * 0.5;
    let k = h * 0.1; // the slant
    let hw = max(0.55, h * 0.045);
    var d = 1e4;
    var a = array<vec4<f32>, 7>(
        vec4<f32>(0.12, 0.0, 0.88, 0.0), vec4<f32>(1.0, 0.08, 1.0, 0.44), vec4<f32>(1.0, 0.56, 1.0, 0.92),
        vec4<f32>(0.12, 1.0, 0.88, 1.0), vec4<f32>(0.0, 0.56, 0.0, 0.92), vec4<f32>(0.0, 0.08, 0.0, 0.44),
        vec4<f32>(0.12, 0.5, 0.88, 0.5));
    for (var i = 0u; i < 7u; i++) {
        if ((g & (1u << i)) != 0u) {
            let s = a[i];
            let p0 = vec2<f32>(s.x * w + (0.5 - s.y) * k, s.y * h);
            let p1 = vec2<f32>(s.z * w + (0.5 - s.w) * k, s.w * h);
            d = min(d, seg(q, p0, p1));
        }
    }
    if ((g & 128u) != 0u) {
        d = min(d, length(q - vec2<f32>(w + h * 0.14 - 0.5 * k, h)) - hw * 0.6);
    }
    return 1.0 - smoothstep(hw - 0.5, hw + 0.5, d);
}

// The readout: loss, accuracy and step, and the loss's recent line, small
// in the top right corner.
fn readout(frag: vec2<f32>) -> vec2<f32> {
    let h = max(9.0, round(p.out.y * 0.017));
    let adv = h * 0.78;
    let line = h * 1.85;
    let o = vec2<f32>(p.out.x - p.out.y * 0.05 - adv * 12.0, p.out.y * 0.115);
    let q = frag - o;
    var ink = 0.0;
    var back = 0.0;
    let r = i32(floor(q.y / line));
    let k = i32(floor(q.x / adv));
    if (q.x >= 0.0 && r >= 0 && r < 3 && k >= 0 && k < 12) {
        let i = r * 12 + k;
        let g = p.glyph[i / 4][i % 4];
        let lq = q - vec2<f32>(f32(k) * adv + h * 0.12, f32(r) * line + h * 0.4);
        ink = glyph(lq, g, h) * select(1.0, 0.45, (g & 256u) != 0u);
    }
    // The sparkline under them: the loss's last seconds, a point at now.
    let sw = adv * 12.0 - h * 0.3;
    let sh = h * 1.4;
    let sq = q - vec2<f32>(h * 0.12, line * 3.0 + h * 0.4);
    let n = i32(p.spark_n);
    if (n >= 2 && sq.x > -2.0 && sq.x < sw + 2.0 && sq.y > -2.0 && sq.y < sh + 2.0) {
        let f = clamp(sq.x / sw, 0.0, 1.0) * f32(n - 1);
        let j0 = clamp(i32(floor(f)) - 1, 0, n - 2);
        var d = 1e4;
        for (var j = j0; j < min(j0 + 3, n - 1); j++) {
            let a = vec2<f32>(f32(j) / f32(n - 1) * sw, (1.0 - p.spark[j / 4][j % 4]) * sh);
            let b = vec2<f32>(f32(j + 1) / f32(n - 1) * sw, (1.0 - p.spark[(j + 1) / 4][(j + 1) % 4]) * sh);
            d = min(d, seg(sq, a, b));
        }
        let last = vec2<f32>(sw, (1.0 - p.spark[(n - 1) / 4][(n - 1) % 4]) * sh);
        ink = max(ink, (1.0 - smoothstep(0.2, 1.0, d)) * 0.7);
        ink = max(ink, 1.0 - smoothstep(1.2, 2.2, length(sq - last)));
        // a hairline floor under it
        ink = max(ink, (1.0 - smoothstep(0.0, 0.8, abs(sq.y - sh - 1.5))) * 0.18 * step(0.0, sq.x) * step(sq.x, sw));
    }
    // A faint shade behind it all, for legibility on bright scenes.
    let box = vec2<f32>(adv * 12.0, line * 3.0 + sh + h * 0.4);
    let e = max(max(-q.x, q.x - box.x), max(-q.y, q.y - box.y));
    back = (1.0 - smoothstep(0.0, h * 1.6, e)) * 0.28;
    return vec2<f32>(ink, back) * p.readout;
}

@fragment
fn finish(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(hist));
    let uv = frag.xy / dims;
    let c0 = textureSampleLevel(hist, smp, uv, 0.0);
    var c = c0.rgb;
    // Focus: each tap on a disc counts where its own blur reaches this
    // pixel; what lies behind may not blur over a nearer thing more than
    // that thing is blurred itself.
    let cc = c0.a * 2.0 - 1.0;
    if (p.dof > 0.0) {
        var far = abs(cc);
        for (var i = 0; i < 6; i++) {
            let a = f32(i) * 1.0472;
            far = max(far, abs(textureSampleLevel(hist, smp, uv + vec2<f32>(cos(a), sin(a)) * p.dof / dims, 0.0).a * 2.0 - 1.0));
        }
        if (far > 0.02) {
            var acc = vec4<f32>(c, 1.0);
            for (var i = 1; i < 40; i++) {
                let r = sqrt(f32(i) / 40.0) * p.dof;
                let a = f32(i) * 2.39996;
                let s = textureSampleLevel(hist, smp, uv + vec2<f32>(cos(a), sin(a)) * r / dims, 0.0);
                let sc = s.a * 2.0 - 1.0;
                let reach = select(abs(sc), min(abs(sc), abs(cc) + 0.05), sc > cc) * p.dof;
                let w = smoothstep(r - 1.5, r, reach);
                acc += vec4<f32>(s.rgb, 1.0) * w;
            }
            c = acc.rgb / acc.w;
        }
    }
    // Bloom: what is bright spills a soft glow round itself (two rings of
    // taps, only the light above a knee).
    var glow = vec3<f32>(0.0);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 0.5236;
        for (var r = 1; r <= 2; r++) {
            let o = vec2<f32>(cos(a), sin(a)) * f32(r) * 6.0 / dims;
            let s = textureSampleLevel(hist, smp, uv + o, 0.0).rgb;
            glow += max(s - vec3<f32>(0.6), vec3<f32>(0.0)) / f32(r);
        }
    }
    c += glow * 0.09;
    if (p.readout > 0.0) {
        let r = readout(frag.xy);
        c = mix(c * (1.0 - r.y), vec3<f32>(0.93, 0.95, 0.97), r.x);
    }
    return vec4<f32>(c, 1.0);
}
