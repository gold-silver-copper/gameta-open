//! Two cuts of the same octave jump, and an unguarded deck for comparison.
//! Run in an empty directory: `cargo run -p pattern --release --example undertow_tape`.
//! At the times printed, listen for a second attack in the gap, not a whole
//! extra note: the head fades over only three milliseconds of the next slice.
//! `open` removes protection at *all* joins, not just the octave jumps.

use fx::desk::Track;
use instruments::Played;
use instruments::node::{Drum, Hands, Kit, Stroke, Tone, kit};
use pattern::form::Placed;
use pattern::measure;
use pattern::score::{
    Bpm, Chain, Chart, Cuts, Edit, Fit, Mark, Out, Play, Score, Sounding, Strip, Take, Tape, Vel,
    Voiced,
};
use pattern::time::Q;
use pattern::tower::{TowerLock, plain_desk};
use std::error::Error;
use std::path::Path;

#[derive(Clone, Copy)]
enum Cell {
    Slice(usize),
    Rest,
    // Slice zero at twice the speed. Slice one is the unwritten answer.
    Octave(f32),
}

fn print_study<const N: usize>(
    name: &str,
    take: Take,
    bars: &[[Cell; N]],
    track: Track,
) -> Result<(), Box<dyn Error>> {
    let grid = Q::BAR.over(Q::bars(N as i64))?;
    let mut desk = plain_desk();
    desk.master.ratio = 1.0;
    desk.master.makeup_db = 0.0;
    desk.master.shelf_db = 0.0;
    let chart = Chart {
        bpm: take.bpm,
        end: Q::bars(bars.len() as i64),
        key: 2,
        sections: Vec::new(),
        desk,
    };
    let seconds = 240.0 * grid.to_f64() / take.bpm.get();
    for (step, cell) in bars.iter().flatten().enumerate() {
        if let Cell::Octave(_) = cell {
            let start = step as f64 * seconds;
            println!(
                "{name}: jump {start:.6} s, reel boundary {:.6} s",
                start + seconds / 2.0
            );
        }
    }
    for (version, split, inside) in [
        ("split", true, true),
        ("joined", false, true),
        ("open", false, false),
    ] {
        let mut ground = Vec::new();
        let mut plays = Vec::new();
        for (step, &cell) in bars.iter().flatten().enumerate() {
            let play = |edits| Play {
                step: step as u32,
                steps: 1,
                edits,
            };
            ground.push(match cell {
                Cell::Slice(i) => i,
                Cell::Rest => {
                    plays.push(play(vec![Edit::Rest]));
                    0
                }
                Cell::Octave(v) => {
                    let (velocity, pitch) = (Edit::Velocity(v), Edit::Pitch(12.0));
                    if split {
                        plays.push(play(vec![velocity]));
                        plays.push(play(vec![pitch]));
                    } else {
                        plays.push(play(vec![velocity, pitch]));
                    }
                    0
                }
            });
        }
        let tape = Tape {
            take: take.clone(),
            grid,
            phrases: vec![Cuts {
                at: Q::ZERO,
                step: grid,
                ground,
                plays,
            }],
            fit: Fit::Record,
            inside,
        };
        let mut score = Score::<TowerLock>::new(chart.clone(), &[]);
        score.tape("reel", &[], tape, Out::Strip(Strip::plain(track)))?;
        let audio = measure::render(&score, 2.0)?;
        let file = format!("undertow-{name}-{version}.wav");
        let mut writer = play::wav::Writer::create_new(Path::new(&file))?;
        writer.push(&audio)?;
        writer.finish()?;
    }
    Ok(())
}

fn note<H>(at: Q, len: Q, hit: H, vel: Vel) -> Placed<Sounding<H>> {
    Placed {
        at,
        len,
        v: Sounding {
            hit,
            vel,
            glide: None,
        },
    }
}

// Cinder: sink the kick under the ride, break the backbeat into a three,
// then pull the kit out from under the little double-time tom answers.
fn cinder() -> Result<(), Box<dyn Error>> {
    use Cell::{Octave as up, Rest as x, Slice};
    use Drum::{China, FloorTom, Ghost, Hat, Kick, OpenHat, Ride, Snare};

    let mut notes = Vec::new();
    let mut marks = Vec::new();
    for (i, drum, tune, v, mark) in [
        (0, FloorTom, -4.0, 0.78, Mark::Tom),
        (1, Snare, 2.0, 1.0, Mark::Snare),
        (2, Hat, -3.0, 0.61, Mark::Hat),
        (3, Ghost, -2.0, 0.52, Mark::Ghost),
        (4, Kick, -5.0, 1.0, Mark::Kick),
        (5, Ride, -4.0, 0.47, Mark::Hat),
        (6, Kick, -3.0, 0.79, Mark::Kick),
        (7, OpenHat, -6.0, 0.67, Mark::Hat),
        (8, Snare, -4.0, 0.92, Mark::Snare),
        (9, Hat, -2.0, 0.36, Mark::Hat),
        (10, Kick, -5.0, 1.0, Mark::Kick),
        (10, China, -7.0, 0.65, Mark::Hat),
    ] {
        let at = Q::sixteenths(i);
        let hit = Stroke {
            drum,
            tune,
            roll: 0.0,
        };
        notes.push(note(at, Q::sixteenths(1), hit, Vel::new(v)?));
        marks.push((at, mark));
    }
    let take = Take {
        bpm: Bpm::whole(160)?,
        players: vec![Box::new(Voiced {
            recipe: Kit::new(kit::TIGHT),
            notes,
            pitch: None,
            levels: Vec::new(),
        })],
        chain: Chain {
            room: -15.0,
            decay: 0.42,
            size: 0.37,
            threshold: -17.0,
            ratio: 5.0,
            makeup: 4.0,
            drive: 0.43,
            wear: 0.12,
            tone: 11_000.0,
        },
        length: Q::BAR,
        tail: Q::ratio::<1, 4>(),
        marks,
    };
    let (t, s, h, g, k, r) = (Slice(0), Slice(1), Slice(2), Slice(3), Slice(4), Slice(5));
    let (b, o, d, l, c) = (Slice(6), Slice(7), Slice(8), Slice(9), Slice(10));
    let bars = [
        [c, l, h, b, s, g, r, k, l, b, o, g, d, l, h, g],
        [k, b, h, g, s, l, k, r, g, s, h, b, d, g, up(0.93), x],
        [c, g, h, k, d, l, r, b, up(0.98), x, x, up(0.72), x, x, t, g],
        [k, r, b, g, s, g, h, k, t, g, o, b, s, d, up(0.84), x],
        [k, b, r, k, s, l, g, s, b, h, d, g, up(0.94), x, up(0.58), x],
        [c, r, t, b, d, g, k, k, up(0.97), x, x, x, x, x, x, x],
    ];
    print_study(
        "cinder",
        take,
        &bars,
        Track {
            level: -5.0,
            ..Track::PLAIN
        },
    )
}

// Glass: a D minor question. The C-sharp is on the reel but never in
// the score. Let the D an octave up answer itself progressively further away.
fn glass() -> Result<(), Box<dyn Error>> {
    use Cell::{Octave as up, Rest as x, Slice as ring};

    let mut notes = Vec::new();
    let mut marks = Vec::new();
    for (eighth, pitch, v) in [
        (0, 62.0, 0.56),
        (1, 73.0, 1.0),
        (6, 57.0, 0.68),
        (10, 65.0, 0.48),
        (14, 64.0, 0.54),
        (18, 62.0, 0.63),
        (22, 70.0, 0.38),
    ] {
        let at = Q::sixteenths(2 * eighth);
        notes.push(note(at, Q::sixteenths(4), Tone::at(pitch), Vel::new(v)?));
        marks.push((at, Mark::Tone));
    }
    let take = Take {
        bpm: Bpm::whole(80)?,
        players: vec![Box::new(Voiced {
            recipe: Hands::new(Played::TubularBells),
            notes,
            pitch: None,
            levels: Vec::new(),
        })],
        chain: Chain {
            room: -22.0,
            decay: 0.8,
            size: 0.9,
            threshold: -14.0,
            ratio: 2.0,
            makeup: 3.0,
            drive: 0.04,
            wear: 0.0,
            tone: 15_000.0,
        },
        length: Q::bars(3),
        tail: Q::ratio::<1, 4>(),
        marks,
    };
    let bars = [
        [ring(6), ring(7), x, ring(10), ring(14), x, up(0.94), x],
        [up(0.56), x, x, ring(22), ring(23), ring(6), ring(7), x],
        [ring(10), ring(11), ring(14), x, up(0.98), x, up(0.63), x],
        [ring(18), ring(19), ring(20), up(0.42), x, x, x, x],
    ];
    let track = Track {
        level: -2.0,
        room: Some(-16.0),
        ..Track::PLAIN
    };
    print_study("glass", take, &bars, track)
}

fn main() -> Result<(), Box<dyn Error>> {
    cinder()?;
    glass()
}
