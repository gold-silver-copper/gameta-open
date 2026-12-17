// Hydrogen's electron from its formula: ψ(x, y, z) is a program the CPU wrote from the
// expression the symbolic core built and checked (D(8) its length in steps, then the steps),
// run here at every sample along a ray. D(0): Bohr radii a scene unit; D(1): one over the
// largest |ψ|; D(2): the ball's radius; D(3): how dense ψ² glows. The proton in the middle.

fn hy_psi(p: vec3<f32>) -> f32 {
    var st: array<f32, 16>;
    var sp = 0;
    let n = i32(D(8));
    for (var i = 0; i < n; i = i + 1) {
        let o = i32(D(8 + 1 + 2 * i));
        let a = D(8 + 2 + 2 * i);
        let top = st[max(sp - 1, 0)];
        if (o <= 3) {
            var v = a;
            if (o == 1) { v = p.x; } else if (o == 2) { v = p.y; } else if (o == 3) { v = p.z; }
            st[min(sp, 15)] = v;
            sp = min(sp + 1, 16);
        } else if (o == 4 || o == 5) {
            sp = max(sp - 1, 0);
            let b = st[sp];
            let k = max(sp - 1, 0);
            st[k] = select(st[k] * b, st[k] + b, o == 4);
        } else {
            var v = top;
            if (o == 6) {
                var acc = 1.0;
                let m = min(abs(i32(a)), 32);
                for (var j = 0; j < m; j = j + 1) { acc = acc * top; }
                v = select(acc, 1.0 / acc, a < 0.0);
            } else if (o == 7) { v = pow(max(top, 0.0), a); }
            else if (o == 8) { v = sqrt(max(top, 0.0)); }
            else if (o == 9) { v = exp(top); }
            else if (o == 10) { v = sin(top); }
            else if (o == 11) { v = cos(top); }
            else if (o == 12) { v = log(top); }
            st[max(sp - 1, 0)] = v;
        }
    }
    return st[0];
}

fn map_hydrogen(p: vec3<f32>) -> vec2<f32> {
    return U2(sd_sphere(p, 0.025), 8.0);
}

fn paint_hydrogen(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}

// ψ² glowing along the ray, gold where ψ is negative and blue where it is positive.
fn vol_hydrogen(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let hit = ball(ro, rd, vec3<f32>(0.0), D(2));
    if (hit.y < hit.x) { return vec4<f32>(0.0); }
    let t0 = max(hit.x, 0.0);
    let t1 = min(hit.y, tmax);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let steps = 64;
    let dt = (t1 - t0) / f32(steps);
    var col = vec3<f32>(0.0);
    var a = 0.0;
    for (var i = 0; i < steps; i = i + 1) {
        let p = ro + rd * (t0 + (f32(i) + 0.5) * dt);
        let psi = hy_psi(p * D(0)) * D(1);
        // Denser where ψ² is large, so a lobe reads as a body and its fringe as a glow.
        let rho = psi * psi;
        let k = min(rho * rho * 0.6 * dt * D(3) + rho * 0.4 * dt * D(3), 1.0);
        let c = select(lin(vec3<f32>(1.0, 0.72, 0.3)), lin(vec3<f32>(0.4, 0.7, 1.0)), psi >= 0.0);
        col = col + (1.0 - a) * c * k * 2.2;
        a = a + (1.0 - a) * k;
    }
    return vec4<f32>(col, a);
}
