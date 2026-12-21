//! Shared physical and ornamental parameters, in equatorial radii.
pub const HEIGHT: f32 = 1.32;
pub const TAPER: f32 = 0.16;
pub const PETALS: u32 = 8;
const PALETTE: [[u8; 3]; 5] = [
    [255, 242, 210],
    [244, 184, 40],
    [200, 29, 37],
    [28, 107, 66],
    [12, 11, 22],
];

/// Dye held under a seal cannot be displaced by a later bath.
pub fn dyes(bath: usize) -> [[f32; 4]; 5] {
    std::array::from_fn(|seal| {
        let [r, g, b] = PALETTE
            .get(seal.min(bath))
            .copied()
            .unwrap_or_default()
            .map(|v| (f32::from(v) / 255.).powf(2.2));
        [r, g, b, 1.]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    #[test]
    fn seal_is_irreversible() {
        for bath in 1..5 {
            for (seal, (a, b)) in dyes(bath - 1).iter().zip(dyes(bath)).enumerate() {
                assert_eq!(*a == b, seal < bath);
            }
        }
    }
    #[test]
    fn sphere_maps_to_shell_with_a_broader_base() {
        for i in 1..100 {
            let y = i as f32 / 100.;
            let radius = |h: f32| (1. - h * h).sqrt() * (1. - TAPER * h);
            assert!(radius(-y) > radius(y));
            let p = Vec2::new(radius(y), HEIGHT * y);
            assert!((Vec2::new(p.x / (1. - TAPER * y), p.y / HEIGHT).length() - 1.).abs() < 1e-6);
        }
    }
    #[test]
    fn dihedral_fold_is_invariant_under_generators() {
        let sector = std::f32::consts::TAU / PETALS as f32;
        let fold = |a: f32| ((a + sector * 0.5).rem_euclid(sector) - sector * 0.5).abs();
        for n in -100..100 {
            let a = n as f32 * 0.033;
            for b in [-a, a + sector] {
                assert!((fold(a) - fold(b)).abs() < 1e-6);
            }
        }
    }
}
