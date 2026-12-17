//! The flat look's helpers: a surface, a button, a scroll bar and the hint
//! codes draw no line round anything, and the codes name every place once.
#![allow(clippy::unwrap_used)]

use tui::flat;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::{Position, Rect};
use tui::ratatui::style::{Color, Modifier, Style};

/// The rows of `buf` as text.
fn text(buf: &Buffer) -> Vec<String> {
    let area = buf.area;
    let row = |y: u16| {
        (area.x..area.right())
            .map(|x| buf[(x, y)].symbol())
            .collect()
    };
    (area.y..area.bottom()).map(row).collect()
}

#[test]
fn a_button_is_a_filled_run_with_its_key_and_is_cut_at_the_edge() {
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 2));
    let keys = Style::new().fg(Color::Yellow).bg(Color::Blue);
    let words = Style::new().bg(Color::Blue);
    let drawn = flat::button(&mut buf, (1, 0), 20, ("x", "delete"), (keys, words));
    assert_eq!(drawn, Rect::new(1, 0, flat::button_width("x", "delete"), 1));
    assert_eq!(text(&buf)[0], "  x delete          ");
    // Every cell of it is filled, the padding too; the key has its style.
    for x in drawn.x..drawn.right() {
        assert_eq!(buf[(x, 0)].bg, Color::Blue, "cell {x}");
    }
    assert_eq!(buf[(2, 0)].fg, Color::Yellow);
    assert_eq!(buf[(0, 0)].bg, Color::Reset);
    // With no key there is no room kept for one.
    let plain = flat::button(&mut buf, (0, 1), 20, ("", "ok"), (keys, words));
    assert_eq!((plain.width, flat::button_width("", "ok")), (4, 4));
    // What does not fit before the edge is cut there.
    let cut = flat::button(&mut buf, (15, 1), 18, ("", "a long name"), (keys, words));
    assert_eq!(cut, Rect::new(15, 1, 3, 1));
    assert_eq!(buf[(18, 1)].bg, Color::Reset);
}

#[test]
fn a_raised_surface_covers_what_was_there_and_the_rest_is_dimmed() {
    let mut buf = Buffer::empty(Rect::new(0, 0, 10, 3));
    buf.set_string(
        0,
        1,
        "underneath",
        Style::new().add_modifier(Modifier::REVERSED),
    );
    let whole = buf.area;
    flat::scrim(&mut buf, whole, Color::Indexed(16));
    assert!(buf[(0, 1)].modifier.contains(Modifier::DIM));
    assert!(!buf[(0, 1)].modifier.contains(Modifier::REVERSED));
    assert_eq!(buf[(9, 2)].bg, Color::Indexed(16));
    flat::raise(
        &mut buf,
        Rect::new(2, 0, 4, 3),
        Style::new().bg(Color::Black),
    );
    assert_eq!(text(&buf)[1], "un    eath");
    assert_eq!(buf[(3, 1)].bg, Color::Black);
    assert!(!buf[(3, 1)].modifier.contains(Modifier::DIM));
    // (Past the buffer's edge nothing is written.)
    flat::raise(
        &mut buf,
        Rect::new(8, 2, 9, 9),
        Style::new().bg(Color::Black),
    );
    flat::fill(&mut buf, Rect::new(0, 0, 2, 1), Color::Green);
    assert_eq!(buf[(1, 0)].bg, Color::Green);
}

#[test]
fn a_scroll_bar_is_two_tones_and_goes_from_the_top_to_the_bottom() {
    let column = Rect::new(4, 0, 1, 8);
    let tones = (Color::White, Color::Black);
    let thumb = |first: usize| -> Vec<u16> {
        let mut buf = Buffer::empty(Rect::new(0, 0, 5, 8));
        flat::scrollbar(&mut buf, column, (32, 8, first), tones);
        assert!(
            text(&buf).iter().all(|row| row.trim().is_empty()),
            "no glyph at all"
        );
        (0..8).filter(|y| buf[(4, *y)].bg == Color::White).collect()
    };
    assert_eq!(thumb(0), [0, 1]);
    assert_eq!(thumb(24), [6, 7]);
    let mut last = 0;
    for first in 0..=24 {
        let at = thumb(first);
        assert_eq!(at.len(), 2, "a quarter of the rows is shown");
        assert!(at[0] >= last, "it only goes down");
        last = at[0];
    }
    // A list that fits has no bar.
    let mut buf = Buffer::empty(Rect::new(0, 0, 5, 8));
    flat::scrollbar(&mut buf, column, (8, 8, 0), tones);
    assert!((0..8).all(|y| buf[(4, y)].bg == Color::Reset));
}

#[test]
fn a_code_is_made_from_what_a_place_is() {
    // Letters, then a number: a track's bar, a list's row.
    assert_eq!(flat::Code::of("d").number(12).as_str(), "d12");
    assert_eq!(flat::Code::of("p").number(0).as_str(), "p0");
    assert_eq!(flat::Code::of("D m").then("S").as_str(), "dms");
    // Numbers as letters, as a spreadsheet names its columns: no two
    // numbers have the same letters.
    let mut seen = Vec::new();
    for n in 0..2000 {
        let code = flat::Code::default().lettered(n).as_str().to_string();
        assert!(code.chars().all(|c| c.is_ascii_lowercase()), "{n}: {code}");
        assert!(!seen.contains(&code), "{n}: {code} twice");
        seen.push(code);
    }
    assert_eq!(
        (&seen[0][..], &seen[25][..], &seen[26][..]),
        ("a", "z", "aa")
    );
    // The same thing has the same code however many other things there
    // are: nothing but the thing goes into it.
    assert_eq!(flat::Code::of("g").number(7), flat::Code::of("g").number(7));
    // What is past the most a code holds is left out.
    let long = flat::Code::of("abcdefghijkl");
    assert_eq!(long.as_str().len(), flat::Code::MOST);
    assert!(flat::Code::default().is_empty());
    // A code written on a place: the letters typed are in the other style.
    let mut buf = Buffer::empty(Rect::new(0, 0, 6, 1));
    let (open, done) = (Style::new().bg(Color::Yellow), Style::new().bg(Color::Gray));
    flat::label(&mut buf, Position::new(2, 0), "sd", 1, (open, done));
    assert_eq!(text(&buf)[0], "  sd  ");
    assert_eq!(
        (buf[(2, 0)].bg, buf[(3, 0)].bg),
        (Color::Gray, Color::Yellow)
    );
}
