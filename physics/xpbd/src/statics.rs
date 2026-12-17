//! Still colliders a game keeps in a sim by keys of its own (a tree's cell, a building's number):
//! it says which it wants now, and only the difference goes in or comes out.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Body, BodyId, Error, Sim};

/// The bodies a game has put in a sim under its own keys.
#[derive(Debug, Clone)]
pub struct Statics<K> {
    placed: BTreeMap<K, BodyId>,
}

impl<K> Default for Statics<K> {
    fn default() -> Self {
        Statics {
            placed: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Copy> Statics<K> {
    /// Keeps exactly the keys `wanted` names: the bodies of the others are taken out of `sim`,
    /// and each wanted key without one is given what `make` builds for it, added in the order
    /// `wanted` names them (so the same history gives the same sim). `make` may give none, and is
    /// asked again next time. Returns the keys added, with their bodies; on an error, what was
    /// done before it stays done.
    pub fn keep(
        &mut self,
        sim: &mut Sim,
        wanted: impl IntoIterator<Item = K>,
        mut make: impl FnMut(K) -> Result<Option<Body>, Error>,
    ) -> Result<Vec<(K, BodyId)>, Error> {
        let mut order = Vec::new();
        let mut want = BTreeSet::new();
        for k in wanted {
            if want.insert(k) {
                order.push(k);
            }
        }
        let gone: Vec<K> = self
            .placed
            .keys()
            .filter(|k| !want.contains(*k))
            .copied()
            .collect();
        for k in gone {
            self.remove(sim, k);
        }
        let mut added = Vec::new();
        for k in order {
            if self.placed.contains_key(&k) {
                continue;
            }
            if let Some(body) = make(k)? {
                let id = sim.add_body(body)?;
                self.placed.insert(k, id);
                added.push((k, id));
            }
        }
        Ok(added)
    }

    /// The body kept for `key`.
    pub fn get(&self, key: K) -> Option<BodyId> {
        self.placed.get(&key).copied()
    }

    /// Takes `key`'s body out of `sim`; whether there was one.
    pub fn remove(&mut self, sim: &mut Sim, key: K) -> bool {
        match self.placed.remove(&key) {
            Some(id) => {
                sim.remove_body(id);
                true
            }
            None => false,
        }
    }

    /// Every key kept, with its body, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (K, BodyId)> + '_ {
        self.placed.iter().map(|(k, id)| (*k, *id))
    }

    pub fn len(&self) -> usize {
        self.placed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.placed.is_empty()
    }
}
