// A photocell: an evacuated glass bulb round a metal plate (its face at x = D(6), facing
// +x) and a collecting rod at x = D(7), on a stem; a lamp outside shining light of colour
// (D(0), D(1), D(2)) (sRGB) through the glass onto the plate, as strong as D(3) of the
// brightest; D(4) electrons the light has freed, electron i at (D(16 + 4 i), D(17 + 4 i),
// D(18 + 4 i)), with a flash on the plate D(19 + 4 i) bright where it has just left.

const PHOTO_BULB: vec3<f32> = vec3<f32>(0.15, 0.05, 0.0);
const PHOTO_LAMP: vec3<f32> = vec3<f32>(1.75, 0.55, 1.45);

fn photo_light() -> vec3<f32> { return lin(vec3<f32>(D(0), D(1), D(2))); }

fn map_photo(p: vec3<f32>) -> vec2<f32> {
    // The plate: a curved sheet of metal, hollow toward the rod.
    let px = D(6);
    let q = p - vec3<f32>(px + 0.55, 0.0, 0.0);
    let sheet = abs(length(q.xz) - 0.55) - 0.012;
    var plate = max(max(sheet, q.x + 0.4), abs(p.y) - 0.42);
    var o = U2(plate, 22.0);
    // The collecting rod and its ring.
    let ax = D(7);
    o = un(o, U2(sd_capsule(p, vec3<f32>(ax, -0.62, 0.0), vec3<f32>(ax, 0.42, 0.0), 0.014), 13.0));
    // Leads down through the stem, the stem and its base.
    o = un(o, U2(sd_capsule(p, vec3<f32>(px + 0.02, -0.42, 0.0), vec3<f32>(px + 0.02, -1.05, 0.0), 0.01), 13.0));
    o = un(o, U2(sd_capsule(p, vec3<f32>(ax, -0.62, 0.0), vec3<f32>(ax, -1.05, 0.0), 0.01), 13.0));
    o = un(o, U2(sd_cyl(p - vec3<f32>(PHOTO_BULB.x, -1.02, 0.0), 0.3, 0.08), 0.0));
    o = un(o, U2(sd_box(p - vec3<f32>(0.0, -1.14, 0.0), vec3<f32>(2.6, 0.04, 1.8)), 0.0));
    // The lamp: a housing turned toward the plate, its face lit in the light's colour.
    let to = normalize(vec3<f32>(px, 0.0, 0.0) - PHOTO_LAMP);
    let l = p - PHOTO_LAMP;
    let along = dot(l, to);
    let across = length(l - to * along);
    let housing = max(across - 0.13, abs(along + 0.1) - 0.12);
    o = un(o, U2(housing, 0.0));
    let face = max(across - 0.11, abs(along - 0.025) - 0.006);
    o = un(o, U2(face, 8.0));
    return o;
}

fn paint_photo(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

// The closest a ray comes to a point: (distance, along the ray).
fn photo_near(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>) -> vec2<f32> {
    let t = dot(c - ro, rd);
    return vec2<f32>(length(ro + rd * t - c), t);
}

fn vol_photo(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var g = vec3<f32>(0.0);
    // The glass bulb: a thin shell, bright where the ray grazes it.
    let h = ball(ro, rd, PHOTO_BULB, 0.95);
    if (h.y > h.x) {
        for (var k = 0; k < 2; k++) {
            let t = select(h.y, h.x, k == 0);
            if (t <= 0.0 || t >= tmax) { continue; }
            let n = normalize(ro + rd * t - PHOTO_BULB);
            let graze = 1.0 - abs(dot(n, rd));
            g += vec3<f32>(0.5, 0.6, 0.75) * (0.015 + 0.25 * pow(graze, 4.0));
        }
    }
    // The light from the lamp to the plate: a beam as strong as the lamp is bright.
    let a = PHOTO_LAMP;
    let b = vec3<f32>(D(6) + 0.02, 0.0, 0.0);
    let ab = b - a;
    let w = cross(rd, ab);
    let wl = length(w);
    if (wl > 1e-4) {
        let n = w / wl;
        let d = abs(dot(a - ro, n));
        // Where along the beam the ray passes, and whether it passes before what it hits.
        let s = dot(cross(a - ro, rd), w) / (wl * wl);
        let t = dot(cross(a - ro, ab), w) / (wl * wl);
        if (s > 0.0 && s < 1.0 && t > 0.0 && t < tmax) {
            let width = 0.05 + 0.12 * s;
            g += photo_light() * (0.6 * D(3) + 0.1) * exp(-(d * d) / (width * width)) * 0.9;
        }
    }
    // The electrons in flight, and a flash where each left the plate.
    let m = i32(D(4));
    for (var i = 0; i < 32; i++) {
        if (i >= m) { break; }
        let c = vec3<f32>(D(16 + 4 * i), D(17 + 4 * i), D(18 + 4 * i));
        let e = photo_near(ro, rd, c);
        if (e.y > 0.0 && e.y < tmax + 0.05) {
            g += lin(INK_COOL) * (0.00045 / (e.x * e.x + 0.0004));
            let f = D(19 + 4 * i);
            g += vec3<f32>(1.0) * f * (0.0016 / (e.x * e.x + 0.0016));
        }
    }
    return vec4<f32>(g, 0.0);
}
