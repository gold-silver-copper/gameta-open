//! The kit for strategy games: what a game played on the Earth needs beside
//! its own rules.
//!
//! - [`run`] and [`Board`]: the window, the camera, the mouse on the map,
//!   fixed ticks, layers, and pictures of a scripted tour.
//! - [`Ui`], [`Theme`] and [`Paint`]: text and widgets over the map.
//! - [`earth`]: coast, rivers, countries and heights, embedded, the same to
//!   the last bit on every machine: a simulation may use them.
//! - [`Style`], [`Regions`] and [`Field`]: the ground, who holds what, and
//!   numbers that change with every tick.
//! - [`evidence`]: whether choices matter and no plan always wins.
//!
//! `examples/board.rs` is a small game of all of it.

mod base;
pub mod earth;
pub mod evidence;
mod fields;
mod host;
mod text;
mod ui;

pub use base::{Base, Shore, Style, shaders};
pub use fields::{Borders, Field, FieldLook, Reading, Region, RegionMap, Regions};
pub use host::{Board, Cx, Event, Hand, Host, Map, Now, Phase, Play, Setup, run};
pub use text::{Face, Paint};
pub use ui::{Align, Name, State, Theme, Ui, rgba};

/// What a layer must be given for the screen to show `rgb` (`0xRRGGBB`):
/// the renderer's tone curve undone, in linear light, with `alpha`. Times 2
/// or more it glows.
pub fn shown(rgb: u32, alpha: f32) -> [f32; 4] {
    let [r, g, b, _] = gpu::rgb(rgb).linear();
    // engine/stage's post.wgsl: y = x (2.51 x + 0.03) / (x (2.43 x + 0.59) + 0.14)
    // of 1.05 times the scene.
    let undo = |y: f32| {
        let y = y.min(0.9);
        let (a, b, c) = (2.51 - 2.43 * y, 0.03 - 0.59 * y, -0.14 * y);
        (-b + (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a) / 1.05
    };
    [undo(r), undo(g), undo(b), alpha]
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_colour_shown_is_the_colour_asked_for() {
        let aces = |x: f32| {
            let x = x * 1.05;
            x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14)
        };
        for rgb in [0x000000, 0x123456, 0x808080, 0xe9dcb9] {
            let want = gpu::rgb(rgb).linear();
            let got = super::shown(rgb, 1.0).map(aces);
            for (w, g) in want.iter().zip(got).take(3) {
                assert!((w - g).abs() < 1e-3, "{rgb:06x}: {w} {g}");
            }
        }
    }
}
