//! The master and the default strip, as ordinary graph: library functions
//! that add plain nodes and edges, with no node the engine treats apart. A
//! song gets a good mix in a few lines, and can replace any piece of it.
//!
//! ```text
//! let mut desk = fx::desk::Desk::new(&mut s, Space::default());
//! let mut bass = desk.pumped(&mut s, bass_node.pair(), Track::LOW, kit::kick_pump(k));
//! desk.ride_send(&mut s, &mut bass, Bus::Echo, throw)?;
//! ```
//!
//! What goes in is a stereo sound ([`song::Pair`]: a node and two of its
//! outputs). A track's strip, in order: optional bell EQ, the side below the crossover taken out
//! (low-mono, for a bass or a kick) and the side above it widened or
//! narrowed, a ducker that onsets press down (made only with what presses
//! it: [`Desk::pumped`]), a fader (level and pan); then, after the fader, a
//! send to a room and one to an echo (sends: a dry song leaves them silent,
//! and so its returns), each there only where the track sends or a ride
//! opens it ([`Desk::ride_send`]). The returns, each through a fader of its
//! own (to ride: a room cut dead, [`Desk::ride_return`]), and every fader
//! meet on the mix bus; what the song inserts on the whole mix follows it in
//! series ([`Desk::insert`]); then the master, which goes out on channels 0
//! and 1. A parallel drive (a drive beside its dry twin, summed) is one call
//! ([`Desk::drive_bus`]). Every node takes the builder's next id.
//!
//! The desk alters no value it is given: a level, a pan, a width or a depth
//! outside its port's range is refused at `build`, as any curve is. A strip
//! has one owner (it is not `Copy`), so it has one send of each kind; each
//! thing the desk rides is ridden once (a ride replaces what a track set,
//! and a second ride is refused, in words: [`Ridden`]).

use crate::stage::Stage;
use crate::{
    Band, Both, Ducker, Echo, Fx, HighPass, Master, Room, Send, StereoDrive, StereoDriveDry,
    Utility, Width,
};
use dsp::MasterSettings;
use dsp::space::{MOST_SOURCES, Mic, Room as Walls};
use song::{Curve, Db, Kind, NodeRef, Pair, Seconds, SongBuilder};

/// The corner under which a strip's low-mono leaves no side (Hz).
pub const LOW_MONO: f32 = 120.0;
/// Half, in decibels: two equal paths summed at this are one at its own
/// level.
pub const HALF_DB: f32 = -6.020_6;

/// Adds the master, set to `settings`, out on channels 0 and 1; each setting
/// a constant on its port (a setting: kept in a dry song).
pub fn master(s: &mut SongBuilder, settings: MasterSettings) -> NodeRef<Fx<Master>> {
    let m = s.add(Master::new());
    let v = settings;
    s.bind(m, Master::LOW_CUT, Curve::constant(v.low_cut));
    s.bind(m, Master::LOW_Q, Curve::constant(0.7));
    s.bind(m, Master::SHELF_HZ, Curve::constant(v.shelf_hz));
    s.bind(m, Master::SHELF_Q, Curve::constant(0.7));
    s.bind(m, Master::SHELF_DB, Curve::constant(v.shelf_db));
    s.bind(m, Master::GLUE_DB, Curve::constant(v.glue_db));
    s.bind(m, Master::RATIO, Curve::constant(v.ratio));
    s.bind(m, Master::ATTACK, Curve::constant(0.012));
    s.bind(m, Master::RELEASE, Curve::constant(0.18));
    s.bind(m, Master::KNEE, Curve::constant(v.knee));
    s.bind(m, Master::MAKEUP, Curve::constant(v.makeup_db));
    s.bind(m, Master::DRIVE, Curve::constant(v.drive));
    s.bind(m, Master::CLIP_CEILING, Curve::constant(v.ceiling_db));
    s.bind(m, Master::CEILING, Curve::constant(v.ceiling_db));
    s.bind(m, Master::LIMIT_RELEASE, Curve::constant(0.12));
    s.output_pair(m.pair(), [0, 1]);
    m
}

/// The room a desk's sends go into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// Seconds the room's tail takes to fall 60 dB, its size (0.1 .. 2),
    /// how soon its highs die (0 .. 1) and its pre-delay (s).
    pub decay: f32,
    pub size: f32,
    pub damp: f32,
    pub predelay: f32,
    /// The echo's time (s), feedback (0 .. 0.98) and the corner its repeats
    /// lose their lows under (Hz).
    pub echo: f32,
    pub feedback: f32,
    pub echo_low: f32,
}

impl Space {
    /// The room a band is played in when nothing else is asked.
    pub const PLAIN: Space = Space {
        decay: 2.2,
        size: 1.0,
        damp: 0.4,
        predelay: 0.012,
        echo: 0.375,
        feedback: 0.35,
        echo_low: 250.0,
    };
    /// A long room, large, the band heard through it before its first
    /// reflections: six seconds, the size of the largest, 40 ms of
    /// pre-delay. A wall of tremolo guitars fed into it nearly at their
    /// fader's level keeps its tail within a few decibels of the band
    /// (the blackgaze world's room; cut its lows at about 400 Hz with
    /// `fx::Room::LOW_CUT` on the desk's room so the bass and kick stay
    /// dry and in the middle).
    pub const LONG: Space = Space {
        decay: 6.0,
        size: 2.0,
        damp: 0.45,
        predelay: 0.04,
        ..Space::PLAIN
    };
}

impl Default for Space {
    fn default() -> Space {
        Space::PLAIN
    }
}

/// A room the band stands in ([`Stage`]), under the strips: the strips
/// stay the direct sound, and a strip with a place ([`Track::place`]) sends
/// to its player in the room, not to the reverb. The room returns its
/// reflections and its tail (nothing of the players themselves: that, later
/// by the distance, would comb against the strips), each player's send
/// raised by its distance from the pair, so the room stands to a strip as
/// it would to that player's direct sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staged {
    pub room: Walls,
    /// The left microphone and the right.
    pub mics: [Mic; 2],
    /// How many surfaces a path is followed through (0 to 2).
    pub order: u8,
    /// The room's level (dB) against what the pair hears.
    pub level: f32,
}

impl Staged {
    /// A studio's live room (6 by 5 by 3 m) heard by a spaced pair (two
    /// that hear all round, 0.6 m apart) a metre from the wall behind it,
    /// 15 dB down: about as loud for one send as the plain reverb is, for
    /// a player two and a half metres from the pair. (Spaced, not crossed:
    /// two cardioids 0.17 m apart hear a third of the room's field each,
    /// and under a mix that left its sides 1.8 dB short between 500 Hz and
    /// 2 kHz of what a reverb gave; this pair gives half of that back,
    /// and costs a sum to mono under 0.03 dB in any band.)
    pub fn live() -> Staged {
        Staged {
            room: Walls::LIVE,
            mics: Mic::spaced([3.0, 1.0, 1.6], 0.6),
            order: 2,
            level: -15.0,
        }
    }
}

/// One parametric band before width and pumping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bell {
    pub hz: f32,
    pub q: f32,
    pub db: f32,
}

/// How a track sits in the mix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// Its level (dB) and place (-1 left .. 1 right).
    pub level: f32,
    pub pan: f32,
    pub bell: Option<Bell>,
    /// Width crossover in Hz, normally [`LOW_MONO`].
    pub crossover: f32,
    /// Its side under the crossover taken out, and its side over it times
    /// `width` (1: as it comes; 0..2).
    pub low_mono: bool,
    pub width: f32,
    /// Its sends after the fader (dB; none: no send).
    pub room: Option<f32>,
    pub echo: Option<f32>,
    /// Where its player stands in the desk's stage (m across, away and
    /// up), if the desk has one ([`Desk::staged`]): its room send goes to
    /// that player, not to the reverb. On a desk with no stage, or past
    /// the players a stage has, it says nothing.
    pub place: Option<[f32; 3]>,
}

impl Track {
    /// A track as it comes: no low-mono, no sends.
    pub const PLAIN: Track = Track {
        level: 0.0,
        pan: 0.0,
        low_mono: false,
        crossover: LOW_MONO,
        bell: None,
        width: 1.0,
        room: None,
        echo: None,
        place: None,
    };
    /// A kick's or a bass's: low-mono, dry.
    pub const LOW: Track = Track {
        low_mono: true,
        ..Track::PLAIN
    };
}

/// A ducker on a strip and what presses it: the onsets of `by`'s notes that
/// `when` passes (a kick's on a bass), on their own frame with no lag, by
/// `depth` (0..1) times their velocity, let go over `release` seconds (a
/// one-pole time constant).
pub struct Pump<K: Kind> {
    pub by: NodeRef<K>,
    pub when: fn(&K::Hit) -> bool,
    pub depth: f32,
    pub release: f32,
}

impl<K: Kind> Clone for Pump<K> {
    fn clone(&self) -> Pump<K> {
        *self
    }
}

impl<K: Kind> Copy for Pump<K> {}

/// Where a send goes, and the return it comes back by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    Room,
    Echo,
}

/// What a desk was asked to ride a second time: refused, so no ride is lost
/// or doubled without a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ridden {
    /// A strip's send into this bus (its fader is the strip's).
    Send(Bus, song::NodeId),
    /// This bus's return.
    Return(Bus),
    /// The room's decay.
    Decay,
}

impl std::fmt::Display for Ridden {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ridden::Send(bus, fader) => {
                write!(
                    f,
                    "the strip of fader {fader:?}: its {bus:?} send ridden twice"
                )
            }
            Ridden::Return(bus) => write!(f, "the {bus:?} return ridden twice"),
            Ridden::Decay => write!(f, "the room's decay ridden twice"),
        }
    }
}

impl std::error::Error for Ridden {}

/// One track's strip: the nodes it is made of, each to drive. It has one
/// owner, and what it holds is the desk's to change: a copy, or a slot
/// emptied from outside, would make a second send.
pub struct Strip {
    mono: Option<NodeRef<Fx<Width>>>,
    duck: Option<NodeRef<Fx<Ducker>>>,
    fader: NodeRef<Fx<Utility>>,
    room: Option<NodeRef<Fx<Send>>>,
    echo: Option<NodeRef<Fx<Send>>>,
    /// The input of the desk's stage its player stands at, if it has one.
    place: Option<u16>,
    /// Whether its room and echo sends have been ridden.
    ridden: [bool; 2],
}

/// A mix: the master, the mix bus before it, a room and an echo returning
/// onto the bus, and the strips of the tracks added. What it holds is its
/// own to change (read, each node to drive, through its accessors).
pub struct Desk {
    master: NodeRef<Fx<Master>>,
    /// Where every fader and return meets: a utility at unity, into what is
    /// inserted after it, then the master.
    bus: NodeRef<Fx<Utility>>,
    room: NodeRef<Fx<Room>>,
    echo: NodeRef<Fx<Echo>>,
    /// The room's and the echo's returns onto the bus: faders at 0 dB.
    room_return: NodeRef<Fx<Utility>>,
    echo_return: NodeRef<Fx<Utility>>,
    /// What the master hears: the bus, or the last stage inserted after it.
    tail: Pair,
    /// Whether the room's and the echo's returns, and the decay, have been
    /// ridden.
    returns: [bool; 2],
    decay: bool,
    /// The room the band stands in and where each of its inputs' players
    /// stands, on a desk that has one.
    stage: Option<(NodeRef<Stage>, Vec<[f32; 3]>)>,
}

impl Strip {
    /// Its low-mono and width stage, where it has one.
    pub fn mono(&self) -> Option<NodeRef<Fx<Width>>> {
        self.mono
    }

    /// Its ducker, where it has one.
    pub fn duck(&self) -> Option<NodeRef<Fx<Ducker>>> {
        self.duck
    }

    pub fn fader(&self) -> NodeRef<Fx<Utility>> {
        self.fader
    }

    /// Its send into `bus`, where it has one.
    pub fn send(&self, bus: Bus) -> Option<NodeRef<Fx<Send>>> {
        match bus {
            Bus::Room => self.room,
            Bus::Echo => self.echo,
        }
    }
}

/// A parallel drive: its `DRIVE` (0..1) and the crossover (Hz) under which
/// it leaves the sound clean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriveBus {
    pub drive: f32,
    pub crossover: f32,
}

/// Input and output pairs of a subgraph inserted into a strip.
pub type Via = (Pair, Pair);

/// A bus's index in what a desk and a strip keep of it.
fn slot(bus: Bus) -> usize {
    match bus {
        Bus::Room => 0,
        Bus::Echo => 1,
    }
}

impl Desk {
    pub fn master(&self) -> NodeRef<Fx<Master>> {
        self.master
    }

    /// The mix bus (before what is inserted after it).
    pub fn bus(&self) -> NodeRef<Fx<Utility>> {
        self.bus
    }

    pub fn room(&self) -> NodeRef<Fx<Room>> {
        self.room
    }

    pub fn echo(&self) -> NodeRef<Fx<Echo>> {
        self.echo
    }

    /// The return of `bus` onto the mix bus.
    pub fn back(&self, bus: Bus) -> NodeRef<Fx<Utility>> {
        match bus {
            Bus::Room => self.room_return,
            Bus::Echo => self.echo_return,
        }
    }

    /// The master (the band's settings), the room and the echo of `space`.
    pub fn new(s: &mut SongBuilder, space: Space) -> Desk {
        Desk::with_master(s, space, MasterSettings::BAND)
    }

    pub fn with_master(s: &mut SongBuilder, space: Space, settings: MasterSettings) -> Desk {
        let m = master(s, settings);
        let bus = s.add(Utility::new());
        let room = s.add(Room::new());
        s.bind(room, Room::DECAY, Curve::constant(space.decay));
        s.bind(room, Room::SIZE, Curve::constant(space.size));
        s.bind(room, Room::DAMP, Curve::constant(space.damp));
        s.bind(room, Room::PREDELAY, Curve::constant(space.predelay));
        let echo = s.add(Echo::new());
        s.bind(echo, Echo::TIME, Curve::constant(space.echo));
        s.bind(echo, Echo::FEEDBACK, Curve::constant(space.feedback));
        s.bind(echo, Echo::LOW, Curve::constant(space.echo_low));
        let room_return = s.add(Utility::new());
        let echo_return = s.add(Utility::new());
        s.wire(room.pair(), room_return.pair());
        s.wire(echo.pair(), echo_return.pair());
        s.wire(room_return.pair(), bus.pair());
        s.wire(echo_return.pair(), bus.pair());
        s.wire(bus.pair(), m.pair());
        Desk {
            master: m,
            bus,
            room,
            echo,
            room_return,
            echo_return,
            tail: bus.pair(),
            returns: [false; 2],
            decay: false,
            stage: None,
        }
    }

    /// The same desk with a room the band stands in ([`Staged`]): a player
    /// at each of `places` (each once; past the most a room holds they are
    /// left to the reverb), its return through a high-pass at `low_cut`
    /// (Hz) where one is given, onto the room's return fader. With no
    /// places it is the desk [`Desk::with_master`] makes, node for node;
    /// with some, the stage's nodes come after all of those.
    pub fn staged(
        s: &mut SongBuilder,
        space: Space,
        settings: MasterSettings,
        staged: Staged,
        places: &[[f32; 3]],
        low_cut: Option<f32>,
    ) -> Desk {
        let mut desk = Desk::with_master(s, space, settings);
        if places.is_empty() {
            return desk;
        }
        let places: Vec<[f32; 3]> = places.iter().copied().take(MOST_SOURCES).collect();
        let stage = s.add(Stage {
            room: staged.room,
            mics: staged.mics,
            places: places.clone(),
            order: staged.order,
            even: true,
        });
        let level = 10f32.powf(staged.level / 20.0);
        s.bind(stage, Stage::DIRECT, Curve::constant(0.0));
        s.bind(stage, Stage::EARLY, Curve::constant(level));
        s.bind(stage, Stage::LATE, Curve::constant(level));
        let sound = match low_cut {
            Some(hz) => {
                let cut = s.add(HighPass::new());
                s.bind(cut, HighPass::CUTOFF, Curve::constant(hz));
                s.chain(stage.pair(), cut)
            }
            None => stage.pair(),
        };
        s.wire(sound, desk.room_return.pair());
        desk.stage = Some((stage, places));
        desk
    }

    /// The strip for `from` (a mono source gives one output twice), onto the
    /// mix bus.
    pub fn track(&self, s: &mut SongBuilder, from: Pair, track: Track) -> Strip {
        self.strip(s, from, track, None)
    }

    /// The strip for `from`, its ducker pressed by `pump`.
    pub fn pumped<P: Kind>(
        &self,
        s: &mut SongBuilder,
        from: Pair,
        track: Track,
        pump: Pump<P>,
    ) -> Strip {
        let d = s.add(Ducker::new());
        s.bind(d, Ducker::DEPTH, Curve::constant(pump.depth));
        s.bind(d, Ducker::RELEASE, Curve::constant(pump.release));
        s.onsets(pump.by, d, pump.when);
        let mut strip = self.strip(s, from, track, Some((d.pair(), d.pair())));
        strip.duck = Some(d);
        strip
    }

    /// Route `from` through bell and width, then through `via` (if supplied),
    /// then through the fader to the mix bus and sends. Author and connect
    /// the insert's internal nodes first; the desk patches its two ends.
    pub fn strip(&self, s: &mut SongBuilder, from: Pair, track: Track, via: Option<Via>) -> Strip {
        let wide = track.width.to_bits() != 1.0f32.to_bits();
        let mut sound = from;
        if let Some(bell) = track.bell {
            let eq = s.add(Both::<Band>::new());
            s.bind(eq, Both::port(Band::FREQ), Curve::constant(bell.hz));
            s.bind(eq, Both::port(Band::Q), Curve::constant(bell.q));
            s.bind(eq, Both::port(Band::GAIN), Curve::constant(bell.db));
            sound = s.chain(sound, eq);
        }
        let mono = (track.low_mono || wide).then(|| {
            let w = s.add(Width::new());
            s.bind(w, Width::CROSSOVER, Curve::constant(track.crossover));
            let low = if track.low_mono { 0.0 } else { 1.0 };
            s.bind(w, Width::LOW, Curve::constant(low));
            s.bind(w, Width::WIDTH, Curve::constant(track.width));
            sound = s.chain(sound, w);
            w
        });
        if let Some((input, output)) = via {
            s.wire(sound, input);
            sound = output;
        }
        let fader = s.add(Utility::new());
        s.bind(fader, Utility::GAIN, Curve::constant(track.level));
        s.bind(fader, Utility::BALANCE, Curve::constant(track.pan));
        s.wire(sound, fader.pair());
        s.wire(fader.pair(), self.bus.pair());
        let place = track.place.and_then(|at| {
            let (_, places) = self.stage.as_ref()?;
            u16::try_from(places.iter().position(|p| *p == at)?).ok()
        });
        let mut strip = Strip {
            mono,
            duck: None,
            fader,
            room: None,
            echo: None,
            place,
            ridden: [false; 2],
        };
        for (bus, level) in [(Bus::Room, track.room), (Bus::Echo, track.echo)] {
            if let Some(level) = level {
                self.send(s, &mut strip, bus, Curve::constant(level));
            }
        }
        strip
    }

    /// `strip`'s send into `bus` driven by `level` (dB), made where the
    /// strip has none: the send a track asked for at a level, or one a ride
    /// opens. One that is there is driven by `level` from now on.
    fn send(&self, s: &mut SongBuilder, strip: &mut Strip, bus: Bus, level: Curve<Db>) {
        let slot = match bus {
            Bus::Room => &mut strip.room,
            Bus::Echo => &mut strip.echo,
        };
        let send = match *slot {
            Some(send) => {
                s.unbind(send, Send::GAIN);
                send
            }
            None => {
                let send = s.add(Send::new());
                s.wire(strip.fader.pair(), send.pair());
                match (bus, strip.place, &self.stage) {
                    // (Both sides of the send into its player's one input.)
                    (Bus::Room, Some(player), Some((stage, _))) => {
                        s.audio(send, 0, *stage, player);
                        s.audio(send, 1, *stage, player);
                    }
                    (Bus::Room, ..) => s.wire(send.pair(), self.room.pair()),
                    (Bus::Echo, ..) => s.wire(send.pair(), self.echo.pair()),
                }
                *slot = Some(send);
                send
            }
        };
        s.bind(send, Send::GAIN, level);
    }

    /// `strip`'s send into `bus` ridden by `level` (dB): a throw into the
    /// echo, a pad swelling into the room. The send is made where the strip
    /// has none (no level is needed to ride one), and a level the track gave
    /// it gives way to the ride. A second ride of the same send is refused.
    pub fn ride_send(
        &self,
        s: &mut SongBuilder,
        strip: &mut Strip,
        bus: Bus,
        level: Curve<Db>,
    ) -> Result<(), Ridden> {
        let ridden = strip
            .ridden
            .get_mut(slot(bus))
            .ok_or(Ridden::Send(bus, strip.fader.id()))?;
        if *ridden {
            return Err(Ridden::Send(bus, strip.fader.id()));
        }
        *ridden = true;
        self.send(s, strip, bus, level);
        Ok(())
    }

    /// `bus`'s return ridden by `level` (dB): a room cut dead. A second ride
    /// is refused.
    pub fn ride_return(
        &mut self,
        s: &mut SongBuilder,
        bus: Bus,
        level: Curve<Db>,
    ) -> Result<(), Ridden> {
        let ridden = self.returns.get_mut(slot(bus)).ok_or(Ridden::Return(bus))?;
        if *ridden {
            return Err(Ridden::Return(bus));
        }
        *ridden = true;
        let fader = match bus {
            Bus::Room => self.room_return,
            Bus::Echo => self.echo_return,
        };
        s.bind(fader, Utility::GAIN, level);
        Ok(())
    }

    /// The room's decay ridden by `seconds` in place of its space's: a tail
    /// flushed while its return is cut. A second ride is refused.
    pub fn ride_decay(
        &mut self,
        s: &mut SongBuilder,
        seconds: Curve<Seconds>,
    ) -> Result<(), Ridden> {
        if self.decay {
            return Err(Ridden::Decay);
        }
        self.decay = true;
        s.unbind(self.room, Room::DECAY);
        s.bind(self.room, Room::DECAY, seconds);
        Ok(())
    }

    /// `stage` on the whole mix, after the mix bus and after every stage
    /// inserted before it, before the master: inserts run in series, each
    /// one node (a chain is so many inserts, in order), wired as it is put
    /// in.
    pub fn insert<K: Kind>(&mut self, s: &mut SongBuilder, stage: NodeRef<K>) {
        s.unwire(self.tail, self.master.pair());
        let next = s.chain(self.tail, stage);
        s.wire(next, self.master.pair());
        self.tail = next;
    }

    /// `from` through a drive above its crossover beside the drive's dry
    /// twin, the two summed at half each: the sound to take a strip from.
    /// Under the crossover both paths are the same clean lows, so the sum is
    /// the input's own level there. In a dry song, whose drive is its twin
    /// too, the bus is that twin: the input through the crossover's
    /// all-pass, at unity level, late by its latency (its phase turned
    /// around the crossover, its magnitude not).
    pub fn drive_bus(&self, s: &mut SongBuilder, from: Pair, bus: DriveBus) -> Pair {
        let DriveBus { drive, crossover } = bus;
        let d = s.add(StereoDrive::new());
        let twin = s.add(StereoDriveDry::new());
        let sum = s.add(Utility::new());
        s.bind(d, StereoDrive::DRIVE, Curve::constant(drive));
        s.bind(d, StereoDrive::CROSSOVER, Curve::constant(crossover));
        s.bind(twin, StereoDriveDry::CROSSOVER, Curve::constant(crossover));
        s.bind(sum, Utility::GAIN, Curve::constant(HALF_DB));
        let driven = s.chain(from, d);
        let clean = s.chain(from, twin);
        s.wire(driven, sum.pair());
        s.wire(clean, sum.pair());
        sum.pair()
    }
}
