//! One palette for the apps drawn in the flat look ([`crate::flat`]):
//! every colour on such an app's screen is one of these roles, and a role
//! means one thing wherever it is seen, in every one of the apps. A role
//! is used in cells ([`Role::cell`]) and in what is drawn in pixels
//! ([`Role::ink`]).
//!
//! Nothing is told by colour alone: a word or a mark goes with it (a muted
//! track says "mute", a selected row has its mark, a clipping meter is full).

use crate::Theme;
use ratatui::style::Color;

/// A colour by what it means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Role(u32);

impl Role {
    /// The role as a cell's colour.
    pub const fn cell(self) -> Color {
        let [_, r, g, b] = self.0.to_be_bytes();
        Color::Rgb(r, g, b)
    }

    /// The role as a colour of what is drawn in pixels.
    pub const fn ink(self) -> gpu::Color {
        gpu::rgb(self.0)
    }
}

// Surfaces: steps of one dark colour. The window itself, a pane on it, the
// focused pane (a step lighter), and what is raised over the screen (a
// dialog, a menu).
pub const BASE: Role = Role(0x0B0D12);
pub const SURFACE: Role = Role(0x12151D);
pub const FOCUSED: Role = Role(0x1A1F2B);
pub const RAISED: Role = Role(0x222837);
/// A well in a surface: a fader's track, a meter with no sound, the piano
/// roll's grid.
pub const WELL: Role = Role(0x0E1117);
/// A line of a grid drawn in pixels (a bar's, a beat's): content, not a
/// frame.
pub const GRID: Role = Role(0x2A3140);

// A button: a filled run of cells. Its states are tones of one colour.
pub const BUTTON: Role = Role(0x262D3D);
pub const BUTTON_HOVERED: Role = Role(0x303950);
pub const BUTTON_PRESSED: Role = Role(0x3D4866);
pub const BUTTON_DISABLED: Role = Role(0x181C26);

// Text: what is read, what explains, and what cannot be used now.
pub const TEXT: Role = Role(0xC8CEDA);
pub const BRIGHT: Role = Role(0xE6EAF2);
pub const MUTED: Role = Role(0x8A93A6);
pub const DISABLED: Role = Role(0x4A5468);

/// What has the keyboard, and what is selected in it: the focused pane's
/// title, the cursor's row and mark, the selected section and note, the
/// choice as it is in a list. Nothing else is this colour.
pub const ACCENT: Role = Role(0xD6A84C);
/// A key to press: the letter on a button, in the status line, in the key
/// menu, and a hint's code. Quiet: it is everywhere.
pub const KEY: Role = Role(0x9FB3D6);
/// A toggle that is on (the loop, the list a button opened, how the app
/// starts): the button filled light, its words dark.
pub const ON: Role = Role(0xDCE2EE);
/// Sound now: the transport playing, a meter's level, a note that sounds,
/// a name that is auditioned.
pub const LIVE: Role = Role(0x7FB77E);
/// A meter near full.
pub const HOT: Role = Role(0xF2A03A);
/// Past the limit, or destroying: a clipping meter, delete and its
/// question, a file that cannot be read.
pub const DANGER: Role = Role(0xD9655B);
/// Changes that are in no file: the song's state beside its name, said in
/// words too ("not saved yet", "unsaved changes").
pub const UNSAVED: Role = Role(0x38C6F4);
/// A muted track's button, and a soloed track's: neither is a track's
/// colour, nor the accent's, nor a toggle's, nor a meter's green.
/// (Magenta and yellow. The meter's amber is seen only in a meter's well,
/// and the sky blue of unsaved only on the words that say it.)
pub const MUTE: Role = Role(0xD45AD8);
pub const SOLO: Role = Role(0xF2E24A);
/// The playhead.
pub const PLAYHEAD: Role = Role(0xE6EAF2);

/// The colours of the things an app tells apart by colour wherever they
/// appear (a song's tracks: each one's name, its fader, its notes), in
/// the order the app has them; and, taken in that order, the stops of
/// the ramp a thing's colour is read off by a measure ([`ramp`]).
pub const TRACKS: [Role; 5] = [
    Role(0xC9966B),
    Role(0xC97F9B),
    Role(0x7F9BC9),
    Role(0x9B8BD0),
    Role(0x6FBFB0),
];

/// The colour `at` along the track colours ([`TRACKS`], taken in their
/// order as a ramp): the first at 0 and under, the last at 1 and over,
/// and between two of them in proportion. What an app that tells its
/// tracks apart by a measure (how high one lies) colours them with.
pub fn ramp(at: f32) -> Role {
    let last = TRACKS.len().saturating_sub(1);
    // (Not a number: the ramp's start.)
    let at = if at.is_nan() { 0.0 } else { at.clamp(0.0, 1.0) };
    let at = at * last as f32;
    let under = (at.floor() as usize).min(last);
    let stop = |k: usize| TRACKS.get(k).map_or([0; 4], |role| role.0.to_be_bytes());
    let part = at - under as f32;
    let mut mixed = stop(under);
    for (from, to) in mixed.iter_mut().zip(stop((under + 1).min(last))) {
        let (a, b) = (f32::from(*from), f32::from(to));
        *from = (a + (b - a) * part).round() as u8;
    }
    Role(u32::from_be_bytes(mixed))
}

/// The veil over a screen that has something raised over it: see-through,
/// so what is drawn in pixels under the text is dimmed too.
pub const VEIL: Color = Color::Indexed(16);

/// The roles as the window's theme: its own background, its text, and the
/// veil.
pub fn theme() -> Theme {
    let mut theme = Theme {
        foreground: TEXT.ink(),
        background: BASE.ink(),
        ..Theme::default()
    };
    if let Some(veil) = theme.colors.get_mut(16) {
        *veil = gpu::rgb(0x05060A).with_alpha(0.62);
    }
    theme
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ramp starts on the first track colour and ends on the last,
    /// whatever is asked of it; it passes through each of them; and
    /// between two it is between them.
    #[test]
    fn the_ramp_goes_through_the_track_colours_in_their_order() {
        let (first, last) = (TRACKS[0], TRACKS[TRACKS.len() - 1]);
        for under in [0.0, -1.0, f32::NEG_INFINITY, f32::NAN] {
            assert_eq!(ramp(under), first, "{under}");
        }
        for over in [1.0, 2.0, f32::INFINITY] {
            assert_eq!(ramp(over), last, "{over}");
        }
        let steps = (TRACKS.len() - 1) as f32;
        for (k, stop) in TRACKS.iter().enumerate() {
            assert_eq!(ramp(k as f32 / steps), *stop, "stop {k}");
        }
        let rgb = |role: Role| role.0.to_be_bytes();
        let (from, half, to) = (rgb(TRACKS[0]), rgb(ramp(0.5 / steps)), rgb(TRACKS[1]));
        for ((a, m), b) in from.into_iter().zip(half).zip(to) {
            assert!((a.min(b)..=a.max(b)).contains(&m), "{a} {m} {b}");
        }
        assert_ne!(ramp(0.2), ramp(0.8));
    }
}
