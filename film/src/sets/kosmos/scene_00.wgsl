// Scene 00 (titel): one point of light, seen through an 18-segment mirror
// (sim/s00.rs computes its point spread function by FFT each frame:
// gstate from 16, 512x512, rgb). The segments' 18 images walk together,
// lock in phase and become one star with six spikes; at the end the
// exposure runs away and its light fills everything.
//
// Also the helpers every KOSMOS scene that splats particles shares: the
// accumulation picture (960x540 after a 16-float header in gstate) and
// where a ray lands in it.

const O00_AW: i32 = 960;
const O00_AH: i32 = 540;

// The camera written into the gstate header by the scene's Compute.
fn o00_look() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    l.key_col = vec3<f32>(0.0);
    return l;
}

// Where ray rd lands in the accumulation picture (pixels), for camera l.
fn o00_px(rd: vec3<f32>, l: Look) -> vec2<f32> {
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    return vec2<f32>(uv.x * f32(O00_AH) + 0.5 * f32(O00_AW), -uv.y * f32(O00_AH) + 0.5 * f32(O00_AH));
}

fn o00_tap(x: i32, y: i32) -> vec3<f32> {
    let xx = clamp(x, 0, O00_AW - 1);
    let yy = clamp(y, 0, O00_AH - 1);
    let at = 16 + (yy * O00_AW + xx) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 4096.0;
}

// The accumulated light at a picture position, bilinear, with a soft
// glow of what is dense round it.
fn o00_acc(px: vec2<f32>, glow: f32) -> vec3<f32> {
    let p = px - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let c = mix(mix(o00_tap(i.x, i.y), o00_tap(i.x + 1, i.y), f.x), mix(o00_tap(i.x, i.y + 1), o00_tap(i.x + 1, i.y + 1), f.x), f.y);
    if (glow <= 0.0) { return c; }
    var h = vec3<f32>(0.0);
    for (var j = 0; j < 8; j++) {
        let a = f32(j) * 0.785 + 0.39;
        let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 4.0));
        h += o00_tap(i.x + o.x, i.y + o.y);
    }
    return c + h * glow;
}

// A faint, fixed sky of distant stars in direction rd.
fn o00_stars(rd: vec3<f32>, dens: f32) -> vec3<f32> {
    let q = rd * 240.0;
    let cell = floor(q);
    let h = hash(cell);
    if (h > dens) { return vec3<f32>(0.0); }
    let c = cell + vec3<f32>(hash(cell + 1.3), hash(cell + 2.7), hash(cell + 4.1));
    let d = length(q - c);
    let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(0.65, 0.8, 1.0), hash(cell + 9.0));
    return tint * exp(-d * d * 18.0) * (0.3 + 2.0 * pow(hash(cell + 5.0), 6.0));
}

// ---------- the scene ----------

fn map_00(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_00() -> Look {
    return o00_look();
}

fn o00_psf(x: i32, y: i32) -> vec3<f32> {
    let xx = clamp(x, 0, 511);
    let yy = clamp(y, 0, 511);
    let at = 16 + (yy * 512 + xx) * 3;
    return vec3<f32>(G(at), G(at + 1), G(at + 2));
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_00();
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    // screen position in units of the picture height
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    // PSF pixels per picture height: a slow push in
    let zoom = 560.0 / (1.0 + 0.5 * smoothstep(0.0, 1.0, s));
    let q = vec2<f32>(uv.x, -uv.y) * zoom + 256.0;
    let edge = smoothstep(256.0, 200.0, max(abs(q.x - 256.0), abs(q.y - 256.0)));
    let i = vec2<i32>(floor(q - 0.5));
    let fr = q - 0.5 - floor(q - 0.5);
    let v = mix(mix(o00_psf(i.x, i.y), o00_psf(i.x + 1, i.y), fr.x), mix(o00_psf(i.x, i.y + 1), o00_psf(i.x + 1, i.y + 1), fr.x), fr.y);
    // the perfect mirror's peak sets the scale; the exposure is deep (the
    // spikes are a thousandth of the core) and runs away at the end
    let peak = max(G(12), 1.0);
    let fade_in = smoothstep(0.0, 0.08, s);
    let expo = 900.0 * fade_in * exp(7.0 * smoothstep(0.88, 1.0, s));
    let e = v / peak * expo * edge;
    var c = vec3<f32>(1.0) - exp(-e);
    c += e * 0.002;
    // the wavelengths: red long, blue short, warm-white where they meet
    c *= vec3<f32>(1.0, 0.93, 1.05);
    // a sky that is almost nothing
    c += o00_stars(rd, 0.05) * 0.25 * fade_in;
    return vec4<f32>(c, 1.0);
}
