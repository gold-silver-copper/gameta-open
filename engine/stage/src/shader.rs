//! Shader modules: WGSL with WESL imports (`import package::engine::math::sat;`),
//! linked into one WGSL source per pipeline by the `wesl` compiler instead
//! of strings glued together. The engine's own modules live under
//! `package::engine`: `math`, `hash`, `noise`, `view` (bind group 0, the
//! [`crate::gfx::ViewU`] every pipeline shares) and, when a screen asks for
//! it, `logo`. A screen adds its own modules beside them.

use crate::gfx::Gpu;
use std::borrow::Cow;
use wesl::syntax::{ModulePath, PathOrigin};

const ENGINE: [(&str, &str); 6] = [
    ("engine::math", include_str!("shaders/math.wgsl")),
    ("engine::hash", include_str!("shaders/hash.wgsl")),
    ("engine::noise", include_str!("shaders/noise.wgsl")),
    ("engine::view", include_str!("shaders/view.wgsl")),
    ("engine::geo", include_str!("shaders/geo/geo.wgsl")),
    ("engine::atmos", include_str!("shaders/atmos.wgsl")),
];

/// A set of modules, by path (`"common"`, `"engine::math"`).
#[derive(Clone)]
pub struct Shaders {
    modules: Vec<(String, Cow<'static, str>)>,
}

impl Default for Shaders {
    fn default() -> Shaders {
        Shaders::new()
    }
}

fn path(p: &str) -> ModulePath {
    ModulePath::new(
        PathOrigin::Absolute,
        p.split("::").map(str::to_string).collect(),
    )
}

impl Shaders {
    /// The engine's modules.
    pub fn new() -> Shaders {
        Shaders {
            modules: ENGINE
                .iter()
                .map(|(p, s)| (p.to_string(), Cow::Borrowed(*s)))
                .collect(),
        }
    }

    /// Adds (or replaces) the module at `path`.
    pub fn with(mut self, path: &str, src: impl Into<Cow<'static, str>>) -> Shaders {
        self.modules.retain(|(p, _)| p != path);
        self.modules.push((path.to_string(), src.into()));
        self
    }

    /// Adds `engine::logo`, the dot-matrix logo spelling `text` (see
    /// [`crate::wgsl::logo`]); it imports `dot_z` from the screen's own
    /// module `logo_z`.
    pub fn with_logo(self, text: &str) -> Shaders {
        let src = format!(
            "import package::logo_z::dot_z;\n{}",
            crate::wgsl::logo(text)
        );
        self.with("engine::logo", src)
            .with("engine::logo_u", crate::wgsl::LOGO_U)
            .with("engine::logo_ray", crate::wgsl::LOGO_RAY)
    }

    /// The paths of every module.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.modules.iter().map(|(p, _)| p.as_str())
    }

    /// The module at `main` linked with what it imports, as plain WGSL.
    pub fn wgsl(&self, main: &str) -> Result<String, String> {
        let mut r = wesl::resolver::VirtualResolver::new();
        for (p, src) in &self.modules {
            r.add_module(path(p), Cow::Borrowed(src.as_ref()));
        }
        let opts = wesl::CompileOptions {
            sourcemap: false,
            validate: false,
            ..Default::default()
        };
        wesl::compile(&path(main), &opts, &r)
            .map(|c| c.to_string())
            .map_err(|e| format!("shader {main}: {e}"))
    }

    /// The module at `main` built on `gpu`. A link error is printed and
    /// leaves a module that fails its pipelines (as a WGSL error would).
    pub fn module(&self, gpu: &Gpu, main: &str) -> wgpu::ShaderModule {
        let src = self.wgsl(main).unwrap_or_else(|e| {
            eprintln!("{e}");
            format!("// {e}\n@vertex fn __broken() {{}}")
        });
        gpu.module(main, &src)
    }
}

/// Each listed module linked and checked by naga, as the GPU would (for
/// the screens' tests).
pub fn validate(shaders: &Shaders, mains: &[&str]) -> Result<(), String> {
    for main in mains {
        let src = shaders.wgsl(main)?;
        let module = naga::front::wgsl::parse_str(&src)
            .map_err(|e| format!("{main}: {}", e.emit_to_string(&src)))?;
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .map_err(|e| format!("{main}: {e:?}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen's module imports the engine's and links to valid WGSL.
    #[test]
    fn modules_link() {
        let s = Shaders::new().with(
            "demo",
            "import package::engine::math::{sat, PI};\nimport package::engine::view::eng;\n\
             @fragment fn fs() -> @location(0) vec4<f32> { return vec4<f32>(sat(eng.clock.w * PI)); }",
        );
        validate(&s, &["demo"]).unwrap();
    }
}
