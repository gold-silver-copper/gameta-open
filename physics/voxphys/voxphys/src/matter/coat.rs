//! Coats: matter thinner than a voxel on one
//! voxel, a material and how much of it lies there (kg: a stain, a dust). Kept
//! sparse in each object, gone with the voxel.

use std::collections::BTreeMap;

use glam::IVec3;

use crate::matter::layer::cell_of;
use crate::matter::{BRICK, MaterialId, Object};

/// What coats a voxel: the matter laid on it last (and how much, kg).
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Coat {
    pub laid: Option<(MaterialId, f32)>,
}

/// An object's coats, by brick (keyed as its bricks are, in sorted key
/// order), each brick's by cell (x fastest, then y, then z), sorted.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Coats {
    bricks: BTreeMap<[i32; 3], Vec<(u16, Coat)>>,
    len: usize,
}

impl Coats {
    pub(crate) fn get(&self, p: IVec3) -> Option<Coat> {
        let (key, i) = cell_of(p);
        let cells = self.bricks.get(&key)?;
        let at = cells.binary_search_by_key(&(i as u16), |(c, _)| *c).ok()?;
        cells.get(at).map(|(_, c)| *c)
    }

    /// Sets the coat at `p` to what `f` makes of the one there (`None` if
    /// there is none).
    fn update(&mut self, p: IVec3, f: impl FnOnce(Option<Coat>) -> Coat) {
        let (key, i) = cell_of(p);
        let cells = self.bricks.entry(key).or_default();
        match cells.binary_search_by_key(&(i as u16), |(c, _)| *c) {
            Ok(at) => {
                if let Some((_, c)) = cells.get_mut(at) {
                    *c = f(Some(*c));
                }
            }
            Err(at) => {
                cells.insert(at, (i as u16, f(None)));
                self.len += 1;
            }
        }
    }

    pub(crate) fn insert(&mut self, p: IVec3, coat: Coat) {
        self.update(p, |_| coat);
    }

    pub(crate) fn remove(&mut self, p: IVec3) -> Option<Coat> {
        let (key, i) = cell_of(p);
        let cells = self.bricks.get_mut(&key)?;
        let at = cells.binary_search_by_key(&(i as u16), |(c, _)| *c).ok()?;
        let (_, coat) = cells.remove(at);
        if cells.is_empty() {
            self.bricks.remove(&key);
        }
        self.len -= 1;
        Some(coat)
    }

    /// Brick `key`'s coats, taken out whole.
    pub(crate) fn remove_brick(&mut self, key: IVec3) -> Option<Vec<(u16, Coat)>> {
        let cells = self.bricks.remove(&key.to_array())?;
        self.len -= cells.len();
        Some(cells)
    }

    /// Brick `key`'s coats put in whole, in place of what was there.
    pub(crate) fn insert_brick(&mut self, key: IVec3, cells: Vec<(u16, Coat)>) {
        self.len += cells.len();
        if let Some(was) = self.bricks.insert(key.to_array(), cells) {
            self.len -= was.len();
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(crate) fn brick(&self, key: IVec3) -> Option<&[(u16, Coat)]> {
        self.bricks.get(&key.to_array()).map(Vec::as_slice)
    }

    /// Every coat, by voxel, brick by brick in key order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (IVec3, Coat)> + '_ {
        self.bricks.iter().flat_map(|(key, cells)| {
            let base = IVec3::from_array(*key) * BRICK;
            cells.iter().map(move |(i, c)| {
                let i = i32::from(*i);
                (
                    base + IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK)),
                    *c,
                )
            })
        })
    }
}

impl Object {
    /// What coats voxel `p`.
    pub fn coat(&self, p: IVec3) -> Option<Coat> {
        self.coats.get(p)
    }

    /// Brick `key`'s coats, each by its cell (x fastest, then y, then z),
    /// sorted by cell.
    pub fn brick_coats(&self, key: IVec3) -> Option<&[(u16, Coat)]> {
        self.coats.brick(key)
    }

    /// Every coat, by voxel, in the voxels' order.
    pub fn coats(&self) -> Vec<(IVec3, Coat)> {
        let mut out: Vec<(IVec3, Coat)> = self.coats.iter().collect();
        out.sort_unstable_by_key(|(p, _)| (p.z, p.y, p.x));
        out
    }

    /// Lays `kg` of `material` on voxel `p`, if it is matter: on what of it
    /// lies there, more of it; on another, over it (what shows is what was
    /// laid last).
    pub fn lay_coat(&mut self, p: IVec3, material: MaterialId, kg: f32) {
        if self.get(p).is_none() || kg <= 0.0 {
            return;
        }
        self.coats.update(p, |was| Coat {
            laid: Some(match was.and_then(|c| c.laid) {
                Some((m, was)) if m == material => (m, was + kg),
                _ => (material, kg),
            }),
        });
        self.coat_edits.push(p);
        self.coat_stamp = self.coat_stamp.wrapping_add(1);
    }

    /// Takes voxel `p`'s coat off (stripped), giving what it was.
    pub fn strip_coat(&mut self, p: IVec3) -> Option<Coat> {
        let coat = self.coats.remove(p)?;
        self.coat_edits.push(p);
        self.coat_stamp = self.coat_stamp.wrapping_add(1);
        Some(coat)
    }

    /// Monotonic counter bumped whenever any coat changes.
    pub fn coat_stamp(&self) -> u64 {
        self.coat_stamp
    }

    /// Whether any voxel is coated.
    pub fn has_coats(&self) -> bool {
        !self.coats.is_empty()
    }

    /// The voxels whose coats changed since this was last asked, each once.
    pub fn take_coat_edits(&mut self) -> Vec<IVec3> {
        let mut edits = std::mem::take(&mut self.coat_edits);
        let mut seen = crate::matter::Set::default();
        edits.retain(|p| seen.insert(*p));
        edits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::Voxel;

    /// A coat lies on matter only, adds up of one material, is covered by
    /// another, and goes with its voxel.
    #[test]
    fn a_coat_lies_on_its_voxel_and_goes_with_it() {
        let mut o = Object::new(0.1);
        let (p, blood, soot) = (IVec3::new(1, 2, 3), MaterialId(1), MaterialId(2));
        o.lay_coat(p, blood, 1.0);
        assert_eq!(o.coat(p), None, "nothing to lie on");
        o.set(p, Some(Voxel::new(MaterialId(0), 0)));
        o.lay_coat(p, blood, 1.0);
        o.lay_coat(p, blood, 0.5);
        assert_eq!(o.coat(p).and_then(|c| c.laid), Some((blood, 1.5)));
        o.lay_coat(p, soot, 0.1);
        assert_eq!(o.coat(p).and_then(|c| c.laid), Some((soot, 0.1)));
        o.set(p, None);
        assert_eq!(o.coat(p), None);
        assert_eq!(o.take_coat_edits(), vec![p]);
    }
}
