// Torus Knots' field (`knots.rs`): `(p, q)` torus knots as tubes on a
// body-centred lattice.

// The knot at `t`: `p` turns round the axis, `q` through the hole.
fn knots_at(t: f32, p: f32, q: f32, big: f32, small: f32) -> vec3<f32> {
    let ring = big + small * cos(q * t);
    return vec3<f32>(ring * cos(p * t), small * sin(q * t), ring * sin(p * t));
}

fn knots_tangent(t: f32, p: f32, q: f32, big: f32, small: f32) -> vec3<f32> {
    let ring = big + small * cos(q * t);
    let dring = -small * q * sin(q * t);
    return vec3<f32>(
        dring * cos(p * t) - ring * p * sin(p * t),
        small * q * cos(q * t),
        dring * sin(p * t) + ring * p * cos(p * t),
    );
}

// The nearest the knot comes to `x`: from each of the `p` strands passing
// the point's own longitude, a few steps of Newton's method on the squared
// distance.
fn knots_nearest(x: vec3<f32>, p: f32, q: f32, big: f32, small: f32) -> vec2<f32> {
    let phi = atan2(x.z, x.x);
    var best = vec2<f32>(INF, 0.0);
    for (var j = 0.0; j < p; j += 1.0) {
        var t = (phi + TAU * j) / p;
        for (var i = 0; i < 4; i++) {
            let v = knots_at(t, p, q, big, small) - x;
            let dv = knots_tangent(t, p, q, big, small);
            t -= dot(v, dv) / max(dot(dv, dv), 1e-6);
        }
        let d = length(knots_at(t, p, q, big, small) - x);
        if d < best.x {
            best = vec2<f32>(d, fract(t / TAU + 1.0));
        }
    }
    return best;
}

fn knots_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = knots_radius(r);
    let big = knots_big(r);
    let small = knots_small(r);
    let salt = knots_salt(r);
    let period = regions[r].frames[KNOTS_GRID].size.x;
    let unit = radius / (big + small + knots_tube(r));
    let tube = max(knots_tube(r), cell * 0.6 / unit);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, KNOTS_GRID, grid, p, period, salt, true, radius);
        // The head's own knot: coprime turns round the axis and through it.
        let kinds = array<vec2<f32>, 7>(
            vec2<f32>(2.0, 3.0), vec2<f32>(2.0, 5.0), vec2<f32>(3.0, 4.0), vec2<f32>(3.0, 5.0),
            vec2<f32>(2.0, 7.0), vec2<f32>(3.0, 7.0), vec2<f32>(4.0, 5.0),
        );
        let kind = kinds[cell_index(hash_cell(h.id, salt ^ 0x77u) * 7.0, 7u)];
        let n = knots_nearest(h.local / unit, kind.x, kind.y, big, small);
        // Newton's steps find the strand's nearest point to first order:
        // held at 0.8.
        let dist = max((n.x - tube) * unit * 0.8, length(h.local) - radius);
        var glow = 0.0;
        if knots_glows(r) {
            glow = clamp(1.0 - (n.x - tube * 0.6) / (tube * 0.5), 0.0, 1.0) * 0.7;
        }
        nearest = head_join(nearest, Sample(dist, 0.25 + 0.6 * n.y, glow), h);
    }
    return nearest;
}
