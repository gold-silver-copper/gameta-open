//! Section treatments: the old app's ways of turning a returning section,
//! each on a whole section of the breakcore etude's break (taken at 120 bpm,
//! played at 170), each coming in and going out on a bar line over a 64th of
//! a beat. Two bars a section, the same two bars of the break each time:
//! plain; crushed to 5 bits at 8 kHz (a sixth of the rate) on the break's
//! strip; plain; double time on tape (each sixteenth of the take in a 32nd,
//! twice as fast: an octave up); double time in grains (as fast, its pitch
//! kept); a low-pass swept up from 444 to 2894 Hz (his tease's); a band-pass
//! swept down from 3 kHz to 600 Hz; and a plain bar. Through the dark
//! world's breakcore master.

use crate::breakcore::{self, TAKE, pos, refused};
use crate::etudes::{Etude, Refused, sixteenths};
use dsp::MasterSettings;
use synth::fx::desk::{Desk, Space, Track};
use synth::fx::{BandPass, Both, Crush, LowPass, Utility};
use synth::song::{Beat, Curve, Song, SongBuilder, Unit};
use synth::tape::{Bends, Cloud, Material, Reach, TapeBeat};

pub const ETUDE: Etude = Etude {
    name: "treatments",
    says: "a break crushed, in double time on tape and in grains, and swept, a section each",
    length: BARS,
    from: TAKE,
    bars: BARS - TAKE,
    make: song,
    measure: None,
};

/// The sections' first bars: crushed, plain again, double time on tape,
/// in grains, low-passed, band-passed, and the plain bar after.
const CRUSHED: usize = TAKE + 2;
const PLAIN: usize = TAKE + 4;
const TAPE: usize = TAKE + 6;
const GRAINS: usize = TAKE + 8;
const LOW: usize = TAKE + 10;
const BAND: usize = TAKE + 12;
const AFTER: usize = TAKE + 14;
const BARS: usize = AFTER + 1;
/// Sixteenths of the take a section plays (its first two bars).
const STEPS: usize = 32;
/// The double time's grains (s): aligned, four over each other, unsprayed.
/// Of 20, 35 (sprayed 4 ms, as the music writer's fitted breaks), 50 and 60
/// ms, the shortest kept the break's level best: 0.9 dB under it played
/// straight, the 35 ms 3.4 dB, its attacks blunted most.
const GRAIN: f32 = 0.02;

/// A treatment's edge: `from` until a 64th of a beat before the bar line,
/// `to` from it (so the first hit on either side is wholly its own
/// section's: an edge from the bar line lets the hit on it through
/// untreated for those milliseconds).
fn edge(bar: usize, from: f32, to: f32) -> Result<[(Beat, f32); 2], Refused> {
    let at = pos(bar, 0);
    let before = at.checked_sub(Beat::parts::<64>(1)).map_err(refused)?;
    Ok([(before, from), (at, to)])
}

/// A curve at `off` but over `bar..end`, where it moves from `on` to `to`.
fn section<U: Unit>(
    bar: usize,
    end: usize,
    off: f32,
    on: f32,
    to: f32,
) -> Result<Curve<U>, Refused> {
    let [a, b] = edge(bar, off, on)?;
    let [c, d] = edge(end, to, off)?;
    Ok(Curve::new([a, b, c, d]))
}

fn song() -> Result<Song, Refused> {
    let (drums_taken, _) = breakcore::take()?;
    let mut s = SongBuilder::new(breakcore::map()?);
    let desk = Desk::with_master(&mut s, Space::PLAIN, MasterSettings::BREAKCORE_DARK);
    let named = breakcore::strokes()?.into_iter().map(|(b, l, _)| (b, l));
    let mut drums = Material::captured(&mut s, &drums_taken, named).map_err(refused)?;
    let grid = drums.grid(TapeBeat::sixteenths(1)).map_err(refused)?;
    let two = grid.get(..STEPS).unwrap_or(&[]);
    let straight = drums.straight(two, Reach::Onward).map_err(refused)?;
    for bar in [TAKE, CRUSHED, PLAIN, LOW, BAND] {
        (drums.write(&mut s, pos(bar, 0), sixteenths(1), &straight)).map_err(refused)?;
    }
    if let Some(first) = grid.get(..1) {
        let one = drums.straight(first, Reach::Onward).map_err(refused)?;
        (drums.write(&mut s, pos(AFTER, 0), sixteenths(4), &one)).map_err(refused)?;
    }
    // Double time: each sixteenth of the take in a 32nd, read twice as
    // fast; on tape an octave up, in grains at its own pitch.
    let twice = Bends::new(&[(0.0, 2.0)]).map_err(refused)?;
    let cloud = Cloud::new(GRAIN, 4.0 / GRAIN, 0.0, 0.0, true).map_err(refused)?;
    let (mut fast, mut grains) = (straight.clone(), straight.clone());
    for k in 0..STEPS as u32 {
        fast = fast.bend(k, twice).map_err(refused)?;
        grains = grains
            .bend(k, twice)
            .map_err(refused)?
            .grains(k, cloud)
            .map_err(refused)?;
    }
    for (bar, phrase) in [(TAPE, &fast), (GRAINS, &grains)] {
        for half in [0, 1] {
            let at = pos(bar + half, 0);
            (drums.write(&mut s, at, Beat::parts::<8>(1), phrase)).map_err(refused)?;
        }
    }

    // The break's strip: the crusher, the low-pass, then beside each other
    // the band-pass and its way round, crossfaded.
    let crush = s.add(Both::<Crush>::new());
    let bits = section(CRUSHED, PLAIN, 24.0, 5.0, 5.0)?;
    s.bind(crush, Both::port(Crush::BITS), bits);
    let rate = section(CRUSHED, PLAIN, 48_000.0, 8_000.0, 8_000.0)?;
    s.bind(crush, Both::port(Crush::RATE), rate);
    let crushed = s.chain(drums.deck().pair(), crush);
    let low = s.add(LowPass::new());
    let corner = section(LOW, BAND, 20_000.0, 444.0, 2_894.0)?;
    s.bind(low, LowPass::CUTOFF, corner);
    let lowed = s.chain(crushed, low);
    let band = s.add(BandPass::new());
    let centre = Curve::new([(pos(BAND, 0), 3_000.0), (pos(AFTER, 0), 600.0)]);
    s.bind(band, BandPass::CUTOFF, centre);
    s.bind(band, BandPass::Q, Curve::constant(1.5));
    let banded = s.chain(lowed, band);
    let (round, through) = (s.add(Utility::new()), s.add(Utility::new()));
    s.bind(
        round,
        Utility::GAIN,
        section(BAND, AFTER, 0.0, -96.0, -96.0)?,
    );
    // (The band-pass keeps a third of the break's power: up 5 dB.)
    s.bind(
        through,
        Utility::GAIN,
        section(BAND, AFTER, -96.0, 5.0, 5.0)?,
    );
    let round = s.chain(lowed, round);
    let through = s.chain(banded, through);
    let track = Track {
        level: 1.0,
        ..Track::LOW
    };
    desk.track(&mut s, round, track);
    desk.track(&mut s, through, track);
    s.build().map_err(refused)
}
