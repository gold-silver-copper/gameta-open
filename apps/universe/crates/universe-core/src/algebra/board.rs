//! A lens made of a form, shown as one board: the running object large in the middle and
//! each formula a live card beside the part of the object it drives, joined to it by a
//! leader line; the wires between cards carry each argument, a pulse running along each.
//! Emphasis (`e`, 0 to 1) grows the picked card while the object keeps running beside it,
//! smaller, and the other cards stay whole beside it: neither half is ever hidden.
//!
//! Everything is in stage units (1.6 by 1); text sizes are in pixels, with `px` the pixels
//! per stage unit, and widths measured by the caller's font.

use super::glyph::{glyph, ink_of, lens_of};
use super::{Algebra, Form, Op, Run};
use crate::{HEIGHT, Model, Rgb, Sprite, Stage, WIDTH, ink, short};

/// A corner-to-corner box.
pub type Box2 = ([f32; 2], [f32; 2]);

/// What a board keeps while a lens is open: where its object reaches as it runs, and where
/// each card's part is on average, from a short run of a copy (so nothing jumps as it moves).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// The parameters it was made at.
    pub params: Vec<f64>,
    pub extent: Box2,
    /// How far its labels reach past the extent's left and right edges, px.
    pub tags: [f32; 2],
    pub anchors: Vec<(usize, [f32; 2])>,
    pub cards: Vec<usize>,
    /// The nodes whose value stayed the same while the plan ran.
    pub still: Vec<usize>,
}

/// The plan for `a`: a copy run for a few seconds, its pictures' reach and its parts' places.
pub fn plan(a: &Algebra) -> Plan {
    let mut copy = a.clone();
    // Every part present, from the start: the object as it works whole.
    let parts = copy.run.form.parts().len();
    for k in 0..parts {
        copy.switch(k, true);
    }
    if parts > 0 {
        copy.again();
    }
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    let mut sums: Vec<(usize, [f32; 2], f32)> = Vec::new();
    let mut labels: Vec<([f32; 2], f32, crate::Anchor)> = Vec::new();
    let mut seen: Vec<(f64, f64)> =
        vec![(f64::INFINITY, f64::NEG_INFINITY); copy.run.values().len()];
    for k in 0..48 {
        if k > 0 {
            copy.step(crate::dt!(1. / 15.));
        }
        for (s, v) in seen.iter_mut().zip(copy.run.values()) {
            *s = (s.0.min(*v), s.1.max(*v));
        }
        let mut st = Stage::default();
        crate::Model::draw(&copy, &mut st);
        for t in &st.tags {
            labels.push((
                t.at,
                TAG_PX * 0.55 * t.text.chars().count() as f32,
                t.anchor,
            ));
            // The object's reach holds its labels too, their text's height above each point
            // (`draw` leaves out a label past the object's box).
            lo[0] = lo[0].min(t.at[0]);
            hi[0] = hi[0].max(t.at[0]);
            lo[1] = lo[1].min(t.at[1] - TAG_REACH);
            hi[1] = hi[1].max(t.at[1] + TAG_REACH / 2.);
        }
        for s in &st.sprites {
            for (p, r) in reach(s) {
                for ((l, h), v) in lo.iter_mut().zip(hi.iter_mut()).zip(p) {
                    *l = l.min(v - r);
                    *h = h.max(v + r);
                }
            }
        }
        for (i, p) in (a.spec.places)(&copy.run) {
            match sums.iter_mut().find(|s| s.0 == i) {
                Some(s) => {
                    s.1[0] += p[0];
                    s.1[1] += p[1];
                    s.2 += 1.;
                }
                None => sums.push((i, p, 1.)),
            }
        }
    }
    if !(lo[0] < hi[0] && lo[1] < hi[1]) {
        (lo, hi) = ([0., 0.], [WIDTH, HEIGHT]);
    }
    // Inside the stage, and never thinner than a tenth of it.
    for ((l, h), full) in lo.iter_mut().zip(hi.iter_mut()).zip([WIDTH, HEIGHT]) {
        *l = l.max(-0.05 * full);
        *h = h.min(1.05 * full);
        let short = 0.1 * full - (*h - *l);
        if short > 0. {
            *l -= short / 2.;
            *h += short / 2.;
        }
    }
    // A label written out from a point near the extent's edge reaches past it.
    let near = 0.12 * (hi[0] - lo[0]);
    let mut tags = [0f32; 2];
    for (at, w, anchor) in labels {
        let (l, r) = match anchor {
            crate::Anchor::Start => (0., w),
            crate::Anchor::Middle => (w / 2., w / 2.),
            crate::Anchor::End => (w, 0.),
        };
        if at[0] - lo[0] < near {
            tags[0] = tags[0].max(l);
        }
        if hi[0] - at[0] < near {
            tags[1] = tags[1].max(r);
        }
    }
    let form = &a.run.form;
    Plan {
        params: a.run.params.clone(),
        extent: (lo, hi),
        tags,
        anchors: sums
            .into_iter()
            .map(|(i, p, n)| (i, [p[0] / n, p[1] / n]))
            .collect(),
        cards: {
            let big = super::glyph::is_big(form);
            (0..form.nodes.len())
                .filter(|&i| carded_in(form, i, big))
                .collect()
        },
        still: seen
            .iter()
            .enumerate()
            .filter(|(_, (lo, hi))| hi - lo <= 1e-9 * lo.abs().max(hi.abs()).max(1e-300))
            .map(|(i, _)| i)
            .collect(),
    }
}

/// Whether node `i` has a card on the board: a formula with a card in the graph, or a part;
/// the given numbers are read in the formulas that use them (and set by the sliders).
pub fn carded(form: &Form, i: usize) -> bool {
    carded_in(form, i, super::glyph::is_big(form))
}

/// [`carded`], with the form's [`super::glyph::is_big`] worked out once by the caller.
fn carded_in(form: &Form, i: usize, big: bool) -> bool {
    form.nodes.get(i).is_some_and(|n| {
        super::glyph::shown_in(form, i, big)
            && (n.part.is_some()
                || !matches!(
                    n.op,
                    Op::Const(_) | Op::Param(_) | Op::Time | Op::Axis(_) | Op::Index
                ))
    })
}

/// The points a sprite covers, each with its reach.
fn reach(s: &Sprite) -> Vec<([f32; 2], f32)> {
    match s.shape {
        crate::Shape::Disc | crate::Shape::Ring => vec![(s.a, s.size)],
        crate::Shape::Line => vec![(s.a, s.size), (s.b, s.size)],
        crate::Shape::Box => vec![(s.a, 0.), (s.b, 0.)],
    }
}

/// How a card is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Its formula, its value and its glyph.
    Card,
    /// Grown: large, with its inputs and what it feeds.
    Grown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub node: usize,
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub look: Look,
    /// Its formula's text size, px: smaller for a long one, to stay inside.
    pub font: f32,
    /// Its formula too long for the card even at the smallest size: the card shows the
    /// quantity's name alone (the formula is in its grown card's derivation).
    pub named: bool,
    /// Still too long: the characters of it the card holds, then "…".
    pub cut: Option<usize>,
}

/// What a card writes as its heading: its formula, or its name alone when that does not fit;
/// either cut short ("…") where even that does not fit.
pub fn heading(form: &Form, c: &Card) -> String {
    let whole = match form.nodes.get(c.node) {
        Some(n) if c.named && !n.name.is_empty() => n.name.to_owned(),
        _ => form.show(c.node),
    };
    match c.cut {
        Some(k) => format!("{}…", whole.chars().take(k).collect::<String>()),
        None => whole,
    }
}

/// The size `text` is written at on a card, `room` px wide, from `font` down to the least
/// (8.5 px), measured by `width` as it is drawn; and the characters of it kept before "…"
/// where even the least is too wide.
fn fitted(
    text: &str,
    font: f32,
    room: f32,
    width: &mut dyn FnMut(&str, f32) -> f32,
) -> (f32, Option<usize>) {
    let mut f = font;
    while f > 8.5 && width(text, f) > room {
        f -= 0.5;
    }
    if width(text, f) <= room {
        return (f, None);
    }
    // The most characters that fit with the mark after them (0 fits: the mark alone).
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let head: String = chars.iter().take(mid).chain(['…'].iter()).collect();
        if width(&head, f) <= room {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (f, Some(lo))
}

/// The object's box in its own picture and where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub from: Box2,
    pub to: Box2,
}

impl Fit {
    /// The uniform scale and the offset that keep the picture's shape, centred in `to`.
    fn scale(&self) -> (f32, [f32; 2]) {
        let (a, b) = self.from;
        let (c, d) = self.to;
        let k = ((d[0] - c[0]) / (b[0] - a[0]).max(1e-6))
            .min((d[1] - c[1]) / (b[1] - a[1]).max(1e-6))
            .max(1e-6);
        let off = [
            (c[0] + d[0]) / 2. - (a[0] + b[0]) / 2. * k,
            (c[1] + d[1]) / 2. - (a[1] + b[1]) / 2. * k,
        ];
        (k, off)
    }
    pub fn map(&self, p: [f32; 2]) -> [f32; 2] {
        let (k, o) = self.scale();
        [p[0] * k + o[0], p[1] * k + o[1]]
    }
    pub fn unmap(&self, p: [f32; 2]) -> [f32; 2] {
        let (k, o) = self.scale();
        [(p[0] - o[0]) / k, (p[1] - o[1]) / k]
    }
    pub fn k(&self) -> f32 {
        self.scale().0
    }
}

/// The board laid out: the object's fit and every card's box.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub fit: Fit,
    pub cards: Vec<Card>,
    /// The cards' text size, px.
    pub font: f32,
    pub px: f32,
    /// The board's width, its height being 1.
    pub bw: f32,
    /// The card grown, and how far (0 to 1).
    pub grown: Option<usize>,
    pub e: f32,
    /// The room the grown card keeps for its derivation, px (none: it lists what it is made
    /// of and what it makes instead).
    pub panel: Option<[f32; 2]>,
}

pub use super::derived::size as derived_size;

/// A derivation to draw in the grown card, at a step (see [`super::derived`]), with the
/// caller's measure of text.
pub struct Derived<'a> {
    pub d: &'a crate::sym::Derivation,
    pub at: f32,
    pub width: &'a mut dyn FnMut(&str, f32) -> f32,
}

impl Board {
    /// The card a point on the stage is in.
    pub fn card_at(&self, p: [f32; 2]) -> Option<usize> {
        self.cards
            .iter()
            .rev()
            .find(|c| p[0] >= c.min[0] && p[0] <= c.max[0] && p[1] >= c.min[1] && p[1] <= c.max[1])
            .map(|c| c.node)
    }
}

/// A line of text on the board: its top-left corner (stage units), its size (px).
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub at: [f32; 2],
    pub text: String,
    pub size: f32,
    pub color: Rgb,
    /// Whether `at` is its top-right corner instead.
    pub end: bool,
}

const MARGIN: f32 = 0.02;
/// The size of the object's own labels, px.
const TAG_PX: f32 = 12.;
/// How far a label's text reaches above its point, stage units (its size on a board of the
/// least height).
const TAG_REACH: f32 = 0.04;
/// A column of cards keeps this far from the board's side, for the wires round it.
const SIDE: f32 = 0.06;

/// The value of node `i` as the card shows it, with its unit.
pub fn value_text(run: &Run, i: usize) -> String {
    let Some(n) = run.form.nodes.get(i) else {
        return String::new();
    };
    if !run.present(i) {
        return "taken away".to_owned();
    }
    // A limit that is not there says why; an object shows its parts.
    if matches!(n.op, Op::Limit(..)) && !run.value(i).is_finite() {
        return match run.limit(i).map(|l| l.verdict) {
            Some(super::Verdict::SidesDiffer(..)) => "none: the sides differ".to_owned(),
            Some(super::Verdict::Unbounded(_)) => "none: no bound".to_owned(),
            _ => "none: never settles".to_owned(),
        };
    }
    if let Op::Pack(p) = n.op {
        let xs: Vec<String> = n.args.iter().map(|&j| short(run.value(j))).collect();
        let v = match p {
            super::Pack::Complex => match (xs.first(), xs.get(1)) {
                (Some(re), Some(im)) => match im.strip_prefix('−') {
                    Some(rest) => format!("{re} − {rest}i"),
                    None => format!("{re} + {im}i"),
                },
                _ => String::new(),
            },
            super::Pack::Vector => format!("({})", xs.join(", ")),
            super::Pack::Matrix(r) => {
                let c = xs.len() / r.max(1);
                let rows: Vec<String> = xs.chunks(c.max(1)).map(|row| row.join(" ")).collect();
                format!("[{}]", rows.join("; "))
            }
        };
        return if n.unit.symbol.is_empty() {
            v
        } else {
            format!("{v} {}", n.unit.symbol)
        };
    }
    // The app's numbers write a power of ten as 10^−4; a card writes it raised.
    let v = short(run.value(i));
    let v = match v.split_once("×10^") {
        Some((m, e)) => format!(
            "{m}×10{}",
            super::superscript(e.replace('−', "-").parse().unwrap_or(0))
        ),
        None => v,
    };
    if n.unit.symbol.is_empty() {
        v
    } else {
        format!("{v} {}", n.unit.symbol)
    }
}

/// The board for `plan` at emphasis `e` on the card `grow` picks (with the room its
/// derivation needs, px, if it has one), `bw` wide and 1 high: `px` pixels per unit, `width`
/// a text's width in px at a size.
pub fn layout(
    form: &Form,
    plan: &Plan,
    bw: f32,
    px: f32,
    width: &mut dyn FnMut(&str, f32) -> f32,
    e: f32,
    grow: Option<(usize, Option<[f32; 2]>)>,
) -> Board {
    let (picked, panel) = (grow.map(|g| g.0), grow.and_then(|g| g.1));
    let px = px.max(1.);
    let u = |p: f32| p / px;
    let n = plan.cards.len();
    // The text's size: 13 px, smaller (to 10.5) for long formulas, so a card stays under
    // a third of the stage.
    let widest = |f: f32, w: &mut dyn FnMut(&str, f32) -> f32| {
        plan.cards
            .iter()
            .map(|&i| {
                let unit = form.nodes.get(i).map_or("", |n| n.unit.symbol);
                w(&form.show(i), f).max(w(&format!("−8.88×10⁻⁸ {unit}"), f))
            })
            .fold(0., f32::max)
    };
    let glyph_w = 46.;
    let cap = 0.3 * bw * px - glyph_w - 30.;
    let mut font = 13.;
    while font > 10.5 && widest(font, width) > cap {
        font -= 0.5;
    }
    let tw = u(widest(font, width).min(cap.max(60.)));
    let (pad, lh) = (u(7.), u(font + 5.));
    let (w, h) = (pad + tw + u(10.) + u(glyph_w) + pad, pad * 2. + lh * 2.);
    let gap = u(8.);
    // The places for the cards: two columns beside the object (rows between them if
    // needed), or rows above and below it; whichever leaves the object larger.
    let ext = plan.extent;
    let scale = |o: Box2| {
        ((o.1[0] - o.0[0]) / (ext.1[0] - ext.0[0]).max(1e-6))
            .min((o.1[1] - o.0[1]) / (ext.1[1] - ext.0[1]).max(1e-6))
    };
    let rows = (((HEIGHT - 2. * MARGIN + gap) / (h + gap)).floor() as usize).max(1);
    let col = |x: f32, k: usize| -> Vec<[f32; 2]> {
        let used = k as f32 * (h + gap) - gap;
        let y0 = (HEIGHT - used) / 2.;
        (0..k).map(|r| [x, y0 + r as f32 * (h + gap)]).collect()
    };
    let columns = {
        let mut slots: Vec<[f32; 2]> = Vec::new();
        let per = rows.min(n.div_ceil(2) + 1).max(1);
        slots.extend(col(SIDE, per));
        slots.extend(col(bw - SIDE - w, per));
        let (mut top, mut bottom) = (MARGIN, HEIGHT - MARGIN);
        if n > 2 * per {
            let x0 = SIDE + w + gap;
            let across = (((bw - 2. * x0 + gap) / (w + gap)).floor() as usize).max(1);
            let used = across as f32 * (w + gap) - gap;
            let xs = (bw - used) / 2.;
            for r in 0..across {
                slots.push([xs + r as f32 * (w + gap), MARGIN]);
                slots.push([xs + r as f32 * (w + gap), HEIGHT - MARGIN - h]);
            }
            top = MARGIN + h + gap * 2.;
            bottom = HEIGHT - MARGIN - h - gap * 2.;
        }
        let object = (
            [SIDE + w + gap * 4. + u(plan.tags[0]), top],
            [bw - SIDE - w - gap * 4. - u(plan.tags[1]), bottom],
        );
        (slots, object)
    };
    let banded = {
        let across = (((bw - 2. * MARGIN + gap) / (w + gap)).floor() as usize).max(1);
        let bands = n.div_ceil(2 * across).max(1);
        let used = across as f32 * (w + gap) - gap;
        let xs = (bw - used) / 2.;
        let mut slots: Vec<[f32; 2]> = Vec::new();
        for b in 0..bands {
            for r in 0..across {
                let x = xs + r as f32 * (w + gap);
                slots.push([x, MARGIN + b as f32 * (h + gap)]);
                slots.push([x, HEIGHT - MARGIN - h - b as f32 * (h + gap)]);
            }
        }
        let band = bands as f32 * (h + gap);
        let object = (
            [MARGIN + u(plan.tags[0]), MARGIN + band + gap * 2.],
            [
                bw - MARGIN - u(plan.tags[1]),
                HEIGHT - MARGIN - band - gap * 2.,
            ],
        );
        (slots, object)
    };
    let ok = |o: &Box2| o.1[1] - o.0[1] > 0.2 && o.1[0] - o.0[0] > 0.2;
    // A wide object (a throw, a beam across a bench) gets the board's width.
    let wide = (ext.1[0] - ext.0[0]) > 1.6 * (ext.1[1] - ext.0[1]);
    let (slots, object) =
        if ok(&banded.1) && (!ok(&columns.1) || (wide && scale(banded.1) > scale(columns.1))) {
            banded
        } else {
            columns
        };
    let places = assign(form, plan, &slots, w, h, object, bw);
    let ring: Vec<Card> = plan
        .cards
        .iter()
        .zip(places)
        .map(|(&node, s)| {
            let name = form.nodes.get(node).map_or("", |n| n.name);
            let room = tw * px;
            let (mut f, mut cut) = fitted(&form.show(node), font, room, width);
            let named = cut.is_some() && !name.is_empty();
            if named {
                (f, cut) = fitted(name, font, room, width);
            }
            Card {
                node,
                min: s,
                max: [s[0] + w, s[1] + h],
                look: Look::Card,
                font: f,
                named,
                cut,
            }
        })
        .collect();
    let fit = Fit {
        from: plan.extent,
        to: object,
    };
    let Some(p) = picked.filter(|_| e > 0.) else {
        return Board {
            fit,
            cards: ring,
            font,
            px,
            bw,
            grown: None,
            e: 0.,
            panel: None,
        };
    };
    // Grown: the picked card on its side, as large as its content, the other cards whole
    // under it and down the other side, the object between them.
    let left = ring
        .iter()
        .find(|c| c.node == p)
        .is_none_or(|c| c.min[0] + c.max[0] < bw);
    let (lines, text_w) = {
        let mut from = Vec::new();
        feeders(form, p, &mut from);
        let to = users(form, &plan.cards, p);
        let lines = match panel {
            Some([_, h]) => h + 8.,
            None => [from.len(), to.len()]
                .iter()
                .filter(|&&k| k > 0)
                .map(|&k| 19. * k.min(4) as f32 + 6.)
                .sum::<f32>(),
        };
        // Its widest line as drawn: the formula, or an input or output with its value.
        let mut text_w = width(&form.show(p), 22.);
        for &j in from.iter().take(4).chain(to.iter().take(4)) {
            let unit = form.nodes.get(j).map_or("", |n| n.unit.symbol);
            let line = format!("{}  =  −8.88×10⁻⁸ {unit}", form.show(j));
            text_w = text_w.max(44. + width(&line, 13.));
        }
        if let Some([w, _]) = panel {
            text_w = text_w.max(w);
        }
        (lines, u(text_w + 28.))
    };
    let others: Vec<usize> = plan.cards.iter().copied().filter(|&i| i != p).collect();
    // As wide and tall as its content; on a board too small for that and the others, as
    // wide as a card, then without its pictures.
    // A formula whose value holds still has no history to draw: its glyph only.
    let pictures = if plan.still.contains(&p) { 96. } else { 200. };
    let tall = u(12. + 32. + 30. + lines + 6. + pictures + 32.).min(HEIGHT - 2. * MARGIN);
    let short = u(12. + 32. + 30. + lines + 32.).min(HEIGHT - 2. * MARGIN);
    // A derivation may take more of the board, never so much that the object is squeezed.
    let most = if panel.is_some() { 0.42 } else { 0.36 };
    let wide = (most * bw)
        .min(u(if panel.is_some() { 560. } else { 400. }))
        .max(w)
        .max(text_w.min(most * bw));
    // Two cards wide, when that keeps every other card under it and the object whole.
    let two = (2. * w + gap).min(0.45 * bw).max(wide);
    // Last, the object's fifth given up before any card would lie on another.
    let tries = [
        (wide, tall, 0.2),
        (two, tall, 0.2),
        (w, tall, 0.2),
        (w, short, 0.2),
        (w, short, 0.),
    ];
    let mut made = Vec::new();
    for (gw, gh, kept) in tries {
        let gx = if left { MARGIN } else { bw - MARGIN - gw };
        // Under the grown card, row by row as many across as its width holds, then column
        // by column from the far edge inwards, leaving the object a fifth of the board.
        let mut slots: Vec<[f32; 2]> = Vec::new();
        let under = (((gw + gap) / (w + gap)).floor() as usize).max(1);
        let mut y = MARGIN + gh + gap;
        while y + h <= HEIGHT - MARGIN && slots.len() < others.len() {
            for c in 0..under.min(others.len() - slots.len()) {
                let dx = c as f32 * (w + gap);
                slots.push([if left { gx + dx } else { gx + gw - w - dx }, y]);
            }
            y += h + gap;
        }
        let room = bw - SIDE - MARGIN - gw - gap * 3. - kept;
        let most = ((room + gap) / (w + gap)).floor().max(0.) as usize;
        let mut cols = 0;
        while slots.len() < others.len() && cols < most {
            let x = if left {
                bw - SIDE - w - cols as f32 * (w + gap)
            } else {
                SIDE + cols as f32 * (w + gap)
            };
            let k = (others.len() - slots.len()).min(rows);
            slots.extend(col(x, k));
            cols += 1;
        }
        // The object keeps a fifth of the board between the cards, its labels' reach beside.
        let far = if cols > 0 {
            SIDE + cols as f32 * (w + gap) + gap
        } else {
            MARGIN
        };
        let object_w = bw - far - gw - MARGIN - gap * 3. - u(plan.tags[0] + plan.tags[1]);
        let fits = slots.len() >= others.len() && object_w >= 0.15;
        made.push((fits, (gw, gh, gx, slots, cols)));
    }
    // A derivation that leaves no room: the card grows as it would without one.
    if panel.is_some() && !made.iter().any(|m| m.0) {
        return layout(form, plan, bw, px, width, e, Some((p, None)));
    }
    // All under a tall grown card if it can be; else the first that holds them all.
    let pick = made
        .iter()
        .take(2)
        .position(|(fits, c)| *fits && c.4 == 0)
        .or_else(|| made.iter().position(|(fits, _)| *fits))
        // None leaves the object its share: the first that still holds every card.
        .or_else(|| made.iter().position(|(_, c)| c.3.len() >= others.len()))
        .unwrap_or(made.len().saturating_sub(1));
    let chosen = (pick < made.len()).then(|| made.swap_remove(pick).1);
    let Some((gw, gh, gx, slots, cols)) = chosen else {
        return Board {
            fit,
            cards: ring,
            font,
            px,
            bw,
            grown: None,
            e: 0.,
            panel: None,
        };
    };
    let big = ([gx, MARGIN], [gx + gw, MARGIN + gh]);
    let far = if cols > 0 {
        SIDE + cols as f32 * (w + gap) + gap
    } else {
        MARGIN
    };
    let grown_object = if left {
        (
            [gx + gw + gap * 3. + u(plan.tags[0]), MARGIN],
            [bw - far - u(plan.tags[1]), HEIGHT - MARGIN],
        )
    } else {
        (
            [far + u(plan.tags[0]), MARGIN],
            [gx - gap * 3. - u(plan.tags[1]), HEIGHT - MARGIN],
        )
    };
    let lerp = |a: [f32; 2], b: [f32; 2]| [a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e];
    let cards = ring
        .iter()
        .map(|c| {
            let (to_min, to_max, look) = if c.node == p {
                (big.0, big.1, Look::Grown)
            } else {
                let k = others.iter().position(|&o| o == c.node).unwrap_or(0);
                let s = slots.get(k).copied().unwrap_or(c.min);
                (s, [s[0] + w, s[1] + h], Look::Card)
            };
            Card {
                node: c.node,
                min: lerp(c.min, to_min),
                max: lerp(c.max, to_max),
                look: if e > 0.5 { look } else { Look::Card },
                font: c.font,
                named: c.named,
                cut: c.cut,
            }
        })
        .collect();
    Board {
        fit: Fit {
            from: plan.extent,
            to: (
                lerp(object.0, grown_object.0),
                lerp(object.1, grown_object.1),
            ),
        },
        cards,
        font,
        px,
        bw,
        grown: Some(p),
        e,
        panel,
    }
}

/// The card each slot gets: from the flow's order (what a formula is made of before it),
/// improved by swaps that shorten the leaders and the wires and uncross the leaders.
fn assign(
    form: &Form,
    plan: &Plan,
    slots: &[[f32; 2]],
    w: f32,
    h: f32,
    object: Box2,
    bw: f32,
) -> Vec<[f32; 2]> {
    let n = plan.cards.len();
    if n == 0 {
        return Vec::new();
    }
    // Ring order of the slots: down the left, along the bottom, up the right, along the top.
    let c = [bw / 2., HEIGHT / 2.];
    let mut ring: Vec<usize> = (0..slots.len()).collect();
    let angle = |s: [f32; 2]| {
        let p = [s[0] + w / 2. - c[0], s[1] + h / 2. - c[1]];
        // From the top left, counter-clockwise on the screen.
        (-(p[1].atan2(-p[0])) + std::f32::consts::TAU + 0.6) % std::f32::consts::TAU
    };
    ring.sort_by(|a, b| {
        angle(slots.get(*a).copied().unwrap_or(c))
            .total_cmp(&angle(slots.get(*b).copied().unwrap_or(c)))
    });
    let fit = Fit {
        from: plan.extent,
        to: object,
    };
    let depth = super::glyph::layout(form);
    let mut order: Vec<usize> = (0..n).collect();
    let flow = |k: usize| {
        let i = plan.cards.get(k).copied().unwrap_or(0);
        depth
            .get(i)
            .copied()
            .flatten()
            .map_or(0, |p| p[0] * 100 + 99 - p[1].min(99))
    };
    order.sort_by_key(|&k| std::cmp::Reverse(flow(k)));
    // Card k (in plan order) sits at slot `at[k]`.
    let mut at: Vec<usize> = vec![0; n];
    for (pos, &k) in order.iter().enumerate() {
        if let Some(a) = at.get_mut(k) {
            *a = ring.get(pos * ring.len() / n).copied().unwrap_or(pos);
        }
    }
    let anchor = |k: usize| {
        let i = plan.cards.get(k).copied()?;
        plan.anchors.iter().find(|a| a.0 == i).map(|a| fit.map(a.1))
    };
    let mid = |s: usize| {
        let p = slots.get(s).copied().unwrap_or(c);
        [p[0] + w / 2., p[1] + h / 2.]
    };
    let leader = |s: usize, to: [f32; 2]| {
        let p = slots.get(s).copied().unwrap_or(c);
        let x = if to[0] < p[0] { p[0] } else { p[0] + w };
        ([x, (p[1] + h / 2.).clamp(p[1], p[1] + h)], to)
    };
    let edges: Vec<(usize, usize)> = (0..n)
        .flat_map(|k| {
            let i = plan.cards.get(k).copied().unwrap_or(0);
            let mut from = Vec::new();
            feeders(form, i, &mut from);
            from.into_iter()
                .filter_map(|j| plan.cards.iter().position(|&c| c == j))
                .map(move |j| (j, k))
                .collect::<Vec<_>>()
        })
        .collect();
    let cost = |at: &[usize]| -> f32 {
        let mut total = 0.;
        let lines: Vec<([f32; 2], [f32; 2])> = (0..n)
            .filter_map(|k| anchor(k).map(|to| leader(at.get(k).copied().unwrap_or(0), to)))
            .collect();
        for (a, b) in &lines {
            total += dist(*a, *b);
        }
        for (x, l) in lines.iter().enumerate() {
            for m in lines.iter().skip(x + 1) {
                if crosses(l.0, l.1, m.0, m.1) {
                    total += 0.6;
                }
            }
        }
        for &(j, k) in &edges {
            let (a, b) = (
                mid(at.get(j).copied().unwrap_or(0)),
                mid(at.get(k).copied().unwrap_or(0)),
            );
            total += 0.35 * dist(a, b);
        }
        total
    };
    let mut best = cost(&at);
    for _ in 0..6 {
        let mut better = false;
        for k in 0..n {
            for s in 0..slots.len() {
                let mut t = at.clone();
                match t.iter().position(|&x| x == s) {
                    Some(o) => t.swap(k, o),
                    None => {
                        if let Some(x) = t.get_mut(k) {
                            *x = s;
                        }
                    }
                }
                let c2 = cost(&t);
                if c2 + 1e-5 < best {
                    best = c2;
                    at = t;
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
    at.iter()
        .map(|&s| slots.get(s).copied().unwrap_or(c))
        .collect()
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether segments `a`–`b` and `c`–`d` cross.
fn crosses(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let side = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2) = (side(a, b, c), side(a, b, d));
    let (d3, d4) = (side(c, d, a), side(c, d, b));
    d1 * d2 < 0. && d3 * d4 < 0.
}

/// The cards an argument of node `i` comes from: itself if it has a card, else through the
/// nodes without one.
pub fn feeders(form: &Form, i: usize, out: &mut Vec<usize>) {
    let big = super::glyph::is_big(form);
    let mut passed = vec![false; form.nodes.len()];
    feed(form, i, out, big, &mut passed);
}

/// [`feeders`], each node without a card passed through once (a form's parts are shared:
/// walked afresh at every use, rounds that each read the last grow as the rounds' product).
fn feed(form: &Form, i: usize, out: &mut Vec<usize>, big: bool, passed: &mut [bool]) {
    if let Some(n) = form.nodes.get(i) {
        for &a in &n.args {
            if form.quiet.contains(&a) {
                continue;
            }
            if carded_in(form, a, big) {
                if !out.contains(&a) {
                    out.push(a);
                }
            } else if let Some(p) = passed.get_mut(a)
                && !*p
            {
                *p = true;
                feed(form, a, out, big, passed);
            }
        }
    }
}

/// The cards node `i`'s value goes into.
pub fn users(form: &Form, cards: &[usize], i: usize) -> Vec<usize> {
    cards
        .iter()
        .copied()
        .filter(|&k| {
            let mut f = Vec::new();
            feeders(form, k, &mut f);
            f.contains(&i)
        })
        .collect()
}

/// The board drawn: `stage` holds the object's picture as its model drew it, which is moved
/// into its box; the wires, the leaders and the cards are drawn about it. `lit` is the card
/// lit by the pointer or the pick. Returns the text to write on it.
pub fn draw(
    run: &Run,
    places: &[(usize, [f32; 2])],
    stage: &mut Stage,
    board: &Board,
    lit: Option<usize>,
    mut derived: Option<Derived>,
) -> Vec<Text> {
    let t = run.t();
    let form = &run.form;
    let object = std::mem::take(&mut stage.sprites);
    let tags = std::mem::take(&mut stage.tags);
    let fit = board.fit;
    let k = fit.k();
    let thin = k.max(0.55);
    let px = board.px;
    let u = |p: f32| p / px;
    let font = board.font;
    let mut texts: Vec<Text> = Vec::new();
    let cards: Vec<usize> = board.cards.iter().map(|c| c.node).collect();
    let rect = |i: usize| board.cards.iter().find(|c| c.node == i);
    // The wires, under everything: from each argument's card to its user's.
    let mut n_wire = 0usize;
    for c in &board.cards {
        let mut from = Vec::new();
        feeders(form, c.node, &mut from);
        for j in from {
            let Some(f) = rect(j) else { continue };
            let off = !run.present(c.node) || !run.present(j);
            let hot = lit.is_some_and(|l| l == c.node || l == j);
            let col = if off {
                ink::HOT
            } else {
                ink_of(form.nodes.get(j).map_or(Op::Sum, |n| n.op))
            };
            let pts = wire(f.min, f.max, c.min, c.max, board.bw);
            // A wire across the object is quieter, so the object reads through it.
            let (lo, hi) = board.fit.to;
            let across = pts
                .iter()
                .any(|p| p[0] > lo[0] && p[0] < hi[0] && p[1] > lo[1] && p[1] < hi[1]);
            // Grown, only the grown card's own wires stay.
            let keep = board.grown.is_none_or(|g| g == c.node || g == j);
            let fade = if keep { 1. } else { 1. - board.e };
            let alpha = fade
                * if hot {
                    0.95
                } else if across {
                    0.26
                } else {
                    0.45
                };
            if alpha < 0.02 {
                continue;
            }
            let width = if hot { 0.0026 } else { 0.0016 };
            if off {
                // Cut: the wire broken in its middle.
                let m = pts.len() / 2;
                stage.path(
                    pts.get(..m.saturating_sub(2)).unwrap_or(&[]),
                    width,
                    col,
                    alpha,
                    0.2,
                );
                stage.path(pts.get(m + 2..).unwrap_or(&[]), width, col, alpha, 0.2);
            } else {
                stage.path(&pts, width, col, alpha, 0.3);
                // A pulse running along it, from the argument to its user.
                let s = (t * 0.6 + n_wire as f64 * 0.37).fract() as f32;
                let at = along(&pts, s);
                stage.disc(at, if hot { 0.0075 } else { 0.0055 }, col, 0.95 * fade, 0.9);
            }
            n_wire += 1;
        }
    }
    // The object, moved into its box.
    for mut s in object {
        s.a = fit.map(s.a);
        match s.shape {
            crate::Shape::Line | crate::Shape::Box => s.b = fit.map(s.b),
            crate::Shape::Ring => s.b[0] *= thin,
            crate::Shape::Disc => {}
        }
        s.size *= if s.shape == crate::Shape::Line {
            thin
        } else {
            k
        };
        stage.sprites.push(s);
    }
    let (lo, hi) = fit.to;
    for tg in tags {
        let at = fit.map(tg.at);
        if at[0] < lo[0] - 0.02 || at[0] > hi[0] + 0.02 || at[1] < lo[1] || at[1] > hi[1] + 0.02 {
            continue;
        }
        let size = TAG_PX;
        let w = u(size * 0.55 * tg.text.chars().count() as f32);
        let x = match tg.anchor {
            crate::Anchor::Start => at[0],
            crate::Anchor::Middle => at[0] - w / 2.,
            crate::Anchor::End => at[0] - w,
        };
        // A label that would run onto a card waits.
        let (y0, y1) = (at[1] - u(10.), at[1] + u(6.));
        if board
            .cards
            .iter()
            .any(|c| x < c.max[0] && x + w > c.min[0] && y0 < c.max[1] && y1 > c.min[1])
        {
            continue;
        }
        texts.push(Text {
            at: [x, at[1] - u(10.)],
            text: tg.text,
            size,
            color: tg.color,
            end: false,
        });
    }
    // A gathered card reads every member: threads from some of the members drawn gather
    // where the card's formula is at work in the object (else at the object's edge nearest
    // the card), and one thread goes on to the card, carrying pulses toward it.
    let members = &run.spots;
    for c in &board.cards {
        if !form
            .nodes
            .get(c.node)
            .is_some_and(|n| matches!(n.op, Op::Gather(_)))
            || members.is_empty()
        {
            continue;
        }
        let keep = board.grown.is_none_or(|g| g == c.node);
        let fade = if keep { 1. } else { 1. - board.e };
        let hot = lit == Some(c.node);
        let a = fade * if hot { 0.55 } else { 0.2 };
        if a < 0.02 {
            continue;
        }
        let centre = [(c.min[0] + c.max[0]) / 2., (c.min[1] + c.max[1]) / 2.];
        // (Never `clamp`: a box squeezed while it grows may have its edges crossed.)
        let within = |v: f32, a: f32, b: f32| v.max(a).min(b);
        let knot = places.iter().find(|p| p.0 == c.node).map_or(
            [
                within(centre[0], lo[0], hi[0]),
                within(centre[1], lo[1], hi[1]),
            ],
            |p| fit.map(p.1),
        );
        let end = [
            within(knot[0], c.min[0], c.max[0]),
            within(knot[1], c.min[1], c.max[1]),
        ];
        let shown = 6.min(members.len());
        for k in 0..shown {
            let m = k * members.len() / shown + (c.node * 7) % (members.len() / shown).max(1);
            let Some(p) = members.get(m).map(|p| fit.map(*p)) else {
                continue;
            };
            stage.line(p, knot, 0.0007, ink::GOLD, a * 0.8, 0.);
            let s = (t * 0.5 + k as f64 * 0.29).fract() as f32;
            let at = [p[0] + (knot[0] - p[0]) * s, p[1] + (knot[1] - p[1]) * s];
            stage.disc(at, 0.003, ink::GOLD, (a * 2.5).min(0.9), 0.6);
        }
        stage.line(knot, end, 0.0016, ink::GOLD, (a * 2.5).min(0.8), 0.3);
        stage.disc(knot, 0.004, ink::GOLD, (a * 3.).min(0.9), 0.5);
        let s = (t * 0.7 + c.node as f64 * 0.13).fract() as f32;
        let at = [
            knot[0] + (end[0] - knot[0]) * s,
            knot[1] + (end[1] - knot[1]) * s,
        ];
        stage.disc(at, 0.005, ink::GOLD, (a * 4.).min(0.95), 0.8);
    }
    // The leaders: from each card to where its formula is at work in the object.
    for c in &board.cards {
        let Some(p) = places.iter().find(|p| p.0 == c.node).map(|p| fit.map(p.1)) else {
            continue;
        };
        // A part that has left the object's box (a mass let fall) has no leader.
        if p[0] < lo[0] - 0.05 || p[0] > hi[0] + 0.05 || p[1] < lo[1] - 0.05 || p[1] > hi[1] + 0.05
        {
            continue;
        }
        let off = !run.present(c.node);
        let hot = lit == Some(c.node);
        let col = form
            .nodes
            .get(c.node)
            .map_or(ink::INK, |n| if off { ink::HOT } else { ink_of(n.op) });
        let x = if p[0] < c.min[0] {
            c.min[0]
        } else if p[0] > c.max[0] {
            c.max[0]
        } else {
            (c.min[0] + c.max[0]) / 2.
        };
        let y = if x == (c.min[0] + c.max[0]) / 2. {
            if p[1] < c.min[1] { c.min[1] } else { c.max[1] }
        } else {
            ((c.min[1] + c.max[1]) / 2.).clamp(c.min[1], c.max[1])
        };
        let keep = board.grown.is_none_or(|g| g == c.node);
        let (alpha, wd) = if hot { (1., 0.0024) } else { (0.5, 0.0011) };
        let alpha = alpha * if keep { 1. } else { 1. - board.e };
        if alpha < 0.02 {
            continue;
        }
        stage.line([x, y], p, wd, col, alpha, if hot { 0.6 } else { 0.1 });
        stage.disc([x, y], 0.004, col, alpha, 0.3);
        stage.ring(
            p,
            if hot { 0.022 } else { 0.011 },
            0.0016,
            col,
            alpha,
            if hot { 0.9 } else { 0.3 },
        );
    }
    // The cards.
    for c in &board.cards {
        let i = c.node;
        let Some(n) = form.nodes.get(i) else { continue };
        let off = !run.present(i);
        let hot = lit == Some(i);
        let col = if off { ink::HOT } else { ink_of(n.op) };
        let (a, b) = (c.min, c.max);
        stage.rect(
            a,
            b,
            0.01,
            [0.025, 0.04, 0.075],
            if off { 0.75 } else { 0.94 },
            0.,
        );
        let edge = [
            [a[0], a[1]],
            [b[0], a[1]],
            [b[0], b[1]],
            [a[0], b[1]],
            [a[0], a[1]],
        ];
        stage.path(
            &edge,
            if hot { 0.0026 } else { 0.0012 },
            col,
            if hot {
                1.
            } else if off {
                0.8
            } else {
                0.55
            },
            if hot { 0.5 } else { 0.1 },
        );
        let head = if off {
            ink::mix(ink::DIM, ink::HOT, 0.5)
        } else {
            col
        };
        let value = value_text(run, i);
        let (pad, lh) = (u(7.), u(font + 5.));
        match c.look {
            Look::Card => {
                texts.push(Text {
                    at: [a[0] + pad, a[1] + pad + u(font - c.font) * 0.5],
                    text: heading(form, c),
                    size: c.font,
                    color: head,
                    end: false,
                });
                texts.push(Text {
                    at: [a[0] + pad, a[1] + pad + lh],
                    text: value,
                    size: font,
                    color: if off { ink::HOT } else { ink::INK },
                    end: false,
                });
                let g = ([b[0] - pad - u(46.), a[1] + pad], [b[0] - pad, b[1] - pad]);
                if !off && g.1[1] > g.0[1] && g.1[0] > g.0[0] {
                    glyph(run, i, stage, g.0, g.1, col);
                }
            }
            Look::Grown => {
                let x = a[0] + u(14.);
                let mut y = a[1] + u(12.);
                texts.push(Text {
                    at: [x, y],
                    text: form.show(i),
                    size: 22.,
                    color: head,
                    end: false,
                });
                y += u(32.);
                texts.push(Text {
                    at: [x, y],
                    text: format!("= {value}"),
                    size: 18.,
                    color: if off { ink::HOT } else { ink::INK },
                    end: false,
                });
                y += u(30.);
                let mut from = Vec::new();
                feeders(form, i, &mut from);
                let mut to = users(form, &cards, i);
                if let (Some(dv), Some([_, h])) = (derived.as_mut(), board.panel) {
                    let wide = (b[0] - x - u(14.)) * px;
                    texts.extend(super::derived::panel(
                        dv.d,
                        run,
                        dv.at,
                        [x, y],
                        px,
                        wide,
                        dv.width,
                    ));
                    y += u(h + 8.);
                    from.clear();
                    to.clear();
                }
                for (label, list) in [("from", &from), ("into", &to)] {
                    if list.is_empty() {
                        continue;
                    }
                    texts.push(Text {
                        at: [x, y],
                        text: label.to_owned(),
                        size: 12.,
                        color: ink::DIM,
                        end: false,
                    });
                    for &j in list.iter().take(4) {
                        let jc = form.nodes.get(j).map_or(ink::INK, |n| ink_of(n.op));
                        texts.push(Text {
                            at: [x + u(44.), y],
                            text: format!("{}  =  {}", form.show(j), value_text(run, j)),
                            size: 13.,
                            color: jc,
                            end: false,
                        });
                        y += u(19.);
                    }
                    y += u(6.);
                }
                let mut hint = Vec::new();
                if let Some(l) = lens_of(form, i).and_then(crate::lens) {
                    hint.push(format!("Z: {}", l.title));
                }
                if n.part.is_some() {
                    hint.push(
                        if off {
                            "Delete: put it back"
                        } else {
                            "Delete: take it away"
                        }
                        .to_owned(),
                    );
                }
                hint.push("X: back".to_owned());
                let foot = u(8. + 16. * hint.len() as f32);
                // Its glyph, and under it its value over the last seconds.
                let top = y + u(6.);
                let bottom = b[1] - foot - u(8.);
                let h = super::glyph::recent(run, i);
                let lo = h.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
                let hi = h.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
                // A value that holds still has no history: the glyph takes the room.
                let varies = h.len() > 2 && hi - lo > 1e-9 * lo.abs().max(hi.abs()).max(1e-300);
                let mid = if varies {
                    top + (bottom - top) * 0.6
                } else {
                    bottom
                };
                let g = ([x, top], [b[0] - u(14.), mid]);
                if !off && g.1[1] - g.0[1] > u(30.) {
                    glyph(run, i, stage, g.0, g.1, col);
                }
                if !off && varies && bottom - mid > u(30.) {
                    let (ta, tb) = ([x, mid + u(14.)], [b[0] - u(14.), bottom]);
                    if lo < 0. && hi > 0. {
                        let z = tb[1] - (-lo / (hi - lo)) as f32 * (tb[1] - ta[1]);
                        stage.line([ta[0], z], [tb[0], z], 0.0008, ink::DIM, 0.8, 0.);
                    }
                    stage.line([ta[0], ta[1]], [ta[0], tb[1]], 0.0008, ink::DIM, 0.8, 0.);
                    super::glyph::trace(stage, &h, ta, tb, col);
                    texts.push(Text {
                        at: [x, mid],
                        text: "over time".to_owned(),
                        size: 11.,
                        color: ink::DIM,
                        end: false,
                    });
                }
                // One line a key, so a long title stays inside the card.
                for (k, line) in hint.iter().enumerate() {
                    texts.push(Text {
                        at: [x, b[1] - foot + u(16.) * k as f32],
                        text: line.clone(),
                        size: 12.,
                        color: ink::DIM,
                        end: false,
                    });
                }
            }
        }
    }
    texts
}

/// The board of `a` drawn on `stage` (its object already drawn there).
pub fn draw_algebra(
    a: &Algebra,
    stage: &mut Stage,
    board: &Board,
    lit: Option<usize>,
    derived: Option<Derived>,
) -> Vec<Text> {
    draw(&a.run, &(a.spec.places)(&a.run), stage, board, lit, derived)
}

/// A wire between two cards: out of the side of one that faces the other, a smooth curve.
fn wire(fa: [f32; 2], fb: [f32; 2], ta: [f32; 2], tb: [f32; 2], bw: f32) -> Vec<[f32; 2]> {
    let fc = [(fa[0] + fb[0]) / 2., (fa[1] + fb[1]) / 2.];
    let tc = [(ta[0] + tb[0]) / 2., (ta[1] + tb[1]) / 2.];
    let (dx, dy) = (tc[0] - fc[0], tc[1] - fc[1]);
    let side = dx.abs() > (fb[0] - fa[0]) * 0.9;
    let (s, e, ns, ne) = if side {
        // Side by side: right edge to left edge (or back).
        let r = dx > 0.;
        (
            [if r { fb[0] } else { fa[0] }, fc[1]],
            [if r { ta[0] } else { tb[0] }, tc[1]],
            [if r { 1. } else { -1. }, 0.],
            [if r { -1. } else { 1. }, 0.],
        )
    } else {
        // One above the other, in a column: out of the outer side, round, and back in.
        let outer = if fc[0] < bw / 2. { -1. } else { 1. };
        let xs = if outer < 0. { fa[0] } else { fb[0] };
        let xe = if outer < 0. { ta[0] } else { tb[0] };
        let _ = dy;
        ([xs, fc[1]], [xe, tc[1]], [outer, 0.], [outer, 0.])
    };
    // Round the outside of a column, kept within the board's side margin.
    let reach = if side {
        (dist(s, e) * 0.4).clamp(0.03, 0.25)
    } else {
        (dist(s, e) * 0.4).clamp(0.02, SIDE - MARGIN)
    };
    let c1 = [s[0] + ns[0] * reach, s[1] + ns[1] * reach];
    let c2 = [e[0] + ne[0] * reach, e[1] + ne[1] * reach];
    (0..=24)
        .map(|k| {
            let t = k as f32 / 24.;
            let m = 1. - t;
            let mut p = [0.; 2];
            for (d, v) in p.iter_mut().enumerate() {
                let at = |q: [f32; 2]| q.get(d).copied().unwrap_or(0.);
                *v = m * m * m * at(s)
                    + 3. * m * m * t * at(c1)
                    + 3. * m * t * t * at(c2)
                    + t * t * t * at(e);
            }
            p
        })
        .collect()
}

/// The point a fraction `s` of the way along a path.
fn along(pts: &[[f32; 2]], s: f32) -> [f32; 2] {
    let segs = || pts.iter().zip(pts.iter().skip(1));
    let total: f32 = segs().map(|(a, b)| dist(*a, *b)).sum();
    let mut left = s.clamp(0., 1.) * total;
    for (a, b) in segs() {
        let d = dist(*a, *b);
        if left <= d && d > 0. {
            let f = left / d;
            return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        }
        left -= d;
    }
    pts.last().copied().unwrap_or([0.; 2])
}
