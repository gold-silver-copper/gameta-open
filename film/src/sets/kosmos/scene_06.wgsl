// Scene 06 (sternentstehung): a cloud of 262,144 gas particles collapses on
// the GPU into a protostar, its disc and two jets (sim/s06_sim.wgsl). The
// GPU splats the gas into a picture through the camera it flies (gstate:
// camera 0..8, star mass 8, accretion rate 9, time since ignition 10, the
// picture from 64); here the picture glows, its column hides the stars
// behind, and the protostar burns in the middle.
// The o06_ helpers (camera, picture, sky) serve KOSMOS 06..11.

const O06_PW: f32 = 960.0;
const O06_PH: f32 = 540.0;

fn o06_look() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = max(G(3), 0.1);
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    l.key_col = vec3<f32>(0.0);
    return l;
}

fn o06_px(x: i32, y: i32) -> vec4<f32> {
    let xx = clamp(x, 0, 959);
    let yy = clamp(y, 0, 539);
    let at = 64 + (yy * 960 + xx) * 4;
    return vec4<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2))), f32(bitcast<u32>(G(at + 3)))) / 4096.0;
}

// Where the ray rd lands in the GPU's picture (pixels).
fn o06_where(rd: vec3<f32>) -> vec2<f32> {
    let eye = vec3<f32>(G(0), G(1), G(2));
    let fw = normalize(vec3<f32>(G(4), G(5), G(6)) - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(max(G(3), 0.1) * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    return vec2<f32>(uv.x * O06_PH + 0.5 * O06_PW, -uv.y * O06_PH + 0.5 * O06_PH);
}

// The picture, bilinear, at the ray, plus a soft halo `halo` of the light
// round it (a few taps out at `rad` pixels).
fn o06_img(rd: vec3<f32>, halo: f32, rad: f32) -> vec4<f32> {
    let q = o06_where(rd) - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = mix(o06_px(i.x, i.y), o06_px(i.x + 1, i.y), f.x);
    let b = mix(o06_px(i.x, i.y + 1), o06_px(i.x + 1, i.y + 1), f.x);
    var c = mix(a, b, f.y);
    if (halo > 0.0) {
        var h = vec4<f32>(0.0);
        for (var j = 0; j < 8; j++) {
            let an = f32(j) * 0.785 + 0.2;
            let o = vec2<i32>(round(vec2<f32>(cos(an), sin(an)) * rad));
            h += o06_px(i.x + o.x, i.y + o.y);
        }
        c += h * (halo / 8.0);
    }
    return c;
}

// The sky far behind: stars of a few colours, dim.
fn o06_stars(rd: vec3<f32>, k: f32) -> vec3<f32> {
    let s = rd * 260.0 * k;
    let c = floor(s);
    let h = hash(c);
    let f = s - c - vec3<f32>(0.5);
    let d = length(f + (vec3<f32>(hash(c + 1.3), hash(c + 2.7), hash(c + 4.1)) - 0.5) * 0.6);
    let on = step(0.965, h);
    let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(0.65, 0.8, 1.0), hash(c + 9.1));
    return tint * on * exp(-d * d * 60.0) * (0.4 + 2.0 * pow(hash(c + 5.5), 6.0));
}

// A point light at p seen along the ray: a core and a wide falloff.
fn o06_glow(ro: vec3<f32>, rd: vec3<f32>, p: vec3<f32>, core: f32, wide: f32) -> f32 {
    let o = p - ro;
    let tp = max(dot(o, rd), 0.0);
    let d2 = max(dot(o, o) - tp * tp, 0.0) / max(tp * tp, 1e-4);
    return core * 0.00002 / (d2 + 0.00002) + wide * 0.002 / (d2 + 0.002);
}

fn o06_tone(c: vec3<f32>) -> vec3<f32> { return c / (1.0 + 0.06 * c); }

fn map_06(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_06() -> Look {
    return o06_look();
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let im = o06_img(rd, 0.35, 3.0);
    let ms = G(8);
    let mdot = G(9);
    let since = G(10);
    // the cloud hides the stars behind it: its column, gas particles deep
    let sky = o06_stars(rd, 1.0) * exp(-im.w * 0.6) + vec3<f32>(0.012, 0.008, 0.014) * exp(-im.w * 0.3);
    var c = sky + im.rgb * 1.4;
    // the protostar: its light grows with its mass and the gas falling in,
    // and flares when it lights
    let flash = exp(-since * 1.2) * step(0.0, since) * step(since, 50.0);
    let lum = ms * 6.0 * (1.0 + 3.0 * mdot) + flash * 6.0;
    let g = o06_glow(ro, rd, vec3<f32>(0.0), 1.0, 0.25);
    c += vec3<f32>(1.0, 0.82, 0.6) * g * lum * 2.5 * exp(-im.w * 0.05);
    // the flash's ring of light over the whole cloud
    c += vec3<f32>(1.0, 0.7, 0.45) * flash * 0.25 * o06_glow(ro, rd, vec3<f32>(0.0), 0.0, 6.0);
    return vec4<f32>(o06_tone(c), 0.0);
}
