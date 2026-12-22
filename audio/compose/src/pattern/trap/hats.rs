//! The hats as a finite lattice. A beat is 240 ticks, so twos, threes
//! and fives all divide it exactly: a beat of hats is one of a few cells,
//! each a whole number of even steps. A grammar says which cells a way of
//! playing is made of; a groove is a bar, its answer and its two fills,
//! frozen for the whole song: an eight-bar phrase is `A B A fill | A B A
//! turn`, so only bar four and bar eight change and the rest is the same
//! pocket over and over.

use super::beat::Hit;
use super::hook::BEAT;
use synth::instruments::node::Drum;
use seed::Rng;

/// The widest step, in ticks, that still reads as a roll: a 1/24.
const ROLL_STEP: u32 = BEAT / 6;
/// Hat hits in one beat from which the beat is a burst, and the most
/// bursts a bar holds: the space around them is the groove.
const BURST_HITS: u32 = 6;
const MAX_BURSTS: usize = 2;

/// How half a beat is divided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HalfDiv {
    Rest,
    Eighth,
    Sixteenth,
    Triplet24,
    Ratchet32,
    Ratchet48,
}

impl HalfDiv {
    /// Hits in the half beat.
    const fn steps(self) -> u32 {
        match self {
            HalfDiv::Rest => 0,
            HalfDiv::Eighth => 1,
            HalfDiv::Sixteenth => 2,
            HalfDiv::Triplet24 => 3,
            HalfDiv::Ratchet32 => 4,
            HalfDiv::Ratchet48 => 6,
        }
    }
}

/// Even hits inside a beat: `steps` of them over `span` ticks from
/// `start` ticks into the beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    start: u32,
    span: u32,
    steps: u32,
}

impl Run {
    /// Ticks from one hit to the next.
    fn step(self) -> u32 {
        self.span.checked_div(self.steps).unwrap_or(0)
    }

    /// Ticks into the beat of hit `i`.
    fn tick(self, i: u32) -> u32 {
        self.start + self.step() * i
    }

    /// Three hits or more, a 1/24 apart or closer: played as one
    /// gesture, with a ramp and a contour.
    fn is_roll(self) -> bool {
        self.steps >= 3 && self.step() <= ROLL_STEP
    }
}

/// How one beat of hats is divided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BeatCell {
    Steady8,
    Steady16,
    Triplet12,
    Triplet24,
    Ratchet32,
    Ratchet48,
    Quint20,
    /// Each half divided its own way.
    Split(HalfDiv, HalfDiv),
    /// No hats: the pocket left open.
    Rest,
}

impl BeatCell {
    /// Hits over the whole beat, for a cell that is not split.
    const fn whole(self) -> u32 {
        match self {
            BeatCell::Steady8 => 2,
            BeatCell::Steady16 => 4,
            BeatCell::Triplet12 => 3,
            BeatCell::Triplet24 => 6,
            BeatCell::Ratchet32 => 8,
            BeatCell::Ratchet48 => 12,
            BeatCell::Quint20 => 5,
            BeatCell::Split(..) | BeatCell::Rest => 0,
        }
    }

    /// Its runs of even hits, in order: one, or two for a split, with a
    /// half that rests left out.
    fn runs(self) -> impl Iterator<Item = Run> {
        let half = BEAT / 2;
        let run =
            |start: u32, span: u32, steps: u32| (steps > 0).then_some(Run { start, span, steps });
        let runs = match self {
            BeatCell::Split(first, second) => {
                [run(0, half, first.steps()), run(half, half, second.steps())]
            }
            cell => [run(0, BEAT, cell.whole()), None],
        };
        runs.into_iter().flatten()
    }

    fn is_burst(self) -> bool {
        self.runs().map(|r| r.steps).sum::<u32>() >= BURST_HITS
    }
}

/// `cells` with no more than [`MAX_BURSTS`] bursts: the last ones stay
/// (a fill belongs at the end of its bar) and those before them are
/// `calm`.
fn tamed(mut cells: [BeatCell; 4], calm: BeatCell) -> [BeatCell; 4] {
    let calm = if calm.is_burst() {
        BeatCell::Steady8
    } else {
        calm
    };
    let bursts = cells.iter().filter(|c| c.is_burst()).count();
    let mut spare = bursts.saturating_sub(MAX_BURSTS);
    for cell in &mut cells {
        if spare > 0 && cell.is_burst() {
            *cell = calm;
            spare -= 1;
        }
    }
    cells
}

/// A way of playing the hats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    /// Razor 1/32 and 1/48 rolls falling in pitch, hats ahead.
    Southside,
    /// Triplets against sixteenths, a tight pocket.
    Detroit,
    /// 1/12 all the way, 1/24 where it turns, everything late.
    Hypnosis,
    /// Fives on fixed beats over a backbeat that does not move.
    Quint,
    /// Eighths and silence; a micro-ratchet only where a phrase turns.
    Minimal,
}

/// What a mode's grooves are drawn from.
struct Grammar {
    steady: &'static [BeatCell],
    spice: &'static [BeatCell],
    fills: &'static [BeatCell],
    /// The ticks its percussion falls on a multiple of.
    grid: u32,
    percs: &'static [Drum],
    perc_count: (usize, usize),
    /// Milliseconds its hats and its snare lean off the grid (before it,
    /// below zero): the least and the most.
    hats_ms: (f32, f32),
    snare_ms: (f32, f32),
    /// Semitones a roll bends over its length, and whether it falls.
    contour: (f32, f32),
    falls: bool,
}

use BeatCell::{
    Quint20, Ratchet32, Ratchet48, Rest, Split, Steady8, Steady16, Triplet12, Triplet24,
};
use HalfDiv::{Eighth, Sixteenth};

impl Mode {
    pub(super) const ALL: [Mode; 5] = [
        Mode::Southside,
        Mode::Detroit,
        Mode::Hypnosis,
        Mode::Quint,
        Mode::Minimal,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Mode::Southside => "southside",
            Mode::Detroit => "detroit",
            Mode::Hypnosis => "triplet",
            Mode::Quint => "quint",
            Mode::Minimal => "minimal",
        }
    }

    fn grammar(self) -> Grammar {
        match self {
            Mode::Southside => Grammar {
                steady: &[Steady16, Steady16, Steady16, Steady8],
                spice: &[
                    Ratchet32,
                    Split(Sixteenth, HalfDiv::Ratchet32),
                    Split(Sixteenth, HalfDiv::Ratchet48),
                    Split(HalfDiv::Ratchet32, Sixteenth),
                ],
                fills: &[
                    Ratchet32,
                    Split(HalfDiv::Ratchet32, HalfDiv::Ratchet48),
                    Ratchet48,
                ],
                grid: BEAT / 4,
                percs: &[Drum::Ghost, Drum::HighTom],
                perc_count: (1, 2),
                hats_ms: (-6.0, -2.0),
                snare_ms: (2.0, 6.0),
                contour: (5.0, 9.0),
                falls: true,
            },
            Mode::Detroit => Grammar {
                steady: &[Steady16, Triplet12, Steady8, Steady16],
                spice: &[
                    Triplet12,
                    Triplet24,
                    Split(Eighth, HalfDiv::Triplet24),
                    Split(HalfDiv::Rest, Sixteenth),
                ],
                fills: &[
                    Triplet24,
                    Split(Sixteenth, HalfDiv::Ratchet32),
                    Ratchet32,
                ],
                grid: BEAT / 3,
                percs: &[Drum::Ghost, Drum::Cowbell, Drum::MidTom],
                perc_count: (2, 4),
                hats_ms: (-2.0, 1.0),
                snare_ms: (2.0, 4.0),
                contour: (2.0, 4.0),
                falls: false,
            },
            Mode::Hypnosis => Grammar {
                steady: &[Triplet12],
                spice: &[Triplet24, Split(Eighth, HalfDiv::Triplet24), Triplet12],
                fills: &[
                    Triplet24,
                    Ratchet48,
                    Split(HalfDiv::Triplet24, HalfDiv::Ratchet48),
                ],
                grid: BEAT / 3,
                percs: &[Drum::Ghost, Drum::FloorTom],
                perc_count: (1, 3),
                hats_ms: (1.0, 4.0),
                snare_ms: (6.0, 12.0),
                contour: (3.0, 5.0),
                falls: false,
            },
            Mode::Quint => Grammar {
                steady: &[Steady16, Steady8],
                spice: &[Quint20, Quint20, Split(Eighth, Sixteenth)],
                fills: &[
                    Quint20,
                    Triplet24,
                    Split(Sixteenth, HalfDiv::Ratchet32),
                ],
                grid: BEAT / 5,
                percs: &[Drum::HighTom, Drum::MidTom, Drum::Ghost],
                perc_count: (2, 3),
                hats_ms: (-1.0, 3.0),
                snare_ms: (4.0, 9.0),
                contour: (2.0, 5.0),
                falls: false,
            },
            Mode::Minimal => Grammar {
                steady: &[Steady8, Steady8, Rest],
                spice: &[Steady8, Rest, Steady16],
                fills: &[
                    Split(Eighth, HalfDiv::Ratchet32),
                    Split(HalfDiv::Rest, HalfDiv::Ratchet32),
                    Split(Eighth, HalfDiv::Ratchet48),
                ],
                grid: BEAT / 4,
                percs: &[Drum::Ghost],
                perc_count: (1, 2),
                hats_ms: (-1.0, 1.0),
                snare_ms: (2.0, 3.5),
                contour: (4.0, 7.0),
                falls: true,
            },
        }
    }
}

/// A song's hats and percussion: a bar, its answer and its two fills.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Groove {
    a: [BeatCell; 4],
    b: [BeatCell; 4],
    fill: [BeatCell; 4],
    turn: [BeatCell; 4],
    contour: f32,
    falls: bool,
    /// The percussion of a bar and of its answer: ticks into the bar,
    /// the drum, how loud.
    percs: [Vec<(u32, Drum, f32)>; 2],
    /// The beat of a bar, and of its answer, whose last hat is open.
    open: [Option<usize>; 2],
    /// Ticks the hats and the snare lean off the grid.
    pub hats_lean: i32,
    pub snare_lean: i32,
}

fn set(cells: &mut [BeatCell; 4], beat: usize, cell: BeatCell) {
    if let Some(slot) = cells.get_mut(beat) {
        *slot = cell;
    }
}

impl Groove {
    /// A groove of `mode` at `bpm`: a busier one if `dense`.
    pub(super) fn drawn(mode: Mode, bpm: u32, rng: &mut Rng, dense: bool) -> Groove {
        let g = mode.grammar();
        let home = g.steady.first().copied().unwrap_or(Steady16);
        let of = |rng: &mut Rng, from: &[BeatCell]| rng.pick(from).copied().unwrap_or(home);
        let mut a = [
            home,
            of(rng, g.steady),
            of(rng, g.steady),
            of(rng, g.steady),
        ];
        // The roll's place: into the next bar, or into the backbeat. A
        // dense groove has both.
        let place = if rng.chance(0.6) { 3 } else { 1 };
        set(&mut a, place, of(rng, g.spice));
        // The answer: one beat said another way, the roll's place kept;
        // a dense groove answers with a second roll.
        let mut b = a;
        set(&mut b, 2 * rng.below(2), of(rng, g.steady));
        set(&mut b, place, of(rng, g.spice));
        if dense {
            set(&mut b, 4 - place, of(rng, g.spice));
        }
        let mut fill = a;
        set(&mut fill, 3, of(rng, g.fills));
        let mut turn = b;
        set(&mut turn, 2, of(rng, g.spice));
        set(&mut turn, 3, g.fills.last().copied().unwrap_or(home));
        let mut percs = || {
            // Off the beats, and clear of the backbeat.
            let free = |at: &u32| !at.is_multiple_of(BEAT) && at.abs_diff(2 * BEAT) >= BEAT / 4;
            let slots = 1..4 * BEAT / g.grid.max(1);
            let mut places: Vec<u32> = slots.map(|k| k * g.grid).filter(free).collect();
            rng.shuffle(&mut places);
            let (lo, hi) = g.perc_count;
            let count = lo + rng.below(hi.saturating_sub(lo) + 1);
            let mut bar: Vec<(u32, Drum, f32)> = Vec::new();
            for at in places.into_iter().take(count) {
                let drum = rng.pick(g.percs).copied().unwrap_or(Drum::Ghost);
                bar.push((at, drum, rng.range(0.3, 0.46)));
            }
            bar.sort_by_key(|p| p.0);
            bar
        };
        let percs = [percs(), percs()];
        let mut open = || {
            rng.chance(if dense { 0.85 } else { 0.4 })
                .then(|| rng.below(4))
        };
        let open = [open(), open()];
        // (Milliseconds as ticks at this tempo.)
        let lean = |rng: &mut Rng, (lo, hi): (f32, f32)| {
            (rng.range(lo, hi) / 60_000.0 * bpm as f32 * BEAT as f32).round() as i32
        };
        let hats_lean = lean(rng, g.hats_ms);
        let snare_lean = lean(rng, g.snare_ms);
        Groove {
            a: tamed(a, home),
            b: tamed(b, home),
            fill: tamed(fill, home),
            turn: tamed(turn, home),
            contour: rng.range(g.contour.0, g.contour.1).round(),
            falls: g.falls,
            percs,
            open,
            hats_lean,
            snare_lean,
        }
    }

    /// The cells of the bar at `place` of its eight-bar phrase.
    fn row(&self, place: usize) -> [BeatCell; 4] {
        match place % 8 {
            3 => self.fill,
            7 => self.turn,
            odd if odd % 2 == 1 => self.b,
            _ => self.a,
        }
    }

    /// The hats of the bar at `place` of its phrase: ticks from the
    /// bar's start. A roll is one gesture: it swells into a beat or dies
    /// away from one, bending as it goes.
    pub(super) fn hats(&self, place: usize) -> Vec<Hit> {
        let cells = self.row(place);
        let mut out: Vec<Hit> = Vec::new();
        let hat = |at: u32, loud: f32, tune: f32| Hit {
            at,
            drum: Drum::Hat,
            loud,
            tune,
        };
        for (beat, cell) in (0u32..).zip(cells) {
            let from = beat * BEAT;
            if cell.runs().any(|r| r.is_roll()) {
                let swells = beat % 2 == 1;
                let (first, last) = if swells { (0.3, 0.78) } else { (0.72, 0.26) };
                let up = swells && !self.falls;
                let bend = if up { self.contour } else { -self.contour };
                let ends = cell.runs().map(|r| r.tick(r.steps.saturating_sub(1)));
                let end = ends.max().unwrap_or(0).max(1) as f32;
                for run in cell.runs() {
                    for i in 0..run.steps {
                        let through = run.tick(i) as f32 / end;
                        let loud = first + (last - first) * through;
                        out.push(hat(from + run.tick(i), loud, bend * through));
                    }
                }
                continue;
            }
            for run in cell.runs() {
                for i in 0..run.steps {
                    let loud = match run.tick(i) {
                        0 => 0.6,
                        t if t == BEAT / 2 => 0.5,
                        _ => 0.4,
                    };
                    out.push(hat(from + run.tick(i), loud, 0.0));
                }
            }
        }
        // An open hat where the groove has one: the last hat of its beat
        // opens, unless that beat rolls.
        let open = self.open.get(place % 2).copied().flatten();
        let plain = |beat: &usize| {
            let cell = cells.get(*beat).copied().unwrap_or(Rest);
            !cell.runs().any(|r| r.is_roll())
        };
        if let Some(beat) = open.filter(plain) {
            let from = beat as u32 * BEAT;
            let last = (out.iter_mut())
                .filter(|h| (from..from + BEAT).contains(&h.at))
                .max_by_key(|h| h.at);
            if let Some(hit) = last {
                hit.drum = Drum::OpenHat;
                hit.loud = 0.58;
            }
        }
        out.sort_by_key(|h| h.at);
        out
    }

    /// The percussion of the bar at `place` of its phrase.
    pub(super) fn percs(&self, place: usize) -> Vec<Hit> {
        let none: &[(u32, Drum, f32)] = &[];
        let bar = self.percs.get(place % 2).map_or(none, Vec::as_slice);
        bar.iter()
            .map(|&(at, drum, loud)| Hit {
                at,
                drum,
                loud,
                tune: 0.0,
            })
            .collect()
    }
}
