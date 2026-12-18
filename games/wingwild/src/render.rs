use crate::{
    climate,
    drainage::lakes::{Chain, TARNS},
    plumage::Mesh,
    range::Range,
    settings::Graphics,
};
use glam::{IVec2, Mat4, Vec2, Vec3, Vec3Swizzles};
use gpu::{Dynamic, Gpu, Paint, Painter, Surface, depth, post, shadow, wgpu::*};

#[path = "horizon.rs"]
mod horizon;
use horizon::{Land, Part};

const SUN_SIZE: u32 = 2048;
const MIRROR: [u32; 2] = [640, 360];
// Same layout as View in light.wgsl.
type Globals = [[f32; 4]; 49];

#[derive(Clone, Copy)]
struct Mirror {
    stage: f32,
    north: f32,
    south: f32,
    strength: f32,
}

impl Mirror {
    const SEA: Self = Self {
        stage: 0.,
        north: 0.,
        south: 0.,
        strength: 1.,
    };

    fn select(self, r: Range, view: &View) -> Self {
        if r.vale.is_none() || r.profile().is_some() {
            return Self::SEA;
        }
        // Estimate screen coverage, not distance to the lake centre. Stagger
        // the rays so a thin strip at grazing incidence doesn't vote by rows.
        let chain = Chain::new(r);
        let shelves = chain.shelves();
        let mut hits = [0; TARNS + 1];
        let rays = view.relative_clip().inverse();
        for i in 0..256 {
            let x = (i as f32 + 0.5) / 128. - 1.;
            let y = ((i * 159 % 256) as f32 + 0.5) / 128. - 1.;
            let ray = rays.project_point3(Vec3::new(x, y, 1.));
            if ray.y >= 0. {
                continue;
            }
            // Descending stages: the first wet hit hides the lower ones.
            for ((level, z), count) in shelves.iter().zip(&mut hits) {
                if view.eye.y <= *level {
                    continue;
                }
                let p = view.eye.xz() + ray.xz() * ((*level - view.eye.y) / ray.y);
                if z.contains(&p.y) && chain.open_water(r, p) {
                    *count += 1;
                    break;
                }
            }
        }
        // Keep the sea for tiny glimpses. Give the incumbent a margin,
        // fading through sky rather than ever interpolating plane heights.
        let mut target = Self::SEA;
        let mut best = 2;
        for ((stage, z), count) in shelves.into_iter().zip(hits) {
            let bonus = if stage == self.stage {
                count / 4 + 1
            } else {
                0
            };
            let score = count + bonus;
            if score > best {
                best = score;
                target = Self {
                    stage,
                    north: *z.start(),
                    south: *z.end(),
                    strength: 0.,
                };
            }
        }
        if target.stage == self.stage {
            target.strength = (self.strength + 0.125).min(1.);
        } else {
            if self.strength > 0.125 {
                target = self;
            }
            target.strength = (self.strength - 0.125).max(0.);
        }
        target
    }
}
fn caps(r: Range, view: &View) -> [[f32; 4]; 26] {
    use glam::{FloatExt, vec2};
    let mut out = [[0.; 4]; 26];
    // cap_grid.z (tile size) is zero only for an inactive grid. Keep w
    // independent of the weather, including on early returns.
    let [grid, tiles @ ..] = &mut out;
    let economy = f32::from(view.graphics == Graphics::Economy);
    *grid = [0., 0., 0., economy];
    if r.ocean || r.heat() <= 0. || view.time <= 12. {
        return out;
    }
    // Approximate the cloud-level displacement with one common lean so
    // every site remains in its shader cell, even in stronger winds.
    let lean = r.lean(850.);
    let min = Range::tile(view.eye.xz() - lean) - Vec2::splat(2.);
    let corner = min * crate::range::TILE + lean;
    *grid = [corner.x, corner.y, crate::range::TILE, economy];
    for (i, slot) in tiles.iter_mut().enumerate() {
        let tile = min + vec2((i % 5) as f32, (i / 5) as f32);
        let Some(foot) = r.anchor(tile, |p| (p + lean).distance(view.eye.xz()) < 1040.) else {
            continue;
        };
        let center = foot + lean;
        let range = 1. - center.distance(view.eye.xz()).smoothstep(750., 1040.);
        let height = crate::range::CLOUD_BASE - r.floor(foot);
        // The cap indicates the feeder below, not the delayed pulse aloft.
        let strength = r
            .activity(foot, crate::wild::KETTLE_HEIGHT, view.time)
            .smoothstep(0.38, 1.4)
            * range
            * view.time.smoothstep(12., 36.)
            * height.smoothstep(0., 150.);
        *slot = [center.x, center.y, strength, r.scatter(tile)];
    }
    out
}
impl View {
    // The perspective projection maps the eye to (0, 0, near, 0).
    // Keep the original depth row and remove world-space translation
    // before the shader transforms eye-relative Vale vertices.
    fn relative_clip(&self) -> Mat4 {
        let mut clip = self.clip;
        clip.w_axis = glam::Vec4::Z * (self.clip * self.eye.extend(1.)).z;
        clip
    }
}

fn globals(view: &View, r: Range, sun: Mat4, mirror: Mirror) -> Globals {
    let [sea0, sea1, sea2] = crate::ocean::waves(r, view.time);
    let clip = if r.vale.is_some() {
        view.relative_clip()
    } else {
        view.clip
    };
    let [a, b, c, d] = clip.to_cols_array_2d();
    let [sx, sy, sz, sw] = sun.to_cols_array_2d();
    // light.wgsl's fetch() repeats Vale::sea_exposure about this gate.
    let gate = r.profile().map_or_else(
        || r.vale.map_or(Vec2::ZERO, |v| v.gate),
        |w| Vec2::new(w.warmth, w.moisture),
    );
    let common = [
        a,
        b,
        c,
        d,
        view.eye.extend(view.time).to_array(),
        view.bird.extend(view.span).to_array(),
        view.sun.extend(view.phase).to_array(),
        if r.ocean {
            [0.27, 0.41, 0.24, 4.]
        } else if r.canyon {
            [0.72, 0.34, 0.15, 3.]
        } else if let Some(world) = r.profile() {
            [
                0.53 - 0.43 * world.moisture,
                0.31 + 0.14 * world.moisture,
                0.13 + 0.12 * world.moisture,
                5.,
            ]
        } else if r.vale.is_some() {
            [0.29, 0.43, 0.20, 2.]
        } else {
            match r.seed % 3 {
                0 => [0.09, 0.49, 0.37, 0.],
                1 => [0.60, 0.31, 0.36, 1.],
                _ => [0.22, 0.40, 0.22, 2.],
            }
        },
        sx,
        sy,
        sz,
        sw,
        [
            r.prevailing().x,
            r.prevailing().y,
            view.travel,
            crate::range::gust_phase(view.time),
        ],
        r.weather_line(view.eye.xz(), view.time).unwrap_or_default(),
        [0., f32::from(r.vale.is_some()), gate.x, gate.y],
        view.wash,
        sea0,
        sea1,
        sea2,
        r.glacier(),
        view.seasons,
    ];
    let mut data = [[0.; 4]; 49];
    let [scene @ .., plane, survey] = &mut data;
    *survey = climate::mapping(view.eye.xz());
    *plane = [mirror.stage, mirror.north, mirror.south, mirror.strength];
    for (slot, value) in scene
        .iter_mut()
        .zip(common.into_iter().chain(caps(r, view)))
    {
        *slot = value;
    }
    data
}

// Bake the four f32 hashes of each common noise cell once, not the interpolated
// field. The sky march and the three rock projections share this same table.
fn lattice(g: &Gpu, module: &ShaderModule) -> Result<TextureView, String> {
    let d = &g.device;
    let format = TextureFormat::Rgba32Uint;
    let table = gpu::texture(
        d,
        "noise corners",
        [1024; 2], // Twice latticeRadius in light.wgsl.
        1,
        format,
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
    );
    let pipe = d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("noise corners"),
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some("lattice_vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("lattice_fragment"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    });
    g.check()?;
    let mut encoder = d.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(post::color(&table, Some(Color::BLACK)))],
            ..Default::default()
        });
        pass.set_pipeline(&pipe);
        pass.draw(0..3, 0..1);
    }
    g.queue.submit([encoder.finish()]);
    g.check()?;
    Ok(table)
}

// A periodic field of overlapping domes, with the local outward gradient
// packed beside the shape. Bake once, not on world or weather changes. A
// trilinear fetch then replaces a 3-D neighbourhood search AND a light probe.
const CLOUD_SIDE: i32 = 64;

fn puff_index(x: i32, y: i32, z: i32) -> usize {
    let n = CLOUD_SIDE;
    (x.rem_euclid(n) + n * (y.rem_euclid(n) + n * z.rem_euclid(n))) as usize
}

fn domes(count: i32, seed: u32) -> Vec<f32> {
    let mut field = vec![0.; CLOUD_SIDE.pow(3) as usize];
    let mut rng = seed::Rng::new(u64::from(seed));
    let mut roll = || rng.unit();
    let pitch = CLOUD_SIDE as f32 / count as f32;
    for i in 0..count.pow(3) {
        let cell = Vec3::new(
            (i % count) as f32,
            (i / count % count) as f32,
            (i / (count * count)) as f32,
        );
        let p = (cell + Vec3::new(roll(), roll(), roll())) * pitch;
        let radius = pitch * (0.65 + 0.29 * roll());
        let scale = radius.recip().powi(2);
        let extent = Vec3::splat(radius);
        let lo = (p - extent).ceil().as_ivec3();
        let hi = (p + extent).floor().as_ivec3();
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                let row = 1. - scale * ((z as f32 - p.z).powi(2) + (y as f32 - p.y).powi(2));
                if row <= 0. {
                    continue;
                }
                for x in lo.x..=hi.x {
                    let dome = row - scale * (x as f32 - p.x).powi(2);
                    if let Some(v) = field.get_mut(puff_index(x, y, z)) {
                        *v = dome.max(*v);
                    }
                }
            }
        }
    }
    field
}

fn puffs() -> Vec<[u8; 4]> {
    let mut shape = domes(5, 0xd172b);
    for (a, b) in shape.iter_mut().zip(domes(11, 0xafeed)) {
        *a = 0.75 * *a + 0.25 * b;
    }
    let mut volume = Vec::with_capacity(shape.len());
    let value = |x, y, z| shape.get(puff_index(x, y, z)).map_or(0., |&v| v);
    let encode = |diff: f32| ((0.5 + 1.8 * diff) * 255.).round() as u8;
    for z in 0..CLOUD_SIDE {
        for y in 0..CLOUD_SIDE {
            for x in 0..CLOUD_SIDE {
                volume.push([
                    (255. * value(x, y, z)).round() as u8,
                    encode(value(x - 1, y, z) - value(x + 1, y, z)),
                    encode(value(x, y - 1, z) - value(x, y + 1, z)),
                    encode(value(x, y, z - 1) - value(x, y, z + 1)),
                ]);
            }
        }
    }
    volume
}

fn cloud_texture(g: &Gpu) -> (TextureView, Sampler) {
    let side = CLOUD_SIDE as u32;
    let size = Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: side,
    };
    let texture = g.device.create_texture(&TextureDescriptor {
        label: Some("cloud relief"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D3,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    g.queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&puffs()),
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * side),
            rows_per_image: Some(side),
        },
        size,
    );
    let sampler = g.device.create_sampler(&SamplerDescriptor {
        label: Some("cloud relief"),
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        address_mode_w: AddressMode::Repeat,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..Default::default()
    });
    (texture.create_view(&Default::default()), sampler)
}

struct Pass {
    pipe: RenderPipeline,
    group: BindGroup,
    shadow: bool,
}
impl Pass {
    fn draw(
        &self,
        mut pass: RenderPass<'_>,
        land: &Land,
        sea: Option<(&Land, Vec3)>,
        (moving, vertices): (&Dynamic, std::ops::Range<u32>),
        horizon: &horizon::Cache,
        clip: Mat4,
    ) {
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(0, &self.group, &[]);
        if let Some((grid, eye)) = sea {
            land.draw(&mut pass, clip, |part| part < Part::Bed);
            // Swell xz is already eye-relative. Keep the full bed under it:
            // discards in the marsh and troughs still reveal real geometry.
            let offset = Vec3::new(eye.x, 0., eye.z);
            grid.draw(&mut pass, clip * Mat4::from_translation(offset), |_| true);
            land.draw(&mut pass, clip, |part| part == Part::Bed);
        } else {
            land.draw(&mut pass, clip, |part| {
                // The mirror plane is never below sea level. The sun
                // still sees the whole bed, independent of camera visibility.
                matches!(part, Part::Forest | Part::Ground) || (self.shadow && part == Part::Bed)
            });
        }
        if let Some(buffer) = moving.buffer() {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(vertices, 0..1);
        }
        horizon.draw(&mut pass, clip);
        if sea.is_some() {
            land.draw(&mut pass, clip, |part| part == Part::Sky);
        }
    }
}

pub struct Layers {
    /// Moving vertices common to the main and mirrored views.
    pub shared: std::ops::Range<u32>,
    /// Nearby botany; the depth shader accepts only solid talus.
    pub casters: std::ops::Range<u32>,
}

// Budget pixels rather than width: ultrawide and portrait windows get the
// same work limit. The camera still uses the exact window aspect ratio.
fn scene_size(size: [u32; 2], graphics: Graphics) -> [u32; 2] {
    let cap = match graphics {
        Graphics::Full => return size,
        Graphics::Balanced => 1280. * 720.,
        Graphics::Economy => 960. * 540.,
    };
    let [w, h] = size.map(f64::from);
    if w * h <= cap {
        return size;
    }
    let scale = (cap / (w * h)).sqrt();
    size.map(|n| ((f64::from(n) * scale) as u32).max(1))
}

const UPSCALE: &str = "
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
struct Vertex {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> Vertex {
    return Vertex(fullscreen(i), fullscreen_uv(i));
}
@fragment fn fs(v: Vertex) -> @location(0) vec4f {
    return textureSample(scene, linear_sampler, v.uv);
}";

enum Output {
    Direct,
    Resolve(TextureView),
    Upscale(TextureView, BindGroup),
}

struct Targets {
    graphics: Graphics,
    depth: TextureView,
    output: Output,
}
impl Targets {
    fn new(d: &Device, surface: &Surface, graphics: Graphics, upscale: &RenderPipeline) -> Self {
        let window = surface.size();
        let size = scene_size(window, graphics);
        let color = |samples, usage| {
            gpu::texture(
                d,
                "sky",
                size,
                samples,
                surface.format(),
                TextureUsages::RENDER_ATTACHMENT | usage,
            )
        };
        let (samples, output) = if graphics == Graphics::Full {
            (4, Output::Resolve(color(4, TextureUsages::empty())))
        } else if size == window {
            (1, Output::Direct)
        } else {
            let scene = color(1, TextureUsages::TEXTURE_BINDING);
            let group = post::bind(
                d,
                "upscale",
                &upscale.get_bind_group_layout(0),
                &[
                    BindingResource::TextureView(&scene),
                    BindingResource::Sampler(&post::sampler_linear(d, "upscale")),
                ],
            );
            (1, Output::Upscale(scene, group))
        };
        Self {
            graphics,
            depth: depth::texture(d, size, samples, TextureUsages::empty()),
            output,
        }
    }
}

pub struct Canvas {
    gpu: Gpu,
    surface: Surface,
    targets: Option<Targets>,
    globals: Buffer,
    main: Pass,
    full: Pass,
    upscale: RenderPipeline,
    sunlight: Pass,
    reflection: Pass,
    sun_depth: TextureView,
    mirror_depth: TextureView,
    mirror: TextureView,
    plane: Mirror,
    land: Land,
    /// The ocean's eye-relative swell grid, reused as the Vale's sea.
    sea: Option<Land>,
    horizon: horizon::Cache,
    moving: Dynamic,
    weather: Texture,
    climate_key: Option<(u32, IVec2)>,
    reef: Texture,
    chart_seed: Option<u32>,
    installed: Option<Vec2>,
    terrain: Option<work::Pool<IVec2, Land>>,
    painter: Painter,
}
impl Canvas {
    pub fn new(ctx: &window::Ctx) -> Result<Self, String> {
        let (gpu, surface) = Surface::open(ctx, &gpu::Options::default())?;
        let d = &gpu.device;
        let module = d.create_shader_module(include_wgsl!("light.wgsl"));
        gpu.check()?;
        let globals = post::uniform_buffer(d, "weather", size_of::<Globals>() as u64);
        let sun_depth = depth::texture(d, [SUN_SIZE; 2], 1, TextureUsages::TEXTURE_BINDING);
        let mirror = gpu::texture(
            d,
            "lake",
            MIRROR,
            1,
            TextureFormat::Rgba8Unorm,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        );
        let mirror_depth = depth::texture(d, MIRROR, 1, TextureUsages::empty());
        let pipeline = |vs: &'static str,
                        fs: Option<(&str, TextureFormat)>,
                        samples,
                        resources: &[BindingResource<'_>]|
         -> Result<Pass, String> {
            let targets = [fs.map(|(_, format)| format.into())];
            let pipe = d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[Some(VertexBufferLayout {
                        array_stride: 28,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(depth::state(
                    true,
                    if fs.is_none() {
                        CompareFunction::Less
                    } else {
                        depth::NEARER
                    },
                )),
                multisample: MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: fs.map(|(entry, _)| FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            });
            gpu.check()?;
            let group = post::bind(d, vs, &pipe.get_bind_group_layout(0), resources);
            Ok(Pass {
                pipe,
                group,
                shadow: fs.is_none(),
            })
        };
        let light_filter = shadow::sampler(d, "light", CompareFunction::LessEqual);
        let water_filter = post::sampler_linear(d, "wave");
        let corners = lattice(&gpu, &module)?;
        let (clouds, repeat) = cloud_texture(&gpu);
        let map = |name, side, format| {
            d.create_texture(&TextureDescriptor {
                label: Some(name),
                size: Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let reef = map(
            "reef chart",
            crate::provinces::CHART_SIDE,
            TextureFormat::R8Unorm,
        );
        let chart = reef.create_view(&Default::default());
        let weather = map("climate", climate::SIDE, TextureFormat::Rgba8Unorm);
        let survey = weather.create_view(&Default::default());
        let bindings = [
            globals.as_entire_binding(),
            BindingResource::TextureView(&corners),
            BindingResource::TextureView(&survey),
            BindingResource::Sampler(&water_filter),
            BindingResource::TextureView(&sun_depth),
            BindingResource::Sampler(&light_filter),
            BindingResource::TextureView(&mirror),
            BindingResource::TextureView(&clouds),
            BindingResource::Sampler(&repeat),
            BindingResource::TextureView(&chart),
        ];
        let sunlight = pipeline("shadow_vertex", None, 1, &[globals.as_entire_binding()])?;
        let reflection = pipeline(
            "mirror_vertex",
            Some(("mirror_fragment", TextureFormat::Rgba8Unorm)),
            1,
            &[
                globals.as_entire_binding(),
                BindingResource::TextureView(&corners),
                BindingResource::TextureView(&survey),
                BindingResource::Sampler(&water_filter),
            ],
        )?;
        let fragment = Some(("fragment", surface.format()));
        let main = pipeline("vertex", fragment, 1, &bindings)?;
        let full = pipeline("vertex", fragment, 4, &bindings)?;
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("upscale"),
            entries: &[post::picture(0, true), post::sampler(1)],
        });
        let upscale = post::pipeline(
            d,
            "upscale",
            &layout,
            &gpu::wgsl::module(d, "upscale", &[UPSCALE]),
            "fs",
            surface.format().into(),
        );
        let painter = Painter::new(d, surface.format());
        gpu.check()?;
        Ok(Self {
            gpu,
            surface,
            globals,
            main,
            sunlight,
            reflection,
            sun_depth,
            mirror_depth,
            mirror,
            plane: Mirror::SEA,
            targets: None,
            full,
            upscale,
            painter,
            installed: None,
            terrain: None,
            land: Land::new(),
            sea: None,
            horizon: horizon::Cache::default(),
            moving: Dynamic::new("birds", BufferUsages::VERTEX),
            reef,
            chart_seed: None,
            weather,
            climate_key: None,
        })
    }
    /// A different seed or biome can share the exact grid centre. Join
    /// both world-specific workers before the new world's first upload.
    pub fn retarget(&mut self) {
        self.plane = Mirror::SEA;
        self.climate_key = None;
        self.terrain = None;
        self.installed = None;
        self.horizon = horizon::Cache::default();
    }
    pub fn draw(
        &mut self,
        ctx: &mut window::Ctx,
        r: Range,
        view: View,
        mesh: &Mesh,
        layers: Layers,
        paint: Paint,
    ) -> Result<(), String> {
        let g = &self.gpu;
        let size = ctx.size();
        if size != self.surface.size() {
            self.surface.resize(g, size)?;
            self.targets = None;
        }
        let Some(frame) = self.surface.frame(g)? else {
            ctx.retry_later();
            return Ok(());
        };
        let graphics = view.graphics;
        let cache = &mut self.targets;
        if cache.as_ref().is_some_and(|t| t.graphics != graphics) {
            *cache = None;
        }
        let create = || Targets::new(&g.device, &self.surface, graphics, &self.upscale);
        let targets = cache.get_or_insert_with(create);
        let center = if r.canyon || r.ocean {
            // Fixed gorge strips, rock bridges and the surrounding plateau
            // are generated once; only the clipmap habitats track the eye.
            Vec2::ZERO
        } else {
            // Give the worker a head start for the next snap. With 16 m
            // of rounding and 12 m lead the pilot remains
            // inside the 40 m fine ring even immediately after a reversal.
            let lead = (view.travel_velocity * 0.14).clamp_length_max(12.);
            ((view.bird.xz() + lead) / 32.).round() * 32.
        };
        let cold = self.installed.is_none();
        let origin = climate::origin(view.eye.xz());
        if r.vale.is_some() && self.climate_key != Some((r.seed, origin)) {
            g.queue.write_texture(
                self.weather.as_image_copy(),
                &climate::pixels(r, origin),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * climate::SIDE),
                    rows_per_image: None,
                },
                self.weather.size(),
            );
            self.climate_key = Some((r.seed, origin));
        }
        // The reef is visible from the mainland. Refresh once per world,
        // never per camera snap or per frame, and retain it on a restart.
        if r.profile().is_none() && r.vale.is_some() && self.chart_seed != Some(r.seed) {
            g.queue.write_texture(
                self.reef.as_image_copy(),
                &crate::provinces::reef_chart(r),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(crate::provinces::CHART_SIDE),
                    rows_per_image: None,
                },
                self.reef.size(),
            );
            self.chart_seed = Some(r.seed);
        }
        let terrain = self.terrain.get_or_insert_with(|| {
            let gpu = g.clone();
            work::Pool::new(
                "watershed",
                1,
                work::Budget::process(),
                move |key: &IVec2| {
                    let center = key.as_vec2();
                    let mut mesh = Mesh::default();
                    mesh.landscape(r, center);
                    Land::upload(&gpu, mesh, r.vale.map(|_| center))
                },
            )
        });
        if cold {
            terrain.ask([center.as_ivec2()]);
        }
        self.horizon.target(r, center);
        // Only one build outstanding. Skip intervening snaps and never
        // replace a better mesh with a late result after a reversal.
        if cold || terrain.idle() {
            let ready = if cold {
                terrain.finish()
            } else {
                terrain.take()
            };
            for result in ready {
                let work::Done::Built(key, land) = result else {
                    return Err("terrain worker failed".into());
                };
                let built = key.as_vec2();
                if self
                    .installed
                    .is_none_or(|p| built.distance_squared(center) < p.distance_squared(center))
                {
                    self.land = land;
                    self.installed = Some(built);
                }
            }
            if self.installed != Some(center) {
                terrain.ask([center.as_ivec2()]);
            }
        }
        self.horizon.upload(g, self.installed, cold)?;
        self.moving.write(g, bytemuck::cast_slice(&mesh.0));
        // Eye-relative, so one upload serves every recentre. It replaces the
        // Vale's level plane: nothing lies under a trough to show through.
        let sea = if r.vale.is_some() {
            let grid = self.sea.get_or_insert_with(|| {
                let mut mesh = Mesh::default();
                crate::ocean::draw_vale(&mut mesh);
                Land::upload(g, mesh, Some(Vec2::ZERO))
            });
            Some((&*grid, view.eye))
        } else {
            None
        };
        let sun = shadow::sun_view(view.bird, view.sun, 490., SUN_SIZE, 1800.);
        self.plane = self.plane.select(r, &view);
        let data = globals(&view, r, sun.view_proj, self.plane);
        g.queue
            .write_buffer(&self.globals, 0, bytemuck::cast_slice(&data));
        let mut encoder = g.device.create_command_encoder(&Default::default());
        let Layers { shared, casters } = layers;
        // Terrain and talus cast sun shadows; the lake also mirrors the birds,
        // so a low glide over water shows the flyer that causes it.
        self.sunlight.draw(
            encoder.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(depth::cleared_to(&self.sun_depth, 1.)),
                ..Default::default()
            }),
            &self.land,
            None,
            (&self.moving, casters),
            &self.horizon,
            sun.view_proj,
        );
        if !r.ocean {
            self.reflection.draw(
                encoder.begin_render_pass(&RenderPassDescriptor {
                    color_attachments: &[Some(post::color(&self.mirror, Some(Color::TRANSPARENT)))],
                    depth_stencil_attachment: Some(depth::cleared(&self.mirror_depth)),
                    ..Default::default()
                }),
                &self.land,
                None,
                (&self.moving, shared.start..mesh.0.len() as u32),
                &self.horizon,
                view.clip
                    * Mat4::from_translation(Vec3::Y * (2. * self.plane.stage))
                    * Mat4::from_scale(Vec3::new(1., -1., 1.)),
            );
        }
        let (main, color, resolve) = match &targets.output {
            Output::Direct => (&self.main, &frame.view, None),
            Output::Resolve(msaa) => (&self.full, msaa, Some(&frame.view)),
            Output::Upscale(scene, _) => (&self.main, scene, None),
        };
        // Neither depth nor the multisample image is read after this pass.
        let mut attachment = post::color(color, Some(Color::BLACK));
        attachment.resolve_target = resolve;
        if resolve.is_some() {
            attachment.ops.store = StoreOp::Discard;
        }
        let mut depth = depth::cleared(&targets.depth);
        if let Some(ops) = &mut depth.depth_ops {
            ops.store = StoreOp::Discard;
        }
        main.draw(
            encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(attachment)],
                depth_stencil_attachment: Some(depth),
                ..Default::default()
            }),
            &self.land,
            sea,
            (&self.moving, 0..shared.end),
            &self.horizon,
            view.clip,
        );
        if let Output::Upscale(_, group) = &targets.output {
            let mut pass = post::pass(&mut encoder, "upscale", &frame.view, Some(Color::BLACK));
            pass.set_pipeline(&self.upscale);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.painter
            .draw(g, &mut encoder, (&frame.view, size), None, &[&paint]);
        g.queue.submit([encoder.finish()]);
        frame.present(g);
        g.check()?;
        Ok(())
    }
}
pub struct View {
    pub clip: Mat4,
    pub eye: Vec3,
    pub time: f32,
    pub travel: f32,
    pub bird: Vec3,
    pub travel_velocity: Vec2,
    pub span: f32,
    pub sun: Vec3,
    pub phase: f32,
    pub seasons: [f32; 4],
    pub graphics: Graphics,
    pub wash: [f32; 4],
}

#[test]
fn cloud_field_wraps_in_every_dimension() {
    let n = CLOUD_SIDE;
    for i in -n..=n {
        let j = puff_index(i, -i, 2 * i);
        assert!(j < n.pow(3) as usize);
        assert_eq!(j, puff_index(i + n, -i, 2 * i));
        assert_eq!(j, puff_index(i, -i - n, 2 * i));
        assert_eq!(j, puff_index(i, -i, 2 * i + n));
    }
}

#[test]
fn cloud_relief_faces_out_of_the_volume() {
    let v = puffs();
    let n = CLOUD_SIDE;
    assert_eq!(v.len(), n.pow(3) as usize);
    let mut slope = 0;
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let [_, r, s, t] = v[puff_index(x, y, z)];
                for (a, b, grad) in [
                    ((x - 1, y, z), (x + 1, y, z), r),
                    ((x, y - 1, z), (x, y + 1, z), s),
                    ((x, y, z - 1), (x, y, z + 1), t),
                ] {
                    let density = |(i, j, k)| v[puff_index(i, j, k)][0];
                    if density(a).abs_diff(density(b)) > 1 {
                        assert_eq!(density(a) > density(b), grad >= 128);
                        slope += 1;
                    }
                }
            }
        }
    }
    assert!(slope > 0);
}

#[test]
fn light_shader_is_valid() -> Result<(), String> {
    gpu::wgsl::check(include_str!("light.wgsl"))
}

#[test]
fn upscale_shader_is_valid() -> Result<(), String> {
    gpu::wgsl::check(&gpu::wgsl::join(&[UPSCALE]))
}

#[test]
fn scene_budget_preserves_aspect_and_never_enlarges_small_windows() {
    let budgets = [
        (Graphics::Balanced, 1280 * 720),
        (Graphics::Economy, 960 * 540),
    ];
    let windows = [
        [1, 1],
        [640, 360],
        [1365, 767],
        [1920, 1080],
        [3440, 1440],
        [2160, 3840],
    ];
    for size @ [w, h] in windows {
        assert_eq!(scene_size(size, Graphics::Full), size);
        for (preset, cap) in budgets {
            let [x, y] = scene_size(size, preset);
            assert!((1..=w).contains(&x) && (1..=h).contains(&y));
            assert!(x * y <= cap);
            assert!((x * h).abs_diff(y * w) <= w.max(h));
            if w * h <= cap {
                assert_eq!([x, y], size);
            }
        }
    }
}

#[test]
fn economy_only_changes_the_grid_flag_even_without_thermal_caps() {
    let f = crate::Flight::outing(47, crate::chorus::Mix::default());
    let mut land = f.land;
    land.set_heat(1.);
    for time in [0., 40.] {
        let (mut view, _) = f.camera(f.b, 1.);
        view.time = time;
        let mut full = globals(&view, land, Mat4::IDENTITY, Mirror::SEA);
        view.graphics = Graphics::Full;
        assert_eq!(full, globals(&view, land, Mat4::IDENTITY, Mirror::SEA));
        view.graphics = Graphics::Economy;
        let economy = globals(&view, land, Mat4::IDENTITY, Mirror::SEA);
        // WGSL View: 21 vec4s before cap_grid, then 25 thermal sites.
        assert_eq!(full[21][2] > 0., time > 12.);
        assert_eq!(full[21][3], 0.);
        full[21][3] = 1.;
        assert_eq!(full, economy);
    }
}
