//! What is drawn over the map: antialiased proportional text, rounded boxes,
//! lines and shapes, each a quad of its own in one draw call.
//!
//! [`Paint`] is made on the CPU, in units of its own ([`Paint::scale`] pixels
//! each), so a screen is laid out once for every size of window; [`Printer`]
//! is the GPU's side.

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use bytemuck::{Pod, Zeroable};
use engine::gfx::{self, DynBuf};
use gpu::{Color, Rect};
use std::collections::HashMap;

/// A typeface: Atkinson Hyperlegible, plain and bold, for what must be read
/// at a glance; STIX Two Text for print, with Greek and Cyrillic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    #[default]
    Sans,
    Bold,
    Serif,
    SerifBold,
    Italic,
}

const FILES: [&[u8]; 5] = [
    include_bytes!("../fonts/AtkinsonHyperlegible-Regular.ttf"),
    include_bytes!("../fonts/AtkinsonHyperlegible-Bold.ttf"),
    include_bytes!("../fonts/STIXTwoText-Regular.otf"),
    include_bytes!("../fonts/STIXTwoText-Bold.otf"),
    include_bytes!("../fonts/STIXTwoText-Italic.otf"),
];

/// The faces, for measuring. (The embedded files are tested to parse; text in
/// one that did not would measure and draw as nothing.)
#[derive(Clone)]
pub struct Fonts([Option<FontRef<'static>>; 5]);

impl Default for Fonts {
    fn default() -> Fonts {
        Fonts(FILES.map(|f| FontRef::try_from_slice(f).ok()))
    }
}

impl Fonts {
    fn face(&self, f: Face) -> Option<&FontRef<'static>> {
        self.0.get(f as usize)?.as_ref()
    }

    /// Each character of `s` at `px` pixels: its glyph and where its pen is.
    /// Ends with where the pen stops (no glyph).
    fn pens(
        &self,
        s: &str,
        px: f32,
        face: Face,
        mut each: impl FnMut(Option<(usize, GlyphId)>, f32),
    ) {
        let Some(f) = self.face(face) else {
            return each(None, 0.0);
        };
        let f = f.as_scaled(PxScale::from(px));
        let (mut pen, mut was) = (0.0, None);
        for (i, c) in s.char_indices() {
            let id = f.glyph_id(c);
            pen += was.map_or(0.0, |w| f.kern(w, id));
            each(Some((i, id)), pen);
            pen += f.h_advance(id);
            was = Some(id);
        }
        each(None, pen);
    }

    /// The width of `s`, pixels.
    fn width(&self, s: &str, px: f32, face: Face) -> f32 {
        let mut end = 0.0;
        self.pens(s, px, face, |_, pen| end = pen);
        end
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Quad {
    /// Its corner, and the way along (the whole side).
    at_u: [f32; 4],
    /// The way down, then its size without the margin.
    v_size: [f32; 4],
    /// A glyph's place in the atlas; a box's margin first.
    uv: [f32; 4],
    top: [f32; 4],
    bottom: [f32; 4],
    /// Kind (0 box, 1 glyph, 2 triangle), radius, softness, border.
    kind: [f32; 4],
    clip: [f32; 4],
}

const ATLAS: u32 = 2048;

/// A glyph in the atlas: its box, and its corner from the pen.
type Cached = Option<([u32; 4], [f32; 2])>;

/// What a frame draws, in order. Positions and sizes are in units.
pub struct Paint {
    fonts: Fonts,
    /// Pixels in a unit.
    scale: f32,
    quads: Vec<Quad>,
    clip: Rect,
    clips: Vec<Rect>,
    glyphs: HashMap<(Face, GlyphId, u32), Cached>,
    /// The atlas and its shelf: x, y, height; the rows to send again.
    atlas: Vec<u8>,
    shelf: [u32; 3],
    dirty: Option<[u32; 2]>,
}

impl Default for Paint {
    fn default() -> Paint {
        Paint {
            fonts: Fonts::default(),
            scale: 1.0,
            quads: Vec::new(),
            clip: EVERYWHERE,
            clips: Vec::new(),
            glyphs: HashMap::new(),
            atlas: vec![0; (ATLAS * ATLAS) as usize],
            shelf: [1, 1, 0],
            dirty: Some([0, ATLAS]),
        }
    }
}

const EVERYWHERE: Rect = Rect {
    x: -1e6,
    y: -1e6,
    w: 2e6,
    h: 2e6,
};

impl Paint {
    /// Starts a new frame with `scale` pixels in a unit.
    pub fn begin(&mut self, scale: f32) {
        self.scale = scale;
        self.quads.clear();
        self.clips.clear();
        self.clip = EVERYWHERE;
        // An atlas nearly full starts over between frames, never within one.
        if self.shelf[1] > ATLAS * 3 / 4 {
            self.glyphs.clear();
            self.atlas.fill(0);
            self.shelf = [1, 1, 0];
            self.dirty = Some([0, ATLAS]);
        }
    }

    /// Pixels in a unit.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// How many quads the frame has so far.
    pub fn len(&self) -> usize {
        self.quads.len()
    }

    pub fn is_empty(&self) -> bool {
        self.quads.is_empty()
    }

    /// The part of `r` that shows under the clips in force.
    pub fn visible(&self, r: Rect) -> Rect {
        self.clip.intersect(&r)
    }

    /// Draws what `f` draws only inside `r`.
    pub fn clip(&mut self, r: Rect) {
        self.clips.push(self.clip);
        self.clip = self.clip.intersect(&r);
    }

    /// Undoes the last [`Paint::clip`].
    pub fn unclip(&mut self) {
        self.clip = self.clips.pop().unwrap_or(EVERYWHERE);
    }

    fn px(&self, size: f32) -> f32 {
        (size * self.scale).round().clamp(6.0, 200.0)
    }

    fn push(&mut self, mut q: Quad) {
        let (s, c) = (self.scale, self.clip);
        if q.top[3] <= 0.0 && q.bottom[3] <= 0.0 {
            return;
        }
        q.clip = [c.x * s, c.y * s, c.right() * s, c.bottom() * s];
        self.quads.push(q);
    }

    /// The width of `s` at `size`.
    pub fn width(&self, s: &str, size: f32, face: Face) -> f32 {
        self.fonts.width(s, self.px(size), face) / self.scale
    }

    /// From one line's top to the next one's.
    pub fn line_height(&self, size: f32) -> f32 {
        size * 1.28
    }

    /// Where a line's top must be for its capitals to stand in the middle of
    /// a box from `y`, `h` high.
    pub fn centred(&self, y: f32, h: f32, size: f32, face: Face) -> f32 {
        let px = self.px(size);
        let ascent = self
            .fonts
            .face(face)
            .map_or(0.0, |f| f.as_scaled(PxScale::from(px)).ascent());
        y + h * 0.5 + size * 0.31 - ascent / self.scale
    }

    /// `s` with its line's top left at (x, y); its width.
    pub fn text(&mut self, x: f32, y: f32, s: &str, size: f32, face: Face, c: Color) -> f32 {
        let px = self.px(size);
        let Some(f) = self.fonts.face(face) else {
            return 0.0;
        };
        let base = (y * self.scale + f.as_scaled(PxScale::from(px)).ascent()).round();
        let left = (x * self.scale).round();
        let mut pens = Vec::with_capacity(s.len());
        let mut end = 0.0;
        self.fonts.pens(s, px, face, |g, pen| match g {
            Some((_, id)) => pens.push((id, pen)),
            None => end = pen,
        });
        let colour = c.linear();
        for (id, pen) in pens {
            let Some((r, off)) = self.glyph(face, id, px as u32) else {
                continue;
            };
            let [ax, ay, w, h] = r.map(|v| v as f32);
            let at = [left + pen.round() + off[0], base + off[1]];
            let k = 1.0 / ATLAS as f32;
            self.push(Quad {
                at_u: [at[0], at[1], w, 0.0],
                v_size: [0.0, h, w, h],
                uv: [ax * k, ay * k, (ax + w) * k, (ay + h) * k],
                top: colour,
                bottom: colour,
                kind: [1.0, 0.0, 0.0, 0.0],
                clip: [0.0; 4],
            });
        }
        end / self.scale
    }

    fn glyph(&mut self, face: Face, id: GlyphId, size: u32) -> Cached {
        if let Some(c) = self.glyphs.get(&(face, id, size)) {
            return *c;
        }
        let glyph = id.with_scale_and_position(size as f32, ab_glyph::point(0.0, 0.0));
        let made = self
            .fonts
            .face(face)
            .and_then(|f| f.outline_glyph(glyph))
            .and_then(|o| {
                let b = o.px_bounds();
                let (w, h) = (b.width().ceil() as u32 + 1, b.height().ceil() as u32 + 1);
                if self.shelf[0] + w + 1 >= ATLAS {
                    self.shelf = [1, self.shelf[1] + self.shelf[2] + 1, 0];
                }
                let [x, y, tall] = self.shelf;
                if y + h + 1 >= ATLAS || w + 2 >= ATLAS {
                    return None;
                }
                o.draw(|px, py, cover| {
                    if let Some(p) = self.atlas.get_mut(((y + py) * ATLAS + x + px) as usize) {
                        *p = (cover.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    }
                });
                self.shelf = [x + w + 1, y, tall.max(h)];
                let [a, b2] = self.dirty.unwrap_or([y, y + h]);
                self.dirty = Some([a.min(y), b2.max(y + h)]);
                Some(([x, y, w, h], [b.min.x.floor(), b.min.y.floor()]))
            });
        self.glyphs.insert((face, id, size), made);
        made
    }

    /// `s` cut to `max` wide, with an ellipsis where it was cut.
    pub fn fit(&self, s: &str, size: f32, face: Face, max: f32) -> String {
        if self.width(s, size, face) <= max {
            return s.to_owned();
        }
        let room = (max - self.width("…", size, face)) * self.scale;
        let mut keep = 0;
        let mut last = 0;
        self.fonts.pens(s, self.px(size), face, |g, pen| {
            if pen <= room {
                keep = last;
            }
            last = g.map_or(s.len(), |(i, _)| {
                i + s
                    .get(i..)
                    .and_then(|t| t.chars().next())
                    .map_or(0, char::len_utf8)
            });
        });
        format!("{}…", s.get(..keep).unwrap_or_default().trim_end())
    }

    /// `s` as lines at most `max` wide, broken between words (a word wider
    /// than that is a line of its own) and where `s` has a line break.
    pub fn wrap(&self, s: &str, size: f32, face: Face, max: f32) -> Vec<String> {
        let space = self.width(" ", size, face);
        let mut lines = Vec::new();
        for part in s.split('\n') {
            let (mut line, mut wide) = (String::new(), 0.0);
            for word in part.split_whitespace() {
                let w = self.width(word, size, face);
                if !line.is_empty() && wide + space + w > max {
                    lines.push(std::mem::take(&mut line));
                    wide = 0.0;
                }
                if !line.is_empty() {
                    line.push(' ');
                    wide += space;
                }
                line.push_str(word);
                wide += w;
            }
            lines.push(line);
        }
        lines
    }

    /// `s` wrapped in a column `max` wide from (x, y); its height.
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &mut self,
        x: f32,
        y: f32,
        max: f32,
        s: &str,
        size: f32,
        face: Face,
        c: Color,
    ) -> f32 {
        let step = self.line_height(size);
        let lines = self.wrap(s, size, face, max);
        for (i, line) in lines.iter().enumerate() {
            self.text(x, y + step * i as f32, line, size, face, c);
        }
        step * lines.len() as f32
    }

    /// A box: `radius` round its corners, its colour from `top` to `bottom`,
    /// `soft` units of blur outside it (a shadow, a glow), and only its edge
    /// `border` wide when that is over 0.
    pub fn shape(
        &mut self,
        r: Rect,
        radius: f32,
        [top, bottom]: [Color; 2],
        soft: f32,
        border: f32,
    ) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let s = self.scale;
        let margin = soft * s + 1.0;
        let (w, h) = (r.w * s, r.h * s);
        self.push(Quad {
            at_u: [r.x * s - margin, r.y * s - margin, w + 2.0 * margin, 0.0],
            v_size: [0.0, h + 2.0 * margin, w, h],
            uv: [margin, 0.0, 0.0, 0.0],
            top: top.linear(),
            bottom: bottom.linear(),
            kind: [0.0, radius * s, soft * s, border * s],
            clip: [0.0; 4],
        });
    }

    pub fn rect(&mut self, r: Rect, radius: f32, c: Color) {
        self.shape(r, radius, [c, c], 0.0, 0.0);
    }

    /// The edge of a box alone, `width` wide.
    pub fn frame(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        self.shape(r, radius, [c, c], 0.0, width);
    }

    pub fn disc(&mut self, [x, y]: [f32; 2], r: f32, c: Color) {
        self.rect(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), r, c);
    }

    /// A circle's line, `width` wide, inside radius `r`.
    pub fn ring(&mut self, [x, y]: [f32; 2], r: f32, width: f32, c: Color) {
        self.frame(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), r, width, c);
    }

    /// A line with round ends.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, c: Color) {
        let s = self.scale;
        let (a, b) = (a.map(|v| v * s), b.map(|v| v * s));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx.hypot(dy);
        if !long.is_finite() {
            return;
        }
        let along = if long > 1e-3 {
            [dx / long, dy / long]
        } else {
            [1.0, 0.0]
        };
        let across = [-along[1], along[0]];
        let half = width * s * 0.5;
        let m = half + 1.0;
        let (w, h) = (long + 2.0 * m, 2.0 * m);
        self.push(Quad {
            at_u: [
                a[0] - along[0] * m - across[0] * m,
                a[1] - along[1] * m - across[1] * m,
                along[0] * w,
                along[1] * w,
            ],
            v_size: [across[0] * h, across[1] * h, long + 2.0 * half, 2.0 * half],
            uv: [1.0, 0.0, 0.0, 0.0],
            top: c.linear(),
            bottom: c.linear(),
            kind: [0.0, half, 0.0, 0.0],
            clip: [0.0; 4],
        });
    }

    /// Lines from point to point.
    pub fn path(&mut self, points: &[[f32; 2]], width: f32, c: Color) {
        for w in points.windows(2) {
            if let [a, b] = w {
                self.line(*a, *b, width, c);
            }
        }
    }

    /// A filled convex shape.
    pub fn poly(&mut self, points: &[[f32; 2]], c: Color) {
        let s = self.scale;
        let Some((a, rest)) = points.split_first() else {
            return;
        };
        for (i, w) in rest.windows(2).enumerate() {
            let [b, d] = w else { continue };
            // Which of its sides are the shape's own (the rest are cuts, not softened).
            let first = f32::from(u8::from(i == 0));
            let last = f32::from(u8::from(i + 3 == points.len()));
            self.push(Quad {
                at_u: [a[0] * s, a[1] * s, (b[0] - a[0]) * s, (b[1] - a[1]) * s],
                v_size: [(d[0] - a[0]) * s, (d[1] - a[1]) * s, 0.0, 0.0],
                uv: [0.0; 4],
                top: c.linear(),
                bottom: c.linear(),
                kind: [2.0, first, last, 0.0],
                clip: [0.0; 4],
            });
        }
    }
}

const SHADER: &str = r"
struct U { size: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

struct In {
    @location(0) at_u: vec4<f32>,
    @location(1) v_size: vec4<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) top: vec4<f32>,
    @location(4) bottom: vec4<f32>,
    @location(5) kind: vec4<f32>,
    @location(6) clip: vec4<f32>,
};
struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) @interpolate(flat) kind: vec4<f32>,
    @location(3) @interpolate(flat) clip: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
};

@vertex fn vs(@builtin(vertex_index) i: u32, q: In) -> V {
    var c = vec2<f32>(f32((22u >> (i % 6u)) & 1u), f32((52u >> (i % 6u)) & 1u));
    if (q.kind.x > 1.5) { c = vec2<f32>(f32(i == 1u), f32(i == 2u)); }
    let p = q.at_u.xy + q.at_u.zw * c.x + q.v_size.xy * c.y;
    var o: V;
    o.pos = vec4<f32>(p.x / u.size.x * 2.0 - 1.0, 1.0 - p.y / u.size.y * 2.0, 0.0, 1.0);
    o.colour = mix(q.top, q.bottom, c.y);
    o.kind = q.kind;
    o.clip = q.clip;
    o.size = q.v_size.zw;
    if (q.kind.x < 0.5) {
        o.at = mix(vec2<f32>(-q.uv.x), q.v_size.zw + q.uv.x, c);
    } else if (q.kind.x < 1.5) {
        o.at = mix(q.uv.xy, q.uv.zw, c);
    } else {
        o.at = c;
    }
    return o;
}

fn encode(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let slope = max(vec3<f32>(fwidth(v.at.x), fwidth(v.at.y), fwidth(v.at.x + v.at.y)), vec3<f32>(1e-6));
    if (any(v.pos.xy < v.clip.xy) || any(v.pos.xy > v.clip.zw)) { discard; }
    var a = 1.0;
    if (v.kind.x < 0.5) {
        let half = v.size * 0.5;
        let r = min(v.kind.y, min(half.x, half.y));
        let q = abs(v.at - half) - half + vec2<f32>(r);
        let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
        if (v.kind.z > 0.0) {
            let k = clamp(1.0 - d / v.kind.z, 0.0, 1.0);
            a = k * k;
        } else {
            a = clamp(0.5 - d, 0.0, 1.0);
        }
        if (v.kind.w > 0.0) { a = a * clamp(d + v.kind.w + 0.5, 0.0, 1.0); }
    } else if (v.kind.x < 1.5) {
        // Dark text on light loses weight when blended in linear light: some back.
        let light = dot(v.colour.rgb, vec3<f32>(0.3, 0.6, 0.1));
        a = pow(textureSampleLevel(atlas, smp, v.at, 0.0).r, mix(0.65, 1.0, sqrt(light)));
    } else {
        a = clamp((1.0 - v.at.x - v.at.y) / slope.z + 0.5, 0.0, 1.0);
        if (v.kind.y > 0.5) { a = min(a, clamp(v.at.y / slope.y + 0.5, 0.0, 1.0)); }
        if (v.kind.z > 0.5) { a = min(a, clamp(v.at.x / slope.x + 0.5, 0.0, 1.0)); }
    }
    a = a * v.colour.a;
    var c = v.colour.rgb;
    if (u.size.z > 0.5) { c = encode(c); }
    return vec4<f32>(c * a, a);
}
";

/// The GPU's side of [`Paint`].
pub struct Printer {
    gpu: gfx::Gpu,
    pipe: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    atlas: wgpu::Texture,
    quads: DynBuf,
    encode: bool,
}

impl Printer {
    pub fn new(gpu: &gfx::Gpu, format: wgpu::TextureFormat) -> Printer {
        let d = &gpu.device;
        let atlas = gpu.texture(
            "text",
            [ATLAS, ATLAS],
            wgpu::TextureFormat::R8Unorm,
            1,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let uniform = gpu.empty("text", wgpu::BufferUsages::UNIFORM, 16);
        let fs = wgpu::ShaderStages::FRAGMENT;
        let layout = gpu::post::layout(
            d,
            "text",
            &[
                gfx::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, false, 16),
                gfx::texture_entry(1, fs, wgpu::TextureViewDimension::D2),
                gfx::sampler_entry(2, fs, wgpu::SamplerBindingType::Filtering),
            ],
        );
        let view = atlas.create_view(&Default::default());
        let sampler = gfx::linear_sampler(gpu, false);
        let group = gpu::post::bind(
            d,
            "text",
            &layout,
            &[
                uniform.as_entire_binding(),
                wgpu::BindingResource::TextureView(&view),
                wgpu::BindingResource::Sampler(&sampler),
            ],
        );
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("text"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = gpu.module("text", SHADER);
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("text"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Quad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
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
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Printer {
            pipe,
            group,
            uniform,
            atlas,
            quads: DynBuf::new(gpu, "text", wgpu::BufferUsages::VERTEX, 1 << 16),
            encode: !format.is_srgb(),
            gpu: gpu.clone(),
        }
    }

    /// Draws `paint` over `out`, a picture of `size` pixels.
    pub fn draw(&mut self, paint: &mut Paint, out: &wgpu::TextureView, size: [u32; 2]) {
        let gpu = &self.gpu;
        if let Some([y0, y1]) = paint.dirty.take()
            && let Some(rows) = paint
                .atlas
                .get((y0 * ATLAS) as usize..(y1.min(ATLAS) * ATLAS) as usize)
        {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                    ..self.atlas.as_image_copy()
                },
                rows,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ATLAS),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: ATLAS,
                    height: y1.min(ATLAS) - y0,
                    depth_or_array_layers: 1,
                },
            );
        }
        let count = self.quads.write_slice(gpu, &paint.quads);
        if count == 0 {
            return;
        }
        let encode = f32::from(u8::from(self.encode));
        let u = [size[0] as f32, size[1] as f32, encode, 0.0];
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = gpu::post::pass(&mut enc, "text", out, None);
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, self.quads.slice());
            pass.draw(0..6, 0..count);
        }
        gpu.queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_parses_and_has_its_accents() {
        let fonts = Fonts::default();
        let all = [
            Face::Sans,
            Face::Bold,
            Face::Serif,
            Face::SerifBold,
            Face::Italic,
        ];
        for face in all {
            let f = fonts.face(face).unwrap();
            for c in "Aéèüßñłčøå…—’°".chars() {
                assert_ne!(f.glyph_id(c).0, 0, "{face:?} has no {c}");
            }
        }
        for c in "ΑΩαωЖя".chars() {
            assert_ne!(fonts.face(Face::Serif).unwrap().glyph_id(c).0, 0, "{c}");
        }
    }

    #[test]
    fn wrapped_and_fitted_text_keeps_within_its_width() {
        let mut p = Paint::default();
        let text = "The wire from Aden is dead since Tuesday; Zürich hears nothing.\nWait.";
        for scale in [0.8, 1.0, 2.0] {
            p.begin(scale);
            for max in [60.0, 137.0, 400.0] {
                let lines = p.wrap(text, 14.0, Face::Serif, max);
                let widest = p.width("nothing.", 14.0, Face::Serif).max(max);
                for l in &lines {
                    assert!(p.width(l, 14.0, Face::Serif) <= widest + 1.0, "{l}");
                }
                let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
                assert_eq!(words(&lines.join(" ")), words(text), "no word is lost");
                let cut = p.fit(text, 14.0, Face::Sans, max);
                assert!(p.width(&cut, 14.0, Face::Sans) <= max + 1.0, "{cut}");
            }
            assert_eq!(p.fit("Aden", 14.0, Face::Sans, 400.0), "Aden");
        }
    }

    #[test]
    fn a_clip_holds_until_it_is_undone() {
        let mut p = Paint::default();
        p.begin(2.0);
        p.clip(Rect::new(0.0, 0.0, 10.0, 10.0));
        p.clip(Rect::new(5.0, 5.0, 10.0, 10.0));
        p.rect(Rect::new(0.0, 0.0, 50.0, 50.0), 0.0, gpu::rgb(0xffffff));
        p.unclip();
        p.unclip();
        p.text(0.0, 0.0, "Aé", 12.0, Face::Sans, gpu::rgb(0xffffff));
        assert_eq!(p.quads[0].clip, [10.0, 10.0, 20.0, 20.0]);
        assert_eq!(p.len(), 3);
        assert!(p.quads[2].clip[2] > 1e5);
    }

    #[test]
    fn the_shader_is_valid() {
        gpu::wgsl::check(SHADER).unwrap();
    }
}
