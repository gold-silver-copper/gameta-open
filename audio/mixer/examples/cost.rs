//! What one quantum costs: median, p99.9 and max of `Engine::step`, for 64
//! empty nodes that always advance, and for 16 sine stand-ins playing a loop
//! with a no-op plan swap every 100 quanta. Not asserted by any test.
//!
//! `cargo run --release -p mixer --example mixer-cost [quanta]`

use mixer::{Config, Host};
use song::*;
use std::time::Instant;

/// Advances every slice and outputs silence.
#[derive(Debug, PartialEq)]
struct Empty;
kind!(Empty {
    hit: (),
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        ..Shape::default()
    },
    make: |_, _| Idle,
    playable: |_| true,
});
struct Idle;
impl Node for Idle {
    fn reset(&mut self) {}
    fn run(&mut self, _: &mut Run<'_>) -> Activity {
        Activity::Advance
    }
}
/// Plain polyphonic sines with a 10 ms release.
#[derive(Debug, PartialEq)]
struct Sines;
kind!(Sines {
    hit: f32,
    ports: {},
    shape: |_| Shape {
        audio_out: 1,
        tail: 480,
        ..Shape::default()
    },
    make: |_, p| Bank {
        rate: p.rate as f32,
        voices: Vec::with_capacity(p.pool)
    },
    playable: |h| h.is_finite() && *h > 0.0,
});
struct Bank {
    rate: f32,
    voices: Vec<(Occurrence, f32, f32, Option<u32>)>,
}
impl Node for Bank {
    fn reset(&mut self) {
        self.voices.clear();
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        for ev in cx.events() {
            match ev.what {
                What::On { hit, .. } => {
                    let hz = cx.hit::<f32>(hit).map_or(0.0, |h| *h);
                    if self.voices.len() < self.voices.capacity() {
                        self.voices.push((ev.occ, hz / self.rate, 0.0, None));
                    }
                }
                What::Onset { .. } => {}
                What::Off => {
                    for v in self.voices.iter_mut().filter(|v| v.0 == ev.occ) {
                        v.3 = Some(480);
                    }
                }
            }
        }
        let out = cx.output(0);
        for v in &mut self.voices {
            for o in out.iter_mut() {
                let lv = v.3.map_or(0.1, |r| 0.1 * r as f32 / 480.0);
                *o += (v.2 * std::f32::consts::TAU).sin() * lv;
                v.2 = (v.2 + v.1).fract();
                v.3 = v.3.map(|r| r.saturating_sub(1));
            }
        }
        self.voices.retain(|v| v.3 != Some(0));
        if self.voices.is_empty() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
fn map() -> Result<TempoMap, TimeError> {
    TempoMap::anchored(
        48_000,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, Tempo::hold(120_000)?)],
    )
}

fn empty() -> Result<Song, String> {
    let mut s = SongBuilder::new(map().map_err(|e| format!("{e:?}"))?);
    for id in 0..64 {
        let n = s.add_as(NodeId(id), Empty);
        s.output(n, 0, 0);
    }
    s.build().map_err(|e| format!("{e:?}"))
}

fn band() -> Result<Song, String> {
    let mut s = SongBuilder::new(map().map_err(|e| format!("{e:?}"))?);
    let mut id = 0;
    for track in 0..16u32 {
        let n = s.add_as(NodeId(track), Sines);
        s.output(n, 0, 0);
        for step in 0..32i64 {
            let at = Beat::ratio(step, 2).map_err(|e| format!("{e:?}"))?;
            for ratio in [1.0, 1.25, 1.5] {
                id += 1;
                let hz = 110.0 * (1.0 + track as f32 / 4.0) * ratio;
                s.note(n, Note::new(at, Beat::parts::<3>(1), hz).id(NoteId(id)));
            }
        }
    }
    s.looped(Beat::ZERO, Beat::whole(16), Turn::Restrike);
    s.build().map_err(|e| format!("{e:?}"))
}

fn measure(name: &str, song: &Song, quanta: usize) {
    let Ok((mut host, mut engine)) = Host::new(&Config::default()) else {
        return;
    };
    if host.seek_at(song, EngineFrame(0), SongFrame(0)).is_err() {
        return;
    }
    let mut times = Vec::with_capacity(quanta);
    let mut peak = 0.0f32;
    for q in 0..quanta + 1_000 {
        if q % 100 == 50 {
            // A no-op continuation 17 frames into the next quantum: the host
            // works out where the song is then.
            let _ = host.continue_at(song, EngineFrame(engine.now().0 + 17));
        }
        let t = Instant::now();
        let block = engine.step();
        let took = t.elapsed();
        peak = block.iter().flatten().fold(peak, |m, x| m.max(x.abs()));
        if q >= 1_000 {
            times.push(took.as_secs_f64() * 1e6);
        }
    }
    times.sort_by(f64::total_cmp);
    let at = |p: f64| {
        times
            .get(((times.len() as f64 - 1.0) * p) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    let budget = Q as f64 / 48_000.0 * 1e6;
    println!(
        "{name}: median {:.2} us, p99.9 {:.2} us, max {:.2} us per quantum ({:.1} us of real time); peak {peak:.3}, {:?}",
        at(0.5),
        at(0.999),
        at(1.0),
        budget,
        host.read()
    );
}

/// An input times a gain read per sample.
#[derive(Debug, PartialEq)]
struct Amp;
kind!(Amp {
    hit: NoNotes,
    ports: { GAIN: Gain = Audio(0.0, 4.0, 1.0) },
    shape: |_| Shape { audio_in: 1, audio_out: 1, ..Shape::default() },
    make: |_, _| AmpNode,
    playable: |_| true,
});
struct AmpNode;
impl Node for AmpNode {
    fn reset(&mut self) {}
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let g = cx.value(Amp::GAIN);
        let input = cx.input(0);
        for (i, (o, x)) in cx.output(0).iter_mut().zip(input).enumerate() {
            *o = x * g.at(i);
        }
        Activity::Advance
    }
}

/// Its input `frames` late, declared as latency.
#[derive(Debug, PartialEq)]
struct Lag {
    frames: u32,
}
kind!(Lag {
    hit: NoNotes,
    ports: {},
    shape: |l| Shape {
        audio_in: 1,
        audio_out: 1,
        latency: l.frames,
        ..Shape::default()
    },
    make: |l, _| LagNode {
        ring: vec![0.0; l.frames.max(1) as usize],
        pos: 0
    },
    playable: |_| true,
});
struct LagNode {
    ring: Vec<f32>,
    pos: usize,
}
impl Node for LagNode {
    fn reset(&mut self) {
        self.ring.fill(0.0);
    }
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let input = cx.input(0);
        let n = self.ring.len();
        for (o, &x) in cx.output(0).iter_mut().zip(input) {
            if let Some(r) = self.ring.get_mut(self.pos) {
                *o = std::mem::replace(r, x);
            }
            self.pos = (self.pos + 1) % n;
        }
        Activity::Advance
    }
}

/// The band, each track through a latent path and a dry one (aligned), an
/// oscillator on their sum's gain, and a 16-frame feedback comb.
fn graph() -> Result<Song, String> {
    let err = |e: BuildError| format!("{e:?}");
    let mut s = band()?.edit();
    for track in 0..16u32 {
        let src: NodeRef<Sines> =
            SongBuilder::new(map().map_err(|e| format!("{e:?}"))?).add_as(NodeId(track), Sines);
        let base = 100 + track * 10;
        let lag = s.add_as(NodeId(base), Lag { frames: 7 });
        let dry = s.add_as(NodeId(base + 1), Amp);
        let sum = s.add_as(NodeId(base + 2), Amp);
        let fb = s.add_as(NodeId(base + 3), Amp);
        let d = s.add_as(NodeId(base + 4), Delay { frames: 16 });
        s.audio(src, 0, lag, 0);
        s.audio(src, 0, dry, 0);
        s.audio(lag, 0, sum, 0);
        s.audio(dry, 0, sum, 0);
        s.audio(d, 0, sum, 0);
        s.audio(sum, 0, fb, 0);
        s.audio(fb, 0, d, 0);
        s.bind(fb, Amp::GAIN, Curve::constant(0.5));
        let wobble = [
            (Beat::ZERO, Beat::whole(1)),
            (Beat::whole(8), Beat::parts::<3>(1)),
        ];
        s.bind(
            sum,
            Amp::GAIN,
            Source::lfo(Lfo::new(Wave::Sine, wobble), Map::onto(0.25, 1.0)),
        );
        s.output(sum, 0, 0);
    }
    s.build().map_err(err)
}

fn main() {
    let quanta = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(100_000);
    match (empty(), band(), graph()) {
        (Ok(e), Ok(b), Ok(g)) => {
            measure("64 empty nodes", &e, quanta);
            measure("16 sine stand-ins", &b, quanta);
            measure(
                "the same band through 16 aligned paths, oscillators and 16-frame combs",
                &g,
                quanta,
            );
        }
        (e, b, g) => eprintln!("{:?} {:?} {:?}", e.err(), b.err(), g.err()),
    }
}
