//! The etudes: each a tempo, a length in bars, the bars a contact sheet
//! plays of it, the function that makes its song of the new engine, and the
//! measure its dry and wet must differ by ([`Etude`]).
//!
//! Two of them play one score ([`THALL`]): a score of bars on a sixteenth
//! grid, written by hand, and what each puts the band through ([`band`]):
//! every part an instrument node, a strip each, the master after them all.
//! The others are written as a producer writes ([`crate::dubstep`]).
//!
//! The thall band: an eight-string guitar twice (one each side), a wobble bass, a
//! kit and a dark pad, thall at 130 bpm in half time: palm-muted chugs on
//! the low F# with rests between, an open accent chord a minor ninth wide, a
//! kick on every chug and accent, the snare on three, ghost notes before it,
//! a china on the quarters; the bass under the riff, then wubbing.

use dsp::Touch;
use dsp::wobble::Mouth;
use fx::desk::{Bus, Desk, DriveBus, Space, Strip, Track};
use fx::{Gate, Utility};
use instruments::node::guitar::{self, Guitar, Pick};
use instruments::node::kit::{self, Drum, Kit, Stroke};
use instruments::node::pad::{self, Pad, Swell};
use instruments::node::wobble::{self, Wobble, Wub};
use instruments::storm::Group;
use song::{Beat, Curve, Edge, NodeRef, Note, Pair, Song, SongBuilder, SongFrame, Tempo, TempoMap};

/// The rate every etude is made at: the WAV writer's.
pub const RATE: u32 = dsp::SR as u32;
/// Sixteenths a bar.
pub const GRID: usize = 16;

/// One bar on a sixteenth grid.
pub type Bar = &'static str;

/// Sixteenth `n` (from the song's start, or as a length) as beats. (An
/// index of a lane held in memory fits `i64`.)
pub const fn sixteenths(n: usize) -> Beat {
    Beat::parts::<4>(n as i64)
}

/// A 512th of a beat: the edge a step ramps over ([`Curve::steps`]).
pub const TICK: Beat = Beat::parts::<512>(1);

/// One mark a lane may hold: its sign, what it means, and whether `=` after
/// it holds it on (a mark that is not held is played short, and a hold
/// after it is refused).
#[derive(Clone, Copy, Debug)]
pub struct Mark<M> {
    pub sign: char,
    pub is: M,
    pub held: bool,
}

impl<M> Mark<M> {
    pub const fn short(sign: char, is: M) -> Mark<M> {
        Mark {
            sign,
            is,
            held: false,
        }
    }

    pub const fn held(sign: char, is: M) -> Mark<M> {
        Mark {
            sign,
            is,
            held: true,
        }
    }
}

/// A lane of a score: bars of [`GRID`] cells, each one of its marks, `=`
/// (the mark before it held on) or `-` (a rest).
#[derive(Clone, Copy, Debug)]
pub struct Lane<M: 'static> {
    pub name: &'static str,
    pub marks: &'static [Mark<M>],
    pub bars: &'static [Bar],
}

/// One mark of a lane where it is: from sixteenth `at`, lasting `len`
/// sixteenths (itself and the holds after it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit<M> {
    pub at: usize,
    pub is: M,
    pub len: usize,
}

/// What follows in a lane: a hold extends a held mark, and nothing else.
#[derive(Clone, Copy)]
enum After {
    Rest,
    Short(char),
    Held,
}

impl<M: Copy> Lane<M> {
    /// Its marks, in order, each where it is and how long it lasts: the
    /// lane read once. Refused, in words, unless its alphabet is whole (no
    /// mark signed `-` or `=`, no sign twice) and it is `bars` whole bars of
    /// its own marks, holding only what it holds: a short bar would shift
    /// every bar after it, a mark it does not know would be a silent rest,
    /// a hold its mark ignores a note silently short.
    pub fn hits(&self, bars: usize) -> Result<Vec<Hit<M>>, Refused> {
        let name = self.name;
        // (Its alphabet first: a mark signed as a rest or a hold, or two
        // marks of one sign, would be a silent rest.)
        for (i, m) in self.marks.iter().enumerate() {
            if m.sign == '-' || m.sign == '=' {
                return Err(format!(
                    "{name}: '{}' is a rest or a hold, not a mark",
                    m.sign
                ));
            }
            if self.marks.iter().take(i).any(|o| o.sign == m.sign) {
                return Err(format!("{name}: '{}' signs two marks", m.sign));
            }
        }
        if self.bars.len() != bars {
            return Err(format!("{name}: {} bars, not {bars}", self.bars.len()));
        }
        let mut out: Vec<Hit<M>> = Vec::new();
        let mut after = After::Rest;
        for (b, bar) in self.bars.iter().enumerate() {
            let cells = bar.chars().count();
            if cells != GRID {
                return Err(format!("{name} bar {}: {cells} cells, not {GRID}", b + 1));
            }
            for (k, c) in bar.chars().enumerate() {
                match (c, after) {
                    ('-', _) => after = After::Rest,
                    ('=', After::Held) => {
                        if let Some(h) = out.last_mut() {
                            h.len += 1;
                        }
                    }
                    ('=', After::Short(m)) => {
                        return Err(format!("{name}: '{m}' held, which it plays short"));
                    }
                    ('=', After::Rest) => {
                        return Err(format!("{name}: a hold with nothing before it"));
                    }
                    (c, _) => {
                        let Some(m) = self.marks.iter().find(|m| m.sign == c) else {
                            return Err(format!("{name} bar {}: '{c}' is no mark of it", b + 1));
                        };
                        out.push(Hit {
                            at: b * GRID + k,
                            is: m.is,
                            len: 1,
                        });
                        after = if m.held { After::Held } else { After::Short(c) };
                    }
                }
            }
        }
        Ok(out)
    }
}

/// A drum and how hard it is struck: what a kit lane's mark means.
pub type Struck = (Drum, f32);

/// What the thall guitars play: a palm-muted chug (a sixteenth, stopped
/// short), the open accent chord (held), a pinched harmonic two octaves up
/// (held).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Riff {
    Chug,
    Accent,
    Harmonic,
}

/// What the thall bass plays: a note whose mouth is open, or one that wubs
/// twice over its length (each held).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Low {
    Open,
    Wubs,
}

pub const RIFF: &[Mark<Riff>] = &[
    Mark::short('x', Riff::Chug),
    Mark::held('O', Riff::Accent),
    Mark::held('h', Riff::Harmonic),
];
pub const LOW: &[Mark<Low>] = &[Mark::held('o', Low::Open), Mark::held('w', Low::Wubs)];
/// The snare: `s` a stroke, `g` a ghost.
pub const SNARE: &[Mark<Struck>] = &[
    Mark::short('s', (Drum::Snare, 1.0)),
    Mark::short('g', (Drum::Ghost, 0.55)),
];
/// The cymbals and toms: `c` china, `C` crash, `r` ride, `h` closed hat,
/// `1` `2` `3` the toms high to low.
pub const METAL: &[Mark<Struck>] = &[
    Mark::short('c', (Drum::China, 0.8)),
    Mark::short('C', (Drum::Crash, 0.95)),
    Mark::short('r', (Drum::Ride, 0.7)),
    Mark::short('h', (Drum::Hat, 0.6)),
    Mark::short('1', (Drum::HighTom, 0.85)),
    Mark::short('2', (Drum::MidTom, 0.9)),
    Mark::short('3', (Drum::FloorTom, 0.95)),
];

/// What a band plays, a bar a string in each lane (every lane as long).
pub struct Score {
    /// Tempo in thousandths of a beat a minute.
    pub mbpm: u32,
    pub riff: Lane<Riff>,
    pub bass: Lane<Low>,
    pub snare: Lane<Struck>,
    pub metal: Lane<Struck>,
    /// The pad: chords (MIDI pitches) from a bar, for so many bars.
    pub pad: &'static [(usize, &'static [f32], usize)],
    /// The low string, and the accent chord over it (MIDI).
    pub root: f32,
    pub chord: &'static [f32],
}

/// A score read once: every lane's hits.
struct Read {
    riff: Vec<Hit<Riff>>,
    bass: Vec<Hit<Low>>,
    snare: Vec<Hit<Struck>>,
    metal: Vec<Hit<Struck>>,
}

impl Score {
    /// Its bars (the riff's).
    pub const fn bars(&self) -> usize {
        self.riff.bars.len()
    }

    /// Every lane read ([`Lane::hits`]) as the riff's bars, every pad chord
    /// inside them, a tempo: refused otherwise.
    fn read(&self) -> Result<Read, Refused> {
        if self.mbpm == 0 {
            return Err("a score with no tempo".into());
        }
        let bars = self.bars();
        for (bar, _, len) in self.pad {
            if bar + len > bars {
                return Err(format!(
                    "a pad chord from bar {} for {len} past the score's {bars}",
                    bar + 1
                ));
            }
        }
        Ok(Read {
            riff: self.riff.hits(bars)?,
            bass: self.bass.hits(bars)?,
            snare: self.snare.hits(bars)?,
            metal: self.metal.hits(bars)?,
        })
    }
}

/// What an etude puts the band through, besides its strips and master.
#[derive(Clone, Copy, Debug)]
pub struct Effects {
    /// Sends into the room (dB) of the guitars and the pad.
    pub room: f32,
    /// A drive on the guitars' bus beside its dry twin (its `DRIVE`, 0..1).
    pub drive: Option<f32>,
    /// Bars in which a gate chops the guitars' sixteenths, shut on every
    /// second half.
    pub chops: &'static [usize],
    /// Bars whose last beat throws the guitars into the echo.
    pub throws: &'static [usize],
    /// Bars from which, and to which, the pad's room send swells to full.
    pub swell: Option<(usize, usize)>,
}

/// One etude: its name, what it shows, its length in bars (4/4), the bar a
/// contact sheet starts on (from 0) and how many it plays, what makes its
/// song, and the measure its dry and wet must differ by (none: an etude
/// that shows the band as it is). Its clock is its song's: every bar is
/// cut where the song it makes puts it ([`song::Song::map`]).
#[derive(Clone, Copy)]
pub struct Etude {
    pub name: &'static str,
    pub says: &'static str,
    pub length: usize,
    pub from: usize,
    pub bars: usize,
    pub make: fn() -> Result<Song, Refused>,
    pub measure: Option<Measure>,
}

impl Etude {
    /// The bars its clip holds, `first..end`: at least one, inside its
    /// length; refused otherwise.
    pub fn window(&self) -> Result<(usize, usize), Refused> {
        let end = self.from.checked_add(self.bars);
        match end {
            Some(end) if self.bars > 0 && end <= self.length => Ok((self.from, end)),
            _ => Err(format!(
                "{}: a clip of {} bars from bar {} of {}",
                self.name,
                self.bars,
                self.from.saturating_add(1),
                self.length
            )),
        }
    }
}

/// What must differ between an etude's dry and wet clips: a measure of a
/// clip (interleaved stereo at [`RATE`], matched in loudness; none where it
/// is not defined, which fails), and how many times the dry clip's the wet
/// clip's must be at least.
#[derive(Clone, Copy)]
pub struct Measure {
    pub name: &'static str,
    pub of: fn(&[f32]) -> Option<f32>,
    pub by: f32,
}

/// The frame bar `bar` of `song` starts on, by its own tempo map.
pub fn bar_frame(song: &Song, bar: usize) -> Result<usize, Refused> {
    let n = bar.checked_mul(GRID).ok_or("a bar past any song")?;
    let f = song
        .map()
        .frame(sixteenths(n))
        .map_err(|e| format!("{e:?}"))?;
    usize::try_from(f.0).map_err(|_| "a frame past this machine's memory".into())
}

const A: Bar = "x-xx-x--O===x-x-";
const B: Bar = "xx-x--x-O=====x-";
const C: Bar = "x-xx-x--O===x-xx";
const D: Bar = "x--x--xxO=O=O===";
const END: Bar = "x-x-x-x-O=======";

/// Thall in half time: two bars in (a chord let ring, a pickup of chugs and
/// a tom fill), then eight of the riff, the bass wubbing in the second four.
pub const THALL: Score = Score {
    mbpm: 130_000,
    riff: Lane {
        name: "riff",
        marks: RIFF,
        bars: &[
            "O===============",
            "h-------h---x-xx",
            A,
            B,
            C,
            D,
            A,
            B,
            C,
            END,
        ],
    },
    bass: Lane {
        name: "bass",
        marks: LOW,
        bars: &[
            "o===============",
            "------------o=o=",
            "o==o=o--o===o=o-",
            "oo-o--o-o=====o-",
            "o==o=o--o===o=oo",
            "o--o--ooo=o=o===",
            "w=======w=======",
            "w=======w=======",
            "w=======w===w===",
            "w===w===w=======",
        ],
    },
    snare: Lane {
        name: "snare",
        marks: SNARE,
        bars: &[
            "----------------",
            "--------s-----gg",
            "------g-s-----g-",
            "---g----s-----g-",
            "------g-s---g---",
            "-g------s-g-g-gg",
            "------g-s-----g-",
            "---g----s-----g-",
            "------g-s---g---",
            "--------s-------",
        ],
    },
    metal: Lane {
        name: "metal",
        marks: METAL,
        bars: &[
            "C---------------",
            "h-h-h-h-h-h-3322",
            "C---c---c---c---",
            "c---c---c---c---",
            "c---c---c---c---",
            "c---c---c---c-1-",
            "C---r-r-r-r-r-r-",
            "r-r-r-r-r-r-r-r-",
            "r-r-r-r-r-r-r-r-",
            "c---c---C-------",
        ],
    },
    pad: &[(0, &[54.0, 61.0, 66.0], 2), (2, &[54.0, 61.0, 67.0], 8)],
    root: 30.0,
    chord: &[30.0, 37.0, 43.0],
};

/// The thall band as written: strips, a little room, the master.
pub const PLAIN: Effects = Effects {
    room: -5.0,
    drive: None,
    chops: &[],
    throws: &[],
    swell: None,
};

/// The thall band through a parallel drive, chops, throws and a swell.
pub const THROUGH: Effects = Effects {
    room: -5.0,
    drive: Some(1.0),
    chops: &[8, 9],
    throws: &[5, 9],
    swell: Some((6, 9)),
};

/// Every etude.
pub const ETUDES: &[Etude] = &[
    Etude {
        name: "it-plays",
        says: "the band as written: strips, a little room, the master",
        length: THALL.bars(),
        from: 2,
        bars: 8,
        make: || band(&THALL, PLAIN, "it-plays"),
        measure: None,
    },
    Etude {
        name: "through-effects",
        says: "the same band: a parallel drive on the guitars, the guitars \
               chopped, echo throws, a room swell",
        length: THALL.bars(),
        from: 2,
        bars: 8,
        make: || band(&THALL, THROUGH, "through-effects"),
        measure: None,
    },
    crate::dubstep::ETUDE,
    crate::thall::ETUDE,
    crate::black_metal::ETUDE,
    crate::metal::ETUDE,
    crate::trap::ETUDE,
    crate::blackout::ETUDE,
    crate::drop::ETUDE,
    crate::breakcore::ETUDE,
    crate::breakcore_two::ETUDE,
    crate::kick_riser::ETUDE,
    crate::dark_band::ETUDE,
    crate::witch_band::ETUDE,
    crate::metal_break::ETUDE,
    crate::metal_hits::ETUDE,
    crate::melodic_band::ETUDE,
    crate::gaze_band::ETUDE,
    crate::industrial_band::ETUDE,
    crate::war_band::ETUDE,
    crate::barrage::ETUDE,
    crate::treatments::ETUDE,
];

/// The etude named `name`.
pub fn named(name: &str) -> Option<&'static Etude> {
    ETUDES.iter().find(|e| e.name == name)
}

/// Why an etude could not be made: its score, or the song it makes.
pub type Refused = String;

/// A song's tempo map: `mbpm` held from beat 0.
pub fn map(mbpm: u32) -> Result<TempoMap, Refused> {
    let tempo = Tempo::hold(mbpm).map_err(|e| format!("{e:?}"))?;
    TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)])
        .map_err(|e| format!("{e:?}"))
}

/// The etude as a song: what its `make` makes, its window checked
/// ([`Etude::window`]).
pub fn song(etude: &Etude) -> Result<Song, Refused> {
    etude.window()?;
    let song = (etude.make)()?;
    // (The lab cuts, matches, measures and writes at its own rate: a song at
    // another would play slow or fast and be measured on the wrong axes.)
    if song.rate() != RATE {
        return Err(format!(
            "{}: a song at {} Hz, not the lab's {RATE}",
            etude.name,
            song.rate()
        ));
    }
    Ok(song)
}

/// The thall band playing `score` through its strips and master, and
/// `fx`. The score is read first ([`Score::read`]).
pub fn band(score: &Score, fx: Effects, name: &str) -> Result<Song, Refused> {
    let read = score.read()?;
    let mut s = SongBuilder::new(map(score.mbpm)?);
    // (The echo a dotted eighth, the room a hall.)
    let space = Space {
        echo: 0.75 * 60_000.0 / score.mbpm as f32,
        feedback: 0.45,
        decay: 2.8,
        ..Space::default()
    };
    let desk = Desk::new(&mut s, space);
    let k = s.add(Kit::new(kit::STAGE));
    let bass = s.add(Wobble::new(wobble::GROWL));
    let left = guitar::rigged(&mut s, Guitar::with(guitar::THALL.patch).seed(11));
    let right = guitar::rigged(&mut s, Guitar::with(guitar::THALL.patch).seed(29));
    let (p, chorus) = pad::ensembled(&mut s, Pad::with(pad::DARK.pad));
    let room = Some(fx.room);

    // The kit: a strip a group, the kick low-mono, the cymbals into the room.
    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track::LOW,
        Group::Snare => Track {
            room,
            ..Track::PLAIN
        },
        Group::Cymbals => Track {
            level: -4.0,
            room,
            ..Track::PLAIN
        },
        Group::Hats | Group::Toms | Group::Hands => Track {
            level: -3.0,
            ..Track::PLAIN
        },
    });
    // The bass, ducked by the kick on its frame.
    let low = Track {
        level: -2.0,
        ..Track::LOW
    };
    desk.pumped(&mut s, bass.pair(), low, kit::kick_pump(k));
    // The guitars: each panned on a utility, onto one bus (through a drive
    // beside its dry twin where the etude drives them), one strip.
    let bus = guitar_bus(&mut s, &desk, [left.1, right.1], fx.drive);
    let guitars = chops(&mut s, bus, fx.chops);
    let mut strip = desk.track(
        &mut s,
        guitars,
        Track {
            level: -3.0,
            room,
            ..Track::PLAIN
        },
    );
    throws(&mut s, &desk, &mut strip, fx.throws)?;
    // The pad, swelling into the room where the etude says.
    let mut pads = desk.track(
        &mut s,
        chorus,
        Track {
            level: -10.0,
            room,
            ..Track::PLAIN
        },
    );
    if let Some((from, to)) = fx.swell {
        let rise = Curve::new([
            (sixteenths(from * GRID), -30.0),
            (sixteenths(to * GRID), 6.0),
        ]);
        desk.ride_send(&mut s, &mut pads, Bus::Room, rise)
            .map_err(|e| e.to_string())?;
    }

    write_kit(&mut s, k, &read);
    write_bass(&mut s, bass, score, &read.bass);
    for (g, _) in [left, right] {
        write_riff(&mut s, g, score, &read.riff);
    }
    for (bar, chord, bars) in score.pad {
        for pitch in *chord {
            let at = sixteenths(bar * GRID);
            let n = Note::new(at, sixteenths(bars * GRID), Swell { pitch: *pitch });
            s.note(p, n.velocity(0.7));
        }
    }
    s.build().map_err(|e| format!("{name}: {e:?}"))
}

/// Just the guitars of `score` through [`guitar_bus`] (straight to the
/// outputs, with no other parts and no master), to test the drive bus's own
/// dry level apart from phase summation with the rest of the band.
#[cfg(test)]
pub(crate) fn guitars_bus(score: &Score, drive: Option<f32>) -> Result<Song, Refused> {
    let read = score.read()?;
    let mut s = SongBuilder::new(map(score.mbpm)?);
    let desk = Desk::new(&mut s, Space::default());
    let left = guitar::rigged(&mut s, Guitar::with(guitar::THALL.patch).seed(11));
    let right = guitar::rigged(&mut s, Guitar::with(guitar::THALL.patch).seed(29));
    let bus = guitar_bus(&mut s, &desk, [left.1, right.1], drive);
    s.output_pair(bus, [0, 1]);
    for (g, _) in [left, right] {
        write_riff(&mut s, g, score, &read.riff);
    }
    s.build().map_err(|e| format!("guitars_bus: {e:?}"))
}

/// What the guitars come out of: their rigs (or the guitar where a preset
/// has none), panned apart, summed on a utility; through the desk's drive
/// bus where `drive` says.
fn guitar_bus(s: &mut SongBuilder, desk: &Desk, guitars: [Pair; 2], drive: Option<f32>) -> Pair {
    let bus = s.add(Utility::new());
    for (i, sound) in guitars.into_iter().enumerate() {
        let pan = s.add(Utility::new());
        let side = if i == 0 { -0.7 } else { 0.7 };
        s.bind(pan, Utility::BALANCE, Curve::constant(side));
        let panned = s.chain(sound, pan);
        s.wire(panned, bus.pair());
    }
    match drive {
        Some(drive) => desk.drive_bus(
            s,
            bus.pair(),
            DriveBus {
                drive,
                crossover: 180.0,
            },
        ),
        None => bus.pair(),
    }
}

/// The guitars' echo send opened over the last beat of each bar of `bars`,
/// then shut: a throw (none: no echo send).
fn throws(
    s: &mut SongBuilder,
    desk: &Desk,
    strip: &mut Strip,
    bars: &[usize],
) -> Result<(), Refused> {
    if bars.is_empty() {
        return Ok(());
    }
    let mut steps = vec![(Beat::ZERO, -60.0)];
    for bar in bars {
        let last = bar * GRID + 12;
        steps.extend([(sixteenths(last), 0.0), (sixteenths(last + 4), -60.0)]);
    }
    desk.ride_send(s, strip, Bus::Echo, Curve::steps(Edge::After(TICK), steps))
        .map_err(|e| e.to_string())
}

/// `from` through a gate shut on the second half of every sixteenth of
/// `bars`, and open again after the last (none: as it is), onto a utility.
fn chops(s: &mut SongBuilder, from: Pair, bars: &[usize]) -> Pair {
    let out = s.add(Utility::new());
    if bars.is_empty() {
        return s.chain(from, out);
    }
    let gate = s.add(Gate::new());
    // (Open: a threshold under everything; shut: over full scale.)
    let (open, shut) = (-96.0, 6.0);
    let mut steps = vec![(Beat::ZERO, open)];
    let mut end = 0;
    for bar in bars {
        for n in 0..GRID {
            let on = bar * GRID + n;
            let half = Beat::parts::<8>(2 * on as i64 + 1);
            steps.extend([(sixteenths(on), open), (half, shut)]);
            end = end.max(on + 1);
        }
    }
    // (Open again after the last chop: what follows rings out.)
    steps.push((sixteenths(end), open));
    s.bind(
        gate,
        Gate::THRESHOLD,
        Curve::steps(Edge::After(TICK), steps),
    );
    s.bind(gate, Gate::HOLD, Curve::constant(0.0));
    let gated = s.chain(from, gate);
    s.chain(gated, out)
}

/// The kit: a kick on every chug and accent of the riff, the snare lane, the
/// cymbals and toms.
fn write_kit(s: &mut SongBuilder, k: NodeRef<Kit>, read: &Read) {
    let short = sixteenths(1);
    for h in &read.riff {
        let v = match h.is {
            Riff::Chug => 0.92,
            Riff::Accent => 1.0,
            Riff::Harmonic => continue,
        };
        let n = Note::new(sixteenths(h.at), short, Stroke::of(Drum::Kick));
        s.note(k, n.velocity(v));
    }
    for h in read.snare.iter().chain(&read.metal) {
        let (drum, v) = h.is;
        let n = Note::new(sixteenths(h.at), short, Stroke::of(drum));
        s.note(k, n.velocity(v));
    }
}

/// Three quarters of a sixteenth: a short note's length (most of its step).
const SHORT: Beat = Beat::parts::<16>(3);

/// The bass, on the riff's low string; a wub's mouth moves twice over its
/// length.
fn write_bass(s: &mut SongBuilder, b: NodeRef<Wobble>, score: &Score, bass: &[Hit<Low>]) {
    for h in bass {
        let mouth = match h.is {
            Low::Open => Mouth::Open,
            Low::Wubs => Mouth::TwoWubs,
        };
        let hit = Wub {
            pitch: score.root,
            mouth,
        };
        // (A note a sixteenth long sounds most of it; held ones to the end.)
        let length = if h.len == 1 { SHORT } else { sixteenths(h.len) };
        let n = Note::new(sixteenths(h.at), length, hit);
        s.note(b, n.velocity(0.95));
    }
}

/// The riff: a chug a palm-muted low string, short; an accent the chord,
/// let ring for its length; a harmonic pinched two octaves up.
fn write_riff(s: &mut SongBuilder, g: NodeRef<Guitar>, score: &Score, riff: &[Hit<Riff>]) {
    for h in riff {
        let at = sixteenths(h.at);
        match h.is {
            Riff::Chug => {
                let n = Note::new(at, SHORT, Pick::at(score.root));
                s.note(g, n.velocity(0.9));
            }
            Riff::Harmonic => {
                let pick = Pick::at(score.root + 24.0).touch(Touch::Harmonic);
                let n = Note::new(at, sixteenths(h.len.max(4)), pick);
                s.note(g, n.velocity(0.8));
            }
            Riff::Accent => {
                for pitch in score.chord {
                    let n = Note::new(at, sixteenths(h.len), Pick::at(*pitch));
                    s.note(g, n.velocity(1.0));
                }
            }
        }
    }
}
