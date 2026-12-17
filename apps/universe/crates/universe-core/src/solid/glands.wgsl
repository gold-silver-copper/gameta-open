// A blood vessel (an open trough along x) and the gland(s) letting into it:
// D(1) glands (1 or 2), each glowing as strongly as it lets out now (D(2),
// D(3), shares of its most). In the vessel, two kinds of molecule as dense as
// the model's levels: D(4) the first kind's share of places (violet), D(5)
// the second's (gold).

const GL_R: f32 = 0.28;
const GL_Y: f32 = 0.3;
const GL_A: vec3<f32> = vec3<f32>(-1.3, 1.15, 0.0);
const GL_B: vec3<f32> = vec3<f32>(1.1, 1.15, 0.0);

fn gl_gland(q: vec3<f32>) -> f32 {
    var d = sd_sphere(q, 0.3);
    d = smin(d, sd_sphere(q - vec3<f32>(0.25, 0.08, 0.1), 0.22), 0.12);
    d = smin(d, sd_sphere(q - vec3<f32>(-0.22, 0.05, -0.12), 0.21), 0.12);
    d = smin(d, sd_sphere(q - vec3<f32>(0.05, 0.22, -0.05), 0.18), 0.12);
    d = smin(d, sd_capsule(q, vec3<f32>(0.0, -0.2, 0.0), vec3<f32>(0.0, -0.75, 0.0), 0.06), 0.1);
    return d;
}

fn map_glands(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.1, 0.0);
    // The vessel: an open trough.
    let r = length(vec2<f32>(p.y - GL_Y, p.z));
    let tube = max(abs(r - GL_R) - 0.02, abs(p.x) - 2.7);
    o = un(o, U2(max(tube, p.y - GL_Y - 0.05), 20.0));
    // The glands, joined to it.
    o = un(o, U2(gl_gland(p - GL_A), 3.0));
    if (D(1) > 1.5) { o = un(o, U2(gl_gland(p - GL_B), 3.0)); }
    // The molecules in it.
    if (r < GL_R && abs(p.x) < 2.65) {
        let g = 0.07;
        let cell = floor(p / g);
        let mid = (cell + 0.5) * g;
        let inside = length(vec2<f32>(mid.y - GL_Y, mid.z)) < GL_R - 0.04 && mid.y < GL_Y + 0.02;
        let lot = hash(cell + vec3<f32>(4.0, 1.0, 6.0));
        if (inside && lot < D(4)) {
            o = un(o, U2(sd_sphere(p - mid, 0.016), 12.0));
        } else if (inside && lot > 1.0 - D(5)) {
            o = un(o, U2(sd_sphere(p - mid, 0.016), 2.0));
        }
        let to_edge = g * 0.5 - max(max(abs(p.x - mid.x), abs(p.y - mid.y)), abs(p.z - mid.z));
        o.x = min(o.x, max(to_edge, 0.0) + 0.018);
    }
    return o;
}

fn gl_glow(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, c: vec3<f32>, k: f32) -> f32 {
    let b = dot(c - ro, rd);
    if (b < 0.0) { return 0.0; }
    let d2 = dot(c - ro, c - ro) - b * b;
    return exp(-d2 * 6.0) * clamp(k, 0.0, 1.0);
}

// Each gland's halo, as bright as it lets out now.
fn vol_glands(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var g = gl_glow(ro, rd, tmax, GL_A, D(2)) * lin(vec3<f32>(0.72, 0.64, 1.0));
    if (D(1) > 1.5) { g += gl_glow(ro, rd, tmax, GL_B, D(3)) * lin(vec3<f32>(1.0, 0.78, 0.35)); }
    return vec4<f32>(g * 0.5, 0.0);
}
fn paint_glands(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
