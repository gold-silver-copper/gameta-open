//! Molecules in three dimensions: what a lens puts in the `molecule` scene's buffer (atoms,
//! bonds, electron domains, dipole arrows, a shared electron's wave), laid out as
//! `solid/molecule.wgsl` reads it. Every place and size is handed in from the model.

use crate::solid::{Solid, View};

/// The materials the scene's atoms may wear (`atlas-solid`'s list).
pub mod mat {
    /// Carbon: near black.
    pub const CARBON: f32 = 0.;
    /// A pale atom (hydrogen).
    pub const PALE: f32 = 13.;
    pub const BLUE: f32 = 19.;
    pub const RED: f32 = 20.;
    pub const GREEN: f32 = 9.;
    pub const VIOLET: f32 = 12.;
    pub const GOLD: f32 = 2.;
    /// Glowing: a bare proton.
    pub const HOT: f32 = 8.;
    /// Lit blue: the atom picked out.
    pub const PICKED: f32 = 4.;
}

pub const ATOMS: usize = 16;
pub const BONDS: usize = 64;
pub const LOBES: usize = 96;
pub const ARROWS: usize = 120;
pub const PSI: usize = 200;
pub const MAX_ATOMS: usize = 8;
pub const MAX_LOBES: usize = 6;
pub const MAX_ARROWS: usize = 6;
pub const MAX_PSI: usize = 128;
pub const CURVE: usize = 340;
pub const MAX_CURVE: usize = 64;

/// A point of the panel behind (0..1 across, 0..1 up on its face) in the scene.
pub fn panel_point(u: f32, v: f32) -> [f32; 3] {
    [
        ((u * 0.9 + 0.05) * 2. - 1.) * 2.0,
        0.9 + ((v * 0.84 + 0.08) * 2. - 1.) * 0.85,
        -2.57,
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atom {
    pub at: [f32; 3],
    pub radius: f32,
    pub material: f32,
    /// The size of its partial charge, 0..1, drawn as a halo.
    pub charge: f32,
}

/// A shared electron: two protons `apart` on the x axis, ψ1s sampled out to `reach`, in
/// phase (`sum`) or out of phase.
#[derive(Clone, Debug, PartialEq)]
pub struct Cloud {
    pub sum: bool,
    pub apart: f32,
    pub reach: f32,
    pub psi: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mol {
    pub atoms: Vec<Atom>,
    /// The two atoms, the order, the stick's radius.
    pub bonds: Vec<(usize, usize, u8, f32)>,
    /// From atom 0: a unit direction and a length.
    pub lobes: Vec<([f32; 3], f32)>,
    /// From, to, and whether it is the net moment.
    pub arrows: Vec<([f32; 3], [f32; 3], bool)>,
    pub cloud: Option<Cloud>,
    /// A curve on a panel behind (samples 0..1 up) and a ball on it (0..1 across, up).
    pub curve: Option<(Vec<f32>, [f32; 2])>,
    pub floor: f32,
}

impl Mol {
    /// The radius of a ball round the origin holding every atom and arrow.
    pub fn bound(&self) -> f32 {
        let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let atoms = self.atoms.iter().map(|a| len(a.at) + a.radius);
        let arrows = self
            .arrows
            .iter()
            .flat_map(|a| [len(a.0), len(a.1)])
            .map(|r| r + 0.15);
        atoms.chain(arrows).fold(0.1, f32::max) + 0.1
    }
    /// The scene's state, in the layout the shader reads.
    pub fn solid(&self, view: View) -> Solid {
        let mut s = Solid::new("molecule", view);
        let atoms = self.atoms.len().min(MAX_ATOMS);
        s.put(0, atoms as f32);
        s.put(1, self.bonds.len().min(8) as f32);
        s.put(2, self.lobes.len().min(MAX_LOBES) as f32);
        s.put(7, self.arrows.len().min(MAX_ARROWS) as f32);
        s.put(8, self.floor);
        s.put(9, self.bound());
        for (i, a) in self.atoms.iter().take(MAX_ATOMS).enumerate() {
            let b = ATOMS + 6 * i;
            for (k, v) in [a.at[0], a.at[1], a.at[2], a.radius, a.material, a.charge]
                .into_iter()
                .enumerate()
            {
                s.put(b + k, v);
            }
        }
        for (j, (p, q, order, r)) in self.bonds.iter().take(8).enumerate() {
            let b = BONDS + 4 * j;
            for (k, v) in [*p as f32, *q as f32, f32::from(*order), *r]
                .into_iter()
                .enumerate()
            {
                s.put(b + k, v);
            }
        }
        for (k, (d, len)) in self.lobes.iter().take(MAX_LOBES).enumerate() {
            let b = LOBES + 4 * k;
            for (i, v) in [d[0], d[1], d[2], *len].into_iter().enumerate() {
                s.put(b + i, v);
            }
        }
        for (a, (from, to, net)) in self.arrows.iter().take(MAX_ARROWS).enumerate() {
            let b = ARROWS + 8 * a;
            let kind = if *net { 1. } else { 0. };
            for (i, v) in [from[0], from[1], from[2], to[0], to[1], to[2], kind]
                .into_iter()
                .enumerate()
            {
                s.put(b + i, v);
            }
        }
        if let Some((samples, at)) = &self.curve {
            s.put(10, samples.len().min(MAX_CURVE) as f32);
            s.put(11, at[0]);
            s.put(12, at[1]);
            for (i, v) in samples.iter().take(MAX_CURVE).enumerate() {
                s.put(CURVE + i, *v);
            }
        }
        if let Some(c) = &self.cloud {
            s.put(3, if c.sum { 1. } else { -1. });
            s.put(4, c.apart);
            s.put(5, c.psi.len().min(MAX_PSI) as f32);
            s.put(6, c.reach);
            for (i, v) in c.psi.iter().take(MAX_PSI).enumerate() {
                s.put(PSI + i, *v);
            }
        }
        s
    }
}

/// A view from the front, a little raised.
pub fn view(distance: f32) -> View {
    View {
        at: [0., 0., 0.],
        distance,
        yaw: 0.35,
        pitch: 0.32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buffer_holds_each_atom_bond_lobe_and_arrow_where_the_shader_reads_it() {
        let m = Mol {
            atoms: vec![
                Atom {
                    at: [0.1, 0.2, 0.3],
                    radius: 0.3,
                    material: mat::CARBON,
                    charge: 0.,
                },
                Atom {
                    at: [1., 0., 0.],
                    radius: 0.2,
                    material: mat::GREEN,
                    charge: 0.5,
                },
            ],
            bonds: vec![(0, 1, 2, 0.05)],
            lobes: vec![([0., 1., 0.], 1.2)],
            arrows: vec![([0.; 3], [0., 0., 1.], true)],
            cloud: None,
            curve: None,
            floor: -1.,
        };
        let s = m.solid(view(5.));
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        assert_eq!((d(0), d(1), d(2), d(7), d(8)), (2., 1., 1., 1., -1.));
        assert_eq!((d(ATOMS + 6), d(ATOMS + 9), d(ATOMS + 11)), (1., 0.2, 0.5));
        assert_eq!((d(BONDS), d(BONDS + 1), d(BONDS + 2)), (0., 1., 2.));
        assert_eq!((d(LOBES + 1), d(LOBES + 3)), (1., 1.2));
        assert_eq!((d(ARROWS + 5), d(ARROWS + 6)), (1., 1.));
        assert!(s.data.len() <= atlas_solid_room());
    }

    fn atlas_solid_room() -> usize {
        PSI + MAX_PSI
    }
}
