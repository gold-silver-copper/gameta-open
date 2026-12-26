
use dsp::part::MOST;
pub use dsp::part::unit;
use dsp::{Control, Driven, Dry, Frame, Io, Key, Onset, Part};
use crate::song::{
    Activity, Kind, ModSpec, NoNotes, Node, Plain, PortSpec, Prepare, Q, Rate, Read, Run, Scope,
    Shape, Value, What,
};
pub use crate::song::{Class, ModOut, Port};
use std::marker::PhantomData;

pub mod desk;
mod effects;
pub mod record;
pub mod stage;

pub use effects::{
    Amp, Band, BandPass, Chorus, Compressor, Crush, Drive, DriveDry, Ducker, Dust, Echo, Ensemble,
    Filter, Follower, Gate, HighPass, Ladder, Limiter, LowPass, Master, Phaser, Rig, Room, Send,
    StereoDrive, StereoDriveDry, StereoRig, Tape, Utility, Width, WidthDry,
};

/// An effect node's recipe: the part it is made of, its name, its
/// [`Class`] and how it is built for a rate. Written by [`effect!`], which
/// makes the recipe a type of the crate that registers it, so any crate can
/// register any part, a composition of other crates' parts included.
pub trait Effect: 'static {
    /// The part, and through [`Dry`] its dry twin: what the node is in a dry
    /// song ([`crate::song::Song::dry`]).
    type Part: Dry;
    const NAME: &'static str;
    const CLASS: Class;
    fn build(rate: f32) -> Self::Part;
}

/// Any mono effect on a stereo pair: its part on each side (one table, so
/// its ports are its mono kind's: [`Both::port`]; the sides' controls and
/// clock shared, their states their own), of the mono kind's class, its dry
/// twin the mono twin on each side. A crusher, a filter, a drive on a bus,
/// with no registration of its own.
pub struct Both<R>(std::convert::Infallible, PhantomData<fn() -> R>);

impl<R: Effect> Effect for Both<R>
where
    R::Part: Part<Frame = f32>,
    <R::Part as Dry>::Twin: Part<Frame = f32>,
{
    type Part = dsp::Stereo<R::Part>;
    const NAME: &'static str = R::NAME;
    const CLASS: Class = R::CLASS;
    fn build(rate: f32) -> dsp::Stereo<R::Part> {
        dsp::Stereo::new(|| R::build(rate))
    }
}

impl<R: Effect> Both<R>
where
    R::Part: Part<Frame = f32>,
    <R::Part as Dry>::Twin: Part<Frame = f32>,
{
    /// The node.
    pub const fn new() -> Fx<Both<R>> {
        Fx::new()
    }

    /// The mono kind's port `key`, on both sides.
    pub const fn port<U>(key: Port<Fx<R>, U>) -> Port<Fx<Both<R>>, U> {
        Port::new(key.index())
    }
}

/// Registers a part as an effect node, in one line: the recipe's name (a type
/// this defines), its part, its [`Class`], how it is built for a rate, and,
/// after a `;`, the part's parameters that the recipe offers as the node's
/// typed ports, each `NAME: Unit` (the part's own key of that name) or
/// `NAME: Unit = key` (a key of a part inside a composition). The recipe then
/// has `new()` and `keyed()` (the node), `SIGNAL` (its control signal, for a
/// part that makes one) and a typed port per parameter named.
///
/// ```rust
/// use crate::song::{Curve, SongBuilder};
///
/// fx::effect!(pub Room = dsp::Reverb, Effect, dsp::Reverb::new; DECAY: Seconds, FREEZE: Ratio);
///
/// fn add_room(song: &mut SongBuilder) {
///     let room = song.add(Room::new());
///     song.bind(room, Room::DECAY, Curve::constant(4.0));
/// }
/// ```
#[macro_export]
macro_rules! effect {
    (
        $(#[$doc:meta])*
        $vis:vis $name:ident = $part:ty, $class:ident, $build:expr
        $(; $($key:ident : $unit:ident $(= $val:expr)?),* $(,)?)?
    ) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis enum $name {}

        impl $crate::fx::Effect for $name {
            type Part = $part;
            const NAME: &'static str = stringify!($name);
            const CLASS: $crate::fx::Class = $crate::fx::Class::$class;
            fn build(rate: f32) -> $part {
                let build: fn(f32) -> $part = $build;
                build(rate)
            }
        }

        impl $name {
            /// The node, each part keyed off its own input.
            pub const fn new() -> $crate::fx::Fx<$name> {
                $crate::fx::Fx::new()
            }

            /// The node with a sidechain: its key is the audio inputs past
            /// its own (the same node as `new()` for a part with no key).
            pub const fn keyed() -> $crate::fx::Fx<$name> {
                $crate::fx::Fx::keyed()
            }

            /// Its control signal, for a part that makes one.
            pub const SIGNAL: $crate::fx::ModOut<$crate::fx::Fx<$name>> = $crate::fx::ModOut::new(0);

            $($(
                pub const $key: $crate::fx::PortOf<$name, $crate::fx::unit::$unit> =
                    $crate::fx::port::<$name, $crate::fx::unit::$unit>($crate::__effect_key!($part, $key $(, $val)?));
            )*)?
        }

        const _: () = {
            let _ = ($name::new, $name::keyed, $name::SIGNAL);
            $($(
                let _ = $name::$key;
            )*)?
        };
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __effect_key {
    ($part:ty, $key:ident) => {
        <$part>::$key
    };
    ($part:ty, $key:ident, $val:expr) => {
        $val
    };
}

/// A part's unit as a song's: what a typed port key of an effect node is in.
pub trait SongUnit {
    type Unit: crate::song::Unit;
}

macro_rules! song_units {
    ($($name:ident),*) => {$(
        impl SongUnit for unit::$name {
            type Unit = crate::song::$name;
        }
    )*};
}

song_units!(Hz, Cents, Gain, Ratio, Db, Seconds);

/// The song's typed port of effect `R` for a parameter in unit `U`.
pub type PortOf<R, U> = Port<Fx<R>, <U as SongUnit>::Unit>;

/// The song's typed port key for parameter `key` of effect `R`'s part: so a
/// curve, a source or a modulation edge in the wrong unit does not compile.
pub const fn port<R: Effect, U: SongUnit>(key: Key<R::Part, U>) -> PortOf<R, U> {
    Port::new(key.index())
}

/// An effect node: effect `R`'s part, and whether it listens to a sidechain
/// (a keyed part's key comes from its own inputs past its channels;
/// otherwise each part keys off its own input). Two nodes of one effect are
/// the same node when they agree on the sidechain.
pub struct Fx<R> {
    keyed: bool,
    _recipe: PhantomData<fn() -> R>,
}

impl<R> Clone for Fx<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Fx<R> {}

impl<R> PartialEq for Fx<R> {
    fn eq(&self, o: &Fx<R>) -> bool {
        self.keyed == o.keyed
    }
}

impl<R: Effect> std::fmt::Debug for Fx<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", R::NAME)?;
        if self.keyed {
            write!(f, " keyed")
        } else {
            Ok(())
        }
    }
}

/// The part's table as port specs, held in a constant so a generic node type
/// can hand out a `&'static` slice of exactly its length.
struct Specs {
    items: [PortSpec; MOST],
    len: usize,
}

const NO_PORT: PortSpec = PortSpec {
    name: "",
    unit: "",
    scope: Scope::Node,
    read: Read::Always,
    rate: Rate::Block,
    lo: 0.0,
    hi: 0.0,
    default: 0.0,
    dry_default: 0.0,
    roles: &[],
    word: "",
    says: "",
    least: 0.0,
    habit: "",
};

/// A song's port spec for each of a part's parameters, in key order.
const fn specs(table: &dsp::Table) -> Specs {
    let mut items = [NO_PORT; MOST];
    let mut rest = table.slice();
    let mut i = 0;
    while let [p, tail @ ..] = rest {
        let (_, free) = items.split_at_mut(i);
        if let [slot, ..] = free {
            *slot = PortSpec {
                name: p.name,
                unit: p.unit,
                scope: Scope::Node,
                read: Read::Always,
                rate: match p.rate {
                    dsp::Rate::Audio => Rate::Audio,
                    dsp::Rate::Block => Rate::Block,
                },
                lo: p.lo,
                hi: p.hi,
                default: p.default,
                dry_default: p.default,
                roles: &[],
                word: "",
                says: "",
                least: p.lo,
                habit: "",
            };
        }
        i += 1;
        rest = tail;
    }
    Specs {
        items,
        len: table.len(),
    }
}

impl<R: Effect> Fx<R> {
    /// The node, each part keyed off its own input.
    pub const fn new() -> Fx<R> {
        Fx {
            keyed: false,
            _recipe: PhantomData,
        }
    }

    /// The node with a sidechain: its key is the audio inputs past its own.
    /// For a part that listens to no key it is the node `new()` makes.
    pub const fn keyed() -> Fx<R> {
        Fx {
            keyed: <R::Part as Part>::KEYED,
            _recipe: PhantomData,
        }
    }

    /// Its control signal, for a part that makes one (a follower's level).
    pub const SIGNAL: ModOut<Fx<R>> = ModOut::new(0);

    /// Refused where the type is formed: a part with more parameters than a
    /// node may have ports for.
    const SPECS: Specs = {
        assert!(
            <R::Part as Part>::PARAMS.whole(),
            "an effect's part has more than MOST parameters"
        );
        specs(&<R::Part as Part>::PARAMS)
    };
    const HELD: &'static Specs = &Self::SPECS;
    const SIGNALS: [ModSpec; 1] = [match <R::Part as Part>::SIGNAL {
        Some((lo, hi)) => ModSpec {
            name: "SIGNAL",
            lo,
            hi,
        },
        None => ModSpec {
            name: "",
            lo: 0.0,
            hi: 1.0,
        },
    }];
    const SIGNALS_HELD: &'static [ModSpec; 1] = &Self::SIGNALS;
}

impl<R: Effect> Default for Fx<R> {
    fn default() -> Fx<R> {
        Fx::new()
    }
}

impl<R: Effect> Kind for Fx<R> {
    type Hit = NoNotes;
    const PORTS: &'static [PortSpec] = Self::HELD.items.split_at(Self::HELD.len).0;
    const MODS: &'static [ModSpec] = match <R::Part as Part>::SIGNAL {
        Some(_) => Self::SIGNALS_HELD,
        None => &[],
    };

    fn shape(&self) -> Shape {
        let channels = <<R::Part as Part>::Frame as Frame>::CHANNELS as u16;
        let keys = if self.keyed { channels } else { 0 };
        Shape {
            audio_in: channels + keys,
            audio_out: channels,
            latency: <R::Part as Part>::LATENCY as u32,
            class: R::CLASS,
            ..Shape::default()
        }
    }

    fn make(&self, prep: Prepare) -> Box<dyn Node> {
        Box::new(FxNode::<R::Part> {
            driven: Driven::new(R::build(prep.rate as f32)),
            keyed: self.keyed,
            frames: [<R::Part as Part>::Frame::default(); Q],
            key: [<R::Part as Part>::Frame::default(); Q],
            signal: [0.0; Q],
            curves: Box::new([[0.0; Q]; MOST]),
        })
    }

    /// Left out of a dry song, an effect is its part's dry twin: what it does
    /// to what passes it when neutral (late by its latency, and turned as its
    /// crossover turns where it has one), driven by the same ports, keyed by
    /// nothing.
    fn bypass(&self, prep: Prepare) -> Option<Box<dyn Node>> {
        type Twin<R> = <<R as Effect>::Part as Dry>::Twin;
        let twin = R::build(prep.rate as f32).twin();
        Some(Box::new(FxNode::<Twin<R>> {
            driven: Driven::new(twin),
            keyed: false,
            frames: [<Twin<R> as Part>::Frame::default(); Q],
            key: [<Twin<R> as Part>::Frame::default(); Q],
            signal: [0.0; Q],
            curves: Box::new([[0.0; Q]; MOST]),
        }))
    }

    fn playable(_: &NoNotes) -> bool {
        true
    }
}

/// A node's control signal: its first modulation output, whatever its kind.
const SIGNAL: ModOut<()> = ModOut::new(0);

/// The running node: the part, driven a slice at a time.
struct FxNode<P: Part> {
    driven: Driven<P>,
    keyed: bool,
    frames: [P::Frame; Q],
    key: [P::Frame; Q],
    signal: [f32; Q],
    /// A curve's values a frame, for a port a curve drives at audio rate.
    curves: Box<[[f32; Q]; MOST]>,
}

impl<P: Part> std::fmt::Debug for FxNode<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} passing: {:?}", self.driven, self.frames)
    }
}

impl<P: Part> Node for FxNode<P> {
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        Some(self)
    }

    fn reset(&mut self) {
        self.driven.reset();
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let FxNode {
            driven,
            keyed,
            frames,
            key,
            signal,
            curves,
        } = self;
        let n = cx.frames().min(Q);
        let channels = P::Frame::CHANNELS;
        // The inputs, as frames (and the key's, past them).
        let mut ins: [&[f32]; 2] = [&[], &[]];
        let mut keys: [&[f32]; 2] = [&[], &[]];
        for (c, slot) in ins.iter_mut().enumerate().take(channels) {
            *slot = cx.input(c);
        }
        if *keyed {
            for (c, slot) in keys.iter_mut().enumerate().take(channels) {
                *slot = cx.input(channels + c);
            }
        }
        let read = |side: &[&[f32]; 2], i: usize| {
            P::Frame::from_fn(|c| side.get(c).and_then(|s| s.get(i)).copied().unwrap_or(0.0))
        };
        for (i, f) in frames.iter_mut().take(n).enumerate() {
            *f = read(&ins, i);
        }
        if *keyed {
            for (i, f) in key.iter_mut().take(n).enumerate() {
                *f = read(&keys, i);
            }
        }
        // The ports, as controls: a constant, the engine's own frames, or a
        // curve read on its frames.
        let table = P::PARAMS;
        let count = table.len().min(MOST);
        let mut controls = [Control::Constant(0.0); MOST];
        for (i, (c, buf)) in controls
            .iter_mut()
            .zip(curves.iter_mut())
            .take(count)
            .enumerate()
        {
            let port: Port<(), ()> = Port::new(i as u16);
            *c = match cx.value(port) {
                Value::One(Plain::Static(v)) => Control::Constant(v),
                Value::One(Plain::Audio(s)) => Control::Signal(s),
                curve => {
                    for (k, slot) in buf.iter_mut().take(n).enumerate() {
                        *slot = curve.at(k);
                    }
                    Control::Signal(buf.get(..n).unwrap_or(&[]))
                }
            };
        }
        let (controls, _) = controls.split_at(count);
        // The onsets, each on its own frame and each one (two on a frame are
        // two, in the engine's order): read from the engine's events as the
        // driver comes to them, so none is held, merged or dropped. The
        // driver enters that frame (its clock and values) before the part
        // hears of it.
        let onsets = cx.events().iter().filter_map(|e| match e.what {
            What::Onset { velocity } => Some(Onset {
                at: e.at as usize,
                velocity,
            }),
            _ => None,
        });
        let io = Io {
            frames: frames.get_mut(..n).unwrap_or(&mut []),
            key: if *keyed { key.get(..n) } else { None },
            signal: if P::SIGNAL.is_some() {
                signal.get_mut(..n)
            } else {
                None
            },
            onsets,
        };
        driven.process(cx.now().0, io, controls);
        // The outputs, and the control signal.
        for c in 0..channels {
            let out = cx.output(c);
            for (o, f) in out.iter_mut().zip(frames.iter()) {
                *o = f.channel(c);
            }
        }
        if P::SIGNAL.is_some() {
            let m = cx.mod_out(SIGNAL);
            for (o, s) in m.iter_mut().zip(signal.iter()) {
                *o = *s;
            }
        }
        if driven.quiet() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

#[cfg(test)]
mod tests;

pub use crate::effect;
