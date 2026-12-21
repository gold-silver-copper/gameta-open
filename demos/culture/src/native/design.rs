//! Bake the cut depths and pigment masks once. Lighting and surface detail
//! are evaluated at screen resolution, including in the close-ups.
use crate::native::Study;
use glam::{Vec2, vec2};

fn byte(v: f32) -> u8 {
    (v * 255.).round() as u8
}

// Signed radial error to the nearest winding, clipped at both endpoints.
fn spiral(p: Vec2, turns: f32) -> f32 {
    let theta = p.y.atan2(p.x) / std::f32::consts::TAU;
    let r = p.length() * turns;
    let n = (r - theta).round() + theta;
    let d = if (0.0..=turns).contains(&n) {
        (r - n).abs()
    } else {
        f32::INFINITY
    };
    d.min(r).min((p - Vec2::X).length() * turns)
}
fn cut(p: Vec2) -> f32 {
    let large = spiral(p / 0.71, 9.);
    let small = spiral((p - vec2(-0.99, 0.32)) / 0.245, 4.);
    (1.35 - 5. * large.min(small)).clamp(0., 1.)
}

// A bead stores the three independent drafts, white on purple. The
// Two Row has two uninterrupted purple paths with three white rows between.
fn drafts(x: i32, y: i32) -> [u8; 4] {
    let (a, b) = (x.abs(), y.abs());
    let rows = b != 2;
    let council = b == 0 || a + b <= 5 || (b <= 3 && ((a - 13).abs() <= 3 || (a - 26).abs() <= 3));
    let branch = (x + 4).rem_euclid(9) - 4;
    let pine =
        b >= 2 && (branch == 0 || (branch.abs() <= 2 && b == 4) || (branch.abs() <= 3 && b == 6));
    [
        u8::from(rows) * 255,
        u8::from(council) * 255,
        u8::from(pine) * 255,
        255,
    ]
}

// Negative inside. A full upper arch, tighter radius and flatter bottom.
fn ovoid(p: Vec2) -> f32 {
    let x = p.x / (1. + 0.15 * p.y.clamp(-1., 1.));
    let y = if p.y < 0. { p.y * p.y } else { p.y };
    x * x + y * y - 1.
}
fn u_form(p: Vec2) -> f32 {
    let outer = vec2(p.x, p.y.min(0.)).length() - 1.;
    let inner = vec2(p.x, (p.y - 0.38).min(0.)).length() - 0.62;
    outer.max(-inner).max(p.y - 0.95)
}
fn s_form(p: Vec2) -> f32 {
    (p.x - 0.43 * (3.4 * p.y).sin()).abs() - 0.23 * (1. - p.y * p.y)
}
fn ink(d: f32) -> f32 {
    (0.5 - d * 65.).clamp(0., 1.)
}
fn carving(p: Vec2) -> [u8; 4] {
    let q = vec2(p.x.abs(), p.y);
    let eye = (q - vec2(0.68, 0.24)) / vec2(0.56, 0.49);
    let hole = ovoid((eye + vec2(0.03, 0.13)) / vec2(0.78, 0.69));
    let rim = ovoid(eye).max(-hole);
    let pupil = ovoid((eye + vec2(0.22, 0.19)) / vec2(0.36, 0.43));
    let wing = (q - vec2(0.78, -0.50)) / vec2(0.35, 0.30);
    let scroll = (q - vec2(1.34, -0.29)) / vec2(0.19, 0.57);
    let keel = vec2(q.x / 0.34, (q.y + 0.27) / 0.56);
    let primary = rim
        .min(pupil)
        .min(u_form(wing))
        .min(u_form(keel))
        .min(s_form(scroll));
    let red = ovoid((eye + vec2(0.08, 0.16)) / vec2(0.65, 0.55))
        .max(-pupil)
        .min(u_form(wing * 2. - vec2(0., 0.48)))
        .min(u_form(keel * 2. - vec2(0., 0.4)));
    let blue =
        ovoid((eye + vec2(0.32, 0.11)) / 0.16).min(ovoid((q - vec2(0., 0.56)) / vec2(0.15, 0.24)));
    // A shallow pigment bed and a V-cut around each raised black line.
    let depth = (1. - primary.abs() * 9.).max(0.) + 0.24 * ink(red);
    [
        byte(ink(primary)),
        byte(ink(red)),
        byte(ink(blue)),
        byte(depth),
    ]
}

pub fn atlas(study: Study) -> ([u32; 2], Vec<u8>) {
    let [w, h] = if study == Study::Shell {
        [65, 15]
    } else {
        [2048, 1024]
    };
    let mut bytes = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = (vec2(x as f32, y as f32) + 0.5) / 512. - vec2(2., 1.);
            let texel = match study {
                Study::Stone => [byte(cut(p)); 4],
                Study::Shell => drafts(x as i32 - 32, y as i32 - 7),
                Study::Cedar => carving(p),
            };
            bytes.extend_from_slice(&texel);
        }
    }
    ([w, h], bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_turn_is_cut_with_space_between() {
        for i in 0..9 * 64 {
            let t = i as f32 / 64.;
            let dir = Vec2::from_angle(t * std::f32::consts::TAU);
            assert!(cut(dir * (0.71 * t / 9.)) > 0.99);
            assert!(cut(dir * (0.71 * (t + 0.5) / 9.)) < 0.01);
        }
    }
    #[test]
    fn paths_never_intersect_and_five_centres_are_linked() {
        for x in -32..=32 {
            let purple: Vec<_> = (-7..=7).filter(|&y| drafts(x, y)[0] == 0).collect();
            assert_eq!(purple, [-2, 2]);
            assert_ne!(drafts(x, 0)[1], 0);
            for y in -7..=7 {
                assert_eq!(drafts(x, y), drafts(-x, -y));
            }
        }
        assert_eq!(
            (-32..=32)
                .filter(|&x| drafts(x, 1)[1] > 0 && drafts(x - 1, 1)[1] == 0)
                .count(),
            5
        );
    }
    #[test]
    fn curved_forms_and_bilateral_relief() {
        assert!(ovoid(vec2(0.8, 0.6)) < 0. && ovoid(vec2(0.8, -0.8)) > 0.);
        assert!(u_form(vec2(0., 0.7)) > 0. && u_form(vec2(0., -0.7)) < 0.);
        for i in -30..=30 {
            let p = vec2(i as f32 / 20., 0.37);
            assert_eq!(carving(p), carving(vec2(-p.x, p.y)));
            assert_eq!(s_form(p), s_form(-p));
        }
    }
}
