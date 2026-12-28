//! What names mean, looked up at every word that is evaluated: the few an operator has
//! by going through them, the hundreds of a book by a hash of their letters.

use super::eval::Value;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

/// So many are gone through; of more each is found by its hash.
const FEW: usize = 8;

/// A hash of a word (FNV-1a): words are short, and nobody writes a book to collide.
pub struct Letters(u64);

impl Default for Letters {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Letters {
    fn write(&mut self, letters: &[u8]) {
        for l in letters {
            self.0 = (self.0 ^ u64::from(*l)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

pub type Words<K, V> = HashMap<K, V, BuildHasherDefault<Letters>>;

/// Either all of them are in `few`, or all in `many`.
#[derive(Default)]
pub struct Table {
    few: Vec<(Rc<str>, Value)>,
    many: Words<Rc<str>, Value>,
}

impl Table {
    pub fn get(&self, name: &str) -> Option<&Value> {
        if self.many.is_empty() {
            self.few.iter().find(|n| *n.0 == *name).map(|n| &n.1)
        } else {
            self.many.get(name)
        }
    }

    /// Gives back what was there before.
    pub fn insert(&mut self, name: Rc<str>, v: Value) -> Option<Value> {
        if self.many.is_empty() {
            if let Some(old) = self.few.iter_mut().find(|n| n.0 == name) {
                return Some(std::mem::replace(&mut old.1, v));
            }
            if self.few.len() < FEW {
                self.few.push((name, v));
                return None;
            }
            self.many.extend(self.few.drain(..));
        }
        self.many.insert(name, v)
    }

    pub fn remove(&mut self, name: &str) -> Option<Value> {
        if self.many.is_empty() {
            let at = self.few.iter().position(|n| *n.0 == *name)?;
            Some(self.few.swap_remove(at).1)
        } else {
            self.many.remove(name)
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &Rc<str>> {
        self.few.iter().map(|n| &n.0).chain(self.many.keys())
    }

    pub fn clear(&mut self) {
        self.few.clear();
        self.many.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Whatever is written into it, over again and taken out, few or many: it is what
    /// a plain map is.
    #[test]
    fn a_table_is_a_map() {
        let (mut table, mut map) = (Table::default(), BTreeMap::new());
        let number = |v: Option<&Value>| match v {
            Some(Value::Player(p)) => Some(p.to_string()),
            _ => None,
        };
        let mut most = 0;
        for k in 0..4_000u64 {
            // (Up to three names at first, then up to fifty, then few again.)
            let of = [3, 50, 5][(k / 1_400) as usize];
            let dice = seed::mix(7, k);
            let name = format!("name-{}", dice % of);
            if (dice >> 32).is_multiple_of(3) || (k > 2_800 && map.len() > 4) {
                let first = map.keys().next().cloned().unwrap_or(name);
                assert_eq!(number(table.remove(&first).as_ref()), map.remove(&first));
            } else {
                let was = table.insert(name.as_str().into(), Value::Player(k.to_string().into()));
                assert_eq!(number(was.as_ref()), map.insert(name, k.to_string()));
            }
            most = most.max(map.len());
            let mut names: Vec<&str> = table.names().map(|n| &**n).collect();
            names.sort_unstable();
            assert!(names.iter().eq(map.keys()), "{names:?}");
            for name in (0..of).map(|n| format!("name-{n}")) {
                assert_eq!(
                    number(table.get(&name)),
                    map.get(&name).cloned(),
                    "{k}: {name}"
                );
            }
        }
        assert!(most > 2 * FEW && map.len() < FEW, "{most}, {}", map.len());
    }
}
