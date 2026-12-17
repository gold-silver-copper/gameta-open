//! What the backend promises with a real device: only changed cells are
//! sent, the grid follows the area it is given, blocks fill their cells,
//! a cell with no background is see-through, and the pointer's events
//! name the cell under it. Single pixels are asked about, never whole
//! pictures. On a machine with no GPU each test says so and passes.
#![allow(clippy::indexing_slicing, clippy::unwrap_used, clippy::panic)]

use gpu::{Gpu, Options, Paint, Painter, Picture, Rect, rgb};
use tui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tui::ratatui::layout::{Position, Size};
use tui::ratatui::style::{Color, Style, Stylize as _};
use tui::ratatui::widgets::{Block, Paragraph};
use tui::{CELL, Terminal, Theme};
use window::winit::keyboard::{Key, NamedKey, PhysicalKey};
use window::{Button, Input};

/// A terminal over a picture `size` pixels, the grid fitted to all of it
/// at `dot`; None (said on stderr) where the machine has no GPU.
fn terminal(size: [u32; 2], dot: u32) -> Option<(Gpu, Picture, Terminal)> {
    let gpu = match Gpu::headless(&Options::default()) {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("skipped: no GPU to test on here ({e})");
            return None;
        }
    };
    let picture = Picture::new(&gpu, size);
    let mut terminal = tui::terminal(&gpu, picture.format(), Theme::default());
    let [w, h] = size.map(|v| v as f32);
    tui::fit(&mut terminal, Rect::new(0.0, 0.0, w, h), dot);
    Some((gpu, picture, terminal))
}

/// Draws the grid into `picture` (cleared, or over what it holds) and
/// reads the picture back.
fn shot(gpu: &Gpu, picture: &Picture, terminal: &mut Terminal, clear: bool) -> Vec<u8> {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    terminal
        .backend_mut()
        .render(&mut encoder, (&picture.view, picture.size()), clear);
    gpu.queue.submit([encoder.finish()]);
    let bytes = picture.pixels(gpu).unwrap();
    gpu.check().unwrap();
    bytes
}

/// The pixel at (`x`, `y`) of a picture `size` pixels read back as
/// `bytes`: its colour as `0xRRGGBB`, and its opacity.
fn pixel(bytes: &[u8], size: [u32; 2], x: u32, y: u32) -> (u32, u8) {
    let px = bytes.as_chunks::<4>().0[(y * size[0] + x) as usize];
    (u32::from_be_bytes([0, px[0], px[1], px[2]]), px[3])
}

/// Whether a pixel is opaque `color`, give or take the one a trip through
/// linear light costs each channel.
fn is((rgb, alpha): (u32, u8), color: u32) -> bool {
    let near = |shift: u32| ((rgb >> shift) as u8).abs_diff((color >> shift) as u8) <= 1;
    alpha == 255 && near(16) && near(8) && near(0)
}

/// The grid is as many whole cells as fit the area, and ratatui is told:
/// its frames are that size, before and after the window changes.
#[test]
fn the_grid_follows_its_area_and_ratatui_sees_the_size() {
    let Some((_gpu, _picture, mut terminal)) = terminal([1280, 720], 2) else {
        return;
    };
    let [cw, ch] = CELL.map(|c| c * 2);
    let cells = |w: u32, h: u32| Size::new((w / cw) as u16, (h / ch) as u16);
    assert_eq!(terminal.size().unwrap(), cells(1280, 720));
    let mut seen = Size::default();
    terminal.draw(|f| seen = f.area().as_size()).unwrap();
    assert_eq!(seen, Size::new(106, 32));
    for (w, h, dot) in [(1920, 1080, 3), (1920, 1080, 1), (641, 97, 4), (5, 5, 1)] {
        let (cw, ch) = (CELL[0] * dot, CELL[1] * dot);
        tui::fit(&mut terminal, Rect::new(0.0, 0.0, w as f32, h as f32), dot);
        terminal.draw(|f| seen = f.area().as_size()).unwrap();
        assert_eq!(
            seen,
            Size::new((w / cw) as u16, (h / ch) as u16),
            "{w}x{h} at {dot}"
        );
        // A whole number of cells, centred in the area, and inside it.
        let tui = terminal.backend();
        let all = tui.pixels(tui::ratatui::layout::Rect::new(
            0,
            0,
            seen.width,
            seen.height,
        ));
        assert_eq!(all.w, (u32::from(seen.width) * cw) as f32);
        assert!(all.x >= 0.0 && all.right() <= w as f32 && all.x <= (w as f32 - all.w) / 2.0);
        assert!(all.y >= 0.0 && all.bottom() <= h as f32);
    }
}

/// A frame that changes one cell sends that cell's 16 bytes and no more;
/// a frame that changes nothing sends nothing; cells changed rows apart
/// are sent each by itself, not with the screen between them; cells
/// changed in rows next to each other go as one box.
#[test]
fn only_changed_cells_are_sent() {
    let Some((gpu, picture, mut terminal)) = terminal([640, 360], 1) else {
        return;
    };
    let text = |terminal: &mut Terminal, a: &'static str, b: &'static str| {
        let before = terminal.backend().uploaded();
        terminal
            .draw(|f| {
                let buffer = f.buffer_mut();
                buffer.set_string(0, 0, "meter", Style::new());
                buffer.set_string(10, 4, a, Style::new());
                buffer.set_string(20, 6, b, Style::new());
            })
            .unwrap();
        terminal.backend().uploaded() - before
    };
    assert!(
        text(&mut terminal, "a", "b") > 16,
        "the first frame sends its cells and glyphs"
    );
    shot(&gpu, &picture, &mut terminal, true);
    assert_eq!(text(&mut terminal, "a", "b"), 0, "nothing changed");
    assert_eq!(text(&mut terminal, "c", "b"), 16, "one cell changed");
    // Two cells, 10 columns and 2 rows apart: the two cells.
    assert_eq!(text(&mut terminal, "a", "c"), 2 * 16);
    // A counter in the top row and a playhead in the bottom one.
    let size = terminal.size().unwrap();
    let far = |terminal: &mut Terminal, mark: &'static str| {
        let before = terminal.backend().uploaded();
        terminal
            .draw(|f| {
                let buffer = f.buffer_mut();
                buffer.set_string(0, 0, "meter", Style::new());
                buffer.set_string(10, 4, "a", Style::new());
                buffer.set_string(20, 6, "c", Style::new());
                buffer.set_string(size.width - 1, 0, mark, Style::new());
                buffer.set_string(3, size.height - 1, mark, Style::new());
                buffer.set_string(9, size.height - 2, mark, Style::new());
            })
            .unwrap();
        terminal.backend().uploaded() - before
    };
    far(&mut terminal, "1");
    // The top cell by itself, and the box round the two in the last two
    // rows (columns 3..=9 of the 106): one row, less what is outside it.
    let cols = u64::from(size.width);
    assert_eq!(far(&mut terminal, "2"), (1 + cols + 7) * 16);
    far(&mut terminal, " ");
    // A glyph seen for the first time is sent once, a cell of the atlas.
    let glyph = u64::from(CELL[0] * CELL[1]);
    let sent = text(&mut terminal, "█", "c");
    assert!(sent >= 16 + glyph && sent < 16 + 33 * 32 * glyph, "{sent}");
    assert_eq!(text(&mut terminal, "a", "c"), 16);
    assert_eq!(text(&mut terminal, "█", "c"), 16, "the glyph is kept");
}

/// A full block is its text colour on every pixel of its cell and on none
/// of the next; half blocks of two colours meet with no line between, at
/// every dot.
#[test]
fn a_block_fills_its_cell_edge_to_edge() {
    for dot in [1, 2, 3, 5] {
        let Some((gpu, picture, mut terminal)) = terminal([120, 110], dot) else {
            return;
        };
        let (red, blue) = (Color::Rgb(255, 0, 0), Color::Rgb(0, 0, 255));
        terminal
            .draw(|f| {
                let buffer = f.buffer_mut();
                buffer.set_string(1, 0, "█", Style::new().fg(red));
                buffer.set_string(1, 1, "▄", Style::new().fg(blue).bg(red));
            })
            .unwrap();
        let px = shot(&gpu, &picture, &mut terminal, true);
        let area = terminal
            .backend()
            .pixels(tui::ratatui::layout::Rect::new(1, 0, 1, 2));
        let (x0, y0) = (area.x as u32, area.y as u32);
        let (cw, ch) = (CELL[0] * dot, CELL[1] * dot);
        for y in 0..2 * ch {
            // The upper cell and the lower's top half are red, the rest blue.
            let want = if y < ch + ch / 2 { 0xff0000 } else { 0x0000ff };
            for x in 0..cw {
                let got = pixel(&px, picture.size(), x0 + x, y0 + y);
                assert!(is(got, want), "dot {dot} pixel {x},{y}: {got:?}");
            }
            for x in [x0 - 1, x0 + cw] {
                assert!(
                    is(pixel(&px, picture.size(), x, y0 + y), 0x0B0D12),
                    "dot {dot}"
                );
            }
        }
    }
}

/// A cell with no background shows what was drawn under the text; a cell
/// with one covers it; a named colour the theme makes half see-through
/// tints it. Text is drawn in either case.
#[test]
fn a_cell_with_no_background_is_see_through() {
    let Some(gpu) = Gpu::headless(&Options::default()).ok() else {
        eprintln!("skipped: no GPU to test on here");
        return;
    };
    let picture = Picture::new(&gpu, [120, 44]);
    let mut theme = Theme::default();
    theme.colors[4] = rgb(0x0000ff).with_alpha(0.5);
    let mut terminal = tui::terminal(&gpu, picture.format(), theme);
    tui::fit(&mut terminal, Rect::new(0.0, 0.0, 120.0, 44.0), 2);
    terminal
        .draw(|f| {
            let buffer = f.buffer_mut();
            buffer.set_string(0, 0, "█ ", Style::new().fg(Color::Rgb(255, 255, 255)));
            buffer.set_string(4, 0, " ", Style::new().bg(Color::Rgb(0, 255, 0)));
            buffer.set_string(6, 0, " ", Style::new().bg(Color::Blue));
        })
        .unwrap();
    // Raw drawing under the text: the whole picture red.
    let mut paint = Paint::new(Rect::new(0.0, 0.0, 120.0, 44.0), 1.0);
    paint.rect(Rect::new(0.0, 0.0, 120.0, 44.0), rgb(0xff0000));
    let mut painter = Painter::new(&gpu.device, picture.format());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let target = (&picture.view, picture.size());
    painter.draw(&gpu, &mut encoder, target, None, &[&paint]);
    terminal.backend_mut().render(&mut encoder, target, false);
    gpu.queue.submit([encoder.finish()]);
    let px = picture.pixels(&gpu).unwrap();
    let at = |col: u32| pixel(&px, picture.size(), col * 12 + 6, 11);
    assert!(is(at(0), 0xffffff), "the block's ink: {:?}", at(0));
    assert!(
        is(at(1), 0xff0000),
        "no background: what is under shows: {:?}",
        at(1)
    );
    assert!(is(at(4), 0x00ff00), "a background covers: {:?}", at(4));
    let [_, r, g, b] = at(6).0.to_be_bytes();
    assert!(
        r > 100 && r < 230 && g == 0 && b > 100 && b < 230,
        "a tint: {:?}",
        at(6)
    );
}

/// The cursor ratatui places is a block in the text's colour on its cell,
/// and gone when the frame places none.
#[test]
fn the_cursor_is_drawn_where_the_frame_puts_it() {
    let Some((gpu, picture, mut terminal)) = terminal([120, 44], 2) else {
        return;
    };
    terminal
        .draw(|f| f.set_cursor_position(Position::new(3, 1)))
        .unwrap();
    let px = shot(&gpu, &picture, &mut terminal, true);
    assert!(is(
        pixel(&px, picture.size(), 3 * 12 + 6, 22 + 11),
        0xC8CEDA
    ));
    assert!(is(
        pixel(&px, picture.size(), 2 * 12 + 6, 22 + 11),
        0x0B0D12
    ));
    terminal.draw(|_| {}).unwrap();
    let px = shot(&gpu, &picture, &mut terminal, true);
    assert!(is(
        pixel(&px, picture.size(), 3 * 12 + 6, 22 + 11),
        0x0B0D12
    ));
}

/// A press inside an area ratatui laid out is a `Down` whose cell the
/// area contains; the drag that follows goes on outside the grid along
/// its edge, and ends with an `Up`. A press outside the grid is no event.
#[test]
fn a_click_lands_in_the_area_it_was_made_on() {
    let Some((_gpu, _picture, mut terminal)) = terminal([640, 360], 2) else {
        return;
    };
    let mut button = tui::ratatui::layout::Rect::default();
    terminal
        .draw(|f| {
            button = tui::ratatui::layout::Rect::new(10, 5, 8, 3);
            f.render_widget(
                Paragraph::new("play").block(Block::bordered()).blue(),
                button,
            );
        })
        .unwrap();
    let tui = terminal.backend_mut();
    let px = tui.pixels(button);
    let left = Button::Mouse(window::MouseButton::Left);
    let mouse = |kind, column, row| {
        Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        })
    };
    let mut input = Input::default();
    let size = terminal.size().unwrap();
    assert_eq!(
        tui_events(&mut terminal, &input),
        [Event::Resize(size.width, size.height)]
    );

    // Every corner pixel of the button is in it; one pixel outside is not.
    for (x, y, inside) in [
        (px.x, px.y, true),
        (px.right() - 1.0, px.bottom() - 1.0, true),
        (px.x - 1.0, px.y, false),
        (px.x, px.bottom(), false),
    ] {
        input.moved_to([x, y], true);
        input.press(left);
        let events = tui_events(&mut terminal, &input);
        let down = events.iter().find_map(|e| match e {
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                Some(Position::new(m.column, m.row))
            }
            _ => None,
        });
        assert_eq!(down.map(|at| button.contains(at)), Some(inside), "{x},{y}");
        input.release(left);
        input.seen();
        tui_events(&mut terminal, &input);
    }

    // A drag from the button out past the window's corner.
    input.moved_to([px.x + 1.0, px.y + 1.0], true);
    input.press(left);
    tui_events(&mut terminal, &input);
    input.seen();
    input.moved_to([5000.0, -40.0], true);
    let drag = MouseEventKind::Drag(MouseButton::Left);
    assert_eq!(
        tui_events(&mut terminal, &input),
        [mouse(drag, size.width - 1, 0)]
    );
    assert_eq!(
        terminal.backend().hovered(),
        None,
        "past the grid is no cell"
    );
    let pointer = terminal.backend().pointer().unwrap();
    assert!(
        pointer[0] > f32::from(size.width) && pointer[1] < 0.0,
        "{pointer:?}"
    );
    input.seen();
    input.release(left);
    let up = MouseEventKind::Up(MouseButton::Left);
    assert_eq!(
        tui_events(&mut terminal, &input),
        [mouse(up, size.width - 1, 0)]
    );
    // Out there, a press is nobody's.
    input.seen();
    input.press(left);
    assert_eq!(tui_events(&mut terminal, &input), []);
}

fn tui_events(terminal: &mut Terminal, input: &Input) -> Vec<Event> {
    let mut events = Vec::new();
    terminal.backend_mut().events(input, &mut events);
    events
}

/// The pointer in cells keeps the part of a cell; the wheel is an event a
/// whole line, a touchpad's small moves adding up to one; keys come as a
/// terminal names them, with the modifiers held.
#[test]
fn the_pointer_the_wheel_and_the_keys_come_as_a_terminal_reports_them() {
    let Some((_gpu, _picture, mut terminal)) = terminal([640, 360], 2) else {
        return;
    };
    let mut input = Input::default();
    tui_events(&mut terminal, &input);
    let cell = terminal
        .backend()
        .pixels(tui::ratatui::layout::Rect::new(7, 3, 1, 1));
    input.moved_to([cell.x + cell.w / 4.0, cell.y + cell.h / 2.0], true);
    let moved = tui_events(&mut terminal, &input);
    assert!(
        matches!(moved[..], [Event::Mouse(m)] if m.kind == MouseEventKind::Moved && (m.column, m.row) == (7, 3)),
        "{moved:?}"
    );
    assert_eq!(terminal.backend().pointer(), Some([7.25, 3.5]));
    assert_eq!(terminal.backend().hovered(), Some(Position::new(7, 3)));
    input.seen();
    let kinds = |events: Vec<Event>| -> Vec<MouseEventKind> {
        events
            .iter()
            .map(|e| match e {
                Event::Mouse(m) => m.kind,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    input.wheel = [0.0, 2.0];
    let up = MouseEventKind::ScrollUp;
    assert_eq!(kinds(tui_events(&mut terminal, &input)), [up, up]);
    let mut turned = Vec::new();
    for _ in 0..10 {
        input.wheel = [0.0, -0.25];
        turned.extend(kinds(tui_events(&mut terminal, &input)));
    }
    assert_eq!(turned, [MouseEventKind::ScrollDown; 2]);
    // Sideways the window says how the content moves: to the right (a
    // positive turn) is a scroll to the left, as a terminal reports it.
    input.wheel = [1.0, 0.0];
    assert_eq!(
        kinds(tui_events(&mut terminal, &input)),
        [MouseEventKind::ScrollLeft]
    );
    input.wheel = [-2.0, 0.0];
    assert_eq!(
        kinds(tui_events(&mut terminal, &input)),
        [MouseEventKind::ScrollRight; 2]
    );
    input.wheel = [0.0; 2];

    // The pointer leaves the window: nothing is under it any more, and
    // the wheel turns nothing.
    input.cursor = None;
    input.wheel = [0.0, 1.0];
    assert_eq!(tui_events(&mut terminal, &input), []);
    assert_eq!(terminal.backend().pointer(), None);
    assert_eq!(terminal.backend().hovered(), None);
    input.seen();

    // Keys as the window hears them: where the key sits, what it means,
    // what it typed, down or up, a repeat or not.
    let code = |c| PhysicalKey::Code(c);
    let named = |n| Key::Named(n);
    input.mods.shift = true;
    input.key_event(
        code(window::KeyCode::Enter),
        &named(NamedKey::Enter),
        Some("\r"),
        true,
        false,
        false,
    );
    input.key_event(
        code(window::KeyCode::KeyQ),
        &Key::Character("Q".into()),
        Some("Q"),
        true,
        false,
        false,
    );
    input.key_event(
        code(window::KeyCode::KeyQ),
        &Key::Character("Q".into()),
        Some("Q"),
        true,
        true,
        false,
    );
    input.key_event(
        code(window::KeyCode::KeyQ),
        &Key::Character("Q".into()),
        None,
        false,
        false,
        false,
    );
    input.key_event(
        code(window::KeyCode::ShiftLeft),
        &named(NamedKey::Shift),
        None,
        true,
        false,
        false,
    );
    input.key_event(
        code(window::KeyCode::Tab),
        &named(NamedKey::Tab),
        Some("\t"),
        true,
        false,
        false,
    );
    input.key_event(
        code(window::KeyCode::F5),
        &named(NamedKey::F5),
        None,
        true,
        false,
        false,
    );
    input.key_event(
        code(window::KeyCode::ArrowLeft),
        &named(NamedKey::ArrowLeft),
        None,
        true,
        false,
        false,
    );
    // A dead key and a letter arrive as the one character they make.
    input.key_event(
        code(window::KeyCode::KeyE),
        &Key::Character("e".into()),
        Some("é"),
        true,
        false,
        false,
    );
    // Under Control a letter types nothing: the key itself is reported.
    input.key_event(
        code(window::KeyCode::KeyS),
        &Key::Character("s".into()),
        Some("\u{13}"),
        true,
        false,
        false,
    );
    let key = |code, kind| Event::Key(KeyEvent::new_with_kind(code, KeyModifiers::SHIFT, kind));
    let (press, repeat, release) = (
        KeyEventKind::Press,
        KeyEventKind::Repeat,
        KeyEventKind::Release,
    );
    assert_eq!(
        tui_events(&mut terminal, &input),
        [
            key(KeyCode::Enter, press),
            key(KeyCode::Char('Q'), press),
            key(KeyCode::Char('Q'), repeat),
            key(KeyCode::Char('Q'), release),
            key(KeyCode::BackTab, press),
            key(KeyCode::F(5), press),
            key(KeyCode::Left, press),
            key(KeyCode::Char('é'), press),
            key(KeyCode::Char('s'), press),
        ]
    );
}

/// A press is reported at the cell it was made on, though the pointer
/// has gone on before the frame reads it, and what follows is in order:
/// the drag to where the button came up, the release there, then the move on.
#[test]
fn a_press_is_reported_where_it_was_made() {
    let Some((_gpu, _picture, mut terminal)) = terminal([640, 360], 2) else {
        return;
    };
    let mut input = Input::default();
    tui_events(&mut terminal, &input);
    let middle = |col: u16, row: u16| {
        let cell = terminal
            .backend()
            .pixels(tui::ratatui::layout::Rect::new(col, row, 1, 1));
        [cell.x + cell.w / 2.0, cell.y + cell.h / 2.0]
    };
    let places = [middle(4, 2), middle(9, 2), middle(30, 10)];
    let left = Button::Mouse(window::MouseButton::Left);
    input.moved_to(places[0], true);
    input.press(left);
    input.moved_to(places[1], true);
    input.release(left);
    input.moved_to(places[2], true);
    let got: Vec<_> = tui_events(&mut terminal, &input)
        .iter()
        .map(|e| match e {
            Event::Mouse(m) => (m.kind, m.column, m.row),
            other => panic!("{other:?}"),
        })
        .collect();
    let button = MouseButton::Left;
    assert_eq!(
        got,
        [
            (MouseEventKind::Moved, 4, 2),
            (MouseEventKind::Down(button), 4, 2),
            (MouseEventKind::Drag(button), 9, 2),
            (MouseEventKind::Up(button), 9, 2),
            (MouseEventKind::Moved, 30, 10),
        ]
    );
}

/// The window resized and back again between two frames (a tiling window
/// manager does it to a window out of sight): the frame is all there,
/// though ratatui sees the size it saw last. A new theme draws every cell
/// again too, in its colours.
#[test]
fn a_resize_and_back_leaves_the_screen_drawn() {
    let Some((gpu, picture, mut terminal)) = terminal([240, 110], 2) else {
        return;
    };
    let draw = |terminal: &mut Terminal| {
        let block = Style::new().fg(Color::Rgb(255, 0, 0));
        terminal
            .draw(|f| f.buffer_mut().set_string(3, 2, "█", block))
            .unwrap();
    };
    let at = |px: &[u8]| pixel(px, [240, 110], 3 * 12 + 6, 2 * 22 + 11);
    draw(&mut terminal);
    assert!(is(at(&shot(&gpu, &picture, &mut terminal, true)), 0xff0000));
    tui::fit(&mut terminal, Rect::new(0.0, 0.0, 120.0, 66.0), 2);
    tui::fit(&mut terminal, Rect::new(0.0, 0.0, 240.0, 110.0), 2);
    draw(&mut terminal);
    assert!(is(at(&shot(&gpu, &picture, &mut terminal, true)), 0xff0000));

    let yellow = |terminal: &mut Terminal| {
        let block = Style::new().fg(Color::Yellow);
        terminal
            .draw(|f| f.buffer_mut().set_string(3, 2, "█", block))
            .unwrap();
    };
    yellow(&mut terminal);
    assert!(is(at(&shot(&gpu, &picture, &mut terminal, true)), 0xD6A84C));
    let mut theme = Theme::default();
    theme.colors[3] = rgb(0x00ff00);
    tui::set_theme(&mut terminal, theme);
    yellow(&mut terminal);
    assert!(is(at(&shot(&gpu, &picture, &mut terminal, true)), 0x00ff00));
}

/// A cell with an opaque background hides what is under it, whatever its
/// text: under text that is half see-through the cell's own background
/// shows, not the scene. Reversed text on a cell with no background has
/// its letters in the theme's background, never a hole to the scene.
#[test]
fn an_opaque_cell_never_shows_the_scene() {
    let Some(gpu) = Gpu::headless(&Options::default()).ok() else {
        eprintln!("skipped: no GPU to test on here");
        return;
    };
    let picture = Picture::new(&gpu, [120, 44]);
    let mut theme = Theme::default();
    theme.colors[1] = rgb(0xff0000).with_alpha(0.5);
    // An indexed colour of the app's own, with an opacity.
    theme.colors[200] = rgb(0xffffff).with_alpha(0.0);
    let mut terminal = tui::terminal(&gpu, picture.format(), theme);
    tui::fit(&mut terminal, Rect::new(0.0, 0.0, 120.0, 44.0), 2);
    terminal
        .draw(|f| {
            let buffer = f.buffer_mut();
            let blue = Color::Rgb(0, 0, 255);
            buffer.set_string(0, 0, "█", Style::new().fg(Color::Red).bg(blue));
            buffer.set_string(2, 0, "█", Style::new().fg(Color::Indexed(200)).bg(blue));
            buffer.set_string(
                4,
                0,
                "█",
                Style::new().fg(Color::Rgb(255, 255, 255)).reversed(),
            );
            buffer.set_string(6, 0, "█", Style::new().fg(Color::Indexed(200)));
        })
        .unwrap();
    // The scene under the text: green.
    let mut paint = Paint::new(Rect::new(0.0, 0.0, 120.0, 44.0), 1.0);
    paint.rect(Rect::new(0.0, 0.0, 120.0, 44.0), rgb(0x00ff00));
    let mut painter = Painter::new(&gpu.device, picture.format());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let target = (&picture.view, picture.size());
    painter.draw(&gpu, &mut encoder, target, None, &[&paint]);
    terminal.backend_mut().render(&mut encoder, target, false);
    gpu.queue.submit([encoder.finish()]);
    let px = picture.pixels(&gpu).unwrap();
    let at = |col: u32| pixel(&px, picture.size(), col * 12 + 6, 11);
    // Half red over the cell's blue: no green anywhere in it.
    let [_, r, g, b] = at(0).0.to_be_bytes();
    assert!(
        r > 100 && g == 0 && b > 100 && at(0).1 == 255,
        "{:?}",
        at(0)
    );
    assert!(
        is(at(2), 0x0000ff),
        "clear text on blue is blue: {:?}",
        at(2)
    );
    assert!(
        is(at(4), 0x0B0D12),
        "reversed letters are the theme's background: {:?}",
        at(4)
    );
    assert!(
        is(at(6), 0x00ff00),
        "clear text on no background is the scene: {:?}",
        at(6)
    );
}

/// Hidden text is not there at all: on a background that is half
/// see-through, over a scene, a hidden cell is to the pixel the cell with
/// no text, underlined or not.
#[test]
fn a_hidden_cell_is_a_blank_cell() {
    let Some(gpu) = Gpu::headless(&Options::default()).ok() else {
        eprintln!("skipped: no GPU to test on here");
        return;
    };
    let picture = Picture::new(&gpu, [120, 44]);
    let mut theme = Theme::default();
    theme.colors[4] = rgb(0x0000ff).with_alpha(0.5);
    let mut terminal = tui::terminal(&gpu, picture.format(), theme);
    tui::fit(&mut terminal, Rect::new(0.0, 0.0, 120.0, 44.0), 2);
    terminal
        .draw(|f| {
            let buffer = f.buffer_mut();
            let tint = Style::new().fg(Color::Rgb(255, 255, 255)).bg(Color::Blue);
            buffer.set_string(0, 0, "█", tint.hidden());
            buffer.set_string(1, 0, "W", tint.hidden().underlined().crossed_out());
            buffer.set_string(2, 0, " ", tint);
            buffer.set_string(3, 0, "█", tint);
        })
        .unwrap();
    let mut paint = Paint::new(Rect::new(0.0, 0.0, 120.0, 44.0), 1.0);
    paint.rect(Rect::new(0.0, 0.0, 120.0, 44.0), rgb(0x00ff00));
    let mut painter = Painter::new(&gpu.device, picture.format());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let target = (&picture.view, picture.size());
    painter.draw(&gpu, &mut encoder, target, None, &[&paint]);
    terminal.backend_mut().render(&mut encoder, target, false);
    gpu.queue.submit([encoder.finish()]);
    let px = picture.pixels(&gpu).unwrap();
    let cell = |col: u32| -> Vec<_> {
        (0..22)
            .flat_map(|y| (0..12).map(move |x| (x, y)))
            .map(|(x, y)| pixel(&px, picture.size(), col * 12 + x, y))
            .collect()
    };
    assert_eq!(cell(0), cell(2));
    assert_eq!(cell(1), cell(2));
    assert_ne!(cell(3), cell(2), "text that is not hidden shows");
}

/// A letter with a combining mark is one cell, and is shown as the font's
/// `?` (it has no such glyph), not as the bare letter with its mark lost.
#[test]
fn a_letter_with_a_combining_mark_is_not_shown_as_the_bare_letter() {
    let Some((gpu, picture, mut terminal)) = terminal([120, 44], 2) else {
        return;
    };
    terminal
        .draw(|f| {
            // ratatui gives the pair one cell: the `?` after it is the next.
            f.buffer_mut().set_string(0, 0, "e\u{301}?e", Style::new());
        })
        .unwrap();
    let px = shot(&gpu, &picture, &mut terminal, true);
    let cell = |col: u32| -> Vec<_> {
        (0..22)
            .flat_map(|y| (0..12).map(move |x| (x, y)))
            .map(|(x, y)| pixel(&px, picture.size(), col * 12 + x, y))
            .collect()
    };
    assert_eq!(cell(0), cell(1), "the pair is the font's ?");
    assert_ne!(cell(0), cell(2), "and not a plain e");
}

/// A character two cells wide blanks the cell after it, which ratatui
/// does not send: what was there is gone from the picture.
#[test]
fn a_wide_character_takes_two_cells() {
    let Some((gpu, picture, mut terminal)) = terminal([120, 44], 2) else {
        return;
    };
    let white = Style::new().fg(Color::Rgb(255, 255, 255));
    terminal
        .draw(|f| f.buffer_mut().set_string(0, 0, "████", white))
        .unwrap();
    terminal
        .draw(|f| f.buffer_mut().set_string(0, 0, "█語█", white))
        .unwrap();
    let px = shot(&gpu, &picture, &mut terminal, true);
    let at = |col: u32, x: u32, y: u32| pixel(&px, picture.size(), col * 12 + x, y);
    assert!(is(at(0, 6, 11), 0xffffff) && is(at(3, 6, 11), 0xffffff));
    // The second of its two cells is empty, corner to corner.
    for (x, y) in [(0, 0), (11, 0), (6, 11), (0, 21), (11, 21)] {
        assert!(is(at(2, x, y), 0x0B0D12), "{x},{y}: {:?}", at(2, x, y));
    }
}
