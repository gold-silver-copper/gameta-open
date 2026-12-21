//! The adapter's laws, and graphs of real effects through the engine.

use crate::fx::*;
use dsp::{Control, Driven, Frame, Io, Part};
use crate::mixer::{Host, Render, render};
use crate::song::resolved::Binding;
use crate::song::{
    Beat, Curve, EngineFrame, Lfo, Map, Node, NodeId, NodeRef, Note, NoteId, Run, Shape, Song,
    SongBuilder, SongFrame, Source, Tap, Tempo, TempoMap, Wave,
};

const RATE: u32 = 48_000;
/// Frames in one beat at 120 bpm.
const BEAT: i64 = 24_000;

fn map() -> TempoMap {
    TempoMap::anchored(
        RATE,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap()
}

/// `n` frames as beats.
fn frames(n: i64) -> Beat {
    Beat::ratio(n, BEAT as u32).unwrap()
}

/// Noise on two outputs, a function of the engine frame alone (so a part
/// driven directly can be given the same).
fn noise(t: u64, c: usize) -> f32 {
    let mut x =
        t.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (c as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    ((x >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 0.8
}

/// A source of [`noise`] on two outputs, with no state at all.
#[derive(Debug, Clone, PartialEq)]
struct Hiss;
crate::song::kind!(Hiss {
    hit: crate::song::NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 2,
        ..Shape::default()
    },
    make: |_, _| Hissing { sides: 2 },
    playable: |_| true,
});
struct Hissing {
    sides: usize,
}
impl Node for Hissing {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> crate::song::Activity {
        let now = cx.now().0;
        for c in 0..self.sides {
            for (i, o) in cx.output(c).iter_mut().enumerate() {
                *o = noise(now + i as u64, c);
            }
        }
        crate::song::Activity::Advance
    }
}

/// A sine of `hz` on two outputs, held while a note sounds (a bass); without
/// notes (`always`) it always sounds.
#[derive(Debug, Clone, PartialEq)]
struct Tone {
    hz: f32,
    always: bool,
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hit(f32);
crate::song::kind!(Tone {
    hit: Hit,
    ports: {},
    shape: |_| Shape {
        audio_out: 2,
        ..Shape::default()
    },
    make: |t, p| ToneNode {
        inc: t.hz / p.rate as f32,
        always: t.always,
        on: 0,
        level: 0.0
    },
    playable: |h| h.0.is_finite(),
});
struct ToneNode {
    inc: f32,
    always: bool,
    on: u32,
    level: f32,
}
impl Node for ToneNode {
    fn reset(&mut self) {
        self.on = 0;
        self.level = 0.0;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> crate::song::Activity {
        let now = cx.now().0;
        let n = cx.frames();
        let mut gate = vec![self.always || self.on > 0; n];
        let mut from = 0;
        for e in cx.events() {
            for g in gate.iter_mut().take(e.at as usize).skip(from) {
                *g = self.always || self.on > 0;
            }
            from = e.at as usize;
            match e.what {
                crate::song::What::On { .. } => self.on += 1,
                crate::song::What::Off => self.on = self.on.saturating_sub(1),
                crate::song::What::Onset { .. } => {}
            }
        }
        for g in gate.iter_mut().skip(from) {
            *g = self.always || self.on > 0;
        }
        for c in 0..2 {
            for (i, o) in cx.output(c).iter_mut().enumerate() {
                let t = (now + i as u64) as f32;
                let s = (std::f32::consts::TAU * self.inc * t).sin();
                *o = if gate[i] { 0.5 * s } else { 0.0 };
            }
        }
        if self.always || self.on > 0 {
            crate::song::Activity::Advance
        } else {
            crate::song::Activity::Dormant
        }
    }
}

/// The engine's rendering of `song`, `quanta` quanta, both channels.
fn rendered(song: &Song, quanta: usize) -> (Vec<f32>, Vec<f32>) {
    let out = render(song, quanta * Q, 2).unwrap();
    out.chunks(2).map(|f| (f[0], f[1])).unzip()
}

/// What drives port `p` of the node at index `k` of `song`, frame `t`: the
/// values the engine gives (a curve read on its frame, a composed source
/// made finite and clamped), or its default.
fn value_at(song: &Song, k: usize, p: usize, spec: &crate::song::PortSpec, t: u64) -> f32 {
    match song.binds().get(k).and_then(|b| b.get(p)) {
        Some(Binding::Curve(c)) => crate::song::Value::of(c, t as i64, 1).at(0),
        Some(Binding::Expr(e)) => {
            let v = e.at(t, &[]);
            if v.is_finite() {
                v.clamp(f64::from(spec.lo), f64::from(spec.hi)) as f32
            } else {
                spec.default
            }
        }
        _ => spec.default,
    }
}

/// The part of node `k` of `song` driven directly over the same noise, a
/// quantum at a time, with the values the engine gives its ports: what the
/// node must render, bit for bit.
fn direct<R: Effect>(song: &Song, k: usize, quanta: usize) -> (Vec<f32>, Vec<f32>) {
    type P<R> = <R as Effect>::Part;
    let mut d = Driven::new(R::build(RATE as f32));
    let specs = <Fx<R> as crate::song::Kind>::PORTS;
    let (mut l, mut r) = (Vec::new(), Vec::new());
    for q in 0..quanta {
        let t0 = (q * Q) as u64;
        let mut frames: Vec<<P<R> as Part>::Frame> = (0..Q)
            .map(|i| <P<R> as Part>::Frame::from_fn(|c| noise(t0 + i as u64, c)))
            .collect();
        let signals: Vec<Vec<f32>> = specs
            .iter()
            .enumerate()
            .map(|(p, spec)| {
                (0..Q as u64)
                    .map(|i| value_at(song, k, p, spec, t0 + i))
                    .collect()
            })
            .collect();
        let controls: Vec<Control<'_>> = specs
            .iter()
            .zip(&signals)
            .map(|(spec, s)| match spec.rate {
                crate::song::Rate::Block => Control::Constant(s[0]),
                crate::song::Rate::Audio => Control::Signal(s),
            })
            .collect();
        d.process(t0, Io::new(&mut frames), &controls);
        for f in &frames {
            l.push(f.channel(0));
            r.push(if <P<R> as Part>::Frame::CHANNELS > 1 {
                f.channel(1)
            } else {
                0.0
            });
        }
    }
    (l, r)
}

/// Noise into an effect node to the outputs, the node set up by `edit`; the
/// node is node 2 (index 1).
fn through<R: Effect>(edit: impl FnOnce(&mut SongBuilder, NodeRef<Fx<R>>)) -> Song {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Hiss);
    let fx = s.add_as(NodeId(2), Fx::<R>::new());
    let channels = <<R::Part as Part>::Frame as Frame>::CHANNELS as u16;
    for c in 0..channels {
        s.audio(n, c, fx, c);
        s.output(fx, c, c);
    }
    edit(&mut s, fx);
    s.build().unwrap()
}

/// "A node built from a part renders bit-identically to the part called
/// directly with the same values": constant, a curve at audio rate, an
/// oscillator at audio rate, and a curve at block rate.
#[test]
fn a_node_renders_its_part_bit_for_bit() {
    let quanta = 200;
    let check = |name: &str, song: &Song, d: (Vec<f32>, Vec<f32>)| {
        let (l, r) = rendered(song, quanta);
        assert_eq!(l, d.0, "{name}: left");
        if d.1.iter().any(|v| *v != 0.0) {
            assert_eq!(r, d.1, "{name}: right");
        }
        assert!(l.iter().any(|v| *v != 0.0), "{name}: silent");
    };
    // Constant.
    let song = through::<Drive>(|s, fx| s.bind(fx, Drive::DRIVE, Curve::constant(0.7)));
    check("drive", &song, direct::<Drive>(&song, 1, quanta));
    let song = through::<Echo>(|s, fx| s.bind(fx, Echo::TIME, Curve::constant(0.03)));
    check("echo", &song, direct::<Echo>(&song, 1, quanta));
    // A curve at audio rate, through its breakpoints mid-quantum.
    let song = through::<Filter>(|s, fx| {
        let sweep = Curve::new([
            (frames(100), 200.0),
            (frames(3_333), 9_000.0),
            (frames(9_000), 400.0),
        ]);
        s.bind(fx, Filter::CUTOFF, sweep);
    });
    check("filter", &song, direct::<Filter>(&song, 1, quanta));
    // An oscillator at audio rate.
    let song = through::<Ladder>(|s, fx| {
        let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::ratio(1, 8).unwrap())]);
        s.bind(
            fx,
            Ladder::CUTOFF,
            Source::lfo(lfo, Map::onto(300.0, 6_000.0)),
        );
        s.bind(fx, Ladder::RES, Curve::constant(0.6));
    });
    check("ladder", &song, direct::<Ladder>(&song, 1, quanta));
    // A curve at block rate (the room's decay), taken at each quantum's start.
    let song = through::<Room>(|s, fx| {
        let decay = Curve::new([(frames(0), 6.0), (frames(6_400), 0.4)]);
        s.bind(fx, Room::DECAY, decay);
    });
    check("room", &song, direct::<Room>(&song, 1, quanta));
}

/// A source through a drive and through the drive's dry twin into one sum
/// (the parallel drive bus): the compiler aligns the two by their declared
/// latency and the twin turns as the drive's crossover does, so over the
/// whole band they sum coherently. At no drive the sum is twice the twin's
/// path alone, bit for bit, every frame; a tone at the crossover comes out at
/// twice its level within 0.1 dB (a plain dry path there cancels it); driven,
/// the band under the crossover is twice the source's within half a dB.
#[test]
fn the_compiler_aligns_a_parallel_drive_by_its_declared_latency() {
    /// `source` through the twin, and through a drive of `drive` if any,
    /// into one sum.
    fn bus<K: crate::song::Kind>(source: K, drive: Option<f32>) -> Vec<f32> {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), source);
        let twin = s.add_as(NodeId(4), DriveDry::new());
        let sum = s.add_as(NodeId(3), Utility::new());
        s.bind(twin, DriveDry::CROSSOVER, Curve::constant(150.0));
        s.audio(n, 0, twin, 0);
        s.audio(twin, 0, sum, 0);
        if let Some(drive) = drive {
            let d = s.add_as(NodeId(2), Drive::new());
            s.audio(n, 0, d, 0);
            s.audio(d, 0, sum, 0);
            s.bind(d, Drive::DRIVE, Curve::constant(drive));
            s.bind(d, Drive::CROSSOVER, Curve::constant(150.0));
        }
        s.output(sum, 0, 0);
        let song = s.build().unwrap();
        assert_eq!(song.latency(), dsp::Drive::LATENCY as u64);
        rendered(&song, 1_500).0
    }
    let tone = || Tone {
        hz: 150.0,
        always: true,
    };
    let clean = bus(Hiss, Some(0.0));
    let alone = bus(Hiss, None);
    for (t, (a, b)) in clean.iter().zip(&alone).enumerate() {
        assert_eq!(
            *a,
            2.0 * b,
            "frame {t}: the sum is not twice the twin's path"
        );
    }
    let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    let source: Vec<f32> = (0..clean.len()).map(|t| noise(t as u64, 0)).collect();
    let whole = 20.0 * (rms(&clean[4_800..]) / (2.0 * rms(&source[4_800..]))).log10();
    assert!(
        whole.abs() < 0.1,
        "the sum is {whole} dB off twice the source"
    );
    let at = bus(tone(), Some(0.0));
    let level = goertzel(&at[48_000..96_000], 150.0);
    assert!(
        (20.0 * (level / 1.0).log10()).abs() < 0.1,
        "at the crossover the sum is {level}, not twice the tone's 0.5"
    );
    let driven = bus(Hiss, Some(1.0));
    let mut lp = [dsp::Biquad::lowpass(48_000.0, 60.0, 0.7); 2];
    let mut lq = lp;
    let low = |x: &[f32], f: &mut [dsp::Biquad; 2]| {
        let [a, b] = f;
        let y: Vec<f32> = x.iter().map(|v| b.run(a.run(*v))).collect();
        rms(&y[2_000..])
    };
    let twice: Vec<f32> = source.iter().map(|v| 2.0 * v).collect();
    let (a, b) = (low(&driven, &mut lp), low(&twice, &mut lq));
    assert!((20.0 * (a / b).log10()).abs() < 0.5, "{a} {b}");
}

/// The amplitude of `freq` in `x` at 48 kHz (Goertzel's sum).
fn goertzel(x: &[f32], freq: f32) -> f32 {
    let turn = 2.0 * (std::f64::consts::TAU * f64::from(freq) / 48_000.0).cos();
    let (mut a, mut b) = (0.0f64, 0.0f64);
    for v in x {
        (a, b) = (f64::from(*v) + turn * a - b, a);
    }
    (2.0 * (a * a + b * b - turn * a * b).max(0.0).sqrt() / x.len() as f64) as f32
}

/// A node that goes quiet is skipped by the engine; what it renders is what
/// the part gives run through the silence.
#[test]
fn skipping_a_quiet_node_is_unobservable() {
    // A tone with long gaps into a room, against the room run through them.
    let mut s = SongBuilder::new(map());
    let t = s.add_as(
        NodeId(1),
        Tone {
            hz: 330.0,
            always: false,
        },
    );
    let room = s.add_as(NodeId(2), Room::new());
    s.audio(t, 0, room, 0);
    s.audio(t, 1, room, 1);
    s.output(room, 0, 0);
    s.output(room, 1, 1);
    s.bind(room, Room::DECAY, Curve::constant(0.3));
    for (k, at) in [0i64, 96_000].into_iter().enumerate() {
        s.note(
            t,
            Note::new(frames(at), frames(2_400), Hit(1.0)).id(NoteId(k as u32)),
        );
    }
    let song = s.build().unwrap();
    let (l, _) = rendered(&song, 3_000);
    let mut part = dsp::Reverb::new(48_000.0);
    part.set(&[0.3, 0.3, 0.8, 0.0, 0.5, 200.0, 0.0, 1.0]);
    let inc = 330.0f32 / 48_000.0;
    let tone = |f: u64| {
        let on = f < 2_400 || (96_000..98_400).contains(&f);
        if on {
            0.5 * (std::f32::consts::TAU * inc * f as f32).sin()
        } else {
            0.0
        }
    };
    for (f, y) in l.iter().enumerate() {
        part.clock(f as u64);
        let x = tone(f as u64);
        assert_eq!(part.run([x, x])[0], *y, "frame {f}");
    }
    // A crusher keeps where its holds fall through the silence (its phase
    // is the rate's history, not the clock's): sounding again on a frame
    // off its grid (96,064: a quantum's first, where a skipped node wakes),
    // it holds where it would have, run through.
    let mut s = SongBuilder::new(map());
    let t = s.add_as(
        NodeId(1),
        Tone {
            hz: 330.0,
            always: false,
        },
    );
    let crush = s.add_as(NodeId(2), Crush::new());
    s.bind(crush, Crush::RATE, Curve::constant(8_000.0));
    s.bind(crush, Crush::BITS, Curve::constant(24.0));
    s.audio(t, 0, crush, 0);
    s.output(crush, 0, 0);
    for (k, at) in [0i64, 96_064].into_iter().enumerate() {
        s.note(
            t,
            Note::new(frames(at), frames(2_400), Hit(1.0)).id(NoteId(k as u32)),
        );
    }
    let (l, _) = rendered(&s.build().unwrap(), 3_000);
    let mut part = dsp::Crush::new(48_000.0);
    part.set(&[8_000.0, 24.0]);
    let tone = |f: u64| {
        let on = f < 2_400 || (96_064..98_464).contains(&f);
        if on {
            0.5 * (std::f32::consts::TAU * inc * f as f32).sin()
        } else {
            0.0
        }
    };
    for (f, y) in l.iter().enumerate() {
        part.clock(f as u64);
        let x = tone(f as u64);
        assert_eq!(part.run(x), *y, "crushed, frame {f}");
    }
}

/// The engine's own laws with real nodes in the graph: a no-op swap mid
/// quantum is bit-equal, and any caller buffer size is.
#[test]
fn the_engines_laws_hold_with_real_effects() {
    let song = band();
    let whole = render(&song, 400 * Q, 2).unwrap();
    // A no-op swap, 23 frames into quantum 150.
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    assert_eq!(host.seek_at(&song, EngineFrame(0), SongFrame(0)), Ok(()));
    let mut r = Render::new(engine);
    let mut out = vec![0.0; 400 * Q * 2];
    let (a, b) = out.split_at_mut(150 * Q * 2);
    r.pull(a, 2);
    assert_eq!(
        host.continue_at(&song, EngineFrame(150 * Q as u64 + 23)),
        Ok(())
    );
    r.pull(b, 2);
    assert_eq!(out, whole, "a no-op swap");
    for size in [1usize, 64, 199, 256, 1000] {
        let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
        assert_eq!(host.seek_at(&song, EngineFrame(0), SongFrame(0)), Ok(()));
        let mut r = Render::new(engine);
        let mut out = vec![0.0; 400 * Q * 2];
        for chunk in out.chunks_mut(size * 2) {
            r.pull(chunk, 2);
        }
        assert_eq!(out, whole, "caller buffer {size}");
    }
}

/// A gate set to move at once (attack and release 0) whose threshold steps
/// from the floor to over full scale and back on curve frames 1000 and 3000
/// shuts on frame 1000 exactly (silence from it) and opens on 3000 exactly.
#[test]
fn a_gate_chopped_by_a_step_curve_closes_and_opens_on_its_frames() {
    let song = through::<Gate>(|s, fx| {
        let step = Curve::new([
            (frames(999), -96.0),
            (frames(1_000), 6.0),
            (frames(2_999), 6.0),
            (frames(3_000), -96.0),
        ]);
        s.bind(fx, Gate::THRESHOLD, step);
        s.bind(fx, Gate::HOLD, Curve::constant(0.0));
        s.bind(fx, Gate::ATTACK, Curve::constant(0.0));
        s.bind(fx, Gate::RELEASE, Curve::constant(0.0));
    });
    let (l, _) = rendered(&song, 80);
    let open = |x: &[f32]| {
        x.iter()
            .zip(0u64..)
            .all(|(v, f)| *v == noise(f, 0) || noise(f, 0) == 0.0)
    };
    assert!(open(&l[..1_000]), "open until 1000, the noise as it is");
    assert!(l[999] != 0.0, "open until 1000");
    assert!(l[1_000..3_000].iter().all(|v| *v == 0.0), "shut from 1000");
    assert!(l[3_000] != 0.0, "open on 3000");
}

/// The bass at frame `f`, as `Tone` makes it.
fn bass_at(f: usize) -> f32 {
    let inc = 55.0f32 / 48_000.0;
    0.5 * (std::f32::consts::TAU * inc * f as f32).sin()
}

/// RMS of `x`.
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// The band renders finite; its bass (channel 1, ducked by the kick's onsets,
/// heard the song's latency late, as every output is) is the bass itself
/// until a kick's own frame, and on that frame it is down by the ducker's
/// depth: the envelope starts on the onset, with no lag.
#[test]
fn an_onset_pump_ducks_on_the_kicks_own_frame() {
    let song = band();
    let late = song.latency() as usize;
    assert_eq!(late, dsp::Drive::LATENCY);
    let (l, r) = rendered(&song, 2_000);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    assert!(rms(&l) > 0.01);
    for f in 0..KICKS[0] as usize {
        assert_eq!(r[f + late], bass_at(f), "frame {f}, before any kick");
    }
    for k in KICKS {
        let at = k as usize;
        let want = bass_at(at) * (1.0 - 0.9);
        assert!(
            (r[at + late] - want).abs() < 1e-6,
            "kick at {at}: {} not {want}",
            r[at + late]
        );
    }
}

/// A pad pumped by a follower on the kick, its gain driven through a
/// modulation edge: a hundredth of a second into each kick it is at least
/// 6 dB under where it was just before.
#[test]
fn a_follower_pumps_a_pad_through_a_modulation_edge() {
    let mut s = SongBuilder::new(map());
    let kick = s.add_as(
        NodeId(1),
        Tone {
            hz: 70.0,
            always: false,
        },
    );
    let pad = s.add_as(
        NodeId(2),
        Tone {
            hz: 220.0,
            always: true,
        },
    );
    for (i, k) in KICKS.into_iter().enumerate() {
        s.note(
            kick,
            Note::new(frames(k), frames(3_000), Hit(1.0)).id(NoteId(i as u32)),
        );
    }
    let follow = s.add_as(NodeId(3), Follower::new());
    let pump = s.add_as(NodeId(4), Utility::new());
    s.audio(kick, 0, follow, 0);
    s.audio(kick, 1, follow, 1);
    s.audio(pad, 0, pump, 0);
    s.audio(pad, 1, pump, 1);
    s.modulate(
        follow,
        Tap::Mod(Follower::SIGNAL),
        pump,
        Utility::GAIN,
        Map::onto(0.0, -30.0),
    );
    s.output(pump, 0, 0);
    let (l, _) = rendered(&s.build().unwrap(), 1_300);
    for k in KICKS {
        let at = k as usize;
        let before = rms(&l[at - 960..at]);
        let into = rms(&l[at + 480..at + 1_440]);
        assert!(
            20.0 * (into / before).log10() < -6.0,
            "kick at {at}: {before} then {into}"
        );
    }
}

/// A compressor keyed by the kick through its sidechain inputs presses the
/// pad on its own inputs only while the kick sounds: just before each kick
/// the pad is as loud as it is alone; a hundredth of a second in, at least
/// 12 dB under that.
#[test]
fn a_keyed_compressor_presses_on_its_key_not_its_input() {
    let mut s = SongBuilder::new(map());
    let kick = s.add_as(
        NodeId(1),
        Tone {
            hz: 70.0,
            always: false,
        },
    );
    let pad = s.add_as(
        NodeId(2),
        Tone {
            hz: 220.0,
            always: true,
        },
    );
    for (i, k) in KICKS.into_iter().enumerate() {
        s.note(
            kick,
            Note::new(frames(k), frames(3_000), Hit(1.0)).id(NoteId(i as u32)),
        );
    }
    let comp = s.add_as(NodeId(3), Compressor::keyed());
    s.audio(pad, 0, comp, 0);
    s.audio(pad, 1, comp, 1);
    s.audio(kick, 0, comp, 2);
    s.audio(kick, 1, comp, 3);
    s.bind(comp, Compressor::THRESHOLD, Curve::constant(-30.0));
    s.bind(comp, Compressor::RATIO, Curve::constant(8.0));
    s.bind(comp, Compressor::RELEASE, Curve::constant(0.05));
    s.output(comp, 0, 0);
    s.output(pad, 1, 1);
    let (pressed, alone) = rendered(&s.build().unwrap(), 1_300);
    for k in KICKS {
        let at = k as usize;
        let before = rms(&pressed[at - 960..at]);
        assert!(
            (before / rms(&alone[at - 960..at]) - 1.0).abs() < 1e-3,
            "kick at {at}: pressed before it, {before}"
        );
        let into = rms(&pressed[at + 480..at + 1_440]);
        assert!(
            20.0 * (into / before).log10() < -12.0,
            "kick at {at}: {before} then {into}"
        );
    }
}

effect!(
    /// A part with a clock that takes onsets: a ducker into a chorus.
    DuckedChorus = dsp::Series<dsp::Ducker, dsp::Chorus>, Effect,
    |rate| dsp::Series(dsp::Ducker::new(rate), dsp::Chorus::new(rate))
);

/// A node whose slices onsets cut renders, bit for bit, its part run
/// straight through a frame at a time with each onset on its own frame:
/// every slice is clocked at its own first frame.
#[test]
fn onsets_cut_a_clocked_part_on_their_own_frames() {
    let mut s = SongBuilder::new(map());
    let kick = s.add_as(
        NodeId(1),
        Tone {
            hz: 70.0,
            always: false,
        },
    );
    for (i, k) in KICKS.into_iter().enumerate() {
        s.note(
            kick,
            Note::new(frames(k), frames(3_000), Hit(1.0)).id(NoteId(i as u32)),
        );
    }
    let n = s.add_as(NodeId(2), Hiss);
    let fx = s.add_as(NodeId(3), DuckedChorus::new());
    s.audio(n, 0, fx, 0);
    s.audio(n, 1, fx, 1);
    s.onsets(kick, fx, |_: &Hit| true);
    s.output(fx, 0, 0);
    s.output(fx, 1, 1);
    let quanta = 1_250;
    let (l, r) = rendered(&s.build().unwrap(), quanta);
    let mut part = <DuckedChorus as Effect>::build(RATE as f32);
    part.set(&<DuckedChorus as Effect>::Part::PARAMS.defaults());
    part.clock(0);
    let (mut dl, mut dr) = (Vec::new(), Vec::new());
    for t in 0..(quanta * Q) as u64 {
        if KICKS.contains(&(t as i64)) {
            part.onset(1.0);
        }
        let [a, b] = part.run([noise(t, 0), noise(t, 1)]);
        dl.push(a);
        dr.push(b);
    }
    assert_eq!(l, dl, "left");
    assert_eq!(r, dr, "right");
}

/// An echo throw: a send that opens for 3000 frames from frame 12000 into a
/// feedback echo of 0.1875 s. Nothing comes back before the throw; after
/// it, each repeat comes back a delay later, softer than the last.
#[test]
fn an_echo_throw_repeats_after_its_send_closes() {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Hiss);
    let send = s.add_as(NodeId(2), Utility::new());
    let echo = s.add_as(NodeId(3), Echo::new());
    s.audio(n, 0, send, 0);
    s.audio(n, 1, send, 1);
    s.audio(send, 0, echo, 0);
    s.audio(send, 1, echo, 1);
    let throw = Curve::new([
        (frames(11_999), -96.0),
        (frames(12_000), 0.0),
        (frames(14_999), 0.0),
        (frames(15_000), -96.0),
    ]);
    s.bind(send, Utility::GAIN, throw);
    s.bind(echo, Echo::TIME, Curve::constant(0.1875));
    s.bind(echo, Echo::FEEDBACK, Curve::constant(0.6));
    // (Each side's repeats on its side.)
    s.bind(echo, Echo::PING, Curve::constant(0.0));
    s.output(echo, 0, 0);
    let (l, _) = rendered(&s.build().unwrap(), 1_500);
    let step = 9_000;
    let start = 12_000;
    // Before the first repeat: only what the closed send let through (-96 dB).
    assert!(l[..start + step].iter().all(|v| v.abs() < 1e-4));
    let repeats: Vec<f32> = (1..5)
        .map(|k| rms(&l[start + k * step..start + k * step + 3_000]))
        .collect();
    assert!(repeats[0] > 0.05, "{repeats:?}");
    assert!(repeats.windows(2).all(|w| w[1] < w[0]), "{repeats:?}");

    // The same throw through a desk, heard at its returns: ridden on a strip
    // with no echo send, the desk makes one, into the echo and nowhere else;
    // a level the track gave the send gives way to the ride; the echo's
    // return ridden shut lets none of it back.
    let thrown = |echo: Option<f32>, shut: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add(Hiss);
        let space = crate::fx::desk::Space {
            echo: 0.1875,
            feedback: 0.6,
            ..crate::fx::desk::Space::default()
        };
        let mut desk = crate::fx::desk::Desk::new(&mut s, space);
        let track = crate::fx::desk::Track {
            echo,
            ..crate::fx::desk::Track::PLAIN
        };
        let mut strip = desk.track(&mut s, n.pair(), track);
        let throw = Curve::steps(
            crate::song::Edge::After(frames(1)),
            [
                (Beat::ZERO, -96.0),
                (frames(12_000), 0.0),
                (frames(15_000), -96.0),
            ],
        );
        let echo = crate::fx::desk::Bus::Echo;
        assert_eq!(desk.ride_send(&mut s, &mut strip, echo, throw), Ok(()));
        // (A second ride of the same send is refused, in words.)
        let again = desk.ride_send(&mut s, &mut strip, echo, Curve::constant(0.0));
        assert_eq!(
            again,
            Err(crate::fx::desk::Ridden::Send(echo, strip.fader().id()))
        );
        if shut {
            let none = Curve::constant(-96.0);
            assert_eq!(desk.ride_return(&mut s, echo, none), Ok(()));
            let again = desk.ride_return(&mut s, echo, Curve::constant(0.0));
            assert_eq!(again, Err(crate::fx::desk::Ridden::Return(echo)));
        }
        s.output(desk.back(crate::fx::desk::Bus::Echo), 0, 2);
        s.output(desk.back(crate::fx::desk::Bus::Room), 0, 3);
        let out = render(&s.build().unwrap(), 1_500 * Q, 4).unwrap();
        let (echo, room): (Vec<f32>, Vec<f32>) = out.chunks(4).map(|f| (f[2], f[3])).unzip();
        (echo, room)
    };
    // Stages inserted on the mix bus are what the master hears, in series,
    // each wired as it is put in: folded to the middle there, then closed
    // down to 1 kHz, a strip and a return in it, the master's two sides are
    // one and its highs gone (in parallel, the unfolded, open mix would
    // still be there); without them, apart and open.
    let folded = |fold: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add(Hiss);
        let mut desk = crate::fx::desk::Desk::new(&mut s, crate::fx::desk::Space::default());
        let track = crate::fx::desk::Track {
            room: Some(0.0),
            ..crate::fx::desk::Track::PLAIN
        };
        desk.track(&mut s, n.pair(), track);
        if fold {
            let pan = s.add(Utility::new());
            s.bind(pan, Utility::MONO, Curve::constant(1.0));
            desk.insert(&mut s, pan);
            let shut = s.add(Both::<Filter>::new());
            s.bind(shut, Both::port(Filter::CUTOFF), Curve::constant(1_000.0));
            desk.insert(&mut s, shut);
        }
        rendered(&s.build().unwrap(), 300)
    };
    let highs = |x: &[f32]| {
        let mut high = dsp::Biquad::highpass(RATE as f32, 6_000.0, 0.7);
        dsp::measure::rms(&x.iter().map(|v| high.run(*v)).collect::<Vec<f32>>())
    };
    let (open, shut) = (highs(&folded(false).0), highs(&folded(true).0));
    assert!(
        shut < 0.1 * open,
        "in series, closed down: {shut} of {open}"
    );
    let apart = |(l, r): (Vec<f32>, Vec<f32>)| {
        let most = l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let off = l
            .iter()
            .zip(&r)
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        (most, off)
    };
    // (One by the rounding of each side's fold: under a hundred-thousandth.)
    let (most, off) = apart(folded(true));
    assert!(
        most > 0.0 && off < 1e-5 * most,
        "folded on the bus: {off} of {most}"
    );
    let (most, off) = apart(folded(false));
    assert!(off > 0.1 * most, "apart without it: {off} of {most}");
    for echo in [None, Some(0.0)] {
        let (back, room) = thrown(echo, false);
        assert!(room.iter().all(|v| *v == 0.0), "{echo:?}: into the room");
        assert!(
            back[..start].iter().all(|v| v.abs() < 1e-4),
            "{echo:?}: before the throw"
        );
        assert!(
            rms(&back[start..start + 2 * step]) > 0.05,
            "{echo:?}: no repeats"
        );
        let (shut, _) = thrown(echo, true);
        assert!(rms(&shut) < 1e-4, "{echo:?}: through a shut return");
    }
}

/// A room whose decay a curve moves at block rate: after the decay drops
/// from 6 s to 0.3 s, half a second on its tail is at least 20 dB under the
/// tail of a room left at 6 s. The same through a desk: the burst a ride on
/// a strip's room send (made by the ride), the drop a ride on the desk's
/// decay, heard at the room's return.
#[test]
fn a_rooms_decay_moves_at_block_rate() {
    let burst = || Curve::new([(frames(4_799), 0.0), (frames(4_800), -96.0)]);
    let decay = |drop: bool| {
        if drop {
            Curve::new([(frames(23_999), 6.0), (frames(24_000), 0.3)])
        } else {
            Curve::constant(6.0)
        }
    };
    let desk = |drop: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add(Hiss);
        let mut desk = crate::fx::desk::Desk::new(&mut s, crate::fx::desk::Space::default());
        let mut strip = desk.track(&mut s, n.pair(), crate::fx::desk::Track::PLAIN);
        let room = crate::fx::desk::Bus::Room;
        assert_eq!(desk.ride_send(&mut s, &mut strip, room, burst()), Ok(()));
        assert_eq!(desk.ride_decay(&mut s, decay(drop)), Ok(()));
        let again = desk.ride_decay(&mut s, decay(drop));
        assert_eq!(again, Err(crate::fx::desk::Ridden::Decay));
        s.output(desk.back(crate::fx::desk::Bus::Room), 0, 2);
        let out = render(&s.build().unwrap(), 1_000 * Q, 4).unwrap();
        out.chunks(4).map(|f| f[2]).collect::<Vec<f32>>()
    };
    let room = |drop: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), Hiss);
        let send = s.add_as(NodeId(2), Utility::new());
        let room = s.add_as(NodeId(3), Room::new());
        s.audio(n, 0, send, 0);
        s.audio(n, 1, send, 1);
        s.audio(send, 0, room, 0);
        s.audio(send, 1, room, 1);
        s.bind(send, Utility::GAIN, burst());
        s.bind(room, Room::DECAY, decay(drop));
        s.output(room, 0, 0);
        rendered(&s.build().unwrap(), 1_000).0
    };
    for (path, room) in [
        ("a room", &room as &dyn Fn(bool) -> Vec<f32>),
        ("a desk", &desk),
    ] {
        let (moved, held) = (room(true), room(false));
        assert_eq!(
            moved[..24_000],
            held[..24_000],
            "{path}: the same until the change"
        );
        let at = 48_000;
        assert!(rms(&held[at..at + 4_800]) > 1e-4, "{path}: no tail");
        let fell = 20.0 * (rms(&moved[at..at + 4_800]) / rms(&held[at..at + 4_800])).log10();
        assert!(fell < -20.0, "{path}: {fell} dB");
    }
}

/// Kick frames, none on a quantum's first frame (so an onset is seen to
/// reach a part on its own frame, not its slice's).
const KICKS: [i64; 4] = [4_817, 28_833, 52_801, 76_850];

/// The band the graph laws and the listening example share. Channel 1: a
/// sustained bass ducked by the kick's onsets. Channel 0: noise driven in
/// parallel (its dry path through the drive's twin, the compiler aligning
/// the two), a filter swept by an
/// oscillator at audio rate, a gate chopped by a step curve, an echo throw
/// (a send gain curve into a feedback echo whose path is high-passed), a pad
/// pumped by a follower on the kick, and a room whose decay moves at block
/// rate.
pub(crate) fn band() -> Song {
    let mut s = SongBuilder::new(map());
    // Sources.
    let kick = s.add_as(
        NodeId(1),
        Tone {
            hz: 70.0,
            always: false,
        },
    );
    let bass = s.add_as(
        NodeId(2),
        Tone {
            hz: 55.0,
            always: true,
        },
    );
    let noise = s.add_as(NodeId(3), Hiss);
    let pad = s.add_as(
        NodeId(4),
        Tone {
            hz: 220.0,
            always: true,
        },
    );
    for (i, k) in KICKS.into_iter().enumerate() {
        s.note(
            kick,
            Note::new(frames(k), frames(3_000), Hit(1.0)).id(NoteId(i as u32)),
        );
    }
    // The pump from onsets.
    let duck = s.add_as(NodeId(10), Ducker::new());
    s.audio(bass, 0, duck, 0);
    s.audio(bass, 1, duck, 1);
    s.onsets(kick, duck, |_: &Hit| true);
    s.bind(duck, Ducker::DEPTH, Curve::constant(0.9));
    s.output(duck, 1, 1);
    // The parallel drive, and the filter swept by an oscillator.
    let drive = s.add_as(NodeId(11), Drive::new());
    let filter = s.add_as(NodeId(12), Filter::new());
    let sum = s.add_as(NodeId(13), Utility::new());
    let dry = s.add_as(NodeId(20), DriveDry::new());
    s.audio(noise, 0, drive, 0);
    s.audio(noise, 0, dry, 0);
    s.audio(drive, 0, sum, 0);
    s.audio(dry, 0, sum, 0);
    s.audio(sum, 0, filter, 0);
    s.bind(drive, Drive::DRIVE, Curve::constant(0.8));
    let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::ratio(1, 2).unwrap())]);
    s.bind(
        filter,
        Filter::CUTOFF,
        Source::lfo(lfo, Map::onto(200.0, 5_000.0)),
    );
    s.bind(sum, Utility::GAIN, Curve::constant(-12.0));
    // The gate, chopped by a step curve.
    let gate = s.add_as(NodeId(14), Gate::new());
    s.audio(filter, 0, gate, 0);
    s.audio(filter, 0, gate, 1);
    let chop: Vec<(Beat, f32)> = (0..16)
        .flat_map(|k| {
            let at = 6_000 * k;
            [
                (frames(at), -96.0),
                (frames(at + 2_999), -96.0),
                (frames(at + 3_000), 6.0),
                (frames(at + 5_999), 6.0),
            ]
        })
        .collect();
    s.bind(gate, Gate::THRESHOLD, Curve::new(chop));
    s.bind(gate, Gate::HOLD, Curve::constant(0.0));
    s.output(gate, 0, 0);
    // The echo throw: a send that opens for a sixteenth.
    let send = s.add_as(NodeId(15), Utility::new());
    let echo = s.add_as(NodeId(16), Echo::new());
    s.audio(gate, 0, send, 0);
    s.audio(gate, 1, send, 1);
    s.audio(send, 0, echo, 0);
    s.audio(send, 1, echo, 1);
    let throw = Curve::new([
        (frames(12_000), -96.0),
        (frames(12_001), 0.0),
        (frames(15_000), 0.0),
        (frames(15_001), -96.0),
    ]);
    s.bind(send, Utility::GAIN, throw);
    s.bind(echo, Echo::TIME, Curve::constant(0.1875));
    s.bind(echo, Echo::FEEDBACK, Curve::constant(0.6));
    s.bind(echo, Echo::LOW, Curve::constant(400.0));
    s.output(echo, 0, 0);
    // The pad pumped by a follower on the kick.
    let follow = s.add_as(NodeId(17), Follower::new());
    let pump = s.add_as(NodeId(18), Utility::new());
    s.audio(kick, 0, follow, 0);
    s.audio(kick, 1, follow, 1);
    s.audio(pad, 0, pump, 0);
    s.audio(pad, 1, pump, 1);
    s.modulate(
        follow,
        Tap::Mod(Follower::SIGNAL),
        pump,
        Utility::GAIN,
        Map::onto(-6.0, -30.0),
    );
    s.output(pump, 0, 0);
    // A room whose decay moves at block rate, on the pad and the echo.
    let room = s.add_as(NodeId(19), Room::new());
    s.audio(pump, 0, room, 0);
    s.audio(echo, 1, room, 1);
    let decay = Curve::new([
        (frames(0), 4.0),
        (frames(48_000), 0.4),
        (frames(72_000), 6.0),
    ]);
    s.bind(room, Room::DECAY, decay);
    s.output(room, 0, 0);
    s.output(room, 1, 0);
    s.build().unwrap()
}

/// A sine of `hz` that starts at phase 0 on each note's start and stops at
/// its end: a voice whose sound moves with the song.
#[derive(Debug, Clone, PartialEq)]
struct Burst {
    hz: f32,
}
crate::song::kind!(Burst {
    hit: Hit,
    ports: {},
    shape: |_| Shape {
        audio_out: 2,
        ..Shape::default()
    },
    make: |b, p| BurstNode {
        inc: b.hz / p.rate as f32,
        phase: None
    },
    playable: |h| h.0.is_finite(),
});
struct BurstNode {
    inc: f32,
    phase: Option<u32>,
}
impl Node for BurstNode {
    fn reset(&mut self) {
        self.phase = None;
    }
    fn run(&mut self, cx: &mut Run<'_>) -> crate::song::Activity {
        let n = cx.frames();
        let mut out = [0.0f32; Q];
        let mut next = 0;
        let events: Vec<(usize, bool)> = cx
            .events()
            .iter()
            .map(|e| (e.at as usize, matches!(e.what, crate::song::What::On { .. })))
            .collect();
        for (i, o) in out.iter_mut().enumerate().take(n) {
            while let Some(&(at, on)) = events.get(next).filter(|e| e.0 == i) {
                self.phase = on.then_some(0);
                let _ = at;
                next += 1;
            }
            if let Some(p) = self.phase.as_mut() {
                *o = 0.5 * (std::f32::consts::TAU * self.inc * *p as f32).sin();
                *p += 1;
            }
        }
        for c in 0..2 {
            for (o, v) in cx.output(c).iter_mut().zip(&out) {
                *o = *v;
            }
        }
        if self.phase.is_some() {
            crate::song::Activity::Advance
        } else {
            crate::song::Activity::Dormant
        }
    }
}

/// "Shifting a song by k frames shifts its output by exactly k", with real
/// effects in the graph whose state follows the song (a drive, a filter on a
/// curve, a gate on a step curve, an echo, a compressor). (A part with a
/// free-running clock, a room's wander or a chorus's sweep, keeps the engine's
/// time: it is the same under any shift of the song only in engine frames.)
#[test]
fn shifting_a_song_with_real_effects_shifts_its_output_by_exactly_k() {
    let song = |shift: u64| {
        let map = TempoMap::anchored(
            RATE,
            (Beat::ZERO, SongFrame(shift)),
            &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
        )
        .unwrap();
        let mut s = SongBuilder::new(map);
        let v = s.add_as(NodeId(1), Burst { hz: 180.0 });
        for (i, at) in [1_000i64, 7_000, 15_000].into_iter().enumerate() {
            s.note(
                v,
                Note::new(frames(at), frames(3_000), Hit(1.0)).id(NoteId(i as u32)),
            );
        }
        let drive = s.add_as(NodeId(2), Drive::new());
        let filter = s.add_as(NodeId(3), Filter::new());
        let gate = s.add_as(NodeId(4), Gate::new());
        let echo = s.add_as(NodeId(5), Echo::new());
        let comp = s.add_as(NodeId(6), Compressor::new());
        s.audio(v, 0, drive, 0);
        s.audio(drive, 0, filter, 0);
        s.audio(filter, 0, gate, 0);
        s.audio(filter, 0, gate, 1);
        s.audio(gate, 0, echo, 0);
        s.audio(gate, 1, echo, 1);
        s.audio(echo, 0, comp, 0);
        s.audio(echo, 1, comp, 1);
        s.output(comp, 0, 0);
        s.output(comp, 1, 1);
        s.bind(drive, Drive::DRIVE, Curve::constant(0.6));
        let sweep = Curve::new([(frames(0), 300.0), (frames(20_000), 6_000.0)]);
        s.bind(filter, Filter::CUTOFF, sweep);
        let chop = Curve::new([
            (frames(8_999), -96.0),
            (frames(9_000), 6.0),
            (frames(11_999), 6.0),
            (frames(12_000), -96.0),
        ]);
        s.bind(gate, Gate::THRESHOLD, chop);
        s.bind(gate, Gate::HOLD, Curve::constant(0.0));
        s.bind(echo, Echo::TIME, Curve::constant(0.05));
        s.build().unwrap()
    };
    let base = rendered(&song(0), 600).0;
    assert!(rms(&base) > 0.01);
    for k in [1usize, 17, 63] {
        let shifted = rendered(&song(k as u64), 600).0;
        assert!(shifted[..k].iter().all(|v| *v == 0.0));
        let d = shifted[k..].iter().zip(&base).position(|(a, b)| a != b);
        assert!(d.is_none(), "k = {k}: first difference at {d:?}");
    }
}

/// A stereo part that latches, at each onset, its audio-rate level and the
/// frame its clock says, and holds them on its two sides (the frame as frames
/// after `ORIGIN`).
impl dsp::Dry for Latch {
    type Twin = dsp::Delayed<Latch>;

    fn twin(&self) -> dsp::Delayed<Latch> {
        dsp::Delayed::default()
    }
}

struct Latch {
    level: f32,
    clock: u64,
    latched: [f32; 2],
}

/// Where the latch counts frames from.
const ORIGIN: u64 = 600;

dsp::params!(Latch {
    LEVEL: Ratio = Audio(0.0, 1.0, 0.0),
});

impl Part for Latch {
    type Frame = [f32; 2];
    const PARAMS: dsp::Table = Latch::TABLE;
    fn set(&mut self, p: &[f32]) {
        self.level = p.first().copied().unwrap_or(0.0);
    }
    fn clock(&mut self, frame: u64) {
        self.clock = frame;
    }
    fn onset(&mut self, _: f32) {
        self.latched = [self.level, self.clock.saturating_sub(ORIGIN) as f32];
    }
    fn run(&mut self, _: [f32; 2]) -> [f32; 2] {
        self.clock += 1;
        self.latched
    }
    fn reset(&mut self) {
        self.latched = [0.0; 2];
    }
    fn quiet(&self) -> bool {
        false
    }
}

effect!(
    /// The node of [`Latch`].
    Latched = Latch, Effect, |_| Latch { level: 0.0, clock: 0, latched: [0.0; 2] };
    LEVEL: Ratio
);

/// An onset on frame 17 of a quantum, with the level stepping to 1 on that
/// frame, reaches the node's part after that frame's clock and value: it
/// latches 1 and frame 17.
#[test]
fn a_nodes_onset_reaches_its_part_after_that_frames_clock_and_values() {
    let mut s = SongBuilder::new(map());
    let kick = s.add_as(
        NodeId(1),
        Tone {
            hz: 70.0,
            always: false,
        },
    );
    let at = 64 * 10 + 17;
    s.note(
        kick,
        Note::new(frames(at), frames(3_000), Hit(1.0)).id(NoteId(0)),
    );
    let latch = s.add_as(NodeId(2), Latched::new());
    s.onsets(kick, latch, |_: &Hit| true);
    s.bind(
        latch,
        Latched::LEVEL,
        Curve::new([(frames(at - 1), 0.0), (frames(at), 1.0)]),
    );
    s.output(latch, 0, 0);
    s.output(latch, 1, 1);
    let (l, r) = rendered(&s.build().unwrap(), 20);
    let at = at as usize;
    assert_eq!((l[at - 1], r[at - 1]), (0.0, 0.0));
    assert_eq!(l[at], 1.0, "the onset heard the frame before's value");
    assert_eq!(
        r[at],
        (at as u64 - ORIGIN) as f32,
        "the onset heard another frame's clock"
    );
}

/// A node's class is the song's: each node of a built song carries the class
/// its kind declares, an effect node its registration's (a voice, a mix stage
/// and an effect here), and a recipe of the same part keyed or not is one
/// node when the part takes no key.
#[test]
fn a_built_song_knows_each_nodes_class() {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Hiss);
    let room = s.add_as(NodeId(2), Room::new());
    let level = s.add_as(NodeId(3), Utility::new());
    s.audio(n, 0, room, 0);
    s.audio(n, 1, room, 1);
    s.audio(room, 0, level, 0);
    s.audio(room, 1, level, 1);
    s.output(level, 0, 0);
    s.output(level, 1, 1);
    let song = s.build().unwrap();
    let classes: Vec<(NodeId, crate::song::Class)> = song
        .graph()
        .nodes
        .iter()
        .map(|n| (n.id, n.shape.class))
        .collect();
    assert_eq!(
        classes,
        [
            (NodeId(1), crate::song::Class::Voice),
            (NodeId(2), crate::song::Class::Effect),
            (NodeId(3), crate::song::Class::Mix),
        ]
    );
    assert_eq!(Room::keyed(), Room::new());
    assert_ne!(Compressor::keyed(), Compressor::new());
}

/// A part that counts its onsets and sounds the count.
impl dsp::Dry for Count {
    type Twin = dsp::Delayed<Count>;

    fn twin(&self) -> dsp::Delayed<Count> {
        dsp::Delayed::default()
    }
}

struct Count {
    n: f32,
}

dsp::params!(Count {});

impl Part for Count {
    type Frame = f32;
    const PARAMS: dsp::Table = Count::TABLE;
    fn set(&mut self, _: &[f32]) {}
    fn onset(&mut self, _: f32) {
        self.n += 1.0;
    }
    fn run(&mut self, _: f32) -> f32 {
        self.n
    }
    fn reset(&mut self) {
        self.n = 0.0;
    }
    fn quiet(&self) -> bool {
        false
    }
}

effect!(
    /// The node of [`Count`].
    Counted = Count,
    Effect,
    |_| Count { n: 0.0 }
);

/// The node delivers every onset, in the engine's order: two notes starting
/// on one frame are two onsets at its part, and 200 notes in one quantum
/// (several on a frame) are 200; nothing is merged or dropped.
#[test]
fn every_onset_reaches_the_part() {
    let mut s = SongBuilder::new(map());
    let kick = s.add_as(
        NodeId(1),
        Tone {
            hz: 70.0,
            always: false,
        },
    );
    for i in 0..2 {
        s.note(
            kick,
            Note::new(frames(100), frames(300), Hit(0.5 + 0.25 * i as f32)).id(NoteId(i)),
        );
    }
    let c = s.add_as(NodeId(2), Counted::new());
    s.onsets(kick, c, |_: &Hit| true);
    s.output(c, 0, 0);
    let (l, _) = rendered(&s.build().unwrap(), 4);
    assert_eq!(l[99], 0.0);
    assert_eq!(l[100], 2.0, "two onsets on one frame came as {}", l[100]);
    let mut s = SongBuilder::new(map());
    let kick = s.add_as(
        NodeId(1),
        Tone {
            hz: 70.0,
            always: false,
        },
    );
    for i in 0..200u32 {
        s.note(
            kick,
            Note::new(frames(128 + i64::from(i % 50)), frames(10), Hit(1.0)).id(NoteId(i)),
        );
    }
    let c = s.add_as(NodeId(2), Counted::new());
    s.onsets(kick, c, |_: &Hit| true);
    s.output(c, 0, 0);
    let (l, _) = rendered(&s.build().unwrap(), 4);
    assert_eq!(
        l[191], 200.0,
        "200 onsets in one quantum came as {}",
        l[191]
    );
}

/// Sound on frames 0..64 and 128..320, silence between.
#[derive(Debug, Clone, PartialEq)]
struct Bursts;
crate::song::kind!(Bursts {
    hit: crate::song::NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_out: 2,
        ..Shape::default()
    },
    make: |_, _| BurstsNode,
    playable: |_| true,
});
struct BurstsNode;
impl Node for BurstsNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> crate::song::Activity {
        let now = cx.now().0;
        for c in 0..2 {
            for (i, o) in cx.output(c).iter_mut().enumerate() {
                *o = sounding(now + i as u64);
            }
        }
        crate::song::Activity::Advance
    }
}

fn sounding(t: u64) -> f32 {
    if t < 64 || (128..320).contains(&t) {
        0.5
    } else {
        0.0
    }
}

/// A keyed compressor node with its key silent and sound coming through, its
/// make-up stepping to 12 dB on frame 128 after a quantum of silence, is its
/// part run on every frame, bit for bit: it is not quiet while sound comes
/// through, so skipping it when it is changes nothing.
#[test]
fn a_keyed_compressor_node_is_its_part_unskipped() {
    let mut s = SongBuilder::new(map());
    let b = s.add_as(NodeId(1), Bursts);
    let comp = s.add_as(NodeId(2), Compressor::keyed());
    s.audio(b, 0, comp, 0);
    s.audio(b, 1, comp, 1);
    s.output(comp, 0, 0);
    s.bind(
        comp,
        Compressor::MAKEUP,
        Curve::new([(frames(127), 0.0), (frames(128), 12.0)]),
    );
    let (l, _) = rendered(&s.build().unwrap(), 6);
    let mut d = Driven::new(dsp::Compressor::new(48_000.0));
    let table = dsp::Compressor::TABLE;
    let mut direct = Vec::new();
    for q in 0..6u64 {
        let mut x: Vec<[f32; 2]> = (0..64).map(|i| [sounding(q * 64 + i); 2]).collect();
        let keys = vec![[0.0f32; 2]; 64];
        let makeup: Vec<f32> = (0..64)
            .map(|i| if q * 64 + i < 128 { 0.0 } else { 12.0 })
            .collect();
        let mut c: Vec<Control<'_>> = table
            .slice()
            .iter()
            .map(|p| Control::Constant(p.default))
            .collect();
        c[5] = Control::Signal(&makeup);
        let io = Io {
            frames: &mut x,
            key: Some(&keys),
            signal: None,
            onsets: std::iter::empty(),
        };
        d.process(q * 64, io, &c);
        direct.extend(x.iter().map(|f| f[0]));
    }
    assert_eq!(l[..384], direct[..], "the node is not its part unskipped");
}

/// Hiss through an echo whose time an oscillator moves, and through a send
/// into a room, both summed out: an effect graph to make dry.
fn effected() -> (SongBuilder, NodeRef<Fx<Echo>>) {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Hiss);
    let echo = s.add_as(NodeId(2), Echo::new());
    let send = s.add_as(NodeId(3), Send::new());
    let room = s.add_as(NodeId(4), Room::new());
    let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::ratio(1, 2).unwrap())]);
    s.bind(echo, Echo::TIME, Source::lfo(lfo, Map::onto(0.05, 0.2)));
    s.bind(send, Send::GAIN, Curve::constant(-6.0));
    for c in 0..2 {
        s.audio(n, c, send, c);
        s.audio(send, c, room, c);
        s.output(room, c, c);
    }
    s.audio(n, 0, echo, 0);
    s.output(echo, 0, 0);
    (s, echo)
}

/// A song made dry is the song written without its effects: the echo is
/// what goes into it, the send sends nothing, so the room returns silence;
/// what is left is the hiss on the left, alone, bit for bit.
#[test]
fn a_dry_song_is_the_song_without_its_effects() {
    let wet = effected().0.build().unwrap();
    let dry = wet.dry().unwrap();
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Hiss);
    s.output(n, 0, 0);
    // (The right side: nothing, as the room returns nothing.)
    let by_hand = s.build().unwrap();
    let (l, r) = rendered(&dry, 300);
    let (hl, _) = rendered(&by_hand, 300);
    assert_eq!(l, hl);
    assert!(r.iter().all(|v| *v == 0.0), "the room returns nothing");
    assert_ne!(rendered(&wet, 300).0, hl, "wet, the effects are heard");

    // A placement a dry song drops (a balance on a utility, marked): a mono
    // take put on one side, then crushed and closed down on both sides as
    // one, is wet the take on that side alone, crushed and closed down as
    // the mono kinds do it, on either side; dry, the take in the middle as
    // it came. Inside a feedback loop too (a mix stage is never muted on a
    // cycle): dry, it is in the middle, not silent.
    let take = |side: Option<f32>, looped: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add(Hiss);
        if let Some(side) = side {
            let pan = s.add(Utility::new());
            s.bind(pan, Utility::BALANCE, Curve::constant(side));
            s.drop_bound_dry(pan, Utility::BALANCE);
            let crush = s.add(Both::<Crush>::new());
            s.bind(crush, Both::port(Crush::RATE), Curve::constant(6_000.0));
            s.bind(crush, Both::port(Crush::BITS), Curve::constant(6.0));
            let shut = s.add(Both::<Filter>::new());
            s.bind(shut, Both::port(Filter::CUTOFF), Curve::constant(2_000.0));
            for c in 0..2 {
                s.audio(n, 0, pan, c);
                s.audio(pan, c, crush, c);
                s.audio(crush, c, shut, c);
                s.output(shut, c, c);
            }
            if looped {
                let back = s.add(crate::song::Delay { frames: 300 });
                let quiet = s.add(Utility::new());
                s.bind(quiet, Utility::GAIN, Curve::constant(-30.0));
                s.audio(pan, 0, back, 0);
                s.audio(back, 0, quiet, 0);
                s.audio(quiet, 0, pan, 0);
                s.audio(quiet, 0, pan, 1);
            }
        } else {
            let crush = s.add(Crush::new());
            s.bind(crush, Crush::RATE, Curve::constant(6_000.0));
            s.bind(crush, Crush::BITS, Curve::constant(6.0));
            let shut = s.add(Filter::new());
            s.bind(shut, Filter::CUTOFF, Curve::constant(2_000.0));
            s.audio(n, 0, crush, 0);
            s.audio(crush, 0, shut, 0);
            s.output(shut, 0, 0);
        }
        s.build().unwrap()
    };
    let mono = rendered(&take(None, false), 300).0;
    for (side, kept) in [(-1.0, 0), (1.0, 1)] {
        let placed = take(Some(side), false);
        let (l, r) = rendered(&placed, 300);
        let (heard, silent) = if kept == 0 { (l, r) } else { (r, l) };
        assert!(silent.iter().all(|v| *v == 0.0), "placed at {side}");
        assert_eq!(heard, mono, "each side as the mono kinds, at {side}");
        let (l, r) = rendered(&placed.dry().unwrap(), 300);
        assert!(l.iter().any(|v| *v != 0.0));
        assert_eq!(l, r, "dry, in the middle");
        assert_eq!(l, rendered(&by_hand, 300).0, "dry, as it came");
    }
    // A mono kind on both sides is that kind on each side: two different
    // sides through a crusher whose rate is swept, each the mono crusher
    // swept alike on that side alone.
    let sweep = || Curve::new([(frames(0), 20_000.0), (frames(19_200), 900.0)]);
    let both = {
        let mut s = SongBuilder::new(map());
        let n = s.add(Hiss);
        let crush = s.add(Both::<Crush>::new());
        s.bind(crush, Both::port(Crush::RATE), sweep());
        for c in 0..2 {
            s.audio(n, c, crush, c);
            s.output(crush, c, c);
        }
        rendered(&s.build().unwrap(), 300)
    };
    assert_ne!(both.0, both.1, "two different sides");
    for c in 0..2u16 {
        let mut s = SongBuilder::new(map());
        let n = s.add(Hiss);
        let crush = s.add(Crush::new());
        s.bind(crush, Crush::RATE, sweep());
        s.audio(n, c, crush, 0);
        s.output(crush, 0, 0);
        let (one, _) = rendered(&s.build().unwrap(), 300);
        let side = if c == 0 { &both.0 } else { &both.1 };
        assert_eq!(side, &one, "side {c} as the mono crusher");
    }
    let (l, r) = rendered(&take(Some(-1.0), true).dry().unwrap(), 300);
    assert!(
        l.iter().any(|v| *v != 0.0) && l == r,
        "in a loop, dry, in the middle"
    );
    // A mark goes with its node: a placement dropped dry on a node taken
    // out does not reach the node put in its place under the same name
    // (that one's balance is the writing's, kept dry).
    let placed = |mark: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), Hiss);
        let u = s.add_as(NodeId(7), Utility::new());
        s.bind(u, Utility::BALANCE, Curve::constant(-1.0));
        if mark {
            s.drop_bound_dry(u, Utility::BALANCE);
        }
        s.audio(n, 0, u, 0);
        s.audio(n, 0, u, 1);
        s.output(u, 0, 0);
        s.output(u, 1, 1);
        (s, n, u)
    };
    let (s, n, u) = placed(true);
    let mut e = s.build().unwrap().edit();
    e.remove_node(u);
    let v = e.add_as(NodeId(7), Utility::new());
    e.bind(v, Utility::BALANCE, Curve::constant(-1.0));
    e.audio(n, 0, v, 0);
    e.audio(n, 0, v, 1);
    e.output(v, 0, 0);
    e.output(v, 1, 1);
    let (_, right) = rendered(&e.build().unwrap().dry().unwrap(), 300);
    assert!(
        right.iter().all(|v| *v == 0.0),
        "the old node's mark on its successor"
    );
    let (_, right) = rendered(&placed(true).0.build().unwrap().dry().unwrap(), 300);
    assert!(right.iter().any(|v| *v != 0.0), "its own mark, dry");
    // A port marked both to keep and to drop is refused.
    let mut s = SongBuilder::new(map());
    let u = s.add(Utility::new());
    s.output(u, 0, 0);
    s.keep_bound_dry(u, Utility::GAIN);
    s.drop_bound_dry(u, Utility::GAIN);
    assert_eq!(
        s.build().err(),
        Some(crate::song::BuildError::DryTwice {
            node: u.id(),
            port: Utility::GAIN.index(),
            name: "GAIN",
        })
    );
}

/// An effect on a cycle (an echo fed back to itself through the graph's own
/// delay) is muted in a dry song, so the song builds with no cycle left
/// without a delay and renders, silent where the echo was.
#[test]
fn a_dry_song_with_an_effect_on_a_cycle_builds_and_renders() {
    let (mut s, echo) = effected();
    let back = s.add_as(NodeId(5), crate::song::Delay { frames: 300 });
    s.audio(echo, 0, back, 0);
    s.audio(back, 0, echo, 0);
    let wet = s.build().unwrap();
    let dry = wet.dry().unwrap();
    let (l, r) = rendered(&dry, 300);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    assert!(
        l.iter().chain(&r).all(|v| *v == 0.0),
        "the echo muted, the room silent"
    );
    assert!(rendered(&wet, 300).0.iter().any(|v| *v != 0.0));
}

/// Mix stages are kept in a dry song, with what drives them: a width moved by
/// an oscillator and a drive's dry twin beside it sound the same dry and wet.
#[test]
fn a_dry_song_keeps_its_mix_stages_and_dry_twins() {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Hiss);
    let width = s.add_as(NodeId(2), Width::new());
    let twin = s.add_as(NodeId(3), StereoDriveDry::new());
    let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::ratio(1, 2).unwrap())]);
    s.bind(width, Width::WIDTH, Source::lfo(lfo, Map::onto(0.0, 2.0)));
    for c in 0..2 {
        s.audio(n, c, width, c);
        s.audio(width, c, twin, c);
        s.output(twin, c, c);
    }
    let wet = s.build().unwrap();
    let dry = wet.dry().unwrap();
    assert_eq!(rendered(&dry, 300), rendered(&wet, 300));

    // A track's width through the desk: at 0 its side above the low-mono
    // corner is gone; as it comes (1), there.
    let side_above = |width: f32| {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), Hiss);
        let desk = crate::fx::desk::Desk::new(&mut s, crate::fx::desk::Space::default());
        let track = crate::fx::desk::Track {
            width,
            ..crate::fx::desk::Track::PLAIN
        };
        desk.track(&mut s, n.pair(), track);
        let (l, r) = rendered(&s.build().unwrap(), 300);
        let mut high = dsp::Biquad::highpass(RATE as f32, 400.0, 0.7);
        let side: Vec<f32> = (l.iter().zip(&r)).map(|(a, b)| high.run(a - b)).collect();
        dsp::measure::rms(side.get(4_800..).unwrap_or(&[]))
    };
    let (narrow, plain) = (side_above(0.0), side_above(1.0));
    assert!(narrow < 0.01 * plain, "width 0: {narrow} of {plain} left");

    // The desk's drive bus made dry is the drive's twin, once: noise across
    // its crossover through the bus, against the same through one twin.
    let through = |bus: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), Hiss);
        let desk = crate::fx::desk::Desk::new(&mut s, crate::fx::desk::Space::default());
        let out = if bus {
            let crossover = 300.0;
            let b = desk.drive_bus(
                &mut s,
                n.pair(),
                crate::fx::desk::DriveBus {
                    drive: 1.0,
                    crossover,
                },
            );
            s.output_pair(b, [0, 1]);
            s.build().unwrap().dry().unwrap()
        } else {
            let twin = s.add_as(NodeId(30), StereoDriveDry::new());
            s.bind(twin, StereoDriveDry::CROSSOVER, Curve::constant(300.0));
            for c in 0..2 {
                s.audio(n, c, twin, c);
                s.output(twin, c, c);
            }
            s.build().unwrap()
        };
        rendered(&out, 300)
    };
    let ((bl, br), (tl, tr)) = (through(true), through(false));
    let off = (bl.iter().zip(&tl).chain(br.iter().zip(&tr)))
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(off < 1e-5, "the dry bus is not its twin: {off}");
}

#[test]
fn the_desk_patches_an_insert_between_width_and_the_shared_fader() {
    use crate::fx::desk::{Bus, Desk, Space, Track};
    use crate::song::resolved::Target;

    let mut s = SongBuilder::new(map());
    let source = s.add(Hiss);
    let desk = Desk::new(&mut s, Space::default());
    let track = Track {
        room: Some(-10.0),
        echo: Some(-12.0),
        ..Track::LOW
    };
    let drive = s.add(StereoDrive::new());
    let cut = s.add(HighPass::new());
    s.chain(drive.pair(), cut);
    let insert = desk.strip(
        &mut s,
        source.pair(),
        track,
        Some((drive.pair(), cut.pair())),
    );
    let plain = desk.track(&mut s, source.pair(), track);
    let song = s.build().unwrap();
    let graph = song.graph();
    let index = |id| graph.nodes.iter().position(|n| n.id == id).unwrap();
    let linked = |from, to| {
        let from = index(from);
        let inputs = &graph.ins[index(to)];
        if to != desk.bus().id() {
            assert_eq!(inputs.len(), 2, "exclusive stereo input to {to:?}");
        }
        for channel in 0..2 {
            assert!(inputs.iter().any(|edge| {
                edge.from as usize == from
                    && edge.into == Target::Input(channel)
                    && edge.buf == graph.nodes[from].shape.audio_in + channel
            }));
        }
    };
    let width = insert.mono().unwrap().id();
    let fader = insert.fader().id();
    linked(source.id(), width);
    linked(width, drive.id());
    linked(drive.id(), cut.id());
    linked(cut.id(), fader);
    linked(fader, desk.bus().id());
    linked(fader, insert.send(Bus::Room).unwrap().id());
    linked(fader, insert.send(Bus::Echo).unwrap().id());
    linked(plain.mono().unwrap().id(), plain.fader().id());
    assert!(plain.duck().is_none() && insert.duck().is_none());
}

#[test]
fn the_pumped_recipe_keeps_its_typed_ducker_and_onset_route() {
    use crate::fx::desk::{Desk, Pump, Space, Track};

    let mut s = SongBuilder::new(map());
    let kick = s.add(Tone {
        hz: 45.0,
        always: false,
    });
    let source = s.add(Hiss);
    let desk = Desk::new(&mut s, Space::default());
    let strip = desk.pumped(
        &mut s,
        source.pair(),
        Track::LOW,
        Pump {
            by: kick,
            when: |hit| hit.0 > 0.5,
            depth: 0.6,
            release: 0.12,
        },
    );
    let duck = strip.duck().unwrap();
    let song = s.build().unwrap();
    let graph = song.graph();
    let index = |id| graph.nodes.iter().position(|n| n.id == id).unwrap();
    let input_is = |to, from| {
        let inputs = &graph.ins[index(to)];
        inputs.len() == 2 && inputs.iter().all(|edge| edge.from as usize == index(from))
    };
    assert!(input_is(duck.id(), strip.mono().unwrap().id()));
    assert!(input_is(strip.fader().id(), duck.id()));
    let onsets = &graph.onsets[index(kick.id())];
    assert_eq!(onsets.len(), 1);
    assert_eq!(onsets[0].to as usize, index(duck.id()));
}

// Measure both sides of the strip and its two post-fader sends, before the
// returns and master can mask a misplaced route. No kick audio is patched.
fn strip_taps(mut s: SongBuilder, strip: crate::fx::desk::Strip, frames: usize) -> (usize, Vec<f32>) {
    use crate::fx::desk::Bus;
    // The desk's master already owns channels 0 and 1. Never sum its
    // compressed dry bus or its delayed returns into a measurement tap.
    s.output_pair(strip.fader().pair(), [2, 3]);
    s.output_pair(strip.send(Bus::Room).unwrap().pair(), [4, 5]);
    s.output_pair(strip.send(Bus::Echo).unwrap().pair(), [6, 7]);
    let song = s.build().unwrap();
    let out = render(&song, frames, 8).unwrap();
    let (frames, tail) = out.as_chunks::<8>();
    assert!(tail.is_empty());
    let taps = frames
        .iter()
        .flat_map(|frame| frame[2..].iter().copied())
        .collect();
    (song.latency() as usize, taps)
}

fn assert_taps_scaled(actual: &[f32], reference: &[f32], gain: f32) {
    assert_eq!(actual.len(), reference.len());
    // Bound the whole residual, rather than locking individual DSP samples.
    // This threshold is four orders below the retrigger control.
    let mut worst = (0, 0.0f32);
    for (i, (a, b)) in actual.iter().zip(reference).enumerate() {
        let error = (a - gain * b).abs();
        assert!(error.is_finite(), "nonfinite tap sample {i}");
        if error > worst.1 {
            worst = (i, error);
        }
    }
    assert!(worst.1 < 2e-6, "gain {gain}, worst tap residual {worst:?}");
}

#[test]
fn a_unity_insert_and_its_gain_reach_each_tap_exactly_once() {
    use crate::fx::desk::{Desk, Space, Track};
    let print = |insert: Option<f32>| {
        let mut s = SongBuilder::new(map());
        let source = s.add(Hiss);
        let desk = Desk::new(&mut s, Space::default());
        let track = Track {
            level: -3.0,
            pan: 0.25,
            room: Some(-8.0),
            echo: Some(-12.0),
            ..Track::LOW
        };
        let strip = if let Some(db) = insert {
            let gain = s.add(Utility::new());
            s.bind(gain, Utility::GAIN, Curve::constant(db));
            desk.strip(
                &mut s,
                source.pair(),
                track,
                Some((gain.pair(), gain.pair())),
            )
        } else {
            desk.track(&mut s, source.pair(), track)
        };
        strip_taps(s, strip, 128 * Q).1
    };
    let plain = print(None);
    for channel in 0..6 {
        assert!(
            plain
                .iter()
                .skip(channel)
                .step_by(6)
                .any(|v| v.abs() > 0.01)
        );
    }
    assert_taps_scaled(&print(Some(0.0)), &plain, 1.0);
    // A bypass around a unity insert, or a send before it, can otherwise
    // agree with the plain strip. Attenuate the same insert to expose it.
    assert_taps_scaled(&print(Some(-12.0)), &plain, 10f32.powf(-12.0 / 20.0));
}

#[test]
fn the_desk_pump_matches_condition_first_wiring_and_erases_rejected_hits() {
    use crate::fx::desk::{Desk, Pump, Space, Track};
    const FIRST: i64 = 2_017;
    const SECOND: i64 = FIRST + 2_880;
    let print = |manual: bool, first: bool, second: Option<f32>, depth: f32, release: f32| {
        let mut s = SongBuilder::new(map());
        let kick = s.add(Tone {
            hz: 45.0,
            always: false,
        });
        for (i, (at, hit)) in [(FIRST, first.then_some(1.0)), (SECOND, second)]
            .into_iter()
            .enumerate()
        {
            if let Some(hit) = hit {
                s.note(
                    kick,
                    Note::new(frames(at), frames(70), Hit(hit)).id(NoteId(i as u32)),
                );
            }
        }
        let source = s.add(Hiss);
        let desk = Desk::new(&mut s, Space::default());
        let track = Track {
            room: Some(-8.0),
            echo: Some(-12.0),
            ..Track::LOW
        };
        let accepts = |hit: &Hit| hit.0 > 0.5;
        let strip = if manual {
            // Reference topology and allocation order of the old desk:
            // Width, Ducker, then the plain fader and sends.
            let width = s.add(Width::new());
            s.bind(width, Width::CROSSOVER, Curve::constant(track.crossover));
            s.bind(width, Width::LOW, Curve::constant(0.0));
            s.bind(width, Width::WIDTH, Curve::constant(track.width));
            let wide = s.chain(source.pair(), width);
            let duck = s.add(Ducker::new());
            s.bind(duck, Ducker::DEPTH, Curve::constant(depth));
            s.bind(duck, Ducker::RELEASE, Curve::constant(release));
            s.onsets(kick, duck, accepts);
            let pressed = s.chain(wide, duck);
            desk.track(
                &mut s,
                pressed,
                Track {
                    low_mono: false,
                    width: 1.0,
                    ..track
                },
            )
        } else {
            desk.pumped(
                &mut s,
                source.pair(),
                track,
                Pump {
                    by: kick,
                    when: accepts,
                    depth,
                    release,
                },
            )
        };
        strip_taps(s, strip, 16_384)
    };

    let (late, untouched) = print(false, false, None, 0.6, 0.12);
    let at = |frame: i64| (frame as usize + late) * 6;
    let single = print(false, true, None, 0.6, 0.12).1;
    let retrigger = print(false, true, Some(0.51), 0.6, 0.12).1;
    for (first, second) in [
        (false, None),
        (false, Some(0.5)),
        (true, None),
        (true, Some(0.5)),
        (true, Some(0.51)),
    ] {
        let (actual_late, actual) = print(false, first, second, 0.6, 0.12);
        let (reference_late, reference) = print(true, first, second, 0.6, 0.12);
        assert_eq!((actual_late, reference_late), (late, late));
        assert_taps_scaled(&actual, &reference, 1.0);
        if second == Some(0.5) {
            assert_taps_scaled(&actual, if first { &single } else { &untouched }, 1.0);
        }
    }
    assert_taps_scaled(&single[..at(FIRST)], &untouched[..at(FIRST)], 1.0);
    assert_taps_scaled(&retrigger[..at(SECOND)], &single[..at(SECOND)], 1.0);
    let shallow = print(false, true, None, 0.25, 0.12).1;
    let slow = print(false, true, None, 0.6, 0.24).1;
    for (audio, onset, depth, release) in [
        (&single, FIRST, 0.6, 0.12),
        (&retrigger, SECOND, 0.6, 0.12),
        (&shallow, FIRST, 0.25, 0.12),
        (&slow, FIRST, 0.6, 0.24),
    ] {
        let fall = 1.0 - dsp::coef(RATE as f32, release);
        for offset in [0, 127, 1_440, 2_880, 5_760] {
            let i = at(onset + offset);
            let gain = 1.0 - depth * f64::from(fall).powi(offset as i32) as f32;
            assert_taps_scaled(&audio[i..i + 6], &untouched[i..i + 6], gain);
        }
    }
    assert!(
        retrigger[at(SECOND)..at(SECOND + 80)]
            .iter()
            .zip(&single[at(SECOND)..at(SECOND + 80)])
            .any(|(a, b)| (a - b).abs() > 0.02)
    );
}

/// C1. An effect muted in a dry song (it sits on a cycle) drives nothing:
/// a modulation edge from it into a mix stage's gain is gone with it, so the
/// dry song is the dry song of the same graph without that edge.
#[test]
fn a_muted_effect_drives_nothing_in_a_dry_song() {
    let graph = |tapped: bool| {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), Hiss);
        let drive = s.add_as(NodeId(2), Drive::new());
        let back = s.add_as(NodeId(3), crate::song::Delay { frames: 300 });
        let level = s.add_as(NodeId(4), Utility::new());
        s.audio(n, 0, drive, 0);
        s.audio(drive, 0, back, 0);
        s.audio(back, 0, drive, 0);
        for c in 0..2 {
            s.audio(n, c, level, c);
            s.output(level, c, c);
        }
        if tapped {
            s.modulate(
                drive,
                Tap::Audio(0),
                level,
                Utility::GAIN,
                Map::onto(-24.0, 0.0),
            );
        }
        s.build().unwrap().dry().unwrap()
    };
    assert_eq!(rendered(&graph(true), 200), rendered(&graph(false), 200));
}

/// C3. Keeping a node or a port dry goes through the same checks as every
/// typed call: a handle of another kind at that id, or of no node, is
/// refused at build.
#[test]
fn keeping_dry_refuses_a_forged_or_missing_handle() {
    let forged = || {
        let mut other = SongBuilder::new(map());
        other.add_as(NodeId(2), Room::new())
    };
    let base = || {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), Hiss);
        let echo = s.add_as(NodeId(2), Echo::new());
        s.audio(n, 0, echo, 0);
        s.output(echo, 0, 0);
        s
    };
    let mut wrong = base();
    wrong.keep_dry(forged());
    assert_eq!(
        wrong.build().err(),
        Some(crate::song::BuildError::WrongKind(NodeId(2)))
    );
    let mut port = base();
    port.keep_bound_dry(forged(), Room::DECAY);
    assert_eq!(
        port.build().err(),
        Some(crate::song::BuildError::WrongKind(NodeId(2)))
    );
    let mut missing = base();
    let mut elsewhere = SongBuilder::new(map());
    missing.keep_dry(elsewhere.add_as(NodeId(9), Echo::new()));
    assert_eq!(
        missing.build().err(),
        Some(crate::song::BuildError::UnknownNode(NodeId(9)))
    );
}

/// A voice that sounds its `LEVEL` port, whose dry value (a quarter) is not
/// its default (full).
#[derive(Debug, Clone, PartialEq)]
struct Level;
crate::song::kind!(Level {
    hit: crate::song::NoNotes,
    ports: { LEVEL: crate::song::Ratio = Audio(0.0, 1.0, 1.0, dry = 0.25) },
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, _| Leveled,
    playable: |_| true,
});
struct Leveled;
impl Node for Leveled {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> crate::song::Activity {
        let v = cx.value(Level::LEVEL);
        for (i, o) in cx.output(0).iter_mut().enumerate() {
            *o = v.at(i);
        }
        crate::song::Activity::Advance
    }
}

/// A port whose source moves is held at its dry default in a dry song (not
/// at its default); one bound to a setting keeps it; one left alone stays at
/// its default.
#[test]
fn a_dry_song_holds_a_moving_port_at_its_dry_default() {
    let level = |bind: Option<Source<crate::song::Ratio>>| {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), Level);
        s.output(n, 0, 0);
        if let Some(src) = bind {
            s.bind(n, Level::LEVEL, src);
        }
        let (l, _) = rendered(&s.build().unwrap().dry().unwrap(), 4);
        l.iter().fold(f32::NAN, |_, v| *v)
    };
    let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::ratio(1, 2).unwrap())]);
    assert_eq!(level(Some(Source::lfo(lfo, Map::onto(0.0, 1.0)))), 0.25);
    assert_eq!(level(Some(Curve::constant(0.5).into())), 0.5);
    assert_eq!(level(None), 1.0);
}

/// An effect that plays notes and has a control output: its audio passes
/// through, its `GLOW` output is full while it runs.
#[derive(Debug, Clone, PartialEq)]
struct Spark;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Flash;
crate::song::kind!(Spark {
    hit: Flash,
    ports: {},
    mods: { GLOW: (0.0, 1.0) },
    shape: |_| Shape {
        audio_in: 2,
        audio_out: 2,
        class: crate::song::Class::Effect,
        ..Shape::default()
    },
    make: |_, _| Sparking,
    playable: |_| true,
});
struct Sparking;
impl Node for Sparking {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> crate::song::Activity {
        for c in 0..2 {
            let input = cx.input(c);
            for (o, x) in cx.output(c).iter_mut().zip(input) {
                *o = *x;
            }
        }
        for o in cx.mod_out(Spark::GLOW).iter_mut() {
            *o = 1.0;
        }
        crate::song::Activity::Advance
    }
}

/// J3. An effect left out of a dry song drives nothing through its notes:
/// their onsets no longer press a ducker. The dry song is the dry song of
/// the graph without that edge.
#[test]
fn a_left_out_effect_drives_nothing_in_a_dry_song() {
    let graph = sparked;
    let plain = rendered(&graph(false, false), 200);
    assert_eq!(rendered(&graph(true, false), 200), plain, "its onsets");
}

/// The graph [`a_left_out_effect_drives_nothing_in_a_dry_song`] makes dry:
/// hiss through a spark that plays notes, a ducker and a level, with (or
/// without) the spark's onsets into the ducker and its control output on
/// the level's gain.
fn sparked(onsets: bool, modulated: bool) -> Song {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Hiss);
    let spark = s.add_as(NodeId(2), Spark);
    let duck = s.add_as(NodeId(3), Ducker::new());
    let level = s.add_as(NodeId(4), Utility::new());
    for c in 0..2 {
        s.audio(n, c, spark, c);
        s.audio(spark, c, duck, c);
        s.audio(duck, c, level, c);
        s.output(level, c, c);
    }
    for k in 0..4 {
        let at = frames(2_000 * i64::from(k) + 500);
        s.note(spark, Note::new(at, frames(100), Flash).id(NoteId(k + 1)));
    }
    if onsets {
        s.onsets(spark, duck, |_| true);
    }
    if modulated {
        s.modulate(
            spark,
            Tap::Mod(Spark::GLOW),
            level,
            Utility::GAIN,
            Map::onto(-12.0, 0.0),
        );
    }
    s.build().unwrap().dry().unwrap()
}

/// J3. An effect left out of a dry song drives nothing through its control
/// output: a mix stage's gain it moved is at the gain the graph without the
/// edge has (its zeroed output does not map onto the bottom of the range).
#[test]
fn a_left_out_effects_control_output_moves_nothing_in_a_dry_song() {
    assert_eq!(
        rendered(&sparked(false, true), 200),
        rendered(&sparked(false, false), 200)
    );
}

/// A voice whose dry value (2) is outside its range (0 to 1).
#[derive(Debug, Clone, PartialEq)]
struct Wild;
crate::song::kind!(Wild {
    hit: crate::song::NoNotes,
    ports: { LEVEL: crate::song::Ratio = Audio(0.0, 1.0, 1.0, dry = 2.0) },
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, _| Leveled,
    playable: |_| true,
});

/// J4a. A dry default is checked as a default is, when the kind is added: one
/// outside its port's range is refused (`BadShape`), wet already.
#[test]
fn a_dry_default_outside_its_range_is_refused() {
    let _ = Wild::LEVEL;
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Wild);
    s.output(n, 0, 0);
    assert_eq!(s.build().err(), Some(crate::song::BuildError::BadShape(NodeId(1))));
}

/// The level a `Level` voice sounds in `song` made dry.
fn dry_level(song: Song) -> f32 {
    let (l, _) = rendered(&song.dry().unwrap(), 4);
    l.iter().fold(f32::NAN, |_, v| *v)
}

/// J4b. A port has one driver: a second modulation edge into it is refused
/// at build, wet. (So a dry song, which holds at its dry default the ports
/// whose drivers it drops, holds each at most once.)
#[test]
fn a_port_takes_one_driver() {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Level);
    let a = s.add_as(NodeId(2), Hiss);
    let b = s.add_as(NodeId(3), Hiss);
    s.output(n, 0, 0);
    s.modulate(a, Tap::Audio(0), n, Level::LEVEL, Map::onto(0.0, 0.5));
    s.modulate(b, Tap::Audio(0), n, Level::LEVEL, Map::onto(0.0, 0.5));
    assert!(matches!(
        s.build().err(),
        Some(crate::song::BuildError::BadCurve {
            node: NodeId(1),
            port: 0,
            ..
        })
    ));
}

/// J4c. A port whose driver is an effect muted on a cycle is held at its dry
/// default, not its default.
#[test]
fn a_port_a_muted_effect_drove_is_held_at_its_dry_default() {
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), Level);
    let hiss = s.add_as(NodeId(2), Hiss);
    let drive = s.add_as(NodeId(3), Drive::new());
    let back = s.add_as(NodeId(4), crate::song::Delay { frames: 300 });
    s.audio(hiss, 0, drive, 0);
    s.audio(drive, 0, back, 0);
    s.audio(back, 0, drive, 0);
    s.output(n, 0, 0);
    s.modulate(drive, Tap::Audio(0), n, Level::LEVEL, Map::onto(0.0, 1.0));
    assert_eq!(dry_level(s.build().unwrap()), 0.25, "a muted driver");
}

#[test]
fn desk_rides_composed_sources_without_rebuilding_or_double_binding_the_lane() {
    use crate::fx::desk::{Bus, Desk, Ridden, Space, Track};

    let mix = |ride: bool, existing_send: bool| {
        let mut s = SongBuilder::new(map());
        let input = s.add(Hiss);
        let mut desk = Desk::new(&mut s, Space::PLAIN);
        let mut strip = desk.track(
            &mut s,
            input.pair(),
            Track {
                room: Some(-3.0),
                echo: existing_send.then_some(-10.0),
                ..Track::PLAIN
            },
        );
        let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::whole(1))])
            .phase(0.75)
            .retrigger(frames(15_001));
        let echo = || {
            Source::from(Curve::constant(-4.0)) + Source::lfo(lfo.clone(), Map::onto(-16.0, 0.0))
        };
        let room = || Source::lfo(lfo.clone(), Map::onto(-15.0, 0.0));
        let decay = || Source::lfo(lfo.clone(), Map::onto(1.0, 2.5));
        if ride {
            assert_eq!(
                desk.ride_send(&mut s, &mut strip, Bus::Echo, echo()),
                Ok(())
            );
            assert_eq!(desk.ride_return(&mut s, Bus::Room, room()), Ok(()));
            assert_eq!(desk.ride_decay(&mut s, decay()), Ok(()));
            assert_eq!(
                desk.ride_send(&mut s, &mut strip, Bus::Echo, echo()),
                Err(Ridden::Send(Bus::Echo, strip.fader().id()))
            );
            assert_eq!(
                desk.ride_return(&mut s, Bus::Room, room()),
                Err(Ridden::Return(Bus::Room))
            );
            assert_eq!(desk.ride_decay(&mut s, decay()), Err(Ridden::Decay));
        } else {
            desk.ride_send(&mut s, &mut strip, Bus::Echo, Curve::constant(-4.0))
                .unwrap();
            let send = strip.send(Bus::Echo).unwrap();
            s.unbind(send, Send::GAIN);
            s.bind(send, Send::GAIN, echo());
            s.bind(desk.back(Bus::Room), Utility::GAIN, room());
            s.unbind(desk.room(), Room::DECAY);
            s.bind(desk.room(), Room::DECAY, decay());
        }
        s.output(desk.back(Bus::Echo), 0, 2);
        s.output(desk.back(Bus::Room), 0, 3);
        render(&s.build().unwrap(), 640 * Q, 4).unwrap()
    };
    for existing_send in [false, true] {
        let (direct, manual) = (mix(true, existing_send), mix(false, existing_send));
        for channel in [2, 3] {
            let a: Vec<_> = direct
                .as_chunks::<4>()
                .0
                .iter()
                .map(|frame| frame[channel])
                .collect();
            let b = manual.as_chunks::<4>().0.iter().map(|frame| frame[channel]);
            assert!(rms(&a) > 1e-4, "silent return {channel}");
            assert!(a.iter().zip(b).all(|(lhs, rhs)| (lhs - rhs).abs() < 1e-5));
        }
    }
}
