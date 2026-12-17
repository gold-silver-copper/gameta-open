//! The sprites of the whole screen: discs, rings, strokes and boxes with their light, one instanced call for each clip.
use gpu::{Gpu, Rect, wgpu};
use std::ops::Range;
use universe as sc;

const INSTANCE: usize = 56;
const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Float32x2
];
const SHADER: &str = include_str!("sprites.wgsl");

/// Sprites that share a clip.
struct Run {
    clip: Rect,
    range: Range<u32>,
}

/// Draws the scenes' sprites: one instanced call for each scene shown.
pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    buffer: Option<wgpu::Buffer>,
    bytes: Vec<u8>,
    runs: Vec<Run>,
    screen: [f32; 2],
}

impl Renderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let to_target = if format.is_srgb() {
            "fn to_target(c: vec3<f32>) -> vec3<f32> { return srgb_decode(c); }"
        } else {
            "fn to_target(c: vec3<f32>) -> vec3<f32> { return c; }"
        };
        let module = gpu::wgsl::module(device, "atlas stage", &[to_target, SHADER]);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atlas stage"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        // Light adds; a body covers what is behind it.
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("atlas stage"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTRIBUTES,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            buffer: None,
            bytes: Vec::new(),
            runs: Vec::new(),
            screen: [1., 1.],
        }
    }

    /// Begin a frame's sprites for a picture of `size` physical pixels.
    pub fn begin(&mut self, size: [u32; 2]) {
        self.bytes.clear();
        self.runs.clear();
        self.screen = size.map(|v| v.max(1) as f32);
    }

    fn push(&mut self, s: &sc::Sprite, alpha: f32) {
        let shape = match s.shape {
            sc::Shape::Disc => 0.,
            sc::Shape::Ring => 1.,
            sc::Shape::Line => 2.,
            sc::Shape::Box => 3.,
        };
        let thick = if s.shape == sc::Shape::Ring {
            s.b[0]
        } else {
            0.
        };
        let b = if s.shape == sc::Shape::Ring {
            [0.; 2]
        } else {
            s.b
        };
        let [r, g, bl] = s.color;
        let all = [
            s.a[0],
            s.a[1],
            b[0],
            b[1],
            s.size,
            s.glow,
            shape,
            thick,
            r,
            g,
            bl,
            (s.alpha * alpha).clamp(0., 1.),
            self.screen[0],
            self.screen[1],
        ];
        for v in all {
            self.bytes.extend(v.to_ne_bytes());
        }
    }

    fn run(&mut self, clip: Rect, start: usize) {
        let end = self.bytes.len() / INSTANCE;
        if end > start {
            self.runs.push(Run {
                clip,
                range: start as u32..end as u32,
            });
        }
    }

    /// A scene's sprites inside `rect` (physical pixels), `alpha` of the way in.
    pub fn stage(&mut self, stage: &sc::Stage, rect: Rect, alpha: f32) {
        let start = self.bytes.len() / INSTANCE;
        let unit = rect.w / sc::WIDTH;
        let at = |p: [f32; 2]| [rect.x + p[0] * unit, rect.y + p[1] * unit];
        for s in &stage.sprites {
            let mut s = *s;
            s.a = at(s.a);
            s.size *= unit;
            match s.shape {
                sc::Shape::Ring => s.b = [s.b[0] * unit, 0.],
                sc::Shape::Disc => {}
                sc::Shape::Line | sc::Shape::Box => s.b = at(s.b),
            }
            // Nothing thinner than a pixel and a half: small tiles keep their lines.
            if matches!(s.shape, sc::Shape::Line) {
                s.size = s.size.max(0.6);
            }
            self.push(&s, alpha);
        }
        self.run(rect, start);
    }

    /// A plot's series inside `rect`, its inner area (physical pixels at `k` a logical one).
    pub fn plot(&mut self, plot: &sc::Plot, rect: Rect, k: f32, alpha: f32) {
        let a = rect;
        let start = self.bytes.len() / INSTANCE;
        let line = |a: [f32; 2], b: [f32; 2], half: f32, color: sc::Rgb, alpha: f32, glow: f32| {
            sc::Sprite {
                shape: sc::Shape::Line,
                a,
                b,
                size: half,
                color,
                alpha,
                glow,
            }
        };
        let frame = [
            line(
                [a.x, a.bottom()],
                [a.right(), a.bottom()],
                0.6 * k,
                sc::ink::DIM,
                0.9,
                0.,
            ),
            line(
                [a.x, a.y],
                [a.x, a.bottom()],
                0.6 * k,
                sc::ink::DIM,
                0.9,
                0.,
            ),
        ];
        for s in &frame {
            self.push(s, alpha);
        }
        self.run(rect, start);
        let start = self.bytes.len() / INSTANCE;
        let (xs, ys) = (plot.x.max - plot.x.min, plot.y.max - plot.y.min);
        let at = |p: [f64; 2]| {
            [
                a.x + a.w * ((p[0] - plot.x.min) / xs) as f32,
                a.bottom() - a.h * ((p[1] - plot.y.min) / ys) as f32,
            ]
        };
        // What was measured first, the law's line over it.
        let measured = plot.series.iter().filter(|s| !s.theory);
        for s in measured.chain(plot.series.iter().filter(|s| s.theory)) {
            let color = s.color;
            let (half, glow) = if s.theory {
                (0.8 * k, 0.15)
            } else {
                (1.5 * k, 0.4)
            };
            match s.trace {
                sc::Trace::Line => {
                    for pair in s.points.windows(2) {
                        if let [p, q] = pair {
                            self.push(&line(at(*p), at(*q), half, color, 1., glow), alpha);
                        }
                    }
                }
                sc::Trace::Dots => {
                    for p in &s.points {
                        let dot = sc::Sprite {
                            shape: sc::Shape::Disc,
                            a: at(*p),
                            b: [0.; 2],
                            size: 3.2 * k,
                            color,
                            alpha: 1.,
                            glow: 1.2,
                        };
                        self.push(&dot, alpha);
                    }
                }
                sc::Trace::Bars => {
                    let width = match s.points.as_slice() {
                        [p, q, ..] => (at(*q)[0] - at(*p)[0]).abs(),
                        _ => 6. * k,
                    };
                    for p in &s.points {
                        let top = at(*p);
                        if a.bottom() - top[1] < 0.5 {
                            continue;
                        }
                        let bar = sc::Sprite {
                            shape: sc::Shape::Box,
                            a: [top[0] - width * 0.42, top[1]],
                            b: [top[0] + width * 0.42, a.bottom()],
                            size: 1.5 * k,
                            color,
                            alpha: 0.8,
                            glow: 0.5,
                        };
                        self.push(&bar, alpha);
                    }
                }
                sc::Trace::Rule => {
                    for p in &s.points {
                        let x = at(*p)[0];
                        self.push(
                            &line([x, a.y], [x, a.bottom()], 0.7 * k, color, 0.75, glow * 0.6),
                            alpha,
                        );
                    }
                }
                sc::Trace::Level => {
                    for p in &s.points {
                        let y = at(*p)[1];
                        self.push(
                            &line([a.x, y], [a.right(), y], 0.7 * k, color, 0.75, glow * 0.6),
                            alpha,
                        );
                    }
                }
            }
        }
        self.run(a, start);
    }

    /// A model's stage inside `rect`, cut to `clip` (physical pixels).
    pub fn stage_clipped(&mut self, stage: &sc::Stage, rect: Rect, clip: Rect) {
        self.stage(stage, rect, 1.);
        if let Some(last) = self.runs.last_mut() {
            last.clip = clip;
        }
    }

    /// Sprites laid out in logical pixels, drawn at `k` physical pixels each, inside `clip`.
    pub fn shapes(&mut self, sprites: &[sc::Sprite], k: f32, clip: Rect) {
        let start = self.bytes.len() / INSTANCE;
        for s in sprites {
            let mut s = *s;
            s.a = [s.a[0] * k, s.a[1] * k];
            s.size *= k;
            match s.shape {
                sc::Shape::Ring => s.b = [s.b[0] * k, 0.],
                sc::Shape::Disc => {}
                sc::Shape::Line | sc::Shape::Box => s.b = [s.b[0] * k, s.b[1] * k],
            }
            self.push(&s, 1.);
        }
        self.run(clip, start);
    }

    /// Send the frame's sprites; call before the pass that draws them.
    pub fn send(&mut self, gpu: &Gpu) {
        if self.bytes.is_empty() {
            return;
        }
        let need = self.bytes.len() as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < need) {
            self.buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("atlas stage"),
                size: need.next_power_of_two().max(1 << 16),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.buffer {
            gpu.queue.write_buffer(buffer, 0, &self.bytes);
        }
    }

    /// How many runs have been laid out so far: where a later [`Renderer::draw`] may start.
    pub fn runs(&self) -> usize {
        self.runs.len()
    }

    /// The runs `from..to` of the frame's sprites.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, from: usize, to: usize) {
        let Some(buffer) = &self.buffer else { return };
        let Some(runs) = self.runs.get(from..to.min(self.runs.len())) else {
            return;
        };
        if runs.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        let [w, h] = self.screen;
        for run in runs {
            let c = run.clip.intersect(&Rect::new(0., 0., w, h));
            let (x, y) = (c.x.floor().max(0.) as u32, c.y.floor().max(0.) as u32);
            let cw = (c.right().ceil() as u32).min(w as u32).saturating_sub(x);
            let ch = (c.bottom().ceil() as u32).min(h as u32).saturating_sub(y);
            if cw == 0 || ch == 0 {
                continue;
            }
            pass.set_scissor_rect(x, y, cw, ch);
            pass.draw(0..6, run.range.clone());
        }
    }
}
