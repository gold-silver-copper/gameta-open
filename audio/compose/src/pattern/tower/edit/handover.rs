//! Handovers: what the last bar of a section does to hand the song to the
//! next. One rule from the two roles; the moves are the editor's own.

use super::moves::Move;
use crate::pattern::score::Role;

/// The moves (with their sixteenth) that end a section of role `here`
/// before one of role `next`: a roll into a cut before a drop, a tape stop
/// before quiet, nothing otherwise.
pub fn moves(here: Role, next: Role) -> (&'static str, &'static [(u32, Move)]) {
    let hot = matches!(here, Role::Hard | Role::Lift);
    match next {
        Role::Hard => ("roll into a cut", &[(10, Move::Roll), (14, Move::Cut)]),
        Role::Quiet | Role::Close | Role::Gap if hot => ("tape stop", &[(12, Move::Stop)]),
        _ => ("", &[]),
    }
}
