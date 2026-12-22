//! Where the world is seen from: a map's regions round an origin, as the
//! words the world's library reads (`gpu`): the uniform, each region's
//! record in its slot, the columns and the regions' heads. The same words
//! go to the GPU's buffers and to the library compiled for the CPU, so
//! both see one world.

use std::sync::Arc;

use glam::{DVec3, IVec3};
use crate::art::MaterialFamily;

use super::gpu::{self, NO_WORLD, REGION_WORDS, Table, WORLD_WORDS};
use super::map::{Region, WorldMap};

/// A material family's albedo: what the march multiplies a surface's paint
/// by (a palette white lands around a quarter).
pub fn albedo(family: MaterialFamily) -> f32 {
    use MaterialFamily as F;
    match family {
        F::Rock | F::Wet => 0.25,
        F::Built => 0.24,
        F::Organic => 0.27,
        F::Void | F::Paper | F::Crystal | F::Gas => 0.3,
        F::Water | F::Glass => 0.2,
        F::Cloud => 0.34,
        F::Bark => 0.26,
        F::Edge => 0.12,
        F::Ring => 0.32,
        F::Light => 0.1,
    }
}

/// A view of `map` from `origin`: every point the library is asked is
/// local to the origin.
pub struct View {
    pub seed: u64,
    pub chosen: super::map::Chosen,
    pub origin: DVec3,
    pub table: Table,
    pub least: IVec3,
    pub uniform: [u32; WORLD_WORDS],
    /// `table.regions()` records of `REGION_WORDS` words, by slot.
    pub records: Vec<u32>,
    pub columns: Vec<u32>,
    pub heads: Vec<u32>,
    /// The regions the table holds, by slot.
    pub regions: Vec<Option<Arc<Region>>>,
}

impl View {
    /// The view of `map` from `origin`, its table round the origin.
    pub fn new(map: &WorldMap, origin: DVec3, table: Table) -> Result<View, String> {
        let least = table.least(origin);
        let mut records = vec![0u32; table.regions() * REGION_WORDS];
        let mut regions: Vec<Option<Arc<Region>>> = vec![None; table.regions()];
        let mut pack = |id: IVec3| -> Result<(), String> {
            let region = map.region(id);
            let slot = table.slot(id);
            let record = gpu::record_of(&region, albedo)?;
            if let Some(held) = records.get_mut(slot * REGION_WORDS..(slot + 1) * REGION_WORDS) {
                held.copy_from_slice(&record);
            }
            if let Some(held) = regions.get_mut(slot) {
                *held = Some(region);
            }
            Ok(())
        };
        if map.chosen.course() {
            pack(gpu::course_region(origin))?;
        } else {
            for id in table.ids(least) {
                pack(id)?;
            }
        }
        Ok(View {
            seed: map.seed,
            chosen: map.chosen,
            origin,
            table,
            least,
            uniform: gpu::world_uniform(table, map, origin, least)?,
            records,
            columns: gpu::columns(table, map, origin, least),
            heads: gpu::region_heads(table, origin, regions.iter().flatten().cloned()),
            regions,
        })
    }

    /// CPU view reuse and GPU record uploads must agree on the identity
    /// of the table, including the one occupied slot on a dedicated ride.
    pub fn holds(
        &self,
        seed: u64,
        chosen: super::map::Chosen,
        origin: DVec3,
        table: Table,
    ) -> bool {
        self.seed == seed
            && self.chosen == chosen
            && self.table == table
            && self.least == table.least(origin)
            && (!chosen.course() || gpu::course_region(origin) == gpu::course_region(self.origin))
    }

    /// The same regions seen from a new origin, where the table round it
    /// is the table already held: only the uniform, the columns and the
    /// heads change. `None` where the table would move (make a new view).
    pub fn moved(&self, map: &WorldMap, origin: DVec3) -> Option<Result<View, String>> {
        if !self.holds(map.seed, map.chosen, origin, self.table) {
            return None;
        }
        Some((|| {
            Ok(View {
                seed: self.seed,
                chosen: self.chosen,
                origin,
                table: self.table,
                least: self.least,
                uniform: gpu::world_uniform(self.table, map, origin, self.least)?,
                records: self.records.clone(),
                columns: gpu::columns(self.table, map, origin, self.least),
                heads: gpu::region_heads(
                    self.table,
                    origin,
                    self.regions.iter().flatten().cloned(),
                ),
                regions: self.regions.clone(),
            })
        })())
    }

    /// The region in `slot`, if the table holds one there.
    pub fn region(&self, slot: u32) -> Option<&Arc<Region>> {
        if slot == NO_WORLD {
            return None;
        }
        self.regions.get(crate::num::usize32(slot))?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::BiomeKit;
    use crate::explore::Chosen;

    #[test]
    fn switching_worlds_with_a_fixed_seed_never_reuses_the_previous_records() -> Result<(), String>
    {
        let map = |kit| {
            WorldMap::chosen(
                43,
                Chosen {
                    kit: Some(kit),
                    grow: None,
                },
            )
        };
        let first = map(BiomeKit::MengerSlice);
        let other = map(BiomeKit::Kleinian);
        let view = View::new(&first, DVec3::ZERO, Table::NEAR)?;
        assert!(view.moved(&other, DVec3::ZERO).is_none());
        Ok(())
    }

    /// A dedicated fractal view packs only the active course slot while
    /// preserving the exact table layout and invalidating `moved` if the
    /// course cell shifts.
    #[test]
    fn course_views_pack_only_their_active_slot() -> Result<(), String> {
        let map = WorldMap::chosen(
            43,
            Chosen {
                kit: Some(BiomeKit::Kleinian),
                grow: None,
            },
        );
        let origin = DVec3::new(256.0, 0.0, -256.0);
        let view = View::new(&map, origin, Table::NEAR)?;
        let active: Vec<_> = view.regions.iter().flatten().collect();
        assert_eq!(active.len(), 1);
        let course_id = gpu::course_region(origin);
        let slot = Table::NEAR.slot(course_id);
        assert_eq!(
            view.region(crate::num::index32(slot)).map(|r| r.id),
            Some(course_id)
        );
        // Moving within the same course cell reuses the view; crossing into
        // another cell invalidates `moved` so the new slot is packed.
        assert!(
            view.moved(&map, origin + DVec3::new(128.0, 0.0, 0.0))
                .is_some()
        );
        assert!(
            view.moved(&map, origin + DVec3::new(2_560.0, 0.0, 0.0))
                .is_none()
        );
        Ok(())
    }
}
