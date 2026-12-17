//! What the antarctica game's 32 m tiles are made with, shared by the bake
//! program and the game (which bakes the REMA tiles it fetches as it goes):
//! GeoTIFF rasters, the EGM96 geoid, the rock outlines, one tile's bake.

pub mod fine;
pub mod geoid;
pub mod geotiff;
pub mod rock;

/// The rock outlines in the game's data (`antarctica-bake --only rings`).
pub const RINGS: &str = "sources/rock-outcrop-v7.10.rings";

/// The EGM96 geoid south of [`GEOID_NORTH`] in the game's data
/// (`antarctica-bake --only geoid`, [`geoid::Geoid::south_of`]).
pub const GEOID_SOUTH: &str = "sources/egm96-south.geoid";
pub const GEOID_NORTH: f64 = -50.0;
