//! Work done off the game's drawing thread.
//!
//! - [`Pool`]: builds the keys a game asks for (terrain chunks, buildings
//!   near the walker), the nearest first. Asking again replaces what was
//!   still waiting, a key is never built twice at once, and a build that
//!   panics comes back as [`Done::Lost`] while the pool goes on.
//! - [`Later`]: one slow thing made on a thread of its own (a pass's
//!   pipelines), asked for each frame without waiting.
//! - [`par_map`]: a slice mapped on several threads, each item's panic its
//!   own.
//! - [`again`] and [`serve`]: a loop of its own, and one that does what it
//!   is sent.
//! - [`Budget`]: how many builds may run at once, for the whole process:
//!   every pool takes its turns from it, so two pools never use more cores
//!   than the machine has.
//!
//! Nothing here panics: a thread that cannot be started means fewer
//! workers (none: what was asked is done on the caller's thread), never a
//! panic. A browser starts none, so there a pool builds as it is asked for
//! what is done, and a [`Later`] is made the second time it is asked for.

mod budget;
mod later;
mod par;
mod pool;
mod ticks;

pub use budget::Budget;
pub use later::Later;
pub use par::{Panicked, par_map};
pub use pool::{Done, Pool};
#[cfg(target_family = "wasm")]
pub use ticks::on_page;
pub use ticks::{again, serve};

/// A lock that a panic elsewhere left poisoned is still the lock: what it
/// guards here is only ever changed in steps that cannot panic halfway.
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `name` as a thread may be called: the system takes no NUL in a thread's
/// name (and std panics on one), so each becomes a space.
fn thread_name(name: &str) -> String {
    name.replace('\0', " ")
}

/// (Trial.) A function of the page's, or of the worker's, by its name: a text to it, a
/// text from it; none where there is no such function.
#[cfg(target_family = "wasm")]
pub fn call(name: &str, text: &str) -> Option<String> {
    use wasm_bindgen::{JsCast, JsValue};
    let global = js_sys::global();
    let f = js_sys::Reflect::get(&global, &JsValue::from_str(name)).ok()?;
    let f = f.dyn_into::<js_sys::Function>().ok()?;
    f.call1(&global, &JsValue::from_str(text)).ok()?.as_string()
}

#[cfg(not(target_family = "wasm"))]
pub fn call(_: &str, _: &str) -> Option<String> {
    None
}
