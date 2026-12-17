// Scene 02 (photonensphaere): light at r = 3 M = 1.5 Rs. 8192 photons in
// four waves, fans in eight planes, come in from the left at impact
// parameters crowding the critical 3 sqrt(3) M; the GPU integrates every
// path each frame and splats it into a picture (sim/s02.rs,
// s02_photons.wgsl; gstate: header at 0, picture at 16, 960x540). Warm
// paths fall in, cold ones are flung away, gold ones wind round the photon
// sphere (dashed) between the two critical lines. Two hero photons, 1e-8
// either side of b_c, orbit together three times; then one escapes and
// one falls. Behind it all, the sky is traced through the metric.
// The paths are drawn in the hole's own coordinates, like a diagram; the
// sky behind is lensed for real.

const H02_IMG: i32 = 16;

fn map_02(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_02() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    l.top = vec3<f32>(0.0);
    l.bottom = vec3<f32>(0.0);
    return l;
}

fn h02_px(x: i32, y: i32) -> vec3<f32> {
    let xx = clamp(x, 0, 959);
    let yy = clamp(y, 0, 539);
    let at = H02_IMG + (yy * 960 + xx) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 4096.0;
}

fn h02_pic(p: vec2<f32>) -> vec3<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = mix(h02_px(i.x, i.y), h02_px(i.x + 1, i.y), f.x);
    let b = mix(h02_px(i.x, i.y + 1), h02_px(i.x + 1, i.y + 1), f.x);
    return mix(a, b, f.y);
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_02();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    let px = vec2<f32>(uv.x * 540.0 + 480.0, -uv.y * 540.0 + 270.0);
    // the sky, lensed, kept dim so the light paths lead
    let ry = h00_trace(ro, rd, 0.04, 360);
    var c = vec3<f32>(0.0);
    if (ry.esc > 0.0) {
        let mag = clamp(1.0 + 30.0 / max(ry.rmin * ry.rmin - 9.0, 0.3), 1.0, 40.0);
        c = h00_sky(ry.dir, h00_px(l) * mag) * 0.35;
    }
    var p = h02_pic(px);
    var halo = vec3<f32>(0.0);
    for (var j = 0; j < 8; j++) {
        let a = f32(j) * 0.785 + 0.4;
        halo += h02_pic(px + vec2<f32>(cos(a), sin(a)) * 3.5);
    }
    p += halo * 0.04;
    // a soft knee so the crowded photon sphere stays white, not flat
    p = p / (1.0 + 0.15 * p);
    c += p * 1.6;
    let s = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    return vec4<f32>(c * smoothstep(0.0, 0.05, s), 1.0);
}
