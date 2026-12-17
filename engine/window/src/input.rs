//! What the player did: keys, mouse buttons and pad buttons in one
//! held/pressed set, the cursor, mouse motion in two fields (`look`: raw,
//! only while the pointer is held; `cursor_delta`: a free cursor's), the
//! wheel, typed text and logical keys with repeats, and each pad's sticks.
//!
//! The loop keeps two of these (see [`crate::Game`]): one a frame reads and
//! one the fixed steps read. Held state is the same in both; the one-shots
//! (presses, motion, wheel, typing) are dropped from each when its reader has
//! seen them ([`Input::seen`]).

use std::collections::HashSet;
use winit::event::MouseButton;
use winit::keyboard::{Key, KeyCode, PhysicalKey};

/// A pad, by the id it keeps while connected.
#[cfg(feature = "pads")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PadId(pub usize);

/// Anything that is held down and let go.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Button {
    /// A key where it sits on the keyboard, whatever the layout.
    Key(KeyCode),
    Mouse(MouseButton),
    #[cfg(feature = "pads")]
    Pad(PadId, gilrs::Button),
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub logo: bool,
}

/// What a key did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stroke {
    Down,
    /// Held long enough to repeat.
    Repeat,
    Up,
}

/// One key going down, repeating or coming up.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyStroke {
    /// The key by what it means on the player's layout.
    pub key: Key,
    pub stroke: Stroke,
    /// What it typed, if anything (none coming up; composed characters
    /// arrive whole with the key that completes them).
    pub text: String,
    /// The modifiers held at that moment.
    pub mods: Mods,
}

/// A mouse button going down or up, and where the cursor was then.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Click {
    pub button: MouseButton,
    pub down: bool,
    /// Physical pixels from the top left; `None` with no cursor over the window.
    pub at: Option<[f32; 2]>,
    /// The modifiers held at that moment.
    pub mods: Mods,
}

/// How the pointer is held (D17 in the engine plan).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Capture {
    /// The pointer stays put and hidden; motion is raw (mouse look).
    Locked,
    /// The pointer is hidden and kept inside the window; the cursor
    /// position still moves (a game that draws its own cursor). X11 can't
    /// lock, so `Locked` becomes this there.
    Confined,
    #[default]
    Off,
}

/// One pad's analog state, with the dead zone applied.
#[cfg(feature = "pads")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub id: PadId,
    /// Sticks, -1..1; up is positive y.
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// Left and right analog triggers, 0..1.
    pub triggers: [f32; 2],
}

/// Stick travel under this reads 0.
pub const DEAD_ZONE: f32 = 0.15;

#[derive(Clone, Default, Debug)]
pub struct Input {
    held: HashSet<Button>,
    pressed: Vec<Button>,
    /// Logical keys pressed, auto-repeats included, in order (text editing,
    /// menus that step while an arrow is held).
    pub typed: Vec<Key>,
    /// Text typed, as typed, repeats included.
    pub text: String,
    /// Every key going down, repeating and coming up since last seen, in
    /// order, each with the text it typed: for a reader that wants keys as a
    /// terminal reports them. (`typed` and `text` are its downs and repeats.)
    pub strokes: Vec<KeyStroke>,
    /// Every mouse button going down and up since last seen, in order, each
    /// where the cursor was at that moment (a press made on one spot and
    /// read after the cursor moved on is still on that spot).
    pub clicks: Vec<Click>,
    /// The cursor over the window, physical pixels from the top left.
    pub cursor: Option<[f32; 2]>,
    /// Raw device motion since last seen, only while the game holds the
    /// pointer (`Capture::Locked` or `Confined`): what turns a view. A free
    /// cursor crossing the window never adds to it.
    pub look: [f32; 2],
    /// The free cursor's motion over the window since last seen, physical
    /// pixels (none while the pointer is held): what moves a hover.
    pub cursor_delta: [f32; 2],
    /// Wheel since last seen, in lines (a touchpad's pixels / 40); positive is up/away.
    pub wheel: [f32; 2],
    pub mods: Mods,
    pub focused: bool,
    pub captured: Capture,
    /// The window's inner size in physical pixels, and its scale factor.
    pub size: [u32; 2],
    pub scale: f64,
    #[cfg(feature = "pads")]
    pub pads: Vec<Pad>,
}

impl Input {
    pub fn held(&self, b: Button) -> bool {
        self.held.contains(&b)
    }

    pub fn key(&self, k: KeyCode) -> bool {
        self.held(Button::Key(k))
    }

    /// Everything held now.
    pub fn held_all(&self) -> impl Iterator<Item = &Button> {
        self.held.iter()
    }

    /// Went down since last seen. Key repeat never counts.
    pub fn pressed(&self, b: Button) -> bool {
        self.pressed.contains(&b)
    }

    pub fn key_pressed(&self, k: KeyCode) -> bool {
        self.pressed(Button::Key(k))
    }

    /// Every press since last seen, in order.
    pub fn pressed_all(&self) -> &[Button] {
        &self.pressed
    }

    /// 1, -1 or 0 from two keys.
    pub fn axis(&self, plus: KeyCode, minus: KeyCode) -> f32 {
        f32::from(u8::from(self.key(plus))) - f32::from(u8::from(self.key(minus)))
    }

    /// Whether `b` was pressed; the press is then used up, so nothing read
    /// after this sees it (a menu page, or a frame keeping a press from the steps).
    pub fn take(&mut self, b: Button) -> bool {
        let had = self.pressed.contains(&b);
        self.pressed.retain(|p| *p != b);
        had
    }

    /// `b` went down. A button already held (key repeat) is not pressed again.
    pub fn press(&mut self, b: Button) {
        if self.held.insert(b) {
            self.pressed.push(b);
            self.click(b, true);
        }
    }

    fn click(&mut self, b: Button, down: bool) {
        if let Button::Mouse(button) = b {
            self.clicks.push(Click {
                button,
                down,
                at: self.cursor,
                mods: self.mods,
            });
        }
    }

    /// `b` came up. A press not yet seen stays: a tap is never lost.
    pub fn release(&mut self, b: Button) {
        if self.held.remove(&b) {
            self.click(b, false);
        }
    }

    /// The pointer moved to `at` (physical pixels). Over a `free` pointer the
    /// move is [`Input::cursor_delta`]; a held pointer reports raw motion
    /// instead ([`Input::raw_motion`]). The window and scripted runs both
    /// come here.
    pub fn moved_to(&mut self, at: [f32; 2], free: bool) {
        if let (Some(was), true) = (self.cursor, free) {
            self.cursor_delta[0] += at[0] - was[0];
            self.cursor_delta[1] += at[1] - was[1];
        }
        self.cursor = Some(at);
    }

    /// Raw device motion ([`Input::look`]); the caller counts it only while
    /// the pointer is held.
    pub fn raw_motion(&mut self, [dx, dy]: [f32; 2]) {
        self.look[0] += dx;
        self.look[1] += dy;
    }

    /// Lets go of everything (focus lost: releases elsewhere never arrive).
    pub fn release_all(&mut self) {
        self.held.clear();
        self.pressed.clear();
    }

    /// A key event as the window reports it: `code` drives held/pressed
    /// (a repeat never presses), `logical` and `text` go to the queues that
    /// keep repeats. A `synthetic` press (one the system makes up for a key
    /// it finds held as focus comes back) is dropped: the player pressed
    /// nothing.
    pub fn key_event(
        &mut self,
        code: PhysicalKey,
        logical: &Key,
        text: Option<&str>,
        down: bool,
        repeat: bool,
        synthetic: bool,
    ) {
        if synthetic && down {
            return;
        }
        if let (PhysicalKey::Code(code), false) = (code, repeat) {
            if down {
                self.press(Button::Key(code));
            } else {
                self.release(Button::Key(code));
            }
        }
        let typed: String = (text.filter(|_| down).into_iter())
            .flat_map(str::chars)
            .filter(|c| !c.is_control())
            .collect();
        if down {
            self.typed.push(logical.clone());
            self.text.push_str(&typed);
        }
        self.strokes.push(KeyStroke {
            key: logical.clone(),
            stroke: match (down, repeat) {
                (true, true) => Stroke::Repeat,
                (true, false) => Stroke::Down,
                (false, _) => Stroke::Up,
            },
            text: typed,
            mods: self.mods,
        });
    }

    /// The pads connected now. A pad gone from the list lets go of its buttons.
    #[cfg(feature = "pads")]
    pub fn set_pads(&mut self, pads: Vec<Pad>) {
        let gone: Vec<PadId> = self
            .pads
            .iter()
            .map(|p| p.id)
            .filter(|id| !pads.iter().any(|p| p.id == *id))
            .collect();
        for id in gone {
            self.disconnect(id);
        }
        self.pads = pads;
    }

    /// Pad `id` went away: its buttons are let go and its sticks forgotten.
    #[cfg(feature = "pads")]
    pub fn disconnect(&mut self, id: PadId) {
        let ours = |b: &Button| matches!(b, Button::Pad(p, _) if *p == id);
        self.held.retain(|b| !ours(b));
        self.pressed.retain(|b| !ours(b));
        self.pads.retain(|p| p.id != id);
    }

    /// Its reader saw this input: drops the one-shots, keeps what is held.
    pub fn seen(&mut self) {
        self.pressed.clear();
        self.typed.clear();
        self.text.clear();
        self.strokes.clear();
        self.clicks.clear();
        self.look = [0.0; 2];
        self.cursor_delta = [0.0; 2];
        self.wheel = [0.0; 2];
    }
}

/// Stick travel under `zone` reads 0; the rest is stretched back to 0..1.
pub fn deadzone(v: f32, zone: f32) -> f32 {
    if v.abs() < zone {
        0.0
    } else {
        (v - zone * v.signum()) / (1.0 - zone)
    }
}
