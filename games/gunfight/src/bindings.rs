//! What each action is bound to: one table (`TABLE`), read by the input
//! (what a key does), the controls card (what to press) and the pages (the
//! keys they name). A binding is a key or a mouse button (winit's physical
//! key codes, so W A S D sit where they do on any layout), with Shift
//! held or none. A press with a modifier held goes to the binding
//! that names it (Shift+R, the emergency reload) before the one that names
//! none (R).

use window::{KeyCode, MouseButton};

/// A key or a mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    Key(KeyCode),
    Mouse(MouseButton),
}

/// A modifier held with a binding's button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Shift,
}

impl Modifier {
    /// The keys that hold it.
    pub fn keys(self) -> [KeyCode; 2] {
        match self {
            Self::Shift => [KeyCode::ShiftLeft, KeyCode::ShiftRight],
        }
    }
}

/// A button, with a modifier held or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub button: Button,
    pub with: Option<Modifier>,
}

const fn key(key: KeyCode) -> Binding {
    Binding {
        button: Button::Key(key),
        with: None,
    }
}

const fn mouse(button: MouseButton) -> Binding {
    Binding {
        button: Button::Mouse(button),
        with: None,
    }
}

const fn shift(key: KeyCode) -> Binding {
    Binding {
        button: Button::Key(key),
        with: Some(Modifier::Shift),
    }
}

/// Where an action is listed on the controls card, and when it acts: in
/// the fight, in the inventory (where the mouse and R are its own), or on a
/// page (paused, dead, cleared), where the fight's keys do nothing and a
/// page's own keys may reuse them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Move,
    Fight,
    Hands,
    Inventory,
    Screen,
    Page,
}

/// Everything a binding can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Run,
    Creep,
    Crouch,
    LeanLeft,
    LeanRight,
    Vault,
    Fire,
    Reload,
    EmergencyReload,
    Rack,
    FireMode,
    Kick,
    Throw,
    Melee,
    Torch,
    Slot1,
    Slot2,
    Slot3,
    Quick4,
    Quick5,
    Quick6,
    Quick7,
    Quick8,
    Quick9,
    Quick0,
    PutAway,
    Interact,
    Drink,
    Eat,
    Rest,
    Map,
    Inventory,
    Drag,
    Take,
    Turn,
    Unload,
    Split,
    Pause,
    Controls,
    Journal,
    Earlier,
    Later,
    Again,
    NewSeed,
    Menu,
    SaveMenu,
    Discard,
    Quit,
}

/// Every action: what it is bound to, what the card calls it, its section.
pub const TABLE: [(Action, Binding, &str, Section); 52] = {
    use {Action as A, KeyCode as K, Section as S};
    [
        (A::Up, key(K::KeyW), "move up", S::Move),
        (A::Down, key(K::KeyS), "move down", S::Move),
        (A::Left, key(K::KeyA), "move left", S::Move),
        (A::Right, key(K::KeyD), "move right", S::Move),
        (A::Run, key(K::ShiftLeft), "run", S::Move),
        (A::Creep, key(K::ControlLeft), "creep", S::Move),
        (A::Crouch, key(K::KeyC), "crouch", S::Move),
        (A::LeanLeft, key(K::KeyQ), "lean left", S::Move),
        (A::LeanRight, key(K::KeyE), "lean right", S::Move),
        (A::Vault, key(K::Space), "vault", S::Move),
        (A::Fire, mouse(MouseButton::Left), "fire", S::Fight),
        (A::Reload, key(K::KeyR), "reload", S::Fight),
        (
            A::EmergencyReload,
            shift(K::KeyR),
            "emergency reload",
            S::Fight,
        ),
        (A::Rack, key(K::KeyX), "rack", S::Fight),
        (A::FireMode, key(K::KeyV), "fire mode", S::Fight),
        (A::Throw, key(K::KeyT), "throw held item", S::Fight),
        (A::Melee, key(K::KeyG), "swing / shove", S::Fight),
        (A::Kick, key(K::KeyB), "kick", S::Fight),
        (A::Torch, key(K::KeyZ), "torch", S::Fight),
        (A::Slot1, key(K::Digit1), "weapon slot 1", S::Hands),
        (A::Slot2, key(K::Digit2), "weapon slot 2", S::Hands),
        (A::Slot3, key(K::Digit3), "weapon slot 3", S::Hands),
        (A::Quick4, key(K::Digit4), "quick slot 4", S::Hands),
        (A::Quick5, key(K::Digit5), "quick slot 5", S::Hands),
        (A::Quick6, key(K::Digit6), "quick slot 6", S::Hands),
        (A::Quick7, key(K::Digit7), "quick slot 7", S::Hands),
        (A::Quick8, key(K::Digit8), "quick slot 8", S::Hands),
        (A::Quick9, key(K::Digit9), "quick slot 9", S::Hands),
        (A::Quick0, key(K::Digit0), "quick slot 0", S::Hands),
        (A::PutAway, key(K::KeyH), "put away", S::Hands),
        (A::Interact, key(K::KeyF), "door, pick up", S::Hands),
        (A::Drink, key(K::KeyJ), "drink", S::Hands),
        (A::Eat, key(K::KeyK), "eat", S::Hands),
        (A::Rest, key(K::KeyL), "sleep / wake", S::Hands),
        (A::Map, key(K::KeyM), "paper map", S::Hands),
        (A::Inventory, key(K::Tab), "inventory", S::Hands),
        (
            A::Drag,
            mouse(MouseButton::Left),
            "drag an item",
            S::Inventory,
        ),
        (
            A::Take,
            mouse(MouseButton::Right),
            "take it, or let it fall",
            S::Inventory,
        ),
        (A::Turn, key(K::KeyR), "turn what is dragged", S::Inventory),
        (A::Unload, key(K::KeyX), "unload a magazine", S::Inventory),
        (A::Split, key(K::KeyZ), "split a heap", S::Inventory),
        (A::Pause, key(K::Escape), "pause, resume", S::Screen),
        (A::Controls, key(K::F1), "controls", S::Screen),
        (A::Journal, key(K::KeyI), "field journal", S::Screen),
        (A::Earlier, key(K::KeyA), "earlier page", S::Page),
        (A::Later, key(K::KeyD), "later page", S::Page),
        (A::Again, key(K::KeyR), "again, same seed", S::Page),
        (A::NewSeed, key(K::KeyN), "again, new seed", S::Page),
        (A::Menu, key(K::KeyM), "return to title", S::Page),
        (A::SaveMenu, key(K::KeyP), "save and return", S::Page),
        (
            A::Discard,
            key(K::Delete),
            "discard unsaved changes and quit",
            S::Page,
        ),
        (A::Quit, key(K::KeyQ), "quit", S::Page),
    ]
};

/// The slots' actions and the slot each picks (`gunfight_sim::Act::Slot`).
pub const SLOTS: [(Action, u8); 10] = [
    (Action::Slot1, 1),
    (Action::Slot2, 2),
    (Action::Slot3, 3),
    (Action::Quick4, 4),
    (Action::Quick5, 5),
    (Action::Quick6, 6),
    (Action::Quick7, 7),
    (Action::Quick8, 8),
    (Action::Quick9, 9),
    (Action::Quick0, 10),
];

/// What `action` is bound to.
pub fn of(action: Action) -> Option<(Binding, Section)> {
    TABLE
        .iter()
        .find(|(a, ..)| *a == action)
        .map(|&(_, b, _, s)| (b, s))
}

/// The binding of `action` as a player reads it ("Shift+R", "W", "Left
/// mouse").
pub fn shown(action: Action) -> String {
    of(action).map_or_else(String::new, |(b, _)| name(b))
}

/// A binding as a player reads it.
pub fn name(binding: Binding) -> String {
    let with = binding.with.map_or_else(String::new, |m| format!("{m:?}+"));
    let button = match binding.button {
        Button::Key(key) => window::keys::label(key),
        Button::Mouse(MouseButton::Other(n)) => format!("Mouse {n}"),
        Button::Mouse(button) => format!("{button:?} mouse"),
    };
    format!("{with}{button}")
}
