//! Scratch: which songs of the older writer have a rack synth playing joined notes.
use compose::pattern::Genre;
use compose::pattern::score::{Part, Voiced};
use synth::instruments::node::{AcidSynth, FmSynth};

fn main() {
    for g in Genre::ALL {
        let (mut has, mut with, mut joined, mut notes, mut refused) = (0, Vec::new(), 0, 0, 0);
        for n in 1..=300u64 {
            let Ok(s) = compose::pattern::write(*g, n) else {
                refused += 1;
                continue;
            };
            let (mut k, mut all) = (0, 0);
            for (_, part) in s.parts() {
                let Part::Voiced { voice, .. } = part else {
                    continue;
                };
                macro_rules! look {
                    ($t:ty) => {
                        if let Some(v) = voice.any().downcast_ref::<Voiced<$t>>() {
                            all += v.notes.len();
                            k += (v.notes.windows(2))
                                .filter(|w| {
                                    let end = w[0].at.to_f64() + w[0].len.to_f64();
                                    let gap = w[1].at.to_f64() - end;
                                    w[1].v.hit.legato && (0.0..0.1).contains(&gap)
                                })
                                .count();
                        }
                    };
                }
                look!(AcidSynth);
                look!(FmSynth);
            }
            has += usize::from(all > 0);
            notes += all;
            joined += k;
            if k > 0 {
                with.push((n, k));
            }
        }
        let first: Vec<_> = with.iter().take(25).collect();
        println!(
            "{g:?}: rack synth in {has} of 300 (refused {refused}), notes {notes}, joined end to end {joined} in {} songs {first:?}",
            with.len()
        );
    }
}
