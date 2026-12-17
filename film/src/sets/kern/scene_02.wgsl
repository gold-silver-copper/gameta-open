// Scene 02 (zerfall): 1000 nuclei on a black slab (s02.rs), each a
// glowing green bead while it is there; at its decay a white flash and a
// ring, then a dim grey daughter. Behind, a panel plots the count left
// (orange, the simulation's own) over the law 2^(-t/T½) (blue), with
// lines at each half-life and at 1/2, 1/4, 1/8.

fn map_02(p: vec3<f32>) -> vec2<f32> {
    var r = U2(sd_rbox(p - vec3<f32>(0.0, -0.1, 0.0), vec3<f32>(4.2, 0.1, 2.7), 0.03), 2.0);
    r = un(r, U2(p.y + 0.6, 6.0));
    // the panel's frame
    let f = p - vec3<f32>(0.0, 1.9, -3.2);
    let outer = sd_box(f, vec3<f32>(4.15, 1.65, 0.04));
    let inner = sd_box(f, vec3<f32>(4.0, 1.5, 0.2));
    r = un(r, U2(max(outer, -inner), 1.0));
    r = un(r, U2(sd_box(f + vec3<f32>(0.0, 0.0, 0.06), vec3<f32>(4.0, 1.5, 0.02)), 2.0));
    return r;
}

fn look_02() -> Look {
    let k = smoothstep(0.0, 20.0, T);
    let a = mix(-0.35, 0.3, k);
    var l = look_default(vec3<f32>(7.2 * sin(a), mix(3.2, 4.2, k), 7.2 * cos(a) + 1.0), vec3<f32>(0.0, 0.7, -0.6));
    l.fov = 1.0;
    l.top = vec3<f32>(0.02, 0.025, 0.03);
    l.bottom = vec3<f32>(0.003);
    l.key_col = vec3<f32>(0.5);
    // Sharp on the nucleus, the room behind it soft.
    return focus(l, 0.0, 0.5);
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    let h = n00_floor(ro, rd, 0.0, tmax);
    if (h.z > 0.0 && abs(h.x) < 4.0 && abs(h.y) < 2.5) {
        let g = vec2<f32>((h.x + 4.0) / 0.2, (h.y + 2.5) / 0.2);
        let cell = floor(g);
        let f = fract(g) - 0.5;
        let i = i32(cell.y) * 40 + i32(cell.x);
        let td = D(i);
        let r = length(f);
        let since = T - td;
        if (since < 0.0) {
            // still there: a bead of uranium-glass green, shimmering
            let s = 0.85 + 0.15 * sin(T * 3.0 + f32(i) * 1.7);
            c += vec3<f32>(0.35, 1.0, 0.25) * (exp(-r * r * 40.0) * 1.2 + exp(-r * r * 8.0) * 0.15) * s;
        } else {
            c += vec3<f32>(0.25, 0.27, 0.3) * exp(-r * r * 50.0) * 0.5;
            c += vec3<f32>(1.6, 1.5, 1.3) * exp(-r * r * 20.0) * exp(-since * 6.0) * 3.0;
            let ring = abs(r - since * 2.5);
            c += vec3<f32>(0.6, 0.8, 1.0) * exp(-ring * ring * 300.0) * exp(-since * 4.0);
        }
        a = 0.0;
    }
    // the panel: the count left over time, 0..24 s
    let w = n00_wall(ro, rd, -3.13, tmax);
    if (w.z > 0.0 && abs(w.x) < 4.0 && abs(w.y - 1.9) < 1.5) {
        let uv = vec2<f32>((w.x + 3.8) / 7.6, (w.y - 0.55) / 2.7);
        var pc = vec3<f32>(0.01, 0.015, 0.03);
        if (uv.x > 0.0 && uv.x < 1.0 && uv.y > -0.02 && uv.y < 1.02) {
            let tt = uv.x * 24.0;
            // half-lives and halvings
            let hl = abs(fract(tt / 3.0 + 0.5) - 0.5) * 3.0 / 24.0;
            pc += vec3<f32>(0.1, 0.15, 0.25) * (1.0 - smoothstep(0.0, 0.003, hl));
            for (var k = 1; k < 5; k++) {
                let y = pow(0.5, f32(k));
                pc += vec3<f32>(0.1, 0.15, 0.25) * (1.0 - smoothstep(0.0, 0.004, abs(uv.y - y)));
            }
            pc += vec3<f32>(0.2) * (1.0 - smoothstep(0.0, 0.004, abs(uv.y))) + vec3<f32>(0.2) * (1.0 - smoothstep(0.0, 0.003, abs(uv.x)));
            let law = pow(0.5, tt / 3.0);
            let sl = log(0.5) / 3.0 * law * 24.0;
            pc += vec3<f32>(0.2, 0.45, 1.0) * (1.0 - smoothstep(0.003, 0.006, abs(uv.y - law) / sqrt(1.0 + sl * sl))) * 0.8;
            let n = i32(M1().y);
            let tnow = f32(n - 1) * 0.12;
            if (tt <= tnow) {
                pc += vec3<f32>(1.6, 0.6, 0.1) * n00_plot(vec2<f32>(tt / 0.12 / 199.0, uv.y), 1024, 200, 0.0, 1.0, 0.01);
            }
            // the pen
            let pen = length((uv - vec2<f32>(tnow / 24.0, D(1024 + max(n - 1, 0)))) * vec2<f32>(7.6, 2.7));
            pc += vec3<f32>(1.5, 0.8, 0.3) * exp(-pen * pen * 800.0) * 2.0;
        }
        c = c * 0.0 + pc;
        a = 1.0;
    }
    return vec4<f32>(c, a);
}
