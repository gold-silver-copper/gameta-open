//! Each shader as compiled: the shared parts it is built on, then its own. Every module is
//! built after engine/gpu's prelude (`gpu::wgsl`).

pub const TERRAIN: &str = concat!(
    include_str!("common.wgsl"),
    include_str!("lit.wgsl"),
    include_str!("terrain.wgsl")
);
pub const WATER: &str = concat!(
    include_str!("common.wgsl"),
    include_str!("lit.wgsl"),
    include_str!("water.wgsl")
);
pub const PLANTS: &str = concat!(
    include_str!("common.wgsl"),
    include_str!("lit.wgsl"),
    include_str!("plant_place.wgsl"),
    include_str!("plants.wgsl")
);
pub const ROCKS: &str = concat!(
    include_str!("common.wgsl"),
    include_str!("lit.wgsl"),
    include_str!("plant_place.wgsl"),
    include_str!("rocks.wgsl")
);
pub const SHADOW: &str = concat!(
    include_str!("plant_place.wgsl"),
    include_str!("shadow.wgsl"),
    include_str!("moved.wgsl")
);
pub const SKY: &str = concat!(include_str!("common.wgsl"), include_str!("sky.wgsl"));
const TONEMAP: &str = concat!(include_str!("common.wgsl"), include_str!("tonemap.wgsl"));

/// The tone mapping for a scene of `samples` per pixel: with one, it reads plain 2D textures.
pub fn tonemap(samples: u32) -> String {
    let source = TONEMAP.replace(
        "const SAMPLES: i32 = 4;",
        &format!("const SAMPLES: i32 = {samples};"),
    );
    if samples > 1 {
        source
    } else {
        source.replace("texture_multisampled_2d<f32>", "texture_2d<f32>")
    }
}

#[cfg(test)]
mod tests {
    /// Every shader parses and validates, as wgpu would on a GPU, and translates for GL, so
    /// a broken one fails here rather than at the first frame.
    #[test]
    fn every_shader_compiles() {
        let scene = |own: &str| {
            format!(
                "{}{}{own}",
                include_str!("common.wgsl"),
                include_str!("lit.wgsl")
            )
        };
        let all = [
            ("terrain", super::TERRAIN.to_string()),
            ("water", super::WATER.to_string()),
            ("plants", super::PLANTS.to_string()),
            ("rocks", super::ROCKS.to_string()),
            ("shadow", super::SHADOW.to_string()),
            ("sky", super::SKY.to_string()),
            ("tonemap", super::tonemap(super::super::MSAA)),
            ("tonemap single-sampled", super::tonemap(1)),
            (
                "bodies",
                scene(&super::super::dynamic::bodies_shader(glam::Vec3::new(
                    20175.0, 0.0, 1125.0,
                ))),
            ),
            ("fx", scene(include_str!("fx.wgsl"))),
        ];
        for (name, own) in all {
            let source = gpu::wgsl::join(&[&own]);
            gpu::wgsl::check(&source).unwrap_or_else(|e| panic!("{name}: {e}"));
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
            let info = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::default(),
            )
            .validate(&module)
            .unwrap_or_else(|e| {
                panic!(
                    "{name} with default capabilities: {}",
                    e.emit_to_string(&source)
                )
            });
            // wgpu's GL backend translates each entry point to GLSL (desktop GL 4.5 on
            // Mesa's llvmpipe, where Vulkan has no surface); what it cannot translate leaves
            // a pipeline invalid and the window black.
            for entry in &module.entry_points {
                let pipeline = naga::back::glsl::PipelineOptions {
                    shader_stage: entry.stage,
                    entry_point: entry.name.clone(),
                    multiview: None,
                };
                let mut out = String::new();
                naga::back::glsl::Writer::new(
                    &mut out,
                    &module,
                    &info,
                    &naga::back::glsl::Options {
                        version: naga::back::glsl::Version::Desktop(450),
                        ..Default::default()
                    },
                    &pipeline,
                    naga::proc::BoundsCheckPolicies::default(),
                )
                .and_then(|mut w| w.write())
                .unwrap_or_else(|e| panic!("{name} {} on GL: {e}", entry.name));
            }
        }
    }

    /// The tone mapping averages as many samples as the scene has, and reads plain textures
    /// from a scene of one.
    #[test]
    fn the_tone_mapping_reads_every_sample_of_the_scene() {
        for samples in [super::super::MSAA, 1] {
            let source = super::tonemap(samples);
            let line = format!("const SAMPLES: i32 = {samples};");
            assert!(source.contains(&line), "tonemap({samples}) wants {line}");
            assert_eq!(source.contains("texture_multisampled_2d"), samples > 1);
        }
    }

    /// The ground draws the scrub from where the plants stop drawing it.
    #[test]
    fn the_ground_takes_over_the_scrub_where_the_plants_stop() {
        for (name, value) in [
            ("SCRUB_REACH", super::super::plants::SCRUB_REACH),
            ("SCRUB_FADE", super::super::plants::SCRUB_FADE),
        ] {
            let line = format!("const {name}: f32 = {value:.1};");
            assert!(super::TERRAIN.contains(&line), "terrain.wgsl wants {line}");
        }
    }
}
