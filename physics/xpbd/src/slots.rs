//! Storage with stable ids: removing an item frees its slot, and the slot's generation makes old ids
//! stop matching instead of naming whatever reuses the slot. Iteration runs in slot order, so the
//! solver visits things in the same order for the same history of adds and removes.

macro_rules! id_type {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name {
            pub(crate) index: u32,
            pub(crate) generation: u32,
        }
    };
}

id_type!(BodyId, "Names a body in a `Sim`.");
id_type!(JointId, "Names a joint in a `Sim`.");
id_type!(BeamId, "Names a beam in a `Sim`.");

impl BodyId {
    /// The fixed world body: static, at the origin. Joints to it pin things in place.
    pub const WORLD: BodyId = BodyId {
        index: 0,
        generation: 0,
    };
}

pub(crate) struct Slots<T> {
    items: Vec<Option<T>>,
    generations: Vec<u32>,
    free: Vec<u32>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots {
            items: Vec::new(),
            generations: Vec::new(),
            free: Vec::new(),
        }
    }
}

impl<T> Slots<T> {
    /// Stores `value` and returns its (index, generation).
    pub fn insert(&mut self, value: T) -> (u32, u32) {
        if let Some(index) = self.free.pop()
            && let (Some(slot), Some(generation)) = (
                self.items.get_mut(index as usize),
                self.generations.get(index as usize),
            )
        {
            *slot = Some(value);
            return (index, *generation);
        }
        let index = self.items.len() as u32;
        self.items.push(Some(value));
        self.generations.push(0);
        (index, 0)
    }

    pub fn remove(&mut self, index: u32, generation: u32) -> Option<T> {
        if self.generations.get(index as usize) != Some(&generation) {
            return None;
        }
        let value = self.items.get_mut(index as usize)?.take()?;
        if let Some(g) = self.generations.get_mut(index as usize) {
            *g = g.wrapping_add(1);
        }
        self.free.push(index);
        Some(value)
    }

    pub fn get(&self, index: u32, generation: u32) -> Option<&T> {
        if self.generations.get(index as usize) != Some(&generation) {
            return None;
        }
        self.items.get(index as usize)?.as_ref()
    }

    pub fn get_mut(&mut self, index: u32, generation: u32) -> Option<&mut T> {
        if self.generations.get(index as usize) != Some(&generation) {
            return None;
        }
        self.items.get_mut(index as usize)?.as_mut()
    }

    pub fn at(&self, index: u32) -> Option<&T> {
        self.items.get(index as usize)?.as_ref()
    }

    pub fn at_mut(&mut self, index: u32) -> Option<&mut T> {
        self.items.get_mut(index as usize)?.as_mut()
    }

    pub fn generation(&self, index: u32) -> u32 {
        self.generations.get(index as usize).copied().unwrap_or(0)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &T)> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, v)| Some((i as u32, v.as_ref()?)))
    }

    /// Each item with its (index, generation), in slot order.
    pub fn ids(&self) -> impl Iterator<Item = (u32, u32, &T)> {
        self.iter().map(|(i, v)| (i, self.generation(i), v))
    }

    pub fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = (u32, &mut T)> {
        self.items
            .iter_mut()
            .enumerate()
            .filter_map(|(i, v)| Some((i as u32, v.as_mut()?)))
    }

    pub fn len_slots(&self) -> usize {
        self.items.len()
    }
}

#[cfg(test)]
mod tests {
    use super::Slots;

    #[test]
    fn an_id_names_its_item_until_it_is_removed_and_never_what_takes_its_slot() {
        let mut slots = Slots::default();
        let ids: Vec<(u32, u32)> = (0..5).map(|k| slots.insert(k * 10)).collect();
        assert_eq!(
            ids.iter().map(|id| id.0).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
        let (index, generation) = ids[2];
        assert_eq!(slots.get(index, generation), Some(&20));
        if let Some(v) = slots.get_mut(index, generation) {
            *v += 1;
        }
        assert_eq!(slots.remove(index, generation), Some(21));
        // Gone: by its id and by its slot, and it cannot be removed twice.
        assert_eq!(slots.get(index, generation), None);
        assert_eq!(slots.get_mut(index, generation), None);
        assert_eq!(slots.at(index), None);
        assert_eq!(slots.remove(index, generation), None);
        assert_eq!(
            slots.iter().map(|(i, v)| (i, *v)).collect::<Vec<_>>(),
            [(0, 0), (1, 10), (3, 30), (4, 40)]
        );
        // The slot is used again, under a new generation: the old id still names nothing.
        let (again, newer) = slots.insert(99);
        assert_eq!((again, slots.generation(again)), (index, newer));
        assert_ne!(newer, generation);
        assert_eq!(slots.get(index, generation), None);
        assert_eq!(slots.get(again, newer), Some(&99));
        assert_eq!(slots.at(again), Some(&99));
        assert_eq!(slots.len_slots(), 5);
        // In slot order whatever the history, forwards and backwards.
        let order: Vec<u32> = slots.iter_mut().rev().map(|(i, _)| i).collect();
        assert_eq!(order, [4, 3, 2, 1, 0]);
        // Slots that never were name nothing.
        assert_eq!(slots.get(77, 0), None);
        assert_eq!(slots.remove(77, 0), None);
        assert_eq!(slots.at_mut(77), None);
        assert_eq!(slots.generation(77), 0);
    }
}
