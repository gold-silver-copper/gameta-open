//! The generator's memo: a small keyed cache for work every build thread may
//! ask for at once -- the map's regions, a world's surface tones.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The values of the last `capacity` keys asked for. The lock is held only
/// to find a key's slot: the build runs outside it, and a second thread
/// asking for a key being built waits on its slot rather than building it
/// again. A value must be a pure function of its key, so which thread
/// builds it changes nothing but the cost. A build may ask other keys, of
/// this cache or another, but never its own: it would wait on itself.
pub(crate) struct Cache<K, V> {
    capacity: usize,
    slots: Mutex<VecDeque<(K, Slot<V>)>>,
}

/// A key's slot: empty while its value is being built.
type Slot<V> = Arc<OnceLock<Arc<V>>>;

impl<K: Copy + PartialEq, V> Cache<K, V> {
    pub(crate) const fn new(capacity: usize) -> Self {
        Self {
            capacity,
            slots: Mutex::new(VecDeque::new()),
        }
    }

    /// The value for `key`, built by `build` if no thread has built it.
    pub(crate) fn get(&self, key: K, build: impl FnOnce() -> V) -> Arc<V> {
        let slot = {
            let mut slots = self.slots.lock().unwrap_or_else(PoisonError::into_inner);
            match slots.iter().find(|(k, _)| *k == key) {
                Some((_, slot)) => slot.clone(),
                None => {
                    let slot = Slot::default();
                    slots.push_back((key, slot.clone()));
                    if slots.len() > self.capacity {
                        slots.pop_front();
                    }
                    slot
                }
            }
        };
        slot.get_or_init(|| Arc::new(build())).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::Cache;

    #[test]
    fn a_key_is_built_once_and_the_oldest_key_goes_first() {
        let cache = Cache::new(2);
        let mut builds = 0;
        for key in [1, 2, 1, 3, 1] {
            cache.get(key, || {
                builds += 1;
                key
            });
        }
        // 1, 2 built; 1 kept; 3 pushes out 1, the oldest, which is built again.
        assert_eq!(builds, 4);
    }
}
