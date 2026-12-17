//! LERNEN: machine learning, shown running. Each scene runs a real
//! algorithm on the CPU (sim.rs: its Sim), steps it with the film's clock,
//! and hands its state to the shader each frame (a storage buffer) and its
//! metrics to the uniform; the score hears the same metrics.
//! The renderer every science film shares is film.rs.

/// The scenes, by number and name.
pub const NAMES: [&str; 12] = ["titel", "perzeptron", "gradient", "backprop", "kmeans", "faltung", "kohonen", "evolution", "bestaerkung", "aufmerksamkeit", "diffusion", "finale"];
/// The beat everything turns to.
pub const BPM: f32 = 120.0;

pub mod compute;
pub mod film;
pub mod sim;

static FILM: film::Film = film::Film {
    name: "ki",
    names: &NAMES,
    bpm: BPM,
    parts: &[
        include_str!("scene_00.wgsl"),
        include_str!("scene_01.wgsl"),
        include_str!("scene_02.wgsl"),
        include_str!("scene_03.wgsl"),
        include_str!("scene_04.wgsl"),
        include_str!("scene_05.wgsl"),
        include_str!("scene_06.wgsl"),
        include_str!("scene_07.wgsl"),
        include_str!("scene_08.wgsl"),
        include_str!("scene_09.wgsl"),
        include_str!("scene_10.wgsl"),
        include_str!("scene_11.wgsl"),
        crate::sets::maschine::DISPATCH_BASE,
        crate::sets::maschine::DISPATCH_VOL,
    ],
    sim: sim::make,
    compute: sim::compute,
    readout: true,
};

/// Scene `which` of LERNEN.
pub fn scene(which: u32) -> Box<dyn crate::stage::Scene> {
    film::scene(&FILM, which)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_compiles() {
        if let Err(e) = super::FILM.check() {
            panic!("{e}");
        }
    }
}
