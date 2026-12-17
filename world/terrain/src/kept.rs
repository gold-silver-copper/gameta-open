use foldhash::fast::RandomState;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// What was worked out, kept by what it was asked for: at most `most`
/// things, and when one more comes the oldest goes (the first kept), so a
/// question for anything still kept is never slow again, however many new
/// ones come. For one thread; [`Kept`] is the same shared.
#[derive(Clone, Debug)]
pub struct Memo<K, V> {
    map: HashMap<K, V, RandomState>,
    /// What is kept, oldest first.
    order: VecDeque<K>,
    most: usize,
}

impl<K: Hash + Eq + Clone, V> Memo<K, V> {
    /// An empty memo for at most `most` things (at least one).
    pub fn new(most: usize) -> Memo<K, V> {
        Memo {
            map: HashMap::default(),
            order: VecDeque::new(),
            most: most.max(1),
        }
    }

    /// What is kept for `key`.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    /// Keeps `value` for `key`: in place of what was kept for it, or as the
    /// newest thing, the oldest going if the memo is full.
    pub fn insert(&mut self, key: K, value: V) {
        if let Some(kept) = self.map.get_mut(&key) {
            *kept = value;
        } else {
            self.get_or_insert_with(key, || value);
        }
    }

    /// What is kept for `key`, worked out by `make` and kept if nothing is.
    /// A `make` that panics keeps nothing (the oldest thing may have gone to
    /// make room).
    pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &V {
        if !self.map.contains_key(&key)
            && self.map.len() >= self.most
            && let Some(oldest) = self.order.pop_front()
        {
            self.map.remove(&oldest);
        }
        match self.map.entry(key) {
            Entry::Occupied(kept) => kept.into_mut(),
            Entry::Vacant(place) => {
                let key = place.key().clone();
                let kept = place.insert(make());
                // In the order only once the thing exists.
                self.order.push_back(key);
                kept
            }
        }
    }

    /// How many things are kept.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// [`Memo`] shared between threads, for things that take a while to work
/// out: each is worked out once, outside the lock (working one out may ask
/// for others), and whoever asks for it meanwhile waits for it.
#[derive(Debug)]
pub struct Kept<K, V> {
    memo: Mutex<Memo<K, Arc<OnceLock<Arc<V>>>>>,
    made: AtomicU64,
}

impl<K: Hash + Eq + Clone, V> Kept<K, V> {
    /// An empty store for at most `most` things (at least one).
    pub fn new(most: usize) -> Kept<K, V> {
        Kept {
            memo: Mutex::new(Memo::new(most)),
            made: AtomicU64::new(0),
        }
    }

    /// What is kept for `key`, worked out by `make` if nothing is.
    pub fn get(&self, key: K, make: impl FnOnce() -> V) -> Arc<V> {
        let slot = self
            .memo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(key, Arc::default)
            .clone();
        slot.get_or_init(|| {
            self.made.fetch_add(1, Ordering::Relaxed);
            Arc::new(make())
        })
        .clone()
    }

    /// What is kept for `key` if it has been worked out, never waiting and
    /// never working it out (nor keeping anything).
    pub fn peek(&self, key: &K) -> Option<Arc<V>> {
        let memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner);
        memo.get(key)?.get().cloned()
    }

    /// How many things have been worked out, ever.
    pub fn made(&self) -> u64 {
        self.made.load(Ordering::Relaxed)
    }
}
