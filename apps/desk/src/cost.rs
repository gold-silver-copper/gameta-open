//! What a frame costs: a 1920 x 1080 picture of the smallest cells (320 x
//! 98 of them) where nothing changes, where two cells far apart change (a
//! counter in the top row, a playhead in the bottom one), where one cell
//! in twenty changes, and where every cell changes. Each line is the
//! middle of 300 frames, in microseconds:
//!
//! - `fill`: the app writing its text into ratatui's buffer (not ours);
//! - `diff+cells`: ratatui finding the changed cells and this crate
//!   writing them and sending them (`Terminal::draw` less the fill);
//! - `cells` and `send`: this crate's share alone, for the cells of that
//!   frame handed over directly: writing them (`Backend::draw`) and
//!   sending them to the GPU (`Backend::flush`);
//! - `pass`: recording the grid's one draw call and handing it to the GPU;
//! - `gpu`: from there until the GPU has drawn the picture (every pixel
//!   of the grid is shaded each frame, changed or not);
//! - `sent`: the bytes that went to the GPU that frame.
//!
//! `cargo run --release -p desk -- --cost`
use gpu::{Gpu, Options, Picture, Rect};
use std::time::Instant;
use tui::Theme;
use tui::ratatui::backend::Backend as _;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::style::Style;

const FRAMES: usize = 300;
const TEXT: &[u8] = b"the quick brown fox jumps over the lazy dog 0123456789 ";

/// The middle of `times`, in microseconds.
fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(f64::NAN) * 1e6
}

/// Whether cell `at` of `of` changes from frame to frame.
type Moves = fn(at: usize, of: usize) -> bool;

/// Frame `n`'s text: the cells that move take the frame's letter.
fn fill(buffer: &mut Buffer, n: usize, moves: Moves) {
    let area = buffer.area;
    let mut letter = [0u8; 4];
    let of = usize::from(area.width) * usize::from(area.height);
    for y in 0..area.height {
        for x in 0..area.width {
            let at = usize::from(y) * usize::from(area.width) + usize::from(x);
            let c = TEXT.get((at + if moves(at, of) { n } else { 0 }) % TEXT.len());
            let c = char::from(c.copied().unwrap_or(b' '));
            if let Some(cell) = buffer.cell_mut((x, y)) {
                cell.set_symbol(c.encode_utf8(&mut letter));
            }
        }
    }
}

pub fn run() -> Result<(), String> {
    let gpu = Gpu::headless(&Options::default())?;
    let size = [1920, 1080];
    let picture = Picture::new(&gpu, size);
    let mut terminal = tui::terminal(&gpu, picture.format(), Theme::default());
    let screen = Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32);
    tui::fit(&mut terminal, screen, 1);
    let cells = terminal.size().map_err(|e| e.to_string())?;
    println!(
        "{} ({:?}), {} x {} cells in {} x {} pixels",
        gpu.adapter.name, gpu.adapter.backend, cells.width, cells.height, size[0], size[1]
    );
    let cases: [(&str, Moves); 4] = [
        ("unchanged", |_, _| false),
        ("2 far apart", |at, of| at == 0 || at + 1 == of),
        ("5% change", |at, _| at % 20 == 0),
        ("all change", |_, _| true),
    ];
    for (name, moves) in cases {
        let (mut fills, mut draws, mut passes) = (Vec::new(), Vec::new(), Vec::new());
        let mut waits = Vec::new();
        let mut sent = 0;
        for n in 0..FRAMES + 2 {
            let before = terminal.backend().uploaded();
            let t0 = Instant::now();
            let mut filled = 0.0;
            terminal
                .draw(|f| {
                    fill(f.buffer_mut(), n, moves);
                    filled = t0.elapsed().as_secs_f64();
                })
                .map_err(|e| e.to_string())?;
            let drawn = t0.elapsed().as_secs_f64();
            let t1 = Instant::now();
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            terminal
                .backend_mut()
                .render(&mut encoder, (&picture.view, size), true);
            gpu.queue.submit([encoder.finish()]);
            let pass = t1.elapsed().as_secs_f64();
            // The GPU finishes the frame before the next is timed.
            let t2 = Instant::now();
            gpu.device
                .poll(gpu::wgpu::PollType::wait_indefinitely())
                .map_err(|e| e.to_string())?;
            // The first two frames set the case up.
            if n >= 2 {
                fills.push(filled);
                draws.push(drawn - filled);
                passes.push(pass);
                waits.push(t2.elapsed().as_secs_f64());
                sent = terminal.backend().uploaded() - before;
            }
        }
        // This crate's share alone: the same cells, handed over directly.
        let mut buffer = Buffer::empty(tui::ratatui::layout::Rect::new(
            0,
            0,
            cells.width,
            cells.height,
        ));
        buffer.set_style(buffer.area, Style::new());
        let (mut ours, mut sends) = (Vec::new(), Vec::new());
        for n in 0..FRAMES {
            fill(&mut buffer, n, |_, _| true);
            let width = usize::from(cells.width);
            let of = buffer.content.len();
            // The changed cells, found before the clock starts (finding them is ratatui's work).
            let changed: Vec<_> = (buffer.content.iter().enumerate())
                .filter(|(at, _)| moves(*at, of))
                .map(|(at, cell)| ((at % width) as u16, (at / width) as u16, cell))
                .collect();
            let t = Instant::now();
            let tui = terminal.backend_mut();
            tui.draw(changed.into_iter()).map_err(|e| e.to_string())?;
            ours.push(t.elapsed().as_secs_f64());
            let t = Instant::now();
            tui.flush().map_err(|e| e.to_string())?;
            sends.push(t.elapsed().as_secs_f64());
        }
        println!(
            "{name:11}  fill {:6.1}  diff+cells {:7.1}  cells {:6.1}  send {:5.1}  pass {:5.1}  gpu {:6.1}  sent {sent} bytes",
            middle(&mut fills),
            middle(&mut draws),
            middle(&mut ours),
            middle(&mut sends),
            middle(&mut passes),
            middle(&mut waits),
        );
    }
    gpu.check().map_err(String::from)
}
