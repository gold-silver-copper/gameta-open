//! Forms and grooves the breakcore worlds draw from, as data.

use crate::pattern::score::Role::{self, Close, Gap, Hard, Lift, Open, Quiet};
use crate::pattern::tower::RoleMask;
use crate::pattern::tower::genre::{Pulse, SectionSpec};
use synth::instruments::Kind::{Bass, Chords, Colour, Drums, Lead, Pad};
use synth::instruments::node::Drum::{self, Crash, Ghost, Hat, Kick, OpenHat, Ride, Snare};

const FULL: RoleMask = RoleMask::ALL;
const AIR: RoleMask = RoleMask::NONE.with(Pad).with(Lead).with(Colour);
const LOW: RoleMask = AIR.with(Bass);
const KEYS: RoleMask = AIR.with(Chords).with(Drums);
const RIFF: RoleMask = RoleMask::NONE
    .with(Bass)
    .with(Drums)
    .with(Chords)
    .with(Lead);

const fn s(
    name: &'static str,
    role: Role,
    bars: u16,
    energy: f32,
    active: RoleMask,
) -> SectionSpec {
    SectionSpec {
        name,
        role,
        bars,
        energy,
        active,
    }
}

pub const FALSE_START: &[SectionSpec] = &[
    s("intro", Open, 4, 0.40, AIR),
    s("drop", Hard, 16, 0.94, FULL),
    s("hole", Gap, 1, 0.0, RoleMask::NONE),
    s("switch", Hard, 8, 0.90, RIFF),
    s("breakdown", Quiet, 16, 0.36, LOW),
    s("build", Lift, 8, 0.84, FULL),
    s("finale", Hard, 24, 1.0, FULL),
    s("unwind", Close, 4, 0.44, AIR),
];
pub const LONG_BUILD: &[SectionSpec] = &[
    s("mislead", Open, 12, 0.40, KEYS),
    s("rise", Lift, 12, 0.82, FULL),
    s("drop", Hard, 32, 0.95, FULL),
    s("breakdown", Quiet, 8, 0.38, AIR),
    s("finale", Hard, 16, 1.0, FULL),
    s("unwind", Close, 8, 0.46, AIR),
];
pub const THREE_PEAKS: &[SectionSpec] = &[
    s("intro", Open, 6, 0.40, KEYS),
    s("rise", Lift, 4, 0.78, FULL),
    s("drop", Hard, 16, 0.90, FULL),
    s("breath", Quiet, 8, 0.36, LOW),
    s("rise", Lift, 4, 0.82, FULL),
    s("drop", Hard, 16, 0.95, RIFF),
    s("breakdown", Quiet, 6, 0.34, AIR),
    s("build", Lift, 4, 0.86, FULL),
    s("finale", Hard, 20, 1.0, FULL),
    s("unwind", Close, 6, 0.42, AIR),
];
pub const SWITCHES: &[SectionSpec] = &[
    s("intro", Open, 4, 0.42, AIR),
    s("drop", Hard, 12, 0.94, FULL),
    s("switch", Hard, 12, 0.90, RIFF),
    s("turn", Hard, 12, 0.92, LOW.with(Drums)),
    s("breakdown", Quiet, 10, 0.36, AIR),
    s("build", Lift, 6, 0.86, FULL),
    s("hole", Gap, 1, 0.0, RoleMask::NONE),
    s("finale", Hard, 24, 1.0, FULL),
    s("unwind", Close, 6, 0.44, AIR),
];
pub const SHORT_FUSE: &[SectionSpec] = &[
    s("cold", Open, 2, 0.50, KEYS),
    s("drop", Hard, 20, 0.96, FULL),
    s("breakdown", Quiet, 12, 0.34, LOW),
    s("build", Lift, 8, 0.88, FULL),
    s("finale", Hard, 28, 1.0, FULL),
    s("unwind", Close, 4, 0.40, AIR),
];

const fn p(drum: Drum, call: u32, answer: u32, velocity: f32) -> Pulse {
    Pulse {
        drum,
        masks: [call, answer],
        velocity,
    }
}

/// Four on the floor, hats on the offbeats.
pub const GABBER: &[Pulse] = &[
    p(Kick, 0x1111, 0x1111, 1.0),
    p(OpenHat, 0x4444, 0x4444, 0.7),
    p(Hat, 0x2222, 0xaaaa, 0.55),
    p(Crash, 0x0001, 0, 0.6),
];
/// The half-time: kick on one, the snare left to the feel.
pub const HALF: &[Pulse] = &[
    p(Kick, 0x0201, 0x0281, 1.0),
    p(Ghost, 0x2020, 0x2120, 0.45),
    p(Hat, 0x5555, 0x5555, 0.6),
    p(Ride, 0x0101, 0x0101, 0.5),
];
/// The two-step.
pub const TWO_STEP: &[Pulse] = &[
    p(Kick, 0x0401, 0x0421, 1.0),
    p(Ghost, 0x0a20, 0x2208, 0.45),
    p(Hat, 0x5555, 0x5557, 0.62),
];
/// The ragga tumble: kick on one, the and of two, four.
pub const TUMBLE: &[Pulse] = &[
    p(Kick, 0x1089, 0x1049, 1.0),
    p(Ghost, 0x4402, 0x0442, 0.5),
    p(Hat, 0x5555, 0x7575, 0.6),
    p(Snare, 0x0000, 0x8000, 0.8),
];
