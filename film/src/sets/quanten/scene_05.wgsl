// Scene 05 (tunnel): a 2D wave packet runs at a snaking wall higher than
// its energy, solved on the GPU (sim/s05.rs, 512 x 512 cells). The wall is
// the potential itself, a ridge of dark glass in the surface; the packet a
// glowing liquid, height |psi|^2, hue the phase (its rainbow stripes are
// the wavelength). At the wall the incoming and reflected waves stand in
// ripples; beams leak through where the wall is thin. Two glass columns
// fill as measured on the GPU: R (left) and T (right); a ring on T marks
// the row-by-row estimate.

fn map_05(p: vec3<f32>) -> vec2<f32> {
    var r = un(z00_floor(p, -0.14), U2(sd_rbox(p - vec3<f32>(0.0, -0.09, 0.0), vec3<f32>(4.15, 0.05, 4.15), 0.02), 6.0));
    // the columns' brass feet and caps
    let q = vec3<f32>(abs(p.x) - 1.3, p.y, p.z + 4.6);
    r = un(r, U2(sd_cyl(q - vec3<f32>(0.0, 0.04, 0.0), 0.19, 0.04), 1.0));
    r = un(r, U2(sd_cyl(q - vec3<f32>(0.0, 1.58, 0.0), 0.17, 0.02), 1.0));
    return r;
}

fn look_05() -> Look {
    var l = z00_look(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = G(3);
    return l;
}

// A glass column at x filled to f (0..1) with liquid of colour col.
fn z05_column(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, x: f32, f: f32, col: vec3<f32>) -> vec4<f32> {
    let c = vec3<f32>(x, 0.0, -4.6);
    let oc = ro - c;
    let b = dot(oc.xz, rd.xz);
    let a = max(dot(rd.xz, rd.xz), 1e-6);
    let r = 0.14;
    let h = b * b - a * (dot(oc.xz, oc.xz) - r * r);
    if (h < 0.0) { return vec4<f32>(0.0); }
    let t0 = (-b - sqrt(h)) / a;
    let t1 = (-b + sqrt(h)) / a;
    if (t0 > tmax || t1 < 0.0) { return vec4<f32>(0.0); }
    var out = vec3<f32>(0.0);
    var al = 0.0;
    let top = 0.08 + 1.48 * clamp(f, 0.0, 1.0);
    // the glass: a rim light on both walls
    for (var k = 0; k < 2; k++) {
        let t = select(t0, t1, k == 1);
        let y = ro.y + rd.y * t;
        if (t > 0.0 && t < tmax && y > 0.08 && y < 1.56) {
            let n = normalize((ro + rd * t - c) * vec3<f32>(1.0, 0.0, 1.0));
            let fr = pow(1.0 - abs(dot(n, rd)), 3.0);
            out += vec3<f32>(0.5, 0.6, 0.8) * (0.03 + fr * 0.35);
        }
    }
    // the liquid inside, up to its level
    let ta = max(t0, 0.0);
    let tb = min(t1, tmax);
    let ya = ro.y + rd.y * ta;
    let yb = ro.y + rd.y * tb;
    let lo = min(ya, yb);
    let hi = max(ya, yb);
    let cov = clamp((min(hi, top) - max(lo, 0.08)) / max(hi - lo, 1e-3), 0.0, 1.0);
    if (cov > 0.0) {
        out += col * cov * 0.9;
        al = cov * 0.6;
    }
    // the surface of the liquid glows
    let ts = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), top);
    if (ts > 0.0 && ts < tmax && f > 0.002) {
        let p = ro + rd * ts;
        let d = length(p.xz - c.xz);
        out += col * 2.0 * smoothstep(r, r * 0.6, d);
    }
    return vec4<f32>(out, al);
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let ev = G(15);
    let s = z04_surface(ro, rd, tmax, 1.1 + 0.5 * ev, vec3<f32>(0.4, 0.5, 0.85));
    var c = vec3<f32>(0.0);
    var a = 0.0;
    var tend = tmax;
    if (s.w > 0.0) {
        c = s.rgb;
        a = 1.0;
        tend = s.w;
    }
    // the gauges: R (amber), T (blue-white), the estimate a ring on T
    let tr = G(12);
    let r = max(1.0 - G(12) - G(14), 0.0);
    let cr = z05_column(ro, rd, tend, -1.3, r, vec3<f32>(1.4, 0.55, 0.15));
    c = c * (1.0 - cr.a) + cr.rgb;
    let ct = z05_column(ro, rd, tend, 1.3, tr, vec3<f32>(0.3, 0.75, 1.6));
    c = c * (1.0 - ct.a) + ct.rgb;
    a = max(a, max(cr.a, ct.a));
    let ty = 0.08 + 1.48 * G(13);
    let tp = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), ty);
    if (tp > 0.0 && tp < tend + 0.05) {
        let p = ro + rd * tp;
        c += vec3<f32>(1.0, 0.95, 0.8) * z00_glow(length(p.xz - vec2<f32>(1.3, -4.6)) - 0.17, 0.012) * 1.6;
    }
    return vec4<f32>(c, min(a, 1.0));
}
