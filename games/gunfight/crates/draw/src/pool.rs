//! The still map's chunk columns as the GPU holds them: one pool of words,
//! each column's record written again only when its matter changed, in the
//! room set aside for it (`bricks`). Window slides evict only trailing columns
//! and upload only newly entered columns, coalescing contiguous writes into
//! minimal buffer transfers.

use crate::moving::Region;
use crate::pack::record;
use crate::still::{StillMap, WCol};
use glam::IVec2;

/// Where a chunk column's record is held in the pool, the room set aside
/// for it, and the generation it was taken at.
#[derive(Debug, Clone, Copy)]
struct Held {
    at: u32,
    room: u32,
    generation: u32,
}

/// A coalesced GPU write into the pool: destination word offset and slice
/// range in `Pool::upload_words`.
#[derive(Debug, Clone, Copy)]
struct Upload {
    at: u32,
    start: usize,
    len: usize,
}

/// The pool emptied when it holds this many words and more than half of
/// them are let go.
const COMPACT_WORDS: u32 = 1 << 22;

/// The still map's chunk columns as the GPU holds them.
#[derive(Default)]
pub struct Pool {
    map: u64,
    window: Option<Region>,
    taken: u32,
    held: Vec<Option<Held>>,
    pub top: u32,
    pub cap: u32,
    pub waste: u32,
    pub slots: Vec<u32>,
    /// Coalesced upload staging buffer and descriptors.
    upload_words: Vec<u32>,
    uploads: Vec<Upload>,
    /// True if the most recent `keep` rebuilt the full active window `[0..top]`.
    pub was_fresh: bool,
    pub slots_changed: bool,
    scratch: Vec<u32>,
}

impl Pool {
    /// The chunk columns built since they last went up, as coalesced records
    /// to write (every one in the window for a new map or compaction; only
    /// newly entered or edited columns on an incremental window slide).
    pub fn keep(&mut self, still: &StillMap, required: Region) {
        // Slots retain their absolute address in the world grid. Only the
        // columns covering the camera, shadows and a travel margin take GPU
        // space. Scale the margin with viewport span so zoomed-out mouse-lead
        // swings do not constantly cross window edges.
        let span = (required.max - required.min).max(IVec2::ZERO);
        let margin = (span / 4).clamp(IVec2::splat(16), IVec2::splat(48));
        let moved = self
            .window
            .is_none_or(|w| !w.min.cmple(required.min).all() || !w.max.cmpge(required.max).all());
        let wasteful = self.top > COMPACT_WORDS && self.waste > self.top / 2;
        let old_window = self.window;
        let mut fresh = still.id != self.map || wasteful || old_window.is_none();
        let window = old_window.filter(|_| !fresh && !moved).unwrap_or(Region {
            min: required.min - margin,
            max: required.max + margin,
        });
        self.window = Some(window);
        if !fresh && moved {
            if let Some(old) = old_window {
                self.evict_outside(still, old, window);
            }
            if self.top > COMPACT_WORDS && self.waste > self.top / 2 {
                fresh = true;
            }
        }
        self.was_fresh = fresh;
        if fresh {
            let (origin, size) = still.grid();
            let n = (size.x * size.y).max(1) as usize;
            self.map = still.id;
            self.taken = still.generation();
            self.held.clear();
            self.held.resize(n, None);
            self.top = 0;
            self.waste = 0;
            self.slots.clear();
            self.slots.resize(n, 0);
            self.uploads.clear();
            self.upload_words.clear();
            self.slots_changed = true;
            for (cc, col) in still.cols_in(window) {
                self.put_col(origin, size.x, cc, col);
            }
            return;
        }
        if moved {
            self.taken = still.generation();
            let (origin, size) = still.grid();
            for (cc, col) in still.cols_in(window) {
                self.put_col(origin, size.x, cc, col);
            }
            return;
        }
        if still.generation() == self.taken {
            return;
        }
        let since = still.changed_since(self.taken);
        self.taken = still.generation();
        let (origin, size) = still.grid();
        match since {
            Some(cols) => {
                for (cc, col) in cols {
                    if !cc.cmpge(window.min).all() || !cc.cmple(window.max).all() {
                        continue;
                    }
                    self.put_col(origin, size.x, cc, col);
                }
            }
            None => {
                for (cc, col) in still.cols_in(window) {
                    self.put_col(origin, size.x, cc, col);
                }
            }
        }
    }

    /// Calls `f(word_offset, words)` for every pending coalesced upload, then
    /// clears the pending upload queue while retaining buffer capacity.
    pub fn drain_uploads(&mut self, mut f: impl FnMut(u32, &[u32])) {
        for u in self.uploads.drain(..) {
            if let Some(words) = self.upload_words.get(u.start..u.start + u.len) {
                f(u.at, words);
            }
        }
        self.upload_words.clear();
    }

    /// Begun again on the next `keep`: everything written anew.
    pub fn forget(&mut self) {
        self.map = 0;
        self.window = None;
    }

    fn evict_outside(&mut self, still: &StillMap, old: Region, keep: Region) {
        let (origin, size) = still.grid();
        let lo = old.min.max(origin);
        let hi = old.max.min(origin + size - IVec2::ONE);
        for y in lo.y..=hi.y {
            let row = ((y - origin.y) * size.x) as usize;
            let y_in = y >= keep.min.y && y <= keep.max.y;
            for x in lo.x..=hi.x {
                if y_in && x >= keep.min.x && x <= keep.max.x {
                    continue;
                }
                let i = row + (x - origin.x) as usize;
                if let Some(h) = self.held.get_mut(i).and_then(Option::take) {
                    self.waste += h.room;
                    if let Some(slot) = self.slots.get_mut(i)
                        && *slot != 0
                    {
                        *slot = 0;
                        self.slots_changed = true;
                    }
                }
            }
        }
    }

    fn put_col(&mut self, origin: IVec2, width: i32, cc: IVec2, col: &WCol) {
        let p = cc - origin;
        let i = (p.y * width + p.x) as usize;
        let Some(held) = self.held.get(i).copied() else {
            return;
        };
        if held.is_some_and(|h| h.generation == col.generation) {
            return;
        }
        record(&col.map, &mut self.scratch);
        let len = self.scratch.len() as u32;
        let (at, room, appended) = match held {
            Some(h) if h.room >= len => (h.at, h.room, false),
            _ => {
                if let Some(h) = held {
                    self.waste += h.room;
                }
                let room = len + len / 8;
                let at = self.top;
                self.top += room;
                (at, room, true)
            }
        };
        if let Some(kept) = self.held.get_mut(i) {
            *kept = Some(Held {
                at,
                room,
                generation: col.generation,
            });
        }
        if let Some(slot) = self.slots.get_mut(i)
            && *slot != at + 1
        {
            *slot = at + 1;
            self.slots_changed = true;
        }
        // Only newly appended tail allocations pad out their own reserved
        // `room`, making sequential appends strictly contiguous; in-place
        // updates never write past `len` and only coalesce on exact adjacency.
        let write_len = if appended {
            room as usize
        } else {
            len as usize
        };
        self.queue_scratch(at, write_len);
    }

    fn queue_scratch(&mut self, at: u32, write_len: usize) {
        let len = self.scratch.len();
        if len == 0 {
            return;
        }
        let pad = write_len.saturating_sub(len);
        if let Some(last) = self.uploads.last_mut()
            && at == last.at + last.len as u32
        {
            self.upload_words.extend_from_slice(&self.scratch);
            self.upload_words.resize(self.upload_words.len() + pad, 0);
            last.len += len + pad;
            return;
        }
        let start = self.upload_words.len();
        self.upload_words.extend_from_slice(&self.scratch);
        self.upload_words.resize(self.upload_words.len() + pad, 0);
        self.uploads.push(Upload {
            at,
            start,
            len: len + pad,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::still::DENSITY;
    use glam::IVec3;
    use gunfight_sim::world::Changes;
    use voxphys::matter::{MaterialId, Object, Voxel};

    #[test]
    fn sliding_window_preserves_overlapping_columns_and_coalesces_uploads() {
        let mut still_obj = Object::new(1.0 / DENSITY);
        let v = Voxel::new(MaterialId(0), 0);
        // Columns across x = 0..40 chunk columns (each 16 voxels).
        for cx in 0..40 {
            still_obj.set(IVec3::new(cx * 16 + 1, 1, 1), Some(v));
        }
        let changes = Changes::default();
        let mut map = StillMap::default();
        map.follow(&still_obj, &changes);
        let (origin, size) = map.grid();
        let slot_of = |pool: &Pool, cx: i32| {
            let p = IVec2::new(cx, 0) - origin;
            pool.slots[(p.y * size.x + p.x) as usize]
        };

        let mut pool = Pool::default();
        // Initial window around x = 0..10 (margin 16 => [-16, 26]).
        pool.keep(
            &map,
            Region {
                min: IVec2::new(0, 0),
                max: IVec2::new(10, 0),
            },
        );
        assert!(pool.was_fresh);
        let mut fresh_calls = 0usize;
        let mut fresh_words = 0usize;
        pool.drain_uploads(|_, words| {
            fresh_calls += 1;
            fresh_words += words.len();
        });
        assert_eq!(
            fresh_calls, 1,
            "fresh build should coalesce into 1 transfer"
        );
        assert!(fresh_words > 0);
        let kept_slot = slot_of(&pool, 20);
        assert_ne!(kept_slot, 0);
        assert_ne!(slot_of(&pool, 0), 0);
        assert_eq!(slot_of(&pool, 35), 0);

        // Slide east to x = 20..30 (new window [4, 46]): col 0 evicted, col 20 kept in-place,
        // cols 27..40 uploaded incrementally without re-uploading col 20.
        pool.keep(
            &map,
            Region {
                min: IVec2::new(20, 0),
                max: IVec2::new(30, 0),
            },
        );
        assert!(!pool.was_fresh);
        assert_eq!(slot_of(&pool, 0), 0, "trailing column evicted");
        assert_eq!(
            slot_of(&pool, 20),
            kept_slot,
            "overlapping column keeps its GPU slot without re-upload"
        );
        assert_ne!(slot_of(&pool, 35), 0, "newly entered column uploaded");
        let mut slide_calls = 0usize;
        let mut slide_words = 0usize;
        pool.drain_uploads(|_, words| {
            slide_calls += 1;
            slide_words += words.len();
        });
        assert_eq!(
            slide_calls, 1,
            "incremental slide should coalesce into 1 transfer"
        );
        assert!(slide_words < fresh_words);
    }

    #[test]
    fn incremental_edits_and_slides_never_clobber_untouched_live_records() {
        let mut still_obj = Object::new(1.0 / DENSITY);
        let a = Voxel::new(MaterialId(0), 1);
        let b = Voxel::new(MaterialId(0), 2);
        // Three adjacent columns: 0, 1 (untouched live record in the middle), 2.
        for cx in 0..3 {
            still_obj.set(IVec3::new(cx * 16 + 2, 2, 1), Some(a));
        }
        // Extra column to exercise a window slide later.
        still_obj.set(IVec3::new(25 * 16 + 2, 2, 1), Some(a));

        let mut changes = Changes::default();
        let mut map = StillMap::default();
        map.follow(&still_obj, &changes);
        let (origin, size) = map.grid();
        let slot_of = |pool: &Pool, cx: i32| {
            let p = IVec2::new(cx, 0) - origin;
            pool.slots[(p.y * size.x + p.x) as usize]
        };

        let mut pool = Pool::default();
        let mut gpu_buf: Vec<u32> = Vec::new();
        let apply = |pool: &mut Pool, gpu_buf: &mut Vec<u32>| {
            let mut calls = 0usize;
            pool.drain_uploads(|at, words| {
                calls += 1;
                let end = at as usize + words.len();
                if gpu_buf.len() < end {
                    gpu_buf.resize(end, 0);
                }
                gpu_buf[at as usize..end].copy_from_slice(words);
            });
            calls
        };

        let r0 = Region {
            min: IVec2::new(0, 0),
            max: IVec2::new(4, 0),
        };
        pool.keep(&map, r0);
        apply(&mut pool, &mut gpu_buf);

        let mid_slot = slot_of(&pool, 1);
        assert_ne!(mid_slot, 0);
        let mid_at = (mid_slot - 1) as usize;
        let mut expected_mid = Vec::new();
        let mid_col = map
            .cols_in(Region {
                min: IVec2::new(1, 0),
                max: IVec2::new(1, 0),
            })
            .next()
            .unwrap()
            .1;
        record(&mid_col.map, &mut expected_mid);
        assert_eq!(
            &gpu_buf[mid_at..mid_at + expected_mid.len()],
            expected_mid.as_slice()
        );

        // Edit columns 0 and 2 on BOTH sides of untouched column 1 in-place.
        for cx in [0, 2] {
            let p = IVec3::new(cx * 16 + 2, 2, 1);
            still_obj.set(p, Some(b));
            let lo = p.truncate().as_vec2() / DENSITY;
            changes.log(lo, lo + glam::Vec2::splat(1.0 / DENSITY));
        }
        map.follow(&still_obj, &changes);
        pool.keep(&map, r0);
        let edit_calls = apply(&mut pool, &mut gpu_buf);
        assert_eq!(
            edit_calls, 2,
            "surrounding in-place edits must NOT bridge across live column 1"
        );
        assert_eq!(slot_of(&pool, 1), mid_slot);
        assert_eq!(
            &gpu_buf[mid_at..mid_at + expected_mid.len()],
            expected_mid.as_slice(),
            "untouched middle record must survive surrounding in-place edits intact"
        );

        // Slide camera east so column 25 enters while column 1 stays inside the window.
        pool.keep(
            &map,
            Region {
                min: IVec2::new(10, 0),
                max: IVec2::new(25, 0),
            },
        );
        apply(&mut pool, &mut gpu_buf);
        assert_eq!(slot_of(&pool, 1), mid_slot);
        assert_eq!(
            &gpu_buf[mid_at..mid_at + expected_mid.len()],
            expected_mid.as_slice(),
            "untouched record must remain intact after incremental window slide"
        );
        assert_ne!(slot_of(&pool, 25), 0);
    }
}
