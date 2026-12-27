//! What a player does with a note's string, beside drawing the bow.

/// The way a note is sounded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bowing {
    /// Under the bow, for as long as it lasts.
    #[default]
    Long,
    /// The bow back and forth for as long as it lasts, as fast as an arm goes.
    Tremolo,
    /// By a finger, no bow; it rings until its note ends, and is stopped.
    Plucked,
}

/// Strokes a second of a tremolo on a note of `hz`: as many as an arm draws,
/// but none shorter than six periods (a low string takes its time to speak: a
/// double bass's tremolo is slower).
pub fn shakes(hz: f32) -> f32 {
    13f32.min(hz / 6.0)
}

/// How long a finger takes to pull the string aside, and how long the string
/// takes to roll off its tip (seconds).
pub const PULLS: f64 = 0.012;
const ROLLS: f64 = 0.0004;

/// How hard a plucking finger pulls, `since` it met the string (seconds; a
/// share of its most), and none once the string is off it.
pub fn pulled(since: f64) -> Option<f32> {
    let eased = |s: f64| (s * s * (3.0 - 2.0 * s)) as f32;
    match since {
        s if s < PULLS => Some(eased(s.max(0.0) / PULLS)),
        s if s < PULLS + ROLLS => Some(1.0 - eased((s - PULLS) / ROLLS)),
        _ => None,
    }
}
