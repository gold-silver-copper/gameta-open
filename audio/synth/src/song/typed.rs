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

/// What a node is played with: its hit. Every [`Kind`] says (through
/// [`kind!`](crate::song::kind)); a handle with its kind left behind may
/// say it alone, so that a note can be written for it.
pub trait Takes {
    type Hit: PartialEq + Debug + Send + Sync + 'static;
}

/// Why a recipe does not play a hit ([`Kind::plays`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cannot {
    /// Not a note it has: no number, outside its range, or a sound of
    /// another of its kind's rows.
    Range,
    /// An articulation it does nothing with.
    Art,
    /// No string of it sounds the note as asked.
    String,
}

/// A node type's recipe and its typed front end; written by [`kind!`](crate::song::kind).
///
/// Identity is declared, not printed: a node keeps its state across a plan
/// swap only if its recipe is `==` the new one, and a note continues only if
/// its hit is `==` the new one.
pub trait Kind: Takes + PartialEq + Debug + Send + Sync + 'static {
    /// The port table, in key order.
    const PORTS: &'static [PortSpec];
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
    /// Whether a hit is legal (finite, in range) for every recipe of the kind.
    fn playable(hit: &Self::Hit) -> bool;
    /// Whether this recipe plays a hit, and why not: a row of a family with
    /// a range of its own refuses what is outside it, an instrument an
    /// articulation it does nothing with. Checked when the song is built and
    /// when a note is injected ([`Host::inject`](crate::mixer::Host::inject)).
    fn plays(&self, hit: &Self::Hit) -> Result<(), Cannot> {
        Self::playable(hit).then_some(()).ok_or(Cannot::Range)
    }
    /// Whether this recipe plays `hit` with `value` on its port `port`, one
    /// read at the strike ([`Read::Strike`](crate::song::Read)): a string
    /// asked of a cello that cannot sound the note. Checked when the song is
    /// built, for a note's own curve on such a port.
    fn strikes(&self, _hit: &Self::Hit, _port: u16, _value: f32) -> Result<(), Cannot> {
        Ok(())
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
/// plays ([`Kind::plays`]: any other is out of its range), which of their
/// articulations it does something with (any other is refused for its
/// articulation), and with what on a port read at the strike
/// ([`Kind::strikes`]). It writes the [`Kind`] impl and the keys.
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
        ports: { $($name:ident : $unit:ty = $scope:ident($lo:expr, $hi:expr, $default:expr $(, dry = $dry:expr)?) $([$($role:ident),* $(,)?])?),* $(,)? },
        $(mods: { $($mname:ident : ($mlo:expr, $mhi:expr)),* $(,)? },)?
        shape: $shape:expr,
        make: $make:expr,
        playable: $playable:expr
        $(, plays: $plays:expr)? $(, arts: $arts:expr)? $(, strikes: $strikes:expr)? $(,)?
    }) => {
        impl $kind {
            $crate::kind!(@keys $kind; 0u16; $($name: $unit),*);
            $($crate::kind!(@mods $kind; 0u16; $($mname),*);)?
        }
        impl $crate::song::Takes for $kind {
            type Hit = $hit;
        }
        impl $crate::song::Kind for $kind {
            const PORTS: &'static [$crate::song::PortSpec] = &[$(
                $crate::kind!(@port $scope, $name, $unit, $lo, $hi, $default, $crate::kind!(@or [$($dry)?] $default), [$($($role),*)?])
            ),*];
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
            fn plays(&self, hit: &$hit) -> Result<(), $crate::song::Cannot> {
                let range = Self::playable(hit);
                $(let plays: fn(&$kind, &$hit) -> bool = $plays;
                let range = range && plays(self, hit);)?
                if !range {
                    return Err($crate::song::Cannot::Range);
                }
                $(let arts: fn(&$kind, &$hit) -> bool = $arts;
                if !arts(self, hit) {
                    return Err($crate::song::Cannot::Art);
                })?
                Ok(())
            }
            $(
                fn strikes(&self, hit: &$hit, port: u16, value: f32) -> Result<(), $crate::song::Cannot> {
                    let strikes: fn(&$kind, &$hit, u16, f32) -> Result<(), $crate::song::Cannot> = $strikes;
                    strikes(self, hit, port, value)
                }
            )?
        }
    };
    (@or [] $d:expr) => { $d };
    (@or [$v:expr] $d:expr) => { $v };
    (@port Strike, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*]) => {
        $crate::kind!(@spec Note, Audio, Strike, $name, $unit, $lo, $hi, $default, $dry, [$($role),*])
    };
    (@port Held, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*]) => {
        $crate::kind!(@spec Note, Audio, Held, $name, $unit, $lo, $hi, $default, $dry, [$($role),*])
    };
    (@port Release, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*]) => {
        $crate::kind!(@spec Note, Audio, Release, $name, $unit, $lo, $hi, $default, $dry, [$($role),*])
    };
    (@port Audio, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*]) => {
        $crate::kind!(@spec Node, Audio, Always, $name, $unit, $lo, $hi, $default, $dry, [$($role),*])
    };
    (@port Block, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*]) => {
        $crate::kind!(@spec Node, Block, Always, $name, $unit, $lo, $hi, $default, $dry, [$($role),*])
    };
    (@spec $scope:ident, $rate:ident, $read:ident, $name:ident, $unit:ty, $lo:expr, $hi:expr, $default:expr, $dry:expr, [$($role:ident),*]) => {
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
