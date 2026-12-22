//! The metal break: does a low eight-string riff stay tight and heard under
//! a pitched-up break and a gabber kick? The breakcore etude's break (taken
//! at 120 bpm, played at 170: six semitones up) through its four cut
//! phrases; a gabber kick on every beat on F#1; two eight-string takes
//! (the thall rig) hard left and right through a grit bus, chugging
//! sixteenths on F#1 and G1 with rests between, an open chord each second
//! bar. Through the dark world's master. The break is high-passed at 300
//! Hz and the guitars sit as loud as it (what the measure asked: see the
//! instruments notes).

use crate::breakcore::{self, CUT, TAKE, pos, refused};
use crate::etudes::{Etude, Refused, sixteenths};
use dsp::MasterSettings;
use synth::fx::Utility;
use synth::fx::desk::{Desk, DriveBus, Space, Track};
use synth::instruments::node::guitar::{self, Guitar, Pick};
use synth::instruments::node::{Gabber, gabber};
use synth::song::{Beat, Curve, Note, Song, SongBuilder};
use synth::tape::{Material, TapeBeat};

pub const ETUDE: Etude = Etude {
    name: "metal-break",
    says: "an eight-string riff and a gabber kick under the breakcore etude's pitched-up break",
    length: breakcore::BARS,
    from: TAKE,
    bars: CUT,
    make: song,
    measure: None,
};

/// The riff over a bar: (sixteenth, pitch); each a palm-muted chug.
const RIFF: [(usize, f32); 10] = [
    (0, 30.0),
    (1, 30.0),
    (3, 30.0),
    (4, 31.0),
    (6, 30.0),
    (8, 30.0),
    (9, 30.0),
    (11, 31.0),
    (12, 30.0),
    (14, 30.0),
];
/// The open chord every second bar's last beat.
const OPEN: [f32; 3] = [30.0, 37.0, 42.0];

fn song() -> Result<Song, Refused> {
    let (drums_taken, _) = breakcore::take()?;
    let mut s = SongBuilder::new(breakcore::map()?);
    let space = Space {
        decay: 1.6,
        ..Space::default()
    };
    let desk = Desk::with_master(&mut s, space, MasterSettings::DARK);
    let named = breakcore::strokes()?.into_iter().map(|(b, l, _)| (b, l));
    let mut drums = Material::captured(&mut s, &drums_taken, named).map_err(refused)?;
    let grid = drums.grid(TapeBeat::sixteenths(1)).map_err(refused)?;
    let step = sixteenths(1);
    for (p, phrase) in breakcore::phrases(&drums, &grid)
        .map_err(refused)?
        .iter()
        .enumerate()
    {
        drums
            .write(&mut s, pos(TAKE + 2 * p, 0), step, phrase)
            .map_err(refused)?;
    }
    let cut = Track {
        level: 1.0,
        room: Some(-20.0),
        ..Track::LOW
    };
    // (The break gives its lows to the gabber and the riff: under 300 Hz
    // its own kick only muddies theirs.)
    let hp = s.add(synth::fx::HighPass::new());
    s.bind(hp, synth::fx::HighPass::CUTOFF, Curve::constant(300.0));
    let thin = s.chain(drums.deck().pair(), hp);
    desk.track(&mut s, thin, cut);

    let kick = s.add(Gabber::new(gabber::GABBER));
    let low = Track {
        level: -6.0,
        ..Track::LOW
    };
    desk.track(&mut s, kick.pair(), low);

    let takes =
        [11, 29].map(|seed| guitar::rigged(&mut s, Guitar::with(guitar::THALL.patch).seed(seed)));
    let bus = s.add(Utility::new());
    for ((_, sound), side) in takes.into_iter().zip([-1.0, 1.0]) {
        let place = s.add(Utility::new());
        s.bind(place, Utility::BALANCE, Curve::constant(side));
        let placed = s.chain(sound, place);
        s.wire(placed, bus.pair());
    }
    let grit = DriveBus {
        drive: 0.7,
        crossover: 600.0,
    };
    let gritty = desk.drive_bus(&mut s, bus.pair(), grit);
    // (As loud as the break: 4 dB under it, the chugs smear under its
    // snares and the gabber's square. Ducked by the kick, no tighter.)
    let guitars = Track {
        level: 0.0,
        low_mono: true,
        ..Track::PLAIN
    };
    desk.track(&mut s, gritty, guitars);

    let short = Beat::parts::<16>(3);
    for bar in TAKE..TAKE + CUT {
        for beat in 0..4 {
            let boom = gabber::Boom { pitch: 30.0 };
            s.note(
                kick,
                Note::new(pos(bar, 4 * beat), step, boom).velocity(1.0),
            );
        }
        let last = (bar - TAKE) % 2 == 1;
        for (at, pitch) in RIFF.iter().copied().filter(|(at, _)| !last || *at < 12) {
            for (g, _) in takes {
                s.note(
                    g,
                    Note::new(pos(bar, at), short, Pick::at(pitch)).velocity(0.92),
                );
            }
        }
        if last {
            for pitch in OPEN {
                for (g, _) in takes {
                    let n = Note::new(pos(bar, 12), sixteenths(4), Pick::at(pitch));
                    s.note(g, n.velocity(1.0));
                }
            }
        }
    }
    s.build().map_err(refused)
}
