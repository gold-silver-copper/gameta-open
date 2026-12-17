//! Psychology: minds sensing, deciding, learning and remembering, each built from the
//! chance and the neurons beneath.

pub mod absolute_threshold;
pub mod availability;
pub mod blocking;
pub mod circadian;
pub mod colour;
pub mod conformity;
pub mod decision;
pub mod fechner;
pub mod forgetting;
pub mod habituation;
pub mod hick;
pub mod learning;
pub mod operant;
pub mod paired_tone;
pub mod recency;
pub mod recognition;
pub mod renewal;
pub mod screening;
pub mod signal_detection;
pub mod sleep_pressure;
pub mod spacing;
pub mod stress_axis;
pub mod visual_search;
pub mod weber;

use crate::Lens;

pub static LENSES: &[Lens] = &[
    signal_detection::DETECTION,
    decision::DECISION,
    hick::HICK,
    screening::SCREENING,
    learning::LEARNING,
    habituation::HABITUATION,
    operant::OPERANT,
    colour::COLOUR,
    forgetting::FORGETTING,
    weber::WEBER,
    fechner::FECHNER,
    blocking::LENS,
    visual_search::LENS,
    conformity::LENS,
    circadian::LENS,
    paired_tone::LENS,
    renewal::LENS,
    stress_axis::LENS,
    recency::LENS,
    absolute_threshold::LENS,
    recognition::LENS,
    availability::LENS,
    sleep_pressure::LENS,
    spacing::LENS,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Each slider drawn in a picture grabs from the height it grabbed from before the rails
    /// were shared (V.0): a point just inside the old boundary sets the slider, one just outside
    /// does not.
    #[test]
    fn a_rail_grabs_from_the_height_its_lens_grabbed_from() {
        let lenses: [(&Lens, f32); 6] = [
            (&paired_tone::LENS, 0.85),
            (&visual_search::LENS, 0.85),
            (&renewal::LENS, 0.85),
            (&conformity::LENS, 0.86),
            (&circadian::LENS, 0.87),
            (&blocking::LENS, 0.76),
        ];
        for (lens, edge) in lenses {
            let m = (lens.make)(1);
            assert!(
                m.grab([0.8, edge + 0.005]).is_some(),
                "{} at {edge}+",
                lens.key
            );
            assert!(
                m.grab([0.8, edge - 0.005]).is_none(),
                "{} at {edge}-",
                lens.key
            );
        }
    }
}
