//! The branch of graphs and networks: one file per lens (the spine places its concepts, each
//! with the parts its lens runs), the branch's lenses in [`LENSES`] (each after
//! the ones it is built from) and the rules first true at its lenses in [`RULES`] (see
//! `super::spine`).

use crate::Lens;
use crate::sym::Rule;

mod network;
pub use network::*;
mod network_paths;
pub use network_paths::*;
mod shortest_path;
pub use shortest_path::*;
mod network_walk;
pub use network_walk::*;

/// The branch's lenses.
pub static LENSES: &[Lens] = &[NETWORK, NETWORK_PATHS, SHORTEST_PATH, NETWORK_WALK];

/// The rules first true at the branch's lenses (beyond those in `super::rules`).
pub(super) static RULES: &[Rule] = &[];
