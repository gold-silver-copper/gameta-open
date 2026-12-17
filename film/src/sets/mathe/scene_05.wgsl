// Scene 05 (primzahlen): 409,600 integers on Ulam's spiral under the sieve
// of Eratosthenes, then gliding onto Sacks's spiral (sim/s05.rs). The GPU
// splats every number into a 1280 x 720 picture (gstate from 2048, three
// u32 a pixel, 1/4096); this shows it, with a soft glow round the bright.

const M05_IMG: i32 = 2048;

fn m05_px(x: i32, y: i32) -> vec3<f32> {
    let xx = clamp(x, 0, 1279);
    let yy = clamp(y, 0, 719);
    let at = M05_IMG + (yy * 1280 + xx) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 4096.0;
}

fn map_05(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_05() -> Look {
    var l = look_default(vec3<f32>(0.0, 0.0, -5.0), vec3<f32>(0.0));
    l.fov = 0.9;
    l.top = vec3<f32>(0.004, 0.005, 0.012);
    l.bottom = vec3<f32>(0.001, 0.001, 0.003);
    return l;
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let f = 0.5 / tan(0.45);
    let uv = vec2<f32>(rd.x, rd.y) * f / max(rd.z, 1e-3);
    // look_default's right is -x when looking down +z
    let px = vec2<f32>(-uv.x * 720.0 + 640.0, -uv.y * 720.0 + 360.0);
    let fl = floor(px - 0.5);
    let fr = px - 0.5 - fl;
    let ip = vec2<i32>(fl);
    // bilinear, so the jittered frames gather into a smooth picture
    var c = mix(mix(m05_px(ip.x, ip.y), m05_px(ip.x + 1, ip.y), fr.x), mix(m05_px(ip.x, ip.y + 1), m05_px(ip.x + 1, ip.y + 1), fr.x), fr.y);
    var halo = vec3<f32>(0.0);
    for (var j = 0; j < 8; j++) {
        let a = f32(j) * 0.785 + 0.4;
        let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 3.0));
        halo += m05_px(ip.x + o.x, ip.y + o.y);
    }
    c += halo * 0.03;
    c = c / (1.0 + 0.15 * c);
    let bg = vec3<f32>(0.004, 0.005, 0.012) * (1.0 - 0.5 * length(uv));
    return vec4<f32>(c + bg, 1.0);
}
