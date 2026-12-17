use glam::Vec2;

/// How far along the stretch `a`-`b` its nearest point to `p` is: 0 at
/// `a`, 1 at `b` (0 when the stretch is a point).
pub fn along(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let long = ab.length_squared();
    if long > 0.0 {
        ((p - a).dot(ab) / long).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The nearest point to `p` of the stretch `a`-`b`, and how far it is.
pub fn near(p: Vec2, a: Vec2, b: Vec2) -> (f32, Vec2) {
    let q = a + (b - a) * along(p, a, b);
    (p.distance(q), q)
}

/// Where the stretches `a`-`b` and `c`-`d` cross, if they do (stretches
/// that lie along one line never cross).
pub fn crossing(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<Vec2> {
    let (r, s) = (b - a, d - c);
    let den = r.perp_dot(s);
    if den == 0.0 {
        return None;
    }
    let t = (c - a).perp_dot(s) / den;
    let u = (c - a).perp_dot(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a + r * t)
}

/// The edges of a polygon, the last back to the first.
fn edges(poly: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().copied().cycle().skip(1))
}

/// Whether `p` is inside the polygon `poly` (even-odd: a point on an edge
/// may go either way).
pub fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    edges(poly).fold(false, |inside, (a, b)| {
        let crosses =
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
        inside != crosses
    })
}

/// How far the stretch `a`-`b` is from the polygon `poly` (0 where they meet).
pub fn stretch_to_polygon(a: Vec2, b: Vec2, poly: &[Vec2]) -> f32 {
    if inside(a, poly) || inside(b, poly) {
        return 0.0;
    }
    let mut best = f32::INFINITY;
    for (p, q) in edges(poly) {
        if crossing(a, b, p, q).is_some() {
            return 0.0;
        }
        best = best
            .min(near(p, a, b).0)
            .min(near(a, p, q).0)
            .min(near(b, p, q).0);
    }
    best
}

/// Whether two polygons share ground.
pub fn polygons_meet(p: &[Vec2], q: &[Vec2]) -> bool {
    p.iter().any(|v| inside(*v, q))
        || q.iter().any(|v| inside(*v, p))
        || edges(p).any(|(a, b)| edges(q).any(|(c, d)| crossing(a, b, c, d).is_some()))
}
