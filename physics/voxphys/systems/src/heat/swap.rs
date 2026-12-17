//! Running a slice of hot bricks (at once, each brick's gains into slots,
//! folded in slice order), and the swap at a tick's end: every gain taken
//! into its voxel's temperature through its row's enthalpy, holds written,
//! cold bricks let go.

use glam::IVec3;
use rayon::prelude::*;
use voxphys_matter::{Heat, MaterialId, Object};

use super::slice::{self, Ctx, Out};
use super::{COLDEST_C, HOT_K, HOTTEST_C, Rows, Surroundings};
use crate::{Key, Owner, Physics};

/// The fewest bricks run on one thread.
const SMALL_BRICKS: usize = 8;

impl<K: Key> Physics<K> {
    /// The conduction and bare-face exchange of `slice`'s bricks over
    /// `dt` (s), into their gains. Gives the voxels it went through.
    pub(crate) fn run_slice(&mut self, slice: &[(Owner, IVec3)], dt: f32) -> usize {
        let mut voxels = 0;
        let mut from = 0;
        while let Some((owner, _)) = slice.get(from) {
            let owner = *owner;
            let len = slice
                .get(from..)
                .map_or(0, |r| r.iter().take_while(|(o, _)| *o == owner).count());
            let keys: Vec<IVec3> = slice
                .get(from..from + len)
                .unwrap_or(&[])
                .iter()
                .map(|(_, k)| *k)
                .collect();
            from += len.max(1);
            let outs = self.slice_outs(owner, &keys, dt);
            voxels += self.apply_outs(owner, outs);
        }
        voxels
    }

    /// What each of `owner`'s bricks `keys` gives over `dt` (s), in their
    /// order.
    fn slice_outs(&mut self, owner: Owner, keys: &[IVec3], dt: f32) -> Vec<Out> {
        self.heat.rows(self.core.materials());
        self.fire.rows(self.core.materials(), self.air.ambient_c);
        let fire = self
            .fire
            .rows_ref()
            .filter(|_| self.fire.any())
            .map(|rows| crate::fire::FireCtx {
                rows,
                flamed: self.fire.flamed.get(&owner),
            });
        let (Some(rows), Some(k)) = (self.heat.rows.as_ref(), self.key(owner)) else {
            return Vec::new();
        };
        let (Some(object), Some(pose)) = (self.core.scene().object(k), self.core.scene().pose(k))
        else {
            return Vec::new();
        };
        let ctx = Ctx {
            owner,
            object,
            pose,
            rows,
            listed: self.heat.tick.listed.get(&owner).map_or(&[], Vec::as_slice),
            dt,
            ambient_c: self.air.ambient_c,
            loss: self.air.surface_loss,
            surroundings: self.heat.surroundings.as_deref(),
            layer: None,
            fire,
        };
        let view = if ctx.surroundings.is_none() {
            self.layer_view(owner)
        } else {
            None
        };
        let ctx = Ctx {
            surroundings: ctx
                .surroundings
                .or_else(|| view.as_ref().map(|v| v as &dyn Surroundings)),
            layer: view.as_ref(),
            ..ctx
        };
        keys.par_iter()
            .with_min_len(SMALL_BRICKS)
            .filter_map(|k| slice::brick(&ctx, *k))
            .collect()
    }

    /// `outs` folded into `owner`'s gains, in order, and booked. Gives the
    /// voxels they went through.
    fn apply_outs(&mut self, owner: Owner, outs: Vec<Out>) -> usize {
        let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) else {
            return 0;
        };
        let heat = &mut object.layers_mut().heat;
        let mut voxels = 0;
        for out in outs {
            if let Some(brick) = heat.brick_mut(out.key) {
                for (i, g) in &out.own {
                    if let Some(h) = brick.get_mut(usize::from(*i)) {
                        h.gain += *g;
                    }
                }
            }
            let mut far = out.far.iter().peekable();
            while let Some(key) = far.peek().map(|f| f.0) {
                let k = IVec3::from_array(key);
                heat.keep_brick(k);
                let mut brick = heat.brick_mut(k);
                while let Some((_, i, g)) = far.next_if(|f| f.0 == key) {
                    if let Some(h) = brick
                        .as_deref_mut()
                        .and_then(|b| b.get_mut(usize::from(*i)))
                    {
                        h.gain += *g;
                    }
                }
            }
            self.fire
                .read
                .extend(out.fuel.iter().map(|r| (owner, out.key, *r)));
            let (ledger, tick) = (&mut self.heat.ledger, &mut self.heat.tick);
            ledger.air += out.air;
            ledger.released += out.released;
            // (What the burning faces gasified left the voxels at once.)
            ledger.boiled += out.fuel.iter().map(|r| r.gasify.max(0.0)).sum::<f64>();
            self.layer.faces.extend(out.booked);
            tick.rate = tick.rate.max(out.rate);
            tick.voxels += out.voxels;
            tick.faces += out.faces;
            voxels += out.voxels;
        }
        voxels
    }

    /// The tick's end: each gain taken into its voxel's temperature, the
    /// holds written, the bricks gone cold let go (their heat settled).
    pub(crate) fn swap(&mut self) {
        self.fire_before_swap();
        let ambient = self.air.ambient_c;
        self.heat.rows(self.core.materials());
        let mut hot = 0;
        for owner in self.owners() {
            let Some(rows) = self.heat.rows.as_ref() else {
                return;
            };
            let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) else {
                continue;
            };
            if object.layers().heat.is_empty() {
                continue;
            }
            let mut heat = std::mem::take(&mut object.layers_mut().heat);
            let mut swapped: Vec<(IVec3, Swapped)> = {
                let object: &Object = object;
                let mut bricks: Vec<(IVec3, &mut [Heat; 512])> = heat.bricks_mut().collect();
                bricks
                    .par_iter_mut()
                    .with_min_len(SMALL_BRICKS)
                    .map(|(k, b)| (*k, swap_brick((object, rows), *k, b, ambient)))
                    .collect()
            };
            // (Matter past the temperature it falls out at is due to go,
            // knocked out by `give_way` as a voxel burnt through is.)
            for (key, s) in &mut swapped {
                for (p, row) in std::mem::take(&mut s.falls) {
                    let at = *key * 8 + p;
                    self.fire.due.insert((owner, at.to_array()), (row, None));
                }
            }
            for (key, s) in swapped {
                self.heat.ledger.gone += s.gone;
                if s.cold {
                    heat.remove_brick(key);
                    self.heat.ledger.settled += s.settled;
                }
            }
            hot += heat.bricks_len();
            object.layers_mut().heat = heat;
        }
        let holds: Vec<((Owner, [i32; 3]), f32)> =
            self.heat.holds.iter().map(|(k, t)| (*k, *t)).collect();
        for ((owner, p), t) in holds {
            let p = IVec3::from_array(p);
            let thermal = self
                .heat
                .rows
                .as_ref()
                .zip(self.object(owner))
                .is_some_and(|(r, o)| o.get(p).is_some_and(|v| r.get(v.material).is_some()));
            if thermal {
                self.write_hold(owner, p, t);
            } else {
                self.heat.holds.remove(&(owner, p.to_array()));
            }
        }
        self.busy.holds = self.heat.holds.len();
        self.fire_after_swap();
        self.heat.swaps += 1;
        let kept = !self.heat.holds.is_empty() || self.heat.surroundings.is_some();
        self.busy.hot_bricks = hot + usize::from(kept);
    }
}

/// What swapping a brick did: the heat lost to the clamps or to voxels
/// with no row to hold it (J), and whether it went cold (every voxel
/// within `HOT_K` of ambient, none of it drawn away from ambient this
/// tick), with the heat it held then (J).
#[derive(Debug, Clone, Default)]
struct Swapped {
    gone: f64,
    cold: bool,
    settled: f64,
    /// Its voxels past the temperature they fall out at (in the brick),
    /// and their rows.
    falls: Vec<(IVec3, MaterialId)>,
}

/// Brick `key`'s gains taken into its temperatures (the object's rows
/// read), ambient `ambient_c`.
fn swap_brick(
    (object, rows): (&Object, &Rows),
    key: IVec3,
    brick: &mut [Heat; 512],
    ambient_c: f32,
) -> Swapped {
    let read = object.brick_reader(key);
    let kg = f64::from(object.voxel_m()).powi(3);
    let row_at = |i: usize| {
        read.and_then(|r| r.get(i))
            .and_then(|v| rows.get(v.material))
    };
    let mut out = Swapped {
        cold: true,
        ..Swapped::default()
    };
    let mut away = 0.0;
    for (i, h) in brick.iter_mut().enumerate() {
        if *h == Heat::default() {
            continue;
        }
        let Some(row) = row_at(i) else {
            // (Nothing here holds heat: what it had leaves.)
            out.gone += f64::from(h.gain);
            *h = Heat::default();
            continue;
        };
        let m = kg * f64::from(row.kg_m3);
        if h.gain != 0.0 && m > 0.0 {
            let c = &row.thermal.specific_heat;
            let t = c.step(ambient_c + h.theta, f64::from(h.gain) / m);
            let kept = if t.is_nan() {
                ambient_c
            } else {
                t.clamp(COLDEST_C, HOTTEST_C)
            };
            if kept != t {
                let e = c.integral(ambient_c + h.theta) + f64::from(h.gain) / m;
                out.gone += m * (e - c.integral(kept));
            }
            h.theta = kept - ambient_c;
        } else if m <= 0.0 {
            out.gone += f64::from(h.gain);
        }
        if let Some(falls) = row.falls_c
            && ambient_c + h.theta >= falls
            && let Some(v) = read.and_then(|r| r.get(i))
        {
            let i = i as i32;
            out.falls
                .push((IVec3::new(i % 8, (i / 8) % 8, i / 64), v.material));
        }
        away += f64::from(h.gain) * f64::from(h.theta);
        h.gain = 0.0;
        if h.theta.abs() >= HOT_K {
            out.cold = false;
        }
    }
    // (A brick still warming, or cooling below ambient, is kept: what a
    // tick hands a cold brick beside a hot one is less than the mark.)
    out.cold &= away <= 0.0;
    if out.cold {
        for (i, h) in brick.iter().enumerate() {
            if let Some(row) = row_at(i).filter(|_| h.theta != 0.0) {
                out.settled += row.energy(kg * f64::from(row.kg_m3), h.theta, ambient_c);
            }
        }
    }
    out
}
