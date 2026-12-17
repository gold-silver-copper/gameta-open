//! Presentation MathML to [`Math`]. An element this does not know fails the
//! build with its name: nothing is silently dropped from an equation.

use crate::Result;
use crate::build::at;
use crate::xml::El;
use atlas_format::{Equation, Math};

/// A `<math>` element as an equation. `plain` is the source's own text of
/// it (`alttext`, or the TeX Parsoid keeps in `data-mw`) if it has one, else
/// the tree written out.
pub fn equation(math: &El) -> Result<Equation> {
    let tree = row(math)?;
    let tex = math
        .attr("data-mw")
        .and_then(|d| serde_json::from_str::<serde_json::Value>(d).ok())
        .and_then(|v| at(&v, "/body/extsrc").as_str().map(str::to_string));
    let plain = match (math.attr("alttext"), tex) {
        (Some(alt), _) if !alt.trim().is_empty() => alt.to_string(),
        (_, Some(tex)) if !tex.trim().is_empty() => tex,
        _ => written(&tree),
    };
    Ok(Equation { math: tree, plain })
}

fn kids(el: &El) -> Result<Vec<Math>> {
    el.elements().map(convert).collect()
}

/// An element's children as one box.
fn row(el: &El) -> Result<Math> {
    let mut items = kids(el)?;
    Ok(if items.len() == 1 { items.pop().unwrap_or(Math::Row(Vec::new())) } else { Math::Row(items) })
}

/// An element's `N` children, boxed: exactly `N`.
fn nth<const N: usize>(items: Vec<Math>, name: &str) -> Result<[Box<Math>; N]> {
    let n = items.len();
    let items = <[Math; N]>::try_from(items).map_err(|_| format!("MathML <{name}> has {n} children, not {N}"))?;
    Ok(items.map(Box::new))
}

fn convert(el: &El) -> Result<Math> {
    let leaf = || el.text().trim().to_string();
    let name = el.name.as_str();
    let items = || kids(el);
    Ok(match name {
        // `menclose` is a stroke through a cancelled unit: what it strikes is kept, the stroke is not drawn.
        "math" | "mrow" | "mstyle" | "mpadded" | "menclose" => row(el)?,
        // The first child is what is shown; annotations are the source's TeX.
        "semantics" => match el.elements().next() {
            Some(first) => convert(first)?,
            None => Math::Row(Vec::new()),
        },
        "annotation" | "annotation-xml" => Math::Row(Vec::new()),
        // Invisible: it only takes up room.
        "mphantom" | "none" | "mprescripts" => Math::Row(Vec::new()),
        "mi" => Math::Ident(leaf()),
        "mn" => Math::Number(leaf()),
        "mo" => Math::Operator(leaf()),
        "mtext" | "ms" => Math::Text(el.text()),
        "mspace" => Math::Space(em(el.attr("width").unwrap_or("0"))?),
        "msqrt" => Math::Root { index: None, body: Box::new(row(el)?) },
        "mfrac" | "msup" | "msub" | "mroot" | "munder" | "mover" => {
            let [a, b] = nth(items()?, name)?;
            match name {
                "mfrac" => Math::Fraction { over: a, under: b },
                "msup" => Math::Sup { base: a, sup: b },
                "msub" => Math::Sub { base: a, sub: b },
                "mroot" => Math::Root { index: Some(b), body: a },
                "munder" => Math::UnderOver { base: a, under: Some(b), over: None },
                _ => Math::UnderOver { base: a, under: None, over: Some(b) },
            }
        }
        "msubsup" | "munderover" => {
            let [base, sub, sup] = nth(items()?, name)?;
            if name == "msubsup" {
                Math::SubSup { base, sub, sup }
            } else {
                Math::UnderOver { base, under: Some(sub), over: Some(sup) }
            }
        }
        // Scripts after the base, then `<mprescripts/>` and scripts before it.
        // A prescript is set as scripts on an empty box before the base.
        "mmultiscripts" => {
            let all: Vec<&El> = el.elements().collect();
            let split = all.iter().position(|e| e.name == "mprescripts");
            let (post, pre) = match split {
                Some(i) => (all.get(..i), all.get(i + 1..)),
                None => (Some(all.as_slice()), None),
            };
            let post = post.unwrap_or_default();
            let (base, post) = post.split_first().ok_or("MathML <mmultiscripts>: no base")?;
            let mut out = scripts(Math::Row(Vec::new()), pre.unwrap_or_default())?;
            let mut with_post = scripts(convert(base)?, post)?;
            out.append(&mut with_post);
            Math::Row(out)
        }
        "mtable" => Math::Table(
            el.elements()
                .filter(|r| r.name == "mtr" || r.name == "mlabeledtr")
                .map(|r| r.elements().map(row).collect::<Result<Vec<_>>>())
                .collect::<Result<_>>()?,
        ),
        "mtr" | "mtd" => row(el)?,
        // Its children between its fences (round brackets unless it names others), with its
        // separator (a comma unless it names one) between each two.
        "mfenced" => {
            let mut out = vec![Math::Operator(el.attr("open").unwrap_or("(").to_string())];
            let sep = el.attr("separators").unwrap_or(",").trim().to_string();
            for (i, item) in items()?.into_iter().enumerate() {
                if i > 0 && !sep.is_empty() {
                    out.push(Math::Operator(sep.clone()));
                }
                out.push(item);
            }
            out.push(Math::Operator(el.attr("close").unwrap_or(")").to_string()));
            Math::Row(out)
        }
        other => return Err(format!("MathML element <{other}> is not handled")),
    })
}

/// `base` with the (sub, sup) pairs of a multiscript, one box per pair.
fn scripts(base: Math, pairs: &[&El]) -> Result<Vec<Math>> {
    if pairs.is_empty() {
        return Ok(vec![base]);
    }
    let mut out = Vec::new();
    let mut base = Some(base);
    for pair in pairs.chunks(2) {
        let (Some(sub), Some(sup)) = (pair.first(), pair.get(1)) else {
            return Err("MathML <mmultiscripts>: odd number of scripts".into());
        };
        out.push(Math::SubSup {
            base: Box::new(base.take().unwrap_or(Math::Row(Vec::new()))),
            sub: Box::new(convert(sub)?),
            sup: Box::new(convert(sup)?),
        });
    }
    Ok(out)
}

/// `0.2em` as 0.2, `2pt` as a twelfth of that in em (a 12 pt em), a bare zero as 0; another
/// unit is an error.
fn em(width: &str) -> Result<f32> {
    let w = width.trim();
    if let Some(Ok(pt)) = w.strip_suffix("pt").map(|n| n.trim().parse::<f32>()) {
        return Ok(pt / 12.);
    }
    let n = w.strip_suffix("em").unwrap_or(w).trim();
    match n.parse::<f32>() {
        Ok(v) if w.ends_with("em") || v == 0.0 => Ok(v),
        _ => Err(format!("MathML <mspace width={width:?}>: only em widths are handled")),
    }
}

/// The tree on one line of text.
pub fn written(m: &Math) -> String {
    let mut out = String::new();
    write(m, &mut out);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn write(m: &Math, out: &mut String) {
    let root = Math::Text("√".into());
    match m {
        Math::Row(items) => items.iter().for_each(|i| write(i, out)),
        Math::Ident(t) | Math::Number(t) | Math::Operator(t) | Math::Text(t) => out.push_str(t),
        Math::Fraction { over, under } => marked(out, None, &[("", Some(over.as_ref())), ("/", Some(under.as_ref()))]),
        Math::Sup { base, sup } => marked(out, Some(base.as_ref()), &[("^", Some(sup.as_ref()))]),
        Math::Sub { base, sub } => marked(out, Some(base.as_ref()), &[("_", Some(sub.as_ref()))]),
        Math::SubSup { base, sub, sup } => {
            marked(out, Some(base.as_ref()), &[("_", Some(sub.as_ref())), ("^", Some(sup.as_ref()))])
        }
        Math::Root { index, body } => marked(out, Some(&root), &[("", index.as_deref()), ("", Some(body.as_ref()))]),
        Math::UnderOver { base, under, over } => {
            marked(out, Some(base.as_ref()), &[("_", under.as_deref()), ("^", over.as_deref())])
        }
        Math::Table(rows) => rows.iter().for_each(|r| {
            r.iter().for_each(|c| write(c, out));
            out.push_str("; ");
        }),
        Math::Space(_) => out.push(' '),
    }
}

/// A base, then each script after its mark, bracketed if longer than a letter.
fn marked(out: &mut String, base: Option<&Math>, marks: &[(&str, Option<&Math>)]) {
    base.iter().for_each(|b| write(b, out));
    for (mark, m) in marks {
        if let Some(m) = m {
            let mut inner = String::new();
            write(m, &mut inner);
            let wrap = inner.chars().count() > 1;
            out.push_str(mark);
            out.push_str(&if wrap { format!("({inner})") } else { inner });
        }
    }
}

/// Every name, number, operator and text of a tree, in order.
pub fn leaves<'a>(m: &'a Math, out: &mut Vec<&'a str>) {
    match m {
        Math::Row(items) => items.iter().for_each(|i| leaves(i, out)),
        Math::Ident(t) | Math::Number(t) | Math::Operator(t) | Math::Text(t) => out.push(t.trim()),
        Math::Fraction { over: a, under: b } | Math::Sup { base: a, sup: b } | Math::Sub { base: a, sub: b } => {
            leaves(a, out);
            leaves(b, out);
        }
        Math::SubSup { base, sub, sup } => [base, sub, sup].iter().for_each(|x| leaves(x, out)),
        Math::Root { index, body } => {
            index.iter().for_each(|i| leaves(i, out));
            leaves(body, out);
        }
        Math::UnderOver { base, under, over } => {
            leaves(base, out);
            under.iter().chain(over).for_each(|x| leaves(x, out));
        }
        Math::Table(rows) => rows.iter().flatten().for_each(|c| leaves(c, out)),
        Math::Space(_) => {}
    }
}
