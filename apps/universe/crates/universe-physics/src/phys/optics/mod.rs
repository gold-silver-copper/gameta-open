//! Physics, the branch of optics (`spine::Branch`): its lenses, one file each, and their list.

mod double_slit;
pub use double_slit::*;
mod fibre;
pub use fibre::*;
mod grating;
pub use grating::*;
mod huygens;
pub use huygens::*;
mod mirror;
pub use mirror::*;
mod optical_instruments;
pub use optical_instruments::*;
mod polariser;
pub use polariser::*;
mod prism;
pub use prism::*;
mod reflection;
pub use reflection::*;
mod refraction;
pub use refraction::*;
mod resolution;
pub use resolution::*;
mod single_slit;
pub use single_slit::*;
mod thin_film;
pub use thin_film::*;
mod thin_lens;
pub use thin_lens::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    HUYGENS,
    SLITS,
    SINGLE_SLIT,
    THIN_FILM,
    POLARISER,
    REFLECTION,
    FERMAT,
    GLASS,
    FIBRE,
    MIRROR,
    PRISM,
    GRATING,
    OPTICAL_INSTRUMENTS,
    RESOLUTION,
];
