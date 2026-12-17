// A soap film held upright in a wire ring of radius D(0) in the plane z = 0, thickening
// from nothing at its top to 800 nm at its bottom; at each height the colour it sends back
// in white light, from D(1) colours D(16 + 3 i) (sRGB, i = 0 at the top); a gold line
// across it at y = D(2), the model's thickness; a beam of the model's light (D(3), D(4),
// D(5)) striking the film there, and what comes back as bright as D(6).

const FILM_LAMP: vec3<f32> = vec3<f32>(-1.4, 0.0, 1.1);

fn film_color(y: f32) -> vec3<f32> {
    let r = D(0);
    let n = i32(D(1));
    let u = clamp((r - y) / (2.0 * r), 0.0, 1.0) * f32(n - 1);
    let i = min(i32(floor(u)), n - 2);
    let a = vec3<f32>(D(16 + 3 * i), D(17 + 3 * i), D(18 + 3 * i));
    let b = vec3<f32>(D(19 + 3 * i), D(20 + 3 * i), D(21 + 3 * i));
    return lin(mix(a, b, u - f32(i)));
}

fn map_film(p: vec3<f32>) -> vec2<f32> {
    let r = D(0);
    // The film, the wire ring round it, its handle and stand, the floor.
    var o = U2(max(length(p.xy) - r, abs(p.z) - 0.003), 14.0);
    o = un(o, U2(sd_torus(vec3<f32>(p.x, p.z, p.y), r, 0.014), 13.0));
    o = un(o, U2(sd_capsule(p, vec3<f32>(0.0, -r, 0.0), vec3<f32>(0.0, -r - 0.5, 0.0), 0.02), 13.0));
    o = un(o, U2(sd_cyl(p - vec3<f32>(0.0, -r - 0.52, 0.0), 0.25, 0.02), 0.0));
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -r - 0.56, 0.0), vec3<f32>(2.6, 0.02, 1.8)), 0.0));
    // The lamp of the model's light.
    o = un(o, U2(sd_sphere(p - FILM_LAMP - vec3<f32>(0.0, D(2), 0.0), 0.06), 8.0));
    // The gold line at the model's thickness, just in front of the film.
    let y = D(2);
    let half = sqrt(max(r * r - y * y, 0.0));
    o = un(o, U2(sd_capsule(p, vec3<f32>(-half, y, 0.012), vec3<f32>(half, y, 0.012), 0.006), 18.0));
    return o;
}

fn paint_film(p: vec3<f32>) -> vec3<f32> {
    // A film sends back light on both faces; seen from either it shows the same colours.
    return film_color(p.y) * 0.9;
}

fn film_beam(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>, tmax: f32) -> f32 {
    let ab = b - a;
    let w = cross(rd, ab);
    let wl = length(w);
    if (wl < 1e-5) { return 1e3; }
    let n = w / wl;
    let d = abs(dot(a - ro, n));
    let s = dot(cross(a - ro, rd), w) / (wl * wl);
    let t = dot(cross(a - ro, ab), w) / (wl * wl);
    if (s < 0.0 || s > 1.0 || t <= 0.0 || t >= tmax) { return 1e3; }
    return d;
}

fn vol_film(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // The model's light coming in to the line and going back out the mirror way.
    let hit = vec3<f32>(0.0, D(2), 0.0);
    let lamp = FILM_LAMP + vec3<f32>(0.0, D(2), 0.0);
    let away = vec3<f32>(-lamp.x, lamp.y, lamp.z);
    let c = lin(vec3<f32>(D(3), D(4), D(5)));
    let din = film_beam(ro, rd, lamp, hit, tmax);
    let dout = film_beam(ro, rd, hit, away, tmax);
    var g = c * 0.7 * exp(-din * din / 0.00012);
    g += c * 0.9 * D(6) * exp(-dout * dout / 0.00012);
    return vec4<f32>(g, 0.0);
}
