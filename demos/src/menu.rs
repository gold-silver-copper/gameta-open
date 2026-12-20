//! The menu: a card per demo and a "play all", drawn with one instanced
//! quad pipeline. Choosing a demo opens it over the menu in the same window;
//! the menu comes back when it ends (or the next one starts, playing all).

use crate::DEMOS;
use bytemuck::{Pod, Zeroable};
use engine::font;
use engine::shell::{Ctx, Ended, Input, Screen, Step};
use std::collections::VecDeque;
use std::time::Instant;
use winit::keyboard::{Key, NamedKey};

const THUMB: [u32; 2] = [640, 400];
const MAX_QUADS: usize = 8192;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Quad {
    rect: [f32; 4],
    colour: [f32; 4],
    params: [f32; 4],
    bits: [u32; 2],
    pad: [u32; 2],
}

fn panel(rect: [f32; 4], colour: [f32; 4], radius: f32, glow: f32) -> Quad {
    Quad {
        rect,
        colour,
        params: [0.0, radius, glow, 0.0],
        bits: [0; 2],
        pad: [0; 2],
    }
}

/// Text in the 5x7 font, `px` pixels a dot, left edge at x (or centred
/// on x when `centre`).
fn text(out: &mut Vec<Quad>, s: &str, x: f32, y: f32, px: f32, colour: [f32; 4], centre: bool) {
    let w = s.chars().count() as f32 * 6.0 * px;
    let x0 = if centre { x - w * 0.5 } else { x };
    for (i, ch) in s.chars().enumerate() {
        if ch == ' ' {
            continue;
        }
        let bits = font::glyph(ch);
        out.push(Quad {
            rect: [x0 + i as f32 * 6.0 * px, y, 5.0 * px, 7.0 * px],
            colour,
            params: [2.0, 0.0, 1.0, 0.0],
            bits: [bits as u32, (bits >> 32) as u32],
            pad: [0; 2],
        });
    }
}

struct Gfx {
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    quads: wgpu::Buffer,
}

/// What a card or button covers on screen, for the mouse.
struct Hit {
    rect: [f32; 4],
    choice: usize,
}

pub struct Menu {
    gfx: Gfx,
    selected: usize,
    page: usize,
    wheel_accum: f32,
    cursor: (f32, f32),
    hits: Vec<Hit>,
    /// Scratch quad buffer reused every frame.
    quads_buf: Vec<Quad>,
    /// The demos still to play of a "play all".
    queue: VecDeque<usize>,
    /// Playing all: each demo ends at its end instead of exploring.
    all: bool,
    started: Instant,
    message: Option<(String, Instant)>,
}

/// The "play all" button's index, after the cards.
const ALL: usize = DEMOS.len();
/// Previous-page button index.
const PREV_PAGE: usize = DEMOS.len() + 1;
/// Next-page button index.
const NEXT_PAGE: usize = DEMOS.len() + 2;
/// Cards per row in the menu grid.
const COLS: usize = 6;
/// Rows per page in the menu grid.
const PAGE_ROWS: usize = 3;
/// Cards per page.
const PAGE_SIZE: usize = COLS * PAGE_ROWS;
/// Number of pages across all demos.
const PAGES: usize = DEMOS.len().div_ceil(PAGE_SIZE);

/// Inclusive-exclusive index range of demos shown on `page`.
fn page_range(page: usize) -> std::ops::Range<usize> {
    let start = (page % PAGES) * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(DEMOS.len());
    start..end
}

/// Page index owning demo index `i`.
fn page_of(i: usize) -> usize {
    (i / PAGE_SIZE).min(PAGES.saturating_sub(1))
}

fn decode_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("thumbnail: {e}"))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("thumbnail: size")?];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("thumbnail: {e}"))?;
    if [info.width, info.height] != THUMB {
        return Err("thumbnail: not 640x400".into());
    }
    let ch = info.color_type.samples();
    Ok(buf
        .chunks(ch)
        .flat_map(|p| match p {
            [r, g, b, a] => [*r, *g, *b, *a],
            [r, g, b] => [*r, *g, *b, 255],
            _ => [0, 0, 0, 255],
        })
        .collect())
}

impl Menu {
    pub fn new(cx: &mut Ctx) -> Result<Menu, String> {
        let device = &cx.gpu.device;
        let queue = &cx.gpu.queue;
        // The previews in one texture array.
        let layers = DEMOS.len() as u32;
        let mut pixels = Vec::new();
        for d in &DEMOS {
            pixels.extend(decode_png(d.thumb)?);
        }
        let extent = wgpu::Extent3d {
            width: THUMB[0],
            height: THUMB[1],
            depth_or_array_layers: layers,
        };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("previews"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            tex.as_image_copy(),
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(THUMB[0] * 4),
                rows_per_image: Some(THUMB[1]),
            },
            extent,
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("menu uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let quads = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quads"),
            size: (std::mem::size_of::<Quad>() * MAX_QUADS) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fs = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("menu"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: fs,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fs,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("menu"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("menu"),
            source: wgpu::ShaderSource::Wgsl(include_str!("menu.wgsl").into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("menu"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("menu"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Quad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32x2],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: cx.format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Ok(Menu {
            gfx: Gfx {
                pipe,
                group,
                uniform,
                quads,
            },
            selected: 0,
            page: 0,
            wheel_accum: 0.0,
            cursor: (-1.0, -1.0),
            hits: Vec::new(),
            quads_buf: Vec::with_capacity(MAX_QUADS),
            queue: VecDeque::new(),
            all: false,
            started: Instant::now(),
            message: None,
        })
    }

    /// Lays the menu out for a `w` x `h` window.
    fn layout(&mut self, w: f32, h: f32) {
        let t = self.started.elapsed().as_secs_f32();
        let unit = (w / 1440.0).min(h / 860.0);
        let mut q = std::mem::take(&mut self.quads_buf);
        q.clear();
        q.push(Quad {
            rect: [0.0, 0.0, w, h],
            colour: [1.0; 4],
            params: [3.0, 0.0, 0.0, 0.0],
            bits: [0; 2],
            pad: [0; 2],
        });
        text(
            &mut q,
            "CHOOSE A WORLD",
            w * 0.5,
            36.0 * unit,
            7.5 * unit,
            [0.92, 0.96, 1.0, 1.0],
            true,
        );
        let subtitle = format!(
            "48 DEMOSCENE WORLDS / PAGE {} OF {} / RUST / WGPU / GAMETA AUDIO",
            self.page + 1,
            PAGES
        );
        text(
            &mut q,
            &subtitle,
            w * 0.5,
            104.0 * unit,
            2.0 * unit,
            [0.55, 0.75, 0.85, 1.0],
            true,
        );
        self.hits.clear();
        let margin = 60.0 * unit;
        let gap = 24.0 * unit;
        let n = COLS as f32;
        let cw = (w - 2.0 * margin - (n - 1.0) * gap) / n;
        let ih = cw * 0.625;
        let top = 136.0 * unit;
        let card_h = ih + 86.0 * unit;
        let row_gap = 14.0 * unit;
        let range = page_range(self.page);
        let page_slice = DEMOS.get(range.clone()).unwrap_or(&[]);
        for (slot, d) in page_slice.iter().enumerate() {
            let i = range.start + slot;
            let sel = self.selected == i;
            let lift = if sel {
                8.0 * unit + (t * 2.5).sin() * 2.0 * unit
            } else {
                0.0
            };
            let x = margin + (slot % COLS) as f32 * (cw + gap);
            let y = top + (slot / COLS) as f32 * (card_h + row_gap) - lift;
            let accent = [0.25, 0.85, 1.0, 1.0];
            q.push(panel(
                [x, y, cw, card_h],
                if sel {
                    [0.05, 0.10, 0.14, 1.0]
                } else {
                    [0.03, 0.04, 0.06, 1.0]
                },
                14.0 * unit,
                if sel { 22.0 * unit } else { 0.0 },
            ));
            if sel {
                // A thin accent rim under the glow.
                q.push(panel(
                    [x - 2.0, y - 2.0, cw + 4.0, card_h + 4.0],
                    [accent[0], accent[1], accent[2], 0.35],
                    15.0 * unit,
                    0.0,
                ));
                q.push(panel(
                    [x, y, cw, card_h],
                    [0.05, 0.10, 0.14, 1.0],
                    14.0 * unit,
                    0.0,
                ));
            }
            let b = if sel { 1.0 } else { 0.55 };
            q.push(Quad {
                rect: [
                    x + 10.0 * unit,
                    y + 10.0 * unit,
                    cw - 20.0 * unit,
                    ih - 20.0 * unit,
                ],
                colour: [b, b, b, 1.0],
                params: [1.0, 10.0 * unit, 0.0, i as f32],
                bits: [0; 2],
                pad: [0; 2],
            });
            let ty = y + ih + 4.0 * unit;
            let title_px = (cw / (d.title.len() as f32 * 6.0)).min(3.8 * unit);
            let tc = if sel {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.7, 0.75, 0.8, 1.0]
            };
            text(&mut q, d.title, x + cw * 0.5, ty, title_px, tc, true);
            let pitch_px = (cw / (d.pitch.len() as f32 * 6.0 + 4.0)).min(1.5 * unit);
            text(
                &mut q,
                d.pitch,
                x + cw * 0.5,
                ty + 7.0 * title_px + 12.0 * unit,
                pitch_px,
                [0.5, 0.75, 0.85, 1.0],
                true,
            );
            let mut foot_buf = [0u8; 48];
            let foot: &str = if slot < 9 {
                let mut len = 0usize;
                let key_digit = [b'1' + slot as u8];
                for part in [d.length.as_bytes(), b"   KEY ", &key_digit] {
                    let n = part.len().min(foot_buf.len().saturating_sub(len));
                    if let (Some(dst), Some(src)) = (foot_buf.get_mut(len..len + n), part.get(..n)) {
                        dst.copy_from_slice(src);
                        len += n;
                    }
                }
                foot_buf
                    .get(..len)
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .unwrap_or(d.length)
            } else {
                d.length
            };
            text(
                &mut q,
                foot,
                x + cw * 0.5,
                ty + 7.0 * title_px + 34.0 * unit,
                1.5 * unit,
                [0.6, 0.6, 0.65, 1.0],
                true,
            );
            self.hits.push(Hit {
                rect: [x, y, cw, card_h],
                choice: i,
            });
        }
        // Bottom controls: < PREV, PLAY ALL, NEXT >.
        let bw = 360.0 * unit;
        let pw = 180.0 * unit;
        let bh = 52.0 * unit;
        let bx = w * 0.5 - bw * 0.5;
        let by = top + PAGE_ROWS as f32 * (card_h + row_gap) + 12.0 * unit;
        for (choice, label, rx, rw) in [
            (PREV_PAGE, "< PREV", bx - pw - 24.0 * unit, pw),
            (ALL, "PLAY ALL", bx, bw),
            (NEXT_PAGE, "NEXT >", bx + bw + 24.0 * unit, pw),
        ] {
            let sel = self.selected == choice;
            q.push(panel(
                [rx, by, rw, bh],
                if sel {
                    [0.08, 0.2, 0.26, 1.0]
                } else {
                    [0.04, 0.06, 0.08, 1.0]
                },
                bh * 0.5,
                if sel { 18.0 * unit } else { 0.0 },
            ));
            text(
                &mut q,
                label,
                rx + rw * 0.5,
                by + bh * 0.5 - 7.0 * 1.3 * unit,
                2.6 * unit,
                [0.9, 0.97, 1.0, 1.0],
                true,
            );
            self.hits.push(Hit {
                rect: [rx, by, rw, bh],
                choice,
            });
        }
        text(
            &mut q,
            "ARROWS OR 1-9 CHOOSE   PGUP/PGDN OR WHEEL PAGE   ENTER PLAY   A PLAY ALL   F FULLSCREEN   ESC QUIT",
            w * 0.5,
            h - 38.0 * unit,
            1.55 * unit,
            [0.45, 0.5, 0.55, 1.0],
            true,
        );
        if let Some((msg, at)) = &self.message {
            let a = (1.0 - (at.elapsed().as_secs_f32() - 3.0).max(0.0)).clamp(0.0, 1.0);
            text(
                &mut q,
                msg,
                w * 0.5,
                h - 68.0 * unit,
                2.0 * unit,
                [1.0, 0.7, 0.35, a],
                true,
            );
        }
        q.truncate(MAX_QUADS);
        self.quads_buf = q;
    }

    fn render(&mut self, cx: &Ctx, view: &wgpu::TextureView, [w, h]: [u32; 2]) {
        let (w, h) = (w as f32, h as f32);
        self.layout(w, h);
        let quads = &self.quads_buf;
        let t = self.started.elapsed().as_secs_f32();
        let g = &self.gfx;
        let q = &cx.gpu.queue;
        q.write_buffer(&g.uniform, 0, bytemuck::bytes_of(&[w, h, t, 0.0]));
        q.write_buffer(&g.quads, 0, bytemuck::cast_slice(quads));
        let mut enc = cx.gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&g.pipe);
            pass.set_bind_group(0, &g.group, &[]);
            pass.set_vertex_buffer(0, g.quads.slice(..));
            pass.draw(0..6, 0..quads.len() as u32);
        }
        q.submit([enc.finish()]);
    }

    fn step_page(&mut self, delta: isize) {
        let next_page = (self.page as isize + delta).rem_euclid(PAGES as isize) as usize;
        self.page = next_page;
        let range = page_range(self.page);
        if self.selected < DEMOS.len() {
            let slot = self.selected % PAGE_SIZE;
            self.selected = (range.start + slot).min(range.end.saturating_sub(1));
        }
    }

    /// Plays the selection (one demo, or all of them in order), or flips page.
    fn choose(&mut self, cx: &mut Ctx, choice: usize) -> Step {
        if choice == PREV_PAGE {
            self.step_page(-1);
            return Step::Stay;
        }
        if choice == NEXT_PAGE {
            self.step_page(1);
            return Step::Stay;
        }
        self.queue.clear();
        self.all = choice == ALL;
        if choice == ALL {
            self.queue.extend(
                (0..DEMOS.len()).filter(|i| DEMOS.get(*i).is_some_and(|d| d.length != crate::LIVE)),
            );
        } else if choice < DEMOS.len() {
            self.queue.push_back(choice);
        }
        self.next(cx)
    }

    /// Opens the next demo of the queue over the menu.
    fn next(&mut self, cx: &mut Ctx) -> Step {
        let Some(d) = self.queue.pop_front().and_then(|i| {
            self.selected = i;
            self.page = page_of(i);
            DEMOS.get(i)
        }) else {
            return Step::Stay;
        };
        let at_end = if self.all {
            engine::AtEnd::Finish
        } else {
            engine::AtEnd::Explore
        };
        Step::Open((d.screen)(
            cx,
            engine::Play {
                at_end,
                ..Default::default()
            },
        ))
    }

    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.hits
            .iter()
            .find(|h| {
                x >= h.rect[0]
                    && x <= h.rect[0] + h.rect[2]
                    && y >= h.rect[1]
                    && y <= h.rect[1] + h.rect[3]
            })
            .map(|h| h.choice)
    }
}

impl Screen for Menu {
    fn title(&self) -> String {
        "DEMOS".into()
    }

    fn draw(&mut self, cx: &mut Ctx, out: &wgpu::TextureView, size: [u32; 2]) -> Step {
        self.render(cx, out, size);
        Step::Stay
    }

    fn resume(&mut self, cx: &mut Ctx, how: Ended) -> Step {
        match how {
            Ended::Finished if !self.queue.is_empty() => self.next(cx),
            Ended::Failed(e) => {
                self.queue.clear();
                self.message = Some((e.to_uppercase(), Instant::now()));
                Step::Stay
            }
            _ => {
                self.queue.clear();
                Step::Stay
            }
        }
    }

    fn input(&mut self, cx: &mut Ctx, input: Input) -> Step {
        match input {
            Input::Cursor(x, y) => {
                self.cursor = (x, y);
                if let Some(c) = self.hit(x, y) {
                    self.selected = c;
                }
                Step::Stay
            }
            Input::Click(x, y) => match self.hit(x, y) {
                Some(c) => self.choose(cx, c),
                None => Step::Stay,
            },
            Input::Wheel(steps) => {
                self.wheel_accum += steps;
                if self.wheel_accum <= -0.8 {
                    self.wheel_accum = 0.0;
                    self.step_page(1);
                } else if self.wheel_accum >= 0.8 {
                    self.wheel_accum = 0.0;
                    self.step_page(-1);
                }
                Step::Stay
            }
            Input::Drag(..) | Input::Pinch(_) => Step::Stay,
            Input::Key(key) => match key {
                Key::Named(NamedKey::Escape) => Step::Quit,
                Key::Named(NamedKey::PageDown) => {
                    self.step_page(1);
                    Step::Stay
                }
                Key::Named(NamedKey::PageUp) => {
                    self.step_page(-1);
                    Step::Stay
                }
                Key::Named(NamedKey::ArrowRight) => {
                    self.selected = if self.selected >= ALL {
                        match self.selected {
                            PREV_PAGE => ALL,
                            ALL => NEXT_PAGE,
                            _ => page_range(self.page).start,
                        }
                    } else {
                        let next = (self.selected + 1) % (ALL + 1);
                        if next < ALL {
                            self.page = page_of(next);
                        }
                        next
                    };
                    Step::Stay
                }
                Key::Named(NamedKey::ArrowLeft) => {
                    self.selected = if self.selected >= ALL {
                        match self.selected {
                            NEXT_PAGE => ALL,
                            ALL => PREV_PAGE,
                            _ => page_range(self.page).end.saturating_sub(1),
                        }
                    } else {
                        let prev = (self.selected + ALL) % (ALL + 1);
                        if prev < ALL {
                            self.page = page_of(prev);
                        }
                        prev
                    };
                    Step::Stay
                }
                Key::Named(NamedKey::ArrowDown) => {
                    let range = page_range(self.page);
                    self.selected = if self.selected < ALL && self.selected + COLS < range.end {
                        self.selected + COLS
                    } else {
                        ALL
                    };
                    Step::Stay
                }
                Key::Named(NamedKey::ArrowUp) => {
                    let range = page_range(self.page);
                    self.selected = if self.selected >= ALL {
                        let count = range.end.saturating_sub(range.start);
                        let last_row = count.saturating_sub(1) / COLS;
                        range.start + last_row * COLS
                    } else if self.selected >= range.start + COLS {
                        self.selected - COLS
                    } else {
                        self.selected
                    };
                    Step::Stay
                }
                Key::Named(NamedKey::Enter | NamedKey::Space) => self.choose(cx, self.selected),
                Key::Character(c) => match c.as_str() {
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let slot = c.as_str().parse::<usize>().unwrap_or(1).saturating_sub(1);
                        let i = page_range(self.page).start + slot;
                        if i < DEMOS.len() {
                            self.selected = i;
                            self.choose(cx, i)
                        } else {
                            Step::Stay
                        }
                    }
                    "[" => {
                        self.step_page(-1);
                        Step::Stay
                    }
                    "]" => {
                        self.step_page(1);
                        Step::Stay
                    }
                    "a" | "A" => self.choose(cx, ALL),
                    "q" | "Q" => Step::Quit,
                    _ => Step::Stay,
                },
                _ => Step::Stay,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_covers_all_demos_without_overlap() {
        assert_eq!(PAGE_SIZE, 18);
        assert_eq!(PAGES, 3);
        let mut seen = Vec::new();
        for p in 0..PAGES {
            let r = page_range(p);
            assert!(!r.is_empty());
            assert!(r.len() <= PAGE_SIZE);
            for i in r {
                assert_eq!(page_of(i), p);
                seen.push(i);
            }
        }
        assert_eq!(seen, (0..DEMOS.len()).collect::<Vec<_>>());
    }
}
