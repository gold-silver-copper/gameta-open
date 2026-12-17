//! Keys by name: the one table between a [`KeyCode`] and the name a script,
//! a settings file or a test writes it by (the code's own name: `KeyW`,
//! `Digit1`, `ShiftLeft`, `F5`), and the label a player reads on a menu
//! (`W`, `1`, `Left Shift`, `F5`).

use winit::keyboard::{Key, KeyCode, NamedKey, NativeKey};

macro_rules! table {
    ($($key:ident)*) => {
        /// Every key with a name, by its code's name.
        const KEYS: &[(KeyCode, &str)] = &[$((KeyCode::$key, stringify!($key))),*];
    };
}

table! {
    KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM
    KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ
    Digit0 Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9
    F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12
    F13 F14 F15 F16 F17 F18 F19 F20 F21 F22 F23 F24
    Space Enter Escape Tab Backspace Delete Insert Home End PageUp PageDown
    ArrowUp ArrowDown ArrowLeft ArrowRight
    ShiftLeft ShiftRight ControlLeft ControlRight AltLeft AltRight SuperLeft SuperRight
    CapsLock NumLock ScrollLock PrintScreen Pause ContextMenu
    Minus Equal BracketLeft BracketRight Backslash Semicolon Quote Comma Period Slash Backquote
    IntlBackslash
    Numpad0 Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 Numpad8 Numpad9
    NumpadAdd NumpadSubtract NumpadMultiply NumpadDivide NumpadDecimal NumpadEnter
}

/// The key named `name` (its code's name, exactly: `KeyW`, not `w`).
pub fn by_name(name: &str) -> Option<KeyCode> {
    KEYS.iter().find(|(_, n)| *n == name).map(|(k, _)| *k)
}

/// The name of `key` that [`by_name`] reads back; `None` for a key the
/// table does not name.
pub fn name(key: KeyCode) -> Option<&'static str> {
    KEYS.iter().find(|(k, _)| *k == key).map(|(_, n)| *n)
}

/// `key` as a player reads it on a menu: the name without `Key` or
/// `Digit`, a side first (`Left Shift`, `Right Ctrl`), `Esc` for Escape.
/// A key the table does not name is written as winit names it.
pub fn label(key: KeyCode) -> String {
    let Some(name) = name(key) else {
        return format!("{key:?}");
    };
    if name == "Escape" {
        return "Esc".to_owned();
    }
    for (end, side) in [("Left", "Left "), ("Right", "Right ")] {
        if let Some(base) = name
            .strip_suffix(end)
            .filter(|b| !b.is_empty() && *b != "Arrow")
        {
            let base = if base == "Control" { "Ctrl" } else { base };
            return format!("{side}{base}");
        }
    }
    for prefix in ["Key", "Digit"] {
        if let Some(rest) = name.strip_prefix(prefix).filter(|r| r.len() == 1) {
            return rest.to_owned();
        }
    }
    name.to_owned()
}

/// What `key` types on a US keyboard, for a scripted press (a window hears
/// it from the system): a named key (Enter, an arrow, F5), a letter (a
/// capital with `shift`), a digit, or one of the marks beside the letters
/// (`-`, `=`, `[`, `]`, `,`, `.` and the like; with `shift`, what is over
/// each). Any other key types nothing a script can count on, and is
/// unidentified.
pub fn logical(key: KeyCode, shift: bool) -> Key {
    let named = match key {
        KeyCode::Space => NamedKey::Space,
        KeyCode::Enter | KeyCode::NumpadEnter => NamedKey::Enter,
        KeyCode::Escape => NamedKey::Escape,
        KeyCode::Tab => NamedKey::Tab,
        KeyCode::Backspace => NamedKey::Backspace,
        KeyCode::Delete => NamedKey::Delete,
        KeyCode::Insert => NamedKey::Insert,
        KeyCode::Home => NamedKey::Home,
        KeyCode::End => NamedKey::End,
        KeyCode::PageUp => NamedKey::PageUp,
        KeyCode::PageDown => NamedKey::PageDown,
        KeyCode::ArrowUp => NamedKey::ArrowUp,
        KeyCode::ArrowDown => NamedKey::ArrowDown,
        KeyCode::ArrowLeft => NamedKey::ArrowLeft,
        KeyCode::ArrowRight => NamedKey::ArrowRight,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => NamedKey::Shift,
        KeyCode::ControlLeft | KeyCode::ControlRight => NamedKey::Control,
        KeyCode::AltLeft | KeyCode::AltRight => NamedKey::Alt,
        KeyCode::SuperLeft | KeyCode::SuperRight => NamedKey::Super,
        KeyCode::F1 => NamedKey::F1,
        KeyCode::F2 => NamedKey::F2,
        KeyCode::F3 => NamedKey::F3,
        KeyCode::F4 => NamedKey::F4,
        KeyCode::F5 => NamedKey::F5,
        KeyCode::F6 => NamedKey::F6,
        KeyCode::F7 => NamedKey::F7,
        KeyCode::F8 => NamedKey::F8,
        KeyCode::F9 => NamedKey::F9,
        KeyCode::F10 => NamedKey::F10,
        KeyCode::F11 => NamedKey::F11,
        KeyCode::F12 => NamedKey::F12,
        _ => {
            let typed = name(key).and_then(|n| {
                let c = n.strip_prefix("Key").or_else(|| n.strip_prefix("Digit"))?;
                (c.len() == 1).then_some(c)
            });
            // The marks beside the letters, plain and with Shift.
            let mark = match key {
                KeyCode::Minus => Some(("-", "_")),
                KeyCode::Equal => Some(("=", "+")),
                KeyCode::BracketLeft => Some(("[", "{")),
                KeyCode::BracketRight => Some(("]", "}")),
                KeyCode::Backslash => Some(("\\", "|")),
                KeyCode::Semicolon => Some((";", ":")),
                KeyCode::Quote => Some(("'", "\"")),
                KeyCode::Comma => Some((",", "<")),
                KeyCode::Period => Some((".", ">")),
                KeyCode::Slash => Some(("/", "?")),
                KeyCode::Backquote => Some(("`", "~")),
                _ => None,
            };
            return match (typed, mark) {
                (Some(c), _) if shift => Key::Character(c.into()),
                (Some(c), _) => Key::Character(c.to_ascii_lowercase().into()),
                (None, Some((_, shifted))) if shift => Key::Character(shifted.into()),
                (None, Some((plain, _))) => Key::Character(plain.into()),
                (None, None) => Key::Unidentified(NativeKey::Unidentified),
            };
        }
    };
    Key::Named(named)
}
