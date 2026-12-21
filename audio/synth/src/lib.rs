//! Unified audio engine: immutable songs, effects, real-time mixer,
//! instruments, tape decks, audio output, and declarative scores.

pub mod song;
pub mod fx;
pub mod mixer;
pub mod instruments;
pub mod tape;
pub mod play;
pub mod score;

#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisallowed = assert_no_alloc::AllocDisallowed;
