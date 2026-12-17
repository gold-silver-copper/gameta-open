//! What each key and button does, and changing it by clicking: pick an
//! action on the keys screen and press the key or mouse button it is to
//! have. Escape always pauses and is never bound. The gamepad's buttons
//! are fixed: left stick moves, right stick looks, A jumps, the left
//! trigger ducks, the right trigger throws the hook, the right bumper
//! lets go, the left bumper zooms, Start pauses.

use window::{Button, Input, KeyCode, MouseButton, gilrs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Duck,
    Throw,
    LetGo,
    Zoom,
    Relaunch,
}

impl Action {
    pub const ALL: [Action; 10] = [
        Action::Forward,
        Action::Back,
        Action::Left,
        Action::Right,
        Action::Jump,
        Action::Duck,
        Action::Throw,
        Action::LetGo,
        Action::Zoom,
        Action::Relaunch,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Action::Forward => "forward",
            Action::Back => "back",
            Action::Left => "left",
            Action::Right => "right",
            Action::Jump => "jump",
            Action::Duck => "duck",
            Action::Throw => "throw the hook",
            Action::LetGo => "let go",
            Action::Zoom => "zoom",
            Action::Relaunch => "return to start",
        }
    }

    /// The pad's button for it, where it has one (the sticks and the
    /// triggers are read as they are).
    fn pad(self) -> Option<gilrs::Button> {
        match self {
            Action::Jump => Some(gilrs::Button::South),
            Action::LetGo => Some(gilrs::Button::RightTrigger),
            Action::Zoom => Some(gilrs::Button::LeftTrigger),
            _ => None,
        }
    }
}

const MICE: [(&str, MouseButton); 5] = [
    ("left click", MouseButton::Left),
    ("right click", MouseButton::Right),
    ("middle click", MouseButton::Middle),
    ("mouse back", MouseButton::Back),
    ("mouse forward", MouseButton::Forward),
];

/// The name a key or mouse button is shown under (lower case: the menu's
/// letters), if it may be bound: every key `window::keys` names, and the
/// mouse buttons here.
pub fn label(b: Button) -> Option<String> {
    match b {
        Button::Key(k) => window::keys::name(k).map(|_| window::keys::label(k).to_lowercase()),
        Button::Mouse(m) => MICE
            .iter()
            .find(|(_, c)| *c == m)
            .map(|(n, _)| (*n).to_owned()),
        Button::Pad(..) => None,
    }
}

/// The name a binding is kept under: a key's code name (`window::keys`),
/// a mouse button's name here.
fn kept(b: Button) -> Option<&'static str> {
    match b {
        Button::Key(k) => window::keys::name(k),
        Button::Mouse(m) => MICE.iter().find(|(_, c)| *c == m).map(|(n, _)| *n),
        Button::Pad(..) => None,
    }
}

fn named(name: &str) -> Option<Button> {
    window::keys::by_name(name).map(Button::Key).or_else(|| {
        MICE.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, m)| Button::Mouse(*m))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binds([Button; 10]);

impl Default for Binds {
    fn default() -> Binds {
        Binds([
            Button::Key(KeyCode::KeyW),
            Button::Key(KeyCode::KeyS),
            Button::Key(KeyCode::KeyA),
            Button::Key(KeyCode::KeyD),
            Button::Key(KeyCode::Space),
            Button::Key(KeyCode::ControlLeft),
            Button::Mouse(MouseButton::Left),
            Button::Mouse(MouseButton::Right),
            Button::Key(KeyCode::ShiftLeft),
            Button::Key(KeyCode::KeyR),
        ])
    }
}

impl Binds {
    fn slot(a: Action) -> usize {
        Action::ALL.iter().position(|x| *x == a).unwrap_or(0)
    }

    pub fn of(&self, a: Action) -> Button {
        self.0
            .get(Binds::slot(a))
            .copied()
            .unwrap_or(Button::Key(KeyCode::Space))
    }

    /// Gives `a` the key or button `b`; the action that had it takes
    /// `a`'s old one, so no two share. False if `b` may not be bound.
    pub fn set(&mut self, a: Action, b: Button) -> bool {
        if kept(b).is_none() || b == Button::Key(KeyCode::Escape) {
            return false;
        }
        let old = self.of(a);
        for held in &mut self.0 {
            if *held == b {
                *held = old;
            }
        }
        if let Some(slot) = self.0.get_mut(Binds::slot(a)) {
            *slot = b;
        }
        true
    }

    /// Held: its key or button, or the pad's.
    pub fn held(&self, input: &Input, a: Action) -> bool {
        input.held(self.of(a))
            || input.pads.iter().any(|p| {
                a.pad().is_some_and(|b| input.held(Button::Pad(p.id, b)))
                    || (a == Action::Duck && p.triggers[0] > 0.5)
            })
    }

    /// Pressed this frame.
    pub fn pressed(&self, input: &Input, a: Action) -> bool {
        input.pressed(self.of(a))
            || input.pads.iter().any(|p| {
                a.pad().is_some_and(|b| input.pressed(Button::Pad(p.id, b)))
                    || (a == Action::Throw
                        && input.pressed(Button::Pad(p.id, gilrs::Button::RightTrigger2)))
            })
    }

    /// Forward less back and right less left, -1 to 1 each: the keys, or
    /// the pad's left stick if it leans further.
    pub fn walk(&self, input: &Input) -> (f32, f32) {
        let key = |plus, minus| {
            f32::from(u8::from(input.held(self.of(plus))))
                - f32::from(u8::from(input.held(self.of(minus))))
        };
        let (mut fwd, mut side) = (
            key(Action::Forward, Action::Back),
            key(Action::Right, Action::Left),
        );
        for p in &input.pads {
            if p.left[1].abs() > fwd.abs() {
                fwd = p.left[1];
            }
            if p.left[0].abs() > side.abs() {
                side = p.left[0];
            }
        }
        (fwd, side)
    }

    /// The pad's right stick, as a turn (right) and a tilt (up), -1 to 1.
    pub fn look(input: &Input) -> (f32, f32) {
        input.pads.iter().fold((0.0f32, 0.0f32), |(x, y), p| {
            (x + p.right[0], y + p.right[1])
        })
    }

    /// Start on a pad: pause.
    pub fn pad_pause(input: &Input) -> bool {
        input
            .pads
            .iter()
            .any(|p| input.pressed(Button::Pad(p.id, gilrs::Button::Start)))
    }

    /// As kept between runs: an action's name and its key's, a line each.
    pub fn text(&self) -> String {
        Action::ALL
            .iter()
            .filter_map(|a| Some(format!("bind {} = {}\n", a.name(), kept(self.of(*a))?)))
            .collect()
    }

    /// Reads one kept line (others are left alone).
    pub fn read(&mut self, line: &str) {
        let Some((action, key)) = line.strip_prefix("bind ").and_then(|l| l.split_once(" = "))
        else {
            return;
        };
        if let (Some(a), Some(b)) = (
            Action::ALL.into_iter().find(|a| a.name() == action),
            named(key.trim()),
        ) {
            self.set(a, b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key given to another action swaps with it, so none is left
    /// unbound and none shared; Escape is refused; what is kept reads back.
    #[test]
    fn a_rebind_swaps_and_is_kept() {
        let mut b = Binds::default();
        assert!(b.set(Action::Jump, Button::Key(KeyCode::KeyW)));
        assert_eq!(b.of(Action::Jump), Button::Key(KeyCode::KeyW));
        assert_eq!(b.of(Action::Forward), Button::Key(KeyCode::Space));
        assert!(!b.set(Action::Duck, Button::Key(KeyCode::Escape)));
        assert!(b.set(Action::Zoom, Button::Mouse(MouseButton::Middle)));
        for (i, x) in Action::ALL.iter().enumerate() {
            for y in Action::ALL.iter().skip(i + 1) {
                assert_ne!(b.of(*x), b.of(*y), "{x:?} and {y:?} share a key");
            }
        }
        let mut read = Binds::default();
        for line in b.text().lines() {
            read.read(line);
        }
        assert_eq!(read, b);
    }
}
