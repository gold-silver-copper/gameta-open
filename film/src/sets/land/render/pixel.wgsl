// The last pass, cathedra's look (its LOOK.md): the small picture of light
// is exposed, tonemapped and pressed to the nearest of the 64 palette
// colours, and each of its pixels shown as a square of whole screen pixels.
// Before the press the light gains what a lens and the air add (god rays
// from the sun, a flare of palette rings); in it, smooth gradients (sky,
// air, cloud) are ordered-dithered across the step between two colours;
// after it, water, firelight and aurora cycle along their palette ramps.
// Nothing is blended across pixels: every pixel is one palette colour.

struct Pixel {
    // exposure, the square's side in screen pixels, how much colour is kept, lift
    tone: vec4<f32>,
    // the sun on the small picture (0..1), god rays, flare (0: none)
    sun: vec4<f32>,
    // the sun's colour, the picture's aspect
    sun_color: vec4<f32>,
    // beat pulse, lightning flash, dither, palette cycling
    fx: vec4<f32>,
    // time, far softening, 1 when the target takes linear colour, unused
    more: vec4<f32>,
    // the palette, sRGB
    palette: array<vec4<f32>, 64>,
}
@group(0) @binding(0) var<uniform> px: Pixel;
@group(0) @binding(1) var scene: texture_2d<f32>;
// The nearest palette colour for each of 32x32x32 colours (palette::press),
// its index in alpha (times 4).
@group(0) @binding(2) var press: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

fn bayer4(p: vec2<i32>) -> f32 {
    var m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    return (m[(p.y & 3) * 4 + (p.x & 3)] + 0.5) / 16.0;
}

// How open to the sky a small pixel is (0 ground or thick cloud .. 1 clear sky).
fn open_sky(q: vec2<i32>, size: vec2<i32>) -> f32 {
    let a = textureLoad(scene, clamp(q, vec2<i32>(0), size - 1), 0).a;
    return select(0.0, 1.0 - a, a < 1.0);
}

// A hexagon's distance: 1 at its edge.
fn hex(d: vec2<f32>) -> f32 {
    let a = abs(d);
    return max(a.x * 0.866 + a.y * 0.5, a.y);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(scene));
    let fsize = vec2<f32>(size);
    let p = clamp(vec2<i32>(floor(at.xy / px.tone.y)), vec2<i32>(0), size - 1);
    let texel = textureLoad(scene, p, 0);
    var hdr = texel.rgb;
    let kind = i32(floor(texel.a * 0.5 + 0.001));
    let veil = texel.a - f32(kind) * 2.0;
    let t = px.more.x;

    // the far ranges softened a palette step, not blurred: a cross of
    // small pixels averaged where the air is thick
    if (px.more.y > 0.0 && kind == 1) {
        let w = px.more.y * smoothstep(0.2, 0.6, veil);
        let near = textureLoad(scene, clamp(p + vec2<i32>(1, 0), vec2<i32>(0), size - 1), 0).rgb
            + textureLoad(scene, clamp(p - vec2<i32>(1, 0), vec2<i32>(0), size - 1), 0).rgb
            + textureLoad(scene, clamp(p + vec2<i32>(0, 1), vec2<i32>(0), size - 1), 0).rgb
            + textureLoad(scene, clamp(p - vec2<i32>(0, 1), vec2<i32>(0), size - 1), 0).rgb;
        hdr = mix(hdr, near * 0.25, w * 0.8);
    }

    let uv = (vec2<f32>(p) + 0.5) / fsize;
    let aspect = vec2<f32>(px.sun_color.w, 1.0);
    let sun = px.sun.xy;
    // god rays: the open sky round the sun smeared toward it in screen
    // space, so ridges and clouds cut it into shafts
    if (px.sun.z > 0.0) {
        let to = sun - uv;
        var sum = 0.0;
        let n = 36;
        let j = bayer4(p);
        for (var i = 0; i < n; i = i + 1) {
            let k = (f32(i) + j) / f32(n);
            let q = uv + to * k;
            let glow = exp(-length((q - sun) * aspect) * 5.0);
            sum = sum + open_sky(vec2<i32>(q * fsize), size) * glow;
        }
        hdr = hdr + px.sun_color.rgb * (sum / f32(n)) * px.sun.z * 0.9;
    }
    // the lens flare: ghosts along the line from the sun through the
    // middle, hexes and rings a few palette steps each
    if (px.sun.w > 0.0) {
        let sp = sun * fsize;
        var seen = 0.0;
        for (var y = -2; y <= 2; y = y + 1) {
            for (var x = -2; x <= 2; x = x + 1) {
                seen = seen + open_sky(vec2<i32>(sp) + vec2<i32>(x, y) * 2, size);
            }
        }
        seen = seen / 25.0;
        let f = px.sun.w * seen;
        if (f > 0.01) {
            let mid = fsize * 0.5;
            let at_px = vec2<f32>(p) + 0.5;
            let rows = fsize.y;
            var add = vec3<f32>(0.0);
            // (where along the line, size in rows, 0 hex 1 ring, tint)
            var ghosts = array<vec4<f32>, 6>(
                vec4<f32>(0.35, 0.020, 0.0, 0.0),
                vec4<f32>(0.62, 0.045, 0.0, 1.0),
                vec4<f32>(0.88, 0.012, 1.0, 2.0),
                vec4<f32>(1.25, 0.070, 1.0, 0.0),
                vec4<f32>(1.55, 0.032, 0.0, 3.0),
                vec4<f32>(1.95, 0.110, 1.0, 1.0),
            );
            var tints = array<vec3<f32>, 4>(
                vec3<f32>(1.0, 0.62, 0.22),
                vec3<f32>(0.35, 0.65, 1.0),
                vec3<f32>(1.0, 0.95, 0.7),
                vec3<f32>(0.9, 0.35, 0.6),
            );
            for (var i = 0; i < 6; i = i + 1) {
                let gh = ghosts[i];
                let c = sp + (mid - sp) * gh.x;
                let r = gh.y * rows;
                let d = hex((at_px - c) / r);
                var shape = 0.0;
                if (gh.z < 0.5) {
                    shape = step(d, 1.0) * (0.35 + 0.65 * step(0.8, d));
                } else {
                    let e = length(at_px - c) / r;
                    shape = step(0.86, e) * step(e, 1.0);
                }
                add = add + tints[i32(gh.w)] * shape * 0.11;
            }
            // a thin anamorphic streak through the sun
            let dy = abs(at_px.y - sp.y);
            let dx = abs(at_px.x - sp.x) / fsize.x;
            add = add + vec3<f32>(1.0, 0.8, 0.55) * step(dy, 0.6) * exp(-dx * 5.0) * 0.35;
            hdr = hdr + add * f * px.sun_color.rgb / max(max(px.sun_color.r, px.sun_color.g), 0.2);
        }
    }

    // the beat opens the eye a touch; lightning opens it a lot
    hdr = hdr * px.tone.x * (1.0 + 0.18 * px.fx.x + 0.7 * px.fx.y);
    // half the filmic curve per channel, half on the brightest channel
    // with the hue kept: fire and lit windows stay orange, not cream
    let peak = max(max(hdr.r, hdr.g), max(hdr.b, 1e-4));
    var m = mix(aces(hdr), hdr * (aces(vec3<f32>(peak)).r / peak), 0.5);
    let l = dot(m, vec3<f32>(0.299, 0.587, 0.114));
    // (a little more colour than kept: the filmic curve greys the brights)
    m = mix(vec3<f32>(l), m, px.tone.z * 1.2) + vec3<f32>(px.tone.w);
    var c = srgb_encode(clamp(m, vec3<f32>(0.0), vec3<f32>(1.0)));
    // ordered dither on smooth gradients only: the sky, the cloud, the
    // air over far ground; flat near surfaces stay clean
    var smooth_ = 0.0;
    if (kind == 0 || kind == 4) {
        smooth_ = 1.0;
    } else if (kind == 1 || kind == 2) {
        smooth_ = smoothstep(0.12, 0.45, veil);
    }
    c = c + (bayer4(p) - 0.5) * 0.045 * smooth_ * px.fx.z;
    let i = vec3<i32>(round(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0));
    let pressed = textureLoad(press, vec2<i32>(i.r + i.b * 32, i.g), 0);
    if (px.fx.w <= 0.0 || kind < 2) {
        return vec4<f32>(pressed.rgb, 1.0);
    }
    // palette cycling: the pressed colour's step along its ramp moves with time
    let idx = i32(round(pressed.a * 255.0 / 4.0));
    let ramp = idx / 8;
    var st = idx % 8;
    let cell = hash2(vec2<f32>(p / vec2<i32>(3, 1)));
    if (kind == 2 && st >= 2) {
        // glitter running along the swell
        let k = i32(floor(f32(p.x) * 0.21 + f32(p.y) * 0.9 + cell * 5.0 + t * 7.0)) % 9;
        if (cell > 0.55) {
            st = st + select(0, 2, k == 0) + select(0, 1, k == 1 || k == 8);
        }
    } else if (kind == 3) {
        // firelight flickers a step up and down
        let k = i32(floor(t * 11.0 + cell * 4.0)) % 4;
        st = st + select(0, 1, k == 0) - select(0, 1, k == 2);
    } else if (kind == 4) {
        // the aurora's rays shimmer along the curtain
        let k = i32(floor(t * 5.0 - f32(p.x) * 0.18 + cell * 1.5)) % 6;
        st = st + select(0, 1, k == 0) - select(0, 1, k == 3);
    }
    st = clamp(st, 0, 7);
    var out = px.palette[ramp * 8 + st].rgb;
    if (px.more.z > 0.5) {
        out = srgb_decode(out);
    }
    return vec4<f32>(out, 1.0);
}
