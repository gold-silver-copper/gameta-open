//! The 2D layer over the world: menus, captions and the flight HUD, in
//! window pixels. It records marks into a [`gpu::Paint`]; [`crate::gfx`]
//! draws them with `gpu::Painter` over the finished frame, so no picture
//! of the layer is filled on the CPU or uploaded.

use gpu::{Paint, Rect, rgb};
use window::font;

/// The 2D layer of one frame, `w` by `h` window pixels.
pub struct Layer {
    pub w: usize,
    pub h: usize,
    pub paint: Paint,
}

impl Default for Layer {
    fn default() -> Layer {
        Layer::new(1, 1)
    }
}

impl Layer {
    pub fn new(w: usize, h: usize) -> Layer {
        Layer {
            w,
            h,
            paint: Paint::new(Rect::new(0.0, 0.0, w as f32, h as f32), 1.0),
        }
    }

    /// A filled rectangle.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let r = Rect::new(x as f32, y as f32, w as f32, h as f32);
        self.paint.rect(r, rgb(color));
    }

    /// Darkens a rectangle to a quarter, so that text stays readable over
    /// the world.
    pub fn dim(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let r = Rect::new(x as f32, y as f32, w as f32, h as f32);
        self.paint.rect(r, rgb(0).with_alpha(0.75));
    }

    /// `text` with its capitals' top row at `y`, each font dot `scale`
    /// pixels: its line starts a dot above.
    pub fn text(&mut self, x: i32, y: i32, scale: i32, text: &str, color: u32) {
        let scale = scale.max(1);
        self.paint.dot = scale as f32;
        self.paint
            .text(x as f32, (y - scale) as f32, text, rgb(color));
    }

    /// A one-pixel line from `a` to `b`.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), color: u32) {
        self.paint.line(a, b, 1.0, rgb(color));
    }

    /// A one-pixel line of light added to what is behind (`gpu::Blend::Add`).
    pub fn line_add(&mut self, a: (f32, f32), b: (f32, f32), color: u32) {
        self.paint.adding(|p| p.line(a, b, 1.0, rgb(color)));
    }

    /// A filled triangle.
    pub fn triangle(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: u32) {
        self.paint.poly(&[a, b, c], rgb(color));
    }

    /// A filled triangle of light added to what is behind (`gpu::Blend::Add`).
    pub fn triangle_add(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: u32) {
        self.paint.adding(|p| p.poly(&[a, b, c], rgb(color)));
    }
}

/// The width in pixels of `text` drawn at `scale`.
pub fn text_width(text: &str, scale: i32) -> i32 {
    text.chars().count() as i32 * font::ADVANCE as i32 * scale.max(1)
}

/// Splits `text` into lines no wider than `width` pixels at `scale`, at
/// spaces where it can (newlines in `text` always break).
pub fn wrap(text: &str, width: i32, scale: i32) -> Vec<String> {
    let per_line = (width / (font::ADVANCE as i32 * scale.max(1))).max(1) as usize;
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let mut word: Vec<char> = word.chars().collect();
            while word.len() > per_line {
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                lines.push(word.drain(..per_line).collect());
            }
            let word: String = word.into_iter().collect();
            let len = line.chars().count();
            if len > 0 && len + 1 + word.chars().count() > per_line {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&word);
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{Layer, wrap};
    use gpu::Shape;

    #[test]
    fn wrapped_lines_fit_and_keep_every_word() {
        let text = "SPACE fires the beam, hold SHIFT to sweep\nESC pauses";
        for width in [6, 30, 60, 120, 600] {
            let lines = wrap(text, width, 1);
            assert!(
                lines
                    .iter()
                    .all(|l| l.chars().count() as i32 * 6 <= width.max(6)),
                "{width}: {lines:?}"
            );
            let joined: String = lines
                .concat()
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            let want: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            assert_eq!(joined, want);
        }
    }

    /// Light added is drawn added (the Painter adds it to what is behind,
    /// in linear light), and what follows is drawn over again.
    #[test]
    fn added_light_is_drawn_added_and_the_rest_over() {
        let mut layer = Layer::new(100, 100);
        layer.rect(0, 0, 10, 10, 0x102030);
        layer.line_add((0.0, 0.0), (50.0, 50.0), 0x5A6679);
        layer.triangle_add((0.0, 0.0), (20.0, 0.0), (0.0, 20.0), 0x402000);
        layer.rect(20, 20, 10, 10, 0x102030);
        let blends: Vec<gpu::Blend> = layer.paint.batches.iter().map(|b| b.blend).collect();
        assert_eq!(
            blends,
            [gpu::Blend::Over, gpu::Blend::Add, gpu::Blend::Over],
            "{:?}",
            layer.paint.batches
        );
    }

    /// Text sits where it is asked to, a dot under its line's top, at the
    /// scale asked for.
    #[test]
    fn text_lands_where_asked_at_its_scale() {
        let mut layer = Layer::new(200, 100);
        layer.text(10, 20, 3, "E", 0xFFFFFF);
        let top = layer
            .paint
            .marks
            .iter()
            .filter_map(|m| match m.shape {
                Shape::Rect([x0, y0, ..]) => Some((x0, y0)),
                Shape::Tri(_) | Shape::Shaded(..) => None,
            })
            .fold((f32::MAX, f32::MAX), |(x, y), (mx, my)| {
                (x.min(mx), y.min(my))
            });
        assert_eq!(top, (10.0, 20.0));
        assert_eq!(layer.paint.smallest_text, 3.0);
    }
}
