//! Characters as pictures. Parley lays text out (mixed Chinese, pinyin and
//! English, coloured runs, line breaks, a second face for what the first
//! lacks), swash draws each glyph once, and an atlas keeps two things of
//! it: how much of each pixel the ink covers, and how far the pixel is from
//! the ink's edge, from which a shader makes glows, outlines and relief.

use parley::fontique::{Blob, FontInfoOverride};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontFamilyName, LayoutContext,
    LineHeight, OverflowWrap, PositionedLayoutItem, StyleProperty,
};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;

/// The atlas's side in pixels.
pub const SIDE: u32 = 2048;
/// Pixels kept round each glyph, and the farthest distance stored.
pub const PAD: u32 = 8;

macro_rules! faces {
    ($($name:ident $file:literal),* $(,)?) => {
        /// The typefaces, each cut down to the characters the game has
        /// (`fonts/subset.sh`).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(usize)]
        pub enum Face { $($name),* }

        impl Face {
            pub const ALL: &[Face] = &[$(Face::$name),*];

            const fn name(self) -> &'static str {
                match self { $(Face::$name => stringify!($name)),* }
            }

            pub fn data(self) -> &'static [u8] {
                match self {
                    $(Face::$name => include_bytes!(concat!("../fonts/", $file, ".ttf"))),*
                }
            }
        }
    };
}

faces! {
    Serif "serif", Black "black", Sans "sans", Heavy "heavy", Kai "kai",
    Brush "brush", Carved "carved", Poster "poster", Pixel "pixel",
}

/// A glyph in the atlas: its tile with [`PAD`] on every side, and where the
/// tile's corner lies from the pen (y down).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glyph {
    pub uv: [u32; 2],
    pub size: [u32; 2],
    pub left: f32,
    pub top: f32,
}

/// A glyph of laid out text, from the text's top left corner.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub at: [f32; 2],
    pub glyph: Glyph,
    pub color: u32,
}

pub struct Block {
    pub size: [f32; 2],
    pub glyphs: Vec<Placed>,
}

pub struct Type {
    fonts: FontContext,
    layout: LayoutContext<u32>,
    /// Each face's own id in parley, in [`Face::ALL`]'s order.
    ids: Vec<u64>,
    scale: ScaleContext,
    tiles: HashMap<(Face, u16, u32), Glyph>,
    /// Coverage and distance, two bytes a pixel.
    pixels: Vec<u8>,
    shelf: [u32; 3],
    /// Whether the atlas changed since it was last [`taken`](Type::taken).
    fresh: bool,
}

impl Default for Type {
    fn default() -> Type {
        let mut fonts = FontContext::new();
        let mut ids = Vec::new();
        for face in Face::ALL {
            let blob = Blob::new(Arc::new(face.data()));
            ids.push(blob.id());
            let named = FontInfoOverride {
                family_name: Some(face.name()),
                ..Default::default()
            };
            fonts.collection.register_fonts(blob, Some(named));
        }
        Type {
            fonts,
            layout: LayoutContext::new(),
            ids,
            scale: ScaleContext::new(),
            tiles: HashMap::new(),
            pixels: vec![0; (SIDE * SIDE * 2) as usize],
            shelf: [0; 3],
            fresh: true,
        }
    }
}

fn font(face: Face) -> Option<FontRef<'static>> {
    FontRef::from_index(face.data(), 0)
}

/// How far each pixel is from the edge of what `ink` covers, positive
/// inside, no farther than [`PAD`]. A half covered pixel is on the edge.
fn distances(ink: &[f32], w: usize, h: usize) -> Vec<f32> {
    let pad = PAD as i32;
    let at = |x: i32, y: i32| {
        let inside = x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h;
        let i = if inside {
            y as usize * w + x as usize
        } else {
            return 0.0;
        };
        ink.get(i).copied().unwrap_or(0.0)
    };
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let c = at(x, y);
            if c > 0.0 && c < 1.0 {
                out.push(c - 0.5);
                continue;
            }
            let mut best = PAD as f32;
            for dy in -pad..=pad {
                for dx in -pad..=pad {
                    let q = at(x + dx, y + dy);
                    // The nearest pixel of the other sort, its own share counted.
                    let edge = if c <= 0.0 { q } else { 1.0 - q };
                    if edge > 0.0 {
                        best = best.min((dx as f32).hypot(dy as f32) + 0.5 - edge);
                    }
                }
            }
            out.push(if c <= 0.0 { -best } else { best });
        }
    }
    out
}

impl Type {
    /// The atlas's bytes, if they changed since they were last asked for.
    pub fn taken(&mut self) -> Option<&[u8]> {
        std::mem::take(&mut self.fresh).then_some(&self.pixels)
    }

    /// Empties the atlas (another look's glyphs are coming).
    pub fn clear(&mut self) {
        self.tiles.clear();
        self.pixels.fill(0);
        self.shelf = [0; 3];
        self.fresh = true;
    }

    fn tile(&mut self, face: Face, id: u16, px: f32) -> Option<Glyph> {
        let key = (face, id, px.to_bits());
        if let Some(g) = self.tiles.get(&key) {
            return Some(*g);
        }
        let mut scaler = self.scale.builder(font(face)?).size(px).hint(false).build();
        let image = Render::new(&[Source::Outline])
            .format(Format::Alpha)
            .render(&mut scaler, id);
        let mut glyph = Glyph::default();
        if let Some(image) = image.filter(|i| i.placement.width > 0 && i.placement.height > 0) {
            let p = image.placement;
            let (w, h) = (p.width + 2 * PAD, p.height + 2 * PAD);
            if self.shelf[0] + w > SIDE {
                self.shelf = [0, self.shelf[1] + self.shelf[2], 0];
            }
            if self.shelf[1] + h > SIDE || w > SIDE {
                return None;
            }
            let mut ink = vec![0.0f32; (w * h) as usize];
            let rows = image.data.chunks_exact(p.width as usize);
            for (row, to) in rows.zip(ink.chunks_exact_mut(w as usize).skip(PAD as usize)) {
                for (v, to) in row.iter().zip(to.iter_mut().skip(PAD as usize)) {
                    *to = f32::from(*v) / 255.0;
                }
            }
            let far = distances(&ink, w as usize, h as usize);
            for (i, (c, d)) in ink.iter().zip(&far).enumerate() {
                let (x, y) = (self.shelf[0] + i as u32 % w, self.shelf[1] + i as u32 / w);
                let to = ((y * SIDE + x) * 2) as usize;
                if let Some([a, b]) = self.pixels.get_mut(to..to + 2) {
                    *a = (c * 255.0) as u8;
                    *b = ((0.5 + d / (2.0 * PAD as f32)).clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
            glyph = Glyph {
                uv: [self.shelf[0], self.shelf[1]],
                size: [w, h],
                left: p.left as f32 - PAD as f32,
                top: -(p.top as f32) - PAD as f32,
            };
            self.shelf[0] += w;
            self.shelf[2] = self.shelf[2].max(h);
            self.fresh = true;
        }
        self.tiles.insert(key, glyph);
        Some(glyph)
    }

    /// The character by itself, `px` pixels to the em; from the first of
    /// `face` and the plain faces that has it.
    pub fn single(&mut self, face: Face, c: char, px: f32) -> Option<Glyph> {
        let (face, id) = [face, Face::Kai, Face::Serif]
            .into_iter()
            .find_map(|f| Some((f, font(f)?.charmap().map(c))).filter(|(_, id)| *id != 0))?;
        self.tile(face, id, px)
    }

    /// `runs` of text, each in its colour, laid out in lines no wider than
    /// `width`.
    pub fn text(&mut self, face: Face, runs: &[(&str, u32)], px: f32, width: f32) -> Block {
        let whole: String = runs.iter().map(|(t, _)| *t).collect();
        let names = [face, Face::Kai, Face::Serif].map(|f| FontFamilyName::named(f.name()));
        let mut b = self
            .layout
            .ranged_builder(&mut self.fonts, &whole, 1.0, true);
        b.push_default(StyleProperty::FontFamily(FontFamily::List(Cow::Borrowed(
            &names,
        ))));
        b.push_default(StyleProperty::FontSize(px));
        b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.3)));
        b.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        let mut start = 0;
        for (text, color) in runs {
            b.push(StyleProperty::Brush(*color), start..start + text.len());
            start += text.len();
        }
        let mut layout = b.build(&whole);
        layout.break_all_lines(Some(width));
        layout.align(Alignment::Start, AlignmentOptions::default());
        let mut glyphs = Vec::new();
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let id = run.run().font().data.id();
                let face = self.ids.iter().position(|i| *i == id);
                let Some(face) = face.and_then(|i| Face::ALL.get(i)).copied() else {
                    continue;
                };
                let (color, px) = (run.style().brush, run.run().font_size());
                for g in run.positioned_glyphs() {
                    let Ok(id) = u16::try_from(g.id) else {
                        continue;
                    };
                    if let Some(glyph) = self.tile(face, id, px).filter(|g| g.size[0] > 0) {
                        let at = [g.x.round() + glyph.left, g.y.round() + glyph.top];
                        glyphs.push(Placed { at, glyph, color });
                    }
                }
            }
        }
        Block {
            size: [layout.width(), layout.height()],
            glyphs,
        }
    }
}
