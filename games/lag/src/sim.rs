//! The simulation: pure, seeded, with no window and no gpu.
//!
//! Two worlds are kept apart by types. [`world::World`] is the truth: its
//! fields are private, and nothing that draws or decides can be handed one.
//! [`desk::Desk`] is what one cable room knows: reports, news and its own
//! copies of orders. Bots, the screen and the forecasts are given a `&Desk`
//! and nothing else. The truth is read once, as a [`world::Reveal`], when a
//! campaign is over.

pub mod atlas;
pub mod bots;
pub mod chart;
pub mod desk;
pub mod evidence;
pub mod game;
pub mod orders;
pub mod rules;
pub mod world;

#[cfg(test)]
mod tests;
