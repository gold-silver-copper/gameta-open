use bytemuck::{Pod, Zeroable};
use engine::{
    Explore,
    clock::Clock,
    gfx::{Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, entries, uniform_entry},
    music::Levels,
    shader::Shaders,
};
use glam::Vec2;

pub struct Camera {
    pan: Vec2,
    zoom: f32,
    movement: f32,
}
impl Explore for Camera {
    fn new(_: f32) -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.,
            movement: 4.5,
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.pan += Vec2::new(-dx, dy) * 2. / h.max(1.) / self.zoom;
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * (steps * 0.12).exp()).clamp(0.6, 3.);
    }
    fn key(&mut self, key: &str, _: f32) {
        if let Ok(n @ 1..=5) = key.parse::<u8>() {
            self.movement = f32::from(n) - 0.5;
        }
    }
}

// Object-space Voronoi nuclei on two staggered rings and the foot.
fn nuclei() -> [[f32; 4]; 18] {
    std::array::from_fn(|i| {
        let a = i as f32 * std::f32::consts::TAU / 8. + if i >= 8 { 0.42 } else { 0. };
        let (r, y) = match i {
            0..=7 => (1., 0.35),
            8..=15 => (0.86, -0.29),
            _ => (0.28, -0.54),
        };
        let v = if i == 17 { -r } else { r };
        [v * a.cos(), y + 0.12 * (a * 3.).sin(), v * a.sin(), 0.]
    })
}
fn lattice() -> [f32; 4] {
    [1., 0., 0.5, 3_f32.sqrt() * 0.5]
}
// Nested tapered segments approximate a curling brush stroke.
fn curl() -> [[f32; 4]; 25] {
    std::array::from_fn(|i| {
        let f = i as f32 / 24.;
        let a = 2.98 - f * 4.65;
        let r = 0.54 - 0.34 * f;
        [r * a.cos(), r * a.sin(), 0.19 * (1. - f) + 0.023, f]
    })
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Settings {
    view: [f32; 4],
    basis: [f32; 4],
    sites: [[f32; 4]; 18],
    wave: [[f32; 4]; 25],
}

pub struct Print {
    stage: Stage,
    post: PostU,
    settings: Settings,
}
impl Frame for Print {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn glyphs(&self) -> &[Glyph] {
        &[]
    }
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
}
pub fn frame(clock: Clock, [w, h]: [u32; 2], levels: &Levels, e: Option<&Camera>) -> Print {
    let t = clock.t as f32;
    let bar = clock.bar as f32;
    let (view, fade) = e.map_or(
        (
            [0., 0., 1., bar / 10.],
            (t * 0.55).min(50. - bar).clamp(0., 1.),
        ),
        |c| ([c.pan.x, c.pan.y, c.zoom, c.movement], 1.),
    );
    let energy = levels.iter().copied().fold(0., f32::max);
    Print {
        stage: Stage {
            clock,
            ..Stage::default()
        },
        post: PostU {
            a: [fade, 0., 0.008, 0.],
            b: [t, 0.14 + 0.09 * energy, 0.54, 0.],
            c: [1. / w.max(1) as f32, 1. / h.max(1) as f32, 0., 0.],
            d: [0.; 4],
        },
        settings: Settings {
            view,
            basis: lattice(),
            sites: nuclei(),
            wave: curl(),
        },
    }
}
fn shaders() -> Shaders {
    Shaders::new()
        .with("paper", include_str!("paper.wgsl"))
        .with("kintsugi", include_str!("kintsugi.wgsl"))
        .with("kumiko", include_str!("kumiko.wgsl"))
        .with("ukiyo", include_str!("ukiyo.wgsl"))
}
pub struct Studio {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
}
impl Studio {
    pub fn new(gpu: &Gpu, name: &str) -> Self {
        let shaders = shaders();
        let len = size_of::<Settings>() as u64;
        let buf = gpu.empty(name, wgpu::BufferUsages::UNIFORM, len);
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
                entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT, false, len)],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &entries(&[buf.as_entire_binding()]),
        });
        let pipe = gpu.pipeline(PipeDesc::scene(
            gpu,
            name,
            &gpu.layout(name, &[&layout]),
            &shaders.module(gpu, name),
            "vs",
            "fs",
        ));
        Self { pipe, group, buf }
    }
}
impl Scene for Studio {
    type Frame = Print;
    fn prepare(
        &mut self,
        gpu: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        f: &Print,
        _: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&f.settings));
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &Print, _: [u32; 2]) {
        views.bind_frame(pass);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
#[test]
fn shaders_link() {
    engine::shader::validate(&shaders(), &["kintsugi", "kumiko", "ukiyo"]).unwrap();
}
#[test]
fn voronoi_nuclei_have_unique_interiors_and_shared_bisectors() {
    use glam::Vec4;
    let sites = nuclei().map(|v| Vec4::from_array(v).truncate());
    for p in sites {
        let q = sites
            .into_iter()
            .filter(|&q| q != p)
            .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            .unwrap();
        assert!(sites.iter().filter(|&&v| v.distance(p) < 0.25).count() == 1);
        let mid = (p + q) * 0.5;
        assert!((p.distance(mid) - q.distance(mid)).abs() < 1e-5);
        assert!(
            sites
                .iter()
                .all(|v| v.distance(mid) + 1e-5 >= p.distance(mid))
        );
    }
}
#[test]
fn cedar_cells_are_equilateral_and_tile_by_translation() {
    let m = glam::Mat2::from_cols_array(&lattice());
    for v in [Vec2::X, Vec2::Y, Vec2::X - Vec2::Y] {
        assert!(((m * v).length() - 1.).abs() < 1e-6);
    }
    let p = Vec2::new(0.35, 0.27);
    for i in -10..10 {
        let t = Vec2::new(i as f32, 1.);
        let local = m.inverse() * (m * (p + t));
        assert!((local - local.floor() - p).length() < 1e-5);
    }
}
#[test]
fn curl_tapers_without_gaps_or_reversals() {
    for pair in curl().windows(2) {
        let [x, y, r, _] = pair[0];
        let [u, v, s, _] = pair[1];
        assert!(r > s && s > 0. && x * v - y * u < 0.);
        assert!(x.hypot(y) > u.hypot(v));
        assert!((x - u).hypot(y - v) < r + s);
    }
}
