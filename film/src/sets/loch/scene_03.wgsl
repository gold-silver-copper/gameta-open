// Scene 03 (schatten): the shadow as the Event Horizon Telescope would see
// it. The GPU ray-traces a 256x256 image of a hot flow round the hole,
// 17 degrees off its axis like M87* (sim/s03.rs, s03_eht.wgsl), and blurs
// it with the telescope's beam (20 uas, about 5.3 M): the orange donut.
// Then the beam shrinks to nothing and the photon ring stands out razor
// thin round the dark shadow, 2 x 3 sqrt(3) M across, and we close in.
// gstate: header at 0 (t, sigma, fov, inclination), the image shown at
// 131088 (256 x 256, row 0 at the top). Coloured in the "afmhot" scale the
// EHT's pictures use.

const H03_OUT: i32 = 131088;

fn map_03(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_03() -> Look {
    var l = look_default(vec3<f32>(0.0, 0.0, 10.0), vec3<f32>(0.0));
    l.fov = 1.0;
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    return l;
}

fn h03_px(x: i32, y: i32) -> f32 {
    if (x < 0 || y < 0 || x > 255 || y > 255) { return 0.0; }
    return G(H03_OUT + y * 256 + x);
}

fn h03_img(p: vec2<f32>) -> f32 {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = mix(h03_px(i.x, i.y), h03_px(i.x + 1, i.y), f.x);
    let b = mix(h03_px(i.x, i.y + 1), h03_px(i.x + 1, i.y + 1), f.x);
    return mix(a, b, f.y);
}

fn h03_afmhot(x: f32) -> vec3<f32> {
    return clamp(vec3<f32>(2.0 * x, 2.0 * x - 0.5, 2.0 * x - 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_03();
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(rd.x, rd.y) * f / max(-rd.z, 1e-3);
    // the image fills a square 0.92 of the height
    let q = uv / 0.46;
    let pix = vec2<f32>((q.x * 0.5 + 0.5) * 256.0, (0.5 - q.y * 0.5) * 256.0);
    let v = h03_img(pix);
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    // brightness: the blurred image is dimmer per pixel; expose for each
    let sig = G(1);
    let expo = 140.0 * (1.0 + sig * 0.12);
    let x = 1.0 - exp(-v * expo);
    var c = h03_afmhot(x) * 1.5;
    // outside the image: the dark of space
    let inside = 1.0 - smoothstep(0.8, 1.0, length(q));
    c *= inside;
    return vec4<f32>(c * smoothstep(0.0, 0.06, s), 1.0);
}
