//! Procedural music composition (`pattern`) and game-music runner (`door`).

pub mod pattern;
pub mod door;

#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisallowed = assert_no_alloc::AllocDisallowed;
