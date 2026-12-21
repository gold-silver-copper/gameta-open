//! A laid-out passage in logical pixels. The same view transform is used to draw and pick.
use crate::atlas_text::equation::{self, Glyph, Rect};
use atlas_format::{Block, ConceptId, Inline};
use parley::{fontique::Blob, *};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Link(ConceptId),
    /// Child path within the Math tree.
    Symbol {
        path: Vec<usize>,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// Index in TEXT_FACES, or TEXT_FACES.len() for the math face.
    pub face: usize,
    pub vertical: Range<f32>,
    /// Linear RGB for an sRGB render target.
    pub color: [f32; 3],
    pub glyphs: Vec<Glyph>,
}
#[derive(Debug, PartialEq, Default)]
pub struct Page {
    pub height: f32,
    pub width: f32,
    pub runs: Vec<Run>,
    pub regions: Vec<(Rect, Target)>,
    pub rules: Vec<Rect>,
}
#[derive(Clone, Copy)]
pub struct View {
    pub rect: Rect,
    pub scroll: f32,
    pub scroll_x: f32,
}
impl View {
    /// Clamp a page scroll request to the viewport; use this same view for picking and drawing.
    pub fn new(page: &Page, rect: Rect, scroll: f32) -> Self {
        Self {
            rect,
            scroll_x: 0.,
            scroll: scroll.max(0.).min((page.height - rect.height).max(0.)),
        }
    }
    #[cfg(test)]
    pub fn hit(self, page: &Page, [x, y]: [f32; 2]) -> Option<&Target> {
        let r = self.rect;
        if !contains(r, x, y) {
            return None;
        }
        page.regions
            .iter()
            .rev()
            .find(|(b, _)| contains(*b, x - r.x + self.scroll_x, y - r.y + self.scroll))
            .map(|(_, t)| t)
    }
}
#[cfg(test)]
fn contains(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
}
/// Linear RGB of body text.
pub const INK: [f32; 3] = [0.023, 0.031, 0.040];
/// Linear RGB of link text.
pub const LINK: [f32; 3] = [0.016, 0.135, 0.32];
#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
    script: i8,
    color: Option<[f32; 3]>,
}
#[derive(Default)]
struct Paragraph {
    text: String,
    spans: Vec<(Range<usize>, Style)>,
    targets: Vec<(Range<usize>, Target)>,
    math: Vec<InlineMath>,
}
struct InlineMath {
    index: usize,
    layout: equation::Layout,
    targets: Vec<Target>,
    style: Style,
}
impl Paragraph {
    fn text(&mut self, t: &str, s: Style) {
        let start = self.text.len();
        self.text.push_str(t);
        self.spans.push((start..self.text.len(), s))
    }
    fn collect(&mut self, v: &[Inline], s: Style, size: f32) -> Result<(), String> {
        use Inline::*;
        for i in v {
            match i {
                Text(t) => self.text(&t.replace('\t', " "), s),
                Math(e) => self.math.push(InlineMath {
                    index: self.text.len(),
                    layout: equation::layout(&e.math, size, false)?,
                    targets: vec![],
                    style: s,
                }),
                Emphasis(x) => self.collect(x, Style { italic: true, ..s }, size)?,
                Strong(x) | Term(x) => self.collect(x, Style { bold: true, ..s }, size)?,
                Subscript(x) | Superscript(x) => self.collect(
                    x,
                    Style {
                        script: if matches!(i, Subscript(_)) { 1 } else { -1 },
                        ..s
                    },
                    size * 0.72,
                )?,
                Link { text: x, to } => {
                    let start = self.text.len();
                    let math_start = self.math.len();
                    let target = Target::Link(*to);
                    self.collect(
                        x,
                        Style {
                            color: Some(LINK),
                            ..s
                        },
                        size,
                    )?;
                    for m in self.math.iter_mut().skip(math_start) {
                        m.targets.push(target.clone())
                    }
                    self.targets.push((start..self.text.len(), target))
                }
            }
        }
        Ok(())
    }
}
pub struct Typesetter {
    fonts: FontContext,
    layout: LayoutContext<usize>,
    ids: Vec<u64>,
}
impl Default for Typesetter {
    fn default() -> Self {
        let mut fonts = FontContext::new();
        let mut ids = vec![];
        for data in crate::atlas_text::TEXT_FACES.into_iter().chain([crate::atlas_text::MATH_FACE]) {
            let blob = Blob::new(Arc::new(data));
            ids.push(blob.id());
            fonts.collection.register_fonts(blob, None);
        }
        Self {
            fonts,
            layout: LayoutContext::new(),
            ids,
        }
    }
}
impl Typesetter {
    /// Width is the column width in pixels. Scale 1 uses 22 px body text.
    pub fn page(&mut self, blocks: &[Block], width: f32, scale: f32) -> Result<Page, String> {
        if !(width > 0. && width.is_finite() && scale > 0. && scale.is_finite()) {
            return Err("invalid column dimensions".into());
        }
        let mut page = Page::default();
        let body = 22. * scale;
        for block in blocks {
            let mut p = Paragraph::default();
            let s = Style::default();
            let mut size = body;
            match block {
                Block::Heading { level, text } => {
                    size *= if *level <= 1 { 1.8 } else { 1.35 };
                    p.collect(text, Style { bold: true, ..s }, size)?
                }
                Block::Paragraph(v) => p.collect(v, s, size)?,
                Block::Definition { term, meaning } => {
                    p.collect(term, Style { bold: true, ..s }, size)?;
                    p.text(": ", s);
                    p.collect(meaning, s, size)?
                }
                Block::Equation(e) => {
                    let eq = equation::layout(&e.math, size * 1.18, true)?;
                    let x = (width - eq.width).max(0.) * 0.5;
                    let y = page.height + eq.ascent;
                    page.height = y + eq.descent + size;
                    page.math(&eq, x, y, INK);
                    continue;
                }
                Block::List { ordered, items } => {
                    for (i, item) in items.iter().enumerate() {
                        let mut p = Paragraph::default();
                        p.text(
                            &if *ordered {
                                format!("{}. ", i + 1)
                            } else {
                                "• ".into()
                            },
                            s,
                        );
                        p.collect(item, s, size)?;
                        self.line(&mut page, p, size, width)?
                    }
                    continue;
                }
            }
            self.line(&mut page, p, size, width)?
        }
        Ok(page)
    }
    fn line(&mut self, page: &mut Page, p: Paragraph, size: f32, width: f32) -> Result<(), String> {
        let mut b = self
            .layout
            .ranged_builder(&mut self.fonts, &p.text, 1., false);
        use StyleProperty as P;
        b.push_default(P::FontFamily(FontFamily::Source(
            "STIX Two Text, STIX Two Math".into(),
        )));
        b.push_default(P::FontSize(size));
        b.push_default(P::LineHeight(LineHeight::FontSizeRelative(1.4)));
        b.push_default(P::OverflowWrap(OverflowWrap::Anywhere));
        for (i, (r, s)) in p.spans.iter().enumerate() {
            b.push(P::Brush(i), r.clone());
            if s.bold {
                b.push(P::FontWeight(FontWeight::BOLD), r.clone())
            }
            if s.italic {
                b.push(P::FontStyle(FontStyle::Italic), r.clone())
            }
            if s.script != 0 {
                b.push(P::FontSize(size * 0.72), r.clone())
            }
        }
        for (i, m) in p.math.iter().enumerate() {
            b.push_inline_box(InlineBox {
                id: i as u64,
                index: m.index,
                kind: InlineBoxKind::InFlow,
                width: m.layout.width,
                height: m.layout.ascent,
            })
        }
        let mut layout = b.build(&p.text);
        layout.break_all_lines(Some(width));
        layout.align(Alignment::Start, AlignmentOptions::default());
        page.width = page.width.max(layout.width());
        let y = page.height;
        let mut shifts = vec![];
        let mut extra = 0.;
        for line in layout.lines() {
            shifts.push(extra);
            let y = y + extra;
            let mut descent = line.metrics().descent;
            for item in line.items() {
                match item {
                    PositionedLayoutItem::InlineBox(b) => {
                        if let Some(m) = p.math.get(b.id as usize) {
                            let baseline = y + line.metrics().baseline;
                            descent = descent.max(m.layout.descent);
                            for target in &m.targets {
                                page.regions.push((
                                    Rect {
                                        x: b.x,
                                        y: baseline - m.layout.ascent,
                                        width: b.width,
                                        height: m.layout.ascent + m.layout.descent,
                                    },
                                    target.clone(),
                                ))
                            }
                            page.math(&m.layout, b.x, baseline, m.style.color.unwrap_or(INK))
                        }
                    }
                    PositionedLayoutItem::GlyphRun(g) => {
                        let s = p
                            .spans
                            .get(g.style().brush)
                            .map(|v| v.1)
                            .unwrap_or_default();
                        let face = self
                            .ids
                            .iter()
                            .position(|&id| id == g.run().font().data.id())
                            .ok_or("unexpected font")?;
                        let mut run = Run {
                            face,
                            vertical: (y + line.metrics().block_min_coord)
                                ..(y + line.metrics().block_max_coord),
                            color: s.color.unwrap_or(INK),
                            glyphs: vec![],
                        };
                        for a in g.positioned_glyphs() {
                            let id = u16::try_from(a.id).map_err(|_| "invalid glyph id")?;
                            run.glyphs.push(Glyph {
                                id,
                                x: a.x,
                                baseline: y
                                    + a.y
                                    + if s.script < 0 {
                                        -0.36 * size
                                    } else if s.script > 0 {
                                        0.18 * size
                                    } else {
                                        0.
                                    },
                                size: g.run().font_size(),
                            })
                        }
                        page.runs.push(run)
                    }
                }
            }
            extra += descent - line.metrics().descent;
        }
        for (r, t) in p.targets {
            if r.is_empty() {
                continue;
            }
            let sel = Selection::new(
                Cursor::from_byte_index(&layout, r.start, Affinity::Downstream),
                Cursor::from_byte_index(&layout, r.end, Affinity::Upstream),
            );
            for (b, line) in sel.geometry(&layout) {
                page.regions.push((
                    Rect {
                        x: b.x0 as f32,
                        y: y + b.y0 as f32 + shifts.get(line).copied().unwrap_or_default(),
                        width: (b.x1 - b.x0) as f32,
                        height: (b.y1 - b.y0) as f32,
                    },
                    t.clone(),
                ))
            }
        }
        page.height += extra + layout.height() + size * 0.65;
        Ok(())
    }
}
impl Page {
    fn math(&mut self, m: &equation::Layout, x: f32, y: f32, color: [f32; 3]) {
        self.width = self.width.max(x + m.width);
        let translate = |r: Rect| Rect {
            x: r.x + x,
            y: r.y + y,
            ..r
        };
        self.rules.extend(m.rules.iter().copied().map(translate));
        self.regions.extend(m.leaves.iter().map(|l| {
            (
                translate(l.rect),
                Target::Symbol {
                    path: l.path.clone(),
                },
            )
        }));
        self.runs.push(Run {
            face: crate::atlas_text::TEXT_FACES.len(),
            vertical: (y - m.ascent)..(y + m.descent),
            color,
            glyphs: m
                .glyphs
                .iter()
                .map(|g| Glyph {
                    x: x + g.x,
                    baseline: y + g.baseline,
                    ..*g
                })
                .collect(),
        });
    }
}
