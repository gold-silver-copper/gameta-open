//! The typed front end: a handle carries its node's type, so rustc refuses a
//! hit the node cannot play and a curve in the wrong unit; `build` refuses a
//! handle or port key forged for a node of another kind.

use crate::song::node::{ModSpec, Node, PortSpec, Prepare, Shape};
use std::fmt::Debug;
use std::marker::PhantomData;

/// The writer's name for a node; a node is kept across a plan swap by this name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

/// The writer's name for one written note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteId(pub u32);

/// A unit a port and a curve are typed by.
pub trait Unit: 'static {
    const NAME: &'static str;
}

macro_rules! units {
    ($($(#[$doc:meta])* $name:ident),*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $name;
        impl Unit for $name {
            const NAME: &'static str = stringify!($name);
        }
    )*};
}

units!(
    /// Cycles per second.
    Hz,
    /// Hundredths of a semitone.
    Cents,
    /// A linear amplitude factor.
    Gain,
    /// A plain proportion, usually 0 to 1.
    Ratio,
    /// Decibels.
    Db,
    /// Seconds.
    Seconds,
    /// Semitones (a pitch offset).
    Semitones
);

/// Port `index` of node type `K`, in unit `U`. Made by [`kind!`](crate::song::kind)
/// only; `build` checks a key against the node's declared port (its kind,
/// scope and unit), so a key made by hand for the wrong unit is refused.
pub struct Port<K, U> {
    index: u16,
    _of: PhantomData<fn() -> (K, U)>,
}

impl<K, U> Clone for Port<K, U> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, U> Copy for Port<K, U> {}

impl<K, U> Port<K, U> {
    #[doc(hidden)]
    pub const fn new(index: u16) -> Port<K, U> {
        Port {
            index,
            _of: PhantomData,
        }
    }

    pub const fn index(self) -> u16 {
        self.index
    }
}

/// Modulation output `index` of node type `K`. Made by [`kind!`](crate::song::kind) only.
pub struct ModOut<K> {
    index: u16,
    _of: PhantomData<fn() -> K>,
}

impl<K> Clone for ModOut<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for ModOut<K> {}

impl<K> ModOut<K> {
    #[doc(hidden)]
    pub const fn new(index: u16) -> ModOut<K> {
        ModOut {
            index,
            _of: PhantomData,
        }
    }

    pub const fn index(self) -> u16 {
        self.index
    }
}

/// What of node `K` drives a port: an audio output (read as a signal in
/// `-1..=1`) or a modulation output (in its declared range).
pub enum Tap<K> {
    Audio(u16),
    Mod(ModOut<K>),
}

impl<K> Clone for Tap<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Tap<K> {}

impl<K> From<ModOut<K>> for Tap<K> {
    fn from(m: ModOut<K>) -> Tap<K> {
        Tap::Mod(m)
    }
}

/// The hit of a node that takes no notes (an effect, a delay): no value of it
/// exists, so a note or an injected strike for such a node does not compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoNotes {}

/// A node type's recipe and its typed front end; written by [`kind!`](crate::song::kind).
///
/// Identity is declared, not printed: a node keeps its state across a plan
/// swap only if its recipe is `==` the new one, and a note continues only if
/// its hit is `==` the new one.
pub trait Kind: PartialEq + Debug + Send + Sync + 'static {
    type Hit: PartialEq + Debug + Send + Sync + 'static;
    /// The port table, in key order.
    const PORTS: &'static [PortSpec];
    /// What a player turns on it that is no port: a part planned ahead is
    /// planned with these lines known (as a table of ports, by their words).
    const PLANNED: &'static [PortSpec] = &[];
    /// The modulation outputs, in key order.
    const MODS: &'static [ModSpec];
    /// The node's counted interface. Its `ports` and `mods` are always
    /// [`Kind::PORTS`] and [`Kind::MODS`]: `SongBuilder::add` puts them there,
    /// whatever this returns.
    fn shape(&self) -> Shape;
    fn make(&self, prep: Prepare) -> Box<dyn Node>;
    /// What the node is in a song made dry ([`Song::dry`](crate::song::Song::dry))
    /// when it is of class [`Effect`](crate::song::Class::Effect): none (the
    /// default) is its inputs passed to its outputs, late by its latency; a
    /// kind that knows its dry self better (an effect whose dry path turns
    /// the phase, as a crossover does) makes it here, with the same shape.
    fn bypass(&self, _prep: Prepare) -> Option<Box<dyn Node>> {
        None
    }
    /// Whether a hit is legal (finite, in range); `build` and `Host::inject` refuse one that is not.
    fn playable(hit: &Self::Hit) -> bool;
    /// Whether this recipe plays a hit its kind may play: a row of a family
    /// with a range of its own refuses what is outside it. Checked when the
    /// song is built (an injected note is checked with [`Kind::playable`]).
    fn plays(&self, hit: &Self::Hit) -> bool {
        Self::playable(hit)
    }
}

/// A node and two of its channels, its kind left behind: a stereo sound
/// (from its two outputs) or a stereo way in (to its two inputs), whatever
/// the node. Every stereo wiring takes one ([`SongBuilder::wire`],
/// [`SongBuilder::chain`]); `build` refuses one whose node is not the kind it
/// was made from, as it refuses any handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub(crate) node: (NodeId, std::any::TypeId),
    left: u16,
    right: u16,
}

/// What a player calls `word` on an instrument of kind `K`, and which port that
/// is (none: it is planned).
pub fn turned<K: Kind>(word: &str) -> Option<(Option<u16>, &'static PortSpec)> {
    let of = |all: &'static [PortSpec]| {
        let k = all.iter().position(|p| !p.word.is_empty() && p.word == word)?;
        Some((u16::try_from(k).ok()?, all.get(k)?))
    };
    (of(K::PORTS).map(|(k, p)| (Some(k), p))).or_else(|| of(K::PLANNED).map(|(_, p)| (None, p)))
}

impl Pair {
    /// The node's id.
    pub fn id(self) -> NodeId {
        self.node.0
    }

    /// Its two channels, left then right.
    pub fn channels(self) -> [u16; 2] {
        [self.left, self.right]
    }
}

/// A handle to a node, carrying its type. `build` refuses a handle whose id
/// names a node of another kind.
pub struct NodeRef<K> {
    id: NodeId,
    _of: PhantomData<fn() -> K>,
}

impl<K> Clone for NodeRef<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for NodeRef<K> {}

impl<K> NodeRef<K> {
    pub(crate) fn new(id: NodeId) -> NodeRef<K> {
        NodeRef {
            id,
            _of: PhantomData,
        }
    }

    /// Its channels 0 and 1, as one stereo value ([`Pair`]): its two outputs
    /// where it is wired from, its two inputs where it is wired into.
    pub fn pair(self) -> Pair
    where
        K: 'static,
    {
        self.channels(0, 1)
    }

    /// Its channels `left` and `right` as one stereo value (a kit's group, a
    /// mono source's one output twice).
    pub fn channels(self, left: u16, right: u16) -> Pair
    where
        K: 'static,
    {
        Pair {
            node: (self.id, std::any::TypeId::of::<K>()),
            left,
            right,
        }
    }

    pub fn id(self) -> NodeId {
        self.id
    }
}

/// Declares a node type once: its hit ([`NoNotes`] for a node that takes
/// none), its ports (one typed key each, numbered in order; a port is per
/// note, said by when the node reads it ([`Read`](crate::song::Read)):
/// `Strike(lo, hi, default)` at the note's strike, `Held(..)` while it is
/// held, `Release(..)` through its release; or `Audio(..)` / `Block(..)` for
/// the node at that [`Rate`](crate::song::Rate)), its modulation outputs (optional, one
/// typed [`ModOut`] key each with its range), its shape, how to make the
/// running node, which hits are playable, and optionally which this recipe
/// plays ([`Kind::plays`]). It writes the [`Kind`] impl and the keys.
///
/// ```
/// # use song::*;
/// #[derive(Debug, PartialEq)]
/// struct Tone { release: u32 }
/// #[derive(Debug, PartialEq)]
/// struct Hit(f32);
/// struct Voices;
/// impl Node for Voices {
///     fn reset(&mut self) {}
///     fn run(&mut self, _: &mut Run<'_>) -> Activity { Activity::Dormant }
/// }
/// song::kind!(Tone {
///     hit: Hit,
///     ports: {
///         PITCH: Cents = Held(-4800.0, 4800.0, 0.0),
///         LEVEL: Gain = Audio(0.0, 4.0, 1.0),
///         BRIGHT: Ratio = Block(0.0, 1.0, 0.5),
///     },
///     mods: { ENV: (0.0, 1.0) },
///     shape: |t| Shape { audio_out: 1, tail: t.release, ..Shape::default() },
///     make: |_, _| Voices,
///     playable: |h| h.0.is_finite() && h.0 > 0.0,
/// });
/// assert_eq!(Tone::LEVEL.index(), 1);
/// assert_eq!(Tone::ENV.index(), 0);
/// assert_eq!(Tone { release: 9 }.shape().ports[2].rate, Rate::Block);
/// ```
#[macro_export]
macro_rules! kind {
    ($kind:ty {
        hit: $hit:ty,
        ports: { $($name:ident : $unit:ty = $scope:ident($lo:expr, $hi:expr, $default:expr $(, dry = $dry:expr)?) $([$($role:ident),* $(,)?])? $(as $word:literal $(own $least:literal $habit:literal)? $(: $says:literal)?)?),* $(,)? },
        $(planned: { $($pword:literal : $punit:ty = ($plo:expr, $phi:expr, $pdefault:expr) $(own $pleast:literal $phabit:literal)? $(: $psays:literal)?),* $(,)? },)?
        $(mods: { $($mname:ident : ($mlo:expr, $mhi:expr)),* $(,)? },)?
        shape: $shape:expr,
        make: $make:expr,
        playable: $playable:expr
        $(, plays: $plays:expr)? $(,)?
    }) => {
        impl $kind {
            $crate::kind!(@keys $kind; 0u16; $($name: $unit),*);
            $($crate::kind!(@mods $kind; 0u16; $($mname),*);)?
        }
        impl $crate::song::Kind for $kind {
            type Hit = $hit;
            const PORTS: &'static [$crate::song::PortSpec] = &[$(
                $crate::kind!(@port $scope, $name, $unit, $lo, $hi, $default, $crate::kind!(@or [$($dry)?] $default), [$($($role),*)?], [$($word $(own $least $habit)? $(: $says)?)?])
            ),*];
            const PLANNED: &'static [$crate::song::PortSpec] = &[$($(
                $crate::kind!(@port Block, planned, $punit, $plo, $phi, $pdefault, $pdefault, [], [$pword $(own $pleast $phabit)? $(: $psays)?])
            ),*)?];
            const MODS: &'static [$crate::song::ModSpec] = &[$($($crate::song::ModSpec {
                name: stringify!($mname),
                lo: $mlo,
                hi: $mhi,
            }),*)?];
            fn shape(&self) -> $crate::song::Shape {
                let shape: fn(&$kind) -> $crate::song::Shape = $shape;
                $crate::song::Shape { ports: Self::PORTS, mods: Self::MODS, ..shape(self) }
            }
            fn make(&self, prep: $crate::song::Prepare) -> Box<dyn $crate::song::Node> {
                let make: fn(&$kind, $crate::song::Prepare) -> _ = $make;
                Box::new(make(self, prep))
            }
            fn playable(hit: &$hit) -> bool {
                let playable: fn(&$hit) -> bool = $playable;
                playable(hit)
            }
            $(
                fn plays(&self, hit: &$hit) -> bool {
                    let plays: fn(&$kind, &$hit) -> bool = $plays;
                    Self::playable(hit) && plays(self, hit)
                }
            )?
        }
    };
    (@said) => { "" };
    (@said $s:literal) => { $s };
    (@or [] $d:expr) => { $d };
    (@or [$v:expr] $d:expr) => { $v };
    (@port Strike, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*], [$($word:literal $(own $least:literal $habit:literal)? $(: $says:literal)?)?]) => {
        $crate::kind!(@spec Note, Audio, Strike, $name, $unit, $lo, $hi, $default, $dry, [$($role),*], [$($word $(own $least $habit)? $(: $says)?)?])
    };
    (@port Held, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*], [$($word:literal $(own $least:literal $habit:literal)? $(: $says:literal)?)?]) => {
        $crate::kind!(@spec Note, Audio, Held, $name, $unit, $lo, $hi, $default, $dry, [$($role),*], [$($word $(own $least $habit)? $(: $says)?)?])
    };
    (@port Release, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*], [$($word:literal $(own $least:literal $habit:literal)? $(: $says:literal)?)?]) => {
        $crate::kind!(@spec Note, Audio, Release, $name, $unit, $lo, $hi, $default, $dry, [$($role),*], [$($word $(own $least $habit)? $(: $says)?)?])
    };
    (@port Audio, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*], [$($word:literal $(own $least:literal $habit:literal)? $(: $says:literal)?)?]) => {
        $crate::kind!(@spec Node, Audio, Always, $name, $unit, $lo, $hi, $default, $dry, [$($role),*], [$($word $(own $least $habit)? $(: $says)?)?])
    };
    (@port Block, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*], [$($word:literal $(own $least:literal $habit:literal)? $(: $says:literal)?)?]) => {
        $crate::kind!(@spec Node, Block, Always, $name, $unit, $lo, $hi, $default, $dry, [$($role),*], [$($word $(own $least $habit)? $(: $says)?)?])
    };
    (@spec $scope:ident, $rate:ident, $read:ident, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*], [$($word:literal $(own $least:literal $habit:literal)? $(: $says:literal)?)?]) => {
        $crate::song::PortSpec {
            name: stringify!($name),
            unit: <$unit as $crate::song::Unit>::NAME,
            scope: $crate::song::Scope::$scope,
            rate: $crate::song::Rate::$rate,
            read: $crate::song::Read::$read,
            lo: $lo,
            hi: $hi,
            default: $default,
            dry_default: $dry,
            roles: &[$($crate::song::Role::$role),*],
            word: $crate::kind!(@said $($word)?),
            says: $crate::kind!(@said $($($says)?)?),
            least: $crate::kind!(@or [$($($least)?)?] $lo),
            habit: $crate::kind!(@said $($($habit)?)?),
        }
    };
    (@keys $kind:ty; $i:expr; ) => {};
    (@keys $kind:ty; $i:expr; $name:ident: $unit:ty $(, $rest:ident: $ru:ty)*) => {
        pub const $name: $crate::song::Port<$kind, $unit> = $crate::song::Port::new($i);
        $crate::kind!(@keys $kind; $i + 1; $($rest: $ru),*);
    };
    (@mods $kind:ty; $i:expr; ) => {};
    (@mods $kind:ty; $i:expr; $name:ident $(, $rest:ident)*) => {
        pub const $name: $crate::song::ModOut<$kind> = $crate::song::ModOut::new($i);
        $crate::kind!(@mods $kind; $i + 1; $($rest),*);
    };
}
