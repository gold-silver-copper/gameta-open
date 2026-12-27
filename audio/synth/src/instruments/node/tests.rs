//! The four families' laws as nodes: each played through the engine as a
//! song plays it, and alone on a bench that drives one node directly (a
//! pool the song would not give, an `Off` a written note cannot carry, a
//! dormant node not run).

use super::*;
use crate::instruments::storm::{GROUPS, Group};
use crate::mixer::{Host, Render, render};
use crate::song::{
    Activity, Beat, Context, Curve, EngineFrame, Event, HitRef, Kind, NodeId, NodeRef, Note,
    NoteId, Occurrence, PortSpec, Prepare, Q, Run, Song, SongBuilder, SongFrame, Tempo, TempoMap,
    Value, What,
};
use dsp::Touch;
use dsp::wobble::Mouth;
use std::any::Any;

mod fix;
mod heard;
mod laws;
mod physics;
mod record;

/// Counts allocations inside `assert_no_alloc` scopes (the laws' check that
/// nothing allocates where the engine steps); elsewhere it passes straight
/// on.
const RATE: u32 = 48_000;
/// What no family's output passes at its ports' defaults (full scale is 1).
const LOUDEST: f32 = 8.0;
/// What none passes with its ports at their extremes (a kit's levels are 12
/// dB up at most: four times as loud).
const EXTREME: f32 = 4.0 * LOUDEST;

use crate::test_support::{frames as at, map, peak, rms};

/// Note `id` from frame `from` for `len` frames.
fn note<K: Kind>(id: u32, from: i64, len: i64, hit: K::Hit) -> Note<K> {
    Note::new(at(from), at(len), hit).id(NoteId(id))
}

/// A song of one node, its outputs summed two by two onto channels 0 and 1.
fn solo<K: Kind + Clone>(recipe: K, write: impl FnOnce(&mut SongBuilder, NodeRef<K>)) -> Song {
    let outs = recipe.shape().audio_out;
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), recipe);
    for o in 0..outs {
        s.output(n, o, o % 2);
    }
    write(&mut s, n);
    s.build().unwrap()
}

/// A song of one node, each output on a channel of its own.
fn apart<K: Kind + Clone>(recipe: K, write: impl FnOnce(&mut SongBuilder, NodeRef<K>)) -> Song {
    let outs = recipe.shape().audio_out;
    let mut s = SongBuilder::new(map());
    let n = s.add_as(NodeId(1), recipe);
    for o in 0..outs {
        s.output(n, o, o);
    }
    write(&mut s, n);
    s.build().unwrap()
}

fn play(song: &Song, frames: usize) -> Vec<f32> {
    render(song, frames, 2).unwrap()
}

/// Whether `a` and `b` are the same bit for bit; where not, what differs
/// first (frame and side) and how much, for the message.
fn same(a: &[f32], b: &[f32]) -> Result<(), String> {
    if a.len() != b.len() {
        return Err(format!("lengths {} and {}", a.len(), b.len()));
    }
    match a
        .iter()
        .zip(b)
        .position(|(x, y)| x.to_bits() != y.to_bits())
    {
        None => Ok(()),
        Some(i) => {
            let worst = a
                .iter()
                .zip(b)
                .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
            Err(format!(
                "first differs at frame {} side {} ({} against {}), most {worst}",
                i / 2,
                i % 2,
                a.get(i).copied().unwrap_or(0.0),
                b.get(i).copied().unwrap_or(0.0)
            ))
        }
    }
}

/// Asserts `a` and `b` are the same bit for bit.
#[track_caller]
fn assert_same(a: &[f32], b: &[f32], what: &str) {
    if let Err(e) = same(a, b) {
        panic!("{what}: {e}");
    }
}

/// Asserts `a` and `b` differ.
#[track_caller]
fn assert_differ(a: &[f32], b: &[f32], what: &str) {
    assert!(same(a, b).is_err(), "{what}: the same");
}

fn diff(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}

/// Frames `a..b` of interleaved stereo.
fn span(x: &[f32], a: usize, b: usize) -> &[f32] {
    x.get(2 * a..(2 * b).min(x.len())).unwrap_or(&[])
}

/// Channel `c` of `channels` interleaved, frames `a..b`.
fn channel(x: &[f32], channels: usize, c: usize, a: usize, b: usize) -> Vec<f32> {
    x.chunks(channels)
        .skip(a)
        .take(b.saturating_sub(a))
        .map(|f| f.get(c).copied().unwrap_or(0.0))
        .collect()
}

/// The laws every instrument keeps, on `song` over `frames` frames:
/// - it sounds, finite and under [`LOUDEST`];
/// - played twice in one run it is the same, bit for bit;
/// - a caller pulling 1, 64, 199, 256 or 1000 frames at a time hears the same;
/// - started at any engine frame it is the same, that late (offset
///   invariance);
/// - a seek back to the start after playing (a reset in place) is the song
///   played fresh;
/// - a swap to the same song mid-quantum changes nothing;
/// - stepping the engine allocates and frees nothing;
/// - the pool the song compiled for steals nothing.
fn every_law(name: &str, song: &Song, frames: usize) {
    let frames = frames.div_ceil(Q) * Q;
    let whole = play(song, frames);
    assert!(whole.iter().all(|v| v.is_finite()), "{name}: finite");
    assert!(peak(&whole) > 1e-3, "{name}: sounds");
    assert!(
        peak(&whole) < LOUDEST,
        "{name}: {} under {LOUDEST}",
        peak(&whole)
    );
    assert_same(
        &play(song, frames),
        &whole,
        &format!("{name}: twice in one run"),
    );
    for size in [1usize, 64, 199, 256, 1000] {
        let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
        host.seek_at(song, EngineFrame(0), SongFrame(0)).unwrap();
        let mut r = Render::new(engine);
        let mut out = vec![0.0; frames * 2];
        for chunk in out.chunks_mut(size * 2) {
            r.pull(chunk, 2);
        }
        assert_same(&out, &whole, &format!("{name}: caller buffer {size}"));
    }
    // Started 1 023 frames into the engine's time: the same song, that late.
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    let offset = 1_023;
    host.seek_at(song, EngineFrame(offset as u64), SongFrame(0))
        .unwrap();
    let mut r = Render::new(engine);
    let mut late = vec![0.0; (frames + offset) * 2];
    r.pull(&mut late, 2);
    assert_same(
        late.get(offset * 2..).unwrap_or(&[]),
        &whole,
        &format!("{name}: started {offset} frames into the engine's time"),
    );
    // A seek back to the start after a third of it: the nodes reset in place.
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    host.seek_at(song, EngineFrame(0), SongFrame(0)).unwrap();
    let mut r = Render::new(engine);
    let third = (frames / 3 / Q) * Q;
    let mut first = vec![0.0; third * 2];
    r.pull(&mut first, 2);
    host.seek_at(song, EngineFrame(third as u64), SongFrame(0))
        .unwrap();
    let mut again = vec![0.0; frames * 2];
    r.pull(&mut again, 2);
    assert_same(
        &again,
        &whole,
        &format!("{name}: a seek to the start is the song fresh"),
    );
    // A swap to the same song, 23 frames into a quantum, with no allocation
    // anywhere the engine steps, and no steal.
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    host.seek_at(song, EngineFrame(0), SongFrame(0)).unwrap();
    let mut r = Render::new(engine);
    let mut out = vec![0.0; frames * 2];
    let cut = (frames / 2 / Q) * Q;
    let (a, b) = out.split_at_mut(cut * 2);
    let (warm, a) = a.split_at_mut(2 * Q);
    r.pull(warm, 2);
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| r.pull(a, 2));
    host.continue_at(song, EngineFrame(cut as u64 + 23))
        .unwrap();
    assert_no_alloc::assert_no_alloc(|| r.pull(b, 2));
    assert_eq!(
        assert_no_alloc::violation_count(),
        before,
        "{name}: allocated or freed while the engine stepped"
    );
    assert_same(&out, &whole, &format!("{name}: a swap to the same song"));
    let read = host.read().unwrap();
    assert_eq!(read.steals, 0, "{name}: the compiled pool stole");
}

/// What a bench plays: a note struck (its occurrence, which of the bench's
/// hits, its velocity and written span), one landing `elapsed` frames into
/// itself (a seek, a swap), or a note let go.
#[derive(Clone, Copy)]
enum Ev {
    On(u64, usize, f32, u64),
    Late(u64, usize, f32, u64, u64),
    Off(u64),
}

/// The lookups of a bench: every node port at its default unless set (a
/// step curve on absolute frames), every note's port at its default unless
/// set for that note from a frame on (the latest setting that has begun).
struct Look<'a> {
    ports: &'static [PortSpec],
    node: &'a [(u16, Vec<(u64, f32)>)],
    notes: &'a [(u64, u16, f32, u64)],
    hits: &'a [Box<dyn Any + Send + Sync>],
    /// The slice's first frame, and its length.
    now: u64,
    frames: usize,
}

impl Context for Look<'_> {
    fn value(&self, port: u16) -> Option<Value<'_>> {
        let spec = self.ports.get(usize::from(port))?;
        Some(match self.node.iter().find(|(p, _)| *p == port) {
            Some((_, points)) => Value::of(points, self.now as i64, self.frames),
            None => Value::One(crate::song::Plain::Static(spec.default)),
        })
    }

    fn note_value(&self, occ: Occurrence, port: u16) -> Option<Value<'_>> {
        let spec = self.ports.get(usize::from(port))?;
        let set = self
            .notes
            .iter()
            .filter(|(o, p, _, from)| *o == occ.0 && *p == port && *from <= self.now)
            .max_by_key(|(_, _, _, from)| *from)
            .map(|(_, _, v, _)| *v);
        // (A note's own value, else what is set on the port for every note,
        // as the engine reads it.)
        match set {
            Some(v) => Some(Value::One(crate::song::Plain::Static(v))),
            None if self.node.iter().any(|(p, _)| *p == port) => self.value(port),
            None => Some(Value::One(crate::song::Plain::Static(spec.default))),
        }
    }

    fn note_overrides(&self, occ: Occurrence, port: u16) -> bool {
        self.notes
            .iter()
            .any(|(o, p, _, _)| *o == occ.0 && *p == port)
    }

    fn hit(&self, hit: HitRef) -> Option<&(dyn Any + Send + Sync)> {
        match hit {
            HitRef::Written(i) | HitRef::Injected(i) => {
                self.hits.get(i as usize).map(|h| h.as_ref())
            }
        }
    }
}

/// One node driven alone.
struct Bench<K: Kind> {
    recipe: K,
    pool: usize,
    /// The rate the node is made at.
    rate: u32,
    hits: Vec<Box<dyn Any + Send + Sync>>,
    script: Vec<(u64, Ev)>,
    /// Node values: each port's steps, (frame, value) from that frame on.
    node: Vec<(u16, Vec<(u64, f32)>)>,
    /// Per-note values: (occurrence, port, value, from the slice at frame).
    notes: Vec<(u64, u16, f32, u64)>,
}

/// What a bench heard: its outputs summed two by two (stereo interleaved),
/// the steals it was told of, and the slices it said it was dormant in.
struct Heard {
    out: Vec<f32>,
    steals: u32,
    dormant: usize,
    /// Whether the node said it was dormant on its last quantum run.
    asleep: bool,
}

impl<K: Kind> Bench<K> {
    fn new(recipe: K, pool: usize, hits: Vec<K::Hit>) -> Bench<K> {
        Bench {
            recipe,
            pool,
            rate: RATE,
            hits: hits
                .into_iter()
                .map(|h| Box::new(h) as Box<dyn Any + Send + Sync>)
                .collect(),
            script: Vec::new(),
            node: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn at(mut self, frame: u64, ev: Ev) -> Bench<K> {
        self.script.push((frame, ev));
        self
    }

    /// Node port `port` set to `value` from frame `from` on (a step).
    fn set(mut self, port: u16, from: u64, value: f32) -> Bench<K> {
        let default = K::PORTS.get(usize::from(port)).map_or(0.0, |p| p.default);
        let at = match self.node.iter().position(|(p, _)| *p == port) {
            Some(i) => i,
            None => {
                self.node.push((port, vec![(0, default)]));
                self.node.len() - 1
            }
        };
        if let Some((_, points)) = self.node.get_mut(at) {
            let before = points.last().map_or(default, |p| p.1);
            points.push((from.saturating_sub(1), before));
            points.push((from, value));
        }
        self
    }

    /// `frames` frames a quantum at a time; a node said dormant is not run
    /// in a quantum with no event for it when `skip` is set (its outputs
    /// silence).
    fn hear(&self, frames: usize, skip: bool) -> Heard {
        self.hear_cut(frames, skip, Q)
    }

    /// As [`Bench::hear`], `slice` frames (1..=Q) at a time.
    fn hear_cut(&self, frames: usize, skip: bool, slice: usize) -> Heard {
        let slice = slice.clamp(1, Q);
        let outs = usize::from(self.recipe.shape().audio_out);
        let mut node = self.recipe.make(Prepare {
            rate: self.rate,
            pool: self.pool,
        });
        let mut heard = Heard {
            out: Vec::with_capacity(frames * 2),
            steals: 0,
            dormant: 0,
            asleep: false,
        };
        let mut asleep = false;
        let mut t = 0u64;
        while (t as usize) < frames {
            let n = slice.min(frames - t as usize);
            let events: Vec<Event> = self
                .script
                .iter()
                .filter(|(f, _)| *f >= t && *f < t + n as u64)
                .map(|(f, ev)| Event {
                    node: NodeId(1),
                    at: (f - t) as u32,
                    occ: Occurrence(match ev {
                        Ev::On(o, ..) | Ev::Late(o, ..) | Ev::Off(o) => *o,
                    }),
                    what: match *ev {
                        Ev::On(_, hit, velocity, span) => What::On {
                            hit: HitRef::Written(hit as u32),
                            velocity,
                            elapsed: 0,
                            span,
                        },
                        Ev::Late(_, hit, velocity, span, elapsed) => What::On {
                            hit: HitRef::Written(hit as u32),
                            velocity,
                            elapsed,
                            span,
                        },
                        Ev::Off(_) => What::Off,
                    },
                })
                .collect();
            let mut bufs = vec![[0.0f32; Q]; outs];
            if !(skip && asleep && events.is_empty()) {
                let look = Look {
                    ports: K::PORTS,
                    node: &self.node,
                    notes: &self.notes,
                    hits: &self.hits,
                    now: t,
                    frames: n,
                };
                let mut run = Run::new(EngineFrame(t), 0, n, &events, &[], &mut bufs, outs, &look);
                let activity = node.run(&mut run);
                heard.steals += run.steals();
                asleep = activity == Activity::Dormant;
                heard.dormant += usize::from(asleep);
            }
            for i in 0..n {
                let mut lr = [0.0f32; 2];
                for (o, b) in bufs.iter().enumerate() {
                    if let (Some(s), Some(x)) = (lr.get_mut(o % 2), b.get(i)) {
                        *s += *x;
                    }
                }
                heard.out.extend_from_slice(&lr);
            }
            t += n as u64;
        }
        heard.asleep = asleep;
        heard
    }
}

/// Cut into slices of 64, 16, 4 and 1 frames, a node sounds the same, bit
/// for bit, and steals the same (where a slice ends is the engine's
/// business, never the instrument's). (Slices that divide a quantum, so a
/// block-rate value moved on a quantum's first frame lands on a slice's.)
fn slicing_is_unheard<K: Kind>(name: &str, bench: &Bench<K>, frames: usize) {
    let whole = bench.hear_cut(frames, false, Q);
    for slice in [16, 4, 1] {
        let cut = bench.hear_cut(frames, false, slice);
        assert_same(
            &cut.out,
            &whole.out,
            &format!("{name}: cut every {slice} frames"),
        );
        assert_eq!(cut.steals, whole.steals, "{name}: steals cut every {slice}");
    }
}

/// Skipping a node in the quanta it says it is dormant is not heard, and it
/// says so at least once over `frames`.
fn dormancy_is_honest<K: Kind>(name: &str, bench: &Bench<K>, frames: usize) {
    let run = bench.hear(frames, false);
    let skipped = bench.hear(frames, true);
    assert!(run.dormant > 0, "{name}: never dormant");
    assert_same(
        &skipped.out,
        &run.out,
        &format!("{name}: skipping its dormant quanta"),
    );
}

// ---- The kit -------------------------------------------------------------

fn kit() -> Kit {
    Kit::new(kit::STAGE)
}

/// Every drum struck once, far apart, then a snare roll over a quantum's
/// end.
fn groove(s: &mut SongBuilder, k: NodeRef<Kit>) {
    for (i, d) in Drum::ALL.iter().enumerate() {
        s.note(k, note(i as u32, 3_001 * i as i64, 2_000, Stroke::of(*d)));
    }
    s.note(
        k,
        note(90, 50_011, 20_000, Stroke::of(Drum::Snare).roll(13.0)),
    );
}

#[test]
fn the_kit_keeps_every_instruments_laws() {
    every_law("kit", &solo(kit(), groove), 6 * RATE as usize);
    let b = Bench::new(
        kit(),
        2,
        vec![Stroke::of(Drum::Kick), Stroke::of(Drum::Hat)],
    )
    .at(100, Ev::On(1, 0, 1.0, 100))
    .at(200, Ev::Off(1))
    .at(250_000, Ev::On(2, 1, 0.8, 100));
    dormancy_is_honest("kit", &b, 7 * RATE as usize);
    slicing_is_unheard("kit", &b, 7 * RATE as usize);
}

/// Each drum alone sounds (in its first 0.2 s), and has ended (silence,
/// exactly) by nine seconds on (a ride's ring); a stroke's `Off` changes nothing, however
/// long the note was written.
#[test]
fn a_stroke_sounds_and_ends_and_its_off_is_nothing() {
    for d in Drum::ALL {
        let long = |len: i64| {
            let song = solo(kit(), |s, k| s.note(k, note(1, 0, len, Stroke::of(d))));
            play(&song, 9 * RATE as usize)
        };
        let out = long(100);
        let n = out.len() / 2;
        assert!(rms(span(&out, 0, 9_600)) > 1e-3, "{d:?} sounds");
        assert!(
            span(&out, n - 4_800, n).iter().all(|v| *v == 0.0),
            "{d:?} ends"
        );
        assert_same(&long(20_000), &out, &format!("{d:?}: its Off is nothing"));
    }
}

/// A closed hat chokes the open hat and nothing else: every other group is
/// the same bit for bit with or without it, and the open hat's ring is gone
/// 20 ms after (what is left is the closed hat's own, within 5% of the open
/// hat's ring).
#[test]
fn a_closed_hat_chokes_exactly_the_open_hat() {
    let frames = 2 * RATE as usize;
    let outs = 2 * GROUPS;
    let base = |s: &mut SongBuilder, k: NodeRef<Kit>| {
        s.note(k, note(1, 0, 100, Stroke::of(Drum::OpenHat)));
        s.note(k, note(2, 0, 100, Stroke::of(Drum::Ride)));
        s.note(k, note(3, 0, 100, Stroke::of(Drum::Kick)));
        s.note(k, note(4, 1_000, 100, Stroke::of(Drum::Crash)));
        s.note(k, note(5, 1_000, 100, Stroke::of(Drum::FloorTom)));
    };
    let hear = |song: &Song| render(song, frames, outs).unwrap();
    let open = hear(&apart(kit(), base));
    let choked = hear(&apart(kit(), |s, k| {
        base(s, k);
        s.note(k, note(9, 9_000, 100, Stroke::of(Drum::Hat)));
    }));
    let closed = hear(&apart(kit(), |s, k| {
        s.note(k, note(9, 9_000, 100, Stroke::of(Drum::Hat)));
    }));
    let hats = Kit::output(Group::Hats) as usize;
    for c in 0..outs {
        if c / 2 != hats / 2 {
            assert_same(
                &channel(&choked, outs, c, 0, frames),
                &channel(&open, outs, c, 0, frames),
                &format!("output {c}: untouched by the closed hat"),
            );
        }
    }
    let after = 9_000 + 960;
    let ring = rms(&channel(&open, outs, hats, after, 30_000));
    let left = diff(
        &channel(&choked, outs, hats, after, 30_000),
        &channel(&closed, outs, hats, after, 30_000),
    );
    assert!(ring > 1e-3, "the open hat rings");
    assert!(rms(&left) < 0.05 * ring, "choked: {} of {ring}", rms(&left));
}

/// Strokes of one frame are struck in written order: an open hat written
/// before a closed hat on its frame is choked by it, one written after rings.
#[test]
fn same_frame_strokes_go_in_written_order() {
    let frames = RATE as usize;
    let hats = |first: Drum, second: Drum| {
        let song = solo(kit(), |s, k| {
            s.note(k, note(1, 0, 100, Stroke::of(first)));
            s.note(k, note(2, 0, 100, Stroke::of(second)));
        });
        rms(span(&play(&song, frames), 9_600, 40_000))
    };
    let choked = hats(Drum::OpenHat, Drum::Hat);
    let rings = hats(Drum::Hat, Drum::OpenHat);
    assert!(choked < 0.1 * rings, "{choked} against {rings}");
}

/// All five acoustic kits (`kit`, `tight kit`, `metal kit`, `garage kit`,
/// `studio kit`) are genuinely distinct and keep the node laws; expressive
/// Strike/Held/Block ports (`PLACE`, `DAMP`, `BRIGHT`, `RING`, `TUNE`,
/// `CHOKE`, `PEDAL`, `WIRES`, `DRIVE`) all move the sound cleanly with zero NaN.
#[test]
fn acoustic_kits_are_distinct_and_expressive_ports_work() {
    let presets = [kit::STAGE, kit::TIGHT, kit::METAL, kit::GARAGE, kit::STUDIO];
    let mut renders = Vec::new();
    for p in presets {
        let k = Kit::new(p);
        let song = solo(k, |s, n| {
            s.note(n, note(1, 0, 2_000, Stroke::of(Drum::Kick)).velocity(0.9));
            s.note(
                n,
                note(2, 12_000, 2_000, Stroke::of(Drum::Snare)).velocity(0.9),
            );
            s.note(
                n,
                note(3, 24_000, 2_000, Stroke::of(Drum::Crash)).velocity(0.9),
            );
        });
        let audio = play(&song, (3 * RATE as usize) / 2);
        assert!(audio.iter().all(|v| v.is_finite()), "{} non-finite", p.name);
        assert!(rms(&audio) > 1e-3, "{} silent", p.name);
        renders.push((p.name, audio));
    }
    for i in 0..renders.len() {
        for j in (i + 1)..renders.len() {
            let d = rms(&diff(&renders[i].1, &renders[j].1));
            let base = rms(&renders[i].1).max(1e-6);
            assert!(
                d > 0.15 * base,
                "{} and {} are too close (diff {d:.4} vs rms {base:.4})",
                renders[i].0,
                renders[j].0
            );
        }
    }

    // Expressive Strike/Held/Block ports all move the sound cleanly.
    let base_snare = play(
        &solo(kit(), |s, k| {
            s.note(k, note(1, 0, 12_000, Stroke::of(Drum::Snare)).velocity(0.9));
        }),
        RATE as usize,
    );
    for (label, render) in [
        (
            "PLACE",
            play(
                &solo(kit(), |s, k| {
                    let n = note(1, 0, 12_000, Stroke::of(Drum::Snare))
                        .velocity(0.9)
                        .curve(Kit::PLACE, Curve::constant(-0.85));
                    s.note(k, n);
                }),
                RATE as usize,
            ),
        ),
        (
            "DAMP",
            play(
                &solo(kit(), |s, k| {
                    let n = note(1, 0, 12_000, Stroke::of(Drum::Snare))
                        .velocity(0.9)
                        .curve(Kit::DAMP, Curve::constant(0.85));
                    s.note(k, n);
                }),
                RATE as usize,
            ),
        ),
        (
            "HAMMER",
            play(
                &solo(kit(), |s, k| {
                    let n = note(1, 0, 12_000, Stroke::of(Drum::Snare))
                        .velocity(0.9)
                        .curve(Kit::HAMMER, Curve::constant(2.2));
                    s.note(k, n);
                }),
                RATE as usize,
            ),
        ),
        (
            "RING",
            play(
                &solo(kit(), |s, k| {
                    let n = note(1, 0, 12_000, Stroke::of(Drum::Snare))
                        .velocity(0.9)
                        .curve(Kit::RING, Curve::constant(2.0));
                    s.note(k, n);
                }),
                RATE as usize,
            ),
        ),
        (
            "TUNE",
            play(
                &solo(kit(), |s, k| {
                    let n = note(1, 0, 12_000, Stroke::of(Drum::Snare))
                        .velocity(0.9)
                        .curve(Kit::TUNE, Curve::constant(4.0));
                    s.note(k, n);
                }),
                RATE as usize,
            ),
        ),
        (
            "WIRES",
            play(
                &solo(kit(), |s, k| {
                    s.bind(k, Kit::WIRES, Curve::constant(0.0));
                    s.note(k, note(1, 0, 12_000, Stroke::of(Drum::Snare)).velocity(0.9));
                }),
                RATE as usize,
            ),
        ),
        (
            "OVERHEAD",
            play(
                &solo(kit(), |s, k| {
                    s.bind(k, Kit::OVERHEAD, Curve::constant(2.0));
                    s.note(k, note(1, 0, 12_000, Stroke::of(Drum::Snare)).velocity(0.9));
                }),
                RATE as usize,
            ),
        ),
        (
            "DRIVE",
            play(
                &solo(kit(), |s, k| {
                    s.bind(k, Kit::DRIVE, Curve::constant(12.0));
                    s.note(k, note(1, 0, 12_000, Stroke::of(Drum::Snare)).velocity(0.9));
                }),
                RATE as usize,
            ),
        ),
    ] {
        assert!(render.iter().all(|v| v.is_finite()), "{label} non-finite");
        assert!(
            rms(&diff(&render, &base_snare)) > 1e-3,
            "{label} did not move snare sound"
        );
    }
    // CHOKE Held port chokes a ringing crash mid-note.
    let free_crash = play(
        &solo(kit(), |s, k| {
            s.note(k, note(1, 0, 36_000, Stroke::of(Drum::Crash)).velocity(0.9));
        }),
        RATE as usize,
    );
    let choked_crash = play(
        &solo(kit(), |s, k| {
            let n = note(1, 0, 36_000, Stroke::of(Drum::Crash))
                .velocity(0.9)
                .curve(Kit::CHOKE, Curve::new([(at(0), 0.0), (at(12_000), 1.0)]));
            s.note(k, n);
        }),
        RATE as usize,
    );
    assert!(
        rms(span(&choked_crash, 20_000, 40_000)) < 0.35 * rms(span(&free_crash, 20_000, 40_000)),
        "CHOKE Held port did not choke ringing crash"
    );
    // PEDAL Block port opens a closed hat.
    let closed_hat = play(
        &solo(kit(), |s, k| {
            s.bind(k, Kit::PEDAL, Curve::constant(0.0));
            s.note(k, note(1, 0, 2_000, Stroke::of(Drum::Hat)).velocity(0.9));
        }),
        RATE as usize,
    );
    let open_hat = play(
        &solo(kit(), |s, k| {
            s.bind(k, Kit::PEDAL, Curve::constant(1.0));
            s.note(k, note(1, 0, 2_000, Stroke::of(Drum::Hat)).velocity(0.9));
        }),
        RATE as usize,
    );
    assert!(
        rms(span(&open_hat, 10_000, 30_000)) > 2.5 * rms(span(&closed_hat, 10_000, 30_000)),
        "PEDAL port did not open hat"
    );
}

/// A roll's strokes land where single strokes written on the frames it
/// states would (stroke `k` at the start plus `k / rate` seconds, rounded;
/// every second stroke at 0.88), bit for bit, across quantum ends.
#[test]
fn a_roll_lands_its_strokes_on_their_frames() {
    let (start, len, per) = (1_000i64, 15_000i64, 11.3f32);
    let every = f64::from(RATE) / f64::from(per);
    let rolled = solo(kit(), |s, k| {
        s.note(k, note(1, start, len, Stroke::of(Drum::Snare).roll(per)));
    });
    let written = solo(kit(), |s, k| {
        let mut n = 0u32;
        loop {
            let f = start + (f64::from(n) * every).round() as i64;
            if f >= start + len {
                break;
            }
            let v = if n % 2 == 1 { 0.88 } else { 1.0 };
            s.note(k, note(n + 1, f, 50, Stroke::of(Drum::Snare)).velocity(v));
            n += 1;
        }
        assert_eq!(n, 4);
    });
    let frames = RATE as usize;
    let out = play(&rolled, frames);
    assert!(rms(span(&out, 13_000, 18_000)) > 1e-3, "the fourth stroke");
    assert_same(&out, &play(&written, frames), "rolled against written");
}

/// A kit's ports at their defaults, bound as constants, are the kit with
/// none bound, bit for bit; at their extremes it stays finite and bounded.
#[test]
fn the_kits_ports_are_neutral_at_rest_and_bounded() {
    // (A stroke reads its gain at its strike; a roll at each of its strokes
    // while it is held.)
    let snare = Stroke::of(Drum::Snare);
    laws::reads_as_declared(&kit(), &[snare, snare.roll(13.0)], "kit", &|_| true);
    let frames = 3 * RATE as usize;
    let with = |trims: Option<(f32, f32)>| {
        let song = solo(kit(), |s, k| {
            groove(s, k);
            if let Some((level, tune)) = trims {
                for p in Kit::LEVELS {
                    s.bind(k, p, Curve::constant(level));
                }
                for p in [
                    Kit::KICK_TUNE,
                    Kit::SNARE_TUNE,
                    Kit::HATS_TUNE,
                    Kit::TOMS_TUNE,
                    Kit::CYMBALS_TUNE,
                    Kit::HANDS_TUNE,
                ] {
                    s.bind(k, p, Curve::constant(tune));
                }
            }
        });
        play(&song, frames)
    };
    assert_same(&with(Some((0.0, 0.0))), &with(None), "defaults");
    for (level, tune) in [(-60.0, -12.0), (12.0, 12.0), (12.0, -12.0)] {
        let out = with(Some((level, tune)));
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(
            peak(&out) < EXTREME,
            "{level} dB, {tune} st: {}",
            peak(&out)
        );
    }
}

/// A pool of one roll: a second roll stops the first (a steal, counted), and
/// the first's `Off` after that is nothing; a pool of two holds both.
#[test]
fn a_full_kit_pool_stops_the_oldest_roll() {
    let hits = vec![
        Stroke::of(Drum::Snare).roll(20.0),
        Stroke::of(Drum::HighTom).roll(20.0),
    ];
    let bench = |pool: usize, off: bool| {
        let b = Bench::new(kit(), pool, hits.clone())
            .at(0, Ev::On(1, 0, 1.0, 0))
            .at(10_000, Ev::On(2, 1, 1.0, 0))
            .at(30_000, Ev::Off(2));
        let b = if off { b.at(20_000, Ev::Off(1)) } else { b };
        b.hear(RATE as usize, false)
    };
    let kept = bench(1, false);
    assert_eq!(kept.steals, 1);
    assert_same(
        &bench(1, true).out,
        &kept.out,
        "the stolen roll's Off is nothing",
    );
    assert_eq!(bench(2, false).steals, 0, "a pool of two holds both");
    assert_differ(
        &bench(2, true).out,
        &bench(2, false).out,
        "a held roll's Off stops it",
    );
}

// ---- The guitar ----------------------------------------------------------

fn guitar() -> Guitar {
    Guitar::with(guitar::THALL.patch)
}

/// A chug riff with rests, a chord, a legato slide and a bend.
fn riff(s: &mut SongBuilder, g: NodeRef<Guitar>) {
    for (i, f) in [0i64, 6_000, 9_000, 18_000].iter().enumerate() {
        s.note(g, note(i as u32, *f, 2_500, Pick::at(40.0)));
    }
    for (i, p) in [40.0, 47.0, 52.0].iter().enumerate() {
        s.note(g, note(10 + i as u32, 24_000, 12_000, Pick::at(*p)));
    }
    s.note(g, note(20, 40_000, 8_000, Pick::at(52.0)));
    s.note(g, note(21, 46_000, 8_000, Pick::at(55.0).legato()));
    let bend = Curve::new([(at(0), 0.0), (at(6_000), 2.0)]);
    s.note(
        g,
        note(22, 60_000, 12_000, Pick::at(47.0)).curve(Guitar::PITCH, bend),
    );
}

#[test]
fn the_guitar_keeps_every_instruments_laws() {
    every_law("guitar", &solo(guitar(), riff), 3 * RATE as usize);
    let b = Bench::new(guitar(), 4, vec![Pick::at(45.0)])
        .at(64, Ev::On(1, 0, 1.0, 9_000))
        .at(9_064, Ev::Off(1))
        .at(100_000, Ev::On(2, 0, 1.0, 9_000))
        .at(109_000, Ev::Off(2));
    dormancy_is_honest("guitar", &b, 3 * RATE as usize);
    slicing_is_unheard("guitar", &b, 3 * RATE as usize);
}

/// A picked note sounds while held and is silence, exactly, a second after
/// its `Off`.
#[test]
fn a_guitar_note_sounds_and_ends() {
    let song = solo(guitar(), |s, g| {
        s.note(g, note(1, 0, 12_000, Pick::at(40.0)))
    });
    let out = play(&song, 2 * RATE as usize);
    assert!(rms(span(&out, 0, 12_000)) > 1e-3);
    assert!(span(&out, 60_000, 96_000).iter().all(|v| *v == 0.0));
}

/// The guitar's ownership on a bench, on a preset that glides (the lead):
/// note 1 struck, note 2 struck at frame 12 000 (legato or not), then (or
/// not) note 1's `Off` and a gain on note 1 after note 2 came. Legato: note 2
/// took note 1's string, so both are nothing; picked again: note 1 still
/// rings on its string, so both are heard.
#[test]
fn a_legato_note_takes_the_string_and_a_picked_one_does_not() {
    let hear = |legato: bool, stale: bool| {
        let second = if legato {
            Pick::at(47.0).legato()
        } else {
            Pick::at(47.0)
        };
        let lead = Guitar::with(guitar::LEAD.patch);
        let mut b = Bench::new(lead, 4, vec![Pick::at(45.0), second])
            .at(0, Ev::On(1, 0, 1.0, 48_000))
            .at(12_000, Ev::On(2, 1, 1.0, 48_000));
        if stale {
            b = b.at(20_000, Ev::Off(1));
            b.notes.push((1, Guitar::GAIN.index(), -30.0, 12_032));
        }
        b.hear(RATE as usize, false).out
    };
    assert_same(
        &hear(true, true),
        &hear(true, false),
        "legato: note 1 is no one's",
    );
    assert_differ(
        &hear(false, true),
        &hear(false, false),
        "picked: note 1 rings on",
    );
}

/// A small pool steals by rule: three notes on a pool of two take the
/// oldest held string (a steal, counted); that note's `Off` and gain after
/// are nothing, the second's are heard.
#[test]
fn a_small_guitar_pool_steals_the_oldest() {
    let hits = vec![Pick::at(40.0), Pick::at(47.0), Pick::at(52.0)];
    let hear = |extra: Option<u64>| {
        let mut b = Bench::new(guitar(), 2, hits.clone())
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(4_000, Ev::On(2, 1, 1.0, 96_000))
            .at(8_000, Ev::On(3, 2, 1.0, 96_000));
        if let Some(o) = extra {
            b = b.at(20_000, Ev::Off(o));
            b.notes.push((o, Guitar::GAIN.index(), -30.0, 8_064));
        }
        b.hear(RATE as usize, false)
    };
    let plain = hear(None);
    assert_eq!(plain.steals, 1);
    // A guitar given its strings has that many, whatever the song holds at
    // once: one steals the second of two held notes and the third, eight
    // let all three ring.
    let strung = |n: u16| {
        Bench::new(guitar().strings(n), 2, hits.clone())
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(4_000, Ev::On(2, 1, 1.0, 96_000))
            .at(8_000, Ev::On(3, 2, 1.0, 96_000))
            .hear(RATE as usize, false)
            .steals
    };
    assert_eq!((strung(1), strung(8)), (2, 0), "one string, eight");
    assert_same(
        &hear(Some(1)).out,
        &plain.out,
        "the stolen note is no one's",
    );
    assert_differ(
        &hear(Some(2)).out,
        &plain.out,
        "the second note is still its own",
    );
}

/// A gain on one note of two held at once moves that note alone: the
/// other's fundamental reads the same (within 0.5 dB) with it moved or not,
/// while its own falls by more than 10 dB.
#[test]
fn a_guitar_notes_gain_is_its_own() {
    let hear = |quiet: bool| {
        let song = solo(guitar(), |s, g| {
            s.note(g, note(1, 0, 24_000, Pick::at(40.0)));
            let n = note(2, 2_000, 24_000, Pick::at(47.0));
            let n = if quiet {
                let fall = Curve::new([(at(0), 0.0), (at(4_000), -18.0)]);
                n.curve(Guitar::GAIN, fall)
            } else {
                n
            };
            s.note(g, n);
        });
        fundamentals(&play(&song, RATE as usize), 8_000, 24_000, [82.4, 123.5])
    };
    let ([a, b], [a2, b2]) = (hear(false), hear(true));
    assert!((a2 - a).abs() < 0.5, "the other note moved: {a} to {a2} dB");
    assert!(b - b2 > 10.0, "its own fell only {b} to {b2} dB");
}

/// The power (dB) in a band 16 Hz wide around each of `hz` in the mono sum of
/// frames `from..to` of interleaved stereo.
fn fundamentals<const N: usize>(x: &[f32], from: usize, to: usize, hz: [f32; N]) -> [f32; N] {
    let mono: Vec<f32> = span(x, from, to)
        .chunks(2)
        .map(|f| 0.5 * f.iter().sum::<f32>())
        .collect();
    let bands = hz.map(|h| (h - 8.0, h + 8.0));
    let p = dsp::measure::band_power(&mono, RATE as f32, 8_192, 2_048, &bands);
    let mut out = [0.0; N];
    for (o, v) in out.iter_mut().zip(p) {
        *o = 10.0 * v.max(1e-20).log10();
    }
    out
}

/// The guitar's ports at their defaults (the node's bound, a note's as its
/// own curve) are the guitar with none, bit for bit; at their extremes it
/// stays finite and bounded.
/// A guitar of one take is the same on both sides, to the bit, and one amp
/// plays it as two would, to the bit; a doubled one's sides differ, and it has
/// an amp a side.
#[test]
fn one_take_is_one_signal_and_needs_one_amp() {
    use crate::instruments::node::guitar;
    let score = |s: &mut SongBuilder, g| {
        s.note(g, note(1, 0, 9_000, Pick::at(40.0)));
        s.note(
            g,
            note(2, 9_000, 3_000, Pick::at(40.0).touch(dsp::Touch::Muted)),
        );
        s.note(
            g,
            note(3, 13_000, 9_000, Pick::at(52.0).touch(dsp::Touch::Tremolo)),
        );
        s.note(
            g,
            note(4, 23_000, 12_000, Pick::at(47.0)).curve(Guitar::PALM, Curve::constant(0.3)),
        );
    };
    let sides = |x: &[f32], side: usize| -> Vec<u32> {
        x.iter()
            .skip(side)
            .step_by(2)
            .map(|v| v.to_bits())
            .collect()
    };
    for p in guitar::PRESETS.iter().chain(guitar::PLAYED) {
        let g = Guitar::with(p.patch);
        let dry = play(&solo(g, score), RATE as usize);
        let one = sides(&dry, 0) == sides(&dry, 1);
        assert_eq!(one, g.takes() == 1, "{}: its sides going in", p.name);
        let Some(v) = p.patch.voicing else { continue };
        let mut s = SongBuilder::new(map());
        let (node, sound) = guitar::rigged(&mut s, g);
        s.output_pair(sound, [0, 1]);
        score(&mut s, node);
        let heard = play(&s.build().unwrap(), RATE as usize);
        // (By hand: each side of what went in through an amp of its own.)
        let mut two = [
            dsp::guitar::rig(RATE as f32, v),
            dsp::guitar::rig(RATE as f32, v),
        ];
        let hand: Vec<f32> = (dry.iter().enumerate())
            .map(|(i, x)| dsp::Part::run(&mut two[i % 2], *x))
            .collect();
        assert!(peak(&heard) > 0.01, "{} is heard", p.name);
        // (The song's comes late by what the engine says the amp is late.)
        let late = heard.iter().position(|v| *v != 0.0).unwrap() / 2;
        let due = hand.iter().position(|v| *v != 0.0).unwrap() / 2;
        let shift = 2 * late.abs_diff(due);
        let (a, b) = if late >= due {
            (&heard[shift..], &hand[..])
        } else {
            (&heard[..], &hand[shift..])
        };
        let n = a.len().min(b.len());
        assert!(
            a[..n]
                .iter()
                .zip(&b[..n])
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "{}: not the sound of an amp a side",
            p.name
        );
    }
}

#[test]
fn the_guitars_ports_are_neutral_at_rest_and_bounded() {
    laws::reads_as_declared(&guitar(), &[Pick::at(40.0)], "guitar", &|_| true);
    let with = |ports: Option<[f32; 5]>| {
        let song = solo(guitar(), |s, g| {
            let n = note(1, 0, 12_000, Pick::at(40.0));
            let n = match ports {
                Some([b, r, m, pitch, gain]) => {
                    s.bind(g, Guitar::BRIGHT, Curve::constant(b));
                    s.bind(g, Guitar::RING, Curve::constant(r));
                    s.bind(g, Guitar::MUTE, Curve::constant(m));
                    n.curve(Guitar::PITCH, Curve::constant(pitch))
                        .curve(Guitar::GAIN, Curve::constant(gain))
                }
                None => n,
            };
            s.note(g, n);
            s.note(g, note(2, 13_000, 2_000, Pick::at(47.0)));
        });
        play(&song, RATE as usize)
    };
    assert_same(
        &with(Some([0.0, 1.0, 1.0, 0.0, 0.0])),
        &with(None),
        "defaults",
    );
    for p in [
        [-1.0, 0.1, 0.25, -24.0, -60.0],
        [1.0, 4.0, 4.0, 24.0, 12.0],
        [1.0, 0.1, 4.0, -24.0, 12.0],
    ] {
        let out = with(Some(p));
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(peak(&out) < EXTREME, "{p:?}: {}", peak(&out));
    }
}

// ---- The wobble ----------------------------------------------------------

fn wobble() -> Wobble {
    Wobble::new(wobble::WOBBLE)
}

fn wub(pitch: f32, mouth: Mouth) -> Wub {
    Wub { pitch, mouth }
}

fn wubs(s: &mut SongBuilder, w: NodeRef<Wobble>) {
    s.note(w, note(1, 0, 24_000, wub(28.0, Mouth::TwoWubs)));
    s.note(w, note(2, 20_000, 12_000, wub(31.0, Mouth::Opening)));
    let shut = Curve::new([(at(0), 0.0), (at(6_000), 1.0)]);
    s.note(
        w,
        note(3, 40_000, 12_000, wub(26.0, Mouth::Wub)).curve(Wobble::MOUTH, shut),
    );
}

#[test]
fn the_wobble_keeps_every_instruments_laws() {
    every_law("wobble", &solo(wobble(), wubs), 2 * RATE as usize);
    let b = Bench::new(wobble(), 1, vec![wub(28.0, Mouth::Wub)])
        .at(64, Ev::On(1, 0, 1.0, 12_000))
        .at(12_064, Ev::Off(1))
        .at(90_000, Ev::On(2, 0, 1.0, 12_000))
        .at(102_000, Ev::Off(2));
    dormancy_is_honest("wobble", &b, 3 * RATE as usize);
    slicing_is_unheard("wobble", &b, 3 * RATE as usize);
}

#[test]
fn a_wub_sounds_and_ends() {
    let song = solo(wobble(), |s, w| {
        s.note(w, note(1, 0, 12_000, wub(28.0, Mouth::Open)));
    });
    let out = play(&song, 2 * RATE as usize);
    assert!(rms(span(&out, 0, 12_000)) > 1e-3);
    assert!(span(&out, 48_000, 96_000).iter().all(|v| *v == 0.0));
}

/// A wobble is legato always: a note struck over another takes the player
/// (not a steal), and the old note's `Off` and values after are nothing.
#[test]
fn a_wobble_note_struck_over_another_takes_it() {
    let hear = |stale: bool| {
        let hits = vec![wub(28.0, Mouth::Wub), wub(33.0, Mouth::Open)];
        let mut b = Bench::new(wobble(), 2, hits)
            .at(0, Ev::On(1, 0, 1.0, 24_000))
            .at(12_000, Ev::On(2, 1, 1.0, 24_000))
            .at(36_000, Ev::Off(2));
        if stale {
            b = b.at(18_000, Ev::Off(1));
            b.notes.push((1, Wobble::MOUTH.index(), 1.0, 12_032));
            b.notes.push((1, Wobble::PITCH.index(), 7.0, 12_032));
        }
        b.hear(RATE as usize, false)
    };
    let plain = hear(false);
    assert_eq!(plain.steals, 0, "a take-over is the rule, not a steal");
    assert_same(&hear(true).out, &plain.out, "the old note's Off and values");
}

/// A mouth driven on its port is that mouth, past the note's own gesture:
/// two notes of different gestures with the same mouth driven sound the same.
#[test]
fn a_driven_mouth_is_the_mouth() {
    // (A note from frame 17 for 24 031 frames, off the quantum's grid; its
    // mouth as written on it, as bound for every note, or neither.)
    let (from, len) = (17i64, 24_031i64);
    let ramp = || Curve::new([(at(0), 0.1), (at(len), 0.9)]);
    let bound_ramp = || Curve::new([(at(from), 0.1), (at(from + len), 0.9)]);
    let hear = |mouth: Mouth,
                own: Option<Curve<crate::song::Ratio>>,
                bound: Option<Curve<crate::song::Ratio>>| {
        let song = solo(wobble(), |s, w| {
            let n = note(1, from, len, wub(28.0, mouth));
            let n = match own {
                Some(c) => n.curve(Wobble::MOUTH, c),
                None => n,
            };
            if let Some(c) = bound {
                s.bind(w, Wobble::MOUTH, c);
            }
            s.note(w, n);
        });
        play(&song, RATE as usize)
    };
    // A shut note's mouth is what drives it, sample by sample: its own
    // curve, or the same curve bound for every note, alike.
    assert_same(
        &hear(Mouth::Shut, Some(ramp()), None),
        &hear(Mouth::Shut, None, Some(bound_ramp())),
        "a note's own mouth and the same mouth bound",
    );
    // A note's own curve is over what is bound.
    assert_same(
        &hear(Mouth::Shut, Some(ramp()), Some(Curve::constant(-1.0))),
        &hear(Mouth::Shut, Some(ramp()), None),
        "a note's own mouth over the bound one",
    );
    // Both ends with no note's own: -1 shuts an open note (as a shut one
    // sounds), 1 opens a shut one.
    assert_same(
        &hear(Mouth::Open, None, Some(Curve::constant(-1.0))),
        &hear(Mouth::Shut, None, None),
        "an open note shut",
    );
    assert_differ(
        &hear(Mouth::Shut, None, Some(Curve::constant(1.0))),
        &hear(Mouth::Shut, None, None),
        "a shut note opened",
    );
    // Let go, a note whose mouth is bound follows it through its release:
    // the release under a mouth that keeps moving is not the release under
    // one held where it was at the `Off`.
    let off = 12_017i64;
    let released = |moving: bool| {
        let song = solo(wobble(), |s, w| {
            let ride = if moving {
                Curve::new([(at(0), 0.2), (at(off), 0.5), (at(off + 9_600), 1.0)])
            } else {
                Curve::new([(at(0), 0.2), (at(off), 0.5)])
            };
            s.bind(w, Wobble::MOUTH, ride);
            s.note(w, note(1, from, off - from, wub(28.0, Mouth::Shut)));
        });
        play(&song, RATE as usize)
    };
    let (moving, held) = (released(true), released(false));
    let at_off = 2 * off as usize;
    assert_same(&moving[..at_off], &held[..at_off], "before the Off");
    assert_differ(
        &moving[at_off..],
        &held[at_off..],
        "the release follows the mouth",
    );
    // A note with its own mouth keeps it through its release, wherever what
    // is bound happens to be at its `Off`: its own 0.5, let go where the
    // bound ride is 0.5 too, then rides open; its release is the release
    // with nothing bound.
    let own_over = |bound: bool| {
        let song = solo(wobble(), |s, w| {
            if bound {
                let ride = Curve::new([(at(0), 0.5), (at(off), 0.5), (at(off + 9_600), 1.0)]);
                s.bind(w, Wobble::MOUTH, ride);
            }
            let n = note(1, from, off - from, wub(28.0, Mouth::Shut));
            s.note(w, n.curve(Wobble::MOUTH, Curve::constant(0.5)));
        });
        play(&song, RATE as usize)
    };
    assert_same(
        &own_over(true),
        &own_over(false),
        "its own mouth through its release",
    );
}

#[test]
fn the_wobbles_ports_are_neutral_at_rest_and_bounded() {
    laws::reads_as_declared(&wobble(), &[wub(28.0, Mouth::Wub)], "wobble", &|_| true);
    let with = |ports: Option<[f32; 6]>| {
        let song = solo(wobble(), |s, w| {
            let n = note(1, 0, 24_000, wub(28.0, Mouth::TwoWubs));
            let n = match ports {
                Some([m, p, g, d, f, t]) => {
                    s.bind(w, Wobble::DRIVE, Curve::constant(d));
                    s.bind(w, Wobble::FOLD, Curve::constant(f));
                    s.bind(w, Wobble::THROAT, Curve::constant(t));
                    n.curve(Wobble::MOUTH, Curve::constant(m))
                        .curve(Wobble::PITCH, Curve::constant(p))
                        .curve(Wobble::GAIN, Curve::constant(g))
                }
                None => n,
            };
            s.note(w, n);
        });
        play(&song, RATE as usize)
    };
    assert_same(
        &with(Some([0.0, 0.0, 0.0, 0.0, 0.0, 0.0])),
        &with(None),
        "defaults",
    );
    for p in [
        [-1.0, -24.0, -60.0, -24.0, -1.0, -1.0],
        [1.0, 24.0, 12.0, 24.0, 1.0, 1.0],
        [1.0, -24.0, 12.0, 24.0, -1.0, 1.0],
        [-1.0, 24.0, 12.0, 24.0, 1.0, 1.0],
    ] {
        let out = with(Some(p));
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(peak(&out) < EXTREME, "{p:?}: {}", peak(&out));
    }
}

// ---- The pad -------------------------------------------------------------

fn pad() -> Pad {
    Pad::with(pad::DARK.pad)
}

fn swell(pitch: f32) -> Swell {
    Swell { pitch }
}

fn swells(s: &mut SongBuilder, p: NodeRef<Pad>) {
    for (i, pitch) in [52.0, 55.0, 59.0].iter().enumerate() {
        s.note(p, note(i as u32, 0, 48_000, swell(*pitch)));
    }
    s.note(p, note(5, 30_000, 30_000, swell(64.0)));
}

#[test]
fn the_pad_keeps_every_instruments_laws() {
    every_law("pad", &solo(pad(), swells), 7 * RATE as usize);
    let b = Bench::new(pad(), 2, vec![swell(52.0)])
        .at(64, Ev::On(1, 0, 1.0, 12_000))
        .at(12_064, Ev::Off(1))
        .at(400_000, Ev::On(2, 0, 1.0, 12_000))
        .at(412_000, Ev::Off(2));
    dormancy_is_honest("pad", &b, 10 * RATE as usize);
    slicing_is_unheard("pad", &b, 10 * RATE as usize);
}

#[test]
fn a_swell_sounds_and_ends() {
    let song = solo(pad(), |s, p| s.note(p, note(1, 0, 48_000, swell(52.0))));
    let out = play(&song, 8 * RATE as usize);
    assert!(rms(span(&out, 24_000, 48_000)) > 1e-3);
    let n = out.len() / 2;
    assert!(span(&out, n - 24_000, n).iter().all(|v| *v == 0.0));
}

/// A pad never hands a voice on: a note struck over another leaves it
/// sounding, so the first's `Off` is heard; a pool of one steals it
/// (counted), and then its `Off` and values are nothing.
#[test]
fn a_pad_note_keeps_its_voice_until_stolen() {
    let hear = |pool: usize, stale: bool| {
        let mut b = Bench::new(pad(), pool, vec![swell(52.0), swell(59.0)])
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(12_000, Ev::On(2, 1, 1.0, 96_000));
        if stale {
            b = b.at(24_000, Ev::Off(1));
            b.notes.push((1, Pad::GAIN.index(), -30.0, 12_032));
        }
        b.hear(RATE as usize, false)
    };
    assert_differ(
        &hear(2, true).out,
        &hear(2, false).out,
        "two voices: note 1 rings on",
    );
    let stolen = hear(1, false);
    assert_eq!(stolen.steals, 1);
    assert_same(
        &hear(1, true).out,
        &stolen.out,
        "stolen: note 1 is no one's",
    );
}

/// A cloud pad's note at the pitch of a voice still sounding goes on with
/// that voice: struck over a held note of its pitch at its velocity, it is
/// that note held on, bit for bit (the note before's `Off` reaches nothing),
/// and nothing is stolen; a plain pad's note of one pitch is a voice of its
/// own. The engine's laws hold over a cloud whose chords share a tone.
#[test]
fn a_cloud_pads_same_pitch_note_continues_its_voice() {
    let held = |p: Pad| {
        Bench::new(p, 2, vec![swell(52.0)])
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(40_000, Ev::Off(1))
            .hear(RATE as usize, false)
    };
    let over = |p: Pad| {
        Bench::new(p, 2, vec![swell(52.0)])
            .at(0, Ev::On(1, 0, 1.0, 24_000))
            .at(12_000, Ev::On(2, 0, 1.0, 96_000))
            .at(24_000, Ev::Off(1))
            .at(40_000, Ev::Off(2))
            .hear(RATE as usize, false)
    };
    let cloud = Pad::of(pad::DARK_PADS);
    let went_on = over(cloud);
    assert_eq!(went_on.steals, 0);
    assert_same(&went_on.out, &held(cloud).out, "a cloud's note goes on");
    let plain = Pad::with(pad::DARK_PADS.pad);
    assert_differ(
        &over(plain).out,
        &held(plain).out,
        "a plain pad's is its own",
    );
    // (The engine's laws over a cloud whose chords share a tone.)
    let shared = solo(cloud, |s, p| {
        swells(s, p);
        s.note(p, note(6, 20_000, 40_000, swell(55.0)));
    });
    every_law("cloud pad", &shared, 7 * RATE as usize);
}

/// Pitch, gain and brightness on one note of two move that note alone:
/// the other's fundamental reads the same (within 0.5 dB), while its own
/// (bent two semitones away, 9 dB down) falls by more than 10 dB.
#[test]
fn a_pad_notes_expression_is_its_own() {
    let hear = |moved: bool| {
        let song = solo(pad(), |s, p| {
            s.note(p, note(1, 0, 48_000, swell(52.0)));
            let n = note(2, 0, 48_000, swell(59.0));
            let n = if moved {
                n.curve(Pad::PITCH, Curve::new([(at(0), 0.0), (at(12_000), 2.0)]))
                    .curve(Pad::GAIN, Curve::constant(-9.0))
                    .curve(Pad::BRIGHT, Curve::constant(0.5))
            } else {
                n
            };
            s.note(p, n);
        });
        fundamentals(&play(&song, RATE as usize), 16_000, 48_000, [164.8, 246.9])
    };
    let ([a, b], [a2, b2]) = (hear(false), hear(true));
    assert!((a2 - a).abs() < 0.5, "the other note moved: {a} to {a2} dB");
    assert!(b - b2 > 10.0, "its own fell only {b} to {b2} dB");
}

#[test]
fn the_pads_ports_are_neutral_at_rest_and_bounded() {
    laws::reads_as_declared(&pad(), &[swell(52.0)], "pad", &|_| true);
    let with = |ports: Option<[f32; 6]>| {
        let song = solo(pad(), |s, p| {
            let n = note(1, 0, 24_000, swell(52.0));
            let n = match ports {
                Some([pitch, gain, bright, spread, attack, release]) => {
                    s.bind(p, Pad::SPREAD, Curve::constant(spread));
                    s.bind(p, Pad::ATTACK, Curve::constant(attack));
                    s.bind(p, Pad::RELEASE, Curve::constant(release));
                    n.curve(Pad::PITCH, Curve::constant(pitch))
                        .curve(Pad::GAIN, Curve::constant(gain))
                        .curve(Pad::BRIGHT, Curve::constant(bright))
                }
                None => n,
            };
            s.note(p, n);
        });
        play(&song, 2 * RATE as usize)
    };
    assert_same(
        &with(Some([0.0, 0.0, 0.0, 1.0, 1.0, 1.0])),
        &with(None),
        "defaults",
    );
    for p in [
        [-24.0, -60.0, -1.0, 0.0, 0.05, 0.05],
        [24.0, 12.0, 1.0, 4.0, 4.0, 2.0],
    ] {
        let out = with(Some(p));
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(peak(&out) < EXTREME, "{p:?}: {}", peak(&out));
    }
}

// ---- The catalogue -------------------------------------------------------

/// Every preset of the four families builds, plays each of its hit kinds,
/// and stays finite and under [`LOUDEST`].
#[test]
fn every_preset_plays_every_hit_finite_and_bounded() {
    let check = |name: &str, song: Song, frames: usize| {
        let out = play(&song, frames);
        assert!(out.iter().all(|v| v.is_finite()), "{name}");
        assert!(peak(&out) > 1e-4, "{name}: silent");
        assert!(peak(&out) < LOUDEST, "{name}: {}", peak(&out));
    };
    // (Every touch there is: a new one is a compile error here until
    // listed.)
    let every = |t: Touch| match t {
        Touch::Picked
        | Touch::Dead
        | Touch::Harmonic
        | Touch::Bend(_)
        | Touch::Slide(_)
        | Touch::Up
        | Touch::Tremolo
        | Touch::Finger
        | Touch::Muted => t,
    };
    let touches = [
        Touch::Picked,
        Touch::Dead,
        Touch::Harmonic,
        Touch::Bend(2),
        Touch::Slide(-3),
        Touch::Up,
        Touch::Tremolo,
        Touch::Finger,
        Touch::Muted,
    ]
    .map(every);
    for p in guitar::PRESETS {
        let song = solo(Guitar::with(p.patch), |s, g| {
            for (i, t) in touches.iter().enumerate() {
                let f = 8_000 * i as i64;
                s.note(g, note(i as u32, f, 6_000, Pick::at(45.0).touch(*t)));
            }
            s.note(g, note(30, 42_000, 6_000, Pick::at(47.0).legato()));
        });
        check(p.name, song, RATE as usize);
    }
    let mouths = [
        Mouth::Wub,
        Mouth::Opening,
        Mouth::Closing,
        Mouth::Open,
        Mouth::Shut,
        Mouth::Swell,
        Mouth::TwoWubs,
        Mouth::SlowToFast,
        Mouth::FastToSlow,
    ];
    for p in wobble::PRESETS {
        let song = solo(Wobble::new(*p), |s, w| {
            for (i, m) in mouths.iter().enumerate() {
                s.note(w, note(i as u32, 12_000 * i as i64, 10_000, wub(29.0, *m)));
            }
        });
        check(p.name, song, 3 * RATE as usize);
    }
    for p in pad::PRESETS {
        let song = solo(Pad::with(p.pad), |s, n| {
            s.note(n, note(1, 0, 24_000, swell(57.0)));
        });
        check(p.name, song, RATE as usize);
    }
    for p in kit::PRESETS {
        let song = solo(Kit::new(*p), |s, k| {
            for (i, d) in Drum::ALL.iter().enumerate() {
                s.note(k, note(i as u32, 2_000 * i as i64, 100, Stroke::of(*d)));
            }
        });
        check(p.name, song, RATE as usize);
    }
}

/// Every drum's own word names it; a word that is no drum's names none.
#[test]
fn drum_words_resolve() {
    for d in Drum::ALL {
        assert_eq!(Drum::named(d.word()), Some(d));
    }
    assert_eq!(Drum::named("boom"), Some(Drum::Kick));
    assert_eq!(Drum::named("nothing"), None);
}

// ---- The band through the desk -------------------------------------------

use crate::fx::desk::{Desk, LOW_MONO, Space, Track};
use crate::song::{Lfo, Map, Source, Wave};

/// What a band song is made with: the wobble's drive moved by an oscillator
/// (an effect's movement), sends into the room and the echo, whether the
/// kicks duck the bass, the faders' level (dB), and whether the kit plays
/// its kicks.
#[derive(Clone, Copy)]
struct Made {
    moves: bool,
    sends: bool,
    duck: bool,
    hot: f32,
    kicks: bool,
}

const PLAIN_BAND: Made = Made {
    moves: false,
    sends: false,
    duck: true,
    hot: 0.0,
    kicks: true,
};

/// The kick frames of [`band`]'s kit.
const KICKS: [i64; 3] = [6_000, 30_000, 54_000];

/// A kit, a wobble bass, a guitar through its rig and a pad through its
/// ensemble, each through a strip of one desk (the kit a strip a group); the
/// bass's fader is also on channels 2 and 3.
fn band(m: Made) -> Song {
    let mut s = SongBuilder::new(map());
    let desk = Desk::new(&mut s, Space::default());
    let k = s.add(kit());
    let w = s.add(wobble());
    let (g, sound) = guitar::rigged(&mut s, guitar());
    let (p, e) = pad::ensembled(&mut s, pad());
    let sent = |db: f32| m.sends.then_some(db);
    let level = |t: Track| Track {
        level: t.level + m.hot,
        ..t
    };
    kit::mixed(&desk, &mut s, k, |group| {
        level(if group == Group::Kick {
            Track::LOW
        } else {
            Track {
                room: sent(-14.0),
                ..Track::PLAIN
            }
        })
    });
    let bass = if m.duck {
        desk.pumped(&mut s, w.pair(), level(Track::LOW), kit::kick_pump(k))
    } else {
        desk.track(&mut s, w.pair(), level(Track::LOW))
    };
    s.output(bass.fader(), 0, 2);
    s.output(bass.fader(), 1, 3);
    let gtr = Track {
        pan: -0.3,
        room: sent(-12.0),
        echo: sent(-16.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, sound, level(gtr));
    let pads = Track {
        level: -6.0,
        room: sent(-8.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, e, level(pads));
    // The writing: a setting (kept dry), the notes.
    s.bind(k, Kit::KICK_LEVEL, Curve::constant(2.0));
    if m.moves {
        let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::ratio(1, 4).unwrap())]);
        s.bind(w, Wobble::DRIVE, Source::lfo(lfo, Map::onto(-6.0, 12.0)));
    }
    if m.kicks {
        for (i, f) in KICKS.iter().enumerate() {
            s.note(k, note(i as u32, *f, 100, Stroke::of(Drum::Kick)));
        }
    }
    s.note(k, note(10, 18_000, 100, Stroke::of(Drum::Snare)));
    s.note(k, note(11, 42_000, 100, Stroke::of(Drum::Snare)));
    for i in 0..20 {
        s.note(
            k,
            note(20 + i, 3_000 * i as i64, 100, Stroke::of(Drum::Hat)),
        );
    }
    s.note(w, note(200, 0, 60_000, wub(28.0, Mouth::TwoWubs)));
    for (i, f) in [0i64, 6_000, 12_000, 30_000, 36_000].iter().enumerate() {
        s.note(g, note(300 + i as u32, *f, 2_500, Pick::at(40.0)));
    }
    s.note(p, note(400, 0, 60_000, swell(52.0)));
    s.build().unwrap()
}

/// Frames to hear of a band.
const BAND_FRAMES: usize = 3 * RATE as usize;

/// The master holds its true-peak ceiling: the band 18 dB too hot never
/// reads over it between the samples (as [`dsp::measure::true_peak_at_most`]
/// reads what the limiter promises).
#[test]
fn the_master_holds_its_true_peak_ceiling() {
    let song = band(Made {
        hot: 18.0,
        sends: true,
        ..PLAIN_BAND
    });
    let out: Vec<f32> = render(&song, BAND_FRAMES, 4)
        .unwrap()
        .chunks(4)
        .flat_map(|f| [f[0], f[1]])
        .collect();
    let ceiling = 10f32.powf(dsp::MasterSettings::BAND.ceiling_db / 20.0);
    let most = dsp::measure::true_peak_at_most(&out);
    assert!(rms(&out) > 0.1, "hot: {}", rms(&out));
    assert!(most <= ceiling * 1.0001, "{most} over {ceiling}");
}

/// Low-mono leaves no side under its corner: a wide pad played low through a
/// strip with it has its side under half the corner at least 20 dB under the
/// same strip's without it, and its mid there within 0.5 dB.
#[test]
fn low_mono_leaves_the_side_empty_below_the_corner() {
    let hear = |low_mono: bool| {
        let mut s = SongBuilder::new(map());
        let desk = Desk::new(&mut s, Space::default());
        let p = s.add(pad());
        let t = Track {
            low_mono,
            ..Track::PLAIN
        };
        let strip = desk.track(&mut s, p.pair(), t);
        s.output(strip.fader(), 0, 2);
        s.output(strip.fader(), 1, 3);
        for (i, pitch) in [28.0, 35.0, 40.0].iter().enumerate() {
            s.note(p, note(i as u32, 0, 96_000, swell(*pitch)));
        }
        let out = render(&s.build().unwrap(), 2 * RATE as usize, 4).unwrap();
        let (mut mid, mut side) = (Vec::new(), Vec::new());
        for f in out.chunks(4).skip(48_000) {
            mid.push(0.5 * (f[2] + f[3]));
            side.push(0.5 * (f[2] - f[3]));
        }
        let low = [(20.0, 0.5 * LOW_MONO)];
        let band = |x: &[f32]| {
            let p = dsp::measure::band_power(x, RATE as f32, 8_192, 2_048, &low);
            10.0 * p.first().copied().unwrap_or(0.0).max(1e-20).log10()
        };
        (band(&mid), band(&side))
    };
    let ((mid, side), (mid_m, side_m)) = (hear(false), hear(true));
    assert!(side > -60.0, "the pad is wide down there: {side} dB");
    assert!(side - side_m >= 20.0, "side {side} to {side_m} dB");
    assert!((mid - mid_m).abs() < 0.5, "mid {mid} to {mid_m} dB");
}

/// The bass's fader (channels 2 and 3) as the band makes it.
fn bass_of(song: &Song) -> Vec<f32> {
    render(song, BAND_FRAMES, 4)
        .unwrap()
        .chunks(4)
        .flat_map(|f| [f[2], f[3]])
        .collect()
}

/// A kick's onset ducks the bass on the kick's own frame, with no lag: the
/// bass is itself, bit for bit, until that frame (late by the song's
/// latency, as everything is), and lower from it on; a snare's does not
/// duck: a kit with no kicks leaves the bass as it is, edge or no edge.
#[test]
fn the_kick_ducks_the_bass_on_its_frame_and_the_snare_does_not() {
    let ducked = band(PLAIN_BAND);
    let free = band(Made {
        duck: false,
        ..PLAIN_BAND
    });
    let late = ducked.latency() as usize;
    let (d, f) = (bass_of(&ducked), bass_of(&free));
    let kick = KICKS[0] as usize + late;
    assert_same(span(&d, 0, kick), span(&f, 0, kick), "before the kick");
    let (a, b) = (span(&d, kick, kick + 64), span(&f, kick, kick + 64));
    assert!(
        rms(a) < 0.7 * rms(b),
        "ducked from its frame: {} of {}",
        rms(a),
        rms(b)
    );
    let no_kicks = |duck| {
        bass_of(&band(Made {
            duck,
            kicks: false,
            ..PLAIN_BAND
        }))
    };
    assert_same(&no_kicks(true), &no_kicks(false), "snares duck nothing");
}

/// A band made dry is the band written by hand without its effects: no
/// sends (so silent returns), no oscillator on the bass's drive; its mix
/// stages (strips, the ducker, the master), its rig and ensemble (kept dry),
/// its settings and its notes as they were.
#[test]
fn a_dry_band_is_the_band_without_its_effects() {
    let wet = band(Made {
        moves: true,
        sends: true,
        ..PLAIN_BAND
    });
    let dry = wet.dry().unwrap();
    let by_hand = band(PLAIN_BAND);
    let (d, h) = (play(&dry, BAND_FRAMES), play(&by_hand, BAND_FRAMES));
    assert!(rms(&h) > 1e-3);
    assert_same(&d, &h, "dry against by hand");
    assert_differ(&play(&wet, BAND_FRAMES), &h, "the effects are heard wet");
}

// ---- Review round 1: each lead a law that failed first ---------------------

/// The frames from the start until `steals_of` has heard `frames` frames of
/// `song`: the steals the engine counted.
fn steals_of(song: &Song, frames: usize) -> u64 {
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    host.seek_at(song, EngineFrame(0), SongFrame(0)).unwrap();
    let mut r = Render::new(engine);
    let mut out = vec![0.0; frames.div_ceil(Q) * Q * 4];
    r.pull(&mut out, 2);
    host.read().map_or(u64::MAX, |r| r.steals)
}

/// The power at `hz` of the mono sum of interleaved stereo `x` over windows
/// of 2 048 frames every 256: where it first reaches a quarter of its most,
/// in frames.
fn onset(x: &[f32], hz: f32) -> usize {
    let mono: Vec<f32> = x.chunks(2).map(|f| f.iter().sum::<f32>()).collect();
    let w = 2_048;
    let k = 2.0 * (std::f32::consts::TAU * hz / RATE as f32).cos();
    let power: Vec<f32> = (0..mono.len().saturating_sub(w))
        .step_by(256)
        .map(|a| {
            let (mut s1, mut s2) = (0.0f32, 0.0f32);
            for x in mono.get(a..a + w).unwrap_or(&[]) {
                let s0 = x + k * s1 - s2;
                (s2, s1) = (s1, s0);
            }
            s1 * s1 + s2 * s2 - k * s1 * s2
        })
        .collect();
    let most = power.iter().fold(0.0f32, |m, p| m.max(*p));
    power
        .iter()
        .position(|p| *p >= 0.25 * most)
        .unwrap_or(usize::MAX)
        * 256
}

/// A1. Three notes on a pool of two, the third picking the second's pitch
/// again (or sliding legato from it): the hand re-picks that string, and the
/// first note keeps its own, so its `Off` still lets it go: the same as on a
/// pool of four, no steal, silence at the end.
#[test]
fn a_repicked_string_leaves_every_other_note_its_own() {
    for (preset, third) in [
        (guitar::GUITAR, Pick::at(47.0)),
        (guitar::LEAD, Pick::at(49.0).legato()),
    ] {
        let hear = |pool: usize| {
            Bench::new(
                Guitar::with(preset.patch),
                pool,
                vec![Pick::at(40.0), Pick::at(47.0), third],
            )
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(4_000, Ev::On(2, 1, 1.0, 96_000))
            .at(8_000, Ev::On(3, 2, 1.0, 96_000))
            .at(12_000, Ev::Off(1))
            .at(16_000, Ev::Off(2))
            .at(16_000, Ev::Off(3))
            .hear(4 * RATE as usize, false)
        };
        let (small, big) = (hear(2), hear(4));
        assert_eq!(small.steals, 0, "{}", preset.name);
        assert_same(
            &small.out,
            &big.out,
            &format!("{}: a pool of two against four", preset.name),
        );
        let n = small.out.len() / 2;
        assert!(
            span(&small.out, n - 4_800, n).iter().all(|v| *v == 0.0),
            "{}: every string let go",
            preset.name
        );
    }
}

/// A2. A bend struck as a note of its own at the pitch another note holds
/// takes that string (the hand picks it again, then bends it): its `Off`
/// reaches it, and the old note's `Off` after that is nothing.
#[test]
fn a_same_pitch_bend_is_a_note_of_its_own() {
    let hits = vec![Pick::at(40.0), Pick::at(40.0).touch(Touch::Bend(2))];
    let hear = |off_new: bool, off_old: bool| {
        let mut b = Bench::new(Guitar::with(guitar::GUITAR.patch), 4, hits.clone())
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(12_000, Ev::On(2, 1, 1.0, 12_000));
        if off_new {
            b = b.at(24_000, Ev::Off(2));
        }
        if off_old {
            b = b.at(30_000, Ev::Off(1));
        }
        b.hear(RATE as usize * 3 / 2, false).out
    };
    let plain = hear(false, false);
    assert_differ(&hear(true, false), &plain, "the bend's own Off reaches it");
    assert_same(
        &hear(false, true),
        &plain,
        "the old note's Off after the bend took its string",
    );
}

/// A8, E. Seventeen notes struck on one frame strum low to high on the way
/// down whatever order they come in: the lowest, written last, sounds
/// sixteen strokes before the highest, written first. (The highest is a
/// pitch no lower note's octaves, twelfths or two octaves reach, so its band
/// is its own.)
#[test]
fn a_downstroke_strums_low_to_high_whatever_the_order_written() {
    let mut slow = guitar::GUITAR;
    slow.patch.strum = 0.02;
    // (The lowest an octave under every other: its band is its own too.)
    let middle = [
        42.0, 43.0, 44.0, 45.0, 46.0, 47.0, 49.0, 51.0, 52.0, 54.0, 55.0, 57.0, 58.0, 59.0, 61.0,
    ];
    let pitches: Vec<f32> = std::iter::once(30.0)
        .chain(middle)
        .chain(std::iter::once(84.0))
        .collect();
    assert_eq!(pitches.len(), 17);
    let song = solo(Guitar::with(slow.patch), |s, g| {
        for (i, p) in pitches.iter().enumerate() {
            // (Ids from the highest: the engine strikes the lowest last.)
            let id = (pitches.len() - i) as u32;
            s.note(g, note(id, 0, 48_000, Pick::at(*p)));
        }
    });
    let out = play(&song, RATE as usize);
    let (low, high) = (onset(&out, dsp::hz(30.0)), onset(&out, dsp::hz(84.0)));
    let step = (0.02 * RATE as f32) as usize;
    assert!(low + 10 * step < high, "lowest at {low}, highest at {high}");
}

/// A8. Forty-nine guitar notes held at once on distinct pitches: the
/// compiled pool holds them all, and nothing is stolen.
#[test]
fn forty_nine_guitar_notes_steal_nothing() {
    let song = solo(Guitar::with(guitar::GUITAR.patch), |s, g| {
        for k in 0..49 {
            s.note(g, note(k + 1, 0, 24_000, Pick::at(30.0 + k as f32)));
        }
    });
    assert_eq!(steals_of(&song, RATE as usize / 2), 0);
}

/// A9. A preset strummed slower than anything can be (its strum the largest
/// float) plays, finite, does not overflow a wait, and both its strings
/// sound within a second (its strum held to the longest a guitar takes):
/// the second string's fundamental within 20 dB of the first's.
#[test]
fn an_outsize_strum_neither_overflows_nor_wraps() {
    let mut wild = guitar::THALL;
    wild.patch.strum = f32::MAX;
    let song = solo(Guitar::with(wild.patch), |s, g| {
        s.note(g, note(1, 0, 24_000, Pick::at(40.0)));
        s.note(g, note(2, 0, 24_000, Pick::at(47.0)));
    });
    let out = play(&song, RATE as usize);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(peak(&out) > 1e-3, "the first string sounds");
    let [first, second] = fundamentals(&out, 16_000, 48_000, [82.4, 123.5]);
    assert!(
        second > first - 20.0,
        "the second string: {second} against {first} dB"
    );
}

/// E. A pitch on one note of two moves that note alone: the other's
/// fundamental reads the same (within 0.5 dB), its own falls more than 10 dB
/// (bent two semitones away).
#[test]
fn a_guitar_notes_pitch_is_its_own() {
    let hear = |bent: bool| {
        let song = solo(guitar(), |s, g| {
            s.note(g, note(1, 0, 24_000, Pick::at(40.0)));
            let n = note(2, 2_000, 24_000, Pick::at(47.0));
            let n = if bent {
                n.curve(Guitar::PITCH, Curve::new([(at(0), 0.0), (at(4_000), 2.0)]))
            } else {
                n
            };
            s.note(g, n);
        });
        fundamentals(&play(&song, RATE as usize), 8_000, 24_000, [82.4, 123.5])
    };
    let ([a, b], [a2, b2]) = (hear(false), hear(true));
    assert!((a2 - a).abs() < 0.5, "the other note moved: {a} to {a2} dB");
    assert!(b - b2 > 10.0, "its own fell only {b} to {b2} dB");
}

/// B4. A guitar node plays its preset's patch as the preset row writes it:
/// one note through the node is the same, bit for bit, as dsp's guitar for a
/// node made with that patch and played directly.
#[test]
fn a_guitar_node_plays_its_presets_patch_as_written() {
    // (And a voiced preset with no pickup: played as written, not as into
    // an amp.)
    let mut bare = guitar::THALL;
    bare.patch.pickup = false;
    bare.name = "thall without a pickup";
    // Strung as it comes (its lowest string 28 Hz) and strung down to a
    // low B (MIDI 23): the node is dsp's guitar strung so.
    let hear = |recipe: Guitar, pick: Pick| {
        Bench::new(recipe, 4, vec![pick])
            .at(0, Ev::On(1, 0, 1.0, 9_000))
            .at(9_000, Ev::Off(1))
            .hear(RATE as usize / 2, false)
            .out
    };
    for preset in guitar::PRESETS.iter().chain([&bare]) {
        for (recipe, lowest) in [
            (Guitar::with(preset.patch), 28.0),
            (Guitar::with(preset.patch).tuned(23.0), dsp::hz(23.0)),
        ] {
            let node = hear(recipe, Pick::at(40.0));
            let mut direct = dsp::Guitar::for_node(RATE as f32, preset.patch, lowest, 0x5EED, 4);
            direct.start(1, Touch::Picked, (dsp::hz(40.0), 1.0), 9_000, false, 0);
            let mut out = Vec::new();
            for i in 0..RATE as usize / 2 {
                if i == 9_000 {
                    direct.release(1);
                }
                out.extend(direct.run_takes());
            }
            assert_same(
                &node,
                &out,
                &format!("{} strung from {lowest} Hz", preset.name),
            );
        }
    }
    // The tuning is heard: a harmonic on MIDI 40 is touched two octaves under
    // on a guitar strung low enough for it, an octave under on one not.
    let harmonic = Pick::at(40.0).touch(Touch::Harmonic);
    assert_differ(
        &hear(Guitar::with(guitar::CLEAN.patch).tuned(16.0), harmonic),
        &hear(Guitar::with(guitar::CLEAN.patch), harmonic),
        "a harmonic strung low and high",
    );
    // A recipe that cannot be played as written is refused, not played
    // otherwise: one course with a second string to it (an octave, a second
    // take), a note under its lowest string, no strings at all.
    let refused = |recipe: Guitar, pitch: f32| {
        let mut s = SongBuilder::new(map());
        let g = s.add(recipe);
        s.output(g, 0, 0);
        s.note(g, note(1, 0, 9_600, Pick::at(pitch)));
        s.build().is_err()
    };
    let mut octave = guitar::LEAD_GUITAR.patch;
    octave.octave = 0.5;
    let mut doubled = guitar::LEAD_GUITAR.patch;
    doubled.double = 6.0;
    assert!(
        !refused(Guitar::with(guitar::LEAD_GUITAR.patch), 40.0),
        "as it comes"
    );
    assert!(
        refused(Guitar::with(octave), 64.0),
        "one course and an octave"
    );
    assert!(
        refused(Guitar::with(doubled), 64.0),
        "one course and two takes"
    );
    assert!(
        refused(Guitar::with(guitar::CLEAN.patch).tuned(127.0), 40.0),
        "under its lowest string"
    );
    assert!(
        !refused(Guitar::with(guitar::CLEAN.patch).tuned(40.0), 40.0),
        "on its lowest string"
    );
    assert!(
        refused(Guitar::with(guitar::CLEAN.patch).strings(0), 40.0),
        "no strings"
    );
    // A pickup with no range of touch (`touch` 0) has no dynamics: every
    // velocity struck is as loud as full (within 2 dB: a soft pick is still
    // rounder), and zero strikes nothing.
    let mut flat = guitar::GUITAR.patch;
    flat.touch = 0.0;
    let level = |velocity: f32| {
        let out = Bench::new(Guitar::with(flat), 4, vec![Pick::at(52.0)])
            .at(0, Ev::On(1, 0, velocity, 96_000))
            .hear(9_600, false)
            .out;
        rms(&out)
    };
    let range = 20.0 * (level(1.0) / level(0.2)).log10();
    assert!(range.abs() < 2.0, "no dynamics: {range} dB");
    assert_eq!(level(0.0), 0.0, "zero strikes nothing");
    // Entered late (a seek into a held note), a note is the note at that
    // age: over the next 200 ms within 3 dB of the same note heard from its
    // start, on a lead and on thall, 0.6 s and 1 s in; and at the pitch its
    // gesture has reached (a seek 10 ms into a lead's scoop, or halfway
    // through a bend, starts where the note from its start is by then).
    let left = |x: &[f32]| x.chunks(2).map(|f| f[0]).collect::<Vec<f32>>();
    let from = |recipe: Guitar, pick: Pick, late: u64, len: usize| {
        let at = |ev| {
            Bench::new(recipe, 4, vec![pick])
                .at(0, ev)
                .hear(len + late as usize, false)
                .out
        };
        let whole = left(&at(Ev::On(1, 0, 0.9, 96_000)));
        let entered = left(&at(Ev::Late(1, 0, 0.9, 96_000, late)));
        let late = late as usize;
        (
            whole.get(late..late + len).unwrap_or(&[]).to_vec(),
            entered.get(..len).unwrap_or(&[]).to_vec(),
        )
    };
    for preset in [&guitar::LEAD_GUITAR, &guitar::THALL] {
        for late in [28_800, 48_000] {
            let (whole, entered) = from(Guitar::with(preset.patch), Pick::at(52.0), late, 9_600);
            let db = 20.0 * (rms(&entered) / rms(&whole)).log10();
            assert!(
                db.abs() < 3.0,
                "{} entered {late} in: {db} dB from the note",
                preset.name
            );
        }
    }
    let at_pitch = |pick: Pick, late: u64| {
        let (whole, entered) = from(Guitar::with(guitar::LEAD_GUITAR.patch), pick, late, 1_200);
        let (a, b) = (
            laws::pitch_between(&whole, 300.0, 2_000.0),
            laws::pitch_between(&entered, 300.0, 2_000.0),
        );
        (12.0 * (b / a).log2()).abs()
    };
    let scoop = at_pitch(Pick::at(76.0), 480);
    let bend = at_pitch(Pick::at(76.0).touch(Touch::Bend(4)), 48_000);
    // (Within a tenth of a semitone: a bend entered at its start pitch and
    // put right at the next retune, 32 frames on, reads a quarter off.)
    assert!(
        scoop < 0.1 && bend < 0.1,
        "a seek into a scoop {scoop}, a bend {bend} semitones off"
    );
    // Raw, as a generator meets it (through its rig, no desk), every row
    // struck hard sits between -14 and -4 LUFS, on every note of its
    // register: no row needs 25 dB more than another to be heard beside it.
    // And velocity phrases on every row, into an amp or not: struck hard
    // (0.9) it is 3 to 16 dB louder than struck soft (0.3), every note of
    // its register (heard, and no cliff between them).
    for preset in guitar::PRESETS {
        for pitch in [28.0, 39.0, 50.0, 61.0, 72.0, 83.0] {
            let lufs = |velocity: f32| {
                let mut s = SongBuilder::new(map());
                let (g, sound) = guitar::rigged(&mut s, Guitar::with(preset.patch));
                s.output_pair(sound, [0, 1]);
                s.note(g, note(1, 0, 38_400, Pick::at(pitch)).velocity(velocity));
                let song = s.build().unwrap();
                dsp::measure::loudness(&play(&song, RATE as usize), RATE as f32)
            };
            let (hard, soft) = (lufs(0.9), lufs(0.3));
            // (Its ends: velocity zero strikes nothing; full is the loudest.)
            if pitch == 50.0 {
                assert!(lufs(0.0) < -120.0, "{} struck at zero", preset.name);
                assert!(lufs(1.0) >= hard - 0.1, "{} at full", preset.name);
            }
            assert!(
                (-14.0..=-4.0).contains(&hard),
                "{} on {pitch}: {hard} LUFS raw",
                preset.name
            );
            assert!(
                (3.0..=16.0).contains(&(hard - soft)),
                "{} on {pitch}: hard {hard}, soft {soft} LUFS",
                preset.name
            );
        }
    }
}

/// A5. A wub one frame long sounds its attack: its first 20 ms peak at least
/// half what a wub of a beat's do.
#[test]
fn a_one_frame_wub_sounds() {
    let hear = |len: Beat| {
        let song = solo(wobble(), |s, w| {
            s.note(
                w,
                Note::new(Beat::ZERO, len, wub(28.0, Mouth::Open)).id(NoteId(1)),
            );
        });
        peak(span(&play(&song, RATE as usize), 0, 960))
    };
    let (blip, note) = (hear(at(1)), hear(Beat::whole(1)));
    assert!(blip >= 0.5 * note, "{blip} against {note}");
}

/// A5. A wub's span shapes its mouth; only its `Off` ends it: held past its
/// span (a continuation the engine moved), it sounds until its `Off`.
#[test]
fn a_wub_held_past_its_span_sounds_until_its_off() {
    let out = Bench::new(wobble(), 1, vec![wub(28.0, Mouth::Open)])
        .at(0, Ev::On(1, 0, 1.0, 12_000))
        .at(36_000, Ev::Off(1))
        .hear(RATE as usize, false)
        .out;
    assert!(
        rms(span(&out, 20_000, 34_000)) > 1e-3,
        "{}",
        rms(span(&out, 20_000, 34_000))
    );
}

/// A5. A wub at a pitch the bass cannot play is refused before the song
/// plays it, not played at another pitch.
#[test]
fn a_wub_the_bass_cannot_play_is_refused() {
    assert!(!<Wobble as Kind>::playable(&wub(12.0, Mouth::Open)));
    assert!(!<Wobble as Kind>::playable(&wub(100.0, Mouth::Open)));
    assert!(<Wobble as Kind>::playable(&wub(28.0, Mouth::Open)));
}

/// B2. A mouth driven from where it takes over from a note's own gesture
/// comes in without a click: on a held note whose `MOUTH` steps from open
/// (1, over a shut gesture) to shut (0), the sharpness of its side (the
/// second difference of left less right, over a millisecond) from the change
/// on is never more than half again the most it was in the steady open note
/// before it.
#[test]
fn a_driven_mouth_comes_in_without_a_click() {
    let change = 24_000i64;
    let song = solo(Wobble::new(wobble::GROWL), |s, w| {
        let n = note(1, 0, 48_000, wub(33.0, Mouth::Shut));
        let step = Curve::new([(at(0), 1.0), (at(change - 1), 1.0), (at(change), 0.0)]);
        s.note(w, n.curve(Wobble::MOUTH, step));
    });
    let clicks = |song: &Song, what: &str| {
        let out = play(song, RATE as usize);
        let side: Vec<f32> = out.chunks(2).map(|f| 0.5 * (f[0] - f[1])).collect();
        let sharp: Vec<f32> = side.windows(3).map(|w| w[0] - 2.0 * w[1] + w[2]).collect();
        let ms = 48;
        let at = |a: usize| rms(sharp.get(a..a + ms).unwrap_or(&[]));
        let c = change as usize;
        let most = |from: usize, to: usize| (from..to).step_by(4).map(at).fold(0.0f32, f32::max);
        let (before, there) = (most(c - 100 * ms, c - 2 * ms), most(c - ms, c + 40 * ms));
        assert!(
            there <= 1.5 * before,
            "{what}: {there} from the change against {before} before it"
        );
    };
    clicks(&song, "a written step");
    // A bound mouth ramping through zero over an open note: continuous, as
    // it is (a mouth with no sentinel in its range).
    let ramp = solo(Wobble::new(wobble::GROWL), |s, w| {
        s.bind(
            w,
            Wobble::MOUTH,
            Curve::new([(at(0), -1.0), (at(2 * change), 1.0)]),
        );
        s.note(w, note(1, 0, 48_000, wub(33.0, Mouth::Open)));
    });
    clicks(&ramp, "a bound mouth through zero");
}

/// E. A wub's own pitch and gain move it: seven semitones up, its
/// fundamental's band empties by more than 10 dB; twelve decibels down, it
/// is more than 6 dB quieter.
#[test]
fn a_wubs_pitch_and_gain_are_its_own() {
    let hear = |pitch: f32, gain: f32| {
        let song = solo(wobble(), |s, w| {
            let n = note(1, 0, 48_000, wub(28.0, Mouth::Open));
            s.note(
                w,
                n.curve(Wobble::PITCH, Curve::constant(pitch))
                    .curve(Wobble::GAIN, Curve::constant(gain)),
            );
        });
        play(&song, RATE as usize)
    };
    let plain = hear(0.0, 0.0);
    let f0 = dsp::hz(28.0);
    let [here] = fundamentals(&plain, 12_000, 44_000, [f0]);
    let [there] = fundamentals(&hear(7.0, 0.0), 12_000, 44_000, [f0]);
    assert!(here - there > 10.0, "pitch: {here} to {there} dB");
    let (loud, soft) = (
        rms(span(&plain, 12_000, 44_000)),
        rms(span(&hear(0.0, -12.0), 12_000, 44_000)),
    );
    assert!(20.0 * (loud / soft).log10() > 6.0, "gain: {loud} to {soft}");
}

/// A6. A pad's choice of voice does not hang on where a slice ends: release
/// a note under a long release, shorten the release, let a second go; a
/// third struck the frame after the second has finished takes the second's
/// voice however the node is cut.
#[test]
fn a_pads_choice_of_voice_does_not_hang_on_slicing() {
    let hits = vec![swell(52.0), swell(59.0), swell(64.0)];
    let fixture = |c: u64| {
        Bench::new(pad(), 2, hits.clone())
            .set(Pad::RELEASE.index(), 0, 2.0)
            .set(Pad::RELEASE.index(), 25_600, 0.05)
            .at(0, Ev::On(1, 0, 1.0, 12_800))
            .at(12_800, Ev::Off(1))
            .at(6_400, Ev::On(2, 1, 1.0, 19_200))
            .at(25_600, Ev::Off(2))
            .at(c, Ev::On(3, 2, 1.0, 9_600))
            .at(c + 9_600, Ev::Off(3))
    };
    // (Where the second voice finishes: its last sound, alone.)
    let alone = Bench::new(pad(), 2, hits.clone())
        .set(Pad::RELEASE.index(), 25_600, 0.05)
        .at(6_400, Ev::On(2, 1, 1.0, 19_200))
        .at(25_600, Ev::Off(2))
        .hear(2 * RATE as usize, false)
        .out;
    let done = alone
        .chunks(2)
        .rposition(|f| f[0] != 0.0 || f[1] != 0.0)
        .unwrap_or(0)
        + 1;
    let c = if done % Q == Q - 1 {
        done as u64 + 2
    } else {
        done as u64 + 1
    };
    slicing_is_unheard("pad", &fixture(c), 3 * RATE as usize);
}

/// A7. A value a note's gain reaches on its `Off` frame is its release's:
/// stepped 20 dB down on that frame, its tail is 20 dB down.
#[test]
fn a_pads_gain_on_its_off_frame_is_its_releases() {
    let len = 24_000;
    let hear = |stepped: bool| {
        let song = solo(pad(), |s, p| {
            let n = note(1, 0, len, swell(52.0));
            let n = if stepped {
                n.curve(
                    Pad::GAIN,
                    Curve::new([(at(0), 0.0), (at(len - 1), 0.0), (at(len), -20.0)]),
                )
            } else {
                n
            };
            s.note(p, n);
        });
        let out = play(&song, 2 * RATE as usize);
        rms(span(&out, len as usize + 4_800, len as usize + 24_000))
    };
    let ratio = hear(true) / hear(false);
    assert!(ratio < 0.2, "the tail is {ratio} of the plain one's");
}

/// A8. Sixty-five pad notes held at once: the compiled pool holds them all.
#[test]
fn sixty_five_pad_notes_steal_nothing() {
    let song = solo(pad(), |s, p| {
        for k in 0..65 {
            s.note(p, note(k + 1, 0, 24_000, swell(30.0 + k as f32)));
        }
    });
    assert_eq!(steals_of(&song, RATE as usize / 2), 0);
}

/// E. Brightness on one note of two moves that note alone: the other's
/// fundamental reads the same (within 0.5 dB), and the pair's highs (2 to 6
/// kHz) rise by more than 3 dB.
#[test]
fn a_pad_notes_brightness_is_its_own() {
    let hear = |bright: f32| {
        let song = solo(pad(), |s, p| {
            s.note(p, note(1, 0, 48_000, swell(52.0)));
            let n = note(2, 0, 48_000, swell(59.0));
            s.note(p, n.curve(Pad::BRIGHT, Curve::constant(bright)));
        });
        play(&song, RATE as usize)
    };
    let (plain, bright) = (hear(0.0), hear(0.8));
    let [a] = fundamentals(&plain, 16_000, 48_000, [164.8]);
    let [a2] = fundamentals(&bright, 16_000, 48_000, [164.8]);
    let highs = |x: &[f32]| {
        let mono: Vec<f32> = span(x, 16_000, 48_000)
            .chunks(2)
            .map(|f| 0.5 * (f[0] + f[1]))
            .collect();
        let p = dsp::measure::band_power(&mono, RATE as f32, 4_096, 1_024, &[(2_000.0, 6_000.0)]);
        10.0 * p.first().copied().unwrap_or(0.0).max(1e-20).log10()
    };
    assert!((a2 - a).abs() < 0.5, "the other note moved: {a} to {a2} dB");
    assert!(
        highs(&bright) - highs(&plain) > 3.0,
        "{} to {}",
        highs(&plain),
        highs(&bright)
    );
}

/// The single strokes a roll of `per` strokes a second on `drum` would strike
/// from engine frame 0 to `end`, landing `elapsed` frames into itself: stroke
/// k at `k / per` seconds from the note's start (rounded to a frame), the
/// first at or after the landing, every second one at 0.88.
fn roll_strokes(per: f32, elapsed: u64, end: u64) -> Vec<(u64, f32)> {
    let every = f64::from(RATE) / f64::from(per);
    let mut out = Vec::new();
    for k in 0u64.. {
        let due = (k as f64 * every).round() as u64;
        if due < elapsed {
            continue;
        }
        let at = due - elapsed;
        if at >= end {
            break;
        }
        out.push((at, if k % 2 == 1 { 0.88 } else { 1.0 }));
    }
    out
}

/// A3, E. A roll joined late strikes what is left of it on its own clock,
/// and a stroke due on the very frame it lands: the same, bit for bit, as
/// those strokes written singly.
#[test]
fn a_roll_joined_late_strikes_whats_left_on_its_clock() {
    for (per, elapsed) in [(20.0f32, 1_000u64), (11.3, 4_248), (11.3, 4_247), (7.0, 0)] {
        let end = 30_000;
        let rolled = Bench::new(kit(), 2, vec![Stroke::of(Drum::Snare).roll(per)])
            .at(0, Ev::Late(1, 0, 1.0, 0, elapsed))
            .at(end, Ev::Off(1))
            .hear(RATE as usize, false);
        let strokes = roll_strokes(per, elapsed, end);
        let mut written = Bench::new(kit(), 2, vec![Stroke::of(Drum::Snare)]);
        for (i, (f, v)) in strokes.iter().enumerate() {
            written = written.at(*f, Ev::On(10 + i as u64, 0, *v, 50));
        }
        let written = written.hear(RATE as usize, false);
        assert_same(
            &rolled.out,
            &written.out,
            &format!("{per} a second, {elapsed} in"),
        );
    }
}

/// A3. A roll slower than the slowest a kit rolls is refused, not raised.
#[test]
fn a_roll_slower_than_the_slowest_is_refused() {
    assert!(!<Kit as Kind>::playable(
        &Stroke::of(Drum::Snare).roll(0.05)
    ));
    assert!(<Kit as Kind>::playable(&Stroke::of(Drum::Snare).roll(0.1)));
    assert!(<Kit as Kind>::playable(&Stroke::of(Drum::Snare)));
}

/// A4. An open-hat roll and a closed hat on one frame, the roll written
/// first: its first stroke is struck first, so the closed hat chokes it,
/// as it chokes a single open hat.
#[test]
fn a_closed_hat_chokes_an_open_hat_rolls_first_stroke() {
    let hats = |open: Stroke| {
        let song = solo(kit(), |s, k| {
            s.note(k, note(1, 0, 3_000, open));
            s.note(k, note(2, 0, 100, Stroke::of(Drum::Hat)));
        });
        play(&song, RATE as usize / 4)
    };
    let single = hats(Stroke::of(Drum::OpenHat));
    // (Ten a second: the second stroke on frame 4 800, after the window.)
    let rolled = hats(Stroke::of(Drum::OpenHat).roll(10.0));
    assert_same(
        span(&rolled, 0, 4_700),
        span(&single, 0, 4_700),
        "the roll's first stroke",
    );
}

/// D2. "Written order" on one frame is the order of the notes' ids, however
/// the song was written: an open hat of the smaller id, added after a closed
/// hat, is struck first and choked.
#[test]
fn same_frame_order_is_the_order_of_note_ids() {
    let frames = RATE as usize;
    let hats = |open: u32, closed: u32| {
        let song = solo(kit(), |s, k| {
            s.note(k, note(closed, 0, 100, Stroke::of(Drum::Hat)));
            s.note(k, note(open, 0, 100, Stroke::of(Drum::OpenHat)));
        });
        rms(span(&play(&song, frames), 9_600, 40_000))
    };
    let choked = hats(1, 2);
    let rings = hats(2, 1);
    assert!(choked < 0.1 * rings, "{choked} against {rings}");
}

/// B1. Every group's level and tuning move that group's outputs and no
/// other's, on every kit: its drum tuned seven semitones up, or 12 dB down,
/// sounds otherwise, and every other output is the same bit for bit.
#[test]
fn every_kit_port_moves_its_own_group_and_only_it() {
    let groups = [
        (Group::Kick, Drum::Kick, Kit::KICK_LEVEL, Kit::KICK_TUNE),
        (Group::Snare, Drum::Snare, Kit::SNARE_LEVEL, Kit::SNARE_TUNE),
        (Group::Hats, Drum::Hat, Kit::HATS_LEVEL, Kit::HATS_TUNE),
        (Group::Toms, Drum::HighTom, Kit::TOMS_LEVEL, Kit::TOMS_TUNE),
        (
            Group::Cymbals,
            Drum::Crash,
            Kit::CYMBALS_LEVEL,
            Kit::CYMBALS_TUNE,
        ),
        (Group::Hands, Drum::Clap, Kit::HANDS_LEVEL, Kit::HANDS_TUNE),
    ];
    let frames = RATE as usize / 2;
    let outs = 2 * GROUPS;
    for preset in kit::PRESETS {
        for (group, drum, level, tune) in groups {
            let hear = |set: &dyn Fn(&mut SongBuilder, NodeRef<Kit>)| {
                let song = apart(Kit::new(*preset), |s, k| {
                    for (i, (_, d, _, _)) in groups.iter().enumerate() {
                        s.note(k, note(i as u32 + 1, 100 * i as i64, 100, Stroke::of(*d)));
                    }
                    set(s, k);
                });
                render(&song, frames, outs).unwrap()
            };
            let plain = hear(&|_, _| {});
            let tuned = hear(&|s, k| s.bind(k, tune, Curve::constant(7.0)));
            let quiet = hear(&|s, k| s.bind(k, level, Curve::constant(-12.0)));
            let own = Kit::output(group) as usize;
            for c in 0..outs {
                let (p, t, q) = (
                    channel(&plain, outs, c, 0, frames),
                    channel(&tuned, outs, c, 0, frames),
                    channel(&quiet, outs, c, 0, frames),
                );
                let what = format!("{}: {:?} {drum:?} output {c}", preset.name, group);
                if c / 2 == own / 2 {
                    assert_differ(&t, &p, &format!("{what}: tuned"));
                    assert_differ(&q, &p, &format!("{what}: quieter"));
                } else {
                    assert_same(&t, &p, &format!("{what}: tuned"));
                    assert_same(&q, &p, &format!("{what}: quieter"));
                }
            }
        }
    }
    // Through a desk, a strip a group ([`kit::mixed`]): a drum struck alone
    // is heard on its group's strip and on no other.
    for (group, drum, _, _) in groups {
        let mut s = SongBuilder::new(map());
        let desk = Desk::new(&mut s, Space::default());
        let k = s.add(kit());
        let strips = kit::mixed(&desk, &mut s, k, |_| Track::PLAIN);
        let by = |g: Group| match g {
            Group::Kick => strips.kick.fader(),
            Group::Snare => strips.snare.fader(),
            Group::Hats => strips.hats.fader(),
            Group::Toms => strips.toms.fader(),
            Group::Cymbals => strips.cymbals.fader(),
            Group::Hands => strips.hands.fader(),
        };
        for (i, g) in Group::ALL.into_iter().enumerate() {
            s.output(by(g), 0, 2 + i as u16);
        }
        s.note(k, note(1, 0, 100, Stroke::of(drum)));
        let out = render(&s.build().unwrap(), frames, 2 + GROUPS).unwrap();
        for (i, g) in Group::ALL.into_iter().enumerate() {
            let heard = channel(&out, 2 + GROUPS, 2 + i, 0, frames);
            if g == group {
                assert!(rms(&heard) > 1e-4, "{drum:?} not on its strip");
            } else {
                assert!(heard.iter().all(|v| *v == 0.0), "{drum:?} on {g:?}'s strip");
            }
        }
    }
}

/// C2. A source that holds one value for ever is a setting however it is
/// written (an oscillator mapped onto one value, a product with a factor of
/// nothing): a dry song keeps it, as it keeps a constant.
#[test]
fn a_source_of_one_value_stays_in_a_dry_song() {
    let with = |src: Source<crate::song::Db>| {
        let song = solo(wobble(), |s, w| {
            s.note(w, note(1, 0, 24_000, wub(28.0, Mouth::Open)));
            s.bind(w, Wobble::DRIVE, src);
        });
        play(&song.dry().unwrap(), RATE as usize / 2)
    };
    let lfo = || Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::ratio(1, 2).unwrap())]);
    let constant = with(Curve::constant(6.0).into());
    assert_same(
        &with(Source::lfo(lfo(), Map::onto(6.0, 6.0))),
        &constant,
        "an oscillator of one value",
    );
    // (Six decibels, and an oscillator times nothing beside them.)
    let none = Source::lfo(lfo(), Map::onto(0.0, 1.0))
        * Source::from(Curve::<crate::song::Ratio>::constant(0.0));
    let six = Source::from(Curve::constant(6.0)) + none;
    assert_same(&with(six), &constant, "a sum with a product of nothing");
}

// ---- Review round 2 ---------------------------------------------------------

/// The lead with an octave string over every note: a pick is two strings
/// of one occurrence.
fn octave_lead() -> Guitar {
    let mut lead = guitar::LEAD;
    lead.patch.octave = 0.5;
    Guitar::with(lead.patch)
}

/// J1. A legato handoff moves every string of the note it takes over (its
/// octave string too): the old note's `Off` and gain after the handoff are
/// nothing.
#[test]
fn a_legato_handoff_takes_every_string_of_the_note() {
    let hear = |stale: bool| {
        let mut b = Bench::new(
            octave_lead(),
            4,
            vec![Pick::at(45.0), Pick::at(49.0).legato()],
        )
        .at(0, Ev::On(1, 0, 1.0, 96_000))
        .at(12_000, Ev::On(2, 1, 1.0, 96_000));
        if stale {
            b = b.at(20_000, Ev::Off(1));
            b.notes.push((1, Guitar::GAIN.index(), -30.0, 12_032));
        }
        b.hear(RATE as usize, false).out
    };
    assert_same(&hear(true), &hear(false), "the old note after the handoff");
}

/// J2. A note let go is held by no one from its `Off`: a legato note struck
/// on the same frame is picked (there is nothing held to slide), the same as
/// one struck without legato, and on a pool of one a new note on that frame
/// steals nothing.
#[test]
fn a_released_string_is_no_ones() {
    let hear = |second: Pick, pool: usize| {
        Bench::new(
            Guitar::with(guitar::LEAD.patch),
            pool,
            vec![Pick::at(45.0), second],
        )
        .at(0, Ev::On(1, 0, 1.0, 96_000))
        .at(12_000, Ev::Off(1))
        .at(12_000, Ev::On(2, 1, 1.0, 96_000))
        .hear(RATE as usize, false)
    };
    let (slid, picked) = (hear(Pick::at(52.0).legato(), 4), hear(Pick::at(52.0), 4));
    assert_same(
        &slid.out,
        &picked.out,
        "a legato note after an Off on its frame",
    );
    assert_eq!(
        hear(Pick::at(52.0), 1).steals,
        0,
        "the released string was stolen"
    );
}

/// J5. A roll the kit is asked to join very late, at a rate where a roll is
/// faster than the frames (60 strokes a second at one frame a second, 2^60
/// frames in), neither overflows nor spins: it plays its frames, finite, and
/// strikes (at most a stroke a frame).
#[test]
fn a_roll_joined_impossibly_late_neither_overflows_nor_spins() {
    let mut b = Bench::new(kit(), 2, vec![Stroke::of(Drum::Snare).roll(60.0)])
        .at(0, Ev::Late(1, 0, 1.0, 0, 1 << 60));
    b.rate = 1;
    let heard = b.hear(4 * Q, false);
    assert!(heard.out.iter().all(|v| v.is_finite()));
    assert!(
        peak(&heard.out) > 0.0,
        "its strokes are struck, a frame apart"
    );
}

/// J7. A pad note cut by a plan landing (the song swapped for one without
/// it) is let go with the values it had on that frame: its tail is the tail
/// of the same note written to end there, its gain stepped 20 dB down on
/// that frame (within 1 %), not the tail of its gain before.
#[test]
fn a_pad_note_cut_by_a_landing_releases_with_its_values_then() {
    let cut = 24_000i64;
    let stepped = |len: i64| {
        let mut points = vec![(at(0), 0.0), (at(cut - 1), 0.0), (at(cut), -20.0)];
        if len > cut {
            points.push((at(len), -20.0));
        }
        note(1, 0, len, swell(52.0)).curve(Pad::GAIN, Curve::new(points))
    };
    let with = |n: Option<Note<Pad>>| {
        solo(pad(), |s, p| {
            if let Some(n) = n {
                s.note(p, n);
            }
        })
    };
    let frames = 2 * RATE as usize;
    // The long note, landed on by a song without it on the frame its gain
    // steps.
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    host.seek_at(&with(Some(stepped(48_000))), EngineFrame(0), SongFrame(0))
        .unwrap();
    let mut r = Render::new(engine);
    let mut out = vec![0.0; frames * 2];
    let (a, b) = out.split_at_mut(cut as usize * 2);
    r.pull(a, 2);
    host.continue_at(&with(None), EngineFrame(cut as u64))
        .unwrap();
    r.pull(b, 2);
    let tail = |x: &[f32]| rms(span(x, cut as usize + 4_800, cut as usize + 48_000));
    let written = play(&with(Some(stepped(cut))), frames);
    let plain = play(&with(Some(note(1, 0, cut, swell(52.0)))), frames);
    let (got, want) = (tail(&out), tail(&written));
    assert!(want < 0.2 * tail(&plain), "the reference steps down");
    assert!(
        (got / want - 1.0).abs() < 0.01,
        "cut: {got}, written to end there: {want}"
    );
}

/// J7. A wub continued across a tempo edit (a song landed on whose tempo
/// halves before the note's end, so its end comes later) sounds until its
/// new end: not released at the span it was struck with.
#[test]
fn a_wub_continued_across_a_tempo_edit_sounds_to_its_new_end() {
    let song = |slower: bool| {
        let beat = Tempo::hold(120_000).unwrap();
        let half = Tempo::hold(60_000).unwrap();
        let segs = if slower {
            vec![(Beat::ZERO, beat), (Beat::whole(1), half)]
        } else {
            vec![(Beat::ZERO, beat)]
        };
        let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &segs).unwrap();
        let mut s = SongBuilder::new(map);
        let w = s.add_as(NodeId(1), wobble());
        s.output(w, 0, 0);
        s.output(w, 1, 1);
        s.note(
            w,
            Note::new(Beat::ZERO, Beat::whole(2), wub(28.0, Mouth::Open)).id(NoteId(1)),
        );
        s.build().unwrap()
    };
    // (Struck at 120 bpm: 48 000 frames long. From beat 1 at half speed: it
    // ends on frame 72 000.)
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    host.seek_at(&song(false), EngineFrame(0), SongFrame(0))
        .unwrap();
    let mut r = Render::new(engine);
    let frames = 2 * RATE as usize;
    let mut out = vec![0.0; frames * 2];
    let (a, b) = out.split_at_mut(12_032 * 2);
    r.pull(a, 2);
    host.continue_at(&song(true), EngineFrame(12_032)).unwrap();
    r.pull(b, 2);
    let late = rms(span(&out, 52_000, 70_000));
    assert!(late > 1e-3, "after its old end: {late}");
    let after = rms(span(&out, 80_000, 96_000));
    assert!(after < 0.1 * late, "it does end: {after}");
}

// ---- The gabber kick and the riser ----------------------------------------

/// A barrage of 32nds at 250 bpm (a hit every 1 440 frames, each a
/// semitone up) of the gabber, the speedcore and the terror kick does not
/// smear: once a hit has taken the kick over (2 ms
/// and a frame on), it is that hit as it sounds struck alone, bit for bit;
/// and the kick is mono, both sides the same throughout.
#[test]
fn a_gabber_barrage_does_not_smear_and_the_kick_is_mono() {
    for preset in [gabber::GABBER, gabber::SPEEDCORE, gabber::TERROR] {
        barrage_of(preset);
    }
}

fn barrage_of(preset: gabber::GabberPreset) {
    let (first, every) = (1_000i64, 1_440i64);
    let boom = |k: i64| gabber::Boom {
        pitch: 29.0 + k as f32,
    };
    let barrage = solo(Gabber::new(preset), |s, g| {
        for k in 0..8 {
            s.note(g, note(k as u32 + 1, first + every * k, every, boom(k)));
        }
    });
    let out = play(&barrage, 16_000);
    assert!(out.chunks(2).all(|f| f[0] == f[1]), "a side apart");
    for k in 1..8 {
        let alone = solo(Gabber::new(preset), |s, g| {
            s.note(g, note(1, first + every * k, every, boom(k)));
        });
        let lone = play(&alone, 16_000);
        let from = (first + every * k + 97) as usize;
        let to = (first + every * (k + 1)) as usize;
        assert_same(
            &out[2 * from..2 * to],
            &lone[2 * from..2 * to],
            "a hit of a barrage",
        );
        assert!(rms(&lone[2 * from..2 * to]) > 1e-2, "hit {k} sounds");
    }
}

/// A note taking over a sounding mono bass or lead comes in without a
/// step: on every such band row, a note struck over the last one (from half
/// a second to four seconds into it, on any phase) changes the sound in one
/// sample by at most half again the most the new note does while it rings
/// (the 808's contour restarting at the top was a step 14 to 35 times that).
/// The keys are struck: a new note's pluck is its attack, and is left be.
#[test]
fn a_mono_take_over_comes_in_without_a_step() {
    let step = |x: &[f32], a: usize, b: usize| {
        let m: Vec<f32> = x.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        (a.max(1)..b.min(m.len()))
            .filter_map(|i| Some((m.get(i)? - m.get(i - 1)?).abs()))
            .fold(0.0, f32::max)
    };
    let mono = |r: &&band::BandPreset| {
        matches!(r.sound, band::BandSound::Bass(_) | band::BandSound::Lead(_))
    };
    for row in band::PRESETS.iter().filter(mono) {
        let low = if row.kind == crate::instruments::Kind::Bass {
            33.0
        } else {
            60.0
        };
        for over in [24_000i64, 62_417, 129_771, 200_003] {
            let song = solo(Band::new(*row), |s, b| {
                s.note(
                    b,
                    note(
                        1,
                        0,
                        over,
                        Tone {
                            pitch: low,
                            legato: false,
                        },
                    ),
                );
                s.note(
                    b,
                    note(
                        2,
                        over,
                        96_000,
                        Tone {
                            pitch: low + 3.0,
                            legato: false,
                        },
                    ),
                );
            });
            let out = play(&song, (over + 96_000) as usize);
            let o = over as usize;
            let (join, ring) = (step(&out, o - 4, o + 96), step(&out, o + 960, o + 9_600));
            assert!(
                join <= 1.5 * ring,
                "{} at {over}: {join} against {ring}",
                row.name
            );
        }
    }
}

/// A cut kick plays as short as it is written: on every kick row, with
/// `CUT` at 1, a barrage written three quarters of each step (sixteenths at
/// 240 bpm, 32nds at 170) is a row of kicks: its level, read every 2 ms,
/// moves at least 7 dB between its louder and quieter tenths.
#[test]
fn a_cut_kick_barrage_is_a_row_of_kicks() {
    let modulation = |x: &[f32]| {
        let mut lv: Vec<f32> = x
            .chunks(96)
            .map(|c| {
                10.0 * (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32)
                    .max(1e-12)
                    .log10()
            })
            .collect();
        lv.sort_by(f32::total_cmp);
        lv.get(lv.len() * 9 / 10).copied().unwrap_or(0.0)
            - lv.get(lv.len() / 10).copied().unwrap_or(0.0)
    };
    for p in gabber::PRESETS {
        for (bpm, per_beat) in [(240.0f32, 4.0f32), (170.0, 8.0)] {
            let step = (RATE as f32 * 60.0 / bpm / per_beat) as i64;
            let song = solo(Gabber::new(*p), |s, g| {
                s.bind(g, Gabber::CUT, crate::song::Curve::constant(1.0));
                for k in 0..32 {
                    let hit = gabber::Boom { pitch: 31.0 };
                    s.note(g, note(k + 1, i64::from(k) * step, 3 * step / 4, hit));
                }
            });
            let out = play(&song, (32 * step) as usize);
            let mono: Vec<f32> = out.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
            let m = modulation(&mono[(4 * step) as usize..(30 * step) as usize]);
            assert!(m >= 7.0, "{} at {bpm}: {m} dB", p.name);
        }
    }
}

/// A siren wails: its pitch, read every 20 ms, goes from its note's low
/// pitch to its high one and back (within a tenth), as often a second as
/// its preset says (its rises from near the one to near the other counted
/// over 8 s, within one).
#[test]
fn a_siren_rises_and_falls_between_its_pitches() {
    for preset in [riser::AIR_RAID, riser::RAVE] {
        let seconds = 8usize;
        let n = seconds * RATE as usize;
        let song = solo(Riser::new(preset), |s, r| {
            s.note(r, note(1, 0, n as i64, riser::Sweep::WAIL));
        });
        let out = play(&song, n);
        let mono: Vec<f32> = out.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        let (lo, hi) = (riser::Sweep::WAIL.low, riser::Sweep::WAIL.high);
        // (Its period: over the sweep's periods, the shortest of the
        // likest.)
        let lags = (RATE as f32 / hi / 1.15) as usize..=(RATE as f32 / lo * 1.15) as usize;
        let w = 1_200;
        let pitch: Vec<f32> = (0..n - w - 400)
            .step_by(960)
            .map(|at| {
                let a = &mono[at..at + w];
                let aa: f32 = a.iter().map(|x| x * x).sum();
                let like = |l: usize| -> f32 {
                    let b = &mono[at + l..at + l + w];
                    let ab: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
                    let bb: f32 = b.iter().map(|y| y * y).sum();
                    ab / (aa * bb).sqrt().max(1e-12)
                };
                // (The shortest peak of likeness nearly as like as the
                // likest: two periods are as like as one.)
                let all: Vec<(usize, f32)> = lags.clone().map(|l| (l, like(l))).collect();
                let most = all.iter().fold(f32::MIN, |m, (_, v)| m.max(*v));
                let peak = |k: usize| {
                    let at = |j: usize| all.get(j).map_or(f32::MIN, |p| p.1);
                    let v = at(k);
                    v >= 0.9 * most && v >= at(k.wrapping_sub(1)) && v >= at(k + 1)
                };
                let first = (1..all.len().saturating_sub(1))
                    .find(|k| peak(*k))
                    .and_then(|k| all.get(k))
                    .map_or(1, |(l, _)| *l);
                RATE as f32 / first as f32
            })
            .collect();
        // (The median of five readings: one window's second harmonic,
        // which the band stands over, is not the pitch.)
        let pitch: Vec<f32> = pitch
            .windows(5)
            .map(|w| {
                let mut w = w.to_vec();
                w.sort_by(f32::total_cmp);
                w.get(2).copied().unwrap_or(0.0)
            })
            .collect();
        let (low, high) = pitch
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let name = preset.name;
        assert!((low / lo - 1.0).abs() < 0.1, "{name}: lowest {low} Hz");
        assert!((high / hi - 1.0).abs() < 0.1, "{name}: highest {high} Hz");
        // (A rise: from near its low pitch to near its high one.)
        let (mut rises, mut up) = (0.0f32, true);
        for p in &pitch {
            if up && *p < lo * 1.25 {
                up = false;
            } else if !up && *p > hi / 1.25 {
                (up, rises) = (true, rises + 1.0);
            }
        }
        let want = preset.cycle * seconds as f32;
        assert!(
            (rises - want).abs() <= 1.0,
            "{name}: {rises} rises, {want} asked"
        );
    }
}

/// A riser's band is where its sweep says: two seconds from 250 Hz to 10 kHz
/// (up) and back (down), the power at the centre its curve gives at a
/// quarter, half and three quarters of the way is at least 6 dB over the
/// power an octave either side of it.
#[test]
fn a_risers_centre_follows_its_sweep() {
    for sweep in [riser::Sweep::RISE, riser::Sweep::FALL] {
        let song = solo(Riser::new(riser::NOISE), |s, r| {
            s.note(r, note(1, 0, 96_000, sweep));
        });
        let out = play(&song, 96_000);
        let mono: Vec<f32> = out.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        for x in [0.25f32, 0.5, 0.75] {
            let along = if sweep.way == riser::Way::Up {
                x
            } else {
                1.0 - x
            };
            let c = 250.0 * 40f32.powf(along);
            let at = (x * 96_000.0) as usize;
            let window = &mono[at - 4_096..at + 4_096];
            let band = |f: f32| (f / 1.26, f * 1.26);
            let p = dsp::measure::band_power(
                window,
                RATE as f32,
                2_048,
                512,
                &[band(c / 2.0), band(c), band(c * 2.0)],
            );
            let db = |a: f32, b: f32| 10.0 * (a / b.max(1e-30)).log10();
            assert!(
                db(p[1], p[0]) > 6.0 && db(p[1], p[2]) > 6.0,
                "{sweep:?} at {x}: {p:?} about {c} Hz"
            );
        }
    }
}

/// Every pitch comes to its nearest octave in a compass, or to none, and none
/// is so far off that nobody ever gets there.
#[test]
fn a_pitch_is_moved_by_the_fewest_octaves_or_not_at_all() {
    for (lo, hi) in [(24.0, 60.0), (48.0, 96.0), (60.0, 60.0), (55.0, 62.0)] {
        for quarter in -200..=800 {
            let p = quarter as f32 / 4.0;
            let near = (-40..=40)
                .map(|k| p + 12.0 * k as f32)
                .filter(|q| (lo..=hi).contains(q))
                .min_by(|a, b| (a - p).abs().total_cmp(&(b - p).abs()));
            assert_eq!(super::octave_in(p, (lo, hi)), near, "{p} in {lo}..{hi}");
        }
    }
    for p in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, f32::MIN] {
        assert_eq!(super::octave_in(p, (24.0, 60.0)), None, "{p}");
    }
}
