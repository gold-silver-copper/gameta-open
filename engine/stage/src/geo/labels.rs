//! Screen-space labels on the Earth that keep out of each other's way:
//! each is placed beside its point through the view's projection (right,
//! left, above, below), the most important first, and left out where none
//! fits. They are dot-matrix text ([`crate::hud::Hud`]) the renderer draws
//! over the scene; the app makes them in its frame.

use super::proj::ProjView;
use crate::gfx::Glyph;
use crate::hud::Hud;

/// A label to place.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub lat: f64,
    pub lon: f64,
    pub alt_m: f64,
    pub text: String,
    /// Higher is placed first.
    pub priority: f32,
    /// Dot size at 1080 rows.
    pub size: f32,
    pub colour: [f32; 4],
}

impl Label {
    pub fn new(lat: f64, lon: f64, text: &str, priority: f32) -> Label {
        Label {
            lat,
            lon,
            alt_m: 0.0,
            text: text.into(),
            priority,
            size: 1.6,
            colour: [0.9, 0.95, 1.0, 1.0],
        }
    }
}

/// A placed label's box: x, y, w, h pixels.
pub type Rect = [f32; 4];

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// Where each label goes (its index and box), most important first, none
/// overlapping another or `taken`, inside a `size` frame.
pub fn place(
    labels: &[Label],
    view: &ProjView,
    size: [u32; 2],
    taken: &[Rect],
) -> Vec<(usize, Rect)> {
    let unit = size[1] as f32 / 1080.0;
    let (vp, eye) = view.matrices(f64::from(size[0]) / f64::from(size[1].max(1)));
    let mut order: Vec<usize> = (0..labels.len()).collect();
    order.sort_by(|a, b| {
        let pa = labels.get(*a).map(|l| l.priority).unwrap_or(0.0);
        let pb = labels.get(*b).map(|l| l.priority).unwrap_or(0.0);
        pb.total_cmp(&pa)
    });
    let mut boxes: Vec<Rect> = taken.to_vec();
    let mut out = Vec::new();
    for i in order {
        let Some(l) = labels.get(i) else { continue };
        let Some([x, y]) = view.screen_with(&vp, eye, size, l.lat, l.lon, l.alt_m) else {
            continue;
        };
        let w = l.text.chars().count() as f32 * 6.0 * l.size * unit;
        let h = 7.0 * l.size * unit;
        let gap = 6.0 * unit;
        let pad = 2.0 * unit;
        let tries = [
            [x + gap, y - h * 0.5],
            [x - gap - w, y - h * 0.5],
            [x - w * 0.5, y - gap - h],
            [x - w * 0.5, y + gap],
        ];
        let fits = |r: &Rect| {
            r[0] >= 0.0
                && r[1] >= 0.0
                && r[0] + r[2] <= size[0] as f32
                && r[1] + r[3] <= size[1] as f32
        };
        let spot = tries.iter().map(|t| [t[0], t[1], w, h]).find(|r| {
            fits(r)
                && !boxes.iter().any(|b| {
                    overlaps(
                        &[r[0] - pad, r[1] - pad, r[2] + pad * 2.0, r[3] + pad * 2.0],
                        b,
                    )
                })
        });
        if let Some(r) = spot {
            boxes.push(r);
            out.push((i, r));
        }
    }
    out
}

/// The labels placed as glyphs, faded by `fade`, at time `t` (the text
/// decodes in from `t` = 0); returns the boxes they took.
pub fn glyphs(
    labels: &[Label],
    view: &ProjView,
    size: [u32; 2],
    fade: f32,
    t: f32,
    out: &mut Vec<Glyph>,
) -> Vec<Rect> {
    if fade <= 0.0 {
        return Vec::new();
    }
    let placed = place(labels, view, size, &[]);
    let mut hud = Hud::new(out, t, size);
    for (i, r) in &placed {
        if let Some(l) = labels.get(*i) {
            let c = l.colour;
            hud.text_at(
                &l.text,
                r[0],
                r[1],
                l.size,
                [c[0], c[1], c[2], c[3] * fade],
                -10.0,
                0.6,
            );
        }
    }
    placed.into_iter().map(|p| p.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{Projection, Side};

    /// Two labels on the same spot: the more important one shows, the
    /// other moves to another side or is left out, never on top of it.
    #[test]
    fn labels_keep_apart() {
        let view = ProjView::new(Side::new(Projection::Equirect, 0.0, 0.0));
        let size = [1600, 1000];
        let labels = vec![
            Label::new(32.7, -117.2, "SAN DIEGO", 2.0),
            Label::new(32.7, -117.2, "SAN DIEGO AGAIN", 1.0),
            Label::new(32.8, -117.1, "LA JOLLA", 0.5),
        ];
        let placed = place(&labels, &view, size, &[]);
        assert_eq!(placed.first().map(|p| p.0), Some(0));
        for (i, a) in placed.iter().enumerate() {
            for b in placed.iter().skip(i + 1) {
                assert!(!overlaps(&a.1, &b.1), "{a:?} {b:?}");
            }
        }
        // A label behind the globe is left out.
        let globe = ProjView::new(Side::new(Projection::Globe, 0.0, 0.0));
        let far = place(&[Label::new(0.0, 180.0, "FAR", 1.0)], &globe, size, &[]);
        assert!(far.is_empty());
    }
}
