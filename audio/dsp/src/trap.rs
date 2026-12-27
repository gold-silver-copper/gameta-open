//! Scratch: which code reckons with numbers next to nothing, by the processor's own flags.
#![allow(missing_docs, deprecated, unsafe_code)]
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

pub static ON: AtomicBool = AtomicBool::new(false);
pub static NOW: AtomicU64 = AtomicU64::new(0);
/// By label: how often, first and last frame.
pub static FOUND: Mutex<BTreeMap<String, (u64, u64, u64)>> = Mutex::new(BTreeMap::new());

/// What was done since the last look is `label`'s.
#[inline(never)]
pub fn look(label: &str) {
    if !ON.load(Relaxed) {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    {
        let was = unsafe { std::arch::x86_64::_mm_getcsr() };
        // (A next-to-nothing number read, 2, or made, 16.)
        if was & 18 != 0 {
            let what = match was & 18 { 2 => "read", 16 => "made", _ => "both" };
            let now = NOW.load(Relaxed);
            let mut all = FOUND.lock().unwrap_or_else(|e| e.into_inner());
            let at = all.entry(format!("{label} {what}")).or_insert((0, now, now));
            at.0 += 1;
            at.2 = now;
            unsafe { std::arch::x86_64::_mm_setcsr(was & !18) };
        }
    }
}
