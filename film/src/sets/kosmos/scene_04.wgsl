// Scene 04 (erste_sterne): the first stars. The gas of the PM universe
// (sim/s04.rs) is splatted coloured by its state: neutral hydrogen dim
// green-grey, the ionisation fronts burning H-alpha red, the ionised
// inside almost clear. Here the stars themselves: blue-white, a flash at
// ignition, at the densest peaks the GPU found (gstate from 1555216:
// x, y, z, ignition time; their count at 12).

const O04_STARS: i32 = 1555216;

fn map_04(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_04() -> Look {
    return o00_look();
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_04();
    var c = o00_acc(o00_px(rd, l), 0.07);
    c = c / (1.0 + 0.3 * max(max(c.r, c.g), c.b)) * 1.3;
    let n = min(i32(G(12)), 96);
    let now = G(9);
    for (var k = 0; k < n; k++) {
        let b = O04_STARS + k * 4;
        let age = now - G(b + 3);
        if (age <= 0.0) { continue; }
        var d = vec3<f32>(G(b), G(b + 1), G(b + 2)) - ro;
        d = d - 128.0 * round(d / 128.0);
        let tp = dot(d, rd);
        if (tp <= 0.0) { continue; }
        let r2 = max(dot(d, d) - tp * tp, 0.0) / (tp * tp);
        let fade = smoothstep(64.0, 34.0, length(d));
        // the ignition: a flash that settles to a steady blue-white glare
        let flash = 1.0 + 6.0 * exp(-age * 2.5);
        let core = 0.000004 / (r2 + 0.0000015);
        let halo = 0.0006 / (r2 + 0.0012);
        c += (vec3<f32>(0.75, 0.85, 1.0) * core + vec3<f32>(0.35, 0.5, 1.0) * halo * 0.15) * flash * fade * smoothstep(0.0, 0.15, age);
    }
    return vec4<f32>(c, 1.0);
}
