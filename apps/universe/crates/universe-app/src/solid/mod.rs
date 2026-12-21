//! A picture in three dimensions, raymarched: a model writes its state into a buffer, and a
//! scene's WGSL map draws it as signed distance fields under a key light with soft shadows,
//! ambient occlusion, glow and bloom. Frames are jittered and gathered into a history (a
//! fresh start at each new scene or size); while nothing changes the history keeps
//! gathering for [`SETTLE`] frames and then the picture is still.
//!
//! A scene is one WGSL file defining `map_NAME(p) -> vec2<f32>` (distance, material),
//! `vol_NAME(ro, rd, tmax) -> vec4<f32>` (glow along the ray) and `paint_NAME(p) -> vec3<f32>`
//! (the light of material 14, a surface painted by a field), reading the state with `D(i)`; [`Renderer::new`] joins the scenes to the core and shading, one pipeline for all.

use gpu::Gpu;

/// Floats of state a scene may read.
pub const DATA: usize = 4096;
/// Frames gathered into a still picture before it stops.
pub const SETTLE: u32 = 24;
/// Pixels marched a frame at most while the picture changes; the resolve scales them up.
pub const BUDGET: f32 = 400_000.;
/// Pixels marched a frame at most while a still picture is gathered: the jittered frames
/// fill in between them, and a large picture at scale 2 keeps its frame time.
pub const STILL_BUDGET: f32 = 1_000_000.;

/// The least share of the budgets the pace may lower them to.
pub const PACE_LEAST: f32 = 0.3;

/// The part of a picture `size` pixels that is marched: at most [`STILL_BUDGET`] pixels when
/// `still`, else at most [`BUDGET`], each times `pace` (see [`next_pace`]), the same shape.
pub fn marched(size: [u32; 2], still: bool, pace: f32) -> [u32; 2] {
    let area = size[0] as f32 * size[1] as f32;
    let pace = pace.clamp(PACE_LEAST, 1.);
    let budget = if still { STILL_BUDGET } else { BUDGET } * pace;
    if area <= budget {
        return size;
    }
    let k = (budget / area).sqrt();
    size.map(|v| ((v as f32 * k).round() as u32).clamp(1, v.max(1)))
}

/// The share of the budgets to march next, and the fastest frame time seen (slowly
/// forgotten), after a frame that took `dt` seconds: lowered while frames come much slower
/// than the fastest, raised back while they keep its pace. A `dt` that is no frame's (a
/// pause, a first frame) changes nothing.
pub fn next_pace(pace: f32, fastest: f32, dt: f32) -> (f32, f32) {
    if !(0.001..0.25).contains(&dt) {
        return (pace, fastest);
    }
    let fastest = (fastest * 1.0002).min(dt);
    let pace = if dt > fastest * 1.3 {
        pace * 0.92
    } else if dt < fastest * 1.1 {
        pace * 1.02
    } else {
        pace
    };
    (pace.clamp(PACE_LEAST, 1.), fastest)
}

/// A camera on its target: where it is, where it looks, its field of view (radians, up and down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: [f32; 3],
    pub at: [f32; 3],
    pub fov: f32,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-12);
    a.map(|v| v / l)
}

impl Camera {
    /// Round `at`, `distance` away, turned `yaw` about the upright and raised `pitch`.
    pub fn orbit(at: [f32; 3], distance: f32, yaw: f32, pitch: f32) -> Self {
        let pitch = pitch.clamp(-1.45, 1.45);
        let eye = [
            at[0] + distance * pitch.cos() * yaw.sin(),
            at[1] + distance * pitch.sin(),
            at[2] + distance * pitch.cos() * yaw.cos(),
        ];
        Self { eye, at, fov: 0.75 }
    }
    /// Where `p` falls in a picture `aspect` wide for each unit high: 0 to 1 across and down,
    /// as the shader's rays meet it. None behind the camera.
    pub fn project(&self, p: [f32; 3], aspect: f32) -> Option<[f32; 2]> {
        let fw = unit(sub(self.at, self.eye));
        let rt = unit(cross(fw, [0., 1., 0.]));
        let up = cross(rt, fw);
        let d = sub(p, self.eye);
        let z = dot(d, fw);
        if z <= 1e-4 {
            return None;
        }
        let f = 0.5 / (self.fov * 0.5).tan();
        let (x, y) = (dot(d, rt) / z * f, dot(d, up) / z * f);
        Some([0.5 + x / aspect.max(1e-6), 0.5 - y])
    }
}

/// One picture to draw.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    /// Which scene, by its index in the list given to [`Renderer::new`].
    pub scene: u32,
    pub data: &'a [f32],
    pub camera: Camera,
    /// The backdrop's tint (sRGB): the level's colour, as the flat picture's frame has it.
    pub tint: [f32; 3],
}

fn stage_into(data: &[f32], out: &mut [f32]) {
    let n = data.len().min(out.len());
    if let (Some(dst), Some(src)) = (out.get_mut(..n), data.get(..n)) {
        dst.copy_from_slice(src);
    }
    if let Some(tail) = out.get_mut(n..) {
        tail.fill(0.);
    }
}

/// The state as the shader reads it: `data`, then zeros, [`DATA`] floats in all.
#[cfg(test)]
pub fn staged(data: &[f32]) -> Vec<f32> {
    let mut out = vec![0.; DATA];
    stage_into(data, &mut out);
    out
}

/// The WGSL of scene `i`'s pipeline: the core, that scene alone, and the shading;
/// `palette` holds the `INK_*` constants the shading's materials read. One scene a pipeline
/// keeps each shader small: a driver that unrolls the march and inlines a dispatch over
/// every scene at once can take minutes, or overflow its stack, compiling it.
pub fn shader(palette: &str, scenes: &[(&str, &str)], i: usize) -> Option<String> {
    let (name, _) = scenes.get(i)?;
    let calls = format!(
        "fn map(p: vec3<f32>) -> vec2<f32> {{ return map_{name}(p); }}\n\
         fn vol(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {{ return vol_{name}(ro, rd, tmax); }}\n\
         fn paint(p: vec3<f32>) -> vec3<f32> {{ return paint_{name}(p); }}\n"
    );
    let mut parts: Vec<&str> = vec![include_str!("core.wgsl"), palette];
    parts.extend(
        needed(scenes, i)
            .into_iter()
            .filter_map(|k| scenes.get(k).map(|(_, s)| *s)),
    );
    parts.push(&calls);
    parts.push(include_str!("shade.wgsl"));
    Some(gpu::wgsl::join(&parts))
}

/// The functions a WGSL source defines.
fn defined(source: &str) -> Vec<&str> {
    source
        .split("fn ")
        .skip(1)
        .filter_map(|rest| rest.split('(').next())
        .map(str::trim)
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .collect()
}

/// Scene `i` and every scene whose functions it calls, in their order in `scenes`.
fn needed(scenes: &[(&str, &str)], i: usize) -> Vec<usize> {
    let mut want = vec![i];
    let mut k = 0;
    while let Some(&j) = want.get(k) {
        k += 1;
        let Some((_, source)) = scenes.get(j) else {
            continue;
        };
        for (other, (_, s)) in scenes.iter().enumerate() {
            if want.contains(&other) {
                continue;
            }
            let calls = defined(s).iter().any(|f| {
                source.match_indices(&format!("{f}(")).any(|(at, _)| {
                    source[..at]
                        .chars()
                        .next_back()
                        .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
                })
            });
            if calls {
                want.push(other);
            }
        }
    }
    want.sort_unstable();
    want
}

const POST: &str = include_str!("post.wgsl");
const HIST: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    scene: f32,
    still: f32,
    jit: [f32; 2],
    pad: [f32; 2],
    eye: [f32; 4],
    at: [f32; 4],
    tint: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Post {
    size: [f32; 2],
    off: [f32; 2],
    jit: [f32; 2],
    fresh: f32,
    still: f32,
    src: [f32; 2],
    pad: [f32; 2],
}

struct Sized {
    size: [u32; 2],
    march: wgpu::TextureView,
    /// Each history, the resolve into it (reading the other) and the finish from it.
    hist: [(wgpu::TextureView, wgpu::BindGroup, wgpu::BindGroup); 2],
}

/// The Halton sequence's `i`th point in base `b`, 0..1.
fn halton(mut i: u32, b: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}

pub struct Renderer {
    /// Each scene's source until its pipeline is compiled.
    sources: Vec<Option<String>>,
    pipelines: Vec<Option<wgpu::RenderPipeline>>,
    layout: wgpu::BindGroupLayout,
    resolve: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    data: wgpu::Buffer,
    stage: Vec<f32>,
    last_data: Vec<f32>,
    data_uploaded: bool,
    bind: wgpu::BindGroup,
    post: wgpu::Buffer,
    post_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    sized: Option<Sized>,
    /// Which history the last frame left, and what it drew (None: start over).
    into: bool,
    last: Option<(u32, Camera)>,
    /// Frames gathered since the picture last changed.
    gathered: u32,
    frame: u32,
    /// The share of the budgets marched, and the fastest frame time seen ([`next_pace`]).
    pace: (f32, f32),
}

fn storage_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn buffer(gpu: &Gpu, label: &str, size: usize, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage,
        mapped_at_creation: false,
    })
}

fn clear_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    gpu::post::pass(encoder, label, view, Some(wgpu::Color::BLACK))
}

impl Renderer {
    /// The pipelines for `scenes` (name, WGSL), drawing into frames of `format`.
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        palette: &str,
        scenes: &[(&str, &str)],
    ) -> Self {
        use wgpu::BufferUsages as B;
        let sources: Vec<Option<String>> = (0..scenes.len())
            .filter_map(|i| shader(palette, scenes, i).map(Some))
            .collect();
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("solid"),
                entries: &[gpu::post::uniform(0), storage_entry(1)],
            });
        let uniform = buffer(
            gpu,
            "solid",
            std::mem::size_of::<Uniform>(),
            B::UNIFORM | B::COPY_DST,
        );
        let data = buffer(gpu, "solid state", DATA * 4, B::STORAGE | B::COPY_DST);
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("solid"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: data.as_entire_binding(),
                },
            ],
        });
        let pmod = gpu::wgsl::module(&gpu.device, "solid post", &[POST]);
        let post_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("solid post"),
                entries: &[
                    gpu::post::uniform(0),
                    gpu::post::picture(1, true),
                    gpu::post::sampler(2),
                    gpu::post::picture(3, true),
                ],
            });
        let post = buffer(
            gpu,
            "solid post",
            std::mem::size_of::<Post>(),
            B::UNIFORM | B::COPY_DST,
        );
        let resolve = gpu::post::pipeline(
            &gpu.device,
            "solid resolve",
            &post_layout,
            &pmod,
            "resolve",
            HIST.into(),
        );
        let finish = gpu::post::pipeline(
            &gpu.device,
            "solid finish",
            &post_layout,
            &pmod,
            "finish",
            format.into(),
        );
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipelines: sources.iter().map(|_| None).collect(),
            sources,
            layout,
            resolve,
            finish,
            uniform,
            data,
            stage: vec![0.; DATA],
            last_data: Vec::new(),
            data_uploaded: false,
            bind,
            post,
            post_layout,
            sampler,
            sized: None,
            into: false,
            last: None,
            gathered: 0,
            frame: 0,
            pace: (1., 1.),
        }
    }

    /// Whether the picture is still gathering frames after a change (draw again).
    /// A frame took `dt` seconds while the picture moved: march more or less next.
    pub fn pace(&mut self, dt: f32) {
        self.pace = next_pace(self.pace.0, self.pace.1, dt);
    }
    pub fn settling(&self) -> bool {
        self.last.is_some() && self.gathered < SETTLE
    }

    /// Forget the last picture: the next starts over.
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// March `frame` into a picture `size` pixels and gather it into the history; then
    /// [`Renderer::composite`] puts it on the frame at `at` (pixels).
    pub fn render(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        at: [f32; 2],
        frame: &Frame,
    ) {
        let size = size.map(|v| v.max(1));
        // The scene's pipeline, made the first time it is drawn.
        let scene = frame.scene as usize;
        if let (Some(slot @ None), Some(source)) =
            (self.pipelines.get_mut(scene), self.sources.get_mut(scene))
            && let Some(source) = source.take()
        {
            let module = gpu
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("solid"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                });
            *slot = Some(gpu::post::pipeline(
                &gpu.device,
                "solid",
                &self.layout,
                &module,
                "fs",
                HIST.into(),
            ));
        }
        if self.pipelines.get(scene).is_none_or(Option::is_none) {
            return;
        }
        let resized = self.sized.as_ref().is_none_or(|s| s.size != size);
        if resized {
            self.make(gpu, size);
            self.last = None;
        }
        let data_same = self.data_uploaded && self.last_data.as_slice() == frame.data;
        let same = data_same
            && self
                .last
                .is_some_and(|(s, camera)| s == frame.scene && camera == frame.camera);
        let fresh_start = self.last.is_none_or(|(s, _)| s != frame.scene);
        self.gathered = if same { self.gathered + 1 } else { 0 };
        if !data_same {
            self.last_data.clear();
            self.last_data.extend_from_slice(frame.data);
            stage_into(frame.data, &mut self.stage);
            gpu.queue
                .write_buffer(&self.data, 0, bytemuck::cast_slice(&self.stage));
            self.data_uploaded = true;
        }
        if !same {
            self.last = Some((frame.scene, frame.camera));
        }
        let Some(Some(pipeline)) = self.pipelines.get(scene) else {
            return;
        };
        let Some(s) = &self.sized else { return };
        self.frame = self.frame.wrapping_add(1);
        let k = self.frame % 16 + 1;
        let jit = [halton(k, 2) - 0.5, halton(k, 3) - 0.5];
        let c = frame.camera;
        let src = marched(size, same, self.pace.0);
        let u = Uniform {
            res: src.map(|v| v as f32),
            scene: frame.scene as f32,
            still: if same { 1. } else { 0. },
            jit,
            pad: [0.; 2],
            eye: [c.eye[0], c.eye[1], c.eye[2], 0.],
            at: [c.at[0], c.at[1], c.at[2], c.fov],
            tint: [frame.tint[0], frame.tint[1], frame.tint[2], 1.],
        };
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let fresh = if fresh_start {
            1.
        } else if same {
            1. / (self.gathered as f32 + 2.)
        } else {
            0.3
        };
        let p = Post {
            size: size.map(|v| v as f32),
            off: at,
            jit,
            fresh,
            still: if same { 1. } else { 0. },
            src: src.map(|v| v as f32),
            pad: [0.; 2],
        };
        gpu.queue
            .write_buffer(&self.post, 0, bytemuck::bytes_of(&p));
        {
            let mut pass = clear_pass(encoder, "solid march", &s.march);
            pass.set_viewport(0., 0., src[0] as f32, src[1] as f32, 0., 1.);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.into = !self.into;
        let [first, second] = &s.hist;
        let (hist, resolve, _) = if self.into { second } else { first };
        let mut pass = clear_pass(encoder, "solid resolve", hist);
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, resolve, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The last picture rendered, onto the frame at `at` (pixels), its own size.
    pub fn composite(&self, pass: &mut wgpu::RenderPass<'_>, at: [f32; 2]) {
        let Some(s) = &self.sized else { return };
        let [first, second] = &s.hist;
        let (_, _, finish) = if self.into { second } else { first };
        let [w, h] = s.size.map(|v| v as f32);
        pass.set_viewport(at[0], at[1], w, h, 0., 1.);
        pass.set_scissor_rect(
            at[0].max(0.) as u32,
            at[1].max(0.) as u32,
            s.size[0],
            s.size[1],
        );
        pass.set_pipeline(&self.finish);
        pass.set_bind_group(0, finish, &[]);
        pass.draw(0..3, 0..1);
    }

    fn make(&mut self, gpu: &Gpu, size: [u32; 2]) {
        let tex = |label: &str| {
            gpu::texture(
                &gpu.device,
                label,
                size,
                1,
                HIST,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
        };
        let march = tex("solid march");
        let (h0, h1) = (tex("solid history"), tex("solid history"));
        let group = |hist: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("solid post"),
                layout: &self.post_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.post.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&march),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(hist),
                    },
                ],
            })
        };
        // Resolving into h0 reads h1, and the other way; the finish reads the one resolved into.
        let (r0, f0, r1, f1) = (group(&h1), group(&h0), group(&h0), group(&h1));
        self.sized = Some(Sized {
            size,
            march,
            hist: [(h0, r0, f0), (h1, r1, f1)],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changing_picture_marches_within_the_budget_and_a_still_one_within_its_own() {
        for size in [[595, 372], [1190, 744], [2400, 1500], [7, 3]] {
            let still = marched(size, true, 1.);
            let area = |s: [u32; 2]| s[0] as f32 * s[1] as f32;
            assert!(area(still) <= STILL_BUDGET * 1.01 || still == size);
            assert!(area(still) >= area(marched(size, false, 1.)));
            assert!(area(marched(size, false, 0.5)) <= area(marched(size, false, 1.)));
            let moving = marched(size, false, 1.);
            assert!(moving[0] <= size[0] && moving[1] <= size[1]);
            assert!(moving[0] as f32 * moving[1] as f32 <= BUDGET * 1.01 || moving == size);
            let (a, b) = (
                size[0] as f32 / size[1] as f32,
                moving[0] as f32 / moving[1] as f32,
            );
            assert!(
                (a - b).abs() / a < 0.01 || size[1] < 10,
                "{size:?} {moving:?}"
            );
        }
    }

    #[test]
    fn slow_frames_lower_the_pace_to_its_floor_and_steady_ones_raise_it_back() {
        let (mut pace, mut fastest) = (1., 1.);
        for _ in 0..30 {
            (pace, fastest) = next_pace(pace, fastest, 1. / 60.);
        }
        assert_eq!(pace, 1.);
        for _ in 0..100 {
            (pace, fastest) = next_pace(pace, fastest, 1. / 30.);
        }
        assert!((pace - PACE_LEAST).abs() < 1e-6, "{pace}");
        // A pause between frames is not a slow frame.
        assert_eq!(next_pace(pace, fastest, 3.), (pace, fastest));
        for _ in 0..200 {
            (pace, fastest) = next_pace(pace, fastest, 1. / 60.);
        }
        assert_eq!(pace, 1.);
    }

    /// The materials take their colours from the palette the app hands in (the flat pictures'
    /// inks), never from numbers of their own.
    #[test]
    fn the_materials_name_their_inks() {
        let shade = include_str!("shade.wgsl");
        assert!(
            !shade.contains("lin(vec3"),
            "a material with a colour of its own"
        );
        assert!(shade.contains("INK_POTASSIUM") && shade.contains("INK_LIPID"));
    }

    #[test]
    fn the_state_staged_is_the_state_given_then_zeros() {
        let data: Vec<f32> = (0..300).map(|i| i as f32 * 0.5 - 7.).collect();
        let s = staged(&data);
        assert_eq!(s.len(), DATA);
        assert_eq!(s.get(..data.len()), Some(data.as_slice()));
        assert!(
            s.get(data.len()..)
                .is_some_and(|r| r.iter().all(|v| *v == 0.))
        );
    }

    #[test]
    fn a_point_projects_where_the_shaders_ray_through_it_points() {
        let c = Camera::orbit([0.2, 0.1, -0.3], 4.0, 0.7, 0.4);
        // The point looked at is the picture's middle.
        let m = c.project(c.at, 1.6).unwrap_or([9., 9.]);
        assert!((m[0] - 0.5).abs() < 1e-5 && (m[1] - 0.5).abs() < 1e-5);
        // The shader's ray through a pixel, as core.wgsl and shade.wgsl build it, meets a
        // point that projects back to that pixel.
        let (w, h) = (1600., 1000.);
        let fc = [1210., 260.];
        let uv = [(fc[0] - 0.5 * w) / h, -(fc[1] - 0.5 * h) / h];
        let fw = unit(sub(c.at, c.eye));
        let rt = unit(cross(fw, [0., 1., 0.]));
        let up = cross(rt, fw);
        let f = 0.5 / (c.fov * 0.5).tan();
        let rd = unit([0, 1, 2].map(|i| fw[i] * f + uv[0] * rt[i] + uv[1] * up[i]));
        let p = [0, 1, 2].map(|i| c.eye[i] + rd[i] * 3.3);
        let q = c.project(p, w / h).unwrap_or([9., 9.]);
        assert!(
            (q[0] * w - fc[0]).abs() < 0.05 && (q[1] * h - fc[1]).abs() < 0.05,
            "{q:?}"
        );
        // Behind the camera: nowhere.
        let behind = [0, 1, 2].map(|i| 2. * c.eye[i] - c.at[i]);
        assert!(c.project(behind, 1.6).is_none());
    }
}
