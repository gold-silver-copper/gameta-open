//! The deck: a node of the song engine that plays a reel, each play a note.
//!
//! **Reel:** given when the song is built (a [`Reel`], or a capture of a
//! song: [`crate::tape::capture`]), or recorded inside the song: two audio inputs
//! written into a reel of a fixed length (made when the node is made) by a
//! note of its own, the recording ([`crate::tape::Material::record`]), from the
//! note's start a frame a frame until its `Off`. In every frame the plays
//! read first and the recording writes after (read, then write).
//!
//! **A take is history, and tracked:** the frames a recording has written
//! since its deck was made or reset are its take, one run of frames; a
//! play reads the take and nothing else (a frame never written, or written
//! by a take before, is silence), however far a sinc's wing, a grain's
//! spray or a scrub reaches. A recording that starts where the last one
//! ended goes on with its take; one that starts anywhere else begins a new
//! take (the newest writer wins: a loop's second pass over a recording
//! longer than the loop writes over the first). A seek resets the deck: a
//! fresh deck has heard nothing, so plays after a seek past the recording
//! are silent (material that must survive a seek is captured instead).
//! Reset forgets the take without touching its frames.
//!
//! **Hit:** a [`Take`]: the recording, or a play ([`crate::tape::Cut`]) of a
//! stretch of the reel, placed by its note. Only the `Off` ends a play, a
//! later play of its choke group that has taken its gain, or a brake that
//! has stopped (the one motion proven never to sound again); its written
//! length is its gesture, the length its shapes run over. A play struck
//! late is that play at its age: its head, stroke, gate, edges, brake and
//! its group's handoff are closed forms of the ages of the plays sounding
//! (an aligned cloud's grain places excepted: see [`Deck`]).
//!
//! **Edges of a stretch:** a head inside its stretch sounds; outside it,
//! on either side, it falls silent over the release's length of reel (a
//! scratch out and back fades out and in again), however it got there.
//!
//! **Choke groups:** every play of a group shares one gain: the newest
//! takes it as its attack rises, each older one keeping what every newer
//! one leaves (`Π (1 − rise)`), so a group never sums past one, however
//! many plays land inside one attack. A play's own release and its group's
//! handoff are not stacked: it falls by whichever is faster.
//!
//! **Ports**, per play: `PITCH` (semitones, read at the strike: it sets the
//! speed the head travels at, which a late entry must know; written pitch
//! that moves is a [`crate::tape::take::Glide`]), `GRAIN_PITCH` (semitones a grain
//! play's grains are read at, read as each grain starts: live), `GAIN` (dB)
//! and `SCRUB` (seconds of reel added to where the head is), both every
//! frame through the release. The reader's cut-off follows the head's speed,
//! the scrub's included.
//!
//! **Class:** a voice: a source and a recorder whose plays are its notes.

use crate::tape::path::Path;
use crate::tape::reel::Reel;
use crate::tape::take::{ALIGN, Choke, Cut, Dir, Is, MOST_EDGE, Motion, Play, Reader, Speed, Take};
use dsp::read::{Sinc, cubic};
use crate::song::{
    Activity, Class, Db, Event, Node, Occurrence, Prepare, Q, Run, Seconds, Semitones, Shape, What,
};
use dsp::transport::{Drive, Flaws, Format, Head as Pickup, Motor, Transport};
use std::cell::Cell;
use std::sync::Arc;

/// A deck: the reel it plays. Made by [`crate::tape::Material`], the one way to
/// write its notes.
///
/// An aligned cloud ([`crate::tape::Cloud`]) decides where each grain starts by
/// searching near it for the place that best continues the grain before;
/// a play entered late decides again only the grains sounding where it
/// lands (at most [`crate::tape::take::MOST_ALIGNED`] + 1, each a search over
/// ±[`ALIGN`] of 128 points), the first of them where it would be
/// unaligned: so its grain places may differ from a play heard from its
/// start, within the grains sounding at the landing. A deck makes at most
/// eight searches a quantum, over all its plays (past them a grain starts where
/// it would unaligned): the bound on its work on the audio thread, whatever
/// lands at once.
#[derive(Debug, Clone, PartialEq)]
pub struct Deck {
    source: Source,
}

#[derive(Debug, Clone, PartialEq)]
enum Source {
    Given(Arc<Reel>),
    Records { frames: u32 },
}

/// The longest take a deck records (frames): over an hour at 48 kHz.
pub const MOST_TAKE: u32 = 1 << 28;

impl Deck {
    pub(crate) fn playing(reel: Arc<Reel>) -> Deck {
        Deck {
            source: Source::Given(reel),
        }
    }

    pub(crate) fn recording(frames: u32) -> Deck {
        Deck {
            source: Source::Records { frames },
        }
    }

    /// Frames its reel holds.
    pub fn frames(&self) -> u64 {
        match &self.source {
            Source::Given(r) => r.frames(),
            Source::Records { frames } => u64::from(*frames),
        }
    }

    pub(crate) fn records(&self) -> bool {
        matches!(self.source, Source::Records { .. })
    }
}

/// Frames a let-go play may sound after its `Off`, at the highest rate a
/// block is made at ([`dsp::rate`]): the longest release.
const TAIL: u32 = (MOST_EDGE * 768_000.0) as u32 + 1;
/// Plays a deck is made for, whatever its notes need (more at once steal
/// the oldest, counted): its take never depends on how many plays a plan
/// asks of it, so no plan makes it anew for its notes.
const VOICES: u32 = 128;

crate::song::kind!(Deck {
    hit: Take,
    ports: {
        PITCH: Semitones = Strike(-48.0, 48.0, 0.0) [Pitch],
        GRAIN_PITCH: Semitones = Release(-48.0, 48.0, 0.0) [Pitch],
        GAIN: Db = Release(-60.0, 12.0, 0.0) [Gain],
        SCRUB: Seconds = Release(-2.0, 2.0, 0.0),
    },
    shape: |d| Shape {
        audio_in: if d.records() { 2 } else { 0 },
        audio_out: 2,
        tail: TAIL,
        fixed_pool: VOICES,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |d, prep| DeckNode::new(d, prep),
    playable: |t| match t.0 {
        Is::Record => true,
        Is::Play(p) => p.legal(),
    },
    // (A recording only on a deck that records; a play only of its reel.)
    plays: |d, t| match t.0 {
        Is::Record => d.records(),
        Is::Play(p) => p.cut.span.to().0 <= d.frames(),
    },
});

/// The reel a node reads: shared, or its own (recorded into), with its take.
enum Tape {
    Given(Arc<Reel>),
    Own {
        ch: [Vec<f32>; 2],
        /// The take: frames `lo..hi` written since the last reset.
        lo: usize,
        hi: usize,
    },
}

impl Tape {
    /// What a play may read: the take's frames, and where they start.
    fn take(&self) -> ([&[f32]; 2], usize) {
        match self {
            Tape::Given(r) => (r.channels(), 0),
            Tape::Own { ch: [l, r], lo, hi } => {
                let (l, r) = (l.get(*lo..*hi), r.get(*lo..*hi));
                ([l.unwrap_or(&[]), r.unwrap_or(&[])], *lo)
            }
        }
    }
}

/// The recording under way: its occurrence and the frame it writes next.
#[derive(Clone, Copy)]
struct Rec {
    occ: Occurrence,
    at: u64,
}

/// What a let-go play does with a port: follow what is bound to it, or
/// hold the value it had at its `Off`.
#[derive(Clone, Copy)]
enum Kept {
    Bound,
    Held(f32),
}

/// A play held, or let go at an age, its ports as they go on.
#[derive(Clone, Copy)]
enum Life {
    Held,
    Released { at: u64, gain: Kept, scrub: Kept },
}

/// Points an aligned grain's search compares (whatever the rate: their
/// stride grows with it, so the work of a search is the same at any rate).
const WINDOW: i64 = 128;
/// The most grain searches a deck makes in one quantum, over all its plays:
/// past them, a grain starts where it would unaligned. The bound on the
/// work an aligned landing (or a crowd of grains starting at once) puts on
/// the audio thread.
const SEARCHES: u32 = 8;
/// The most sinc taps a deck reads in one quantum at 48 kHz (fewer at a
/// higher rate, as its quantum is shorter), over all its plays and grains:
/// past them its reads fall to the one cubic for the rest of the quantum.
/// With [`SEARCHES`], the bound on a deck's work per quantum, whatever a
/// cloud's density and speed.
const TAPS: u64 = 1 << 16;

/// The grains a cloud remembers: more than ever sound at once.
const GRAINS: usize = 64;

/// A cloud's grains as they were decided: where each starts in the reel and
/// the rate it reads at (grain `j` at `j % GRAINS`), for the stroke and the
/// grains `first..=last` decided.
#[derive(Clone, Copy)]
struct Grains {
    starts: [f64; GRAINS],
    rates: [f64; GRAINS],
    decided: Option<(u16, u64, u64)>,
}

struct Machine {
    transport: Transport,
    pickups: [Pickup; 2],
    scale: f64,
}

impl Machine {
    fn new(path: &Path, rate: f32, restart: bool) -> Self {
        let mut drive = Drive::CASSETTE;
        let brake = matches!(path.cut().speed, Speed::Brake(_));
        if let Speed::Brake(b) = path.cut().speed {
            // Viscous drag shapes the fall. Solve I dv/dt = -drag*v - brake
            // for rest with the last 5% of the gesture free for coupling decay.
            let seconds = 0.95 * path.gesture as f32 / rate;
            let shape = (b.power() - 1.0).max(0.01) * 2.0;
            drive.friction = 0.0;
            drive.drag = drive.inertia * shape / seconds;
            drive.brake = drive.turn * drive.drag / shape.exp_m1();
        }
        let mut transport = Transport::new(rate, drive, Flaws::CASSETTE, path.play.seed as u32);
        if !restart || brake {
            transport = transport.rolling();
        }
        transport.motor(if brake { Motor::Brake } else { Motor::Run });
        let pickup = Pickup::new(rate, Format::CASSETTE, path.play.seed as u32).quiet();
        Self {
            transport,
            pickups: [pickup.clone(), pickup],
            scale: path.rate(0),
        }
    }

    fn read(&mut self, heads: &Heads<'_>, path: &Path, g: u64, scrub: f64, moved: f64) -> [f32; 2] {
        // Feed the gap filter its lookahead from the immutable take. Prime it
        // on the first frame, then feed one sample per frame, including rests.
        let end = g.saturating_add(Pickup::LATENCY as u64);
        let mut out = [0.0; 2];
        for t in (if g == 0 { 0 } else { end })..=end {
            if t == path.stroke(t).1 {
                self.transport.seek(0.0);
            }
            let target = path.speed(t).abs() / self.scale;
            self.transport.pitch(target as f32);
            let r = self.transport.run();
            let pos = path.start() + path.sign() * self.scale * r.at + scrub;
            let speed = (path.sign() * self.scale * f64::from(r.speed) + moved).abs();
            let [l, r] = heads.read(path.cut().reader, pos, speed);
            let [left, right] = &mut self.pickups;
            out = [left.run(l, speed as f32), right.run(r, speed as f32)];
        }
        out
    }
}

/// One sounding play.
struct Head {
    machine: Option<Machine>,
    occ: Occurrence,
    /// Its order of striking on this node (later: newer, at one age).
    seq: u64,
    path: Path,
    velocity: f32,
    /// Frames since its note started, at the next frame rendered.
    age: u64,
    life: Life,
    grains: Grains,
    /// The scrub on the frame before (reel frames), for the reader's speed.
    scrub_was: Option<f64>,
}

/// A rise from 0 to 1 on a raised cosine.
fn rise(w: f64) -> f64 {
    let w = w.clamp(0.0, 1.0);
    0.5 - 0.5 * (std::f64::consts::PI * w).cos()
}

/// A small hash: a grain's own place in its spray, the same for the same
/// play, stroke and grain wherever the play is entered.
fn spray(seed: u64, k: u16, j: u64) -> f64 {
    let mut x = seed ^ (u64::from(k) << 48) ^ j.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^= x >> 33;
    (x >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
}

/// What reads the take: the play's reader, over the frames that are there.
struct Heads<'a> {
    sinc: &'a Sinc,
    ch: [&'a [f32]; 2],
    /// The reel frame the take's first frame is.
    lo: f64,
    /// Sinc taps left this quantum ([`TAPS`]): past them, the cubic reads.
    taps: &'a Cell<u64>,
}

impl Heads<'_> {
    fn read(&self, reader: Reader, pos: f64, speed: f64) -> [f32; 2] {
        let at = pos - self.lo;
        let wing = (dsp::read::WINGS as f64 * speed.abs().clamp(1.0, dsp::read::MOST_SPEED)).ceil();
        let cost = 4 * wing as u64;
        let sinc = reader == Reader::Sinc && self.taps.get() >= cost;
        if sinc {
            self.taps.set(self.taps.get() - cost);
        }
        match sinc {
            true => self.sinc.read_all(self.ch, at, speed),
            false => self.ch.map(|c| cubic(c, at)),
        }
    }

    /// The reel frames that are there to read: the take's first and one
    /// past its last.
    fn ends(&self) -> (f64, f64) {
        let len = self.ch.first().map_or(0, |c| c.len());
        (self.lo, self.lo + len as f64)
    }

    /// Both channels summed at whole reel frame `i` (silence off the take).
    fn mono(&self, i: i64) -> f32 {
        let at = usize::try_from(i - self.lo as i64).ok();
        (self.ch.iter())
            .map(|c| at.and_then(|i| c.get(i)).copied().unwrap_or(0.0))
            .sum()
    }

    /// Where near `at` (up to `reach` frames either way) the reel read
    /// `sign`-ward best continues what it holds read on from `want`: the
    /// offset whose normalised correlation over [`WINDOW`] points `stride`
    /// frames apart is highest, found every `coarse` frames, then to the
    /// frame. Its work is at most `(2 reach / coarse + 2 coarse) WINDOW`
    /// points.
    fn align(&self, at: f64, want: f64, sign: f64, reach: i64, stride: i64, coarse: i64) -> f64 {
        let (a, w) = (at.round() as i64, want.round() as i64);
        let s = sign as i64 * stride;
        let score = |d: i64| {
            let (mut xy, mut xx) = (0.0f32, 0.0f32);
            for u in 0..WINDOW {
                let x = self.mono(a + d + s * u);
                xy += x * self.mono(w + s * u);
                xx += x * x;
            }
            if xx > 0.0 { xy / xx.sqrt() } else { 0.0 }
        };
        let mut best = (0i64, score(0));
        let mut d = -reach;
        while d <= reach {
            let v = score(d);
            if v > best.1 {
                best = (d, v);
            }
            d += coarse;
        }
        let around = best.0;
        for d in around - coarse + 1..around + coarse {
            if d.abs() <= reach {
                let v = score(d);
                if v > best.1 {
                    best = (d, v);
                }
            }
        }
        at + best.0 as f64
    }
}

/// A handoff still under way after the play that began it is gone (braked
/// to a stop, let go, cut by a plan): its group, its age, its attack
/// (frames) and its order, kept until its attack is complete, so the plays
/// it was taking over from go on falling as it rose.
#[derive(Clone, Copy)]
struct Ghost {
    group: u8,
    age: u64,
    attack: f64,
    seq: u64,
}

/// What a newer play of a group (age, attack frames) leaves the older.
fn leaves(age: u64, attack: f64) -> f64 {
    if attack > 0.0 {
        1.0 - rise(age as f64 / attack)
    } else {
        0.0
    }
}

/// The weight each play keeps of its choke group's gain at this frame:
/// the product, over the newer plays of its group (and the handoffs whose
/// plays are gone), of what their attack leaves. Written into `out` (one a
/// head).
fn handoff(heads: &[Head], ghosts: &[Ghost], rate: f64, out: &mut Vec<f64>) {
    out.clear();
    for h in heads {
        let Choke::Group(g) = h.path.cut().choke else {
            out.push(1.0);
            continue;
        };
        let newer = |age: u64, seq: u64| age < h.age || (age == h.age && seq > h.seq);
        let mut w = 1.0;
        for o in heads {
            if newer(o.age, o.seq) && o.path.cut().choke == Choke::Group(g) {
                w *= leaves(o.age, f64::from(o.path.cut().edges.attack()) * rate);
            }
        }
        for o in ghosts {
            if newer(o.age, o.seq) && o.group == g {
                w *= leaves(o.age, o.attack);
            }
        }
        out.push(w);
    }
}

impl Head {
    fn cut(&self) -> &Cut {
        self.path.cut()
    }

    /// The grains of an aligned or sprayed cloud due by now: those sounding
    /// where the play landed, then each as it starts.
    fn decide(&mut self, heads: &Heads<'_>, rate: f64, port: f32, budget: &mut u32) {
        let Motion::Grains(c) = self.cut().motion else {
            return;
        };
        let g = self.age;
        let (k, tk) = self.path.stroke(g);
        let a = (g - tk) as f64;
        let hop = rate / f64::from(c.density());
        let size = f64::from(c.size()) * rate;
        let hi = (a / hop).floor().max(0.0) as u64;
        let lo = (((a - size) / hop).floor() + 1.0).max(0.0) as u64;
        let (first, from) = match self.grains.decided {
            Some((dk, first, last)) if dk == k => (first, last + 1),
            _ => (lo, lo),
        };
        if from > hi {
            return;
        }
        let reel = self.path.play.base * rate;
        let sign = self.path.sign();
        let read = self.path.grain_rate(k, port);
        let reach = (f64::from(ALIGN) * reel).round() as i64;
        // (Two frames apart and every fourth offset at 48 kHz; as far apart
        // in time at any rate.)
        let scale = (reel / 48_000.0).max(0.25);
        let (stride, coarse) = (
            (2.0 * scale).round().max(1.0) as i64,
            (4.0 * scale).round().max(1.0) as i64,
        );
        for j in from..=hi {
            let aj = j as f64 * hop;
            // (A struck cloud's first grain of a stroke is on the stroke: it
            // sounds from its first frame, and sprayed it began the tape
            // before the slice, with the drum's attack milliseconds into
            // the stroke, or after it, with none.)
            let sprayed = if c.opens() && j == 0 {
                0.0
            } else {
                spray(self.path.play.seed, k, j) * f64::from(c.spray()) * reel
            };
            let nominal = self.path.head(tk as f64 + aj) + sprayed;
            let slot = j as usize % GRAINS;
            let before = (j > first)
                .then(|| {
                    let b = (j - 1) as usize % GRAINS;
                    Some((*self.grains.starts.get(b)?, *self.grains.rates.get(b)?))
                })
                .flatten();
            let start = match before {
                Some((s, r)) if c.aligned() && *budget > 0 => {
                    *budget -= 1;
                    heads.align(nominal, s + sign * hop * r, sign, reach, stride, coarse)
                }
                _ => nominal,
            };
            if let (Some(s), Some(r)) = (
                self.grains.starts.get_mut(slot),
                self.grains.rates.get_mut(slot),
            ) {
                *s = start;
                *r = read;
            }
        }
        self.grains.decided = Some((k, first, hi));
    }

    /// The play's next frame, with `gain` (linear), `scrub` (reel frames)
    /// and `weight` (what its choke group leaves it) as they stand; and
    /// whether it is over.
    fn frame(
        &mut self,
        heads: &Heads<'_>,
        rate: f64,
        gain: f32,
        scrub: f64,
        weight: f64,
    ) -> ([f32; 2], bool) {
        let cut = *self.cut();
        let g = self.age;
        let x = self.path.x(g as f64);
        let (k, tk) = self.path.stroke(g);
        let edge = |s: f32| f64::from(s) * rate;
        let (attack, release) = (edge(cut.edges.attack()), edge(cut.edges.release()));
        // How far each fade has come: the stroke's attack, the next
        // stroke's arrival, the gate, the brake, and the `Off` or the
        // group's handoff, whichever is further down.
        let a = (g - tk) as f64;
        let mut w = if attack > 0.0 { rise(a / attack) } else { 1.0 };
        if let Some(next) = self.path.next(k) {
            let d = next.saturating_sub(g) as f64;
            w *= if release > 0.0 {
                rise(d / release)
            } else {
                1.0
            };
        }
        w *= cut.gate.at(g, self.path.gesture, 0.001 * rate);
        let mut over = weight == 0.0;
        if let Speed::Brake(_) = cut.speed {
            if self.machine.is_none() {
                w *= rise((1.0 - x) / 0.35);
            }
            over |= x >= 1.0;
        }
        let out = match self.life {
            Life::Held => 1.0,
            Life::Released { at, .. } => {
                let since = (g - at.min(g)) as f64;
                over |= since >= release;
                if release > 0.0 {
                    rise(1.0 - since / release)
                } else {
                    0.0
                }
            }
        };
        w *= out.min(weight);
        // The head against its stretch: inside it sounds; outside, on either
        // side, it falls over the release's length of reel.
        let head = self.path.head(g as f64) + scrub;
        let span = cut.span;
        let (from, to) = (span.from().0 as f64, span.to().0 as f64);
        let outside = (from - head).max(head - (to - 1.0)).max(0.0);
        let margin = f64::from(cut.edges.release()) * self.path.play.base * rate;
        w *= if outside == 0.0 {
            1.0
        } else if margin > 0.0 {
            rise(1.0 - outside / margin)
        } else {
            0.0
        };
        // And against the reel's own ends (its take's): past them is
        // silence, so the head falls inside them, over the same length, as
        // it nears one; but not at the end the play starts from (its attack
        // is its edge there).
        if margin > 0.0 {
            let (first, end) = heads.ends();
            let begun = self.path.start();
            if (begun - first).abs() >= margin {
                w *= rise((head - first) / margin);
            }
            if (end - 1.0 - begun).abs() >= margin {
                w *= rise((end - 1.0 - head) / margin);
            }
        }
        let moved = scrub - self.scrub_was.unwrap_or(scrub);
        self.scrub_was = Some(scrub);
        let gain = w * f64::from(gain) * f64::from(self.velocity);
        if gain == 0.0 && self.machine.is_none() {
            return ([0.0; 2], over);
        }
        let sound = match (cut.motion, &mut self.machine) {
            (Motion::Tape, Some(m)) => m.read(heads, &self.path, g, scrub, moved),
            (Motion::Tape, None) => {
                let speed = self.path.speed(g) + moved;
                heads.read(cut.reader, head, speed.abs())
            }
            (Motion::Grains(c), _) => {
                let size = f64::from(c.size()) * rate;
                let hop = rate / f64::from(c.density());
                let lo = (((a - size) / hop).floor() + 1.0).max(0.0) as u64;
                let hi = (a / hop).floor().max(0.0) as u64;
                let first = match self.grains.decided {
                    Some((dk, first, _)) if dk == k => first,
                    _ => hi + 1,
                };
                let mut sum = [0.0f32; 2];
                for j in lo.max(first)..=hi {
                    let t = a - j as f64 * hop;
                    if !(0.0..size).contains(&t) {
                        continue;
                    }
                    let slot = j as usize % GRAINS;
                    let (Some(&s), Some(&r)) =
                        (self.grains.starts.get(slot), self.grains.rates.get(slot))
                    else {
                        continue;
                    };
                    let hann = |u: f64| 0.5 - 0.5 * (std::f64::consts::TAU * u / size).cos();
                    // (A struck cloud's first grain of a stroke is open
                    // from its start: it takes what the grains after it
                    // have not yet, so the windows sum to what they do
                    // once the cloud is full.)
                    let win = if c.opens() && j == 0 && t < size - hop {
                        let later: f64 = (1..=hi)
                            .map(|i| t - i as f64 * hop)
                            .filter(|u| *u >= 0.0)
                            .map(hann)
                            .sum();
                        (0.5 * c.overlap() - later).max(hann(t))
                    } else {
                        hann(t)
                    };
                    let reads = s + self.path.sign() * t * r + scrub;
                    // (A struck cloud's grains are held to the stretch as
                    // the head is: a grain reads on from where it started
                    // for its whole length, and one started near the
                    // stretch's end read the next stroke on the reel. It
                    // falls over the release's length of reel before the
                    // end it leaves by, and is silent past it; before the
                    // end it comes in by, it rises as the head does.)
                    let held = if c.opens() {
                        let (leaves, enters) = match cut.dir {
                            Dir::Forward => (to - 1.0 - reads, reads - from),
                            Dir::Reverse => (reads - from, to - 1.0 - reads),
                        };
                        if margin > 0.0 {
                            rise(leaves / margin) * rise(1.0 + enters / margin)
                        } else {
                            f64::from(u8::from(leaves >= 0.0 && enters >= 0.0))
                        }
                    } else {
                        1.0
                    };
                    if held == 0.0 {
                        continue;
                    }
                    let win = (win * held) as f32;
                    let [l, rr] = heads.read(cut.reader, reads, r + moved.abs());
                    sum[0] += win * l;
                    sum[1] += win * rr;
                }
                sum.map(|v| v * c.norm() as f32)
            }
        };
        (sound.map(|s| s * gain as f32), over)
    }
}

pub(crate) struct DeckNode {
    physical: bool,
    restart: bool,
    tape: Tape,
    rate: f64,
    sinc: Sinc,
    heads: Vec<Head>,
    /// One weight a head, made each frame (pre-sized).
    weights: Vec<f64>,
    /// Strikes so far (each head's order).
    seq: u64,
    /// Grain searches and sinc taps left this quantum ([`SEARCHES`],
    /// [`TAPS`]), and the quantum they are of.
    budget: u32,
    taps: Cell<u64>,
    most_taps: u64,
    quantum: Option<u64>,
    /// Handoffs whose plays are gone, still under way (pre-sized).
    ghosts: Vec<Ghost>,
    rec: Option<Rec>,
    out: [[f32; Q]; 2],
}

impl DeckNode {
    fn new(d: &Deck, prep: Prepare) -> DeckNode {
        let tape = match &d.source {
            Source::Given(r) => Tape::Given(r.clone()),
            Source::Records { frames } => {
                let n = *frames as usize;
                Tape::Own {
                    ch: [vec![0.0; n], vec![0.0; n]],
                    lo: 0,
                    hi: 0,
                }
            }
        };
        let room = prep.pool.max(1);
        DeckNode {
            physical: matches!(std::env::var("TAPE").as_deref(), Ok("deck" | "both")),
            restart: false,
            tape,
            rate: f64::from(prep.rate.max(1)),
            sinc: Sinc::new(),
            heads: Vec::with_capacity(room),
            weights: Vec::with_capacity(room),
            seq: 0,
            budget: SEARCHES,
            taps: Cell::new(TAPS),
            most_taps: (TAPS as f64 * 48_000.0 / f64::from(prep.rate.max(1))) as u64,
            quantum: None,
            ghosts: Vec::with_capacity(room),
            rec: None,
            out: [[0.0; Q]; 2],
        }
    }

    /// Strikes a play: whether a full pool lost its oldest for it (a steal).
    #[allow(clippy::too_many_arguments)]
    fn strike(
        &mut self,
        cx: &Run<'_>,
        occ: Occurrence,
        at: usize,
        p: Play,
        v: f32,
        e: u64,
        span: u64,
    ) -> bool {
        let play = p;
        let cut = play.cut;
        let v = if cut.mute { 0.0 } else { v };
        // (A play of unknown length, injected: its stretch at its speed.)
        let gesture = if span > 0 {
            span
        } else {
            let speed = (play.base * play.fit).max(1e-9);
            (cut.span.frames() as f64 / speed).ceil() as u64
        };
        let port = cx.note_value(occ, Deck::PITCH).at(at);
        self.seq += 1;
        let path = Path::new(play, gesture, port);
        let machine = (self.physical && cut.motion == Motion::Tape && e == 0)
            .then(|| Machine::new(&path, self.rate as f32, self.restart));
        self.restart = matches!(cut.speed, Speed::Brake(_));
        let head = Head {
            machine,
            occ,
            seq: self.seq,
            path,
            velocity: v,
            age: e,
            life: Life::Held,
            grains: Grains {
                starts: [0.0; GRAINS],
                rates: [0.0; GRAINS],
                decided: None,
            },
            scrub_was: None,
        };
        let full = self.heads.len() >= self.heads.capacity();
        if full {
            let oldest =
                (0..self.heads.len()).max_by_key(|&i| self.heads.get(i).map_or(0, |h| h.age));
            if let Some(i) = oldest {
                self.heads.swap_remove(i);
            }
        }
        if self.heads.len() < self.heads.capacity() {
            self.heads.push(head);
        }
        full
    }

    /// An event on frame `at`: a take struck (whether a full pool lost a
    /// play for it), or a take let go.
    fn event(&mut self, cx: &Run<'_>, e: &Event, at: usize) -> bool {
        let What::On {
            span,
            elapsed,
            hit,
            velocity,
        } = e.what
        else {
            if e.what == What::Off {
                self.let_go(cx, e.occ, at);
            }
            return false;
        };
        match cx.hit::<Take>(hit).map(|t| t.0) {
            Some(Is::Play(p)) => self.strike(cx, e.occ, at, p, velocity, elapsed, span),
            Some(Is::Record) => {
                if let Tape::Own { lo, hi, .. } = &mut self.tape {
                    // (Where the take ends, it goes on; anywhere else a new
                    // take begins there.)
                    let start = usize::try_from(elapsed).unwrap_or(usize::MAX);
                    if start != *hi {
                        (*lo, *hi) = (start, start);
                    }
                    self.rec = Some(Rec {
                        occ: e.occ,
                        at: elapsed,
                    });
                }
                false
            }
            None => false,
        }
    }

    /// The take `occ` let go on frame `at`: the recording stops, a play
    /// releases (keeping the values of its own it held there).
    fn let_go(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        if self.rec.is_some_and(|r| r.occ == occ) {
            self.rec = None;
        }
        for h in self.heads.iter_mut() {
            if h.occ != occ || !matches!(h.life, Life::Held) {
                continue;
            }
            let keep = |own: bool, v: f32| if own { Kept::Held(v) } else { Kept::Bound };
            let gain = keep(
                cx.note_overrides(occ, Deck::GAIN),
                cx.note_value(occ, Deck::GAIN).at(at),
            );
            let scrub = keep(
                cx.note_overrides(occ, Deck::SCRUB),
                cx.note_value(occ, Deck::SCRUB).at(at),
            );
            h.life = Life::Released {
                at: h.age,
                gain,
                scrub,
            };
        }
    }

    /// Frames `a..b` of the slice: every play read, then the recording written.
    fn frames(&mut self, cx: &Run<'_>, a: usize, b: usize) {
        let DeckNode {
            tape,
            rate,
            sinc,
            heads,
            weights,
            rec,
            out,
            budget,
            taps,
            ghosts,
            ..
        } = self;
        let rate = *rate;
        for i in a..b {
            let mut sum = [0.0f32; 2];
            handoff(heads, ghosts, rate, weights);
            {
                let (ch, lo) = tape.take();
                let reading = Heads {
                    sinc,
                    ch,
                    lo: lo as f64,
                    taps,
                };
                let mut n = 0;
                heads.retain_mut(|h| {
                    let weight = weights.get(n).copied().unwrap_or(1.0);
                    n += 1;
                    let value = |port: Kept, own: f32, bound: f32| match (h.life, port) {
                        (Life::Held, _) => own,
                        (_, Kept::Bound) => bound,
                        (_, Kept::Held(v)) => v,
                    };
                    let (gain, scrub) = match h.life {
                        Life::Held => (Kept::Bound, Kept::Bound),
                        Life::Released { gain, scrub, .. } => (gain, scrub),
                    };
                    let db = value(
                        gain,
                        cx.note_value(h.occ, Deck::GAIN).at(i),
                        cx.value(Deck::GAIN).at(i),
                    );
                    let scrub = value(
                        scrub,
                        cx.note_value(h.occ, Deck::SCRUB).at(i),
                        cx.value(Deck::SCRUB).at(i),
                    );
                    let grain = cx.note_value(h.occ, Deck::GRAIN_PITCH).at(i);
                    let scrub = f64::from(scrub) * h.path.play.base * rate;
                    h.decide(&reading, rate, grain, budget);
                    let gain = 10f32.powf(db / 20.0);
                    let ([l, r], over) = h.frame(&reading, rate, gain, scrub, weight);
                    sum[0] += l;
                    sum[1] += r;
                    h.age += 1;
                    // (Gone mid-handoff: the handoff goes on without it.)
                    let attack = f64::from(h.cut().edges.attack()) * rate;
                    if let (true, Choke::Group(group)) = (over, h.cut().choke)
                        && (h.age as f64) < attack
                        && ghosts.len() < ghosts.capacity()
                    {
                        ghosts.push(Ghost {
                            group,
                            age: h.age,
                            attack,
                            seq: h.seq,
                        });
                    }
                    !over
                });
            }
            // (Kept until its attack is complete and every older play of
            // its group is gone: they fall to nothing as it completes.)
            ghosts.retain_mut(|g| {
                g.age += 1;
                let older = heads.iter().any(|h| {
                    h.cut().choke == Choke::Group(g.group)
                        && (h.age > g.age || (h.age == g.age && h.seq < g.seq))
                });
                (g.age as f64) < g.attack || older
            });
            for (o, s) in out.iter_mut().zip(sum) {
                if let Some(y) = o.get_mut(i) {
                    *y = s;
                }
            }
            // Then the recording writes this frame of its input, and its
            // take grows by it.
            if let (Some(r), Tape::Own { ch, hi, .. }) = (rec.as_mut(), &mut *tape) {
                let at = usize::try_from(r.at).unwrap_or(usize::MAX);
                let mut wrote = false;
                for (c, buf) in ch.iter_mut().enumerate() {
                    let x = cx.input(c).get(i).copied().unwrap_or(0.0);
                    if let Some(slot) = buf.get_mut(at) {
                        *slot = x;
                        wrote = true;
                    }
                }
                if wrote && at == *hi {
                    *hi += 1;
                }
                r.at += 1;
            }
        }
    }
}

impl Node for DeckNode {
    fn reset(&mut self) {
        self.heads.clear();
        self.ghosts.clear();
        self.rec = None;
        self.seq = 0;
        self.restart = false;
        // (The take forgotten, its frames left as they are: nothing reads
        // outside a take.)
        if let Tape::Own { lo, hi, .. } = &mut self.tape {
            (*lo, *hi) = (0, 0);
        }
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let quantum = cx.now().0 / Q as u64;
        if self.quantum != Some(quantum) {
            (self.budget, self.quantum) = (SEARCHES, Some(quantum));
            self.taps.set(self.most_taps);
        }
        let mut stolen = 0u32;
        let events = cx.events();
        let mut a = 0usize;
        let mut next = events.iter().peekable();
        while a < n || next.peek().is_some() {
            // The frames up to the next event, then the event.
            let until = next.peek().map_or(n, |e| (e.at as usize).min(n));
            if until > a {
                self.frames(cx, a, until);
                a = until;
            }
            let Some(e) = next.next() else {
                break;
            };
            let at = (e.at as usize).min(n.saturating_sub(1));
            stolen += u32::from(self.event(cx, e, at));
        }
        for _ in 0..stolen {
            cx.steal();
        }
        for (o, buf) in self.out.iter().enumerate() {
            let out = cx.output(o);
            for (y, x) in out.iter_mut().zip(buf.iter().take(n)) {
                *y = *x;
            }
        }
        if self.heads.is_empty() && self.rec.is_none() && self.ghosts.is_empty() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
