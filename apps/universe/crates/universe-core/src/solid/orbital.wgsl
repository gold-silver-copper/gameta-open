// Hydrogen's electron: ψ at D(1) distances out to the radius D(2) (D(8 + i),
// signed, over its largest), drawn as a ball glowing as ψ², a quarter cut away
// to show its inside; the proton in the middle; a thin ring where the electron
// is most often found (D(3)).

fn orb_psi(r: f32) -> f32 {
    let n = D(1);
    let x = r / D(2) * n - 0.5;
    if (x >= n - 0.5) { return 0.0; }
    let i = clamp(floor(x), 0.0, n - 2.0);
    let f = clamp(x - i, 0.0, 1.0);
    return mix(D(8 + i32(i)), D(9 + i32(i)), f);
}

fn orb_col(psi: f32) -> vec3<f32> {
    return select(lin(vec3<f32>(1.0, 0.78, 0.35)), lin(vec3<f32>(0.44, 0.73, 1.0)), psi >= 0.0);
}

// How bright ψ² shows: on a log scale over five powers of ten below its largest.
fn orb_lit(psi: f32) -> f32 {
    let rho = psi * psi;
    return clamp(1.0 + log(max(rho, 1e-12)) / (5.0 * log(10.0)), 0.0, 1.0);
}

fn map_orbital(p: vec3<f32>) -> vec2<f32> {
    var o = U2(sd_sphere(p, 0.03), 8.0);
    // Where it is most often found: a thin ring, seen where the quarter is cut away.
    o = un(o, U2(sd_torus(p, D(3), 0.007), 13.0));
    // The ball out to where ψ² is 10⁻⁵ of its largest (D(6)), the quarter facing the
    // first view cut away; its faces painted by ψ².
    let ballr = sd_sphere(p, D(6));
    o = un(o, U2(max(ballr, min(p.x, p.z)), 14.0));
    return o;
}

// The ball's surface lit by ψ² where it is, with a line at every power of ten.
fn paint_orbital(p: vec3<f32>) -> vec3<f32> {
    let psi = orb_psi(length(p));
    let lit = orb_lit(psi);
    let c = abs(fract(lit * 5.0 + 0.5) - 0.5);
    let line = (1.0 - smoothstep(0.0, 0.03, c)) * step(0.01, lit);
    return orb_col(psi) * lit * lit * 1.4 * (1.0 - 0.6 * line);
}

fn vol_orbital(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // A faint halo round the ball.
    let hit = ball(ro, rd, vec3<f32>(0.0), D(6) * 1.25);
    if (hit.y < hit.x) { return vec4<f32>(0.0); }
    let len = max(min(hit.y, tmax) - max(hit.x, 0.0), 0.0) / (D(6) * 2.5);
    return vec4<f32>(lin(vec3<f32>(0.44, 0.73, 1.0)) * len * len * 0.05, 0.0);
}
