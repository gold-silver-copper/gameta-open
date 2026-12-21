//! The ids the world knows things by. A person or an item lives in an
//! `Arena` and is named by its `Id`: an index and the generation of that
//! slot, so an id kept after its thing is removed finds nothing rather than
//! whatever took the slot. Every lookup returns an `Option`.
//!
//! A definition (an item's kind, read from `assets/data`) is named by a
//! `DefId`, made only by `Content` as it loads, and never copied out.

pub use crate::arena::{Arena, Id};

/// The engine's key for each object of its scene: the still matter or a
/// body. Who a body belongs to is the world's to say (`World`), never
/// written into the key.
pub type BodyKey = voxphys::Owner;

/// A person: a body walking, fighting or lying, the player one of them.
pub type PersonId = Id<crate::body::Person>;
/// An item: a gun, a part of one, a magazine, a bag, a bandage.
pub type ItemId = Id<crate::items::Item>;

/// An item's definition in `Content` (its place in the table, in file
/// order). Made only by `Content` as it loads.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DefId(pub(crate) u32);

/// A model of `assets/models` (`<name>.ron`), by its place in the content's
/// list of model names (`Content::model_name`): what a held item is drawn
/// as. Only `Content` makes one.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct ModelId(pub(crate) u16);

/// A kit's look (its palette and the worn pieces drawn on its people), by
/// its place in the content's list of look names (`Content::look_name`),
/// the names the kits give (`kits.ron`'s `look`). Only `Content` makes one.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct LookId(pub(crate) u16);

impl ModelId {
    /// Its place in `Content::models`.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl LookId {
    /// Its place in `Content::looks`.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[cfg(test)]
mod saved {
    use glam::Vec3;

    use super::{Arena, DefId, PersonId};
    use crate::{
        body::Person,
        items::{Item, Place, Wear},
        tasks::{Hands, Kept, Task},
    };

    fn trip<T: serde::Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
        ron::from_str(&ron::to_string(value).unwrap()).unwrap()
    }

    #[test]
    fn items_naming_items_and_people_come_back_under_the_same_ids() {
        let mut people = Arena::default();
        let gone: PersonId = people.insert(Person::default());
        people.remove(gone);
        let person = people.insert(Person {
            at: Vec3::new(1.0, 2.0, 0.0),
            ..Person::default()
        });

        let mut items = Arena::default();
        let gun = items.insert(Item::new(DefId(3), Place::Hands(person)));
        let mag = items.insert(Item {
            rounds: vec![DefId(5); 4],
            ..Item::new(DefId(4), Place::Fed(gun))
        });
        let vest = items.insert(Item::new(DefId(6), Place::worn(person, Wear::Dressed)));
        items.remove(vest);

        let mut hands = Hands::default();
        hands.of.insert(
            person,
            Kept {
                weapons: [Some(gun), None, None],
                next: vec![Task::Take(gun), Task::Rack],
                ..Kept::default()
            },
        );

        let people_back = trip(&people);
        let items_back = trip(&items);
        let hands_back = trip(&hands);

        assert!(people.iter().eq(people_back.iter()));
        assert!(people_back.get(gone).is_none());
        assert!(items.iter().eq(items_back.iter()));
        assert!(items_back.get(vest).is_none());
        assert_eq!(items_back.get(mag).map(|m| m.place), Some(Place::Fed(gun)));
        assert_eq!(
            hands_back.get(person).map(|k| k.next.clone()),
            Some(vec![Task::Take(gun), Task::Rack])
        );
        // The same insertions land in the same slots after a restore.
        let mut items_back = items_back;
        let next = items.insert(Item::new(DefId(7), Place::Ground(Vec3::ZERO)));
        let next_back = items_back.insert(Item::new(DefId(7), Place::Ground(Vec3::ZERO)));
        assert_eq!(next, next_back);
    }
}
