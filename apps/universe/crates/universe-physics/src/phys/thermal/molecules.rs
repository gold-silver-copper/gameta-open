//! The kernel of matter (the spheres of `energy::collisions`) read as quantities. The kernel
//! keeps bare numbers in its own units (nanometres, picoseconds, daltons, kJ/mol, MPa); each is
//! given its unit here, once, and the lenses of heat read only these.

use crate::math::probability::mean;
use crate::phys::{Ball, Molecules, dot};
use crate::units::*;

/// The spheres' numbers, each in its unit.
pub trait Measured {
    /// The pressure on the far x wall (the lid), averaged over the kernel's span.
    fn lid_pressure(&self) -> Q<Megapascal>;
    /// The pressure on all the walls.
    fn wall_pressure(&self) -> Q<Megapascal>;
    /// The pressure of the second kind on the membrane.
    fn membrane_push(&self) -> Q<Megapascal>;
    /// The volume the centres move in.
    fn space(&self) -> Q<CubicNanometre>;
    /// The temperature the motion has (of one kind, or of all).
    fn motion_temperature(&self, kind: Option<usize>) -> Q<Kelvin>;
    /// The spheres' kinetic energy, summed (of one kind, or of all).
    fn motion_energy(&self, kind: Option<usize>) -> Q<KilojoulePerMole>;
    /// The kernel's clock.
    fn clock(&self) -> Q<Picosecond>;
    /// The molar mass of a kind.
    fn molar(&self, kind: usize) -> Q<GramPerMole>;
    /// How many spheres (of one kind, or of all).
    fn molecules(&self, kind: Option<usize>) -> Q<count::Molecules>;
    /// A sphere's speed.
    fn speed(&self, b: &Ball) -> Q<MetrePerSecond>;
    /// A sphere's velocity along `axis`.
    fn along(&self, b: &Ball, axis: usize) -> Q<MetrePerSecond>;
    /// The box's length along x, where the lid stands.
    fn length(&self) -> Q<Nanometre>;
    /// A sphere's radius.
    fn sphere_radius(&self) -> Q<Nanometre>;
    /// The mean energy of the motion along `axis`, a mole: ½ M ⟨v²⟩ along it.
    fn motion_along(&self, axis: usize) -> Q<KilojoulePerMole>;
}

/// A speed of the kernel (nanometres a picosecond) in metres a second.
const NM_PER_PS: f64 = 1000.;

impl Measured for Molecules {
    fn lid_pressure(&self) -> Q<Megapascal> {
        Q::new(self.piston_pressure())
    }
    fn wall_pressure(&self) -> Q<Megapascal> {
        Q::new(self.pressure())
    }
    fn membrane_push(&self) -> Q<Megapascal> {
        Q::new(self.membrane_pressure())
    }
    fn space(&self) -> Q<CubicNanometre> {
        Q::new(self.volume())
    }
    fn motion_temperature(&self, kind: Option<usize>) -> Q<Kelvin> {
        Q::new(self.temperature(kind))
    }
    fn motion_energy(&self, kind: Option<usize>) -> Q<KilojoulePerMole> {
        Q::new(self.energy(kind))
    }
    fn clock(&self) -> Q<Picosecond> {
        Q::new(self.time)
    }
    fn molar(&self, kind: usize) -> Q<GramPerMole> {
        Q::new(self.mass.get(kind).copied().unwrap_or(1.))
    }
    fn molecules(&self, kind: Option<usize>) -> Q<count::Molecules> {
        Q::new(self.count(kind) as f64)
    }
    fn speed(&self, b: &Ball) -> Q<MetrePerSecond> {
        Q::new(dot(b.v, b.v).sqrt() * NM_PER_PS)
    }
    fn along(&self, b: &Ball, axis: usize) -> Q<MetrePerSecond> {
        Q::new(b.v.get(axis).copied().unwrap_or(0.) * NM_PER_PS)
    }
    fn length(&self) -> Q<Nanometre> {
        Q::new(self.size[0])
    }
    fn sphere_radius(&self) -> Q<Nanometre> {
        Q::new(self.radius)
    }
    fn motion_along(&self, axis: usize) -> Q<KilojoulePerMole> {
        // Daltons times (nanometres a picosecond) squared are kilojoules a mole; the mean over
        // the spheres is expectation's own.
        let each: Vec<f64> = self
            .balls
            .iter()
            .map(|b| 0.5 * self.mass_of(b) * b.v.get(axis).map_or(0., |v| v * v))
            .collect();
        Q::new(mean(&each))
    }
}
