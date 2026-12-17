//! A screen of widgets as a window's game: the window layer gives it each
//! frame's input and size, shows what it draws, and closes when it says so.
#![allow(clippy::unwrap_used)]

mod kit;

use gpu::{Color, Paint, Rect, rgb};
use kit::{THEME, centre};
use std::path::Path;
use std::time::Duration;
use ui::{Kind, Screen, Ui, Window};
use window::{Config, Headless, Input, KeyCode, Pixels, Script};

const SIZE: [u32; 2] = [320, 200];
const PLAY: Rect = Rect {
    x: 20.0,
    y: 20.0,
    w: 120.0,
    h: 40.0,
};
const QUIT: Rect = Rect {
    x: 180.0,
    y: 20.0,
    w: 120.0,
    h: 40.0,
};

/// Two buttons: one counts its clicks, one closes the window (Escape too).
struct Demo {
    ui: Ui<bool>,
    plays: u32,
    frames: Vec<([u32; 2], f32)>,
    draws: Vec<([u32; 2], f32)>,
}

impl Demo {
    fn new() -> Demo {
        Demo {
            ui: Ui::new(THEME),
            plays: 0,
            frames: Vec::new(),
            draws: Vec::new(),
        }
    }
}

impl Screen for Demo {
    fn frame(&mut self, input: &mut Input, size: [u32; 2], scale: f32, dt: f32) -> bool {
        assert!(dt >= 0.0);
        self.frames.push((size, scale));
        let mut open = !input.key_pressed(KeyCode::Escape);
        for e in self.ui.input(input) {
            match (e.action, e.kind) {
                (true, Kind::Click) => self.plays += 1,
                (false, Kind::Click) => open = false,
                _ => {}
            }
        }
        open
    }

    fn draw(&mut self, size: [u32; 2], scale: f32) -> Paint {
        self.draws.push((size, scale));
        let [w, h] = size.map(|v| v as f32);
        let mut p = Paint::new(Rect::new(0.0, 0.0, w, h), 2.0 * scale);
        self.ui.begin();
        self.ui.button(&mut p, PLAY, "play", false, true);
        self.ui.button(&mut p, QUIT, "quit", false, false);
        p
    }

    fn background(&self) -> Color {
        rgb(0x101418)
    }

    fn status(&self) -> String {
        format!("plays {}", self.plays)
    }
}

/// A screen that says nothing about itself and never closes.
struct Quiet;

impl Screen for Quiet {
    fn frame(&mut self, _: &mut Input, _: [u32; 2], _: f32, _: f32) -> bool {
        true
    }

    fn draw(&mut self, _: [u32; 2], _: f32) -> Paint {
        Paint::new(Rect::default(), 1.0)
    }

    fn background(&self) -> Color {
        rgb(0)
    }
}

fn say<S: Screen>(run: &mut Script<Window<S>>, line: &str) -> String {
    run.command(line, &|| false).unwrap().unwrap_or_default()
}

/// Without a window or pictures a screen still gets its frames, with the
/// size and scale it would be drawn at, and is asked to draw once after
/// each (nothing is shown); its status is the window's, and it closes when
/// its frame says so.
#[test]
fn a_screen_runs_its_frames_without_a_window() {
    let config = Config::new("ui-test");
    let mut run = Script::new(
        &config,
        || Ok(Window::new("ui-test", Demo::new())),
        SIZE.try_into().unwrap(),
        false,
    )
    .unwrap();
    assert!(say(&mut run, "frames 3").starts_with("ok"));
    let demo = run.game().screen();
    assert_eq!(demo.frames, [(SIZE, 1.0); 3]);
    assert_eq!(demo.draws, [(SIZE, 1.0); 3]);
    assert_eq!(say(&mut run, "status"), "ok status plays 0");
    assert!(!run.exited());

    say(&mut run, "key tap Escape");
    say(&mut run, "frames 1");
    assert!(run.exited(), "a frame that answers false closes the window");

    let mut quiet = Script::new(
        &config,
        || Ok(Window::new("ui-test", Quiet)),
        SIZE.try_into().unwrap(),
        false,
    )
    .unwrap();
    say(&mut quiet, "frames 2");
    assert_eq!(say(&mut quiet, "status"), "ok status");
    assert!(!quiet.exited());
}

/// A scripted run on a display of another scale tells the screen that
/// scale with its size in pixels, from its first frame on, and asks it to
/// draw there once a frame: a HiDPI layout runs with no display and no GPU.
#[test]
fn a_scripted_screen_is_told_its_displays_scale() {
    let config = Config::new("ui-test");
    for text in ["3456x2234@2", "1920x1200@1.5", "320x200"] {
        let pixels: Pixels = text.parse().unwrap();
        let demo = || Ok(Window::new("ui-test", Demo::new()));
        let mut run = Script::new(&config, demo, pixels, false).unwrap();
        assert!(say(&mut run, "frames 2").starts_with("ok"));
        let told = (pixels.size(), pixels.scale() as f32);
        assert_eq!(run.game().screen().frames, [told; 2], "{text}");
        assert_eq!(run.game().screen().draws, [told; 2], "{text}");
    }
}

/// A screen whose layout holds on a plain display and fails on a HiDPI one
/// of the same pixels: its margin is clamped between 8 points and what is
/// left of the width beside 1800 points of content, which is less than 8
/// once 3456 pixels are 1728 points.
struct Narrow;

impl Screen for Narrow {
    fn frame(&mut self, _: &mut Input, _: [u32; 2], _: f32, _: f32) -> bool {
        true
    }

    fn draw(&mut self, size: [u32; 2], scale: f32) -> Paint {
        let [w, h] = size.map(|v| v as f32 / scale);
        let margin = 24.0_f32.clamp(8.0, w - 1800.0);
        Paint::new(Rect::new(margin, 0.0, w - 2.0 * margin, h), scale)
    }

    fn background(&self) -> Color {
        rgb(0)
    }
}

/// A layout that panics in `draw` at some size and scale is caught by a
/// scripted run there with no GPU: the frame that would have shown it
/// panics, and the same screen on pixels it fits runs on.
#[test]
fn a_layout_that_fails_at_a_scale_is_caught_with_no_gpu() {
    let config = Config::new("ui-test");
    let frame = |text: &str| {
        let pixels: Pixels = text.parse().unwrap();
        let narrow = || Ok(Window::new("ui-test", Narrow));
        let mut run = Script::new(&config, narrow, pixels, false).unwrap();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| say(&mut run, "frames 1")))
    };
    assert!(frame("3456x2234").unwrap().starts_with("ok"));
    assert!(frame("3456x2234@2").is_err(), "the layout was not run");
}

/// A window out of sight is not laid out either: with no GPU as with one,
/// a hidden window's screen gets its frames and is asked to draw none,
/// and is asked again when it is back in sight.
#[test]
fn a_hidden_screen_is_not_asked_to_draw() {
    let config = Config::new("ui-test");
    let pixels: Pixels = "3456x2234@2".parse().unwrap();
    let told = (pixels.size(), pixels.scale() as f32);
    let window = Window::new("ui-test", Demo::new());
    let mut h = Headless::at(&config, window, pixels, None).unwrap();
    let tick = Duration::from_millis(16);
    h.hide(true);
    h.frame(tick).unwrap();
    h.frame(tick).unwrap();
    assert_eq!(h.game().screen().frames, [told; 2]);
    assert!(h.game().screen().draws.is_empty());
    h.hide(false);
    h.frame(tick).unwrap();
    assert_eq!(h.game().screen().draws, [told]);
}

/// One picture with no window: at each size and display scale the PNG has
/// the pixels asked for, and the screen is asked to draw once at that size
/// and scale and is given no frame. A scripted window's saved frame of the
/// same screen on the same pixels has them too.
#[test]
fn a_shot_is_a_picture_of_the_size_asked_at_the_scale_asked() {
    if gpu::Gpu::headless(&gpu::Options::flat("ui-test")).is_err() {
        eprintln!("no GPU on this machine: not run");
        return;
    }
    let config = Config::new("ui-test");
    for text in ["320x200", "1728x2234@2", "640x400@1.5"] {
        let pixels: Pixels = text.parse().unwrap();
        let mut demo = Demo::new();
        let png = ui::shot("ui-test", &mut demo, pixels).unwrap();
        assert_eq!(window::png::size(&png), Some(pixels.size()), "{text}");
        assert_eq!(demo.draws, [(pixels.size(), pixels.scale() as f32)]);
        assert!(demo.frames.is_empty());

        let windowed = || Ok(Window::new("ui-test", Demo::new()));
        let mut run = Script::new(&config, windowed, pixels, true).unwrap();
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("ui-shot-{}-{text}.png", std::process::id()));
        let answer = say(&mut run, &format!("shot {}", path.display()));
        let saved = std::fs::read(&path);
        let _ = std::fs::remove_file(&path);
        assert!(answer.starts_with("ok shot"), "{answer}");
        assert_eq!(window::png::size(&saved.unwrap()), Some(pixels.size()));
    }
}

/// A window hands out its screen, to read and to change.
#[test]
fn a_window_gives_its_screen() {
    let mut w = Window::new("ui-test", Demo::new());
    assert_eq!(w.screen().plays, 0);
    w.screen_mut().plays = 4;
    assert_eq!(w.screen().plays, 4);
    assert_eq!(window::Game::status(&w), "plays 4");
}

/// Drawn offscreen, the whole loop works: the screen is asked to draw at
/// the window's size, a click on a button it drew reaches it the next
/// frame, a picture of it is saved on request, and its quit button closes
/// the window.
#[test]
fn a_drawn_screen_is_clicked_and_pictured() {
    let config = Config::new("ui-test");
    let run = Script::new(
        &config,
        || Ok(Window::new("ui-test", Demo::new())),
        SIZE.try_into().unwrap(),
        true,
    );
    let Ok(mut run) = run else {
        eprintln!("no GPU on this machine: not run");
        return;
    };
    assert!(say(&mut run, "frames 2").starts_with("ok"));
    let demo = run.game().screen();
    assert!(!demo.draws.is_empty() && demo.draws.iter().all(|d| *d == (SIZE, 1.0)));
    assert_eq!(demo.plays, 0);

    let (x, y) = centre(PLAY);
    say(&mut run, &format!("cursor {x} {y}"));
    say(&mut run, "mouse tap left");
    say(&mut run, "frames 2");
    assert_eq!(
        run.game().screen().plays,
        1,
        "one click, though it ran two frames"
    );
    assert_eq!(say(&mut run, "status"), "ok status plays 1");

    let shot = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("ui-screen-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&shot);
    let answer = say(&mut run, &format!("shot {}", shot.display()));
    let saved = std::fs::read(&shot);
    let _ = std::fs::remove_file(&shot);
    assert!(answer.starts_with("ok shot"), "{answer}");
    let saved = saved.unwrap();
    assert!(saved.starts_with(b"\x89PNG\r\n\x1a\n") && saved.len() > 100);

    let (x, y) = centre(QUIT);
    say(&mut run, &format!("cursor {x} {y}"));
    say(&mut run, "mouse tap left");
    say(&mut run, "frames 1");
    assert!(run.exited());
}

/// A screen that counts the times its window's close button was pressed,
/// and answers as it was made to.
struct Asking {
    closes: bool,
    asked: u32,
}

impl Screen for Asking {
    fn frame(&mut self, _: &mut Input, _: [u32; 2], _: f32, _: f32) -> bool {
        true
    }

    fn draw(&mut self, _: [u32; 2], _: f32) -> Paint {
        Paint::new(Rect::new(0.0, 0.0, 1.0, 1.0), 1.0)
    }

    fn background(&self) -> Color {
        rgb(0)
    }

    fn close(&mut self) -> bool {
        self.asked += 1;
        self.closes
    }
}

/// The window's close button is the screen's to answer: the window asks
/// its screen, once, before it closes, whatever the screen then says. (A
/// script's only way to press it is a quit signal, which ends the run
/// after asking; a window that is told no stays open.)
#[test]
fn the_windows_close_button_asks_the_screen() {
    let config = Config::new("ui-test");
    for closes in [true, false] {
        let asking = move || Ok(Window::new("ui-test", Asking { closes, asked: 0 }));
        let mut run = Script::new(&config, asking, SIZE.try_into().unwrap(), false).unwrap();
        assert!(say(&mut run, "frames 2").starts_with("ok"));
        assert_eq!(run.game().screen().asked, 0);
        run.quit();
        assert_eq!(run.game().screen().asked, 1);
    }
}
