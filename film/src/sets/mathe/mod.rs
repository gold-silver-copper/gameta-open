//! MATHEMATIK: mathematics, computed live: German mathematicians' ideas.
//! Real simulations (sim/sNN.rs), on the GPU where they need it; one
//! scene_NN.wgsl a scene, drawn by ki's shared renderer (ki/film.rs).

/// The scenes, by number and name.
pub const NAMES: [&str; 12] = ["titel", "gauss", "fourier", "euler", "riemann", "primzahlen", "topologie", "knoten", "hilbert", "mandelbrot", "chaos", "symmetrie"];
/// The beat everything turns to.
pub const BPM: f32 = 120.0;

pub mod sim;

static FILM: crate::sets::ki::film::Film = crate::sets::ki::film::Film {
    name: "mathe",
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
        include_str!("dispatch.wgsl"),
    ],
    sim: sim::make,
    compute: sim::compute,
    readout: false,
};

/// Scene `which` of MATHEMATIK.
pub fn scene(which: u32) -> Box<dyn crate::stage::Scene> {
    crate::sets::ki::film::scene(&FILM, which)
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
