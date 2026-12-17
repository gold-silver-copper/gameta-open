//! The numbers relativity's forms keep as plain numbers (their run's own time, and the times,
//! places and speeds they log as they go, each in SI) given their units once, here.

use crate::algebra::Run;
use crate::units::*;

/// The run's time, in seconds.
pub fn elapsed(run: &Run) -> Q<Second> {
    Q::new(run.t())
}

/// A time the run logged, in seconds.
pub fn seconds(t: f64) -> Q<Second> {
    Q::new(t)
}

/// A place the run logged, in metres.
pub fn metres(x: f64) -> Q<Metre> {
    Q::new(x)
}

/// A speed the run logged as a share of light's.
pub fn share(b: f64) -> Q<Pure> {
    Q::new(b)
}

/// A speed the run logged, in metres a second.
pub fn speed(v: f64) -> Q<MetrePerSecond> {
    Q::new(v)
}

/// The rows that have a number: a row whose value or law is no number (a part taken away that
/// its law cannot do without, a division by its nothing) is not shown.
pub fn with_numbers(mut rows: Vec<crate::Observable>) -> Vec<crate::Observable> {
    rows.retain(|o| o.value().is_finite() && o.predicted().is_none_or(f64::is_finite));
    rows
}
