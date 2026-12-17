//! Physics, the branch of energy and momentum (`spine::Branch`): its lenses, one file each, and their list.

mod carts;
pub use carts::*;
mod centre_of_mass;
pub use centre_of_mass::*;
mod collisions;
pub use collisions::*;
mod molecules;
pub use molecules::*;
mod dissipation;
pub use dissipation::*;
mod energy_conservation;
pub use energy_conservation::*;
mod hilly_track;
pub use hilly_track::*;
mod impulse;
pub use impulse::*;
mod kinetic_energy;
pub use kinetic_energy::*;
mod mechanical_power;
pub use mechanical_power::*;
mod momentum;
pub use momentum::*;
mod momentum_conservation;
pub use momentum_conservation::*;
mod potential_energy;
pub use potential_energy::*;
mod potential_well;
pub use potential_well::*;
mod rocket;
pub use rocket::*;
mod spring_energy;
pub use spring_energy::*;
mod work;
pub use work::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    WORK,
    KINETIC_ENERGY,
    POTENTIAL_ENERGY,
    SPRING_ENERGY,
    ENERGY_CONSERVATION,
    COASTER,
    POTENTIAL_WELL,
    MECHANICAL_POWER,
    DISSIPATION,
    MOMENTUM,
    IMPULSE,
    MOMENTUM_CONSERVATION,
    CARTS,
    COLLISIONS,
    CENTRE_OF_MASS,
    ROCKET,
];

/// Energies as columns to one scale, side by side from `left`: each a glass from `top` down to
/// `base`, filled as its share of `full` (no more than full), its name over it, its joules under.
pub(crate) fn columns(
    stage: &mut crate::Stage,
    (left, top, base): (f32, f32, f32),
    full: crate::units::Q<crate::units::Joule>,
    bars: &[(crate::units::Q<crate::units::Joule>, crate::Rgb, &str)],
) {
    for (i, &(e, c, name)) in bars.iter().enumerate() {
        let bx = left + 0.15 * i as f32;
        let h = (base - top) * (e.value() / full.value().max(1e-12)).clamp(0., 1.) as f32;
        crate::kit::glass(stage, [bx, top], [bx + 0.1, base]);
        crate::kit::liquid(stage, [bx + 0.005, base - h], [bx + 0.095, base], c, 0.9);
        let (mid, joules) = (bx + 0.05, format!("{} J", crate::short(e.value())));
        stage.tag([mid, base + 0.05], name, c, crate::Anchor::Middle);
        stage.tag([mid, top - 0.03], joules, c, crate::Anchor::Middle);
    }
}
