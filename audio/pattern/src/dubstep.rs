//! Dubstep: half-time at about 140. An intro (a dark pad, the bass held
//! shut, a kick and hats); a BUILD whose snare roll and wub speed up to
//! their fastest in its last half bar whatever its length, the wub opening
//! as it goes (fold, throat and drive climbing), the pad swelling into the
//! room; a held breath of half a bar where nothing sounds but the last
//! snare thrown into the echo, the room cut dead; then the DROP: a growl
//! answering itself bar by bar, its mouth on a beat oscillator whose rate
//! steps as each figure says (restarted shut at each change), under a
//! half-time kit that pumps it.

use crate::draw::{Decision, Group, Key, Takes};
use crate::form::{Handoff, Line, Placed, Section, sections};
use crate::pat::{Pat, every, seq, shift};
use crate::score::{
    Bpm, Chart, Desk, Glide, GroupStrip, Growled, Kit, KitStrips, Mouth, Out, Pads, Pitch, Pump,
    Score, Section as Marked, Strip, Struck, Swelled, Vel, Wobble,
};
use crate::settings::{Kind, Settings, Spec, Unit, Value, choice, number, unit};
use crate::time::{Q, Refused};
use dsp::MasterSettings;
use fx::desk::{Bus as Send, Space, Track};
use instruments::node::kit::{self, Drum};
use instruments::node::pad;
use instruments::node::wobble;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DubGroup {
    /// The key and the bass's figures and wub rates.
    Bass,
    /// The tempo and the sections' lengths.
    Form,
    /// The kit's own figures.
    Drums,
    /// The room, the throw, the master's drive.
    Mix,
}

impl Group for DubGroup {
    const ALL: &'static [DubGroup] = &[
        DubGroup::Bass,
        DubGroup::Form,
        DubGroup::Drums,
        DubGroup::Mix,
    ];
    fn name(self) -> &'static str {
        match self {
            DubGroup::Bass => "bass",
            DubGroup::Form => "form",
            DubGroup::Drums => "drums",
            DubGroup::Mix => "mix",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum D {
    Key,
    Gesture,
    Degree,
    Rate,
    Tempo,
    Intro,
    Build,
    Drop,
    Kick,
    Skeleton,
    SnareTune,
    Hats,
    Room,
    Drive,
}

impl Decision for D {
    type Group = DubGroup;
    fn group(self) -> DubGroup {
        match self {
            D::Key | D::Gesture | D::Degree | D::Rate => DubGroup::Bass,
            D::Tempo | D::Intro | D::Build | D::Drop => DubGroup::Form,
            D::Kick | D::Skeleton | D::SnareTune | D::Hats => DubGroup::Drums,
            D::Room | D::Drive => DubGroup::Mix,
        }
    }
    fn name(self) -> &'static str {
        match self {
            D::Key => "key",
            D::Gesture => "gesture",
            D::Degree => "degree",
            D::Rate => "rate",
            D::Tempo => "tempo",
            D::Intro => "intro",
            D::Build => "build",
            D::Drop => "drop",
            D::Kick => "kick",
            D::Skeleton => "skeleton",
            D::SnareTune => "snare tune",
            D::Hats => "hats",
            D::Room => "room",
            D::Drive => "drive",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Brostep,
    Riddim,
    Tearout,
    Deep,
    Colorbass,
}
const STYLES: &[Style] = &[
    Style::Brostep,
    Style::Riddim,
    Style::Tearout,
    Style::Deep,
    Style::Colorbass,
];

#[derive(Clone, Debug, PartialEq)]
pub struct DubSettings {
    pub style: Style,
    /// How busy the bass's figures are.
    pub talk: Unit,
    /// How fast the drop's wub tends to be.
    pub speed: Unit,
}

impl Default for DubSettings {
    fn default() -> DubSettings {
        DubSettings {
            style: Style::Brostep,
            talk: Unit::half(),
            speed: Unit::half(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DubField {
    Style,
    Talk,
    Speed,
}

impl Settings for DubSettings {
    type Field = DubField;
    const FIELDS: &'static [(DubField, Spec)] = &[
        (
            DubField::Style,
            Spec {
                path: "dubstep.style",
                group: "form",
                says: "tempo, phrasing and sound of the band",
                kind: Kind::Choice {
                    names: &["brostep", "riddim", "tearout", "deep", "colorbass"],
                },
            },
        ),
        (
            DubField::Talk,
            unit("dubstep.talk", "bass", "how busy the bass's figures are"),
        ),
        (
            DubField::Speed,
            unit(
                "dubstep.speed",
                "bass",
                "how fast the drop's wub tends to move",
            ),
        ),
    ];
    fn get(&self, f: DubField) -> Value {
        match f {
            DubField::Style => Value::Choice(self.style as usize),
            DubField::Talk => Value::Number(self.talk.get()),
            DubField::Speed => Value::Number(self.speed.get()),
        }
    }
    fn set(&mut self, f: DubField, v: Value) -> Result<(), Refused> {
        match f {
            DubField::Style => self.style = choice(v, STYLES)?,
            DubField::Talk => self.talk = number(v)?,
            DubField::Speed => self.speed = number(v)?,
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sec {
    Intro,
    Build,
    Gap,
    Drop,
}

/// A beat's figure in the drop and the wub it moves at, decided together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Figure {
    /// One note over the beat.
    Held(Rate),
    /// One note over two beats, its mouth at a half note.
    Long,
    /// One note over two beats diving so many semitones, at a half note.
    LongDive(i8),
    /// Two eighths, the second an octave up.
    Pair(Rate),
    /// A short chop a little under the line, then a rest.
    Chop(Rate),
    Rest,
}

impl Figure {
    /// The wub the figure moves at.
    fn rate(self) -> Rate {
        match self {
            Figure::Held(r) | Figure::Pair(r) | Figure::Chop(r) => r,
            Figure::Long | Figure::LongDive(_) => Rate::Half,
            Figure::Rest => Rate::Quarter,
        }
    }

    /// How many beats it lasts.
    fn beats(self) -> i64 {
        match self {
            Figure::Long | Figure::LongDive(_) => 2,
            Figure::Held(_) | Figure::Pair(_) | Figure::Chop(_) | Figure::Rest => 1,
        }
    }
}

/// A wub's period, in bars (a bar of four beats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Rate {
    Half,
    Quarter,
    Triplet,
    Sixteenth,
}

impl Rate {
    fn period(self) -> Q {
        match self {
            Rate::Half => Q::ratio::<1, 2>(),
            Rate::Quarter => Q::ratio::<1, 4>(),
            Rate::Triplet => Q::ratio::<1, 12>(),
            Rate::Sixteenth => Q::ratio::<1, 16>(),
        }
    }
}

/// The minor mode's degrees, in semitones.
const MINOR: [i32; 8] = [0, 2, 3, 5, 7, 8, 10, 12];

fn struck(
    at: Q,
    len: Q,
    drum: Drum,
    vel: f64,
    tune: f32,
    roll: Option<f32>,
) -> Result<Placed<Struck>, Refused> {
    Ok(Placed {
        at,
        len,
        v: Struck {
            drum,
            vel: Vel::new(vel)?,
            tune,
            roll,
        },
    })
}

fn growl(
    at: Q,
    len: Q,
    pitch: i32,
    vel: f64,
    glide: Option<Glide>,
    gain: f32,
) -> Result<Placed<Growled>, Refused> {
    Ok(Placed {
        at,
        len,
        v: Growled {
            pitch: Pitch::new(pitch)?,
            vel: Vel::new(vel)?,
            glide,
            gain,
        },
    })
}

/// The build's stretches, as fractions of what comes before its last half
/// bar, and each one's wub rate and snare strokes a beat: they speed up,
/// and the last half bar is the fastest of all.
const LADDER: [(Rate, f32); 3] = [
    (Rate::Half, 2.0),
    (Rate::Quarter, 2.0),
    (Rate::Triplet, 4.0),
];

impl Style {
    /// The vowels range from a low sine-led dub to the folded FM scream.
    /// Depth, fold, throat, drive (dB), strip ceiling (Hz).
    fn voice(self) -> (f32, f32, f32, f32, f32) {
        match self {
            Self::Brostep => (1.0, 0.17, 0.28, 6.0, 6600.0),
            Self::Riddim => (0.88, 0.08, 0.46, 4.0, 4800.0),
            Self::Tearout => (1.0, 0.37, 0.12, 10.0, 7100.0),
            Self::Deep => (0.56, -0.12, -0.15, -2.0, 2300.0),
            Self::Colorbass => (0.86, 0.04, 0.21, 3.0, 6300.0),
        }
    }

    fn preset(self) -> wobble::WobblePreset {
        let mut preset = match self {
            Self::Deep | Self::Colorbass => wobble::WOBBLE,
            _ => wobble::GROWL,
        };
        preset.patch.noise = 0.0;
        match self {
            Self::Deep => preset.patch.sub = 1.05,
            Self::Riddim => preset.patch.ratio = 1.5,
            Self::Tearout => preset.patch.feedback = 1.25,
            Self::Colorbass => preset.patch.detune = 23.0,
            Self::Brostep => {}
        }
        preset
    }
}

/// Move the vowel and drive together at figure boundaries. Hold each
/// target to the next boundary, then cross over in a 128th of a bar.
fn articulate(style: Style, changes: &[(Q, Q)], mut lines: [&mut Line; 4]) -> Result<(), Refused> {
    let (depth, fold, throat, drive, _) = style.voice();
    let mut last = None;
    for &(at, period) in changes {
        let accent = if period == Rate::Half.period() {
            -1.0
        } else if period == Rate::Quarter.period() {
            -0.35
        } else if period == Rate::Triplet.period() {
            0.5
        } else {
            1.0
        };
        let target = [
            depth - 0.08 * (1.0 - accent),
            fold + 0.075 * accent,
            throat - 0.16 * accent,
            drive + 1.5 * accent,
        ];
        for (line, (previous, v)) in lines
            .iter_mut()
            .zip(last.unwrap_or(target).into_iter().zip(target))
        {
            if last.is_some() {
                line.to(at, previous)?;
            }
            line.reach(at, v, Q::ratio::<1, 128>())?;
        }
        last = Some(target);
    }
    Ok(())
}

pub fn dubstep(t: &Takes<DubGroup>, set: &DubSettings) -> Result<Score<DubGroup>, Refused> {
    use DubGroup::{Bass, Drums, Form, Mix};
    let style = set.style;
    let bpm = match style {
        Style::Brostep if t.chance(D::Tempo, 0, 0.5) => t.range(D::Tempo, 1, 138.0, 142.0),
        Style::Brostep | Style::Colorbass => t.range(D::Tempo, 1, 146.0, 150.0),
        Style::Deep => t.range(D::Tempo, 1, 134.0, 140.0),
        Style::Riddim => t.range(D::Tempo, 1, 140.0, 145.0),
        Style::Tearout => t.range(D::Tempo, 1, 150.0, 158.0),
    }
    .round();
    let key = *t.pick(
        D::Key,
        0,
        &[(26i32, 1), (27, 1), (28, 1), (29, 1), (30, 1), (31, 1)],
    )?;
    let intro = *t.pick(D::Intro, 0, &[(1i64, 1), (2, 2)])?;
    // (The build in half bars, with the gap its last half bar: 1.5, 2.5 or
    // 3.5 bars of build.)
    let build_halves = *t.pick(D::Build, 0, &[(3i64, 1), (5, 2), (7, 1)])?;
    let drop_bars = *t.pick(D::Drop, 0, &[(4i64, 1), (6, 2), (8, 1)])?;
    let secs = sections(&[
        (Sec::Intro, Q::bars(intro)),
        (Sec::Build, Q::sixteenths(8 * build_halves)),
        (Sec::Gap, Q::sixteenths(8)),
        (Sec::Drop, Q::bars(drop_bars)),
    ])?;
    let end = secs.last().map_or(Q::ZERO, |s| s.span.to());
    let gap = secs
        .iter()
        .find(|s| s.kind == Sec::Gap)
        .map(|s| s.span)
        .ok_or_else(|| Refused("a song with no gap".into()))?;
    let snare_tune = t.range(D::SnareTune, 0, -3.0, -1.5) as f32;
    let decay = t.range(D::Room, 0, 3.0, 4.0) as f32;

    let mut bass: Vec<Placed<Growled>> = Vec::new();
    let mut periods: Vec<(Q, Q)> = vec![(Q::ZERO, Rate::Half.period())];
    let (mut depth, mut fold, mut throat, mut drive) =
        (Line::new(), Line::new(), Line::new(), Line::new());
    let mut kit: Vec<Placed<Struck>> = Vec::new();
    let mut pad: Vec<Placed<Swelled>> = Vec::new();
    let (mut swell, mut throw) = (Line::new(), Line::new());
    swell.to(Q::ZERO, -60.0)?;
    throw.to(Q::ZERO, -60.0)?;
    let (mut room_return, mut room_decay) = (Line::new(), Line::new());
    room_return.to(Q::ZERO, 0.0)?;
    room_decay.to(Q::ZERO, decay)?;
    let mut marks = Vec::new();
    let mut filter = Line::new();
    let mut level = Line::new();
    let mut echo_return = Line::new();
    let ceiling = style.voice().4;

    for s in &secs {
        let start = s.span.from();
        let name = match s.kind {
            Sec::Intro => "intro",
            Sec::Build => "build",
            Sec::Gap => "gap",
            Sec::Drop => "drop",
        };
        marks.push(Marked { name, span: s.span });
        match s.kind {
            Sec::Intro => {
                filter.ramp(s, 350.0, 900.0, EDGE)?;
                level.hold(s, -3.0, EDGE)?;
                bass.push(growl(start, s.len()?, key, 0.6, None, -4.0)?);
                depth.hold(s, 0.0, EDGE)?;
                fold.hold(s, 0.0, EDGE)?;
                throat.hold(s, -0.2, EDGE)?;
                drive.hold(s, 0.0, EDGE)?;
                let beat = Pat::Stack(vec![
                    every(1, 0, 1, (Drum::Kick, 0.9)),
                    every(8, 1, 2, (Drum::Hat, 0.5)),
                ]);
                for e in s.tile(&beat, Handoff::Cut)? {
                    kit.push(struck(e.at, Q::sixteenths(1), e.v.0, e.v.1, 0.0, None)?);
                }
                chord(&mut pad, s, key + 24, &[0, 3, 7, 10, 14])?;
            }
            Sec::Build => {
                // Two notes a bar on the key rising 6 dB to 3 dB under the
                // drop's level (from under it, not buried: the drop lands
                // over the build's climax), the last diving into the gap.
                filter.ramp(s, 900.0, ceiling, EDGE)?;
                level.ramp(s, -3.0, -2.0, EDGE)?;
                let n = s.sixteenths()?;
                let mut i = 0;
                while i < n {
                    let len = (n - i).min(8);
                    let glide = if i + len >= n {
                        Some(Glide::new(0.0, -12.0, Q::ratio::<3, 10>(), Q::BAR)?)
                    } else {
                        None
                    };
                    let gain = -3.0 - 6.0 * (1.0 - i as f32 / n as f32);
                    bass.push(growl(
                        s.sixteenth(i)?,
                        Q::sixteenths(len),
                        key,
                        0.9,
                        glide,
                        gain,
                    )?);
                    i += len;
                }
                // The ladder: what comes before the last half bar split by
                // the ladder's shares, each a whole number of its own
                // cycles (a beat or more); then the last half bar at 1/16,
                // the snare in sixteenths for its first beat and a rush of
                // 32nds for its last.
                let before = n - 8;
                let cuts = ladder(before);
                let mut at = 0i64;
                for ((rate, strokes), len) in LADDER.iter().zip(cuts) {
                    if len == 0 {
                        continue;
                    }
                    periods.push((s.sixteenth(at)?, rate.period()));
                    roll(&mut kit, s, at, len, *strokes, snare_tune, n)?;
                    at += len;
                }
                periods.push((s.sixteenth(before)?, Rate::Sixteenth.period()));
                roll(&mut kit, s, before, 4, 4.0, snare_tune, n)?;
                let rush = (8.0 * bpm / 60.0) as f32;
                kit.push(struck(
                    s.sixteenth(n - 4)?,
                    Q::sixteenths(4),
                    Drum::Snare,
                    0.75,
                    snare_tune + 7.0,
                    Some(rush),
                )?);
                for b in 0..(n / 16) {
                    kit.push(struck(
                        s.sixteenth(b * 16)?,
                        Q::sixteenths(1),
                        Drum::Kick,
                        0.95,
                        0.0,
                        None,
                    )?);
                }
                depth.ramp(s, 0.0, 0.9, EDGE)?;
                fold.ramp(s, 0.0, 0.15, EDGE)?;
                throat.ramp(s, -0.2, 0.25, EDGE)?;
                drive.ramp(s, 0.0, 6.0, EDGE)?;
                chord(&mut pad, s, key + 20, &[0, 4, 7, 11, 14])?;
                swell.ramp(s, -30.0, -6.0, EDGE)?;
            }
            Sec::Gap => {
                // The held breath. One crack on its first sixteenth, the
                // only thing thrown into the echo (open from just before it
                // for a beat); the room cut dead after it and flushed, open
                // again a 512th of a beat before the drop; the bass's and
                // the pad's strips silent through it.
                kit.push(struck(
                    start,
                    Q::sixteenths(1),
                    Drum::Snare,
                    1.0,
                    snare_tune,
                    None,
                )?);
                kit.push(struck(
                    start,
                    Q::sixteenths(1),
                    Drum::Clap,
                    0.85,
                    0.0,
                    None,
                )?);
                swell.reach(start, -60.0, EDGE)?;
                throw.to(start.minus(TICK)?.minus(TICK)?, -60.0)?;
                throw.to(start, 0.0)?;
                throw.to(s.sixteenth(4)?, 0.0)?;
                throw.to(s.sixteenth(4)?.plus(TICK)?, -60.0)?;
                room_return.to(s.sixteenth(1)?, 0.0)?;
                room_return.to(s.sixteenth(1)?.plus(TICK)?, -96.0)?;
                room_return.to(s.span.to().minus(TICK)?, -96.0)?;
                room_return.to(s.span.to(), 0.0)?;
                room_decay.to(s.sixteenth(1)?, decay)?;
                room_decay.to(s.sixteenth(1)?.plus(TICK)?, 0.1)?;
                room_decay.to(s.span.to().minus(TICK)?, 0.1)?;
                room_decay.to(s.span.to(), decay)?;
                depth.hold(s, 0.0, EDGE)?;
                // Let one dotted echo through, then close the return.
                echo_return.to(s.sixteenth(5)?, 0.0)?;
                echo_return.to(s.sixteenth(6)?, -96.0)?;
                level.to(s.span.to().minus(EDGE)?, -2.0)?;
                level.to(s.span.to(), 0.0)?;
            }
            Sec::Drop => {
                let first = periods.len();
                drop(t, set, s, key, &mut bass, &mut periods)?;
                articulate(
                    style,
                    periods.get(first..).unwrap_or_default(),
                    [&mut depth, &mut fold, &mut throat, &mut drive],
                )?;
                filter.hold(s, ceiling, EDGE)?;
                drums(t, s, style, snare_tune, &mut kit)?;
                if style == Style::Colorbass {
                    // A bright added ninth answering the sub on the offbeats.
                    for b in 0..s.len()?.floor() {
                        for step in [2, 10] {
                            for i in [0, 3, 7, 14] {
                                pad.push(Placed {
                                    at: s.sixteenth(16 * b + step)?,
                                    len: Q::sixteenths(3),
                                    v: Swelled {
                                        pitch: Pitch::new(
                                            key + 36 + i + if b % 2 == 0 { 0 } else { -2 },
                                        )?,
                                        vel: Vel::pct::<83>(),
                                    },
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    kit.sort_by_key(|a| a.at);

    let master = MasterSettings {
        drive: t.range(D::Drive, 0, 0.3, 0.4) as f32,
        makeup_db: 0.0,
        ..MasterSettings::BAND
    };
    let chart = Chart {
        bpm: Bpm::whole(bpm as u32)?,
        end,
        key,
        sections: marks,
        desk: Desk {
            master,
            space: Space {
                echo: (0.75 * 60.0 / bpm) as f32,
                feedback: 0.5,
                decay,
                damp: 0.55,
                ..Space::default()
            },
            room_low_cut: Some(300.0),
            echo_return,
            room_return,
            room_decay,
            level,
        },
    };
    let mut score = Score::new(chart, &[Bass, Form, Mix]);
    let k = score.kit(
        "kit",
        &[Form, Drums],
        Kit {
            preset: if style == Style::Deep {
                kit::TR808
            } else {
                kit::TR909
            },
            notes: kit,
            groups: KitStrips {
                kick: GroupStrip::plain(Track {
                    level: -2.0,
                    ..Track::LOW
                }),
                snare: GroupStrip {
                    track: Track {
                        level: -3.0,
                        room: Some(-9.0),
                        ..Track::PLAIN
                    },
                    rides: vec![(Send::Echo, throw)],
                },
                hands: GroupStrip::plain(Track {
                    level: -3.0,
                    room: Some(-9.0),
                    ..Track::PLAIN
                }),
                hats: GroupStrip::plain(Track {
                    level: -8.0,
                    pan: 0.15,
                    ..Track::PLAIN
                }),
                toms: GroupStrip::plain(Track {
                    level: -6.0,
                    room: Some(-8.0),
                    ..Track::PLAIN
                }),
                cymbals: GroupStrip::plain(Track {
                    level: -6.0,
                    room: Some(-8.0),
                    ..Track::PLAIN
                }),
            },
        },
    )?;
    score.wobble(
        "bass",
        &[Bass, Form],
        Wobble {
            preset: style.preset(),
            notes: bass,
            mouth: Some(Mouth { periods, depth }),
            fold,
            throat,
            drive,
            out: Out::Strip(Strip {
                track: Track {
                    level: -2.0,
                    width: if style == Style::Deep { 0.65 } else { 1.35 },
                    crossover: 150.0,
                    bell: Some(fx::desk::Bell {
                        hz: 310.0,
                        q: 0.95,
                        db: -1.8,
                    }),
                    ..Track::LOW
                },
                pump: Some(Pump {
                    by: k,
                    depth: 0.9,
                    release: 0.07,
                }),
                rides: Vec::new(),
                silent: vec![gap],
                lowpass: filter.clone(),
                highpass: Line::new(),
                crush: None,
            }),
        },
    )?;
    score.pads(
        "pad",
        &[Bass, Form],
        Pads {
            setting: if style == Style::Colorbass {
                pad::Setting {
                    amp: pad::adsr(0.015, 0.12, 0.65, 0.12),
                    bright: 0.48,
                    ..BUILD_PAD
                }
            } else {
                BUILD_PAD
            },
            notes: pad,
            out: Out::Strip(Strip {
                track: Track {
                    level: -7.0,
                    ..Track::PLAIN
                },
                pump: Some(Pump {
                    by: k,
                    depth: 0.4,
                    release: 0.07,
                }),
                rides: vec![(Send::Room, swell)],
                silent: vec![gap],
                lowpass: filter,
                highpass: Line::new(),
                crush: None,
            }),
        },
    )?;
    Ok(score)
}

/// The edge an automated value steps over where a section hands it on, and
/// a 512th of a beat.
const EDGE: Q = Q::ratio::<1, 2048>();
const TICK: Q = Q::ratio::<1, 2048>();

/// The build's pad: a slow swell, dark and wide, let go at once (it is cut
/// at the gap). (A pad preset for builds belongs in the instruments'
/// catalogue: an engine request.)
const BUILD_PAD: pad::Setting = pad::Setting {
    amp: pad::adsr(2.0, 1.2, 0.85, 0.06),
    bright: 0.13,
    spread: 24.0,
    gain: 0.5,
};

/// A chord held over a section, cut at its end.
fn chord(
    pad: &mut Vec<Placed<Swelled>>,
    s: &Section<Sec>,
    root: i32,
    of: &[i32],
) -> Result<(), Refused> {
    for i in of {
        let v = Swelled {
            pitch: Pitch::new(root + i)?,
            vel: Vel::pct::<75>(),
        };
        pad.extend(s.stretch(&Pat::Pure(v), Handoff::Cut)?);
    }
    Ok(())
}

/// `before` sixteenths split by the ladder's shares (a half, a quarter, a
/// quarter), each a whole number of beats (the slowest a whole number of
/// half bars where it can be), so each stretch holds whole cycles of its
/// rate.
fn ladder(before: i64) -> [i64; 3] {
    let beats = before / 4;
    let first = ((beats / 2) / 2) * 2;
    let first = if first == 0 && beats >= 2 { 2 } else { first };
    let rest = beats - first;
    let second = rest / 2 + rest % 2;
    let third = rest - second;
    [4 * first, 4 * second, 4 * third]
}

/// The snare roll over sixteenths `at..at+len` of the build, `per_beat`
/// strokes a beat, rising in pitch and level across the whole build (`n`
/// sixteenths long).
fn roll(
    kit: &mut Vec<Placed<Struck>>,
    s: &Section<Sec>,
    at: i64,
    len: i64,
    per_beat: f32,
    tune: f32,
    n: i64,
) -> Result<(), Refused> {
    let step = (4.0 / per_beat).max(1.0) as i64;
    let mut i = at;
    while i < at + len {
        let x = i as f64 / n as f64;
        kit.push(struck(
            s.sixteenth(i)?,
            Q::sixteenths(1),
            Drum::Snare,
            0.45 + 0.45 * x,
            tune - 1.0 + 8.0 * x as f32,
            None,
        )?);
        i += step;
    }
    Ok(())
}

/// The drop: two-bar phrases of call and answer, each bar four beats of
/// figures. A two-beat note may wobble at a half note. Every other
/// period divides the beat so a new gesture can begin with a shut mouth.
/// Each style reserves certain beats and draws the remaining replies.
fn drop(
    t: &Takes<DubGroup>,
    set: &DubSettings,
    s: &Section<Sec>,
    key: i32,
    bass: &mut Vec<Placed<Growled>>,
    periods: &mut Vec<(Q, Q)>,
) -> Result<(), Refused> {
    let busy = set.talk.get();
    let fast = set.speed.get();
    // (Weights in hundredths, so a setting moves them a step at a time.)
    let w = |x: f64| (x * 100.0).round().max(0.0) as u32;
    let rates = [
        (Rate::Quarter, 2.0 - 1.5 * fast),
        (Rate::Triplet, 1.0 + 1.5 * fast),
        (Rate::Sixteenth, 0.5 + 2.0 * fast),
    ];
    let mut one: Vec<(Figure, u32)> = Vec::new();
    for (r, rw) in rates {
        one.push((Figure::Held(r), w(rw * (3.0 - 2.0 * busy))));
        one.push((Figure::Pair(r), w(rw * (1.0 + 2.0 * busy))));
        one.push((Figure::Chop(r), w(rw * (1.0 + 2.0 * busy))));
    }
    one.push((Figure::Rest, w(0.6)));
    let mut two = one.clone();
    two.push((Figure::Long, w(1.5 - 1.0 * busy)));
    two.push((Figure::LongDive(-7), w(0.5)));
    let degrees = [(0usize, 4), (2, 1), (3, 1), (4, 2), (5, 2), (6, 1), (7, 3)];
    let bars = s.sixteenths()? / 16;
    for b in 0..bars {
        let answer = b % 2 == 1;
        let turn = b % 4 == 3;
        let mut beat = 0i64;
        while beat < 4 {
            // (The call's beats, and the answer's first half, are the
            // call's; the answer draws its second half anew.)
            let slot = if answer && beat >= 2 { 10 + beat } else { beat };
            let drawn = if turn && beat == 2 {
                Figure::LongDive(-12)
            } else if beat % 2 == 0 {
                *t.pick(D::Gesture, slot, &two)?
            } else {
                *t.pick(D::Gesture, slot, &one)?
            };
            // Each call starts on the tonic. The half-note and
            // quarter-note gestures finish before faster replies enter.
            let fast_rate = if t.chance(D::Rate, slot, fast) {
                Rate::Sixteenth
            } else {
                Rate::Triplet
            };
            let fig = match (set.style, beat) {
                (Style::Riddim, 0 | 2) => Figure::Chop(Rate::Quarter),
                (Style::Riddim, 1 | 3) => {
                    if busy > 0.65 {
                        Figure::Pair(fast_rate)
                    } else {
                        Figure::Held(fast_rate)
                    }
                }
                (Style::Deep, 0) => Figure::Long,
                (Style::Deep, 2) => Figure::Held(if fast > 0.75 {
                    Rate::Triplet
                } else {
                    Rate::Quarter
                }),
                (Style::Deep, _) if busy < 0.3 => Figure::Rest,
                (Style::Tearout, 0) if busy < 0.35 => Figure::Held(fast_rate),
                (Style::Tearout, 0) => Figure::Pair(fast_rate),
                (Style::Tearout, 1) => Figure::Chop(if fast_rate == Rate::Sixteenth {
                    Rate::Triplet
                } else {
                    Rate::Quarter
                }),
                (Style::Tearout, 2) => Figure::LongDive(if answer { -12 } else { -5 }),
                (Style::Colorbass, 0) => Figure::Held(Rate::Quarter),
                (Style::Colorbass, 1) => Figure::Pair(fast_rate),
                (Style::Brostep, 0) if !answer => Figure::Long,
                (Style::Brostep, 0) => Figure::Held(fast_rate),
                (Style::Brostep, 1) => Figure::Pair(Rate::Quarter),
                (_, 2) if !answer => Figure::Held(fast_rate),
                _ => drawn,
            };
            let deg = if beat == 0 || (set.style == Style::Riddim && beat < 3) {
                0
            } else {
                *t.pick(D::Degree, slot, &degrees)?
            };
            let pitch = key + MINOR.get(deg).copied().unwrap_or(0);
            let at = b * 16 + beat * 4;
            let here = s.sixteenth(at)?;
            periods.push((here, fig.rate().period()));
            match fig {
                Figure::Held(_) => {
                    bass.push(growl(here, Q::sixteenths(4), pitch, 0.95, None, 0.0)?)
                }
                Figure::Long => bass.push(growl(here, Q::sixteenths(8), pitch, 0.95, None, 0.0)?),
                Figure::LongDive(by) => {
                    let glide = Glide::new(0.0, f32::from(by), Q::ratio::<1, 4>(), Q::BAR)?;
                    bass.push(growl(
                        here,
                        Q::sixteenths(8),
                        pitch,
                        0.95,
                        Some(glide),
                        0.0,
                    )?);
                }
                Figure::Pair(_) => {
                    bass.push(growl(here, Q::sixteenths(2), pitch, 0.95, None, 0.0)?);
                    bass.push(growl(
                        s.sixteenth(at + 2)?,
                        Q::sixteenths(2),
                        key + 12,
                        0.9,
                        None,
                        -2.0,
                    )?);
                }
                Figure::Chop(_) => {
                    bass.push(growl(here, Q::sixteenths(2), pitch, 0.9, None, -2.0)?)
                }
                Figure::Rest => {}
            }
            beat += fig.beats();
        }
    }
    Ok(())
}

/// The drop's kit: a kick on the one and more by the song's skeleton,
/// snare and clap on three, hats by the skeleton, a crash at each four
/// bars.
fn drums(
    t: &Takes<DubGroup>,
    s: &Section<Sec>,
    style: Style,
    tune: f32,
    kit: &mut Vec<Placed<Struck>>,
) -> Result<(), Refused> {
    let skeleton = *t.pick(
        D::Skeleton,
        0,
        &[
            (Skeleton::Steady, 2),
            (Skeleton::Rolling, 1),
            (Skeleton::Sparse, 1),
        ],
    )?;
    let skeleton = match style {
        Style::Deep => Skeleton::Sparse,
        Style::Tearout => Skeleton::Rolling,
        Style::Riddim | Style::Colorbass => Skeleton::Steady,
        Style::Brostep => skeleton,
    };
    let lean = t.range(D::Hats, 0, 0.6, 0.75);
    let second = *t.pick(D::Kick, 0, &[(10usize, 3), (6, 1), (14, 1), (11, 1)])?;
    let second = if style == Style::Riddim { 8 } else { second };
    let one = |p: usize, v: f64| every(16, p, 16, (Drum::Kick, v, 0.0));
    let (kicks, hats) = match skeleton {
        // A second kick drawn; eighth hats leaning on the offbeat, the last
        // an open hat.
        Skeleton::Steady => (
            Pat::Stack(vec![one(0, 1.0), one(second, 0.9)]),
            Pat::Stack(vec![
                every(16, 0, 4, (Drum::Hat, 0.45, 0.0)),
                every(16, 2, 16, (Drum::Hat, lean, 0.0)),
                every(16, 6, 16, (Drum::Hat, lean, 0.0)),
                every(16, 10, 16, (Drum::Hat, lean, 0.0)),
                every(16, 14, 16, (Drum::OpenHat, 0.6, 0.0)),
            ]),
        ),
        // Kicks pushing across the backbeat; sixteenth hats, the offbeat
        // ones leaning.
        Skeleton::Rolling => (
            Pat::Stack(vec![one(0, 1.0), one(7, 0.85), one(10, 0.9)]),
            Pat::Stack(vec![
                every(16, 0, 2, (Drum::Hat, 0.35, 0.0)),
                every(16, 1, 2, (Drum::Hat, lean - 0.1, 0.0)),
            ]),
        ),
        // The one alone and a kick late in the bar; open hats on the
        // offbeat quarters only.
        Skeleton::Sparse => (
            Pat::Stack(vec![one(0, 1.0), one(11, 0.85)]),
            Pat::Stack(vec![
                every(16, 6, 16, (Drum::OpenHat, 0.55, 0.0)),
                every(16, 14, 16, (Drum::OpenHat, 0.6, 0.0)),
            ]),
        ),
    };
    let beat = Pat::Stack(vec![
        kicks,
        shift(
            Q::ratio::<1, 2>(),
            seq(vec![
                Pat::Stack(vec![
                    Pat::Pure((Drum::Snare, 1.0, tune)),
                    Pat::Pure((Drum::Clap, 0.85, 0.0)),
                ]),
                Pat::Silence,
            ]),
        ),
        hats,
    ]);
    for e in s.tile(&beat, Handoff::Cut)? {
        let (drum, v, tn) = e.v;
        kit.push(struck(e.at, Q::sixteenths(1), drum, v, tn, None)?);
    }
    for b in (0..s.sixteenths()? / 16).step_by(4) {
        kit.push(struck(
            s.sixteenth(b * 16)?,
            Q::sixteenths(1),
            Drum::Crash,
            0.95,
            0.0,
            None,
        )?);
    }
    Ok(())
}

/// The drop's kit skeleton, drawn for the song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Skeleton {
    Steady,
    Rolling,
    Sparse,
}

// ---- Each option's stable key (what a pick draws by) ------------------------

impl Key for Skeleton {
    fn key(self) -> u64 {
        match self {
            Skeleton::Steady => 1,
            Skeleton::Rolling => 2,
            Skeleton::Sparse => 3,
        }
    }
}

impl Rate {
    fn code(self) -> u64 {
        match self {
            Rate::Half => 1,
            Rate::Quarter => 2,
            Rate::Triplet => 3,
            Rate::Sixteenth => 4,
        }
    }
}

impl Key for Figure {
    fn key(self) -> u64 {
        match self {
            Figure::Held(r) => 10 + r.code(),
            Figure::Pair(r) => 20 + r.code(),
            Figure::Chop(r) => 30 + r.code(),
            Figure::Long => 40,
            Figure::LongDive(by) => 100 + u64::from(by.unsigned_abs()),
            Figure::Rest => 50,
        }
    }
}
