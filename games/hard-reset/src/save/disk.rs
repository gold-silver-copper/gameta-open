//! One stable lock file, separate from the files replaced by atomic rename.
//! A first write reserves a previously empty namespace in the index. Only
//! that map's slot zero with the matching serial can complete a reservation.
use super::{INDEX, Index, Map, Session, content};
use std::fs::{self, File};
use std::path::Path;

pub(super) struct Locked<'a> {
    root: &'a Path,
    _guard: File,
}

impl<'a> Locked<'a> {
    pub(super) fn acquire(root: &'a Path) -> Result<Self, String> {
        let maps = content::child(root, "maps")?;
        fs::create_dir_all(maps).map_err(|e| e.to_string())?;
        let path = content::child(root, "maps/archive.lock")?;
        let guard = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| format!("Archive lock: {e}"))?;
        guard
            .lock()
            .map_err(|e| format!("Cannot lock map archive: {e}"))?;
        Ok(Self {
            root,
            _guard: guard,
        })
    }

    fn exists(&self, name: &str) -> Result<bool, String> {
        content::child(self.root, name)?
            .try_exists()
            .map_err(|e| e.to_string())
    }

    pub(super) fn load(&self, map: Map, slot: bool) -> Result<Session, String> {
        content::read_path(&content::child(self.root, &map.auto(slot))?)
    }

    fn index(&self) -> Result<Index, String> {
        let index: Index = if self.exists(INDEX)? {
            content::read_path(&content::child(self.root, INDEX)?)?
        } else {
            Index::default()
        };
        let coherent = match index.last {
            Some(map) => index.slots.contains_key(&map),
            None => index.slots.is_empty(),
        };
        if !coherent
            || index
                .pending
                .is_some_and(|m| index.serial == 0 || index.slots.contains_key(&m))
        {
            return Err("Invalid map index; archive protected".into());
        }
        // Scan all namespaces, even on first launch and even if the requested
        // map has never been visited. Manual slots don't belong to the index.
        for map in Map::ALL {
            if let Some(&slot) = index.slots.get(&map) {
                if !self.exists(&map.auto(slot))? {
                    return Err(format!(
                        "Missing {} autosave; restore the maps backup",
                        map.label()
                    ));
                }
            } else if self.exists(&map.auto(true))?
                || (index.pending != Some(map) && self.exists(&map.auto(false))?)
            {
                return Err(format!(
                    "Unindexed {} autosave; restore the maps backup",
                    map.label()
                ));
            }
        }
        Ok(index)
    }

    pub(super) fn verify(&self, expected: &Index) -> Result<(), String> {
        if self.index()? != *expected {
            return Err("Map saves changed outside this session; restart before saving".into());
        }
        Ok(())
    }

    fn publish(&self, index: &mut Index, next: Index) -> Result<(), String> {
        content::write_path(&content::child(self.root, INDEX)?, &next)?;
        *index = next;
        Ok(())
    }

    pub(super) fn open(&self) -> Result<Index, String> {
        let mut index = self.index()?;
        self.recover(&mut index)?;
        Ok(index)
    }

    fn recover(&self, index: &mut Index) -> Result<(), String> {
        let Some(map) = index.pending else {
            return Ok(());
        };
        let mut next = index.clone();
        next.pending = None;
        if self.exists(&map.auto(false))? {
            let staged = self.load(map, false)?;
            if staged.reservation != Some(index.serial) || !index.accepts(map, &staged) {
                return Err(format!(
                    "Unrecognized {} staged save; archive protected",
                    map.label()
                ));
            }
            next.last = Some(map);
            next.slots.insert(map, false);
        }
        // If the slot was never written, just retire the reservation. Its
        // serial stays consumed so a stale writer cannot acquire it again.
        self.publish(index, next)
    }

    fn stage(&self, index: &mut Index, mut session: Session) -> Result<Index, String> {
        let map = session.map;
        let next = index.next(map)?;
        let slot = next.slots.get(&map).copied().ok_or("No destination slot")?;
        if !index.slots.contains_key(&map) {
            let claim = Index {
                serial: next.serial,
                pending: Some(map),
                ..index.clone()
            };
            self.publish(index, claim)?;
            session.reservation = Some(index.serial);
        }
        content::write_path(&content::child(self.root, &map.auto(slot))?, &session)?;
        Ok(next)
    }

    pub(super) fn commit(&self, index: &mut Index, session: Session) -> Result<(), String> {
        self.verify(index)?;
        // Retrying a failed first publication in this very process is the
        // same recovery as reopening after interruption.
        self.recover(index)?;
        let next = self.stage(index, session)?;
        self.publish(index, next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{Archive, Profile, capture};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
            fs::create_dir_all(&parent).unwrap();
            let name = format!(
                "hr-archive-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed)
            );
            let path = parent.join(name);
            fs::create_dir(&path).unwrap(); // never reuse an existing directory
            Self(path)
        }
        fn open(&self) -> Archive {
            Archive::at(self.0.clone()).unwrap()
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn competing_writers_cannot_both_publish() {
        let dir = Scratch::new();
        let (a, b) = (dir.open(), dir.open());
        let first = std::sync::Barrier::new(2);
        let profile = Profile::default();
        let write = |mut archive: Archive, points| {
            first.wait();
            let mut sim = crate::tests::arena();
            sim.w.points = points;
            archive.commit(&sim, &profile).is_ok()
        };
        let (one, two) = std::thread::scope(|s| {
            let other = s.spawn(|| write(a, 1));
            let two = write(b, 2);
            (other.join().unwrap(), two)
        });
        assert_ne!(one, two);
        let saved = dir.open().read(Map::Block).unwrap().unwrap();
        assert_eq!(saved.world.points, if one { 1 } else { 2 });
    }

    #[test]
    fn first_slot_recovers_on_retry_or_restart() {
        for restart in [false, true] {
            let dir = Scratch::new();
            let mut archive = dir.open();
            let mut sim = crate::tests::arena();
            let profile = Profile::default();
            sim.w.points = 40;
            let session = capture(&sim, &profile, false).unwrap();
            // Stop precisely after writing the slot, before publishing it.
            Locked::acquire(&dir.0)
                .unwrap()
                .stage(&mut archive.index, session)
                .unwrap();
            if restart {
                archive = dir.open();
                assert_eq!(archive.read(Map::Block).unwrap().unwrap().world.points, 40);
            }
            sim.w.points += 1;
            archive.commit(&sim, &profile).unwrap();
            assert_eq!(
                dir.open().read(Map::Block).unwrap().unwrap().world.points,
                sim.w.points
            );
        }
    }

    #[test]
    fn empty_reservation_can_retire_but_unmarked_data_cannot_be_claimed() {
        let dir = Scratch::new();
        let claim = Index {
            serial: 1,
            pending: Some(Map::Block),
            ..Index::default()
        };
        content::write_path(&dir.0.join(INDEX), &claim).unwrap();
        assert!(dir.open().index.pending.is_none());
        content::write_path(&dir.0.join(INDEX), &claim).unwrap();
        let unknown = capture(&crate::tests::arena(), &Profile::default(), true).unwrap();
        content::write_path(&dir.0.join(Map::Block.auto(false)), &unknown).unwrap();
        assert!(Archive::at(dir.0.clone()).is_err());
        assert!(dir.0.join(Map::Block.auto(false)).exists());
    }

    #[test]
    fn missing_index_protects_all_maps() {
        let dir = Scratch::new();
        let mut archive = dir.open();
        let mut sim = crate::tests::arena();
        let profile = Profile::default();
        archive.commit(&sim, &profile).unwrap();
        let backup = dir.0.join("backup.ron");
        window::data::rename(&dir.0.join(INDEX), &backup).unwrap();
        assert!(Archive::at(dir.0.clone()).is_err());
        sim.map = Map::Resort;
        assert!(archive.commit(&sim, &profile).is_err());
        assert!(!dir.0.join(INDEX).exists());
        window::data::rename(&backup, &dir.0.join(INDEX)).unwrap();
        assert!(dir.open().read(Map::Block).unwrap().is_some());
    }
}
