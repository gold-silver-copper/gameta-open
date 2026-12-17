// The menu: every shape is one instanced quad. Kinds: 0 rounded panel with
// a glow, 1 a preview image, 2 a 5x7 dot-matrix glyph, 3 the background.

struct U {
    res: vec4<f32>,   // width, height, time, unused
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var thumbs: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;

struct QIn {
    @location(0) rect: vec4<f32>,     // x, y, w, h in pixels
    @location(1) colour: vec4<f32>,
    @location(2) params: vec4<f32>,   // kind, layer / corner radius, glow px, unused
    @location(3) bits: vec2<u32>,
};

struct QOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) px: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) @interpolate(flat) params: vec4<f32>,
    @location(4) @interpolate(flat) bits: vec2<u32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, q: QIn) -> QOut {
    let corner = vec2<f32>(f32((22u >> vi) & 1u), f32((52u >> vi) & 1u));
    let grow = q.params.z;
    let p = q.rect.xy - vec2<f32>(grow) + corner * (q.rect.zw + vec2<f32>(2.0 * grow));
    var o: QOut;
    o.pos = vec4<f32>(p.x / u.res.x * 2.0 - 1.0, 1.0 - p.y / u.res.y * 2.0, 0.0, 1.0);
    o.px = p;
    o.rect = q.rect;
    o.colour = q.colour;
    o.params = q.params;
    o.bits = q.bits;
    return o;
}

fn rbox(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn bit(bits: vec2<u32>, c: i32, r: i32) -> f32 {
    if (c < 0 || c > 4 || r < 0 || r > 6) { return 0.0; }
    let i = u32(r * 5 + c);
    if (i < 32u) { return f32((bits.x >> i) & 1u); }
    return f32((bits.y >> (i - 32u)) & 1u);
}

@fragment
fn fs(in: QOut) -> @location(0) vec4<f32> {
    let kind = i32(in.params.x + 0.5);
    let c = in.rect.xy + in.rect.zw * 0.5;
    let half = in.rect.zw * 0.5;
    if (kind == 3) {
        // Night blue, a slow aurora of meridians, and stars.
        let uv = in.px / u.res.xy;
        let t = u.res.z;
        var col = mix(vec3<f32>(0.010, 0.014, 0.030), vec3<f32>(0.004, 0.006, 0.012), uv.y);
        let lon = (uv.x - 0.5) * 6.0 + t * 0.03;
        let mer = pow(abs(cos(lon * 3.14159)), 160.0) * smoothstep(1.0, 0.2, uv.y) * 0.05;
        col = col + vec3<f32>(0.1, 0.5, 0.7) * mer;
        let cell = floor(in.px / 3.0);
        let h = hash(cell);
        let tw = 0.6 + 0.4 * sin(t * (1.0 + 3.0 * hash(cell + 7.0)) + h * 40.0);
        col = col + vec3<f32>(0.8, 0.85, 1.0) * step(0.9975, h) * tw * 0.8;
        return vec4<f32>(col, 1.0);
    }
    if (kind == 1) {
        let d = rbox(in.px - c, half, in.params.y);
        let mask = 1.0 - smoothstep(-0.5, 0.5, d);
        let uv = (in.px - in.rect.xy) / in.rect.zw;
        let img = textureSampleLevel(thumbs, smp, uv, i32(in.params.w + 0.5), 0.0).rgb;
        return vec4<f32>(img * in.colour.rgb * mask, mask);
    }
    if (kind == 2) {
        let dot = in.rect.z / 5.0;
        let local = (in.px - in.rect.xy) / dot;
        let cell = floor(local);
        var core = 0.0;
        var glow = 0.0;
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let cc = cell + vec2<f32>(f32(dx), f32(dy));
                if (bit(in.bits, i32(cc.x), i32(cc.y)) > 0.0) {
                    let d = abs(local - (cc + 0.5));
                    core = max(core, 1.0 - smoothstep(0.36, 0.48, max(d.x, d.y)));
                    glow = glow + exp(-length(local - (cc + 0.5)) * 2.0);
                }
            }
        }
        let a = clamp(core + glow * 0.08 * in.params.z, 0.0, 1.0) * in.colour.a;
        return vec4<f32>(in.colour.rgb * a, a);
    }
    // Panel: a rounded rectangle with an outer glow.
    let d = rbox(in.px - c, half, in.params.y);
    let fill = (1.0 - smoothstep(-0.5, 0.5, d)) * in.colour.a;
    var glow = 0.0;
    if (in.params.z > 0.0) {
        glow = exp(-max(d, 0.0) / (in.params.z * 0.35)) * (1.0 - fill);
    }
    let a = clamp(fill + glow * 0.6, 0.0, 1.0);
    return vec4<f32>(in.colour.rgb * a, a);
}
