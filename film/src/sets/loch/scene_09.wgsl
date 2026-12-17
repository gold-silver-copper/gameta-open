// Scene 09 (sturz): falling into a Schwarzschild hole, seen by the one who
// falls (a raindrop: from rest at infinity). Light is traced in
// Painleve-Gullstrand coordinates, regular through the horizon: space is
// flat and flows inward at v = -sqrt(2M/r), the raindrop's own frame is the
// coordinate frame, and a photon obeys Hamilton's equations for
// H = 1/2 (|p|^2 - (E - v.p)^2). A pixel's photon starts with local energy 1;
// its Killing energy E = 1 + v.p gives the shift of the sky (g = 1/E,
// aberration and blueshift together) and, with its angular momentum, of the
// disc (g = 1 / (u^t (E - Omega L))). Crossing the horizon changes nothing
// you can see; looking back, the whole outside sky is a shrinking bright ring.

fn h09_r(s: f32) -> f32 {
    return 30.0 * exp(-log(15.0) * pow(s / 0.72, 1.15));
}

fn h09_s() -> f32 { return clamp(T / max(LEN, 1.0), 0.0, 1.0); }

const H09_N0: vec3<f32> = vec3<f32>(0.9152, 0.3203, 0.2441);

fn map_09(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, 7.0);
}

fn look_09() -> Look {
    let s = h09_s();
    let r = h09_r(s);
    let n0 = normalize(H09_N0);
    let eye = n0 * r;
    // inward, a little off the hole for the composition; then turned round
    // to look back up the way we came
    let side = normalize(cross(n0, vec3<f32>(0.0, 1.0, 0.0)));
    // turned all the way round: the outside sky's ring sits in the middle
    let turn = smoothstep(0.6, 0.93, s) * 2.93 + 0.18 + 0.03 * sin(T * 0.7);
    let fw = normalize(-n0 * cos(turn) + side * sin(turn) + vec3<f32>(0.0, -0.08, 0.0));
    var l = look_default(eye, eye + fw);
    l.fov = mix(1.05, 1.5, smoothstep(0.3, 0.9, s));
    return l;
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let pix = h06_pix();
    let tm = T * 6.0;
    var x = ro;
    // the photon's momentum: arriving along -rd with local energy 1
    var p = -rd;
    let r0 = max(length(x), 1e-3);
    let v0 = -sqrt(2.0 / r0) * x / r0;
    let e = 1.0 + dot(v0, p);
    let lz = cross(x, p).y;
    // the eye adapts to the shift straight ahead
    let fw = normalize(look().at - look().eye);
    let gc = 1.0 / max(1.0 + dot(v0, -fw), 0.05);
    // and opens up on the way down (the eye's own adaptation to the dark).
    // Looking back from inside, the sky behind is redshifted (g about 1/3
    // at the end): g^4 fewer photons, and its stars' light moved out of the
    // visible into the red, by the ratio of a Planck body's visible light at
    // g T to that at T (the stars keep its 0.3th power, h06_layer). The eye
    // adapts to both; adapting to g^4 alone left the look back nearly black.
    let back = smoothstep(0.62, 0.95, h09_s());
    let lw = vec3<f32>(0.3, 0.5, 0.2);
    let vis = dot(h06_planck(5000.0 * gc), lw) / dot(h06_planck(5000.0), lw);
    let seen = gc * gc * gc * gc * pow(max(vis, 1e-12), 0.3 * back);
    let expo = (1.0 + 6.0 * back) / pow(clamp(seen, 1e-5, 60.0), 0.8 - 0.1 * back);
    let outside = r0 > 2.0;
    var col = vec3<f32>(0.0);
    var tr = 1.0;
    var dead = false;
    let jit = hash(rd * 677.0 + vec3<f32>(fract(T * 3.0)));
    var r = r0;
    var dx = vec3<f32>(0.0);
    for (var i = 0; i < 360; i++) {
        r = max(length(x), 1e-4);
        // past-directed light cannot come out of the hole: from outside,
        // what reaches the horizon is the shadow
        if (r < 0.04 || (outside && r < 2.0)) { dead = true; break; }
        if (r > 70.0 && dot(x, dx) > 0.0) { break; }
        let s2 = sqrt(2.0);
        let vv = -s2 * pow(r, -1.5) * x;
        let w = e - dot(vv, p);
        // backwards in time: x' = -dH/dp = -(p + w v), p' = dH/dx = w grad(v.p)
        dx = -(p + w * vv);
        let dp = -s2 * w * (p * pow(r, -1.5) - 1.5 * dot(x, p) * x * pow(r, -3.5));
        var dl = clamp(0.06 * r, 0.004, 3.0) / max(length(dx), 1e-3);
        if (i == 0) { dl *= 0.3 + jit; }
        // midpoint step
        let xm = x + 0.5 * dl * dx;
        let pm = p + 0.5 * dl * dp;
        let rm = max(length(xm), 1e-4);
        let vm = -s2 * pow(rm, -1.5) * xm;
        let wm = e - dot(vm, pm);
        let dxm = -(pm + wm * vm);
        let dpm = -s2 * wm * (pm * pow(rm, -1.5) - 1.5 * dot(xm, pm) * xm * pow(rm, -3.5));
        let xn = x + dl * dxm;
        let pn = p + dl * dpm;
        if (x.y * xn.y < 0.0) {
            let f = x.y / (x.y - xn.y);
            let q = mix(x, xn, f);
            let rq = length(q.xz);
            if (rq > 6.0) {
                let om = 1.0 / (rq * sqrt(rq));
                let ut = 1.0 / sqrt(max(1.0 - 3.0 / rq, 1e-3));
                let g = clamp(1.0 / (ut * max(e - om * lz, 0.02)), 0.02, 12.0);
                let d = h06_discg(q, 0.0, 6.0, 24.0, tm, 4600.0, g);
                col += tr * d.rgb * 0.25 * expo;
                tr *= 1.0 - d.a * 0.85;
            }
        }
        x = xn;
        p = pn;
        if (tr < 0.01) { break; }
        if (i == 359) { dead = true; }
    }
    if (!dead && tr > 0.01 && r > 2.0) {
        let g = clamp(1.0 / max(e, 0.02), 0.05, 20.0);
        col += tr * h06_sky(normalize(-p), pix, g) * 0.8 * expo;
    }
    return vec4<f32>(col, 1.0);
}
