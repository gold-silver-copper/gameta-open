//! What the player did, as a terminal would report it: keys, the mouse in
//! cells and the grid's size, in crossterm's own event types, so ratatui
//! code written for a terminal takes them as they are.

use crate::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use crate::grid::Grid;
use ratatui::layout::Position;
use window::winit::keyboard::{Key, NamedKey};
use window::{Button, Input, Stroke};

const BUTTONS: [(window::MouseButton, MouseButton); 3] = [
    (window::MouseButton::Left, MouseButton::Left),
    (window::MouseButton::Right, MouseButton::Right),
    (window::MouseButton::Middle, MouseButton::Middle),
];

/// What is remembered from one frame's input to the next.
#[derive(Default)]
pub struct Events {
    /// The buttons whose press was reported and whose release was not.
    held: [bool; 3],
    /// Where the pointer was last reported, in pixels.
    last: Option<[f32; 2]>,
    /// Where the pointer is now; `None` when it is not over the window.
    here: Option<[f32; 2]>,
    /// Wheel travel short of a whole line.
    wheel: [f32; 2],
    size: [u16; 2],
    focused: Option<bool>,
}

/// The cell under pixel `px` (the nearest on the grid's edge when outside)
/// and whether the pixel is inside the grid.
fn cell(grid: &Grid, px: [f32; 2]) -> (u16, u16, bool) {
    let [cols, rows] = grid.size();
    let [x, y] = grid.at(px);
    let inside = x >= 0.0 && y >= 0.0 && x < f32::from(cols) && y < f32::from(rows);
    let column = (x.max(0.0) as u16).min(cols.saturating_sub(1));
    let row = (y.max(0.0) as u16).min(rows.saturating_sub(1));
    (column, row, inside)
}

impl Events {
    /// The pointer in cells, with the part of a cell; `None` when it is
    /// not over the window.
    pub fn pointer(&self, grid: &Grid) -> Option<[f32; 2]> {
        self.here.map(|px| grid.at(px))
    }

    /// The cell under the pointer; `None` when it is over no cell.
    pub fn hovered(&self, grid: &Grid) -> Option<Position> {
        let (column, row, inside) = cell(grid, self.here?);
        inside.then_some(Position::new(column, row))
    }

    /// This frame's events into `out` (emptied first), in order: a new
    /// size, focus, keys, then the mouse (moves and clicks as they
    /// happened, the wheel).
    pub fn read(&mut self, input: &Input, grid: &Grid, out: &mut Vec<Event>) {
        out.clear();
        let [cols, rows] = grid.size();
        if [cols, rows] != self.size {
            self.size = [cols, rows];
            out.push(Event::Resize(cols, rows));
        }
        if self.focused.replace(input.focused) == Some(!input.focused) {
            out.push(if input.focused {
                Event::FocusGained
            } else {
                Event::FocusLost
            });
        }
        for stroke in &input.strokes {
            let modifiers = modifiers(stroke.mods);
            let kind = match stroke.stroke {
                Stroke::Down => KeyEventKind::Press,
                Stroke::Repeat => KeyEventKind::Repeat,
                Stroke::Up => KeyEventKind::Release,
            };
            let push = |code| out.push(Event::Key(KeyEvent::new_with_kind(code, modifiers, kind)));
            // What the key typed (a composed character whole), else the
            // key itself (Enter, an arrow, a letter under Control, a release).
            match &stroke.key {
                _ if !stroke.text.is_empty() => {
                    stroke.text.chars().map(KeyCode::Char).for_each(push);
                }
                Key::Named(named) => named_key(*named, stroke.mods.shift)
                    .into_iter()
                    .for_each(push),
                Key::Character(text) => text.chars().map(KeyCode::Char).for_each(push),
                _ => {}
            }
        }
        if cols > 0 && rows > 0 {
            self.mouse(
                input,
                &mut Mouse {
                    grid,
                    modifiers: modifiers(input.mods),
                    out,
                },
            );
        }
        self.here = input.cursor;
    }

    /// The pointer went to `to`: a drag while a button is down (along the
    /// grid's edge when outside it), else a move inside the grid.
    fn go(&mut self, to: [f32; 2], mouse: &mut Mouse) {
        if self.last.replace(to) == Some(to) {
            return;
        }
        match BUTTONS.iter().zip(self.held).find(|(_, held)| *held) {
            Some(((_, button), _)) => mouse.push(MouseEventKind::Drag(*button), to),
            None if cell(mouse.grid, to).2 => mouse.push(MouseEventKind::Moved, to),
            None => {}
        }
    }

    fn mouse(&mut self, input: &Input, mouse: &mut Mouse) {
        // Each click where it was made, the pointer brought there first.
        let now = mouse.modifiers;
        for click in &input.clicks {
            mouse.modifiers = modifiers(click.mods);
            if let Some(at) = click.at {
                self.go(at, mouse);
            }
            let Some(at) = self.last else { continue };
            for ((theirs, ours), held) in BUTTONS.iter().zip(&mut self.held) {
                if *theirs != click.button {
                    continue;
                }
                if click.down && cell(mouse.grid, at).2 && !*held {
                    *held = true;
                    mouse.push(MouseEventKind::Down(*ours), at);
                } else if !click.down && *held {
                    *held = false;
                    mouse.push(MouseEventKind::Up(*ours), at);
                }
            }
        }
        mouse.modifiers = now;
        if let Some(at) = input.cursor {
            self.go(at, mouse);
        }
        let Some(at) = self.last else { return };
        // A button let go with no click of its own (the window lost focus).
        for ((theirs, ours), held) in BUTTONS.iter().zip(&mut self.held) {
            if *held && !input.held(Button::Mouse(*theirs)) {
                *held = false;
                mouse.push(MouseEventKind::Up(*ours), at);
            }
        }
        if input.cursor.is_none() || !cell(mouse.grid, at).2 {
            self.wheel = [0.0; 2];
            return;
        }
        // The window's wheel is how the content should move: up and to
        // the right are positive. Content moving right is a scroll left.
        let turns = [
            (0, MouseEventKind::ScrollLeft, MouseEventKind::ScrollRight),
            (1, MouseEventKind::ScrollUp, MouseEventKind::ScrollDown),
        ];
        for (axis, plus, minus) in turns {
            let (Some(left), Some(now)) = (self.wheel.get_mut(axis), input.wheel.get(axis)) else {
                continue;
            };
            *left += now;
            let lines = left.trunc();
            *left -= lines;
            for _ in 0..lines.abs().min(100.0) as u32 {
                mouse.push(if lines > 0.0 { plus } else { minus }, at);
            }
        }
    }
}

/// Where a frame's mouse events go.
struct Mouse<'a> {
    grid: &'a Grid,
    modifiers: KeyModifiers,
    out: &'a mut Vec<Event>,
}

impl Mouse<'_> {
    /// An event of `kind` at the cell under pixel `px`.
    fn push(&mut self, kind: MouseEventKind, px: [f32; 2]) {
        let (column, row, _) = cell(self.grid, px);
        self.out.push(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: self.modifiers,
        }));
    }
}

/// The window's modifiers as a terminal's.
fn modifiers(mods: window::Mods) -> KeyModifiers {
    let mut modifiers = KeyModifiers::NONE;
    for (on, m) in [
        (mods.shift, KeyModifiers::SHIFT),
        (mods.ctrl, KeyModifiers::CONTROL),
        (mods.alt, KeyModifiers::ALT),
        (mods.logo, KeyModifiers::SUPER),
    ] {
        modifiers.set(m, on);
    }
    modifiers
}

/// A named key as a terminal names it; `None` for one a terminal has no
/// event for (a modifier by itself).
fn named_key(key: NamedKey, shift: bool) -> Option<KeyCode> {
    Some(match key {
        NamedKey::Enter => KeyCode::Enter,
        NamedKey::Escape => KeyCode::Esc,
        NamedKey::Backspace => KeyCode::Backspace,
        NamedKey::Tab if shift => KeyCode::BackTab,
        NamedKey::Tab => KeyCode::Tab,
        NamedKey::Space => KeyCode::Char(' '),
        NamedKey::Delete => KeyCode::Delete,
        NamedKey::Insert => KeyCode::Insert,
        NamedKey::Home => KeyCode::Home,
        NamedKey::End => KeyCode::End,
        NamedKey::PageUp => KeyCode::PageUp,
        NamedKey::PageDown => KeyCode::PageDown,
        NamedKey::ArrowUp => KeyCode::Up,
        NamedKey::ArrowDown => KeyCode::Down,
        NamedKey::ArrowLeft => KeyCode::Left,
        NamedKey::ArrowRight => KeyCode::Right,
        NamedKey::F1 => KeyCode::F(1),
        NamedKey::F2 => KeyCode::F(2),
        NamedKey::F3 => KeyCode::F(3),
        NamedKey::F4 => KeyCode::F(4),
        NamedKey::F5 => KeyCode::F(5),
        NamedKey::F6 => KeyCode::F(6),
        NamedKey::F7 => KeyCode::F(7),
        NamedKey::F8 => KeyCode::F(8),
        NamedKey::F9 => KeyCode::F(9),
        NamedKey::F10 => KeyCode::F(10),
        NamedKey::F11 => KeyCode::F(11),
        NamedKey::F12 => KeyCode::F(12),
        _ => return None,
    })
}
