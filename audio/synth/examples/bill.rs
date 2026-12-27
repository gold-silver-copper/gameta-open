//! Scratch: what a thall drop's guitars cost, wired as they were (a dry guitar,
//! an effect after it) and as they are (the amp in the guitar's node), in one
//! program, turn about.
use dsp::Part as _;
use std::time::Instant;
use synth::instruments::node::guitar::{self, Guitar, GuitarPreset, Pick};
use synth::mixer::{Config, Host, Render};
use synth::song::{Beat, Curve, EngineFrame, Note, Song, SongBuilder, SongFrame, Tempo, TempoMap};

synth::effect!(
    /// The amp and cab as the effect they were.
    pub OldRig = dsp::Rig, Effect, |r| dsp::Series(dsp::Amp::new(r), dsp::Cab::new(r));
    GAIN: Ratio = dsp::Rig::first(dsp::Amp::GAIN),
    TIGHT: Ratio = dsp::Rig::first(dsp::Amp::TIGHT),
    BOOST: Db = dsp::Rig::first(dsp::Amp::BOOST),
    BASS: Ratio = dsp::Rig::first(dsp::Amp::BASS),
    MID: Ratio = dsp::Rig::first(dsp::Amp::MID),
    TREBLE: Ratio = dsp::Rig::first(dsp::Amp::TREBLE),
    PRESENCE: Ratio = dsp::Rig::first(dsp::Amp::PRESENCE),
    MASTER: Ratio = dsp::Rig::first(dsp::Amp::MASTER),
    LEVEL: Gain = dsp::Rig::first(dsp::Amp::LEVEL),
    MIC: Ratio = dsp::Rig::second(dsp::Cab::MIC),
    CONE: Ratio = dsp::Rig::second(dsp::Cab::CONE),
    LOW: Hz = dsp::Rig::second(dsp::Cab::LOW)
);

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SECONDS: usize = 24;

fn drop(old: bool, who: &[(GuitarPreset, u32, f32)]) -> Song {
    let held = Tempo::hold(120_000).unwrap();
    let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, held)]).unwrap();
    let mut s = SongBuilder::new(map);
    for (preset, seed, up) in who {
        let mut patch = preset.patch;
        patch.double = 0.0;
        // (A guitar that has no amp in its node stops no chug dead: so neither does.)
        (patch.palm, patch.choke) = (0.0, false);
        let voicing = patch.voicing.unwrap();
        if old {
            patch.voicing = None;
        }
        let g = s.add(Guitar::with(patch).tuned(23.0).seed(*seed));
        if old {
            let r = s.add(OldRig::new());
            s.audio(g, 0, r, 0);
            let [gain, tight, boost, bass, mid, treble, presence, master, level, mic, cone, low, ..] = voicing.values();
            for (port, x) in [
                (OldRig::GAIN, gain),
                (OldRig::TIGHT, tight),
                (OldRig::BASS, bass),
                (OldRig::MID, mid),
                (OldRig::TREBLE, treble),
                (OldRig::PRESENCE, presence),
                (OldRig::MASTER, master),
                (OldRig::MIC, mic),
                (OldRig::CONE, cone),
            ] {
                s.bind(r, port, Curve::constant(x));
            }
            s.bind(r, OldRig::BOOST, Curve::constant(boost));
            s.bind(r, OldRig::LEVEL, Curve::constant(level));
            s.bind(r, OldRig::LOW, Curve::constant(low));
            s.output_pair(r.channels(0, 0), [0, 1]);
        } else {
            s.output_pair(g.pair(), [0, 1]);
        }
        let mut note = |at: i64, len: i64, pitch: f32| {
            s.note(g, Note::new(Beat::parts::<4>(at), Beat::parts::<4>(len), Pick::at(pitch + up)).velocity(0.9));
        };
        for bar in 0..SECONDS as i64 / 2 {
            for at in [0, 2, 3, 6, 8, 9] {
                note(16 * bar + at, 1, 28.0);
            }
            for pitch in [28.0, 35.0, 40.0] {
                note(16 * bar + 11, 5, pitch);
            }
        }
    }
    s.build().unwrap()
}

fn cost(song: &Song) -> (Vec<f32>, Vec<f64>) {
    let cfg = Config { rate: RATE, channels: 2, ..Config::default() };
    let (mut host, engine) = Host::new(&cfg).unwrap();
    host.seek_at(song, EngineFrame(0), SongFrame(0)).unwrap();
    let mut render = Render::new(engine);
    let (mut out, mut times) = (Vec::new(), Vec::new());
    let mut block = vec![0.0f32; 2 * BLOCK];
    for _ in 0..SECONDS * RATE as usize / BLOCK {
        let from = Instant::now();
        render.pull(&mut block, 2);
        times.push(from.elapsed().as_secs_f64() * 1e6);
        out.extend_from_slice(&block);
    }
    times.sort_by(f64::total_cmp);
    (out, times)
}

fn main() {
    let thall = guitar::THALL;
    let band = [(thall, 11, 0.0), (thall, 29, 0.0), (guitar::BASSGTR, 5, 0.0), (guitar::LEAD_GUITAR, 2, 36.0)];
    for (name, who) in [("one thall", &band[..1]), ("a thall drop (two thall, bass, lead)", &band[..])] {
        let songs = [true, false].map(|old| drop(old, who));
        let heard = songs.each_ref().map(|s| cost(s).0);
        // (The one may come so many frames after the other.)
        let first = |x: &[f32]| x.iter().position(|v| *v != 0.0).unwrap_or(0) / 2;
        let (a, b) = (first(&heard[0]), first(&heard[1]));
        let off = heard[0][2 * a..].iter().zip(&heard[1][2 * b..]).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        println!("{name}: starts at {a} and {b}, differs by {off:e} at most");
        for turn in 0..5 {
            for (how, song) in [("before", &songs[0]), ("after", &songs[1])] {
                let t = cost(song).1;
                let at = |p: f64| t[((t.len() - 1) as f64 * p) as usize];
                println!("{turn} {how:6} mean {:7.1} us, median {:7.1}, p95 {:7.1}, p99 {:7.1}, most {:7.1} (of {:.0} us a block)", t.iter().sum::<f64>() / t.len() as f64, at(0.5), at(0.95), at(0.99), at(1.0), 1e6 * BLOCK as f64 / f64::from(RATE));
            }
        }
    }
}
