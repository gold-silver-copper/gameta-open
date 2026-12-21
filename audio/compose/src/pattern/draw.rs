//! Seeded decisions, each named and typed, each in a lock group with its
//! own take. A draw is a function of (the seed, its group and that group's
//! take, the decision, a musical position): never of the order draws are
//! made in, nor of a list's order. Redrawing one group (its take plus one)
//! changes the draws of that group's decisions and of no other.

use crate::pattern::time::{Refused, refuse};

/// A genre's lock groups: what a user keeps or redraws together.
pub trait Group: Copy + Eq + std::fmt::Debug + 'static {
    const ALL: &'static [Self];
    fn name(self) -> &'static str;
}

/// A genre's decisions, each belonging to one group.
pub trait Decision: Copy + std::fmt::Debug {
    type Group: Group;
    fn group(self) -> Self::Group;
    /// The decision's name: load-bearing. It salts every draw of the
    /// decision, so renaming it draws every song's decision anew.
    fn name(self) -> &'static str;
}

/// Declares a genre's `Decision` enum alongside its `group` and `name` mapping
/// from one table.
macro_rules! decisions {
    (
        $(#[$meta:meta])*
        pub enum $name:ident ($group_ty:ty) {
            $($group:ident => { $($var:ident => $label:literal),* $(,)? }),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug)]
        pub enum $name {
            $($($var,)*)*
        }
        impl crate::pattern::draw::Decision for $name {
            type Group = $group_ty;
            fn group(self) -> $group_ty {
                match self {
                    $($(Self::$var => <$group_ty>::$group,)*)*
                }
            }
            fn name(self) -> &'static str {
                match self {
                    $($(Self::$var => $label,)*)*
                }
            }
        }
    };
}
pub(crate) use decisions;

/// An option's stable key, written by the genre (never derived from a
/// type's layout or a hasher): what a pick draws by, and what breaks a tie.
/// Two options of one pick may not share a key.
pub trait Key: Copy {
    fn key(self) -> u64;
}

impl Key for i64 {
    fn key(self) -> u64 {
        self as u64
    }
}

impl Key for i32 {
    fn key(self) -> u64 {
        i64::from(self) as u64
    }
}

impl Key for u32 {
    fn key(self) -> u64 {
        u64::from(self)
    }
}

impl Key for usize {
    fn key(self) -> u64 {
        self as u64
    }
}

impl Key for u8 {
    fn key(self) -> u64 {
        u64::from(self)
    }
}

/// The seed and each group's take: the identity of a generated song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Takes<G: Group> {
    pub seed: u64,
    takes: Vec<(G, u32)>,
}

impl<G: Group> Takes<G> {
    /// Every group at its first take.
    pub fn of(seed: u64) -> Takes<G> {
        Takes {
            seed,
            takes: G::ALL.iter().map(|g| (*g, 0)).collect(),
        }
    }

    pub fn take(&self, g: G) -> u32 {
        self.takes
            .iter()
            .find(|(x, _)| *x == g)
            .map_or(0, |(_, t)| *t)
    }

    /// The same song with group `g` at its take `n` (a song written down
    /// and come back to).
    pub fn with(&self, g: G, n: u32) -> Takes<G> {
        let mut t = self.clone();
        for (x, k) in &mut t.takes {
            if *x == g {
                *k = n;
            }
        }
        t
    }

    /// The same song with group `g` drawn again; refused once its takes
    /// are spent (after `u32::MAX` of them).
    pub fn redraw(&self, g: G) -> Result<Takes<G>, Refused> {
        let mut t = self.clone();
        for (x, n) in &mut t.takes {
            if *x == g {
                *n = n
                    .checked_add(1)
                    .ok_or_else(|| Refused(format!("{}: no take after the last", g.name())))?;
            }
        }
        Ok(t)
    }

    /// The hash every draw of `d` at `at` comes from.
    fn key<D: Decision<Group = G>>(&self, d: D, at: i64) -> u64 {
        let g = d.group();
        let group = seed::mix(seed::from_text(g.name()), u64::from(self.take(g)));
        let name = seed::from_text(d.name());
        seed::mix(seed::mix(seed::mix(self.seed, group), name), at as u64)
    }

    /// A number in `0..1` (53 bits of the hash).
    pub fn unit<D: Decision<Group = G>>(&self, d: D, at: i64) -> f64 {
        (self.key(d, at) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number in `lo..hi`.
    pub fn range<D: Decision<Group = G>>(&self, d: D, at: i64, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit(d, at)
    }

    /// Whether a thing this likely happens.
    pub fn chance<D: Decision<Group = G>>(&self, d: D, at: i64, p: f64) -> bool {
        self.unit(d, at) < p
    }

    /// One of `among` by weight, in whole numbers: the options laid out in
    /// the order of their keys (so the list's own order means nothing) and
    /// one drawn by the hash, modulo their total weight. Refused for no
    /// weight at all, or two options of one key.
    pub fn pick<'a, D: Decision<Group = G>, T: Key>(
        &self,
        d: D,
        at: i64,
        among: &'a [(T, u32)],
    ) -> Result<&'a T, Refused> {
        let mut by_key: Vec<&(T, u32)> = among.iter().collect();
        by_key.sort_by_key(|(t, _)| t.key());
        if by_key
            .windows(2)
            .any(|w| matches!(w, [a, b] if a.0.key() == b.0.key()))
        {
            return refuse(format!("{}: two options of one key", d.name()));
        }
        let total: u64 = by_key.iter().map(|(_, w)| u64::from(*w)).sum();
        if total == 0 {
            return refuse(format!("{}: nothing to pick", d.name()));
        }
        let mut x = self.key(d, at) % total;
        for (t, w) in by_key {
            let w = u64::from(*w);
            if x < w {
                return Ok(t);
            }
            x -= w;
        }
        refuse(format!("{}: nothing picked", d.name()))
    }
}
