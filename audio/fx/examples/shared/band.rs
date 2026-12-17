//! A short band built of effect nodes, for listening and for timing: each
//! case of the graph proof alone ([`cases`]) and all of them together
//! ([`song`]). Its sounds are made here, simply: a kick, a bass, hats of
//! noise and a pad.

use fx::{Compressor, Drive, DriveDry, Ducker, Echo, Filter, Follower, Fx, Gate, Room, Utility};
use song::{
    Activity, Beat, BuildError, Curve, Lfo, Map, Node, NodeId, NodeRef, Note, NoteId, Run, Shape,
    Song, SongBuilder, SongFrame, Source, Tap, Tempo, TempoMap, Wave, What,
};

/// Sixteenths of a beat in the band (120 bpm).
const SIXTEENTHS: i64 = 4;

fn beats(n: i64, d: u32) -> Beat {
    Beat::ratio(n, d).unwrap_or(Beat::ZERO)
}

/// What a voice is played with: how hard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit(pub f32);

/// A voice: a kick (a sine falling from 120 to 45 Hz, dying over 0.4 s), a
/// bass (a held saw, softened), hats (noise dying over 50 ms) or a pad (two
/// sines a few cents apart, held).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Voice {
    Kick,
    Bass(f32),
    Hats,
    Pad(f32),
}

song::kind!(Voice {
    hit: Hit,
    ports: {},
    shape: |_| Shape {
        audio_out: 2,
        ..Shape::default()
    },
    make: |v, p| Sounding {
        voice: *v,
        rate: p.rate as f32,
        t: 0,
        on: false,
        noise: dsp::White::new(5),
        level: 0.0
    },
    playable: |h| h.0.is_finite() && h.0 >= 0.0,
});

pub struct Sounding {
    voice: Voice,
    rate: f32,
    /// Frames since the note began.
    t: u64,
    on: bool,
    noise: dsp::White,
    level: f32,
}

impl Sounding {
    fn sample(&mut self) -> f32 {
        let s = self.t as f32 / self.rate;
        let tau = std::f32::consts::TAU;
        let y = match self.voice {
            Voice::Kick => {
                let hz = 45.0 + 75.0 * (-s / 0.03).exp();
                let phase = 45.0 * s + 75.0 * 0.03 * (1.0 - (-s / 0.03).exp());
                let _ = hz;
                (tau * phase).sin() * (-s / 0.4).exp()
            }
            Voice::Bass(hz) => {
                let p = (hz * s).fract();
                0.6 * (2.0 * p - 1.0) * (1.0 - (-s / 0.005).exp())
            }
            Voice::Hats => 0.5 * self.noise.sample() * (-s / 0.05).exp(),
            Voice::Pad(hz) => {
                let a = (tau * hz * s).sin() + (tau * hz * 1.004 * s).sin();
                0.3 * a * (1.0 - (-s / 0.2).exp())
            }
        };
        self.t += 1;
        y * self.level
    }
}

impl Node for Sounding {
    fn reset(&mut self) {
        (self.t, self.on, self.level) = (0, false, 0.0);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let mut out = [0.0f32; song::Q];
        let events = cx.events();
        let mut next = 0;
        for (i, o) in out.iter_mut().enumerate().take(n) {
            while let Some(e) = events.get(next).filter(|e| e.at as usize == i) {
                match e.what {
                    What::On { velocity, .. } => {
                        (self.t, self.on, self.level) = (0, true, velocity);
                    }
                    What::Off => {
                        // A held voice stops; a struck one dies by itself.
                        if matches!(self.voice, Voice::Bass(_) | Voice::Pad(_)) {
                            self.on = false;
                        }
                    }
                    What::Onset { .. } => {}
                }
                next += 1;
            }
            if self.on {
                *o = self.sample();
            }
        }
        for c in 0..2 {
            for (o, v) in cx.output(c).iter_mut().zip(&out) {
                *o = *v;
            }
        }
        if self.on {
            Activity::Advance
        } else {
            Activity::Dormant
        }
    }
}

/// The voices of the band, playing four bars of eighths.
struct Players {
    kick: NodeRef<Voice>,
    bass: NodeRef<Voice>,
    hats: NodeRef<Voice>,
    pad: NodeRef<Voice>,
}

fn players(s: &mut SongBuilder) -> Players {
    let kick = s.add_as(NodeId(1), Voice::Kick);
    let bass = s.add_as(NodeId(2), Voice::Bass(55.0));
    let hats = s.add_as(NodeId(3), Voice::Hats);
    let pad = s.add_as(NodeId(4), Voice::Pad(220.0));
    let mut id = 0u32;
    let mut note = |s: &mut SongBuilder, v: NodeRef<Voice>, at: Beat, len: Beat, vel: f32| {
        id += 1;
        s.note(v, Note::new(at, len, Hit(1.0)).id(NoteId(id)).velocity(vel));
    };
    for bar in 0..4i64 {
        for beat in 0..4i64 {
            let at = beats(4 * bar + beat, 1);
            note(s, kick, at, beats(1, 4), 1.0);
            for half in 0..2 {
                let at = beats(2 * (4 * bar + beat) + half, 2);
                note(s, hats, at, beats(1, 8), if half == 0 { 0.5 } else { 0.3 });
            }
        }
        note(s, bass, beats(4 * bar, 1), beats(4, 1), 0.8);
        note(s, pad, beats(4 * bar, 1), beats(4, 1), 0.7);
    }
    Players {
        kick,
        bass,
        hats,
        pad,
    }
}

fn map(rate: u32) -> Option<TempoMap> {
    let tempo = Tempo::hold(120_000).ok()?;
    TempoMap::anchored(rate, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)]).ok()
}

/// A builder at `rate` with the players, and a utility on channels 0 and 1
/// to mix into.
fn start(rate: u32) -> Option<(SongBuilder, Players, NodeRef<Fx<Utility>>)> {
    let mut s = SongBuilder::new(map(rate)?);
    let p = players(&mut s);
    let mix = s.add_as(NodeId(100), Utility::new());
    s.output(mix, 0, 0);
    s.output(mix, 1, 1);
    Some((s, p, mix))
}

/// Both sides of `from` into `to`.
fn stereo<A: 'static, B: 'static>(s: &mut SongBuilder, from: NodeRef<A>, to: NodeRef<B>) {
    s.audio(from, 0, to, 0);
    s.audio(from, 1, to, 1);
}

/// The bass through a drive in parallel with itself through the drive's dry
/// twin: the compiler aligns the two by their latency, and the twin turns as
/// the drive's crossover does, so they sum coherently.
fn parallel_drive(s: &mut SongBuilder, p: &Players, mix: NodeRef<Fx<Utility>>) {
    let drive = s.add_as(NodeId(10), Drive::new());
    let sum = s.add_as(NodeId(11), Utility::new());
    // (The dry path through the drive's dry twin, so the two sum coherently
    // at the crossover too.)
    let dry = s.add_as(NodeId(12), DriveDry::new());
    s.audio(p.bass, 0, drive, 0);
    s.audio(p.bass, 0, dry, 0);
    s.audio(drive, 0, sum, 0);
    s.audio(drive, 0, sum, 1);
    s.audio(dry, 0, sum, 0);
    s.audio(dry, 0, sum, 1);
    s.bind(drive, Drive::DRIVE, Curve::constant(0.9));
    s.bind(sum, Utility::GAIN, Curve::constant(-8.0));
    stereo(s, sum, mix);
}

fx::effect!(
    /// A drive mixed with its own input, the input delayed to meet it: a
    /// composition of the DSP crate's parts, registered from outside the
    /// effects crate.
    WetDrive = dsp::WetDry<dsp::Drive>, Effect, |r| dsp::WetDry::new(dsp::Drive::new(r));
    DRIVE: Ratio = dsp::WetDry::inner(dsp::Drive::DRIVE),
    MIX: Ratio = dsp::WetDry::<dsp::Drive>::MIX
);

/// The hats through a filter swept by an oscillator at audio rate, then a
/// little of a drive mixed in.
fn swept_filter(s: &mut SongBuilder, p: &Players, mix: NodeRef<Fx<Utility>>) {
    let filter = s.add_as(NodeId(20), Filter::new());
    s.audio(p.hats, 0, filter, 0);
    let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, beats(2, 1))]);
    s.bind(
        filter,
        Filter::CUTOFF,
        Source::lfo(lfo, Map::onto(300.0, 9_000.0)),
    );
    s.bind(filter, Filter::Q, Curve::constant(4.0));
    let grit = s.add_as(NodeId(21), WetDrive::new());
    s.audio(filter, 0, grit, 0);
    s.bind(grit, WetDrive::DRIVE, Curve::constant(0.7));
    s.bind(grit, WetDrive::MIX, Curve::constant(0.4));
    s.audio(grit, 0, mix, 0);
    s.audio(grit, 0, mix, 1);
}

/// The pad through a gate chopped by a step curve: sixteenths on and off.
fn chopped_gate(s: &mut SongBuilder, p: &Players, mix: NodeRef<Fx<Utility>>) {
    let gate = s.add_as(NodeId(30), Gate::new());
    stereo(s, p.pad, gate);
    // (Each step held to a 64th of a beat before the next sixteenth.)
    let chop: Vec<(Beat, f32)> = (0..64i64)
        .flat_map(|k| {
            let level = if k % 2 == 0 { -96.0 } else { 6.0 };
            let at = beats(16 * k, 16 * SIXTEENTHS as u32);
            let end = beats(16 * (k + 1) - 1, 16 * SIXTEENTHS as u32);
            [(at, level), (end, level)]
        })
        .collect();
    s.bind(gate, Gate::THRESHOLD, Curve::new(chop));
    s.bind(gate, Gate::HOLD, Curve::constant(0.0));
    s.bind(gate, Gate::RELEASE, Curve::constant(0.002));
    stereo(s, gate, mix);
}

/// The hats thrown into an echo whose feedback is high-passed: a send that
/// opens for one beat in the second bar.
fn echo_throw(s: &mut SongBuilder, p: &Players, mix: NodeRef<Fx<Utility>>) {
    let send = s.add_as(NodeId(40), Utility::new());
    let echo = s.add_as(NodeId(41), Echo::new());
    stereo(s, p.hats, send);
    stereo(s, send, echo);
    let throw = Curve::new([
        (beats(6 * 64 - 1, 64), -96.0),
        (beats(6, 1), 0.0),
        (beats(7 * 64 - 1, 64), 0.0),
        (beats(7, 1), -96.0),
    ]);
    s.bind(send, Utility::GAIN, throw);
    s.bind(echo, Echo::TIME, Curve::constant(0.375));
    s.bind(echo, Echo::FEEDBACK, Curve::constant(0.65));
    s.bind(echo, Echo::LOW, Curve::constant(500.0));
    stereo(s, echo, mix);
}

/// The kick, the bass ducked by its onsets, and the pad pumped by a follower
/// on it through a modulation edge.
fn pumps(s: &mut SongBuilder, p: &Players, mix: NodeRef<Fx<Utility>>) {
    let duck = s.add_as(NodeId(50), Ducker::new());
    stereo(s, p.bass, duck);
    s.onsets(p.kick, duck, |_: &Hit| true);
    s.bind(duck, Ducker::DEPTH, Curve::constant(0.85));
    s.bind(duck, Ducker::RELEASE, Curve::constant(0.15));
    let follow = s.add_as(NodeId(51), Follower::new());
    let pump = s.add_as(NodeId(52), Compressor::keyed());
    stereo(s, p.kick, follow);
    stereo(s, p.pad, pump);
    // (The compressor's key is the kick, on its inputs past its own.)
    s.audio(follow, 0, pump, 2);
    s.audio(follow, 1, pump, 3);
    s.modulate(
        follow,
        Tap::Mod(Follower::SIGNAL),
        pump,
        Compressor::MAKEUP,
        Map::onto(0.0, -6.0),
    );
    s.bind(pump, Compressor::THRESHOLD, Curve::constant(-30.0));
    s.bind(pump, Compressor::RATIO, Curve::constant(8.0));
    stereo(s, duck, mix);
    stereo(s, pump, mix);
    stereo(s, p.kick, mix);
}

/// The kick and hats into a room whose decay a curve moves at block rate:
/// long in the first two bars, short in the third, long again.
fn room_decay(s: &mut SongBuilder, p: &Players, mix: NodeRef<Fx<Utility>>) {
    let send = s.add_as(NodeId(60), Utility::new());
    let room = s.add_as(NodeId(61), Room::new());
    stereo(s, p.kick, send);
    stereo(s, p.hats, send);
    stereo(s, send, room);
    s.bind(send, Utility::GAIN, Curve::constant(-6.0));
    let decay = Curve::new([
        (beats(8 * 4 - 1, 4), 3.0),
        (beats(8, 1), 0.3),
        (beats(12 * 4 - 1, 4), 0.3),
        (beats(12, 1), 3.0),
    ]);
    s.bind(room, Room::DECAY, decay);
    stereo(s, room, mix);
}

type Case = fn(&mut SongBuilder, &Players, NodeRef<Fx<Utility>>);

const CASES: [(&str, Case); 6] = [
    ("parallel-drive", parallel_drive),
    ("swept-filter", swept_filter),
    ("chopped-gate", chopped_gate),
    ("echo-throw", echo_throw),
    ("pumps", pumps),
    ("room-decay", room_decay),
];

/// Each case alone, by name, at `rate`.
pub fn cases(rate: u32) -> Vec<(&'static str, Result<Song, BuildError>)> {
    CASES
        .iter()
        .filter_map(|(name, case)| {
            let (mut s, p, mix) = start(rate)?;
            case(&mut s, &p, mix);
            Some((*name, s.build()))
        })
        .collect()
}

/// Every case at once, at `rate`.
pub fn song(rate: u32) -> Result<Song, BuildError> {
    let Some((mut s, p, mix)) = start(rate) else {
        return Err(BuildError::Capacity);
    };
    for (_, case) in CASES {
        case(&mut s, &p, mix);
    }
    s.bind(mix, Utility::GAIN, Curve::constant(-6.0));
    s.build()
}
