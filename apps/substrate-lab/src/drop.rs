//! The drop etude: 140 bpm in half time, F minor, twenty bars, written by
//! hand on the sounds built for it: the layered kick and snare
//! ([`dsp::dubdrum`]), the growl ([`dsp::growl`]) with its sub apart, and
//! the three-band compressor ([`dsp::ott`]) on the growl alone.
//!
//! - **Build** (4 bars): a pad, a kick on every beat, a snare roll that
//!   doubles, a riser; half a bar of nothing.
//! - **Drop** (8 bars): the kick on one, the snare on three; the bass a
//!   call and its answer a bar each, every note's mouth written (wubs by
//!   the count, a "yoi", a close, a rise); a fill every fourth bar.
//! - **Second drop** (8 bars): short barks with gaps between them, sixteenth
//!   hats, runs of fast wubs, said by a harsher voice (the rasp); the last
//!   note closing slowly.

use crate::etudes::{Etude, Refused, map};
use dsp::MasterSettings;
use fx::desk::{Desk, Pump, Space, Track};
use instruments::node::growl::{self, Growl, Growled};
use instruments::node::kit::{self, Drum, Kit, Stroke};
use instruments::node::pad::{self, Pad, Swell};
use instruments::node::{Riser, Sweep, riser};
use instruments::storm::Group;
use song::{Beat, Curve, NodeRef, Note, Song, SongBuilder};

/// 140 bpm.
const MBPM: u32 = 140_000;
const BARS: usize = 20;
/// Ticks in a beat and in a bar.
const BEAT: usize = 24;
const BAR: usize = 4 * BEAT;
/// The bar the drop begins on, and the second.
const DROP: usize = 4;
const SECOND: usize = 12;

pub const ETUDE: Etude = Etude {
    name: "drop",
    says: "a dubstep drop on the new kick, snare, growl and three-band \
           compressor: a call and answer of written wubs, then barks and gaps",
    length: BARS,
    from: 0,
    bars: BARS,
    make: song,
    measure: None,
};

const fn ticks(n: usize) -> Beat {
    Beat::parts::<24>(n as i64)
}

const fn pos(bar: usize, tick: usize) -> Beat {
    ticks(bar * BAR + tick)
}

// ---- The score ---------------------------------------------------------------

/// How a note's mouth moves over it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Says {
    /// Shut, open, shut, so many times.
    Wub(usize),
    /// Open at once, then half shut: "yoi".
    Yoi,
    /// Held open, closing a little.
    Open,
    /// Open to shut.
    Close,
    /// Shut to open.
    Rise,
}

impl Says {
    /// The mouth over a note of `len` ticks.
    fn curve<U: song::Unit>(self, len: usize) -> Curve<U> {
        let at = |part: f32| Beat::parts::<960>((40.0 * len as f32 * part) as i64);
        match self {
            Says::Wub(n) => {
                let n = n.max(1);
                Curve::new((0..=2 * n).map(|i| {
                    let open = if i % 2 == 1 { 1.0 } else { 0.0 };
                    (at(i as f32 / (2 * n) as f32), open)
                }))
            }
            Says::Yoi => Curve::new([(at(0.0), 0.1), (at(0.25), 1.0), (at(1.0), 0.35)]),
            Says::Open => Curve::new([(at(0.0), 0.95), (at(1.0), 0.7)]),
            Says::Close => Curve::new([(at(0.0), 1.0), (at(1.0), 0.0)]),
            Says::Rise => Curve::new([(at(0.0), 0.0), (at(1.0), 1.0)]),
        }
    }
}

/// A bass note: bar of the drop, tick, ticks, pitch, its mouth.
type Bass = (usize, usize, usize, f32, Says);

const F: f32 = 29.0;

const BASS: &[Bass] = &[
    // The drop: a call, an answer.
    (0, 0, 48, F, Says::Wub(2)),
    (0, 48, 24, F, Says::Yoi),
    (0, 72, 24, 32.0, Says::Wub(2)),
    (1, 0, 36, F, Says::Yoi),
    (1, 36, 12, 41.0, Says::Close),
    (1, 48, 48, F, Says::Wub(6)),
    (2, 0, 48, F, Says::Wub(2)),
    (2, 48, 24, 36.0, Says::Yoi),
    (2, 72, 24, 39.0, Says::Wub(3)),
    (3, 0, 24, F, Says::Open),
    (3, 24, 24, F, Says::Wub(4)),
    (3, 48, 24, 37.0, Says::Yoi),
    (4, 0, 48, F, Says::Wub(4)),
    (4, 48, 24, F, Says::Yoi),
    (4, 72, 24, 32.0, Says::Wub(2)),
    (5, 0, 24, 41.0, Says::Close),
    (5, 24, 24, F, Says::Yoi),
    (5, 48, 48, F, Says::Wub(8)),
    (6, 0, 36, F, Says::Wub(3)),
    (6, 36, 12, 36.0, Says::Close),
    (6, 48, 24, 39.0, Says::Yoi),
    (6, 72, 24, 36.0, Says::Yoi),
    (7, 0, 48, 37.0, Says::Rise),
    (7, 48, 24, 36.0, Says::Wub(4)),
    // The second drop: barks and gaps.
    (8, 0, 18, F, Says::Yoi),
    (8, 24, 18, F, Says::Yoi),
    (8, 48, 12, 41.0, Says::Close),
    (8, 60, 36, F, Says::Wub(3)),
    (9, 0, 18, 32.0, Says::Yoi),
    (9, 24, 18, 32.0, Says::Yoi),
    (9, 48, 48, F, Says::Wub(8)),
    (10, 0, 18, F, Says::Yoi),
    (10, 24, 18, F, Says::Yoi),
    (10, 48, 12, 44.0, Says::Close),
    (10, 60, 36, 36.0, Says::Wub(3)),
    (11, 0, 48, 37.0, Says::Wub(2)),
    (11, 48, 24, 36.0, Says::Rise),
    (12, 0, 18, F, Says::Yoi),
    (12, 24, 18, F, Says::Yoi),
    (12, 48, 12, 41.0, Says::Close),
    (12, 60, 36, F, Says::Wub(6)),
    (13, 0, 18, 34.0, Says::Yoi),
    (13, 24, 18, 34.0, Says::Yoi),
    (13, 48, 48, 32.0, Says::Wub(8)),
    (14, 0, 24, 36.0, Says::Open),
    (14, 24, 24, 37.0, Says::Wub(4)),
    (14, 48, 24, 39.0, Says::Yoi),
    (14, 72, 24, 41.0, Says::Wub(4)),
    (15, 0, 96, F, Says::Close),
];

/// The extra kicks of the drop's bars (ticks; every bar has one on the
/// bar), by the bar's place in four.
const KICKS: [&[usize]; 4] = [&[], &[84], &[60], &[36]];
/// The fill on a fourth bar's last beat: ticks and how hard.
const FILL: [(usize, f32); 4] = [(72, 0.7), (78, 0.8), (84, 0.9), (90, 1.0)];

const PAD_NOTES: [f32; 4] = [41.0, 53.0, 56.0, 60.0];
const DARK: pad::Setting = pad::Setting {
    amp: pad::adsr(1.5, 1.0, 0.9, 0.1),
    bright: 0.35,
    spread: 14.0,
    gain: 0.5,
};

const MASTER: MasterSettings = MasterSettings {
    drive: 0.35,
    makeup_db: 3.0,
    ..MasterSettings::BAND
};

// ---- The song ----------------------------------------------------------------

fn song() -> Result<Song, Refused> {
    let mut s = SongBuilder::new(map(MBPM)?);
    let space = Space {
        decay: 1.8,
        size: 1.0,
        echo: 0.75 * 60_000.0 / MBPM as f32,
        feedback: 0.4,
        ..Space::default()
    };
    let desk = Desk::with_master(&mut s, space, MASTER);
    s.bind(desk.room(), fx::Room::LOW_CUT, Curve::constant(300.0));
    let k = s.add(Kit::new(kit::DUB));
    let top = s.add(Growl::new(growl::YOI_TOP));
    let rasp = s.add(Growl::new(growl::RASP_TOP));
    let sub = s.add(Growl::new(growl::YOI_SUB));
    let press = s.add(fx::Ott::new());
    let (p, chorus) = pad::ensembled(&mut s, Pad::with(DARK));
    let r = s.add(Riser::new(riser::NOISE));

    kit::mixed(&desk, &mut s, k, |group| match group {
        Group::Kick => Track {
            level: -2.0,
            ..Track::LOW
        },
        Group::Snare => Track {
            level: -1.0,
            room: Some(-12.0),
            ..Track::PLAIN
        },
        Group::Hats => Track {
            level: -12.0,
            pan: 0.15,
            ..Track::PLAIN
        },
        _ => Track {
            level: -10.0,
            room: Some(-10.0),
            ..Track::PLAIN
        },
    });
    // The growl through the three-band compressor, its sub beside it and
    // not through it; both ducked by the kick.
    s.bind(press, fx::Ott::DEPTH, Curve::constant(0.8));
    s.bind(press, fx::Ott::OUT, Curve::constant(9.0));
    let pressed = s.chain(top.pair(), press);
    s.wire(rasp.pair(), press.pair());
    let pump = |depth: f32| Pump {
        depth,
        release: 0.08,
        ..kit::kick_pump(k)
    };
    let mids = Track {
        level: -8.0,
        room: Some(-18.0),
        ..Track::PLAIN
    };
    desk.pumped(&mut s, pressed, mids, pump(0.7));
    let lows = Track {
        level: -8.0,
        ..Track::LOW
    };
    desk.pumped(&mut s, sub.pair(), lows, pump(0.9));
    let pads = Track {
        level: -9.0,
        room: Some(-6.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, chorus, pads);
    let rise = Track {
        level: -12.0,
        room: Some(-8.0),
        ..Track::PLAIN
    };
    desk.track(&mut s, r.pair(), rise);

    // The build.
    for pitch in PAD_NOTES {
        let n = Note::new(pos(0, 0), ticks(3 * BAR + 48), Swell { pitch });
        s.note(p, n.velocity(0.7));
    }
    s.note(r, Note::new(pos(2, 0), ticks(BAR + 48), Sweep::RISE));
    for bar in 0..3 {
        for beat in 0..4 {
            hit(&mut s, k, bar, beat * BEAT, Drum::Kick, 0.9);
            hit(&mut s, k, bar, beat * BEAT + 12, Drum::Hat, 0.5);
        }
    }
    let roll = (0..8)
        .map(|i| 2 * BAR + 12 * i)
        .chain((0..4).map(|i| 3 * BAR + 6 * i))
        .chain((0..8).map(|i| 3 * BAR + 24 + 3 * i));
    for (i, tick) in roll.enumerate() {
        hit(&mut s, k, 0, tick, Drum::Snare, 0.5 + 0.025 * i as f32);
    }

    // The drops.
    for (bar, tick, len, pitch, says) in BASS {
        let at = pos(DROP + bar, *tick);
        // (The second drop is said by the harsher voice.)
        let said = if DROP + bar >= SECOND { rasp } else { top };
        for voice in [said, sub] {
            let n = Note::new(at, ticks(*len), Growled::at(*pitch)).velocity(1.0);
            s.note(voice, n.curve(Growl::MOUTH, says.curve(*len)));
        }
    }
    for bar in DROP..BARS {
        let place = (bar - DROP) % 4;
        let second = bar >= SECOND;
        hit(&mut s, k, bar, 0, Drum::Kick, 1.0);
        for tick in KICKS.get(place).copied().unwrap_or(&[]) {
            hit(&mut s, k, bar, *tick, Drum::Kick, 0.85);
        }
        hit(&mut s, k, bar, 48, Drum::Snare, 1.0);
        if place == 0 {
            hit(&mut s, k, bar, 0, Drum::Crash, 0.8);
        }
        if place == 3 && bar + 1 < BARS {
            for (tick, v) in FILL {
                hit(&mut s, k, bar, tick, Drum::Snare, v);
            }
        }
        let step = if second { 6 } else { 12 };
        for i in 0..BAR / step {
            let v = if i * step % 24 == 0 { 0.7 } else { 0.45 };
            hit(&mut s, k, bar, i * step, Drum::Hat, v);
        }
        if second {
            hit(&mut s, k, bar, 84, Drum::OpenHat, 0.5);
        }
    }
    s.build().map_err(|e| format!("drop: {e:?}"))
}

fn hit(s: &mut SongBuilder, k: NodeRef<Kit>, bar: usize, tick: usize, drum: Drum, v: f32) {
    s.note(
        k,
        Note::new(pos(bar, tick), ticks(3), Stroke::of(drum)).velocity(v),
    );
}
