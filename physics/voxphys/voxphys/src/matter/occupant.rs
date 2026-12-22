//! What a smeared voxel's matter is, as its neighbours of its own row show
//! it: a block, a panel or a bar. A voxel of fill `f < 1` stands for less
//! matter than its cube, laid out as the thing it is part of: a panel's
//! plate fills its voxel across but only `f` of it through, a bar's rod
//! runs through it along its axis over `f` of its cross-section. Heat and
//! load read the area matter has across a face and the length of its path
//! from it.

use glam::IVec3;

use crate::matter::{Object, Voxel};

/// How a voxel's matter lies in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occupant {
    /// A block: its row beside it along every axis (a smeared solid), or
    /// along none (a lump on its own).
    Solid,
    /// A panel's, with no neighbour of its row along this axis (its
    /// normal; 0 x, 1 y, 2 z) and some along both others.
    Panel(u8),
    /// A bar's, with neighbours of its row along this axis only.
    Bar(u8),
}

impl Occupant {
    /// The share of a voxel's face across axis `a` its matter has (of
    /// `s²`), and the share of `s` its path along `a` is, for a voxel of
    /// fill `fill`: a block's whole face and length when full (`fill` 1)
    /// and a smeared block's `fill` of its face; a panel's whole face and
    /// `fill` of the length through it, `fill` of the face along it; a
    /// bar's `fill` of the face.
    pub fn across(self, a: u8, fill: f32) -> (f32, f32) {
        let fill = fill.clamp(0.0, 1.0);
        match self {
            Occupant::Panel(n) if n == a => (1.0, fill),
            Occupant::Solid if fill >= 1.0 => (1.0, 1.0),
            _ => (fill, 1.0),
        }
    }
}

impl Object {
    /// How voxel `p`'s matter lies in it (`Occupant`), by which of its face
    /// neighbours `same` says are of its own row.
    pub fn occupant(&self, p: IVec3, same: impl Fn(Voxel) -> bool) -> Occupant {
        let mine = |q: Option<IVec3>| q.and_then(|q| self.get(q)).is_some_and(&same);
        let shift = |e: IVec3| {
            Some(IVec3::new(
                p.x.checked_add(e.x)?,
                p.y.checked_add(e.y)?,
                p.z.checked_add(e.z)?,
            ))
        };
        let alone = IVec3::AXES.map(|e| !mine(shift(e)) && !mine(shift(-e)));
        match alone {
            [true, false, false] => Occupant::Panel(0),
            [false, true, false] => Occupant::Panel(1),
            [false, false, true] => Occupant::Panel(2),
            [false, true, true] => Occupant::Bar(0),
            [true, false, true] => Occupant::Bar(1),
            [true, true, false] => Occupant::Bar(2),
            _ => Occupant::Solid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::MaterialId;

    /// A content contract: a plate one voxel thick reads as a panel with
    /// its normal through its thickness, a rod as a bar along it, a block
    /// as a solid; and the areas and paths are §3.3's table.
    #[test]
    fn a_plate_is_a_panel_and_a_rod_a_bar() {
        let mut o = Object::new(0.1);
        let (plate, rod) = (Voxel::new(MaterialId(0), 0), Voxel::new(MaterialId(1), 0));
        for x in 0..4 {
            for y in 0..4 {
                o.set(IVec3::new(x, y, 0), Some(plate));
            }
        }
        for z in 1..5 {
            o.set(IVec3::new(1, 1, z), Some(rod));
        }
        let of = |m: MaterialId| move |v: Voxel| v.material == m;
        let at = IVec3::new(2, 2, 0);
        assert_eq!(o.occupant(at, of(MaterialId(0))), Occupant::Panel(2));
        assert_eq!(
            o.occupant(IVec3::new(1, 1, 3), of(MaterialId(1))),
            Occupant::Bar(2)
        );
        assert_eq!(
            o.occupant(at, |_| true),
            Occupant::Panel(2),
            "the rod is beside one cell only"
        );
        assert_eq!(Occupant::Panel(2).across(2, 0.4), (1.0, 0.4));
        assert_eq!(Occupant::Panel(2).across(0, 0.4), (0.4, 1.0));
        assert_eq!(Occupant::Bar(2).across(2, 0.2), (0.2, 1.0));
        assert_eq!(Occupant::Solid.across(1, 1.0), (1.0, 1.0));
    }

    #[test]
    fn occupant_at_coordinate_limits_does_not_overflow_or_wrap() {
        let mut o = Object::new(0.1);
        let v = Voxel::new(MaterialId(0), 0);
        // Place voxels at opposite limits so wrapping +1/-1 would falsely see a neighbour.
        let hi = IVec3::new(i32::MAX, 0, 0);
        let lo = IVec3::new(i32::MIN, 0, 0);
        o.set(hi, Some(v));
        o.set(lo, Some(v));
        // Neither has a neighbour along any axis -> Solid (isolated), and no panic.
        assert_eq!(o.occupant(hi, |_| true), Occupant::Solid);
        assert_eq!(o.occupant(lo, |_| true), Occupant::Solid);
        // Add real neighbours along Y and Z at i32::MAX; X must still be alone -> Panel(0).
        o.set(IVec3::new(i32::MAX, 1, 0), Some(v));
        o.set(IVec3::new(i32::MAX, 0, 1), Some(v));
        assert_eq!(o.occupant(hi, |_| true), Occupant::Panel(0));
        // Same at i32::MIN along Y and Z; X must still be alone -> Panel(0).
        o.set(IVec3::new(i32::MIN, -1, 0), Some(v));
        o.set(IVec3::new(i32::MIN, 0, -1), Some(v));
        assert_eq!(o.occupant(lo, |_| true), Occupant::Panel(0));
    }
}
