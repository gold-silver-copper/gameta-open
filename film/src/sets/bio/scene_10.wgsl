// Scene 10 (immunsystem): the immune response (s10.rs). Tissue cells are
// domes on the floor: healthy white, infected red, burst a flat ruin,
// killed by the T cell dark and shrunk. The T cell (blue, ruffled) crawls
// to the infected. On the floor, from the sim's 16x16 grid of cells:
// viruses (spiky orange discs; grey once an antibody holds them) and
// antibodies as glowing Y shapes, free or bound.

fn b10_y(q: vec2<f32>, a: f32) -> f32 {
    let r = rot2(a) * q;
    let stem = b00_line2(r, vec2<f32>(0.0, 0.0), vec2<f32>(-0.06, 0.0));
    let arm1 = b00_line2(r, vec2<f32>(0.0, 0.0), vec2<f32>(0.045, 0.035));
    let arm2 = b00_line2(r, vec2<f32>(0.0, 0.0), vec2<f32>(0.045, -0.035));
    return min(stem, min(arm1, arm2));
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y, 4.0);
    if (p.y > 0.8) { return un(res, U2(p.y - 0.75, 4.0)); }
    for (var k = 0; k < 9; k++) {
        let b = 4000 + k * 4;
        let c = vec3<f32>(D(b), 0.0, D(b + 1));
        let st = i32(D(b + 2) + 0.5);
        let age = D(b + 3);
        var r = 0.42;
        var m = 4.0;
        if (st == 1) { m = 3.0; r = 0.42 + 0.04 * sin(age * 6.0); }
        if (st == 2) { r = 0.42 * max(1.0 - age * 2.0, 0.25); m = 6.0; }
        if (st == 3) { r = 0.42 * max(1.0 - age * 0.4, 0.55); m = 2.0; }
        let d = length((p - c) * vec3<f32>(1.0, 1.6, 1.0)) / 1.6 - r * 0.62;
        res = un(res, U2(d, m));
    }
    let tc = vec3<f32>(D(4040), 0.25, D(4041));
    let q = p - tc;
    let ruffle = 0.025 * sin(q.x * 30.0 + T * 3.0) * sin(q.z * 28.0) * sin(q.y * 25.0 + T * 2.0);
    res = un(res, U2((length(q) - 0.36 + ruffle) * 0.8, 11.0));
    return res;
}

fn look_10() -> Look {
    let tc = vec3<f32>(D(4040), 0.0, D(4041));
    let at = mix(vec3<f32>(0.0), tc, 0.35);
    let a = 0.3 * sin(T * 0.09) + 0.2;
    var l = look_default(at + vec3<f32>(5.0 * sin(a), 4.6, 5.0 * cos(a)), at);
    l.top = vec3<f32>(0.12, 0.05, 0.07);
    l.bottom = vec3<f32>(0.02, 0.0, 0.01);
    l.key = normalize(vec3<f32>(0.3, 0.9, 0.4));
    l.key_col = vec3<f32>(1.0, 0.9, 0.9);
    l.fov = 1.0;
    return l;
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    let tg = b00_ty(ro, rd, 0.0);
    if (tg > 0.0 && tg < tmax + 0.02) {
        let q = (ro + rd * tg).xz;
        // the tissue floor: a faint membrane mesh, pink
        let cellw = abs(fract(q * 3.0 + 0.2 * sin(q.yx * 5.0)) - 0.5);
        c = vec3<f32>(0.28, 0.1, 0.12) * (0.7 + 0.3 * smoothstep(0.42, 0.5, max(cellw.x, cellw.y)));
        a = 0.85;
        let ci = vec2<i32>(clamp(floor((q + 4.0) * 2.0), vec2<f32>(0.0), vec2<f32>(15.0)));
        for (var dz = -1; dz <= 1; dz++) {
            for (var dx = -1; dx <= 1; dx++) {
                let cc = ci + vec2<i32>(dx, dz);
                if (any(cc < vec2<i32>(0)) || any(cc > vec2<i32>(15))) { continue; }
                let id = cc.y * 16 + cc.x;
                let s0 = i32(D(id));
                let s1 = min(i32(D(id + 1)), s0 + 48);
                for (var k = s0; k < s1; k++) {
                    let b = 300 + k * 4;
                    let dq = (q - vec2<f32>(D(b), D(b + 1))) * 0.6;
                    if (dot(dq, dq) > 0.0081) { continue; }
                    let kind = D(b + 3);
                    if (kind < 1.5) {
                        let d = b10_y(dq, D(b + 2));
                        let col = select(vec3<f32>(0.5, 1.0, 2.2), vec3<f32>(1.6, 1.6, 2.0), kind > 0.5);
                        c += col * (1.0 - smoothstep(0.004, 0.009, d)) + col * 0.15 * exp(-d * 60.0);
                    } else {
                        let ang = atan2(dq.y, dq.x);
                        let rr = length(dq);
                        let spike = 0.03 + 0.008 * smoothstep(0.3, 1.0, cos(ang * 10.0));
                        let disc = 1.0 - smoothstep(spike - 0.004, spike, rr);
                        let col = select(vec3<f32>(1.8, 0.6, 0.1), vec3<f32>(0.25, 0.2, 0.2), kind > 2.5);
                        c = mix(c, col * (0.6 + 0.6 * (1.0 - rr / 0.04)), disc);
                    }
                }
            }
        }
    }
    return vec4<f32>(c, a);
}
