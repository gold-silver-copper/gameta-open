//! LERNEN: machine learning, shown running. Each scene runs a real
//! algorithm on the CPU (sim.rs: its Sim), steps it with the film's clock,
//! and hands its state to the shader each frame (a storage buffer) and its
//! metrics to the uniform; the score hears the same metrics.
//! The renderer every science film shares is film.rs.

pub mod compute;
pub mod film;

film::define_science_film!(
    "ki",
    120.0,
    true,
    ["titel", "perzeptron", "gradient", "backprop", "kmeans", "faltung", "kohonen", "evolution", "bestaerkung", "aufmerksamkeit", "diffusion", "finale"]
);
