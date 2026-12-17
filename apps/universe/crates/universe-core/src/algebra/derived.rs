//! A grown card's derivation: the formula broken into its parts one zoom step at a time, each
//! step's equations written token by token so a term travels from where it was to where it
//! goes, and under each equation its parts' values now, with their units.
//!
//! The position `at` runs from 0 (the whole, as derived) to the last step (the parts' own
//! equations); between two whole numbers the two states are mid-way, the tokens they share
//! moving, the others fading.

use super::board::Text;
use super::glyph::ink_of;
use super::{Form, Run};
use crate::sym::{Derivation, Equation, How, S, Tree};
use crate::units::Dim;
use crate::{Rgb, ink, short};

/// The card's ground, which fading text goes toward.
const GROUND: Rgb = [0.025, 0.04, 0.075];
const EQ_PX: f32 = 17.;
const SMALL_PX: f32 = 12.;

/// The number of steps a derivation has between its whole and its parts.
pub fn steps(d: &Derivation) -> usize {
    d.states.len().saturating_sub(1)
}

/// The state shown at step `k` from the whole (0) to the parts.
fn state(d: &Derivation, k: usize) -> Option<&crate::sym::State> {
    let n = d.states.len();
    d.states.get(n.checked_sub(1 + k)?)
}

/// The unit symbol of the node a derivation's symbol `name` reads, if it has one.
fn unit_of<'a>(d: &Derivation, form: &'a Form, name: &str) -> &'a str {
    d.book
        .find(name)
        .and_then(|i| d.nodes.get(i).copied().flatten())
        .and_then(|j| form.nodes.get(j))
        .map_or("", |n| n.unit.symbol)
}

/// What a step did, in a few words (rule names are the rules' own).
fn how_text(how: &How, d: &Derivation, form: &Form) -> String {
    match how {
        How::Parts => "its parts".to_owned(),
        How::PutIn(s) => format!("{s} put in"),
        How::Chained(v) => format!("{v} put in as a rate"),
        How::Simplified(rules) => {
            let mut s = rules
                .iter()
                .take(3)
                .copied()
                .collect::<Vec<_>>()
                .join(";  ");
            if rules.len() > 3 {
                s.push_str(";  …");
            }
            format!("simplified: {s}")
        }
        How::Linearized {
            symbol,
            around,
            within,
        } => {
            let u = unit_of(d, form, symbol);
            let u = if u.is_empty() {
                String::new()
            } else {
                format!(" {u}")
            };
            format!(
                "its straight line about {symbol} = {}{u}: holds to 1% from {} to {}{u}",
                short(*around),
                short(within.0),
                short(within.1)
            )
        }
        How::Solved { rung, proved } => {
            let title = crate::lens(rung).map_or(*rung, |l| l.title);
            let check = if *proved {
                "proved by the rules"
            } else {
                "checked at 16 times"
            };
            format!("solved, {check}; as in {title}")
        }
    }
}

/// One token of an equation as drawn: its text, its key (the text and which of its kind in
/// the state it is), its colour.
struct Token {
    text: String,
    key: String,
    color: Rgb,
}

/// The tokens of one equation, symbols in their nodes' ink.
fn tokens(d: &Derivation, form: &Form, e: &Equation, seen: &mut Vec<String>) -> Vec<Token> {
    let line = format!("{} = {}", e.lhs.show(&d.book), e.rhs.show(&d.book));
    let mut names: Vec<(usize, &str)> = d
        .book
        .symbols
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.name.as_str()))
        .filter(|(_, n)| !n.is_empty())
        .collect();
    names.sort_by_key(|(_, n)| std::cmp::Reverse(n.len()));
    let mut out = Vec::new();
    let mut rest = line.as_str();
    while let Some(c) = rest.chars().next() {
        let sym = names.iter().find(|(_, n)| rest.starts_with(n));
        let (text, color) = match sym {
            Some((i, n)) => {
                let col = d
                    .nodes
                    .get(*i)
                    .copied()
                    .flatten()
                    .and_then(|j| form.nodes.get(j))
                    .map_or(ink::INK, |n| ink_of(n.op));
                ((*n).to_owned(), col)
            }
            None if c.is_ascii_digit() || c == '.' => {
                let num: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                (num, ink::MUTED)
            }
            None => (c.to_string(), ink::INK),
        };
        rest = rest.get(text.len()..).unwrap_or("");
        let k = seen.iter().filter(|s| **s == text).count();
        seen.push(text.clone());
        out.push(Token {
            key: format!("{text}#{k}"),
            text,
            color,
        });
    }
    out
}

/// The unit a quantity of dimension `dim` is printed in: the symbol of a node of the form with
/// that dimension in its coherent unit, else the base units.
fn unit_text(form: &Form, dim: Dim) -> String {
    if dim.is_one() {
        return String::new();
    }
    form.nodes
        .iter()
        .find(|n| n.unit.dim == dim && n.unit.scale == 1. && !n.unit.symbol.is_empty())
        .map_or_else(|| per(&dim.to_string()), |n| n.unit.symbol.to_owned())
}

/// "1/kg" as "kg⁻¹", "1/s²" as "s⁻²"; anything else as it is.
fn per(u: &str) -> String {
    let Some(rest) = u.strip_prefix("1/") else {
        return u.to_owned();
    };
    if rest.contains('·') {
        return u.to_owned();
    }
    let sup = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let base: String = rest.chars().filter(|c| !sup.contains(c)).collect();
    let power: String = rest.chars().filter(|c| sup.contains(c)).collect();
    format!(
        "{base}⁻{}",
        if power.is_empty() {
            "¹".to_owned()
        } else {
            power
        }
    )
}

/// Whether every symbol of `t` is read in a coherent unit (its value then the SI value of its
/// dimension, so the tree's value is in the unit its dimension prints as).
fn coherent(d: &Derivation, form: &Form, t: &Tree) -> bool {
    let mut ok = true;
    t.walk(&mut |n| {
        if let S::Var(v) = n.op {
            let scale = d
                .nodes
                .get(usize::from(v))
                .copied()
                .flatten()
                .and_then(|j| form.nodes.get(j))
                .map_or(1., |n| n.unit.scale);
            ok &= scale == 1.;
        }
    });
    ok
}

/// The values line of an equation: its quantity's value now (by the run) and each of its
/// right side's parts, each with its unit.
fn values(d: &Derivation, run: &Run, e: &Equation) -> Vec<String> {
    let form = &run.form;
    let mut out = Vec::new();
    if let S::Var(v) = e.lhs.op
        && let Some(Some(i)) = d.nodes.get(usize::from(v))
    {
        out.push(format!(
            "{} = {}",
            d.book.name(v),
            super::board::value_text(run, *i)
        ));
    }
    let mut parts: Vec<&Tree> = Vec::new();
    let top = &e.rhs;
    if let S::Var(v) = top.op
        && let Some(Some(i)) = d.nodes.get(usize::from(v))
    {
        out.push(format!(
            "{} = {}",
            d.book.name(v),
            super::board::value_text(run, *i)
        ));
        return out;
    }
    if top.kids.is_empty() || matches!(top.op, S::D) {
        return out;
    }
    parts.push(top);
    for k in &top.kids {
        if !k.kids.is_empty() && k.op != S::D {
            parts.push(k);
        }
    }
    for p in parts.into_iter().take(4) {
        if !coherent(d, form, p) {
            continue;
        }
        let v = d.value(p);
        if !v.is_finite() {
            continue;
        }
        let u = d.dim(p).map(|dim| unit_text(form, dim)).unwrap_or_default();
        let text = p.show(&d.book);
        if text.chars().count() > 28 {
            continue;
        }
        let v = raised(&short(v));
        out.push(if u.is_empty() {
            format!("{text} = {v}")
        } else {
            format!("{text} = {v} {u}")
        });
    }
    out
}

/// A number as the app writes it (10^−4) with its power of ten raised, as a card writes it.
fn raised(v: &str) -> String {
    match v.split_once("×10^") {
        Some((m, e)) => format!(
            "{m}×10{}",
            super::superscript(e.replace('−', "-").parse().unwrap_or(0))
        ),
        None => v.to_owned(),
    }
}

/// The panel's size in px at its widest and tallest state.
pub fn size(d: &Derivation, form: &Form, width: &mut dyn FnMut(&str, f32) -> f32) -> [f32; 2] {
    let mut w: f32 = 0.;
    let mut h: f32 = 0.;
    for s in &d.states {
        let mut hh = 22.;
        w = w.max(width(&how_text(&s.how, d, form), SMALL_PX).min(420.));
        for e in &s.eqs {
            let line = format!("{} = {}", e.lhs.show(&d.book), e.rhs.show(&d.book));
            w = w.max(width(&line, EQ_PX));
            hh += EQ_PX + 6. + SMALL_PX + 10.;
        }
        h = h.max(hh);
    }
    [w, h]
}

/// The panel's text at position `at` (see the module), its top-left corner at `origin` on the
/// stage, `px` pixels a stage unit, `wide` px across at most.
pub fn panel(
    d: &Derivation,
    run: &Run,
    at: f32,
    origin: [f32; 2],
    px: f32,
    wide: f32,
    width: &mut dyn FnMut(&str, f32) -> f32,
) -> Vec<Text> {
    let form = &run.form;
    let u = |p: f32| p / px.max(1.);
    let n = steps(d);
    let at = at.clamp(0., n as f32);
    let k = (at.floor() as usize).min(n);
    let f = at - k as f32;
    // Eased, so a term leaves slowly, travels and settles.
    let f = f * f * (3. - 2. * f);
    let mut out = Vec::new();
    // Where each token of a state stands, by its key.
    let place = |s: &crate::sym::State, width: &mut dyn FnMut(&str, f32) -> f32| {
        let mut seen = Vec::new();
        let mut placed: Vec<(Token, [f32; 2])> = Vec::new();
        let mut y = 22.;
        for e in &s.eqs {
            // Each token where the line as a whole puts it: the width of what comes before.
            let mut before = String::new();
            for t in tokens(d, form, e, &mut seen) {
                // (Measured with a mark after it, so a space at its end counts.)
                let x = width(&format!("{before}1"), EQ_PX) - width("1", EQ_PX);
                before.push_str(&t.text);
                placed.push((t, [x, y]));
            }
            y += EQ_PX + 6. + SMALL_PX + 10.;
        }
        placed
    };
    let Some(a) = state(d, k) else {
        return out;
    };
    let b = if f > 0. { state(d, k + 1) } else { None };
    let pa = place(a, width);
    let pb = b.map(|b| place(b, width)).unwrap_or_default();
    let fade = |c: Rgb, t: f32| ink::mix(GROUND, c, t.clamp(0., 1.));
    let put = |out: &mut Vec<Text>, text: &str, p: [f32; 2], size: f32, color: Rgb| {
        out.push(Text {
            at: [origin[0] + u(p[0]), origin[1] + u(p[1])],
            text: text.to_owned(),
            size,
            color,
            end: false,
        });
    };
    for (t, p) in &pa {
        match pb.iter().find(|(o, _)| o.key == t.key) {
            Some((o, q)) => {
                let at = [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
                put(&mut out, &t.text, at, EQ_PX, ink::mix(t.color, o.color, f));
            }
            None => put(&mut out, &t.text, *p, EQ_PX, fade(t.color, 1. - 2. * f)),
        }
    }
    for (t, q) in &pb {
        if !pa.iter().any(|(o, _)| o.key == t.key) {
            put(&mut out, &t.text, *q, EQ_PX, fade(t.color, 2. * f - 1.));
        }
    }
    // The header and the values: the nearer state's, sharp.
    let (near, nk) = match b {
        Some(b) if f >= 0.5 => (b, k + 1),
        _ => (a, k),
    };
    let head = format!(
        "{} of {}  ·  {}",
        n - nk + 1,
        n + 1,
        how_text(&near.how, d, form)
    );
    let mut head = head;
    while head.chars().count() > 8 && width(&head, SMALL_PX) > wide {
        head.pop();
        while head.ends_with(' ') {
            head.pop();
        }
        if !head.ends_with('…') {
            head.pop();
            head.push('…');
        }
    }
    let sharp = (2. * (f - 0.5)).abs().max(0.35);
    put(&mut out, &head, [0., 0.], SMALL_PX, fade(ink::MUTED, sharp));
    let mut y = 22.;
    for e in &near.eqs {
        let mut line = String::new();
        for v in values(d, run, e) {
            let next = if line.is_empty() {
                v
            } else {
                format!("{line}   ·   {v}")
            };
            if width(&next, SMALL_PX) > wide {
                break;
            }
            line = next;
        }
        put(
            &mut out,
            &line,
            [0., y + EQ_PX + 6.],
            SMALL_PX,
            fade(ink::MUTED, sharp),
        );
        y += EQ_PX + 6. + SMALL_PX + 10.;
    }
    out
}
