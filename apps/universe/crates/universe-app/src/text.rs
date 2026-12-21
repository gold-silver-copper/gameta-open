//! Every word on the screen in one laid-out page: each label typeset once (and kept), then
//! moved to its place and coloured.
use atlas_format::{Block, Equation, Inline};
use crate::atlas_text::page::{Page, Run, Typesetter};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Middle,
    Right,
}

/// A laid-out piece: its runs and rules at the origin, its width and height.
struct Piece {
    runs: Vec<Run>,
    rules: Vec<crate::atlas_text::equation::Rect>,
    width: f32,
    height: f32,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Kind {
    Plain,
    Bold,
    Math(usize),
}

/// A number's power of ten raised as the app writes it everywhere (×10^−4 as ×10⁻⁴), wherever in a
/// label it stands.
pub fn raised(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("×10^") {
        let (before, after) = rest.split_at(at);
        out.push_str(before);
        let after = after.get("×10^".len()..).unwrap_or("");
        let sign = after.starts_with('−') || after.starts_with('-');
        let digits = after
            .get(
                if sign {
                    after.chars().next().map_or(0, char::len_utf8)
                } else {
                    0
                }..,
            )
            .unwrap_or("");
        let n = digits.chars().take_while(char::is_ascii_digit).count();
        match digits.get(..n).and_then(|d| d.parse::<i32>().ok()) {
            Some(e) => {
                out.push_str("×10");
                out.push_str(&universe::algebra::superscript(if sign { -e } else { e }));
                rest = digits.get(n..).unwrap_or("");
            }
            None => {
                out.push_str("×10^");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A label as it is set: each subscript a law or unit writes with an underscore (`μ_B`,
/// `X_n−1`, `E_{cell}`) set smaller and lower, the underscore not shown. The subscript is the
/// letters and digits after it (with a `−1` or `+1` that follows), or what braces hold.
fn typeset(text: &str) -> Vec<Inline> {
    let raised = raised(text);
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = raised.as_str();
    while let Some(at) = rest.find('_') {
        let (before, after) = rest.split_at(at);
        let after = after.get(1..).unwrap_or("");
        let sub = match after.strip_prefix('{') {
            Some(inner) => inner.find('}').map(|end| (inner.get(..end), end + 3)),
            None => {
                let word = |s: &str| {
                    s.char_indices()
                        .find(|(_, c)| !c.is_alphanumeric())
                        .map_or(s.len(), |(i, _)| i)
                };
                let mut end = word(after);
                // A step from the subscript: n−1, n+1.
                if end > 0
                    && let Some(sign) = after.get(end..).and_then(|s| s.chars().next())
                    && matches!(sign, '−' | '+')
                {
                    let more = after.get(end + sign.len_utf8()..).map_or(0, word);
                    if more > 0 {
                        end += sign.len_utf8() + more;
                    }
                }
                (end > 0).then(|| (after.get(..end), end + 1))
            }
        };
        plain.push_str(before);
        match sub {
            Some((Some(s), used)) if !plain.is_empty() || !out.is_empty() => {
                if !plain.is_empty() {
                    out.push(Inline::Text(std::mem::take(&mut plain)));
                }
                out.push(Inline::Subscript(vec![Inline::Text(s.to_owned())]));
                rest = rest.get(at + used..).unwrap_or("");
            }
            _ => {
                plain.push('_');
                rest = after;
            }
        }
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push(Inline::Text(plain));
    }
    out
}

type Cache = HashMap<(u32, Kind), HashMap<String, Piece>>;

fn piece_ref<'a>(
    setter: &mut Typesetter,
    kept: &'a mut Cache,
    text: &str,
    size: f32,
    kind: Kind,
    math: Option<&Equation>,
) -> Option<&'a Piece> {
    let bucket = kept.entry((size.to_bits(), kind)).or_default();
    if !bucket.contains_key(text) {
        let block = match (kind, math) {
            (Kind::Math(_), Some(e)) => Block::Equation(e.clone()),
            (Kind::Bold, _) => Block::Paragraph(vec![Inline::Strong(typeset(text))]),
            _ => Block::Paragraph(typeset(text)),
        };
        let page = setter.page(&[block], 4000., size / 22.).ok()?;
        // An equation is centred in its column: take it back to the left edge.
        let left = page
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter().map(|g| g.x))
            .chain(page.rules.iter().map(|r| r.x))
            .fold(f32::INFINITY, f32::min);
        let left = if matches!(kind, Kind::Math(_)) && left.is_finite() {
            left
        } else {
            0.
        };
        let mut runs = page.runs;
        let mut rules = page.rules;
        let mut right: f32 = 0.;
        for r in &mut runs {
            for g in &mut r.glyphs {
                g.x -= left;
                right = right.max(g.x + g.size * 0.55);
            }
        }
        for r in &mut rules {
            r.x -= left;
            right = right.max(r.x + r.width);
        }
        let width = if matches!(kind, Kind::Math(_)) {
            right
        } else {
            page.width
        };
        bucket.insert(
            text.to_owned(),
            Piece {
                runs,
                rules,
                width,
                height: page.height,
            },
        );
    }
    bucket.get(text)
}

fn place(page: &mut Page, p: &Piece, x: f32, top: f32, color: [f32; 3]) {
    for r in &p.runs {
        let mut r = r.clone();
        r.color = color;
        r.vertical = (r.vertical.start + top)..(r.vertical.end + top);
        for g in &mut r.glyphs {
            g.x += x;
            g.baseline += top;
        }
        page.runs.push(r);
    }
    for &(mut b) in &p.rules {
        b.x += x;
        b.y += top;
        page.rules.push(b);
    }
}

pub struct Words {
    setter: Typesetter,
    kept: Cache,
    pub page: Page,
    /// Where each label and equation was put this frame (left, top, width, height), with its
    /// text: what the layout's tests read.
    pub boxes: Vec<([f32; 4], String)>,
}

impl Words {
    pub fn new() -> Self {
        Self {
            setter: Typesetter::default(),
            kept: HashMap::new(),
            page: Page::default(),
            boxes: Vec::new(),
        }
    }
    pub fn clear(&mut self) {
        self.page.width = 0.;
        self.page.height = 0.;
        self.page.runs.clear();
        self.page.regions.clear();
        self.page.rules.clear();
        self.boxes.clear();
        if self.kept.values().map(HashMap::len).sum::<usize>() > 4000 {
            self.kept.clear();
        }
    }
    /// How wide a label would be.
    pub fn width(&mut self, text: &str, size: f32, bold: bool) -> f32 {
        let kind = if bold { Kind::Bold } else { Kind::Plain };
        piece_ref(&mut self.setter, &mut self.kept, text, size, kind, None).map_or(0., |p| p.width)
    }
    /// A label with its top at `y`, aligned to `x`; how wide it is.
    pub fn put(
        &mut self,
        text: &str,
        [x, y]: [f32; 2],
        size: f32,
        color: [f32; 3],
        align: Align,
        bold: bool,
    ) -> f32 {
        let kind = if bold { Kind::Bold } else { Kind::Plain };
        let Some(p) = piece_ref(&mut self.setter, &mut self.kept, text, size, kind, None) else {
            return 0.;
        };
        let w = p.width;
        let x = match align {
            Align::Left => x,
            Align::Middle => x - w / 2.,
            Align::Right => x - w,
        };
        if !text.trim().is_empty() {
            self.boxes.push(([x, y, w, size * 1.2], text.to_owned()));
        }
        place(&mut self.page, p, x, y, color);
        w
    }
    /// An equation of the pack with its top at `y`, at most `width` wide (made smaller to fit);
    /// its size.
    pub fn equation(
        &mut self,
        key: usize,
        e: &Equation,
        [x, y]: [f32; 2],
        size: f32,
        width: f32,
        color: [f32; 3],
    ) -> [f32; 2] {
        let kind = Kind::Math(key);
        let Some(first_w) = piece_ref(&mut self.setter, &mut self.kept, "", size, kind, Some(e))
            .map(|p| p.width)
        else {
            return [0.; 2];
        };
        let mut chosen = size;
        if first_w > width && first_w > 0. {
            let fit = (size * width / first_w * 0.98).floor().max(8.);
            if piece_ref(&mut self.setter, &mut self.kept, "", fit, kind, Some(e)).is_some() {
                chosen = fit;
            }
        }
        let Some(p) = piece_ref(&mut self.setter, &mut self.kept, "", chosen, kind, Some(e)) else {
            return [0.; 2];
        };
        let out = [p.width, p.height];
        // Its ink: from the highest glyph's top to the lowest glyph's foot, rules among them.
        let (mut top, mut foot) = (f32::INFINITY, f32::NEG_INFINITY);
        for r in &p.runs {
            for g in &r.glyphs {
                top = top.min(g.baseline - 0.72 * g.size);
                foot = foot.max(g.baseline + 0.22 * g.size);
            }
        }
        for r in &p.rules {
            top = top.min(r.y);
            foot = foot.max(r.y + r.height);
        }
        if top.is_finite() && foot > top {
            self.boxes
                .push(([x, y + top, p.width, foot - top], e.plain.clone()));
        }
        place(&mut self.page, p, x, y, color);
        out
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_power_of_ten_is_raised_wherever_it_stands() {
        // Seen in a real window: a picture's label and a statement wrote "1.00×10^−4".
        assert_eq!(
            raised("K 1.00×10^−4 1/µM, Q 2.5×10^3"),
            "K 1.00×10⁻⁴ 1/µM, Q 2.5×10³"
        );
        assert_eq!(raised("no power"), "no power");
        assert_eq!(raised("10^x"), "10^x");
    }

    use super::*;

    /// Every glyph a label is set with, and its size.
    fn glyphs(words: &mut Words, text: &str) -> Vec<(u16, f32)> {
        words.clear();
        words.put(text, [0., 0.], 16., [1.; 3], Align::Left, false);
        words
            .page
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter().map(|g| (g.id, g.size)))
            .collect()
    }

    /// No unit and no letter of a pinned law is shown with an underscore: every unit's
    /// symbol, every word a count is counted in, and every letter the pack pins or the letters'
    /// names name, set as a label, draws no underscore, and one written with one draws its
    /// subscript smaller.
    #[test]
    fn no_unit_or_pinned_letter_is_shown_with_an_underscore() -> Result<(), String> {
        let pack = atlas_format::Pack::from_bytes(include_bytes!("../../../content/atlas.pack"))
            .map_err(|e| e.to_string())?;
        let mut shown: Vec<String> = universe::units::SYMBOLS
            .iter()
            .chain(universe::units::count::WORDS)
            .map(|s| (*s).to_owned())
            .collect();
        shown.extend(pack.formulas.iter().flat_map(universe::letters::of_law));
        shown.extend(
            universe::letters::NAMED
                .iter()
                .flat_map(|(_, ls)| ls.iter().map(|l| l.0.to_owned())),
        );
        assert!(shown.iter().any(|s| s == "μ_B"));
        assert!(shown.iter().any(|s| s == "k_B"));
        let mut words = Words::new();
        let underscore = glyphs(&mut words, "_")
            .first()
            .map(|g| g.0)
            .ok_or("no underscore")?;
        let mut bad = Vec::new();
        for s in &shown {
            let set = glyphs(&mut words, s);
            let drawn = set.iter().any(|g| g.0 == underscore);
            let lowered = !s.contains('_') || set.iter().any(|g| g.1 < 15.);
            if drawn || !lowered {
                bad.push(s.clone());
            }
        }
        assert!(bad.is_empty(), "shown with an underscore: {bad:?}");
        Ok(())
    }

    #[test]
    fn a_subscript_is_the_word_after_the_underscore_or_what_braces_hold() {
        let sub = |s: &str| Inline::Subscript(vec![Inline::Text(s.into())]);
        let text = |s: &str| Inline::Text(s.into());
        assert_eq!(typeset("μ_B"), vec![text("μ"), sub("B")]);
        assert_eq!(typeset("X_n−1"), vec![text("X"), sub("n−1")]);
        assert_eq!(typeset("μ_k·N"), vec![text("μ"), sub("k"), text("·N")]);
        assert_eq!(
            typeset("E_{cell}°"),
            vec![text("E"), sub("cell"), text("°")]
        );
        assert_eq!(typeset("2μ_B·B"), vec![text("2μ"), sub("B"), text("·B")]);
        assert_eq!(typeset("_"), vec![text("_")]);
        assert_eq!(typeset("no subscript"), vec![text("no subscript")]);
    }
}
