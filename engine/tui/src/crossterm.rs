//! crossterm's event types for a browser, which crossterm does not compile
//! for: the names, variants and fields its 0.29 has, as far as
//! [`Tui::events`](crate::Tui::events) makes them.

pub mod event {
    use std::ops::BitOr;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub enum Event {
        FocusGained,
        FocusLost,
        Key(KeyEvent),
        Mouse(MouseEvent),
        Resize(u16, u16),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct KeyEvent {
        pub code: KeyCode,
        pub modifiers: KeyModifiers,
        pub kind: KeyEventKind,
    }

    impl KeyEvent {
        pub const fn new_with_kind(
            code: KeyCode,
            modifiers: KeyModifiers,
            kind: KeyEventKind,
        ) -> KeyEvent {
            KeyEvent {
                code,
                modifiers,
                kind,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum KeyEventKind {
        Press,
        Repeat,
        Release,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum KeyCode {
        Backspace,
        Enter,
        Left,
        Right,
        Up,
        Down,
        Home,
        End,
        PageUp,
        PageDown,
        Tab,
        BackTab,
        Delete,
        Insert,
        F(u8),
        Char(char),
        Esc,
    }

    /// The modifiers held: a set, as crossterm's.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct KeyModifiers(u8);

    impl KeyModifiers {
        pub const NONE: KeyModifiers = KeyModifiers(0);
        pub const SHIFT: KeyModifiers = KeyModifiers(1);
        pub const CONTROL: KeyModifiers = KeyModifiers(2);
        pub const ALT: KeyModifiers = KeyModifiers(4);
        pub const SUPER: KeyModifiers = KeyModifiers(8);

        pub const fn contains(self, other: KeyModifiers) -> bool {
            self.0 & other.0 == other.0
        }

        /// Puts `other` in the set when `on`, else takes it out.
        pub fn set(&mut self, other: KeyModifiers, on: bool) {
            if on {
                self.0 |= other.0;
            } else {
                self.0 &= !other.0;
            }
        }
    }

    impl BitOr for KeyModifiers {
        type Output = KeyModifiers;
        fn bitor(self, other: KeyModifiers) -> KeyModifiers {
            KeyModifiers(self.0 | other.0)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct MouseEvent {
        pub kind: MouseEventKind,
        pub column: u16,
        pub row: u16,
        pub modifiers: KeyModifiers,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum MouseEventKind {
        Down(MouseButton),
        Up(MouseButton),
        Drag(MouseButton),
        Moved,
        ScrollDown,
        ScrollUp,
        ScrollLeft,
        ScrollRight,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum MouseButton {
        Left,
        Right,
        Middle,
    }
}
