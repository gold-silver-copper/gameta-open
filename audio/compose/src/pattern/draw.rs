//! Seeded decisions addressed by namespace, name and musical position.
//! Draws are independent of evaluation order.

use crate::pattern::time::{Refused, refuse};

pub trait Decision: Copy + std::fmt::Debug {
    fn namespace(self) -> &'static str;
    fn name(self) -> &'static str;
}

/// Declare a genre's named decisions in their stable seed namespaces.
macro_rules! decisions {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $($namespace:literal => { $($var:ident => $label:literal),* $(,)? }),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug)]
        pub enum $name {
            $($($var,)*)*
        }
        impl crate::pattern::draw::Decision for $name {
            fn namespace(self) -> &'static str {
                match self {
                    $($(Self::$var => $namespace,)*)*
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

/// A song's seed, with stable and independently addressable random streams.
#[derive(Clone, Copy, Debug)]
pub struct Draw(pub u64);

impl Draw {
    pub fn stream(self, namespace: &str) -> u64 {
        seed::mix(self.0, seed::mix(seed::from_text(namespace), 0))
    }

    fn key<D: Decision>(self, d: D, at: i64) -> u64 {
        seed::mix(
            seed::mix(self.stream(d.namespace()), seed::from_text(d.name())),
            at as u64,
        )
    }

    /// A number in `0..1` (53 bits of the hash).
    pub fn unit<D: Decision>(&self, d: D, at: i64) -> f64 {
        (self.key(d, at) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number in `lo..hi`.
    pub fn range<D: Decision>(&self, d: D, at: i64, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit(d, at)
    }

    /// Whether a thing this likely happens.
    pub fn chance<D: Decision>(&self, d: D, at: i64, p: f64) -> bool {
        self.unit(d, at) < p
    }

    /// One of `among` by weight, in whole numbers: the options laid out in
    /// the order of their keys (so the list's own order means nothing) and
    /// one drawn by the hash, modulo their total weight. Refused for no
    /// weight at all, or two options of one key.
    pub fn pick<'a, D: Decision, T: Key>(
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
