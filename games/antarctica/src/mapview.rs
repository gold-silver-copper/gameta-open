//! The map screen's picture: the continent from the 4 km data, shaded as
//! relief under a light from the upper left, rock dark, the sea ink.

use antarctica::tiles::{Level, Tile};

/// The part of the map the picture shows: a square of the 4 km tile, metres.
pub const SHOWN: f64 = 2_900_000.0;

/// Map metres at the picture's point `u`, `v` (0..1 from the top left).
pub fn at(u: f64, v: f64) -> (f64, f64) {
    (-SHOWN + u * 2.0 * SHOWN, SHOWN - v * 2.0 * SHOWN)
}

/// Where map metres `x`, `y` fall on the picture (0..1 from the top left).
pub fn place(x: f64, y: f64) -> (f64, f64) {
    ((x + SHOWN) / (2.0 * SHOWN), (SHOWN - y) / (2.0 * SHOWN))
}

/// The picture, `size` pixels square, RGBA (sRGB).
pub fn picture(t: &Tile, size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let cell = Level::Continent.cell();
    let h = |x: f64, y: f64| t.height(x, y).unwrap_or(0.0);
    let px = 2.0 * SHOWN / f64::from(size);
    for j in 0..size {
        for i in 0..size {
            let (x, y) = at(
                (f64::from(i) + 0.5) / f64::from(size),
                (f64::from(j) + 0.5) / f64::from(size),
            );
            let sea = t.sea_at(x, y).unwrap_or(true);
            let rgb = if sea {
                [6.0, 12.0, 22.0]
            } else {
                let d = cell.max(px);
                let gx = (h(x + d, y) - h(x - d, y)) / (2.0 * d as f32);
                let gy = (h(x, y + d) - h(x, y - d)) / (2.0 * d as f32);
                // Exaggerated, so the plateau's gentle domes show.
                let n = glam::Vec3::new(-gx * 40.0, -gy * 40.0, 1.0).normalize();
                let light = glam::Vec3::new(-0.6, 0.6, 0.55).normalize();
                let shade = n.dot(light).clamp(0.0, 1.0);
                let height = (h(x, y) / 4200.0).clamp(0.0, 1.0);
                let rock = t.rock(x, y).unwrap_or(0.0).clamp(0.0, 1.0);
                let snow = [
                    150.0 + 95.0 * shade - 30.0 * height,
                    165.0 + 85.0 * shade - 20.0 * height,
                    190.0 + 65.0 * shade,
                ];
                let stone = [
                    40.0 + 40.0 * shade,
                    32.0 + 32.0 * shade,
                    28.0 + 26.0 * shade,
                ];
                let r = (rock * 3.0).min(1.0);
                [
                    snow[0] + (stone[0] - snow[0]) * r,
                    snow[1] + (stone[1] - snow[1]) * r,
                    snow[2] + (stone[2] - snow[2]) * r,
                ]
            };
            out.extend(rgb.iter().map(|c| c.clamp(0.0, 255.0) as u8));
            out.push(255);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_on_the_map_comes_back() {
        for (x, y) in [
            (0.0, 0.0),
            (395_400.0, -1_293_300.0),
            (-1_247_100.0, 95_600.0),
        ] {
            let (u, v) = place(x, y);
            let (bx, by) = at(u, v);
            assert!((bx - x).abs() < 1e-6 && (by - y).abs() < 1e-6);
        }
        // North on the map (+y) is up on the picture.
        assert!(place(0.0, 1e6).1 < place(0.0, -1e6).1);
    }
}
