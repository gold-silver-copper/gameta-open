//! The browser's side of the loop: the page's canvas as the window, the
//! page's address as the command line, and the page told how the run is
//! going. The page holds a `<canvas id="game">` that it sizes itself, and
//! reads `data-game` on its body: `playing`, `ended`, or `failed` with the
//! reason in `data-why`.

use std::sync::atomic::{AtomicBool, Ordering};
use winit::platform::web::WindowAttributesExtWebSys;
use winit::window::WindowAttributes;

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

/// `attrs` for the page's canvas (a new one, put at the page's end, if it
/// has none).
pub(crate) fn on_canvas(attrs: WindowAttributes) -> WindowAttributes {
    use wasm_bindgen::JsCast;
    let canvas = document()
        .and_then(|d| d.get_element_by_id("game"))
        .and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok());
    let append = canvas.is_none();
    attrs.with_canvas(canvas).with_append(append)
}

/// The page's address after `?`, split at each `&` and unescaped: a game's
/// arguments (`?--seed&7`).
pub(crate) fn args() -> Vec<String> {
    let here = || {
        // (A worker has an address too, and no window.)
        let at = js_sys::Reflect::get(&js_sys::global(), &"location".into()).ok()?;
        js_sys::Reflect::get(&at, &"search".into()).ok()?.as_string()
    };
    let search = here().unwrap_or_default();
    search
        .trim_start_matches('?')
        .split('&')
        .filter(|a| !a.is_empty())
        .map(|a| js_sys::decode_uri_component(a).map_or_else(|_| a.to_owned(), String::from))
        .collect()
}

/// How far east of Greenwich the visitor's clock is now, in seconds.
pub fn east() -> i32 {
    -60 * js_sys::Date::new_0().get_timezone_offset() as i32
}

/// Tells the page how the run is going (see the module).
fn tell(state: &str, why: &str) {
    if let Some(body) = document().and_then(|d| d.body()) {
        let _ = body.set_attribute("data-why", why);
        let _ = body.set_attribute("data-game", state);
    }
}

pub(crate) fn playing() {
    tell("playing", "");
}

pub(crate) fn ended() {
    tell("ended", "");
}

/// The run cannot go on: the page and the console are told `why`. The page
/// keeps the first reason: a panic here does not unwind, so what was borrowed
/// stays borrowed, and the callbacks after it panic over that.
pub fn failed(why: &str) {
    web_sys::console::error_1(&why.into());
    let already = document()
        .and_then(|d| d.body())
        .is_some_and(|b| b.get_attribute("data-game").as_deref() == Some("failed"));
    if !already {
        tell("failed", why);
    }
}

/// A line for the console (a browser has no stderr).
pub fn log(line: &str) {
    web_sys::console::log_1(&line.into());
}

/// A panic is told to the page like any failure. Once is enough; again
/// changes nothing.
pub(crate) fn watch_panics() {
    static WATCHED: AtomicBool = AtomicBool::new(false);
    if !WATCHED.swap(true, Ordering::Relaxed) {
        std::panic::set_hook(Box::new(|info| failed(&info.to_string())));
    }
}

/// Whether the page holds the pointer locked.
pub(crate) fn pointer_locked() -> bool {
    document().is_some_and(|d| d.pointer_lock_element().is_some())
}
