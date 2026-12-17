use glam::Vec2;

/// `pts` with their corners cut twice (each segment's quarter and three
/// quarter points kept), then points `span` metres apart, or as near as
/// whole spans of the way's length allow; the ends stay where they are.
pub fn smooth(pts: &[Vec2], span: f32) -> Vec<Vec2> {
    let mut pts = pts.to_vec();
    for _ in 0..2 {
        let mut cut = Vec::with_capacity(pts.len() * 2);
        cut.extend(pts.first());
        for (a, b) in pts.iter().zip(pts.iter().skip(1)) {
            cut.push(a.lerp(*b, 0.25));
            cut.push(a.lerp(*b, 0.75));
        }
        cut.extend(pts.last());
        pts = cut;
    }
    let Some(&first) = pts.first() else {
        return pts;
    };
    let total: f32 = pts
        .iter()
        .zip(pts.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .sum();
    let n = (total / span.max(f32::MIN_POSITIVE)).round().max(1.0) as usize;
    let each = total / n as f32;
    let mut out = vec![first];
    let (mut want, mut gone) = (each, 0.0);
    for (a, b) in pts.iter().zip(pts.iter().skip(1)) {
        let d = a.distance(*b);
        while out.len() < n && want <= gone + d && d > 0.0 {
            out.push(a.lerp(*b, (want - gone) / d));
            want += each;
        }
        gone += d;
    }
    out.extend(pts.last());
    out
}
