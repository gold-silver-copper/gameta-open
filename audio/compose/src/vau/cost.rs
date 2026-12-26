//! Scratch: where the time goes.
#![allow(missing_docs)]
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub const NAMES: [&str; 7] = ["told", "score", "read books", "read page", "read versions", "reach", "sounds"];
pub static NS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
pub static N: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
pub fn timed<T>(k: usize, f: impl FnOnce() -> T) -> T {
    let t = web_time::Instant::now();
    let r = f();
    if let (Some(a), Some(b)) = (NS.get(k), N.get(k)) {
        a.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
        b.fetch_add(1, Relaxed);
    }
    r
}
/// Milliseconds and calls of each since the last time asked.
pub fn take() -> Vec<(f64, u64)> {
    NS.iter().zip(&N).map(|(a, b)| (a.swap(0, Relaxed) as f64 / 1e6, b.swap(0, Relaxed))).collect()
}
