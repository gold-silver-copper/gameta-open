//! What the widget tests share: a paint without a GPU, a mouse without a
//! window, and numbers from a seed.
#![allow(dead_code)]

use gpu::{Color, Paint, Rect, rgb};
pub use seed::Rng;
use ui::{Event, Theme, Ui};
use window::{Button, Input, MouseButton};

/// Five colours that are all different, so a test can tell what drew what.
pub const THEME: Theme = Theme {
    panel: rgb(0x20242c),
    line: rgb(0x4a5060),
    text: rgb(0xf0f0f0),
    dim: rgb(0x9098a8),
    accent: rgb(0xe0a030),
};

/// The screen the tests draw on.
pub const SCREEN: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 800.0,
    h: 600.0,
};

/// A paint over [`SCREEN`] at `dot`.
pub fn paint(dot: f32) -> Paint {
    Paint::new(SCREEN, dot)
}

pub fn centre(r: Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// Whether `inner` lies in `outer`, give or take `slack` pixels.
pub fn within(inner: Rect, outer: Rect, slack: f32) -> bool {
    inner.x >= outer.x - slack
        && inner.y >= outer.y - slack
        && inner.right() <= outer.right() + slack
        && inner.bottom() <= outer.bottom() + slack
}

/// The box around every mark drawn from mark `from` on that `keep` says
/// yes to; none drawn, no box.
pub fn ink(p: &Paint, from: usize, keep: impl Fn(Color4) -> bool) -> Option<Rect> {
    let mut found: Option<(f32, f32, f32, f32)> = None;
    let kept = p.marks.iter().skip(from).filter(|m| keep(m.color));
    for [x, y] in kept.flat_map(|m| m.corners()) {
        found = Some(match found {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    found.map(|(x0, y0, x1, y1)| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

/// A mark's colour as the paint keeps it.
pub type Color4 = [f32; 4];

/// The colour `c` has in a paint's marks.
pub fn drawn(c: Color) -> Color4 {
    c.encoded()
}

/// Where every mark from `from` on is, for comparing two drawings.
pub fn places(p: &Paint, from: usize) -> Vec<gpu::Shape> {
    p.marks.iter().skip(from).map(|m| m.shape).collect()
}

/// A mouse a test moves by hand: each [`Mouse::frame`] gives the widgets
/// what happened since the last one, as the window's loop does.
#[derive(Default)]
pub struct Mouse {
    input: Input,
}

const LEFT: Button = Button::Mouse(MouseButton::Left);
const RIGHT: Button = Button::Mouse(MouseButton::Right);

impl Mouse {
    pub fn to(&mut self, (x, y): (f32, f32)) -> &mut Mouse {
        self.input.moved_to([x, y], true);
        self
    }

    /// The pointer leaves the window.
    pub fn away(&mut self) -> &mut Mouse {
        self.input.cursor = None;
        self
    }

    pub fn down(&mut self) -> &mut Mouse {
        self.input.press(LEFT);
        self
    }

    pub fn up(&mut self) -> &mut Mouse {
        self.input.release(LEFT);
        self
    }

    /// The right button, down and up again.
    pub fn right(&mut self) -> &mut Mouse {
        self.input.press(RIGHT);
        self.input.release(RIGHT);
        self
    }

    /// The wheel turned `lines` (up is positive).
    pub fn wheel(&mut self, lines: f32) -> &mut Mouse {
        self.input.wheel[1] += lines;
        self
    }

    /// One frame: what the widgets make of the input, which is then seen.
    pub fn frame<A: Clone>(&mut self, ui: &mut Ui<A>) -> Vec<Event<A>> {
        let out = ui.input(&self.input);
        self.input.seen();
        out
    }

    /// The left button down and up at `at`, in one frame.
    pub fn click<A: Clone>(&mut self, ui: &mut Ui<A>, at: (f32, f32)) -> Vec<Event<A>> {
        let out = self.to(at).down().frame(ui);
        self.up();
        out
    }
}

/// What the tests ask of the workspace's seeded generator.
pub trait Dice {
    /// A whole number in `lo..=hi`.
    fn int(&mut self, lo: u64, hi: u64) -> u64;
    /// A number in `lo..hi`, on a quarter.
    fn quarter(&mut self, lo: f32, hi: f32) -> f32;
    /// `words` words of 1 to `longest` letters, with single spaces between.
    fn text(&mut self, words: u64, longest: u64) -> String;
}

impl Dice for Rng {
    fn int(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.below((hi - lo + 1) as usize) as u64
    }

    fn quarter(&mut self, lo: f32, hi: f32) -> f32 {
        let steps = ((hi - lo) * 4.0).max(1.0) as u64;
        lo + self.int(0, steps - 1) as f32 / 4.0
    }

    fn text(&mut self, words: u64, longest: u64) -> String {
        let mut out = String::new();
        for w in 0..words {
            if w > 0 {
                out.push(' ');
            }
            for _ in 0..self.int(1, longest) {
                out.push(char::from(b'a' + self.int(0, 25) as u8));
            }
        }
        out
    }
}
