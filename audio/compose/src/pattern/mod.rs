//! Shared score, performance and lowering for Vau and the game music door.
//! [`tower`] plans the door's arrangements, [`band`] assigns players, and
//! [`lower`] builds a mixed song from the resulting [`score::Score`].

pub mod band;
pub mod body;
pub mod form;
pub mod lane;
pub mod line;
pub mod lower;
pub mod measure;
pub mod score;
pub mod time;
pub mod tower;

#[cfg(test)]
mod tests;
