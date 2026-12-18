//! The readable text and panels over the map: rounded boxes, lines and text
//! in Atkinson Hyperlegible (rasterised with ab_glyph into a glyph atlas),
//! drawn in one pass over the finished frame. Positions are window pixels.
//!
//! [`Paint`] is what a frame draws (made on the CPU, measured with
//! [`Fonts`]); [`Ui`] is the GPU side that draws it.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;

const REGULAR: &[u8] = include_bytes!("../assets/AtkinsonHyperlegible-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../assets/AtkinsonHyperlegible-Bold.ttf");
const ATLAS: u32 = 2048;
const MAX_VERTS: usize = 6 * 40_000;

const SHADER: &str = r#"
struct U { size: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var photo: texture_2d<f32>;

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) extra: vec4<f32>,
};

@vertex fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) colour: vec4<f32>, @location(3) extra: vec4<f32>) -> V {
    var o: V;
    o.pos = vec4<f32>(p.x / u.size.x * 2.0 - 1.0, 1.0 - p.y / u.size.y * 2.0, 0.0, 1.0);
    o.uv = uv;
    o.colour = colour;
    o.extra = extra;
    return o;
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    var a = 1.0;
    if (v.extra.x > 1.5) {
        // A photo (sRGB texture, read linear): its own colour.
        let p = textureSampleLevel(photo, samp, v.uv, 0.0);
        return vec4<f32>(p.rgb * v.colour.a, v.colour.a);
    }
    if (v.extra.x > 0.5) {
        // Text: the atlas's coverage.
        a = textureSampleLevel(atlas, samp, v.uv, 0.0).r;
    } else {
        // A rounded box: uv is the pixel inside it, extra.yzw radius, w, h.
        let half = v.extra.zw * 0.5;
        let q = abs(v.uv - half) - half + vec2<f32>(v.extra.y);
        let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - v.extra.y;
        a = clamp(0.5 - d, 0.0, 1.0);
    }
    let c = v.colour;
    return vec4<f32>(c.rgb * c.a * a, c.a * a);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vert {
    pos: [f32; 2],
    uv: [f32; 2],
    colour: [f32; 4],
    extra: [f32; 4],
}

/// An sRGB colour (0..1 channels, alpha) to linear.
pub fn srgb(c: [f32; 4]) -> [f32; 4] {
    let l = |x: f32| {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    [l(c[0]), l(c[1]), l(c[2]), c[3]]
}

/// `0xRRGGBB` with alpha, sRGB.
pub fn hex(rgb: u32, a: f32) -> [f32; 4] {
    let ch = |s: u32| ((rgb >> s) & 0xff) as f32 / 255.0;
    [ch(16), ch(8), ch(0), a]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Bold,
}

/// The two faces, for measuring (the embedded files always parse; if one
/// did not, its text would measure and draw as nothing).
#[derive(Clone)]
pub struct Fonts {
    regular: Option<FontRef<'static>>,
    bold: Option<FontRef<'static>>,
}

impl Default for Fonts {
    fn default() -> Fonts {
        Fonts::new()
    }
}

impl Fonts {
    pub fn new() -> Fonts {
        Fonts {
            regular: FontRef::try_from_slice(REGULAR).ok(),
            bold: FontRef::try_from_slice(BOLD).ok(),
        }
    }

    fn face(&self, w: Weight) -> Option<&FontRef<'static>> {
        match w {
            Weight::Regular => self.regular.as_ref(),
            Weight::Bold => self.bold.as_ref(),
        }
    }

    /// The width of `s` at `px` pixels.
    pub fn width(&self, s: &str, px: f32, w: Weight) -> f32 {
        let Some(face) = self.face(w) else { return 0.0 };
        let f = face.as_scaled(PxScale::from(px.round().max(1.0)));
        let mut x = 0.0;
        let mut prev = None;
        for c in s.chars() {
            let id = f.glyph_id(c);
            if let Some(p) = prev {
                x += f.kern(p, id);
            }
            x += f.h_advance(id);
            prev = Some(id);
        }
        x
    }

    /// `s` cut to fit `max` pixels, with an ellipsis.
    pub fn fit(&self, s: &str, px: f32, w: Weight, max: f32) -> String {
        let Some(face) = self.face(w) else {
            return s.to_string();
        };
        let f = face.as_scaled(PxScale::from(px.round().max(1.0)));
        let ell = f.glyph_id('…');
        let ell_w = f.h_advance(ell);
        let mut x = 0.0;
        let mut prev = None;
        let mut cut = 0;
        for (i, c) in s.char_indices() {
            let id = f.glyph_id(c);
            let kern = prev.map_or(0.0, |p| f.kern(p, id));
            let next_x = x + kern + f.h_advance(id);
            if next_x + f.kern(id, ell) + ell_w <= max {
                cut = i + c.len_utf8();
            }
            x = next_x;
            prev = Some(id);
        }
        if x <= max {
            return s.to_string();
        }
        format!("{}…", s.get(..cut).unwrap_or("").trim_end())
    }

    /// `s` broken into lines of at most `max` pixels.
    pub fn wrap(&self, s: &str, px: f32, w: Weight, max: f32) -> Vec<String> {
        let Some(face) = self.face(w) else {
            return Vec::new();
        };
        let f = face.as_scaled(PxScale::from(px.round().max(1.0)));
        let measure = |text: &str| {
            let mut x = 0.0;
            let mut prev = None;
            for c in text.chars() {
                let id = f.glyph_id(c);
                if let Some(p) = prev {
                    x += f.kern(p, id);
                }
                x += f.h_advance(id);
                prev = Some(id);
            }
            x
        };
        let space_w = f.h_advance(f.glyph_id(' '));
        let mut lines = Vec::new();
        let mut line = String::new();
        let mut line_w = 0.0;
        for word in s.split_whitespace() {
            let ww = measure(word);
            if !line.is_empty() && line_w + space_w + ww > max {
                lines.push(std::mem::replace(&mut line, word.to_string()));
                line_w = ww;
            } else {
                if !line.is_empty() {
                    line.push(' ');
                    line_w += space_w;
                }
                line.push_str(word);
                line_w += ww;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }
}

struct TextCmd {
    start: usize,
    end: usize,
    x: f32,
    y: f32,
    px: f32,
    w: Weight,
    colour: [f32; 4],
}

/// What a frame draws, in order (window pixels): boxes and lines as
/// vertices, text as runs placed between them.
#[derive(Default)]
pub struct Paint {
    verts: Vec<Vert>,
    texts: Vec<(usize, TextCmd)>,
    /// Single backing buffer for all text commands of the frame (reused across frames).
    text_buf: String,
    pub fonts: Fonts,
    /// The photo shown (its key and JPEG), if any; [`Paint::photo`]
    /// places it.
    pub photo: Option<(u32, std::sync::Arc<skyfeeds::photo::Photo>)>,
    /// What is drawn from now on fades by this much (0 none, 1 gone) and
    /// moves by `shift` pixels: panels sliding and fading in and out.
    pub fade: f32,
    pub shift: [f32; 2],
}

impl Paint {
    pub fn with_fonts(fonts: Fonts) -> Paint {
        Paint {
            fonts,
            verts: Vec::new(),
            texts: Vec::new(),
            text_buf: String::new(),
            photo: None,
            fade: 0.0,
            shift: [0.0, 0.0],
        }
    }

    pub fn clear(&mut self) {
        self.verts.clear();
        self.texts.clear();
        self.text_buf.clear();
        self.photo = None;
        self.fade = 0.0;
        self.shift = [0.0, 0.0];
    }

    /// Draws with `fade` and `shift` for what `f` paints, then as before.
    pub fn with(&mut self, fade: f32, shift: [f32; 2], f: impl FnOnce(&mut Paint)) {
        let (f0, s0) = (self.fade, self.shift);
        self.fade = 1.0 - (1.0 - f0) * (1.0 - fade.clamp(0.0, 1.0));
        self.shift = [s0[0] + shift[0], s0[1] + shift[1]];
        f(self);
        self.fade = f0;
        self.shift = s0;
    }

    fn tone(&self, mut c: [f32; 4]) -> [f32; 4] {
        c[3] *= 1.0 - self.fade;
        c
    }

    /// The photo `key` (decoded once on the GPU side) in a box.
    pub fn photo(
        &mut self,
        key: u32,
        photo: std::sync::Arc<skyfeeds::photo::Photo>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) {
        if self.verts.len() + 6 > MAX_VERTS {
            return;
        }
        self.photo = Some((key, photo));
        let (x, y) = (x + self.shift[0], y + self.shift[1]);
        let a = 1.0 - self.fade;
        let v = |px: f32, py: f32| Vert {
            pos: [x + px * w, y + py * h],
            uv: [px, py],
            colour: [1.0, 1.0, 1.0, a],
            extra: [2.0, 0.0, 0.0, 0.0],
        };
        self.verts.extend([
            v(0.0, 0.0),
            v(1.0, 0.0),
            v(0.0, 1.0),
            v(1.0, 0.0),
            v(1.0, 1.0),
            v(0.0, 1.0),
        ]);
    }

    /// A box with rounded corners (`radius` pixels), sRGB colour.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, colour: [f32; 4]) {
        if w <= 0.0 || h <= 0.0 || self.verts.len() + 6 > MAX_VERTS {
            return;
        }
        let c = srgb(self.tone(colour));
        let (x, y) = (x + self.shift[0], y + self.shift[1]);
        let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
        let e = [0.0, r, w, h];
        let v = |px: f32, py: f32| Vert {
            pos: [x + px, y + py],
            uv: [px, py],
            colour: c,
            extra: e,
        };
        self.verts.extend([
            v(0.0, 0.0),
            v(w, 0.0),
            v(0.0, h),
            v(w, 0.0),
            v(w, h),
            v(0.0, h),
        ]);
    }

    /// A line `width` pixels wide.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, colour: [f32; 4]) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.01 || self.verts.len() + 6 > MAX_VERTS {
            return;
        }
        let (nx, ny) = (-dy / len * width * 0.5, dx / len * width * 0.5);
        let c = srgb(self.tone(colour));
        let [sx, sy] = self.shift;
        let (a, b) = ([a[0] + sx, a[1] + sy], [b[0] + sx, b[1] + sy]);
        let v = |x: f32, y: f32| Vert {
            pos: [x, y],
            uv: [5e5, 5e5],
            colour: c,
            extra: [0.0, 0.0, 1e6, 1e6],
        };
        let (p0, p1, p2, p3) = (
            v(a[0] + nx, a[1] + ny),
            v(b[0] + nx, b[1] + ny),
            v(a[0] - nx, a[1] - ny),
            v(b[0] - nx, b[1] - ny),
        );
        self.verts.extend([p0, p1, p2, p1, p3, p2]);
    }

    /// A circle's outline.
    pub fn ring(&mut self, c: [f32; 2], r: f32, width: f32, colour: [f32; 4]) {
        const N: usize = 40;
        if r <= 0.0 || self.verts.len() + N * 6 > MAX_VERTS {
            return;
        }
        let col = srgb(self.tone(colour));
        let [cx, cy] = [c[0] + self.shift[0], c[1] + self.shift[1]];
        let hw = width * 0.5;
        let v = |x: f32, y: f32| Vert {
            pos: [x, y],
            uv: [5e5, 5e5],
            colour: col,
            extra: [0.0, 0.0, 1e6, 1e6],
        };
        let mut prev = [cx + r, cy];
        for i in 1..=N {
            let (sin, cos) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            let next = [cx + r * cos, cy + r * sin];
            let (dx, dy) = (next[0] - prev[0], next[1] - prev[1]);
            let len = (dx * dx + dy * dy).sqrt();
            if len >= 0.01 {
                let (nx, ny) = (-dy / len * hw, dx / len * hw);
                let (p0, p1, p2, p3) = (
                    v(prev[0] + nx, prev[1] + ny),
                    v(next[0] + nx, next[1] + ny),
                    v(prev[0] - nx, prev[1] - ny),
                    v(next[0] - nx, next[1] - ny),
                );
                self.verts.extend([p0, p1, p2, p1, p3, p2]);
            }
            prev = next;
        }
    }

    fn push_text(&mut self, s: &str, x: f32, y: f32, px: f32, w: Weight, colour: [f32; 4]) {
        let start = self.text_buf.len();
        self.text_buf.push_str(s);
        let end = self.text_buf.len();
        self.texts.push((
            self.verts.len(),
            TextCmd {
                start,
                end,
                x: x + self.shift[0],
                y: y + self.shift[1],
                px,
                w,
                colour: self.tone(colour),
            },
        ));
    }

    /// `s` with its top-left at (x, y), `px` pixels the em; its width.
    pub fn text(&mut self, s: &str, x: f32, y: f32, px: f32, w: Weight, colour: [f32; 4]) -> f32 {
        self.push_text(s, x, y, px, w, colour);
        self.fonts.width(s, px, w)
    }

    pub fn text_right(
        &mut self,
        s: &str,
        right: f32,
        y: f32,
        px: f32,
        w: Weight,
        colour: [f32; 4],
    ) {
        let width = self.fonts.width(s, px, w);
        self.push_text(s, right - width, y, px, w, colour);
    }

    pub fn text_centred(&mut self, s: &str, cx: f32, y: f32, px: f32, w: Weight, colour: [f32; 4]) {
        let width = self.fonts.width(s, px, w);
        self.push_text(s, cx - width * 0.5, y, px, w, colour);
    }

    /// Text on a dark backing, for labels straight on the map.
    pub fn label(&mut self, s: &str, x: f32, y: f32, px: f32, w: Weight, colour: [f32; 4]) -> f32 {
        let width = self.fonts.width(s, px, w);
        self.rect(
            x - px * 0.25,
            y - px * 0.08,
            width + px * 0.5,
            px * 1.3,
            px * 0.3,
            [0.02, 0.04, 0.08, 0.6 * colour[3]],
        );
        self.push_text(s, x, y, px, w, colour);
        width
    }
}

/// A rasterised glyph in the atlas.
#[derive(Clone, Copy)]
struct Cached {
    rect: [u32; 4],
    /// Its top-left from the pen at the baseline.
    off: [f32; 2],
}

/// The GPU side: the glyph atlas and the pipeline.
pub struct Ui {
    fonts: Fonts,
    cache: HashMap<(Weight, ab_glyph::GlyphId, u32), Option<Cached>>,
    /// The atlas's packing: the shelf's x, y and height.
    shelf: [u32; 3],
    pixels: Vec<u8>,
    /// Dirty atlas row range `[y0, y1)` awaiting GPU upload.
    dirty_rows: Option<(u32, u32)>,
    tex: wgpu::Texture,
    ubuf: wgpu::Buffer,
    vbuf: wgpu::Buffer,
    group: wgpu::BindGroup,
    layout: wgpu::BindGroupLayout,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// The photo's key on the GPU now.
    photo_key: Option<u32>,
    pipe: wgpu::RenderPipeline,
    out: Vec<Vert>,
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    ubuf: &wgpu::Buffer,
    atlas: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    photo: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ui"),
        layout,
        entries: &engine::gfx::entries(&[
            ubuf.as_entire_binding(),
            wgpu::BindingResource::TextureView(atlas),
            wgpu::BindingResource::Sampler(sampler),
            wgpu::BindingResource::TextureView(photo),
        ]),
    })
}

fn photo_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: [u32; 2],
    rgba: &[u8],
) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("photo"),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        tex.as_image_copy(),
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0].max(1) * 4),
            rows_per_image: Some(size[1].max(1)),
        },
        wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
    );
    tex.create_view(&Default::default())
}

impl Ui {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Ui {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui atlas"),
            size: wgpu::Extent3d {
                width: ATLAS,
                height: ATLAS,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui verts"),
            size: (MAX_VERTS * std::mem::size_of::<Vert>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fs = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                engine::gfx::uniform_entry(0, wgpu::ShaderStages::VERTEX, false, 16),
                engine::gfx::texture_entry(1, fs, wgpu::TextureViewDimension::D2),
                engine::gfx::sampler_entry(2, fs, wgpu::SamplerBindingType::Filtering),
                engine::gfx::texture_entry(3, fs, wgpu::TextureViewDimension::D2),
            ],
        });
        let blank = photo_texture(device, queue, [1, 1], &[0, 0, 0, 255]);
        let group = group(device, &layout, &ubuf, &view, &sampler, &blank);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4];
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Ui {
            fonts: Fonts::new(),
            cache: HashMap::new(),
            shelf: [1, 1, 0],
            pixels: vec![0; (ATLAS * ATLAS) as usize],
            dirty_rows: Some((0, ATLAS)),
            tex,
            ubuf,
            vbuf,
            group,
            layout,
            view,
            sampler,
            photo_key: None,
            pipe,
            out: Vec::new(),
        }
    }

    fn glyph(&mut self, w: Weight, id: ab_glyph::GlyphId, size: u32) -> Option<Cached> {
        if let Some(c) = self.cache.get(&(w, id, size)) {
            return *c;
        }
        let glyph =
            id.with_scale_and_position(PxScale::from(size as f32), ab_glyph::point(0.0, 0.0));
        let outlined = self.fonts.face(w).and_then(|f| f.outline_glyph(glyph));
        let out = match outlined {
            None => None,
            Some(o) => {
                let b = o.px_bounds();
                let (gw, gh) = (b.width().ceil() as u32 + 1, b.height().ceil() as u32 + 1);
                if self.shelf[0] + gw + 1 >= ATLAS {
                    self.shelf = [1, self.shelf[1] + self.shelf[2] + 1, 0];
                }
                if self.shelf[1] + gh + 1 >= ATLAS || gw >= ATLAS {
                    // Full: start the atlas over (this frame misses it).
                    self.cache.clear();
                    self.pixels.fill(0);
                    self.shelf = [1, 1, 0];
                    self.dirty_rows = Some((0, ATLAS));
                    return None;
                }
                let [sx, sy, _] = self.shelf;
                let pixels = &mut self.pixels;
                o.draw(|px, py, cov| {
                    let i = ((sy + py) * ATLAS + sx + px) as usize;
                    if let Some(p) = pixels.get_mut(i) {
                        *p = (cov.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                });
                self.shelf[0] += gw + 1;
                self.shelf[2] = self.shelf[2].max(gh);
                let y1 = (sy + gh).min(ATLAS);
                self.dirty_rows = Some(match self.dirty_rows {
                    Some((a, b)) => (a.min(sy), b.max(y1)),
                    None => (sy, y1),
                });
                Some(Cached {
                    rect: [sx, sy, gw, gh],
                    off: [b.min.x.floor(), b.min.y.floor()],
                })
            }
        };
        self.cache.insert((w, id, size), out);
        out
    }

    fn run(&mut self, text: &str, t: &TextCmd) {
        let Some(face) = self.fonts.face(t.w).cloned() else {
            return;
        };
        let size = t.px.round().clamp(6.0, 160.0) as u32;
        let f = face.as_scaled(PxScale::from(size as f32));
        let c = srgb(t.colour);
        let base = (t.y + f.ascent()).round();
        let x0 = t.x.round();
        let inv = 1.0 / ATLAS as f32;
        let mut pen = 0.0;
        let mut prev = None;
        for ch in text.chars() {
            if self.out.len() + 6 > MAX_VERTS {
                break;
            }
            let id = f.glyph_id(ch);
            if let Some(p) = prev {
                pen += f.kern(p, id);
            }
            let at = pen;
            pen += f.h_advance(id);
            prev = Some(id);
            let Some(g) = self.glyph(t.w, id, size) else {
                continue;
            };
            let [ax, ay, aw, ah] = g.rect;
            let (gx, gy) = (x0 + at.round() + g.off[0], base + g.off[1]);
            let (u0, v0, u1, v1) = (
                ax as f32 * inv,
                ay as f32 * inv,
                (ax + aw) as f32 * inv,
                (ay + ah) as f32 * inv,
            );
            let (gw, gh) = (aw as f32, ah as f32);
            let v = |px: f32, py: f32, u: f32, vv: f32| Vert {
                pos: [gx + px, gy + py],
                uv: [u, vv],
                colour: c,
                extra: [1.0, 0.0, 0.0, 0.0],
            };
            self.out.extend([
                v(0.0, 0.0, u0, v0),
                v(gw, 0.0, u1, v0),
                v(0.0, gh, u0, v1),
                v(gw, 0.0, u1, v0),
                v(gw, gh, u1, v1),
                v(0.0, gh, u0, v1),
            ]);
        }
    }

    /// Draws `paint` over `out` (`size` pixels).
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        paint: &Paint,
        out: &wgpu::TextureView,
        size: [u32; 2],
    ) {
        if let Some((key, ph)) = &paint.photo
            && self.photo_key != Some(*key)
        {
            self.photo_key = Some(*key);
            match engine::data::jpeg(&ph.jpeg_bytes, true) {
                Ok(img) => {
                    let pv = photo_texture(device, queue, img.size, &img.pixels);
                    self.group = group(
                        device,
                        &self.layout,
                        &self.ubuf,
                        &self.view,
                        &self.sampler,
                        &pv,
                    );
                }
                Err(e) => eprintln!("skywatch: photo: {e}"),
            }
        }
        self.out.clear();
        let mut at = 0;
        for (i, t) in &paint.texts {
            if let Some(v) = paint.verts.get(at..*i) {
                self.out.extend_from_slice(v);
            }
            at = (*i).max(at);
            if let Some(text) = paint.text_buf.get(t.start..t.end) {
                self.run(text, t);
            }
        }
        if let Some(v) = paint.verts.get(at..) {
            self.out.extend_from_slice(v);
        }
        if let Some((y0, y1)) = self.dirty_rows.take()
            && y1 > y0
            && let Some(rows) = self.pixels.get((y0 * ATLAS) as usize..(y1 * ATLAS) as usize)
        {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                    ..self.tex.as_image_copy()
                },
                rows,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ATLAS),
                    rows_per_image: Some(y1 - y0),
                },
                wgpu::Extent3d {
                    width: ATLAS,
                    height: y1 - y0,
                    depth_or_array_layers: 1,
                },
            );
        }
        let u = [size[0] as f32, size[1] as f32, 0.0, 0.0];
        queue.write_buffer(&self.ubuf, 0, bytemuck::cast_slice(&u));
        let n = self.out.len().min(MAX_VERTS);
        if let Some(v) = self.out.get(..n)
            && !v.is_empty()
        {
            queue.write_buffer(&self.vbuf, 0, bytemuck::cast_slice(v));
        }
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: out,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if n > 0 {
                pass.set_pipeline(&self.pipe);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_vertex_buffer(0, self.vbuf.slice(..));
                pass.draw(0..n as u32, 0..1);
                engine::gfx::count_draws(1);
            }
        }
        queue.submit([enc.finish()]);
    }
}
