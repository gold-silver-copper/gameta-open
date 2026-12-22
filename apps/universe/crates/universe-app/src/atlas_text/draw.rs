//! Grayscale glyph masks in an R8 atlas. One instanced draw for a clipped page.
use crate::atlas_text::{
    equation::Rect,
    page::{Page, View},
};
use std::collections::HashMap;
use swash::{
    FontRef,
    scale::{Render, ScaleContext, Source},
    zeno::{Format, Vector},
};
use wgpu as w;
const SIDE: u32 = 2048;
const CAPACITY: &str = "visible glyphs exceed atlas capacity";
#[derive(Clone, Copy)]
struct Tile {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    left: i32,
    top: i32,
}
#[derive(Hash, Eq, PartialEq)]
struct Key {
    face: usize,
    id: u16,
    size: u32,
    phase: u8,
}
pub struct Renderer {
    pipeline: w::RenderPipeline,
    group: w::BindGroup,
    texture: w::Texture,
    tiles: HashMap<Key, Tile>,
    x: u32,
    y: u32,
    row: u32,
    scale: ScaleContext,
    fonts: Vec<FontRef<'static>>,
    quads: Vec<[f32; 12]>,
    buffer: Option<w::Buffer>,
    count: u32,
    clip: [u32; 4],
    /// Opacity of everything drawn, 0..=1 (a page fading in or out).
    pub alpha: f32,
    /// Linear RGB of fraction bars and other rules.
    pub rule: [f32; 3],
}
impl Renderer {
    pub fn new(
        device: &w::Device,
        queue: &w::Queue,
        format: w::TextureFormat,
    ) -> Result<Self, String> {
        let module = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("page glyphs"),
            source: w::ShaderSource::Wgsl(include_str!("text.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("page glyphs"),
            layout: None,
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[Some(w::VertexBufferLayout {
                    array_stride: 48,
                    step_mode: w::VertexStepMode::Instance,
                    attributes: &w::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(w::ColorTargetState {
                    format,
                    blend: Some(w::BlendState::ALPHA_BLENDING),
                    write_mask: w::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let texture = device.create_texture(&w::TextureDescriptor {
            label: Some("glyph masks"),
            size: extent(SIDE, SIDE),
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: w::TextureFormat::R8Unorm,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = device.create_bind_group(&w::BindGroupDescriptor {
            label: Some("glyph masks"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: w::BindingResource::TextureView(&view),
            }],
        });
        upload(queue, &texture, [0, 0], [1, 1], &[255]);
        let fonts = crate::atlas_text::TEXT_FACES
            .into_iter()
            .chain([crate::atlas_text::MATH_FACE])
            .map(|data| FontRef::from_index(data, 0).ok_or("invalid embedded font"))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            pipeline,
            group,
            texture,
            tiles: HashMap::new(),
            x: 1,
            y: 0,
            row: 1,
            scale: ScaleContext::new(),
            fonts,
            quads: Vec::new(),
            buffer: None,
            count: 0,
            clip: [0; 4],
            alpha: 1.,
            rule: crate::atlas_text::page::INK,
        })
    }
    fn tile(&mut self, queue: &w::Queue, key: Key) -> Result<Tile, String> {
        if let Some(t) = self.tiles.get(&key) {
            return Ok(*t);
        }
        let face = *self.fonts.get(key.face).ok_or("unregistered face")?;
        let mut scaler = self
            .scale
            .builder(face)
            .size(f32::from_bits(key.size))
            .hint(true)
            .build();
        let mut t = Tile {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            left: 0,
            top: 0,
        };
        if let Some(image) = Render::new(&[Source::Outline])
            .format(Format::Alpha)
            .offset(Vector::new(f32::from(key.phase) * 0.25, 0.))
            .render(&mut scaler, key.id)
        {
            let p = image.placement;
            if p.width > SIDE || p.height > SIDE {
                return Err("glyph exceeds atlas dimensions".into());
            }
            if self.x + p.width > SIDE {
                self.x = 0;
                self.y += self.row;
                self.row = 0
            }
            if self.y + p.height > SIDE {
                return Err(CAPACITY.into());
            }
            t = Tile {
                x: self.x,
                y: self.y,
                w: p.width,
                h: p.height,
                left: p.left,
                top: p.top,
            };
            if t.w > 0 && t.h > 0 {
                upload(queue, &self.texture, [t.x, t.y], [t.w, t.h], &image.data);
                self.x += t.w;
                self.row = self.row.max(t.h)
            }
        }
        self.tiles.insert(key, t);
        Ok(t)
    }
    fn clear_tiles(&mut self) {
        self.tiles.clear();
        (self.x, self.y, self.row) = (1, 0, 1);
    }
    /// Prepare a logical page for the physical target at `zoom` pixels per logical pixel.
    pub fn prepare(
        &mut self,
        device: &w::Device,
        queue: &w::Queue,
        page: &Page,
        view: View,
        size: [u32; 2],
        zoom: f32,
    ) -> Result<(), String> {
        if self.y + self.row > SIDE * 3 / 4 {
            self.clear_tiles();
        }
        let result = self.prepare_frame(device, queue, page, view, size, zoom);
        if matches!(&result, Err(e) if e == CAPACITY) {
            self.clear_tiles();
            return self.prepare_frame(device, queue, page, view, size, zoom);
        }
        result
    }
    fn prepare_frame(
        &mut self,
        device: &w::Device,
        queue: &w::Queue,
        page: &Page,
        view: View,
        size: [u32; 2],
        zoom: f32,
    ) -> Result<(), String> {
        self.count = 0;
        let [sw, sh] = size.map(|v| v.max(1) as f32);
        let scale = |r: Rect| Rect {
            x: r.x * zoom,
            y: r.y * zoom,
            width: r.width * zoom,
            height: r.height * zoom,
        };
        let r = scale(view.rect);
        if ![r.x, r.y, r.width, r.height, view.scroll, view.scroll_x]
            .into_iter()
            .all(f32::is_finite)
        {
            return Err("non-finite page viewport".into());
        }
        let cx = r.x.ceil().clamp(0., sw);
        let cy = r.y.ceil().clamp(0., sh);
        self.clip = [
            cx as u32,
            cy as u32,
            ((r.x + r.width).floor().clamp(cx, sw) - cx) as u32,
            ((r.y + r.height).floor().clamp(cy, sh) - cy) as u32,
        ];
        let mut quads = std::mem::take(&mut self.quads);
        quads.clear();
        let alpha = self.alpha.clamp(0., 1.);
        let mut quad = |rect: Rect, uv: [f32; 4], color: [f32; 3]| {
            if rect.x >= r.x + r.width
                || rect.x + rect.width <= r.x
                || rect.y >= r.y + r.height
                || rect.y + rect.height <= r.y
            {
                return;
            }
            let [u, v, du, dv] = uv;
            let [red, g, b] = color;
            quads.push([
                2. * rect.x / sw - 1.,
                1. - 2. * rect.y / sh,
                2. * rect.width / sw,
                -2. * rect.height / sh,
                u,
                v,
                du,
                dv,
                red,
                g,
                b,
                alpha,
            ])
        };
        let dy = r.y - view.scroll * zoom;
        let dx = r.x - view.scroll_x * zoom;
        for run in &page.runs {
            if run.vertical.start * zoom + dy > r.y + r.height + 1.
                || run.vertical.end * zoom + dy < r.y - 1.
            {
                continue;
            }
            for g in &run.glyphs {
                let y = (g.baseline * zoom + dy).round();
                let pixels = g.size * zoom;
                if !(0.0..=SIDE as f32).contains(&pixels) {
                    return Err("glyph size exceeds atlas capacity".into());
                }
                let x = ((g.x * zoom + dx) * 4.).round() * 0.25;
                let t = self.tile(
                    queue,
                    Key {
                        face: run.face,
                        id: g.id,
                        size: pixels.to_bits(),
                        phase: ((x - x.floor()) * 4.) as u8,
                    },
                )?;
                if t.w != 0 && t.h != 0 {
                    quad(
                        Rect {
                            x: x.floor() + t.left as f32,
                            y: y - t.top as f32,
                            width: t.w as f32,
                            height: t.h as f32,
                        },
                        [t.x as f32, t.y as f32, t.w as f32, t.h as f32],
                        run.color,
                    )
                }
            }
        }
        let rule = self.rule;
        for b in &page.rules {
            quad(
                Rect {
                    x: dx + b.x * zoom,
                    y: (dy + b.y * zoom).round(),
                    height: (b.height * zoom).max(1.),
                    width: b.width * zoom,
                },
                [0.; 4],
                rule,
            )
        }
        self.count = u32::try_from(quads.len()).map_err(|_| "too many glyphs")?;
        if !quads.is_empty() {
            let bytes = bytemuck::cast_slice(&quads);
            let need = bytes.len() as u64;
            if self.buffer.as_ref().is_none_or(|b| b.size() < need) {
                self.buffer = Some(device.create_buffer(&w::BufferDescriptor {
                    label: Some("page quads"),
                    size: need.next_power_of_two().max(4096),
                    usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }
            if let Some(buf) = &self.buffer {
                queue.write_buffer(buf, 0, bytes);
            }
        }
        self.quads = quads;
        Ok(())
    }
    pub fn draw(&self, pass: &mut w::RenderPass<'_>) {
        let [x, y, w, h] = self.clip;
        if w == 0 || h == 0 || self.alpha <= 0. || self.count == 0 {
            return;
        }
        if let Some(b) = &self.buffer {
            pass.set_scissor_rect(x, y, w, h);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, b.slice(..));
            pass.draw(0..6, 0..self.count)
        }
    }
}
fn extent(width: u32, height: u32) -> w::Extent3d {
    w::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}
fn upload(q: &w::Queue, t: &w::Texture, [x, y]: [u32; 2], [w, h]: [u32; 2], data: &[u8]) {
    q.write_texture(
        w::TexelCopyTextureInfo {
            texture: t,
            mip_level: 0,
            origin: w::Origin3d { x, y, z: 0 },
            aspect: w::TextureAspect::All,
        },
        data,
        w::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w),
            rows_per_image: None,
        },
        extent(w, h),
    )
}
