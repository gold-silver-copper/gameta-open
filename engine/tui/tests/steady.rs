//! A frame in the steady state allocates nothing in this crate: writing
//! changed cells, a flush with nothing to send, and reading the input's
//! events into the app's own list. (Sending bytes is wgpu's work, and laying out and comparing
//! ratatui's.) On a machine with no GPU the test says so and passes.
#![allow(clippy::unwrap_used)]

use assert_no_alloc::{AllocDisabler, assert_no_alloc, violation_count};
use gpu::{Gpu, Options, Rect};
use tui::Theme;
use tui::ratatui::backend::Backend as _;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::style::{Color, Style};
use window::Input;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

#[test]
fn a_steady_frame_allocates_nothing() {
    let Ok(gpu) = Gpu::headless(&Options::default()) else {
        eprintln!("skipped: no GPU to test on here");
        return;
    };
    let format = gpu::wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut terminal = tui::terminal(&gpu, format, Theme::default());
    tui::fit(&mut terminal, Rect::new(0.0, 0.0, 1920.0, 1080.0), 1);
    let size = terminal.size().unwrap();
    let area = tui::ratatui::layout::Rect::new(0, 0, size.width, size.height);
    let mut frames = [Buffer::empty(area), Buffer::empty(area)];
    let style = Style::new().fg(Color::Yellow).bg(Color::Indexed(60));
    for (buffer, text) in frames
        .iter_mut()
        .zip(["meters ▁▂▃▄ ┌─┐ ⣿ ", "faders ▅▆▇█ ╔═╗ ⡇ "])
    {
        for y in 0..size.height {
            buffer.set_string(0, y, text.repeat(usize::from(size.width) / 18), style);
        }
    }
    let width = usize::from(size.width);
    let cells = |b: &'static Buffer| {
        (b.content.iter().enumerate())
            .map(move |(at, c)| ((at % width) as u16, (at / width) as u16, c))
    };
    // The buffers outlive the test's borrows.
    let frames: &'static [Buffer; 2] = Box::leak(Box::new(frames));
    let [first, second] = frames;
    let mut input = Input::default();
    let tui = terminal.backend_mut();
    // Every glyph is seen once and the events' list has its room.
    tui.draw(cells(first)).unwrap();
    tui.draw(cells(second)).unwrap();
    tui.flush().unwrap();
    input.moved_to([400.0, 300.0], true);
    input.wheel = [0.0, 3.0];
    input.press(window::Button::Mouse(window::MouseButton::Left));
    // The app's own list of events, kept from frame to frame.
    let mut events = Vec::new();
    tui.events(&input, &mut events);
    input.seen();
    input.release(window::Button::Mouse(window::MouseButton::Left));
    tui.events(&input, &mut events);
    input.seen();

    let before = violation_count();
    assert_no_alloc(|| {
        // Every cell of the screen changes, twice.
        tui.draw(cells(first)).unwrap();
        tui.draw(cells(second)).unwrap();
        input.moved_to([500.0, 200.0], true);
        input.wheel = [0.0, -2.0];
        input.press(window::Button::Mouse(window::MouseButton::Left));
        tui.events(&input, &mut events);
        assert_eq!(events.len(), 4);
    });
    // What was written is sent (wgpu's bytes), and then a frame with
    // nothing new sends nothing and allocates nothing.
    tui.flush().unwrap();
    let sent = tui.uploaded();
    assert_no_alloc(|| tui.flush().unwrap());
    assert_eq!(tui.uploaded(), sent);
    assert_eq!(violation_count(), before);
    // The count is a real one: an allocation in there is counted.
    assert_no_alloc(|| drop(std::hint::black_box(vec![0u8; 64])));
    assert!(violation_count() > before);
}
