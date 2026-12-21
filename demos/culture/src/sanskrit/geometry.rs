//! Normalized design coordinates, shared by the renderer and geometric tests.

// Base ordinate, opposite apex, half chord, padding. Solve in a unit circle:
// the second and eighth bases are chords, the six other non-central tips
// land on horizontals. The small down triangle joins the crossing of the
// innermost rising sides; its centroid is the bindu to within 0.00002.
pub const TRIANGLES: [[f32; 4]; 9] = [
    [0.788944, -0.33288658, 0.5663845, 0.],
    [0.54862237, -1., 0.8360703, 0.],
    [0.33411533, -0.59266716, 0.7723681, 0.],
    [0.14300016, -0.80787706, 0.43340403, 0.],
    [0.05752788, -0.115, 0.1303989, 0.],
    [-0.15575583, 0.14300016, 0.45579058, 0.],
    [-0.33288658, 0.788944, 0.83059734, 0.],
    [-0.59266716, 1., 0.80544746, 0.],
    [-0.80787706, 0.33411533, 0.53839946, 0.],
];

// Aśvinī through Revatī: schematic star counts, not a modern position catalogue.
const STARS: [u8; 27] = [
    3, 3, 6, 5, 3, 1, 2, 3, 5, 5, 2, 2, 5, 1, 1, 4, 3, 3, 9, 2, 2, 3, 4, 8, 2, 2, 5,
];
pub fn houses() -> [[f32; 4]; 27] {
    let angle = std::f32::consts::TAU / STARS.len() as f32;
    std::array::from_fn(|i| {
        [
            angle * i as f32,
            angle,
            f32::from(STARS.get(i).copied().unwrap_or(1)),
            0.,
        ]
    })
}

// Open pen paths on a 10 by 10 grid, xy pairs, y down. First ten are
// ०१२३४५६७८९; ॐ and then अ आ क म र, with headline as the final stroke.
const PATHS: [&str; 16] = [
    "2442627485756758372624",
    "12416172736444332212315162748689",
    "1341627465342536476879",
    "13416273644445647668582716",
    "12343546557382 8256473858271635",
    "81714123344565768769492817",
    "725132233455756657372616",
    "122345667583 667788",
    "124172836445253446677859392817",
    "82412213344565544323243243556789",
    "132242532445564738180706 4555647383949687776665 51627281 6070",
    "124253443424455647382817 4474 7279 0292",
    "12324334243546372817 3464 6269 8289 0292",
    "5259 553414152637455565758667 0292",
    "2225344435261525 2575 7279 0292",
    "6264452534365879 0292",
];
pub type Pens = [[[f32; 4]; 48]; 16];
pub fn pens() -> Pens {
    let mut pens = [[[0.; 4]; 48]; 16];
    for (glyph, paths) in pens.iter_mut().zip(PATHS) {
        let mut strokes = glyph.iter_mut();
        let Some(meta) = strokes.next() else { continue };
        let mut n = 0;
        for path in paths.split_whitespace() {
            // One corner-cutting pass. Keep the endpoints fixed so the stems
            // still meet the headline, and the pen lifts between paths.
            let mut prev: Option<glam::Vec2> = None;
            let mut emit = |v: glam::Vec2| {
                if let Some(u) = prev
                    && let Some(segment) = strokes.next()
                {
                    *segment = [u.x, u.y, v.x, v.y];
                    n += 1;
                }
                prev = Some(v);
            };
            let mut pts = path
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[x, y]| glam::vec2(f32::from(x - b'0'), f32::from(y - b'0')) / 9.);
            if let Some(mut u) = pts.next() {
                emit(u);
                let mut pts = pts.peekable();
                while let Some(v) = pts.next() {
                    if let Some(w) = pts.peek() {
                        emit(v.lerp(u, 0.25));
                        emit(v.lerp(*w, 0.25));
                    } else {
                        emit(v);
                    }
                    u = v;
                }
            }
        }
        *meta = [n as f32, 0., 0., 0.];
    }
    pens
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, vec2};
    #[test]
    fn equal_mansions_tile_ecliptic() {
        let mut end = 0.;
        for [start, step, n, _] in houses() {
            assert!((start - end).abs() < 1e-5);
            assert!((step.to_degrees() * 60. - 800.).abs() < 0.001);
            assert!((1.0..=9.).contains(&n));
            end = start + step;
        }
        assert!((end - std::f32::consts::TAU).abs() < 1e-5);
    }
    #[test]
    fn every_stroke_fits_and_headlines_are_last() {
        for (i, (path, glyph)) in PATHS.iter().zip(pens()).enumerate() {
            let count: usize = path
                .split_whitespace()
                .map(|s| {
                    assert!(s.len().is_multiple_of(2));
                    s.len() - 3
                })
                .sum();
            assert_eq!(count, glyph[0][0] as usize);
            for [x, y, u, v] in &glyph[1..=count] {
                assert!([x, y, u, v].into_iter().all(|a| (0.0..=1.).contains(a)));
                assert!(x != u || y != v);
            }
            if i > 10 {
                let [x, y, u, v] = glyph[count];
                assert!(x == 0. && u == 1. && y == v);
            }
        }
    }
    // Split all segments at intersections and walk the left face of each
    // directed edge. T-junctions on a straight side don't add corners.
    #[test]
    fn forty_three_triangular_cells() {
        let mut edges = Vec::new();
        let mut up = 0;
        for [b, a, w, _] in TRIANGLES {
            up += usize::from(a > b);
            assert!(b * b + w * w <= 1.00001);
            let (l, r, t) = (vec2(-w, b), vec2(w, b), vec2(0., a));
            edges.extend([(l, r - l), (r, t - r), (t, l - t)]);
        }
        assert_eq!(up, 4);
        assert_eq!(TRIANGLES.len() - up, 5);
        let mut vertices: Vec<Vec2> = vec![];
        let mut graph = vec![];
        for &(p, r) in &edges {
            let mut ts = vec![0., 1.];
            for &(q, s) in &edges {
                let d = r.perp_dot(s);
                if d.abs() < 1e-6 {
                    continue;
                }
                let t = (q - p).perp_dot(s) / d;
                let u = (q - p).perp_dot(r) / d;
                if [t, u].iter().all(|v| (-0.00001..=1.00001).contains(v)) {
                    ts.push(t);
                }
            }
            ts.sort_by(f32::total_cmp);
            let mut prev = None;
            for t in ts {
                let v = p + r * t;
                let id = vertices
                    .iter()
                    .position(|u| v.distance(*u) < 0.00001)
                    .unwrap_or_else(|| {
                        vertices.push(v);
                        vertices.len() - 1
                    });
                if let Some(j) = prev
                    && j != id
                {
                    graph.extend([(j, id), (id, j)]);
                }
                prev = Some(id);
            }
        }
        let mut seen = std::collections::HashSet::new();
        let mut cells = 0;
        for &(mut u, mut v) in &graph {
            let mut corners = 0;
            while seen.insert((u, v)) {
                let back = vertices[u] - vertices[v];
                let angle = |w: usize| {
                    (-back.angle_to(vertices[w] - vertices[v])).rem_euclid(std::f32::consts::TAU)
                };
                let w = graph
                    .iter()
                    .filter(|&&(x, y)| x == v && y != u)
                    .map(|&(_, y)| y)
                    .min_by(|&x, &y| angle(x).total_cmp(&angle(y)))
                    .unwrap();
                if (angle(w) - std::f32::consts::PI).abs() > 0.001 {
                    corners += 1;
                }
                (u, v) = (v, w);
            }
            if corners == 3 {
                cells += 1;
            }
        }
        assert_eq!(cells, 43);
    }
}
