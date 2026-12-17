//! The player's keys and mouse, to the `Intent` a bot's mind writes too,
//! and to the pages' choices. What each action is bound to is the one
//! table in `bindings`. The window keeps what is held and pressed
//! (`window::Input`): a press is kept until a step (or the page) has read
//! it, so a tap between two steps is never lost.

use glam::Vec2;
use gunfight_sim::{Act, Intent, Pace, Stance};

use crate::bindings::{self, Action, Binding, Button, Section, TABLE};

/// The window's input read through the bindings.
pub struct Input<'a>(pub &'a mut window::Input);

/// The window's name for `button`.
pub fn raw(button: Button) -> window::Button {
    match button {
        Button::Key(k) => window::Button::Key(k),
        Button::Mouse(m) => window::Button::Mouse(m),
    }
}

impl Input<'_> {
    /// The cursor over the window (its pixels from the top left), while it
    /// is over it.
    pub fn cursor(&self) -> Option<Vec2> {
        self.0.cursor.map(Vec2::from)
    }

    /// Whether `binding`'s modifier is held, and no other binding of its
    /// button in `layer` names a modifier that is (Shift+R takes the press
    /// from R).
    fn chord(&self, binding: Binding, layer: Section) -> bool {
        let down = |m: bindings::Modifier| m.keys().iter().any(|k| self.0.key(*k));
        match binding.with {
            Some(m) => down(m),
            None => !TABLE.iter().any(|(_, b, _, s)| {
                b.button == binding.button && on_layer(*s, layer) && b.with.is_some_and(down)
            }),
        }
    }

    /// Whether `action`'s binding is held down now.
    pub fn down(&self, action: Action) -> bool {
        self.held(action)
    }

    fn held(&self, action: Action) -> bool {
        bindings::of(action).is_some_and(|(b, s)| self.0.held(raw(b.button)) && self.chord(b, s))
    }

    /// Whether `action` was pressed since the presses were last read.
    pub fn pressed(&self, action: Action) -> bool {
        bindings::of(action).is_some_and(|(b, s)| self.0.pressed(raw(b.button)) && self.chord(b, s))
    }

    /// Whether `action` was pressed, the press then used up (a page's
    /// choice, read once, whether or not a step follows).
    pub fn take(&mut self, action: Action) -> bool {
        let pressed = self.pressed(action);
        if let Some((b, _)) = bindings::of(action).filter(|_| pressed) {
            self.0.take(raw(b.button));
        }
        pressed
    }

    /// The player's intent for the next step, aiming at `aim` (the
    /// cursor's point on the map, none off the window: the last aim kept).
    pub fn intent(&self, last: &Intent, aim: Option<Vec2>) -> Intent {
        let axis = |plus, minus| {
            f32::from(u8::from(self.held(plus))) - f32::from(u8::from(self.held(minus)))
        };
        let walk = Vec2::new(
            axis(Action::Right, Action::Left),
            axis(Action::Up, Action::Down),
        );
        let pace = if self.held(Action::Run) {
            Pace::Run
        } else if self.held(Action::Creep) {
            Pace::Creep
        } else {
            Pace::Walk
        };
        Intent {
            walk: walk.normalize_or_zero(),
            aim: aim.unwrap_or(last.aim),
            // C crouches and stands again.
            stance: match (self.pressed(Action::Crouch), last.stance) {
                (true, Stance::Stand) => Stance::Crouch,
                (true, _) => Stance::Stand,
                (false, stance) => stance,
            },
            // The height under the cursor is the world's to say (`play`).
            aim_z: None,
            pace,
            // A click shorter than a step still pulls the trigger once.
            trigger: self.held(Action::Fire) || self.pressed(Action::Fire),
            lean: axis(Action::LeanRight, Action::LeanLeft),
            vault: self.pressed(Action::Vault),
            use_held: bindings::SLOTS
                .iter()
                .any(|(a, slot)| *slot >= 4 && self.held(*a)),
            act: self.act(),
        }
    }

    /// The one thing for the hands pressed since the last step, if any.
    fn act(&self) -> Option<Act> {
        let acts = [
            (Action::Throw, Act::Throw),
            (Action::Melee, Act::Melee),
            (Action::Kick, Act::Kick),
            (Action::EmergencyReload, Act::Reload { emergency: true }),
            (Action::Reload, Act::Reload { emergency: false }),
            (Action::Rack, Act::Rack),
            (Action::FireMode, Act::FireMode),
            (Action::Torch, Act::Torch),
            (Action::PutAway, Act::PutAway),
            (Action::Interact, Act::Interact),
        ];
        let slots = bindings::SLOTS
            .iter()
            .map(|&(a, slot)| (a, Act::Slot(slot)));
        acts.into_iter()
            .chain(slots)
            .find(|(a, _)| self.pressed(*a))
            .map(|(_, act)| act)
    }
}

/// Whether a binding of section `s` acts on `layer`: a page's keys only on
/// pages, the inventory's only in it, the fight's only in the fight, the
/// screen's everywhere.
fn on_layer(s: Section, layer: Section) -> bool {
    match (s, layer) {
        (Section::Screen, _) | (_, Section::Screen) => true,
        (Section::Page, l) => l == Section::Page,
        (Section::Inventory, l) => l == Section::Inventory,
        (_, l) => l != Section::Page && l != Section::Inventory,
    }
}
