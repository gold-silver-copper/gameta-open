// Hopf Fibration's field (`hopf.rs`): the fibres of the Hopf map over a few
// latitudes of the two-sphere, stereographically projected -- each a ring,
// every two linked -- or the tori they fill, on a body-centred lattice.

// A point of three-space (in the three-sphere's units) on the three-sphere:
// stereographic projection undone, from `(0, 0, 0, 1)`.
fn hopf_lift(p: vec3<f32>) -> vec4<f32> {
    let s = dot(p, p);
    return vec4<f32>(2.0 * p, s - 1.0) / (s + 1.0);
}

// The three-sphere's point projected to three-space.
fn hopf_drop(x: vec4<f32>) -> vec3<f32> {
    return x.xyz / max(1.0 - x.w, 1e-6);
}

// The Hopf map at `x` (`z1 = x.x + i x.y`, `z2 = x.z + i x.w`): its base
// point on the two-sphere as a polar angle and a longitude.
fn hopf_base(x: vec4<f32>) -> vec2<f32> {
    let c = vec2<f32>(x.x * x.z + x.y * x.w, x.y * x.z - x.x * x.w);
    let cosine = dot(x.xy, x.xy) - dot(x.zw, x.zw);
    return vec2<f32>(acos(clamp(cosine, -1.0, 1.0)), atan2(c.y, c.x));
}

// The fibre over `(theta, alpha)` at its own phase `phi`.
fn hopf_point(theta: f32, alpha: f32, phi: f32) -> vec4<f32> {
    let a = cos(theta * 0.5);
    let b = sin(theta * 0.5);
    return vec4<f32>(a * cos(phi + alpha), a * sin(phi + alpha), b * cos(phi), b * sin(phi));
}

// The distance from `p` to the fibre over `(theta, alpha)`: a circle in
// three-space, found through three of its points.
fn hopf_fibre(p: vec3<f32>, theta: f32, alpha: f32) -> f32 {
    let a = hopf_drop(hopf_point(theta, alpha, 0.0));
    let b = hopf_drop(hopf_point(theta, alpha, 2.0943951));
    let c = hopf_drop(hopf_point(theta, alpha, 4.1887902));
    let ab = b - a;
    let ac = c - a;
    let n = cross(ab, ac);
    let centre = a + (cross(n, ab) * dot(ac, ac) + cross(ac, n) * dot(ab, ab)) / (2.0 * max(dot(n, n), 1e-12));
    let radius = length(centre - a);
    let normal = normalize_or(n, vec3<f32>(0.0, 0.0, 1.0));
    let v = p - centre;
    let h = dot(v, normal);
    let rho = length(v - h * normal);
    return length(vec2<f32>(rho - radius, h));
}

fn hopf_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = hopf_radius(r);
    let unit = hopf_unit(r);
    let first = hopf_first(r);
    let last = hopf_last(r);
    let bands = hopf_bands(r);
    let fibres = f32(hopf_fibres(r));
    let tube = max(hopf_tube(r), cell * 0.6 / unit);
    let salt = hopf_salt(r);
    let period = regions[r].frames[HOPF_GRID].size.x;
    let step = (last - first) / f32(bands);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, HOPF_GRID, grid, p, period, salt, true, radius);
        let q = h.local / unit;
        let base = hopf_base(hopf_lift(q));
        let band = i32(clamp(floor((base.x - first) / step), 0.0, f32(bands) - 1.0));
        var d = INF;
        var tone = 0.5;
        for (var dk = -1; dk <= 1; dk++) {
            let k = band + dk;
            if k < 0 || k >= i32(bands) {
                continue;
            }
            let theta = first + (f32(k) + 0.5) * step;
            if hopf_tori(r) {
                // The torus the latitude's fibres fill: of revolution
                // about the third axis, radii `1 / cos` and `tan` of the
                // half-angle.
                let a = cos(theta * 0.5);
                let shell = abs(length(vec2<f32>(length(q.xy) - 1.0 / a, q.z)) - tan(theta * 0.5)) - tube;
                if shell < d {
                    d = shell;
                    tone = (f32(k) + 0.5) / f32(bands);
                }
                continue;
            }
            // The fibres of the latitude, every other latitude's offset half
            // a step, the three nearest the point's own.
            let offset = 0.5 * f32(k & 1);
            let j0 = round(base.y / TAU * fibres - offset);
            for (var dj = -1.0; dj <= 1.0; dj += 1.0) {
                let j = j0 + dj;
                let alpha = (j + offset) / fibres * TAU;
                let ring = hopf_fibre(q, theta, alpha) - tube;
                if ring < d {
                    d = ring;
                    tone = fract(j / fibres + 1.0);
                }
            }
        }
        // The projection stretches a length most at the flower's rim: held
        // at 0.7, the bound is a bound wherever the rings reach.
        let dist = max(d * unit * 0.7, length(h.local) - radius);
        var glow = 0.0;
        if hopf_glows(r) {
            glow = clamp(1.0 - d / (tube * 2.5), 0.0, 1.0) * 0.8;
        }
        nearest = head_join(nearest, Sample(dist, tone, glow), h);
    }
    return nearest;
}
