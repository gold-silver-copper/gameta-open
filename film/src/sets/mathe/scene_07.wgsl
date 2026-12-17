// Scene 07 (knoten): the unknot through Reidemeister's moves, the trefoil,
// the figure-eight and the (2,5) torus knot as glowing tubes, the torus
// knots spanned by Milnor's fibres turning like pages round them
// (sim/s07.rs, drawn by scene 06's splatter: the same visibility buffer in
// gstate). The crossings of the diagram the camera sees are counted on
// the CPU (data: the count at 0, the upper strands' points from 4) and
// ringed here; the readout's step is their number.

fn m07_tint(k: f32) -> vec3<f32> {
    if (k < 0.5) { return vec3<f32>(0.85, 0.9, 1.0); }
    if (k < 1.5) { return vec3<f32>(1.0, 0.72, 0.3); }
    if (k < 2.5) { return vec3<f32>(0.3, 0.85, 1.0); }
    return vec3<f32>(1.0, 0.42, 0.55);
}

fn map_07(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_07() -> Look {
    return m06_look();
}

fn vol_07(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = m06_look();
    let h = m06_hit(rd, l);
    var c = m06_backdrop(rd);
    let stage = G(14);
    let tint = m07_tint(stage);
    let ev = M().w;
    if (h.hit) {
        if (h.mat == 2u) {
            // the tube: a lit glass of light
            let n = select(-h.n, h.n, dot(h.n, -rd) > 0.0);
            let key = normalize(vec3<f32>(0.4, 0.9, 0.2));
            let dif = max(dot(n, key), 0.0);
            let spec = pow(max(dot(n, normalize(key - rd)), 0.0), 90.0);
            let facing = max(dot(n, -rd), 0.0);
            c = tint * (0.35 + 0.9 * dif) * (0.5 + 0.9 * facing) + vec3<f32>(1.0) * spec * 0.9;
            c += tint * 0.9 * pow(facing, 3.0);
            // light runs along the knot
            let run = 0.5 + 0.5 * sin(h.uv.x * TAU * 6.0 - T * 4.0);
            c += tint * run * 0.25;
        } else {
            // the fibre's net: fine lines of light
            c = m06_side(h, rd, vec2<f32>(0.0), 0.0) * 0.55 + tint * 0.12;
        }
        c = mix(c, m06_backdrop(rd), smoothstep(5.0, 11.0, h.z));
    }
    c += tint * h.edge * 0.4;
    // the crossings of the diagram, ringed
    let nx = i32(D(0));
    for (var i = 0; i < 40; i++) {
        if (i >= nx) { break; }
        let p = vec3<f32>(D(4 + i * 3), D(5 + i * 3), D(6 + i * 3)) - ro;
        let tp = dot(p, rd);
        if (tp > 0.0) {
            let d = sqrt(max(dot(p, p) - tp * tp, 0.0)) / tp;
            let ring = exp(-pow((d - 0.028) / 0.0035, 2.0));
            c += vec3<f32>(0.75, 0.95, 1.0) * ring * (0.7 + 1.2 * ev);
        }
    }
    return vec4<f32>(c, 1.0);
}
