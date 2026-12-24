//! Per-player peak meters: a lock-free pass-through node placed on each
//! lowered part whose audio feeds its player's slot via atomics alone.

use compose::pattern::score::Score;
use std::sync::atomic::{AtomicU32, Ordering};
use synth::song::{Activity, Node, Pair, Run, Shape, SongBuilder};

/// Maximum player slots tracked concurrently.
pub const SLOTS: usize = 16;

static PEAKS: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];

/// Loudest sample heard on player `slot` since last read (0..1+).
pub fn take_peak(slot: usize) -> f32 {
    PEAKS
        .get(slot)
        .map_or(0.0, |p| f32::from_bits(p.swap(0, Ordering::Relaxed)))
}

/// Clear all player peak accumulators.
pub fn reset() {
    for p in &PEAKS {
        p.store(0, Ordering::Relaxed);
    }
}

/// Map each part index in `score` to its owning player's slot in `players`.
pub fn slots_for(score: &Score, players: &[String]) -> Vec<Option<u16>> {
    score
        .parts()
        .iter()
        .map(|(part_name, _)| {
            let best = players
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    *part_name == p.as_str()
                        || part_name
                            .strip_prefix(p.as_str())
                            .is_some_and(|rest| rest.starts_with(' '))
                })
                .max_by_key(|(_, p)| p.len())
                .map(|(i, _)| i);
            best.and_then(|i| u16::try_from(i).ok())
                .filter(|s| usize::from(*s) < SLOTS)
        })
        .collect()
}

/// Insert a pass-through peak meter on part `k` when it maps to a player slot.
pub fn tap(slots: &[Option<u16>], s: &mut SongBuilder, sound: Pair, k: usize) -> Pair {
    match slots.get(k).copied().flatten() {
        Some(slot) => {
            let node = s.add(Peak { slot });
            s.chain(sound, node)
        }
        None => sound,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Peak {
    slot: u16,
}

synth::song::kind!(Peak {
    hit: (),
    ports: {},
    shape: |_| stereo_through(),
    make: |k, _| Listening {
        slot: usize::from(k.slot),
    },
    playable: |_| false,
});

fn stereo_through() -> Shape {
    let mut shape = Shape::default();
    (shape.audio_in, shape.audio_out) = (2, 2);
    shape.class = synth::song::Class::Effect;
    shape
}

struct Listening {
    slot: usize,
}

impl Node for Listening {
    fn reset(&mut self) {}

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let (l, r) = (cx.input(0), cx.input(1));
        let mut peak = 0.0f32;
        for (c, input) in [l, r].into_iter().enumerate() {
            for (o, x) in cx.output(c).iter_mut().zip(input) {
                *o = *x;
                if x.is_finite() {
                    peak = peak.max(x.abs());
                }
            }
        }
        if let Some(m) = PEAKS.get(self.slot) {
            m.fetch_max(peak.to_bits(), Ordering::Relaxed);
        }
        Activity::Advance
    }
}
