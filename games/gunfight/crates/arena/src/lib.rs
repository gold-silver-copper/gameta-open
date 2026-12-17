//! Generational ids and slot storage for simulation entities.
use std::{fmt, hash, marker::PhantomData};

/// A thing of type `T` in an `Arena`: its slot and the slot's generation.
pub struct Id<T> {
    index: u32,
    generation: u32,
    of: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// A number of its own, stirred from its slot and generation: the same
    /// in every build (a phase, a group's number).
    pub fn stirred(self) -> u64 {
        seed::mix(u64::from(self.index), u64::from(self.generation))
    }
}

// By hand: derived, each would ask the same of `T`.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        (self.index, self.generation) == (other.index, other.generation)
    }
}
impl<T> Eq for Id<T> {}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.index, self.generation).cmp(&(other.index, other.generation))
    }
}
impl<T> hash::Hash for Id<T> {
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        (self.index, self.generation).hash(state);
    }
}
impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}v{}", self.index, self.generation)
    }
}

struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

/// Things of type `T`, each in a slot reused once it is free, in the order
/// of their slots.
pub struct Arena<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
    len: usize,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            len: 0,
        }
    }
}

impl<T> Arena<T> {
    /// Puts `value` in a free slot (or a new one) and names it.
    pub fn insert(&mut self, value: T) -> Id<T> {
        self.len += 1;
        if let Some(index) = self.free.pop()
            && let Some(slot) = self.slots.get_mut(index as usize)
        {
            slot.value = Some(value);
            return Id {
                index,
                generation: slot.generation,
                of: PhantomData,
            };
        }
        let index = u32::try_from(self.slots.len()).unwrap_or(u32::MAX);
        self.slots.push(Slot {
            generation: 0,
            value: Some(value),
        });
        Id {
            index,
            generation: 0,
            of: PhantomData,
        }
    }

    /// Takes the thing `id` names out, freeing its slot; none if it is gone.
    pub fn remove(&mut self, id: Id<T>) -> Option<T> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        let value = slot.value.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(id.index);
        self.len -= 1;
        Some(value)
    }

    pub fn get(&self, id: Id<T>) -> Option<&T> {
        let slot = self.slots.get(id.index as usize)?;
        if slot.generation == id.generation {
            slot.value.as_ref()
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, id: Id<T>) -> Option<&mut T> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation == id.generation {
            slot.value.as_mut()
        } else {
            None
        }
    }

    pub fn contains(&self, id: Id<T>) -> bool {
        self.get(id).is_some()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Every thing with its id, in slot order.
    pub fn iter(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        self.slots.iter().zip(0u32..).filter_map(|(slot, index)| {
            let id = Id {
                index,
                generation: slot.generation,
                of: PhantomData,
            };
            slot.value.as_ref().map(|value| (id, value))
        })
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Id<T>, &mut T)> {
        self.slots
            .iter_mut()
            .zip(0u32..)
            .filter_map(|(slot, index)| {
                let id = Id {
                    index,
                    generation: slot.generation,
                    of: PhantomData,
                };
                slot.value.as_mut().map(|value| (id, value))
            })
    }
}

/// Saving and restoring (a checkpoint): an id as its slot and generation,
/// asking nothing of `T` (an item may name items); an arena as its slots,
/// free list and count, all in order (the free list's order is the order
/// slots are reused in), checked whole as it is read back.
#[cfg(feature = "serde")]
mod saved {
    use std::{collections::HashSet, fmt, marker::PhantomData};

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{Arena, Id, Slot};

    impl<T> Serialize for Id<T> {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            (self.index, self.generation).serialize(s)
        }
    }

    impl<'de, T> Deserialize<'de> for Id<T> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            let (index, generation) = <(u32, u32)>::deserialize(d)?;
            Ok(Id {
                index,
                generation,
                of: PhantomData,
            })
        }
    }

    #[derive(Serialize)]
    struct SlotRef<'a, T> {
        generation: u32,
        value: &'a Option<T>,
    }

    #[derive(Serialize)]
    struct ArenaRef<'a, T> {
        slots: Vec<SlotRef<'a, T>>,
        free: &'a [u32],
        len: usize,
    }

    #[derive(Deserialize)]
    struct SlotOwned<T> {
        generation: u32,
        value: Option<T>,
    }

    #[derive(Deserialize)]
    struct ArenaOwned<T> {
        slots: Vec<SlotOwned<T>>,
        free: Vec<u32>,
        len: usize,
    }

    impl<T: Serialize> Serialize for Arena<T> {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            ArenaRef {
                slots: self
                    .slots
                    .iter()
                    .map(|slot| SlotRef {
                        generation: slot.generation,
                        value: &slot.value,
                    })
                    .collect(),
                free: &self.free,
                len: self.len,
            }
            .serialize(s)
        }
    }

    impl<'de, T: Deserialize<'de>> Deserialize<'de> for Arena<T> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            let saved = ArenaOwned::<T>::deserialize(d)?;
            let arena = Arena {
                slots: saved
                    .slots
                    .into_iter()
                    .map(|slot| Slot {
                        generation: slot.generation,
                        value: slot.value,
                    })
                    .collect(),
                free: saved.free,
                len: saved.len,
            };
            arena.check().map_err(serde::de::Error::custom)?;
            Ok(arena)
        }
    }

    /// Why a restored arena is not one an arena could have become.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Broken {
        /// More slots than an id can name.
        TooMany,
        /// Its count is not the number of slots holding something.
        Count,
        /// A free slot is past the last, holds something, or is listed
        /// twice.
        Free(u32),
        /// An empty slot is not on the free list.
        Lost(usize),
    }

    impl fmt::Display for Broken {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Broken::TooMany => write!(f, "an arena with more slots than ids name"),
                Broken::Count => write!(f, "an arena whose count is not its things'"),
                Broken::Free(i) => write!(f, "an arena's free slot {i} is not free"),
                Broken::Lost(i) => write!(f, "an arena's empty slot {i} is not on its free list"),
            }
        }
    }

    impl<T> Arena<T> {
        /// Whether it is one an arena could have become: its count, and
        /// its free list exactly its empty slots, each once.
        pub(super) fn check(&self) -> Result<(), Broken> {
            if u32::try_from(self.slots.len()).is_err() {
                return Err(Broken::TooMany);
            }
            if self.slots.iter().filter(|s| s.value.is_some()).count() != self.len {
                return Err(Broken::Count);
            }
            let mut free = HashSet::with_capacity(self.free.len());
            for &i in &self.free {
                let empty = self
                    .slots
                    .get(i as usize)
                    .is_some_and(|s| s.value.is_none());
                if !empty || !free.insert(i) {
                    return Err(Broken::Free(i));
                }
            }
            match self
                .slots
                .iter()
                .zip(0u32..)
                .find(|(s, i)| s.value.is_none() && !free.contains(i))
            {
                Some((_, i)) => Err(Broken::Lost(i as usize)),
                None => Ok(()),
            }
        }
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::{Arena, Id};

    /// A thing naming things of its own kind, as an item names items.
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Node {
        up: Option<Id<Node>>,
        n: u32,
    }

    fn churned() -> (Arena<Node>, Id<Node>) {
        let mut arena = Arena::default();
        let a = arena.insert(Node { up: None, n: 1 });
        let b = arena.insert(Node { up: Some(a), n: 2 });
        let c = arena.insert(Node { up: Some(b), n: 3 });
        arena.remove(a);
        arena.remove(c);
        (arena, b)
    }

    fn round_trip(arena: &Arena<Node>) -> Result<Arena<Node>, ron::Error> {
        let text = ron::to_string(arena)?;
        ron::from_str(&text).map_err(|e| e.code)
    }

    #[test]
    fn a_restored_arena_holds_the_same_things_under_the_same_ids() {
        let (arena, b) = churned();
        let back = round_trip(&arena).unwrap();
        assert_eq!(back.len(), arena.len());
        assert!(arena.iter().eq(back.iter()));
        assert_eq!(back.get(b).map(|n| n.n), Some(2));
    }

    #[test]
    fn a_restored_arena_reuses_slots_as_the_original_would() {
        let (mut arena, _) = churned();
        let Ok(mut back) = round_trip(&arena) else {
            panic!("the round trip failed");
        };
        for n in 10..14 {
            let id = arena.insert(Node { up: None, n });
            assert_eq!(back.insert(Node { up: None, n }), id);
        }
        assert!(arena.iter().eq(back.iter()));
    }

    #[test]
    fn a_stale_id_finds_nothing_after_a_restore() {
        let mut arena = Arena::default();
        let gone = arena.insert(Node { up: None, n: 1 });
        arena.remove(gone);
        let new = arena.insert(Node { up: None, n: 2 });
        let Ok(back) = round_trip(&arena) else {
            panic!("the round trip failed");
        };
        assert!(back.get(gone).is_none());
        assert_eq!(back.get(new).map(|n| n.n), Some(2));
    }

    #[test]
    fn a_broken_arena_is_refused() {
        // A count that is not its things'; a free slot that holds
        // something; an empty slot off the free list.
        for text in [
            "(slots: [(generation: 0, value: Some((up: None, n: 1)))], free: [], len: 2)",
            "(slots: [(generation: 0, value: Some((up: None, n: 1)))], free: [0], len: 1)",
            "(slots: [(generation: 1, value: None)], free: [], len: 0)",
            "(slots: [(generation: 1, value: None)], free: [0, 0], len: 0)",
            "(slots: [], free: [3], len: 0)",
        ] {
            assert!(ron::from_str::<Arena<Node>>(text).is_err(), "{text}");
        }
        let fine = "(slots: [(generation: 1, value: None)], free: [0], len: 0)";
        assert!(ron::from_str::<Arena<Node>>(fine).is_ok());
    }
}
