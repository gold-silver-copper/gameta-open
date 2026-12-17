//! `ballistics.rs`'s relation (`ballistics.ron`): a round going through
//! anything loses energy to its drag (density) and its strength (a
//! constant force over its face): dE/dx = -(strength A + density C A E /
//! m). Copied from the old game's `model::ballistics`, its blast left for
//! the grenades.

use std::collections::BTreeMap;

use serde::Deserialize;

/// A projectile's shape, as its drag coefficients are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Deserialize)]
pub enum ShapeFamily {
    Spitzer,
    RoundNose,
    Ball,
    Slug,
    Fragment,
}

/// A jacket's hardness (0..=1, the ricochet angle) and how much it
/// deforms (its face spreads in matter).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, Deserialize)]
pub struct Jacket {
    pub hardness: f32,
    pub deformability: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Coefficients {
    pub air_density_kg_m3: f32,
    pub barrel_efficiency_max: f32,
    pub barrel_efficiency_scale_m: f32,
    pub layer_spread_per_deformability: f32,
    pub ricochet_hardness_reach: f32,
    pub ricochet_restitution_max: f32,
    pub ricochet_friction_soft: f32,
    pub exit_deviation_max_rad: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct RoundLimits {
    /// Below this (J) a round is spent.
    pub spent_j: f32,
    /// A round flies at most this long (s).
    pub lifetime_s: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ballistics {
    drag_coefficients: BTreeMap<ShapeFamily, f32>,
    matter_drag_coefficients: BTreeMap<ShapeFamily, f32>,
    pub model: Coefficients,
    pub rounds: RoundLimits,
}

/// What a projectile is to the relation.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, Deserialize)]
pub struct Projectile {
    pub mass_kg: f32,
    pub calibre_m: f32,
    pub shape: ShapeFamily,
    pub jacket: Jacket,
}

impl Projectile {
    pub fn area(&self) -> f32 {
        let r = self.calibre_m * 0.5;
        std::f32::consts::PI * r * r
    }
}

/// A material as the relation sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatterRow {
    pub density: f32,
    pub strength: f32,
    pub hardness: f32,
}

/// A minute of angle (rad).
pub const MOA_RAD: f32 = std::f32::consts::PI / (180.0 * 60.0);
/// R90 of a Rayleigh distribution in its sigmas.
const RAYLEIGH_R90_SIGMAS: f32 = 2.145_966;

/// One axis's deviation (rad) of a shot from a gun of `diameter_moa`
/// precision (its 90 % circle), by two rolls in [0, 1).
pub fn precision_deviation(diameter_moa: f32, u_radius: f32, u_angle: f32) -> f32 {
    let sigma = diameter_moa.max(0.0) * 0.5 * MOA_RAD / RAYLEIGH_R90_SIGMAS;
    let radius = sigma * (-2.0 * (1.0 - u_radius).max(1e-12).ln()).sqrt();
    radius * (u_angle * std::f32::consts::TAU).cos()
}

/// A layer's resistance: its constant force (N) and its drag (1/m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resistance {
    pub force_n: f32,
    pub drag_per_m: f32,
}

impl Resistance {
    /// The energy left of `energy_j` after `path_m` of it.
    pub fn after(self, energy_j: f32, path_m: f32) -> f32 {
        let (f, k) = (self.force_n, self.drag_per_m);
        let left = if k < 1e-9 {
            energy_j - f * path_m
        } else {
            (energy_j + f / k) * (-k * path_m).exp() - f / k
        };
        left.max(0.0)
    }

    /// The energy it takes to pass `path_m` of it.
    pub fn to_pass(self, path_m: f32) -> f32 {
        let (f, k) = (self.force_n, self.drag_per_m);
        if k < 1e-9 {
            f * path_m
        } else {
            f / k * ((k * path_m).exp() - 1.0)
        }
    }
}

/// What a round does at a layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    Penetrate { residual_j: f32 },
    Ricochet { restitution: f32, friction: f32 },
    Stop,
}

impl Ballistics {
    fn drag(&self, shape: ShapeFamily) -> f32 {
        self.drag_coefficients.get(&shape).copied().unwrap_or(0.5)
    }

    fn matter_drag(&self, shape: ShapeFamily) -> f32 {
        self.matter_drag_coefficients
            .get(&shape)
            .copied()
            .unwrap_or(1.0)
    }

    /// Whether every shape has its coefficients, and the numbers are in
    /// range.
    pub(super) fn problem(&self) -> Option<String> {
        use ShapeFamily::*;
        for shape in [Spitzer, RoundNose, Ball, Slug, Fragment] {
            if !self.drag_coefficients.contains_key(&shape)
                || !self.matter_drag_coefficients.contains_key(&shape)
            {
                return Some(format!("{shape:?}: no drag coefficient"));
            }
        }
        let m = &self.model;
        let positive = [
            m.air_density_kg_m3,
            m.barrel_efficiency_scale_m,
            self.rounds.lifetime_s,
        ];
        (positive.iter().any(|v| !(v.is_finite() && *v > 0.0)))
            .then(|| "model: a size not above 0".into())
    }

    /// The air's drag on it (1/m: dv/dx = -k v).
    pub fn drag_k(&self, p: &Projectile) -> f32 {
        self.model.air_density_kg_m3 * self.drag(p.shape) * p.area() / (2.0 * p.mass_kg.max(1e-6))
    }

    /// Its speed after `distance_m` of air from `v0`.
    pub fn speed_after(&self, p: &Projectile, v0: f32, distance_m: f32) -> f32 {
        v0 * (-self.drag_k(p) * distance_m).exp()
    }

    /// Muzzle velocity (m/s) of a round of `propellant_j` and `mass_kg`
    /// from a barrel `barrel_m` long.
    pub fn muzzle_velocity(&self, propellant_j: f32, mass_kg: f32, barrel_m: f32) -> f32 {
        let m = &self.model;
        let efficiency = m.barrel_efficiency_max
            * (1.0 - (-barrel_m.max(0.0) / m.barrel_efficiency_scale_m).exp());
        (2.0 * propellant_j * efficiency / mass_kg.max(1e-6)).sqrt()
    }

    fn resistance(&self, row: MatterRow, p: &Projectile) -> Resistance {
        let spread = self.model.layer_spread_per_deformability;
        let face = p.area() * (1.0 + p.jacket.deformability * spread);
        Resistance {
            force_n: row.strength * face,
            drag_per_m: row.density * self.matter_drag(p.shape) * face / p.mass_kg.max(1e-6),
        }
    }

    /// Through `path_m` of `row` with `energy_j`, met at `incidence_rad`
    /// from its normal: through (what it keeps), turned off, or stopped.
    pub fn decide(
        &self,
        (energy_j, incidence_rad): (f32, f32),
        (row, path_m): (MatterRow, f32),
        p: &Projectile,
    ) -> Decision {
        let resistance = self.resistance(row, p);
        if energy_j > resistance.to_pass(path_m) {
            return Decision::Penetrate {
                residual_j: resistance.after(energy_j, path_m),
            };
        }
        let hard = (row.hardness * p.jacket.hardness).sqrt().clamp(0.0, 1.0);
        let critical =
            std::f32::consts::FRAC_PI_2 * (1.0 - hard * self.model.ricochet_hardness_reach);
        if hard > 0.0 && incidence_rad > critical {
            return Decision::Ricochet {
                restitution: self.model.ricochet_restitution_max * hard,
                friction: self.model.ricochet_friction_soft * (1.0 - row.hardness.clamp(0.0, 1.0)),
            };
        }
        Decision::Stop
    }

    /// The most a round leaving a layer is turned (rad), by the share of
    /// its energy it lost there.
    pub fn exit_deviation(&self, lost: f32) -> f32 {
        self.model.exit_deviation_max_rad * lost.clamp(0.0, 1.0)
    }
}
