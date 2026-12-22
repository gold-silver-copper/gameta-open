//! The pocket: two or four bars of 808 that go round. Each region has
//! its own way with the sub (where it strikes, how long it rings, where
//! it glides), and the strikes the kick doubles are chosen here too, so
//! the kit is fitted to the bass and never the other way round. A strike
//! is written over its bar's root: the chords move the pocket.

use super::hook::{BAR, STEP};
use synth::instruments::node::{BandPreset, KitPreset, band, kit};
use seed::Rng;

/// The lowest and highest note the sub is ever at, struck or glided to.
const SUB_FLOOR: i32 = 28;
const SUB_CEIL: i32 = 56;
/// The highest note a strike begins on.
const STRIKE_CEIL: i32 = SUB_FLOOR + 23;
/// Sixteenths in a bar, and in the two bars a cell is written over.
const BAR_STEPS: u32 = 16;
const CELL_STEPS: u32 = 32;
/// The shortest a strike is left: shorter, and it is a click.
const SHORTEST: u32 = STEP / 4;

/// Where a beat's low end comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Region {
    Atlanta,
    Drill,
    Memphis,
    Rage,
    Houston,
}

impl Region {
    pub(super) const ALL: [Region; 5] = [
        Region::Atlanta,
        Region::Drill,
        Region::Memphis,
        Region::Rage,
        Region::Houston,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Region::Atlanta => "atlanta",
            Region::Drill => "drill",
            Region::Memphis => "memphis",
            Region::Rage => "rage",
            Region::Houston => "houston",
        }
    }

    /// How its 808 is made to sound.
    pub(super) fn sub(self) -> BandPreset {
        match self {
            Region::Atlanta => band::EIGHT_SPINZ,
            Region::Drill => band::EIGHT_GLIDE,
            Region::Memphis => band::EIGHT_ZAY,
            Region::Rage => band::EIGHT_BLOWN,
            Region::Houston => band::EIGHT_SCREW,
        }
    }

    /// Its 808's level (dB): one that rings for bars sits lower than
    /// one cut short.
    pub(super) fn level(self) -> f32 {
        match self {
            Region::Drill => -6.5,
            Region::Atlanta => -7.5,
            Region::Rage => -8.0,
            Region::Memphis => -8.5,
            Region::Houston => -10.0,
        }
    }

    /// The drum machine it is played on.
    pub(super) fn kit(self) -> KitPreset {
        match self {
            Region::Drill | Region::Rage => kit::TR909,
            Region::Atlanta | Region::Memphis | Region::Houston => kit::TR808,
        }
    }

    /// The slowest and fastest it is played, in beats a minute.
    pub(super) fn tempo(self) -> (f32, f32) {
        match self {
            Region::Atlanta => (134.0, 148.0),
            Region::Drill => (138.0, 146.0),
            Region::Memphis => (122.0, 134.0),
            Region::Rage => (144.0, 158.0),
            Region::Houston => (108.0, 120.0),
        }
    }

    /// How late its odd sixteenths fall, as a share of a sixteenth: the
    /// least and the most.
    fn swing(self) -> (f32, f32) {
        match self {
            Region::Memphis => (0.3, 0.5),
            Region::Houston => (0.1, 0.2),
            Region::Atlanta | Region::Drill | Region::Rage => (0.0, 0.0),
        }
    }
}

/// `over` semitones over the root class `root`, moved an octave at a
/// time to where a strike begins.
pub(super) fn strike_pitch(root: i32, over: i32) -> i32 {
    let mut folded = SUB_FLOOR + (root - SUB_FLOOR).rem_euclid(12) + over;
    while folded < SUB_FLOOR {
        folded += 12;
    }
    while folded > STRIKE_CEIL {
        folded -= 12;
    }
    folded
}

/// The semitones a glide of `by` from `midi` goes: the other way where
/// that way leaves the sub's range, none where both do.
pub(super) fn glide(midi: i32, by: i32) -> Option<i32> {
    let lands = |by: i32| (SUB_FLOOR..=SUB_CEIL).contains(&(midi + by)) && by != 0;
    if lands(by) {
        Some(by)
    } else if lands(-by) {
        Some(-by)
    } else {
        None
    }
}

/// A glide still to be given its ticks: how far, how far into the strike
/// it waits (a share of the strike) and how long it takes.
#[derive(Clone, Copy)]
struct Curve {
    by: i32,
    wait: f32,
    span: u32,
}

/// A strike still to be given its ticks.
#[derive(Clone, Copy)]
struct Plan {
    /// Sixteenths from the pocket's start.
    step: u32,
    /// Semitones over the root.
    over: i32,
    loud: f32,
    /// The share of the time to the next strike that it rings.
    hold: f32,
    /// The kick is struck with it.
    kick: bool,
    curve: Option<Curve>,
}

impl Plan {
    fn at(step: u32, over: i32, loud: f32, hold: f32) -> Plan {
        Plan {
            step,
            over,
            loud,
            hold,
            kick: false,
            curve: None,
        }
    }

    fn kicked(self, kick: bool) -> Plan {
        Plan { kick, ..self }
    }

    fn gliding(self, by: i32, wait: f32, span: u32) -> Plan {
        Plan {
            curve: Some(Curve { by, wait, span }),
            hold: 1.0,
            ..self
        }
    }
}

/// One of `items`; the first where there is nothing to draw from.
fn one<T: Copy + Default>(rng: &mut Rng, items: &[T]) -> T {
    rng.pick(items).copied().unwrap_or_default()
}

/// Atlanta: one, the and of two, and four, each rung nearly into the next.
fn atlanta(rng: &mut Rng) -> Vec<Plan> {
    let colour = one(rng, &[0, 7, -2, 3]);
    let mut cell = Vec::new();
    for bar in 0..2 {
        let from = bar * BAR_STEPS;
        cell.push(Plan::at(from, 0, 0.96, 0.92).kicked(true));
        if rng.chance(0.3) {
            cell.push(Plan::at(from + 3, 0, 0.72, 0.8));
        }
        cell.push(Plan::at(from + 6, 0, 0.88, 0.92).kicked(rng.chance(0.7)));
        if rng.chance(0.45) {
            cell.push(Plan::at(from + 10, 0, 0.7, 0.8));
        }
        let over = if bar == 1 { colour } else { 0 };
        cell.push(Plan::at(from + 12, over, 0.92, 0.95).kicked(rng.chance(0.6)));
        if rng.chance(0.35) {
            cell.push(Plan::at(from + 14, over, 0.7, 0.8));
        }
    }
    cell
}

/// Drill: a long one, then offbeats in a darker colour, and a long arc
/// where the bar has room left.
fn drill(rng: &mut Rng) -> Vec<Plan> {
    const SHAPES: [&[u32]; 3] = [&[0, 6, 10], &[0, 3, 7, 10], &[0, 7, 11]];
    let mut cell = Vec::new();
    for bar in 0..2 {
        let from = bar * BAR_STEPS;
        let shape = one(rng, &SHAPES);
        for (i, step) in shape.iter().enumerate() {
            let plan = if i == 0 {
                Plan::at(from + step, 0, 0.95, 0.9).kicked(true)
            } else {
                let over = one(rng, &[0, 1, 3, -2, 0]);
                Plan::at(from + step, over, 0.85, 0.85).kicked(rng.chance(0.6))
            };
            cell.push(plan);
        }
        if bar == 1 && rng.chance(0.6) {
            let by = one(rng, &[12, 7]);
            cell.push(Plan::at(from + 13, 0, 0.9, 1.0).gliding(by, 0.1, STEP * 3));
        }
    }
    cell
}

/// Memphis: swung stomps, the second half of the bar a step darker.
fn memphis(rng: &mut Rng) -> Vec<Plan> {
    let dark = one(rng, &[0, 1, 3]);
    let mut cell = Vec::new();
    for bar in 0..2 {
        let from = bar * BAR_STEPS;
        cell.push(Plan::at(from, 0, 0.96, 0.9).kicked(true));
        cell.push(Plan::at(from + 3, 0, 0.82, 0.8).kicked(rng.chance(0.5)));
        // (Beat three is the snare's: the kick answers it late.)
        cell.push(Plan::at(from + 8, dark, 0.9, 0.9));
        cell.push(Plan::at(from + 11, dark, 0.8, 0.85).kicked(rng.chance(0.5)));
        if rng.chance(0.5) {
            let over = one(rng, &[-2, 5, 1]);
            cell.push(Plan::at(from + 14, over, 0.78, 0.9));
        }
    }
    cell
}

/// Rage: a wall. Six strikes a bar, each held into the next, the second
/// bar moved off the root.
fn rage(rng: &mut Rng) -> Vec<Plan> {
    const SHAPES: [[u32; 6]; 3] = [
        [0, 3, 6, 8, 11, 14],
        [0, 4, 6, 8, 12, 14],
        [0, 2, 6, 8, 10, 14],
    ];
    let shape = one(rng, &SHAPES);
    let moved = one(rng, &[3, -2, 5, 1]);
    let doubled = shape.map(|step| step % 4 == 0 || rng.chance(0.5));
    let mut cell = Vec::new();
    for bar in 0..2 {
        let over = if bar == 1 { moved } else { 0 };
        for (step, kick) in shape.iter().zip(doubled) {
            cell.push(Plan::at(bar * BAR_STEPS + step, over, 0.95, 1.0).kicked(kick));
        }
    }
    cell
}

/// Houston: one anchor a bar left to ring, and a slow fall back onto
/// the root.
fn houston(rng: &mut Rng) -> Vec<Plan> {
    let mut cell = vec![Plan::at(0, 0, 0.97, 1.0).kicked(true)];
    if rng.chance(0.5) {
        let over = one(rng, &[0, -2, 3]);
        cell.push(Plan::at(10, over, 0.8, 1.0));
    }
    let second = one(rng, &[0, -2, 5]);
    cell.push(Plan::at(BAR_STEPS, second, 0.92, 1.0).kicked(true));
    let high = one(rng, &[12, 7]);
    cell.push(Plan::at(BAR_STEPS + 8, high, 0.88, 1.0).gliding(-high, 0.2, STEP * 6));
    cell
}

/// How a region ends its pocket: the step of the last bar it takes over
/// from, and what it plays there.
fn turnaround(region: Region, rng: &mut Rng) -> (u32, Plan) {
    match region {
        // A tight octave pop, up from the root or down onto it.
        Region::Atlanta => {
            let (over, by) = one(rng, &[(0, 12), (12, -12)]);
            (12, Plan::at(12, over, 0.95, 1.0).gliding(by, 0.3, STEP / 2))
        }
        // An arc as long as the room the bar has left.
        Region::Drill => {
            let (over, by) = one(rng, &[(0, 12), (12, -12), (0, 7)]);
            (12, Plan::at(12, over, 0.95, 1.0).gliding(by, 0.08, STEP * 4))
        }
        Region::Memphis => (12, Plan::at(12, 7, 0.9, 1.0).gliding(-7, 0.25, STEP * 2)),
        Region::Rage => (12, Plan::at(12, 0, 0.97, 1.0).gliding(12, 0.2, STEP)),
        // The deepest and slowest: an octave down over most of two beats.
        Region::Houston => (8, Plan::at(8, 12, 0.9, 1.0).gliding(-12, 0.15, STEP * 7)),
    }
}

/// One strike of a pocket: ticks from the pocket's start, its semitones
/// over its bar's root, whether the kick doubles it, and its glide (the
/// ticks into it the glide waits, the ticks it takes, the semitones).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Blow {
    pub at: u32,
    pub len: u32,
    pub over: i32,
    pub loud: f32,
    pub kick: bool,
    pub slide: Option<(u32, u32, i32)>,
}

/// A beat's 808, before the beat: the strikes of its bars, one at a
/// time.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pocket {
    /// Two or four.
    pub bars: u32,
    /// Ticks an odd sixteenth is late by: the kit's hats are as late.
    pub swing: u32,
    pub blows: Vec<Blow>,
}

impl Pocket {
    /// The pocket `rng` writes for `region`.
    pub(super) fn write(region: Region, rng: &mut Rng) -> Pocket {
        let (least, most) = region.swing();
        let swing = (rng.range(least, most.max(least + 0.001)) * STEP as f32) as u32;
        let bars = match region {
            Region::Atlanta | Region::Houston => 4,
            Region::Drill | Region::Memphis | Region::Rage => one(rng, &[2u32, 4]).max(2),
        };
        let cell = match region {
            Region::Atlanta => atlanta(rng),
            Region::Drill => drill(rng),
            Region::Memphis => memphis(rng),
            Region::Rage => rage(rng),
            Region::Houston => houston(rng),
        };
        // The cell as often as the pocket has room for, its last bar
        // given over to the turnaround from where that begins.
        let last_bar = (bars - 1) * BAR_STEPS;
        let (from, turn) = turnaround(region, rng);
        let mut plans: Vec<Plan> = Vec::new();
        for n in 0..bars / 2 {
            for plan in &cell {
                let step = plan.step + n * CELL_STEPS;
                if step < last_bar + from {
                    plans.push(Plan { step, ..*plan });
                }
            }
        }
        plans.push(Plan {
            step: last_bar + turn.step,
            ..turn
        });
        plans.sort_by_key(|plan| plan.step);
        plans.dedup_by_key(|plan| plan.step);
        let end = bars * BAR;
        let tick = |step: u32| step * STEP + if step % 2 == 1 { swing } else { 0 };
        let mut blows = Vec::with_capacity(plans.len());
        for (i, plan) in plans.iter().enumerate() {
            let at = tick(plan.step);
            let next = plans.get(i + 1).map_or(end, |next| tick(next.step));
            let room = next.saturating_sub(at).max(SHORTEST);
            let len = ((room as f32 * plan.hold) as u32).clamp(SHORTEST, room);
            let slide = plan.curve.and_then(|curve| {
                let wait = ((len as f32 * curve.wait) as u32).min(len.saturating_sub(1));
                let span = curve.span.min(len - wait);
                (span > 0).then_some((wait, span, curve.by))
            });
            blows.push(Blow {
                at,
                len,
                over: plan.over,
                loud: plan.loud,
                kick: plan.kick,
                slide,
            });
        }
        Pocket {
            bars,
            swing,
            blows,
        }
    }

    /// Its strikes that begin in its bar `bar` (going round), each from
    /// the bar's own start.
    pub(super) fn bar(&self, bar: u32) -> impl Iterator<Item = Blow> + '_ {
        let from = (bar % self.bars.max(1)) * BAR;
        self.blows
            .iter()
            .filter(move |b| (from..from + BAR).contains(&b.at))
            .map(move |b| Blow {
                at: b.at - from,
                ..*b
            })
    }
}
