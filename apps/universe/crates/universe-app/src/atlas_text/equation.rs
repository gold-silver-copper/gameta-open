//! Presentation math in pixel coordinates, positive y down, origin at the left baseline.
use atlas_format::Math;
use std::sync::OnceLock;
use ttf_parser::{
    Face, GlyphId,
    math::{Constants, MathValue},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub id: u16,
    pub x: f32,
    pub baseline: f32,
    pub size: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
    pub rect: Rect,
    /// Row index, or field index in declaration order; tables use row then column.
    pub path: Vec<usize>,
}
#[derive(Default, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub glyphs: Vec<Glyph>,
    pub leaves: Vec<Leaf>,
    pub rules: Vec<Rect>,
}
impl Layout {
    fn place(&mut self, mut b: Self, x: f32, y: f32) {
        self.width = self.width.max(x + b.width);
        self.ascent = self.ascent.max(b.ascent - y);
        self.descent = self.descent.max(b.descent + y);
        for g in &mut b.glyphs {
            g.x += x;
            g.baseline += y
        }
        for r in b
            .rules
            .iter_mut()
            .chain(b.leaves.iter_mut().map(|l| &mut l.rect))
        {
            r.x += x;
            r.y += y
        }
        self.glyphs.append(&mut b.glyphs);
        self.rules.append(&mut b.rules);
        self.leaves.append(&mut b.leaves);
    }
    fn center(&mut self, b: Self, w: f32, y: f32) {
        let x = (w - b.width) / 2.;
        self.place(b, x, y)
    }
}
struct Font<'a> {
    face: &'a Face<'a>,
    c: Constants<'a>,
    em: f32,
}
/// Returns an error for an unavailable glyph rather than drawing a missing-glyph box.
pub fn layout(tree: &Math, size: f32, display: bool) -> Result<Layout, String> {
    if !size.is_finite() || size <= 0. {
        return Err("invalid equation size".into());
    }
    static MATH: OnceLock<Result<Face<'static>, String>> = OnceLock::new();
    let face = MATH
        .get_or_init(|| Face::parse(super::MATH_FACE, 0).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(Clone::clone)?;
    let c = face
        .tables()
        .math
        .and_then(|m| m.constants)
        .ok_or("missing MATH constants")?;
    Font { face, c, em: size }.node(tree, size, 0, display, &[])
}
fn logarithm(m: &Math) -> bool {
    match m {
        Math::Sub { base, .. } => logarithm(base),
        Math::Ident(t) | Math::Operator(t) | Math::Text(t) => matches!(t.trim(), "ln" | "log"),
        _ => false,
    }
}

impl Font<'_> {
    /// Construct a vertical glyph from the smallest sufficient variant, then extenders.
    /// The returned box has its bottom at zero.
    fn vertical(&self, ch: char, size: f32, height: f32) -> Result<Layout, String> {
        let id = self
            .face
            .glyph_index(ch)
            .ok_or_else(|| format!("missing {ch}"))?;
        let scale = size / f32::from(self.face.units_per_em());
        let variants = self.face.tables().math.and_then(|m| m.variants);
        let construction = variants.and_then(|v| v.vertical_constructions.get(id));
        let mut parts = vec![(id, 0.)];
        if let Some(c) = construction {
            let mut enough = false;
            for variant in c.variants {
                parts.clear();
                parts.push((variant.variant_glyph, 0.));
                if scale * f32::from(variant.advance_measurement) >= height {
                    enough = true;
                    break;
                }
            }
            if !enough && let Some(a) = c.assembly {
                let overlap = scale * f32::from(variants.map_or(0, |v| v.min_connector_overlap));
                let mut previous = 0.;
                for repeat in 0..=256 {
                    parts.clear();
                    let mut length = 0.;
                    for part in a.parts {
                        let count = if part.part_flags.extender() {
                            repeat
                        } else {
                            1
                        };
                        for _ in 0..count {
                            if !parts.is_empty() {
                                length -= overlap
                            }
                            parts.push((part.glyph_id, length));
                            length += scale * f32::from(part.full_advance)
                        }
                    }
                    if length >= height {
                        break;
                    }
                    if repeat > 0 && (length <= previous || repeat == 256) {
                        return Err("delimiter exceeds font construction limit".into());
                    }
                    previous = length
                }
            }
        }
        let mut out = Layout::default();
        for (id, bottom) in parts {
            let bounds = self
                .face
                .glyph_bounding_box(id)
                .ok_or("empty vertical glyph")?;
            let baseline = scale * f32::from(bounds.y_min) - bottom;
            out.glyphs.push(Glyph {
                id: id.0,
                x: 0.,
                size,
                baseline,
            });
            out.width = out.width.max(
                scale
                    * (if ch == '√' {
                        f32::from(bounds.x_max)
                    } else {
                        f32::from(self.face.glyph_hor_advance(id).unwrap_or_default())
                    }),
            );
            out.ascent = out.ascent.max(scale * f32::from(bounds.y_max) - baseline)
        }
        Ok(out)
    }
    fn node(
        &self,
        m: &Math,
        s: f32,
        depth: usize,
        display: bool,
        path: &[usize],
    ) -> Result<Layout, String> {
        use Math::*;
        let mut out = Layout::default();
        let k = s / f32::from(self.face.units_per_em());
        let c = self.c;
        let small = self.em
            * f32::from(if depth == 0 {
                c.script_percent_scale_down()
            } else {
                c.script_script_percent_scale_down()
            })
            / 100.;
        // A constant of the font in pixels: its display style's, or its text style's.
        let styled = |d: MathValue, t: MathValue| k * f32::from(if display { d } else { t }.value);
        let child_display = display && !matches!(m, Fraction { .. });
        let child = |item: &Math, i: usize, script: bool| {
            let mut p = path.to_vec();
            p.push(i);
            self.node(
                item,
                if script { small } else { s },
                depth + usize::from(script),
                child_display && !script,
                &p,
            )
        };
        match m {
            Ident(t) | Number(t) | Operator(t) | Text(t) => {
                let italic = matches!(m, Ident(_)) && t.chars().count() == 1;
                let mut left = 0_f32;
                let mut right = 0_f32;
                for mut ch in t.chars() {
                    if ch.is_whitespace() {
                        ch = ' ';
                    }
                    if ch == '-' && matches!(m, Number(_) | Operator(_)) {
                        ch = '−';
                    }
                    let scalar = match ch {
                        'a'..='z' if italic => {
                            if ch == 'h' {
                                'ℎ' as u32
                            } else {
                                0x1d44e + (ch as u32 - 'a' as u32)
                            }
                        }
                        'α'..='ω' if italic => 0x1d6fc + (ch as u32 - 'α' as u32),
                        'A'..='Z' if italic => 0x1d434 + (ch as u32 - 'A' as u32),
                        _ => ch as u32,
                    };
                    let id = char::from_u32(scalar)
                        .and_then(|ch| self.face.glyph_index(ch))
                        .ok_or_else(|| format!("no glyph for {ch}"))?;
                    let pad =
                        if matches!(m, Operator(_)) && matches!(ch, '=' | '<' | '>' | '×' | '÷') {
                            0.11 * s
                        } else {
                            0.
                        };
                    out.width += pad;
                    out.glyphs.push(Glyph {
                        id: id.0,
                        x: out.width,
                        baseline: 0.,
                        size: s,
                    });
                    let origin = out.width;
                    out.width +=
                        k * f32::from(self.face.glyph_hor_advance(id).unwrap_or_default()) + pad;
                    if let Some(b) = self.face.glyph_bounding_box(id) {
                        left = left.min(origin + k * f32::from(b.x_min));
                        right = right.max(origin + k * f32::from(b.x_max));
                        out.ascent = out.ascent.max(k * f32::from(b.y_max));
                        out.descent = out.descent.max(-k * f32::from(b.y_min))
                    }
                }
                out.width = out.width.max(right) - left;
                for g in &mut out.glyphs {
                    g.x -= left
                }
                if display
                    && matches!(m, Operator(_))
                    && matches!(t.as_str(), "∑" | "∏" | "∫" | "⋃" | "⋂")
                    && let Some(ch) = t.chars().next()
                {
                    let large =
                        self.vertical(ch, s, k * f32::from(c.display_operator_min_height()))?;
                    let y = large.ascent / 2. - k * f32::from(c.axis_height().value);
                    out = Layout::default();
                    out.place(large, 0., y)
                }
                if !matches!(m, Text(_)) {
                    out.width = out.width.max(s * 0.05);
                    if out.ascent + out.descent == 0. {
                        out.ascent = s * 0.5
                    }
                    out.leaves.push(Leaf {
                        path: path.into(),
                        rect: Rect {
                            x: 0.,
                            y: -out.ascent,
                            width: out.width,
                            height: out.ascent + out.descent,
                        },
                    })
                }
            }
            Row(v) => {
                let boxes = v
                    .iter()
                    .enumerate()
                    .map(|(i, n)| child(n, i, false))
                    .collect::<Result<Vec<_>, _>>()?;
                let axis = k * f32::from(c.axis_height().value);
                let extent = boxes
                    .iter()
                    .map(|b| (b.ascent - axis).max(b.descent + axis))
                    .fold(0., f32::max);
                let is_op = |n: &Math| matches!(n, Operator(t) if matches!(t.as_str(), "=" | "−" | "-" | "+" | "<" | ">" | "×" | "÷" | "(" | "[" | "{" | ","));
                let mut previous = None;
                let mut spaced = false;
                for (n, mut b) in v.iter().zip(boxes) {
                    let is_sign = matches!(n, Operator(t) if matches!(t.as_str(), "−" | "-" | "+"));
                    let sign_pad = is_sign && previous.is_some_and(|p| !is_op(p));
                    let space = matches!(n, Space(_));
                    let log_pad =
                        !space && !spaced && previous.is_some_and(|p| logarithm(p) || logarithm(n));
                    if sign_pad || log_pad {
                        out.width += 0.13 * s;
                    }
                    if !space {
                        previous = Some(n);
                    }
                    spaced = space;
                    if let Operator(t) = n
                        && matches!(t.as_str(), "(" | ")" | "[" | "]" | "{" | "}" | "|")
                        && 2. * extent > b.ascent + b.descent + s * 0.12
                        && let Some(ch) = t.chars().next()
                    {
                        let mut stretched = self.vertical(ch, s, 2. * extent)?;
                        let y = stretched.ascent / 2. - axis;
                        for leaf in &mut b.leaves {
                            leaf.rect = Rect {
                                x: 0.,
                                y: -stretched.ascent,
                                width: stretched.width,
                                height: stretched.ascent,
                            }
                        }
                        stretched.leaves = b.leaves;
                        out.place(stretched, out.width, y)
                    } else {
                        out.place(b, out.width, 0.)
                    }
                    if sign_pad {
                        out.width += 0.11 * s;
                    }
                }
            }
            Space(n) => out.width = n.max(0.) * s,
            Fraction { over, under } => {
                let a = child(over, 0, !display)?;
                let b = child(under, 1, !display)?;
                let w = a.width.max(b.width) + 0.18 * s;
                let h = k * f32::from(c.fraction_rule_thickness().value);
                let axis = -k * f32::from(c.axis_height().value);
                let gap_up = styled(
                    c.fraction_num_display_style_gap_min(),
                    c.fraction_numerator_gap_min(),
                );
                let gap_down = styled(
                    c.fraction_denom_display_style_gap_min(),
                    c.fraction_denominator_gap_min(),
                );
                let up = styled(
                    c.fraction_numerator_display_style_shift_up(),
                    c.fraction_numerator_shift_up(),
                );
                let down = styled(
                    c.fraction_denominator_display_style_shift_down(),
                    c.fraction_denominator_shift_down(),
                );
                let ay = (axis - h / 2. - a.descent - gap_up).min(-up);
                let by = (axis + h / 2. + b.ascent + gap_down).max(down);
                out.center(a, w, ay);
                out.center(b, w, by);
                out.width = w;
                out.rules.push(Rect {
                    x: 0.,
                    y: axis - h / 2.,
                    width: w,
                    height: h,
                });
            }
            Sup { base, .. } | Sub { base, .. } | SubSup { base, .. } => {
                out = child(base, 0, false)?;
                let x = out.width;
                let base_ascent = out.ascent;
                let corr = out
                    .glyphs
                    .last()
                    .and_then(|g| {
                        self.face
                            .tables()
                            .math?
                            .glyph_info?
                            .italic_corrections?
                            .get(GlyphId(g.id))
                    })
                    .map_or(0., |v| k * f32::from(v.value));
                let mut bottom = f32::INFINITY;
                if let Sub { sub, .. } | SubSup { sub, .. } = m {
                    let b = child(sub, 1, true)?;
                    let y = (k * f32::from(c.subscript_shift_down().value))
                        .max(b.ascent - k * f32::from(c.subscript_top_max().value));
                    bottom = y - b.ascent;
                    out.place(b, x, y)
                }
                if let Sup { sup, .. } | SubSup { sup, .. } = m {
                    let b = child(sup, if matches!(m, SubSup { .. }) { 2 } else { 1 }, true)?;
                    let y = (-k * f32::from(c.superscript_shift_up().value))
                        .min(-b.descent - k * f32::from(c.superscript_bottom_min().value))
                        .min(s * 0.32 - base_ascent - b.descent)
                        .min(bottom - b.descent - k * f32::from(c.sub_superscript_gap_min().value));
                    out.place(b, x + corr.max(0.), y)
                }
            }
            UnderOver { base, under, over } => {
                let base = child(base, 0, false)?;
                let lo = under.as_ref().map(|m| child(m, 1, true)).transpose()?;
                let hi = over.as_ref().map(|m| child(m, 2, true)).transpose()?;
                let w = base
                    .width
                    .max(lo.as_ref().map_or(0., |n| n.width))
                    .max(hi.as_ref().map_or(0., |n| n.width));
                let top = -base.ascent - k * f32::from(c.upper_limit_gap_min().value);
                let bottom = base.descent + k * f32::from(c.lower_limit_gap_min().value);
                out.center(base, w, 0.);
                if let Some(b) = lo {
                    let y = bottom + b.ascent;
                    out.center(b, w, y)
                }
                if let Some(b) = hi {
                    let y = top - b.descent;
                    out.center(b, w, y)
                }
            }
            Root { index, body } => {
                let b = child(body, 1, false)?;
                let h = k * f32::from(c.radical_rule_thickness().value);
                let gap = styled(
                    c.radical_display_style_vertical_gap(),
                    c.radical_vertical_gap(),
                );
                let top = -b.ascent - gap - h;
                let radical = self.vertical('√', s, b.descent - top)?;
                if let Some(i) = index {
                    let a = child(i, 0, true)?;
                    out.place(a, 0., top * 0.55)
                }
                let bx = out.width + radical.width;
                let y = top + radical.ascent;
                out.place(radical, out.width, y);
                out.rules.push(Rect {
                    x: bx - h / 2.,
                    y: top,
                    width: b.width + h / 2.,
                    height: h,
                });
                out.ascent = out.ascent.max(-top);
                out.place(b, bx, 0.)
            }
            Table(rows) => {
                let mut widths: Vec<f32> = vec![];
                let mut cells = vec![];
                for (i, row) in rows.iter().enumerate() {
                    let mut line = vec![];
                    for (j, n) in row.iter().enumerate() {
                        let mut p = path.to_vec();
                        p.extend([i, j]);
                        let b = self.node(n, s, depth, display, &p)?;
                        if let Some(w) = widths.get_mut(j) {
                            *w = w.max(b.width)
                        } else {
                            widths.push(b.width)
                        }
                        line.push(b)
                    }
                    cells.push(line)
                }
                let mut y = 0.;
                for row in cells {
                    let a = row.iter().map(|b| b.ascent).fold(0., f32::max);
                    let d = row.iter().map(|b| b.descent).fold(0., f32::max);
                    y += a;
                    let mut x = 0.;
                    for (b, w) in row.into_iter().zip(&widths) {
                        let dx = (w - b.width) / 2.;
                        out.place(b, x + dx, y);
                        x += w + 0.5 * s
                    }
                    y += d + 0.25 * s
                }
                let baseline = -out.descent / 2. - k * f32::from(c.axis_height().value);
                let mut shifted = Layout::default();
                shifted.place(out, 0., baseline);
                out = shifted
            }
        }
        Ok(out)
    }
}
