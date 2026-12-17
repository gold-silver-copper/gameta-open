//! Procedural world-generation primitives shared across gameta's games:
//! 2D ground shapes & spatial bins (`plane`), heightfields & hydrology
//! (`terrain`), seeded jittered placement (`scatter`), graded road paths
//! (`roads`), and alpine mountain/sky presets (`alpine`).

pub mod alpine;
pub mod plane;
pub mod roads;
pub mod scatter;
pub mod terrain;
