// Sound spreading from a loudspeaker: the spheres it has spread over by each
// ear's distance (D(2), D(3), D(4) their radii), each ear a disc D(5) wide
// facing the loudspeaker at D(8 + 3i) (x, y, z); D(0) packets of sound in
// flight, each a point of light at D(20 + 3k), where the model's direction and
// age put it.

const SPR_AT: i32 = 20;

fn spr_ear(p: vec3<f32>, i: i32) -> f32 {
    let c = vec3<f32>(D(8 + 3 * i), D(9 + 3 * i), D(10 + 3 * i));
    let u = normalize(c + vec3<f32>(1e-6));
    let q = p - c;
    let along = dot(q, u);
    let rad = length(q - along * u);
    return max(rad - D(5), abs(along) - 0.015) - 0.005;
}

fn map_spreading(p: vec3<f32>) -> vec2<f32> {
    // The loudspeaker: a box with its cone facing every way it sends.
    var o = U2(sd_rbox(p, vec3<f32>(0.13), 0.03), 13.0);
    o = un(o, U2(sd_sphere(p, 0.1), 5.0));
    for (var i = 0; i < 3; i++) {
        o = un(o, U2(spr_ear(p, i), 9.0));
    }
    return o;
}

fn paint_spreading(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn vol_spreading(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    // The spheres, faint glass: a glint at their rims, front and back.
    for (var i = 0; i < 3; i++) {
        let r = D(2 + i);
        let h = ball(ro, rd, vec3<f32>(0.0), r);
        if (h.y < h.x) { continue; }
        for (var s = 0; s < 2; s++) {
            let t = select(h.x, h.y, s == 1);
            if (t <= 0.0 || t > tmax) { continue; }
            let n = normalize(ro + rd * t);
            let rim = pow(1.0 - abs(dot(n, rd)), 3.0);
            c += lin(vec3<f32>(0.44, 0.73, 1.0)) * (0.006 + rim * 0.2);
            a = a + (1.0 - a) * (0.012 + rim * 0.06);
        }
    }
    // The floor's plane through the loudspeaker: each sphere's equator a thin line on it.
    if (abs(rd.y) > 1e-4) {
        let t = -ro.y / rd.y;
        if (t > 0.0 && t < tmax) {
            let rho = length((ro + rd * t).xz);
            for (var i = 0; i < 3; i++) {
                let e = rho - D(2 + i);
                c += lin(vec3<f32>(0.44, 0.73, 1.0)) * exp(-e * e / 0.0002) * 0.6;
            }
        }
    }
    // The packets in flight.
    let n = i32(D(0));
    for (var k = 0; k < n; k++) {
        let p = vec3<f32>(D(SPR_AT + 3 * k), D(SPR_AT + 3 * k + 1), D(SPR_AT + 3 * k + 2));
        let t = dot(p - ro, rd);
        if (t <= 0.0 || t > tmax) { continue; }
        let d = length(ro + rd * t - p);
        c += lin(vec3<f32>(1.0, 0.78, 0.35)) * (exp(-d * d / 0.0004) * 2.5 + exp(-d * d / 0.006) * 0.25);
    }
    return vec4<f32>(c, a);
}
