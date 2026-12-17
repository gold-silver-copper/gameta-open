//! A two-bar drum pocket and a four-bar harmonic loop. The short hook
//! leaves the downbeat to the kick and the moving low voice. On the return
//! the kick pattern flips and the hat rolls turn around.
use crate::draw::{Decision, Group, Takes};
use crate::form::{Line, Placed, sections};
use crate::score::{
    Bpm, Chart, Desk, Glide, GroupStrip, Kit, KitStrips, Out, Pads, Pitch, Pump, Score, Section,
    Sounding, Strip, Struck, Swelled, Vel, Voiced,
};
use crate::settings::{Kind, Settings, Spec, Unit, Value, choice, number, unit};
use crate::time::{Q, Refused};
use dsp::MasterSettings;
use fx::desk::{Bell, Bus, Space, Track};
use instruments::node::kit::{self, Drum};
use instruments::node::{Band, Grand, Keyed, Supersaws, Tone, band, pad, struck};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrapGroup {
    Form,
    Harmony,
    Drums,
    Bass,
    Mix,
}
impl Group for TrapGroup {
    const ALL: &'static [Self] = &[
        Self::Form,
        Self::Harmony,
        Self::Drums,
        Self::Bass,
        Self::Mix,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Harmony => "harmony",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Mix => "mix",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum D {
    Tempo,
    Length,
    Key,
    Answer,
    Hat,
    Swing,
    Pocket,
    Slide,
    Room,
}
impl Decision for D {
    type Group = TrapGroup;
    fn group(self) -> TrapGroup {
        match self {
            Self::Tempo | Self::Length => TrapGroup::Form,
            Self::Key | Self::Answer => TrapGroup::Harmony,
            Self::Hat | Self::Swing | Self::Pocket => TrapGroup::Drums,
            Self::Slide => TrapGroup::Bass,
            Self::Room => TrapGroup::Mix,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Tempo => "tempo",
            Self::Length => "length",
            Self::Key => "key",
            Self::Answer => "answer",
            Self::Hat => "hat",
            Self::Swing => "swing",
            Self::Pocket => "pocket",
            Self::Slide => "slide",
            Self::Room => "room",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Atlanta,
    Rage,
    UkDrill,
    Phonk,
    Pluggnb,
}
const STYLES: &[Style] = &[
    Style::Atlanta,
    Style::Rage,
    Style::UkDrill,
    Style::Phonk,
    Style::Pluggnb,
];

#[derive(Clone, Debug, PartialEq)]
pub struct TrapSettings {
    pub style: Style,
    pub hats: Unit,
    pub slides: Unit,
}
impl Default for TrapSettings {
    fn default() -> Self {
        Self {
            style: Style::Atlanta,
            hats: Unit::half(),
            slides: Unit::half(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapField {
    Style,
    Hats,
    Slides,
}
impl Settings for TrapSettings {
    type Field = TrapField;
    const FIELDS: &'static [(TrapField, Spec)] = &[
        (
            TrapField::Style,
            Spec {
                path: "trap.style",
                group: "form",
                says: "drum pocket, bass motion and hook ensemble",
                kind: Kind::Choice {
                    names: &["atlanta", "rage", "ukdrill", "phonk", "pluggnb"],
                },
            },
        ),
        (
            TrapField::Hats,
            unit("trap.hats", "drums", "sixteenths between accents"),
        ),
        (
            TrapField::Slides,
            unit(
                "trap.slides",
                "bass",
                "how often the 808 bends into its answer",
            ),
        ),
    ];
    fn get(&self, f: TrapField) -> Value {
        match f {
            TrapField::Style => Value::Choice(self.style as usize),
            TrapField::Hats => Value::Number(self.hats.get()),
            TrapField::Slides => Value::Number(self.slides.get()),
        }
    }
    fn set(&mut self, f: TrapField, v: Value) -> Result<(), Refused> {
        match f {
            TrapField::Style => self.style = choice(v, STYLES)?,
            TrapField::Hats => self.hats = number(v)?,
            TrapField::Slides => self.slides = number(v)?,
        }
        Ok(())
    }
}

impl Style {
    fn bpm(self) -> (f64, f64) {
        match self {
            Self::Atlanta => (130.0, 148.0),
            Self::Rage => (148.0, 164.0),
            Self::UkDrill => (138.0, 144.0),
            Self::Phonk => (136.0, 156.0),
            Self::Pluggnb => (124.0, 140.0),
        }
    }

    // Downbeat, push, turnaround. One kick moves on the reply.
    fn pocket(self, answer: bool) -> [i64; 3] {
        match self {
            Self::Atlanta => [0, 6, if answer { 13 } else { 10 }],
            Self::Rage => [0, 3, if answer { 14 } else { 11 }],
            Self::UkDrill => [0, if answer { 7 } else { 5 }, 11],
            Self::Phonk => [0, 4, if answer { 12 } else { 10 }],
            Self::Pluggnb => [0, 7, if answer { 13 } else { 12 }],
        }
    }

    fn root(self, bar: i64) -> i32 {
        let [a, b, c, d] = match self {
            Self::Atlanta => [0, 0, -4, -2],
            Self::Rage => [0, 3, -4, -2],
            Self::UkDrill => [0, 1, 0, -2],
            Self::Phonk => [0, 0, 3, 1],
            Self::Pluggnb => [0, -4, 3, -2],
        };
        match bar % 4 {
            0 => a,
            1 => b,
            2 => c,
            _ => d,
        }
    }
}

fn hit(at: Q, drum: Drum, vel: f64, tune: f32) -> Result<Placed<Struck>, Refused> {
    Ok(Placed {
        at,
        len: Q::ratio::<1, 32>(),
        v: Struck {
            drum,
            vel: Vel::new(vel)?,
            tune,
            roll: None,
        },
    })
}

/// Replace an eighth with four 32nds or three sixteenth triplets. Swing
/// only the free sixteenths so the rolls keep their exact subdivisions.
fn hats(
    t: &Takes<TrapGroup>,
    s: &TrapSettings,
    bar: i64,
    reply: bool,
    kit: &mut Vec<Placed<Struck>>,
) -> Result<(), Refused> {
    let swing = Q::ratio::<1, 512>().times(t.range(D::Swing, 0, 1.0, 5.0) as i64)?;
    let roll = if bar % 2 == 0 { 6 } else { 14 };
    for i in 0..16 {
        let at = Q::bars(bar).plus(Q::sixteenths(i))?;
        if i == roll {
            let n = if (bar % 2 == 0) == reply { 3 } else { 4 };
            let step = Q::ratio::<1, 8>().over(Q::bars(n))?;
            for j in 0..n {
                kit.push(hit(
                    at.plus(step.times(j)?)?,
                    Drum::Hat,
                    0.66 - 0.09 * j as f64,
                    2.0 - 2.0 * j as f32,
                )?);
            }
        } else if i != roll + 1 {
            if i % 2 == 0 {
                let open = i == 10 && bar % 2 == 1;
                kit.push(hit(
                    at,
                    if open { Drum::OpenHat } else { Drum::Hat },
                    if i % 4 == 0 { 0.47 } else { 0.61 },
                    0.0,
                )?);
            } else if t.chance(D::Hat, 16 * bar + i, s.hats.lerp(0.15, 0.95)) {
                kit.push(hit(at.plus(swing)?, Drum::Hat, 0.32, -1.0)?);
            }
        }
    }
    Ok(())
}

fn note<H>(at: Q, len: Q, hit: H, vel: f64) -> Result<Placed<Sounding<H>>, Refused> {
    Ok(Placed {
        at,
        len,
        v: Sounding {
            hit,
            vel: Vel::new(vel)?,
            glide: None,
        },
    })
}

#[derive(Default)]
struct Hook {
    piano: Vec<Placed<Sounding<Keyed>>>,
    bells: Vec<Placed<Sounding<struck::Struck>>>,
    saws: Vec<Placed<Sounding<Tone>>>,
    pad: Vec<Placed<Swelled>>,
    cowbell: Vec<Placed<Sounding<kit::Stroke>>>,
}

impl Hook {
    fn write(
        &mut self,
        style: Style,
        start: Q,
        bar: i64,
        root: i32,
        answer: i32,
        exposed: bool,
    ) -> Result<(), Refused> {
        let at = |i| start.plus(Q::sixteenths(i));
        let staccato = Q::sixteenths(1);
        let chord = if exposed {
            Q::sixteenths(10)
        } else {
            Q::sixteenths(3)
        };
        match style {
            Style::Rage => {
                for interval in [0, 7, 12, 15] {
                    self.saws.push(note(
                        at(if exposed || bar % 2 == 0 { 2 } else { 9 })?,
                        chord,
                        Tone::at((root + 24 + interval) as f32),
                        0.78,
                    )?);
                }
            }
            Style::Phonk => {
                // The lower oscillator of the machine's bell is 540 Hz.
                let base = 69.0 + 12.0 * (540.0_f32 / 440.0).log2();
                for (step, interval) in [(2, 0), (5, 7), (11, answer)] {
                    let tune = (root + 36 + interval) as f32 - base;
                    self.cowbell.push(note(
                        at(step)?,
                        staccato,
                        kit::Stroke::of(Drum::Cowbell).tuned(tune),
                        0.88,
                    )?);
                }
            }
            Style::Pluggnb => {
                let major = bar % 4 != 0;
                for interval in if major { [0, 4, 7, 11] } else { [0, 3, 7, 10] } {
                    self.pad.push(Placed {
                        at: at(2)?,
                        len: chord,
                        v: Swelled {
                            pitch: Pitch::new(root + 24 + interval)?,
                            vel: Vel::pct::<62>(),
                        },
                    });
                }
                for (step, interval) in [(2, 7), (3, if major { 11 } else { 10 }), (4, 14)] {
                    self.bells.push(note(
                        at(step)?,
                        staccato,
                        struck::Struck {
                            pitch: (root + 36 + interval) as f32,
                            stroke: dsp::Stroke::Note,
                        },
                        0.63,
                    )?);
                }
            }
            Style::Atlanta | Style::UkDrill => {
                let drill = style == Style::UkDrill;
                for (step, interval) in if drill {
                    [(3, 12), (6, 7), (12, 1)]
                } else {
                    [(2, 0), (7, 7), (11, answer)]
                } {
                    self.piano.push(note(
                        at(step)?,
                        staccato,
                        Keyed {
                            pitch: (root + 24 + interval) as f32,
                            touch: dsp::Keystroke::Note,
                        },
                        0.84,
                    )?);
                    if step == 11 || (drill && step == 3) {
                        self.bells.push(note(
                            at(step)?,
                            staccato,
                            struck::Struck {
                                pitch: (root + 36 + interval) as f32,
                                stroke: dsp::Stroke::Note,
                            },
                            0.56,
                        )?);
                    }
                }
            }
        }
        Ok(())
    }

    fn add(self, score: &mut Score<TrapGroup>, filter: Line, pump: Pump) -> Result<(), Refused> {
        let reads = &[TrapGroup::Form, TrapGroup::Harmony];
        let out = |level, width| {
            let mut strip = Strip::plain(Track {
                level,
                width,
                room: Some(-15.0),
                ..Track::LOW
            });
            strip.highpass.to(Q::ZERO, 185.0)?;
            strip.lowpass = filter.clone();
            strip.pump = Some(pump);
            Ok::<_, Refused>(Out::Strip(strip))
        };
        if !self.piano.is_empty() {
            score.voiced(
                "piano",
                reads,
                Voiced {
                    recipe: Grand::new(),
                    notes: self.piano,
                    pitch: None,
                    levels: vec![],
                },
                out(-6.0, 1.1)?,
            )?;
        }
        if !self.bells.is_empty() {
            score.voiced(
                "bells",
                reads,
                Voiced {
                    recipe: struck::Bars::new(struck::MUSIC_BOX),
                    notes: self.bells,
                    pitch: None,
                    levels: vec![],
                },
                out(-10.0, 1.0)?,
            )?;
        }
        if !self.cowbell.is_empty() {
            score.voiced(
                "cowbell",
                reads,
                Voiced {
                    recipe: kit::Kit::new(kit::TR808),
                    notes: self.cowbell,
                    pitch: None,
                    levels: vec![],
                },
                out(-3.0, 1.0)?,
            )?;
        }
        if !self.saws.is_empty() {
            score.voiced(
                "supersaws",
                reads,
                Voiced {
                    recipe: Supersaws::new(band::SUPERSAW_PAD),
                    notes: self.saws,
                    pitch: None,
                    levels: vec![],
                },
                out(-7.0, 1.8)?,
            )?;
        }
        if !self.pad.is_empty() {
            score.pads(
                "sevenths",
                reads,
                Pads {
                    setting: pad::Setting {
                        amp: pad::adsr(0.04, 0.2, 0.65, 0.24),
                        ..pad::WARM.pad
                    },
                    notes: self.pad,
                    out: out(-9.0, 1.45)?,
                },
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sec {
    Intro,
    Verse,
    Breakdown,
    Return,
}

impl Sec {
    fn name(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Verse => "verse",
            Self::Breakdown => "breakdown",
            Self::Return => "return",
        }
    }
}

/// Write a trap arrangement from independently redrawable takes.
pub fn trap(takes: &Takes<TrapGroup>, s: &TrapSettings) -> Result<Score<TrapGroup>, Refused> {
    use TrapGroup::{Bass, Drums, Form, Harmony, Mix};
    let style = s.style;
    let (lo, hi) = style.bpm();
    let bpm = takes.range(D::Tempo, 0, lo, hi).round();
    let key = takes.range(D::Key, 0, 30.0, 35.0) as i32;
    let bars = *takes.pick(D::Length, 0, &[(4i64, 2), (8, 1)])?;
    let form = sections(&[
        (Sec::Intro, Q::bars(2)),
        (Sec::Verse, Q::bars(bars)),
        (Sec::Breakdown, Q::bars(2)),
        (Sec::Return, Q::bars(4)),
    ])?;
    let end = form.last().map_or(Q::ZERO, |sec| sec.span.to());
    let mut score = Score::new(
        Chart {
            key,
            bpm: Bpm::whole(bpm as u32)?,
            end,
            sections: form
                .iter()
                .map(|s| Section {
                    name: s.kind.name(),
                    span: s.span,
                })
                .collect(),
            desk: Desk {
                master: MasterSettings::BAND,
                space: Space {
                    decay: takes.range(D::Room, 0, 1.1, 2.0) as f32,
                    echo: (45.0 / bpm) as f32,
                    feedback: 0.22,
                    ..Space::default()
                },
                room_low_cut: Some(300.0),
                echo_return: Line::new(),
                room_return: Line::new(),
                room_decay: Line::new(),
                level: Line::new(),
            },
        },
        &[Form, Harmony, Mix],
    );
    let mut kit = Vec::new();
    let mut sub = Vec::new();
    let mut hook = Hook::default();
    let mut filter = Line::new();
    let mut send = Line::new();
    send.to(Q::ZERO, -80.0)?;
    let edge = Q::ratio::<1, 128>();
    let flip = takes.chance(D::Pocket, 0, 0.5);
    for sec in &form {
        let exposed = matches!(sec.kind, Sec::Intro | Sec::Breakdown);
        let reply = sec.kind == Sec::Return;
        if exposed {
            filter.ramp(
                sec,
                if sec.kind == Sec::Intro {
                    430.0
                } else {
                    1500.0
                },
                6900.0,
                edge,
            )?;
            let fill = sec.span.to().minus(Q::sixteenths(4))?;
            send.to(fill.minus(edge)?, -80.0)?;
            send.to(fill, -10.0)?;
            send.to(sec.span.to(), -80.0)?;
            for (j, drum) in [(0, Drum::Snare), (2, Drum::Ghost), (3, Drum::Snare)] {
                kit.push(hit(
                    fill.plus(Q::sixteenths(j))?,
                    drum,
                    0.52 + 0.12 * j as f64,
                    j as f32,
                )?);
            }
        } else {
            filter.hold(sec, 7600.0, edge)?;
        }
        for b in 0..sec.len()?.floor() {
            let bar = sec.span.from().floor() + b;
            let root = key + style.root(b);
            let answer = if b % 2 == 0 {
                3
            } else {
                *takes.pick(D::Answer, i64::from(reply), &[(5i32, 1), (10, 1), (12, 1)])?
            };
            hook.write(style, Q::bars(bar), b, root, answer, exposed)?;
            if exposed {
                continue;
            }
            let at = |i| Q::bars(bar).plus(Q::sixteenths(i));
            let pocket = style.pocket((b % 2 == 1) ^ flip ^ reply);
            for (j, i) in pocket.iter().copied().enumerate() {
                kit.push(hit(
                    at(i)?,
                    Drum::Kick,
                    if j == 0 { 1.0 } else { 0.88 },
                    2.0,
                )?);
                let next = pocket.get(j + 1).copied().unwrap_or(16);
                let len = Q::sixteenths(next - i).minus(Q::ratio::<1, 64>())?;
                let pitch = if j == 1 && (b % 2 == 1 || style == Style::UkDrill) {
                    root + 7
                } else {
                    root
                };
                let mut n = note(at(i)?, len, Tone::at(pitch as f32), 0.94)?;
                // Each slide lives on a single held voice, with time on
                // both the source and destination pitch and no new attack.
                if (style == Style::UkDrill && j == 1)
                    || (j == 2 && takes.chance(D::Slide, bar, s.slides.get()))
                {
                    let by = if j == 1 {
                        -7.0
                    } else if b % 2 == 0 {
                        12.0
                    } else {
                        7.0
                    };
                    n.v.glide = Some(Glide::new(0.0, by, Q::ratio::<1, 3>(), Q::ratio::<5, 6>())?);
                }
                sub.push(n);
            }
            kit.push(hit(at(8)?, Drum::Snare, 1.0, -1.0)?);
            kit.push(hit(at(8)?, Drum::Clap, 0.87, 0.0)?);
            if style == Style::UkDrill {
                kit.push(hit(at(14)?, Drum::Snare, 0.84, 2.0)?);
            }
            hats(takes, s, bar, reply, &mut kit)?;
            if b + 1 == sec.len()?.floor() {
                for i in [13, 15] {
                    kit.push(hit(at(i)?, Drum::Ghost, 0.6, 3.0)?);
                }
            }
        }
    }
    kit.sort_by_key(|n| n.at);
    let group = |level| {
        GroupStrip::plain(Track {
            level,
            ..Track::PLAIN
        })
    };
    let by = score.kit(
        "kit",
        &[Form, Drums],
        Kit {
            preset: if matches!(style, Style::Rage | Style::UkDrill) {
                kit::TR909
            } else {
                kit::TR808
            },
            notes: kit,
            groups: KitStrips {
                kick: GroupStrip::plain(Track {
                    level: -2.0,
                    crossover: 150.0,
                    bell: Some(Bell {
                        hz: 95.0,
                        q: 1.0,
                        db: 1.5,
                    }),
                    ..Track::LOW
                }),
                snare: GroupStrip {
                    track: Track {
                        level: -2.0,
                        room: Some(-18.0),
                        bell: Some(Bell {
                            hz: 2200.0,
                            q: 1.1,
                            db: 2.0,
                        }),
                        ..Track::PLAIN
                    },
                    rides: vec![(Bus::Echo, send)],
                },
                hands: group(-4.0),
                hats: group(-9.0),
                cymbals: group(-7.0),
                toms: group(-5.0),
            },
        },
    )?;
    let mut low = Strip::plain(Track {
        level: -1.0,
        width: 0.0,
        crossover: 150.0,
        ..Track::LOW
    });
    low.lowpass.to(Q::ZERO, 1500.0)?;
    low.pump = Some(Pump {
        by,
        depth: 0.77,
        release: 0.052,
    });
    score.voiced(
        "808",
        &[Form, Harmony, Drums, Bass],
        Voiced {
            recipe: Band::new(band::SUB_808),
            notes: sub,
            pitch: Some(Band::PITCH),
            levels: vec![],
        },
        Out::Strip(low),
    )?;
    hook.add(
        &mut score,
        filter,
        Pump {
            by,
            depth: 0.55,
            release: 0.09,
        },
    )?;
    Ok(score)
}
